"""Measure one muted player at a time on macOS, with independent test profiles."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import statistics
import subprocess
import threading
import time
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

import check

MODES = ("downloads", "quiet", "closed", "lyrics", "discover-tint", "discover-glass",
         "discover-lyrics", "compact", "compact-lyrics", "full-art", "full-lyrics",
         "full-queue", "mini", "strip", "covered", "minimized", "hidden", "full-quiet-lyrics", "strip-quiet")


def scenario(out, data, name):
    material = "tint" if name == "discover-tint" else "adaptive"
    setup = ("strip" if name == "strip-quiet" else "sample" if name.startswith("discover") else
             "cinema" if name.startswith("full") else name)
    env = check.profile(out, data, setup, "downloads", material)
    script = check.PLAY
    args = []
    prefs = json.loads((out / "app.ron").read_text())
    if name.startswith("discover"):
        script += "3.5:c:46,151;"
    if name == "closed":
        script += "4:k:q;"
    if "quiet" in name:
        prefs["rubioh_quiet"] = "1"
    if name.startswith("compact"):
        script += "3.5:r:760,480;"
        if name == "compact":
            script += "4.5:k:q;"
    if name.startswith("full"):
        script += "4:k:n;"
        if name == "full-art":
            script += "5.5:k:l;"
        if name == "full-queue":
            script += "5.5:k:q;"
    elif name.endswith("lyrics"):
        script += "5:k:l;"
    if name in ("mini", "strip", "strip-quiet"):
        env["YTM_MINI"] = "5"
    if name == "hidden":
        prefs["autostart"] = "minimized"
        args = ["--autostart"]
        env["YTM_SMOKE"] = "id:testtrack00,testtrack01"
    else:
        # No script after the warm-up. Input injection itself causes repaints.
        env["YTM_SCRIPT"] = script + "10.5:s:ready"
        if name == "minimized":
            env["YTM_SCRIPT"] += ";11.3:minimize"
    (out / "app.ron").write_text(json.dumps(prefs))
    return args, env


def validate(name, log):
    if "testtrack00: playing" not in log or "gl: " not in log:
        raise RuntimeError(f"No playback or GL renderer for {name}")
    if name == "hidden":
        return
    probe = next((json.loads(line.split("window-probe ")[1])
                  for line in log.splitlines() if "window-probe " in line), None)
    if not probe or not probe["playing"] or probe["progress"] < 1:
        raise RuntimeError(f"Playback stalled for {name}")
    expected = dict(mini=name in ("mini", "strip", "strip-quiet"), home=name.startswith("discover"),
                    fullscreen=name.startswith("full"), adaptive=name != "discover-tint")
    if name not in ("mini", "strip", "strip-quiet"):
        expected["lyrics"] = name.endswith("lyrics")
    if name.startswith("compact"):
        expected["width"] = 760
    if "quiet" in name:
        expected["reduce_motion"] = True
    if name in ("quiet", "strip-quiet"):
        expected["calm"] = True
    if name == "full-quiet-lyrics":
        expected.update(immersive=True, timing="Line")
    if name == "full-art":
        expected["art_tab"] = True
    if name == "full-queue":
        expected["queue_tab"] = True
    if name == "closed":
        expected["panel"] = "closed"
    if name.startswith("discover"):
        expected["more_home"] = False
    for key, value in expected.items():
        if probe[key] != value:
            raise RuntimeError(f"{name} expected {key}={value}, got {probe[key]}")


def stats(folder):
    with (folder / "sample-0.csv").open() as stream:
        samples = list(csv.DictReader(stream))
    elapsed = float(samples[-1]["elapsed_s"])
    # The first three 5-second windows include launch and warm-up.
    lines = (folder / "engine.log").read_text().splitlines()
    fps = [float(v) for line in lines for v in re.findall(r"\bfps ([\d.]+),", line)][3:]
    return dict(case=folder.name, seconds=round(elapsed, 2),
                footprint_MB=round(statistics.median(float(s["footprint_MB"]) for s in samples), 2),
                cpu_pct=round(statistics.mean(float(s["cpu_pct"]) for s in samples), 3),
                cpu_mW=round(sum(float(s["energy_mJ"]) for s in samples) / elapsed, 2),
                wakeups_s=round(sum(float(s["wakeups"]) for s in samples) / elapsed, 1),
                fps=round(statistics.median(fps), 2) if fps else "")


def run(binary, root, data, name, sequence, seconds):
    folder = root / f"{name}-{sequence}"
    args, env = scenario(folder, data, name)
    start = time.monotonic()
    with (folder / "app.log").open("w") as log:
        app = subprocess.Popen([str(binary)] + args, env=env, stdout=log, stderr=log)
        cover = None
        try:
            def sample(file, length):
                with (folder / file).open("w") as stream:
                    subprocess.run([str(root/"sample"), str(app.pid), str(length)],
                                   stdout=stream, check=True, timeout=length + 20)
            sample("startup.csv", 12)
            if name == "covered":
                cover = subprocess.Popen([str(root/"cover"), str(app.pid), str(seconds + 10)], stdout=log)
            time.sleep(max(0, 15 - (time.monotonic() - start)))
            validate(name, (folder / "engine.log").read_text())
            if cover is not None and cover.poll() is not None:
                raise RuntimeError(f"Unable to cover only the off-screen test window ({cover.returncode})")
            sample("sample-0.csv", seconds)
            if cover is not None and cover.poll() is not None:
                raise RuntimeError("The test window became visible early")
            return stats(folder)
        finally:
            if cover is not None and cover.poll() is None:
                cover.terminate()
                cover.wait()
            if app.poll() is None:
                app.terminate()
            try:
                app.wait(5)
            except subprocess.TimeoutExpired:
                app.kill()
                app.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("modes", nargs="+", choices=MODES)
    parser.add_argument("--rounds", default=3, type=int)
    parser.add_argument("--seconds", default=120, type=int)
    args = parser.parse_args()
    if args.rounds < 1 or not 1 <= args.seconds <= 420:
        parser.error("Choose positive rounds and 1 to 420 seconds per sample")
    root, binary = args.output.resolve(), args.binary.resolve(strict=True)
    root.mkdir(parents=True, exist_ok=False)
    (root/"sha256").write_text(hashlib.sha256(binary.read_bytes()).hexdigest() + "\n")
    subprocess.run(["clang", "-O2", str(Path(check.bench.__file__).with_name("sample.c")),
                    "-o", str(root/"sample")], check=True)
    if "covered" in args.modes:
        subprocess.run(["clang", "-fobjc-arc", "-framework", "Cocoa",
                        str(Path(__file__).with_name("cover.m")), "-o", str(root/"cover")], check=True)
    handler = partial(SimpleHTTPRequestHandler, directory=str(check.bench.ART))
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            data = check.fixtures(root, server.server_port)
            with (root / "samples.csv").open("w") as results:
                writer = None
                for i in range(args.rounds):
                    start = i % len(args.modes)
                    for mode in args.modes[start:] + args.modes[:start]:
                        row = run(binary, root, data, mode, i+1, args.seconds)
                        if writer is None:
                            writer = csv.DictWriter(results, fieldnames=row)
                            writer.writeheader()
                        writer.writerow(row)
                        results.flush()
                        print(row, flush=True)
        finally:
            server.shutdown()


if __name__ == "__main__":
    main()
