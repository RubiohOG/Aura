"""Compare macOS JPEG memory and first display on the same local playback route."""
import argparse
import csv
from functools import partial
from http.server import SimpleHTTPRequestHandler
import json
from pathlib import Path
import re
import statistics
import subprocess
import sys
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "phase1"))
import check

ROUTE = check.PLAY + (
    "5:s:page;5.5:k:n;8:s:lyrics;8.5:k:q;10:s:queue;10.5:k:q;"
    "12:s:art;12.5:k:n;14:s:back"
)


def validate(folder, log):
    states = [json.loads(line.split("window-probe ")[1]) for line in log.splitlines() if "window-probe " in line]
    if [s["shot"] for s in states] != ["page", "lyrics", "queue", "art", "back"]:
        raise RuntimeError(f"Missing playback states in {folder}")
    for state in states:
        for key in ("playing", "adaptive", "immersive", "reduce_motion", "art"):
            if not state[key]:
                raise RuntimeError(f"Missing {key} in {folder}")
        if (state["width"], state["height"], state["right_pt"], state["occluded"], state["index"], state["volume"]) != (1240, 780, 40, False, 0, 0):
            raise RuntimeError(f"Geometry or playback changed in {folder}")
        if not (folder / (state["shot"] + ".png")).is_file():
            raise RuntimeError(f"Missing screenshot in {folder}")
    if not (states[1]["lyrics"] and states[2]["queue_tab"] and states[3]["art_tab"]
            and [s["expanded"] for s in states] == [False, True, True, True, False]
            and all(b["progress"] > a["progress"] for a, b in zip(states, states[1:]))):
        raise RuntimeError(f"Invalid route in {folder}")
    (folder / "state.json").write_text(json.dumps(states, indent=2))


def run(binary, folder, data, size, seconds):
    env = check.profile(folder, data, "cinema", "downloads", "adaptive")
    env.pop("YTM_FAKE_FULLSCREEN")  # Exercise the real transition back to the library.
    env.update(YTM_SCRIPT=ROUTE, YTM_MEM="0.1")
    prefs = folder / "app.ron"
    prefs.write_text(json.dumps({**json.loads(prefs.read_text()), "rubioh_quiet": "1"}))
    expected = len(check.bench.COVERS) * 4 * size * size / 2**20
    trace = folder / "engine.log"
    with (folder / "app.log").open("w") as log, (folder / "samples.csv").open("w") as out:
        start = time.monotonic()
        app = subprocess.Popen([str(binary)], env=env, stdout=log, stderr=log)
        sample = None
        try:
            sample = subprocess.Popen([str(folder.parent / "sample"), str(app.pid), str(seconds * 10), "100"], stdout=out)
            # Time to the first memory probe with all eight textures. Resolution
            # is limited by the app's 100 ms probe and the next frame.
            while time.monotonic() - start < 5:
                if trace.is_file() and f"(loader {expected:.1f})" in trace.read_text():
                    break
                time.sleep(0.02)
            else:
                raise RuntimeError(f"Not all covers loaded in {folder}")
            ready = time.monotonic() - start
            if sample.wait(timeout=seconds + 5) or app.poll() is not None:
                raise RuntimeError(f"Sampler or player stopped in {folder}")
        finally:
            for process in (sample, app):
                if process is not None and process.poll() is None:
                    process.terminate()
                    process.wait(timeout=5)
    log = trace.read_text()
    validate(folder, log)
    sizes = [float(v) for v in re.findall(r"\(loader ([\d.]+)\)", log)]
    if expected not in sizes or any(s != expected for s in sizes[sizes.index(expected):]):
        raise RuntimeError(f"Texture set changed during playback in {folder}")
    with (folder / "samples.csv").open() as stream:
        samples = list(csv.DictReader(stream))
    if len(samples) != seconds * 10:
        raise RuntimeError(f"Incomplete samples in {folder}")
    mb = [float(s["footprint_MB"]) for s in samples]
    elapsed = [0.0] + [float(s["elapsed_s"]) for s in samples]
    cpu_ms = [10 * (end - begin) * float(s["cpu_pct"]) for begin, end, s in zip(elapsed, elapsed[1:], samples)]
    return dict(case=folder.name, ready_s=round(ready, 3), peak_MB=max(mb),
                loaded_MB=statistics.median(mb[29:48]), return_MB=statistics.median(mb[149:199]),
                end_MB=statistics.median(mb[-50:]), startup_cpu_ms=round(sum(cpu_ms[:48]), 1),
                idle_cpu_pct=round(sum(cpu_ms[149:]) / (10 * (elapsed[-1] - elapsed[149])), 3),
                textures_MiB=expected)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--rounds", default=3, type=int)
    parser.add_argument("--seconds", default=40, type=int)
    parser.add_argument("--large", action="store_true", help="Use 1024 px covers instead of 512 px")
    args = parser.parse_args()
    if args.rounds < 1 or not 20 <= args.seconds <= 420:
        parser.error("Choose at least one round and 20 to 420 seconds")
    root = args.output.resolve()
    root.mkdir(parents=True)
    art = root / "art"
    art.mkdir()
    phase1 = Path(check.__file__).parent
    subprocess.run(["clang", "-O2", str(phase1.parent / "phase0/sample.c"), "-o", str(root / "sample")], check=True)
    subprocess.run(["swiftc", "-O", str(phase1 / "covers.swift"), "-o", str(root / "covers")], check=True)
    subprocess.run([str(root / "covers"), str(art), *(["--large"] if args.large else []), *check.bench.COVERS], check=True)
    builds = [("REF", args.reference.resolve(strict=True)), ("NEW", args.candidate.resolve(strict=True))]
    handler = partial(SimpleHTTPRequestHandler, directory=str(art))
    with check.CoverServer(("127.0.0.1", 0), handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            data = check.fixtures(root, server.server_port)
            with (root / "results.csv").open("w", newline="") as stream:
                writer = None
                for i in range(args.rounds):
                    for tag, binary in builds:
                        row = run(binary, root / f"{tag}-{i+1}", data, 1024 if args.large else 512, args.seconds)
                        if writer is None:
                            writer = csv.DictWriter(stream, row.keys())
                            writer.writeheader()
                        writer.writerow(row)
                        stream.flush()
                        print(row, flush=True)
                    builds.reverse()
        finally:
            server.shutdown()


if __name__ == "__main__":
    main()
