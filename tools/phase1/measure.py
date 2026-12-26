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
from http.server import SimpleHTTPRequestHandler

import check

MINIS = ("mini", "strip", "strip-quiet", "mini-covered", "strip-covered")
COVERED = ("covered", "mini-covered", "strip-covered")
MODES = ("downloads", "quiet", "closed", "lyrics", "page-explore", "page-search", "page-settings",
         "discover-tint", "discover-glass",
         "discover-lyrics", "discover-wide", "compact", "compact-lyrics", "full-art", "full-lyrics",
         "full-queue", "covered", "minimized", "hidden", "full-quiet-lyrics", *MINIS)


def scenario(out, data, name, recommended=False):
    material = "tint" if name == "discover-tint" else "adaptive"
    setup = (name.split("-")[0] if name in MINIS else "sample" if name.startswith("discover") else
             "cinema" if name.startswith("full") else name)
    env = check.profile(out, data, setup, "downloads", material)
    script = check.PLAY
    args = []
    prefs = json.loads((out / "app.ron").read_text())
    if name.startswith("page-"):
        # Close the automatic drawer before visiting the page, then let its
        # artwork settle. Only public, signed-out routes are measured.
        script += f"3.5:k:q;4.5:visit:{name.removeprefix('page-')};"
    if name.startswith("discover"):
        # Older comparison builds show Discover directly from the Home button.
        script += "3.5:c:56,162;4.0:visit:discover;"
    if name == "discover-wide":
        script += "4.5:k:q;5.5:r:1450,900;"
    if name == "closed":
        script += "4:k:q;"
    if recommended:
        prefs.update(rubioh_quiet="1", rubioh_immersive="1")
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
    if name in MINIS:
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
        elif name in MINIS and name in COVERED:
            env["YTM_SCRIPT"] += ";13.5:s:covered"
    (out / "app.ron").write_text(json.dumps(prefs))
    return args, env


def validate(name, log, recommended=False, frame=None):
    if "testtrack00: playing" not in log or "gl: " not in log:
        raise RuntimeError(f"No playback or GL renderer for {name}")
    if name == "hidden":
        return "hidden"
    states = (json.loads(line.split("window-probe ", 1)[1]) for line in log.splitlines() if "window-probe " in line)
    shots = {state["shot"]: state for state in states}
    probe = shots.get("ready")
    if not probe or not probe["playing"] or probe["progress"] < 1:
        raise RuntimeError(f"Playback stalled for {name}")
    expected = dict(mini=name in MINIS, home=name == "page-home",
                    fullscreen=name.startswith("full"), adaptive=name != "discover-tint")
    if name in MINIS:
        # A completely off-screen pill can keep ticking without painting.
        pill = name.startswith("mini")
        expected.update(occluded=False, right_pt=40, width=292 if pill else 400, height=58 if pill else 112,
                        lyrics=True, timing="Line", art=True)
        if name in COVERED:
            covered = shots.get("covered")
            if not covered or not all(covered[key] for key in ("occluded", "playing", "mini")) or covered["progress"] <= probe["progress"]:
                raise RuntimeError(f"Expected covered mini player with advancing playback for {name}")
    else:
        expected["lyrics"] = name.endswith("lyrics")
    if name.startswith("compact"):
        expected["width"] = 760
    if name.startswith("full"):
        expected.update(expanded=True, occluded=False, right_pt=40, width=1240, height=780, art=True)
    if recommended:
        expected.update(reduce_motion=True, immersive=True, adaptive=True)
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
    if name.startswith("page-"):
        expected.update(route=name.removeprefix("page-"), panel="closed", failed=False, loading=False)
    if name.startswith("discover"):
        legacy = "window-probe missing route discover" in log
        expected.update(route="home" if legacy else "discover", home=legacy, more_home=False)
    if name == "discover-wide":
        expected.update(panel="closed", width=1450, height=900)
    if frame is not None:
        # A locked Mac can omit AppKit's initial visibility notification.
        # A rendered frame proves drawing, not visibility. Keep those data
        # separate and reject explicit occlusion, blank frames and minimized UI.
        import verify
        width, height = int(probe["width"]), int(probe["height"])
        if (probe.get("occluded") is True or probe["minimized"] or probe["failed"]
                or not probe["art"] or probe["volume"] != 0
                or verify.bright_pixels(frame, width, height, [(0, 0, width, height)])[0] < 30):
            raise RuntimeError(f"No valid rendered frame for {name}")
        if probe.get("occluded") is None:
            expected.pop("occluded", None)
    for key, value in expected.items():
        if probe[key] != value:
            raise RuntimeError(f"{name} expected {key}={value}, got {probe[key]}")
    return "unknown" if probe.get("occluded") is None else "covered" if probe["occluded"] else "visible"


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


def run(binary, root, data, name, sequence, seconds, recommended=False, rendered=False):
    folder = root / f"{name}-{sequence}"
    args, env = scenario(folder, data, name, recommended)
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
            if name in COVERED:
                cover = subprocess.Popen([str(root/"cover"), str(app.pid), str(seconds + 10)], stdout=log)
            time.sleep(max(0, 15 - (time.monotonic() - start)))
            visibility = validate(name, (folder / "engine.log").read_text(), recommended,
                                  folder / "ready.png" if rendered else None)
            if cover is not None and cover.poll() is not None:
                raise RuntimeError(f"Unable to cover only the off-screen test window ({cover.returncode})")
            sample("sample-0.csv", seconds)
            if cover is not None and cover.poll() is not None:
                raise RuntimeError("The test window became visible early")
            row = stats(folder)
            if rendered:
                row["visibility"] = visibility
                if name != "hidden" and not row["fps"]:
                    raise RuntimeError(f"No steady frame rate for {name}")
            return row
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
    parser.add_argument("--recommended", action="store_true",
                        help="Enable adaptive glass, immersive player and reduced animations in every profile")
    parser.add_argument("--rendered", action="store_true",
                        help="Check captured pixels, allow unknown AppKit visibility and report it separately")
    args = parser.parse_args()
    if args.rendered and any(name in COVERED or name == "minimized" for name in args.modes):
        parser.error("Use standard visibility checks for covered or minimized windows")
    if args.recommended and "discover-tint" in args.modes:
        parser.error("The tint comparison requires adaptive glass to be off")
    if args.rounds < 1 or not 1 <= args.seconds <= 420:
        parser.error("Choose positive rounds and 1 to 420 seconds per sample")
    root, binary = args.output.resolve(), args.binary.resolve(strict=True)
    root.mkdir(parents=True, exist_ok=False)
    (root/"sha256").write_text(hashlib.sha256(binary.read_bytes()).hexdigest() + "\n")
    subprocess.run(["clang", "-O2", str(Path(check.bench.__file__).with_name("sample.c")),
                    "-o", str(root/"sample")], check=True)
    if any(name in COVERED for name in args.modes):
        subprocess.run(["clang", "-fobjc-arc", "-framework", "Cocoa",
                        str(Path(__file__).with_name("cover.m")), "-o", str(root/"cover")], check=True)
    handler = partial(SimpleHTTPRequestHandler, directory=str(check.bench.ART))
    with check.CoverServer(("127.0.0.1", 0), handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            data = check.fixtures(root, server.server_port)
            with (root / "samples.csv").open("w") as results:
                writer = None
                for i in range(args.rounds):
                    start = i % len(args.modes)
                    for mode in args.modes[start:] + args.modes[:start]:
                        row = run(binary, root, data, mode, i+1, args.seconds, args.recommended, args.rendered)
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
