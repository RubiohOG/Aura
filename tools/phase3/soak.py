"""One uninterrupted, muted macOS run. All inputs are scoped to a new test profile."""
import argparse
import csv
import hashlib
from functools import partial
from http.server import SimpleHTTPRequestHandler
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "phase1"))
import check

TOOLS = Path(check.__file__).resolve().parents[1]
# Restore the lyrics tab before leaving so every round starts on the same tab.
# Each pair of times is the full schedule and its shorter rehearsal.
ACTIONS = [(10, 8, "visit:settings"), (20, 13, "visit:downloads"), (26, 16, "k:n"),
           (27, 17, "cinema:1"), (46, 22, "k:q"), (61, 27, "k:q"), (74, 31, "k:l"),
           (75, 32, "cinema:0"), (76, 33, "k:n"), (78, 35, "mini:1"), (98, 43, "mini:0"),
           (102, 48, "minimize"), (174, 55, "restore")]
WINDOWS = [(4, 10, "downloads"), (12, 20, "settings"), (22, 26, "downloads"),
           (32, 46, "lyrics"), (51, 61, "queue"), (66, 74, "art"),
           (85, 98, "mini"), (107, 161, "background"), (166, 174, "trimmed"),
           (177, 180, "restored")]


class LocalArt(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def prepare(root, count, duration, port):
    # Reuse the local fixture metadata and line timings. Give each track its own
    # cover URI and let audio reach EOF naturally, including in the background.
    base, lyrics = check.fixtures(root, port)
    records = list(base.values())
    art = root / "art"
    art.mkdir()
    music = root / "music"
    clip = music / "clip.m4a"
    subprocess.run(["ffmpeg", "-v", "error", "-i", str(music / "tone.m4a"),
                    "-t", str(duration), "-c:a", "copy", str(clip)], check=True)
    index = {}
    for i in range(count):
        key = f"testtrack{i:02}"
        path = music / (key + ".m4a")
        shutil.copyfile(clip, path)
        stamp = 1797810000 - 120 * i
        os.utime(path, (stamp, stamp))
        size = 1024 if i % 2 else 512
        track = dict(records[i % len(records)]["track"], id=key, duration=duration,
                     thumbs=[dict(url=f"http://127.0.0.1:{port}/{key}.jpg", width=size, height=size)])
        index[key] = dict(track=track, path=str(path), duration_ms=duration * 1000)
    for parity, flags in enumerate(([], ["--large"])):
        subprocess.run([str(root / "draw"), str(art), *flags, *list(index)[parity::2]], check=True)
    return index, lyrics


def plan(cycles, pilot):
    steps = check.PLAY.rstrip(";").split(";")
    length = 60 if pilot else 180
    for i in range(cycles):
        for normal, short, action in ACTIONS:
            t = short if pilot else normal
            steps.append(f"{length*i+t}:{action}")
    total = length * cycles
    interval = 2 if pilot else 5
    for t in range(5, total + 11, interval):
        steps.append(f"{t}:probe:t{t}")
    return ";".join(steps), total + 12


def inspect_leaks(pid):
    # Inspection can suspend the player. Only run it after the last playback
    # observation, never during a timing or power measurement.
    report = subprocess.run(["/usr/bin/leaks", "--quiet", "--noContent", "--nostacks", str(pid)],
                            text=True, capture_output=True, timeout=30)
    summary = re.search(r"(\d+) leaks? for (\d+) total leaked bytes", report.stdout)
    if report.returncode not in (0, 1) or not summary:
        raise RuntimeError(f"Unable to read the leaks summary (exit {report.returncode})")
    # Keep only counts. Do not retain memory addresses or allocation contents.
    return dict(blocks=int(summary[1]), bytes=int(summary[2]),
                artwork_roots=len(re.findall(r"ROOT LEAK: <MPMediaItemArtwork\b", report.stdout)),
                image_roots=len(re.findall(r"ROOT LEAK: <NSImage\b", report.stdout)))


def run(binary, root, env, seconds, leaks=False):
    profile = root / "profile"
    with (root / "samples.csv").open("w") as out, (root / "stderr.log").open("w") as log:
        proc = subprocess.Popen([binary], env=env, stdout=log, stderr=log)
        sampler = None
        try:
            sampler = subprocess.Popen([str(root / "sample"), str(proc.pid), str(seconds)], stdout=out)
            print(f"Sampling PID {proc.pid} for {seconds} s", flush=True)
            until = time.monotonic() + seconds + 45
            while sampler.poll() is None:
                if proc.poll() is not None or time.monotonic() > until:
                    raise RuntimeError("Unexpected player exit or sampling timeout")
                time.sleep(0.5)
            if sampler.returncode or proc.poll() is not None:
                raise RuntimeError("Process counters or player stopped")
            if leaks:
                # The OS inspector can suspend audio. Record the boundary only
                # after both the measurement and the guard window have ended.
                boundary = (profile / "engine.log").stat().st_size
                found = inspect_leaks(proc.pid)
                (root / "leaks.json").write_text(json.dumps(dict(trace_bytes=boundary, **found), indent=2))
                print(found, flush=True)
        finally:
            for p in (sampler, proc):
                if p is not None and p.poll() is None:
                    p.terminate()
                    try:
                        p.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        p.kill()
                        p.wait()
    trace = (profile / "engine.log").read_text()
    probes = [json.loads(line.split("window-probe ", 1)[1])
              for line in trace.splitlines() if "window-probe {" in line]
    (root / "states.json").write_text(json.dumps(probes, indent=2))
    with (root / "samples.csv").open() as stream:
        samples = list(csv.DictReader(stream))
    if len(samples) != seconds or not probes or probes[-1]["elapsed_s"] < seconds - 6:
        raise RuntimeError("Missing samples or final window state")
    print(f"{len(samples)} samples, {len(probes)} window checks. Last track index {probes[-1]['index']}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--style", choices=("strip", "pill"), default="strip")
    parser.add_argument("--cycles", type=int, default=10)
    parser.add_argument("--pilot", action="store_true", help="Run a one-minute rehearsal")
    parser.add_argument("--leaks", action="store_true", help="Inspect this test process after sampling ends")
    args = parser.parse_args()
    cycles = 1 if args.pilot else args.cycles
    if not 1 <= cycles <= 20:
        parser.error("Choose between 1 and 20 cycles")
    root = args.output.resolve()
    root.mkdir(parents=True)
    binary = args.binary.resolve(strict=True)
    subprocess.run(["clang", "-O2", str(TOOLS / "phase0/sample.c"), "-o", str(root / "sample")], check=True)
    subprocess.run(["swiftc", "-O", str(TOOLS / "phase1/covers.swift"), "-o", str(root / "draw")], check=True)
    handler = partial(LocalArt, directory=str(root / "art"))
    with check.CoverServer(("127.0.0.1", 0), handler) as srv:
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        try:
            data = prepare(root, max(20, 6 * cycles + 4), 7 if args.pilot else 30, srv.server_port)
            profile = root / "profile"
            env = check.profile(profile, data, args.style, "downloads", "adaptive")
            env.pop("YTM_MINI", None)
            prefs = profile / "app.ron"
            prefs.write_text(json.dumps(dict(json.loads(prefs.read_text()), rubioh_quiet="1", rubioh_immersive="1")))
            script, seconds = plan(cycles, args.pilot)
            env.update(YTM_PROBE_RUBIOH="soak", YTM_SCRIPT=script, YTM_MEM="5")
            meta = dict(sha256=hashlib.sha256(binary.read_bytes()).hexdigest(), seconds=seconds,
                        pilot=args.pilot, cycles=cycles, style=args.style, script=script)
            (root / "plan.json").write_text(json.dumps(meta, indent=2))
            run(binary, root, env, seconds, args.leaks)
        finally:
            srv.shutdown()


if __name__ == "__main__":
    main()
