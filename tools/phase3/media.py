"""Count unreachable Now Playing artwork after local playback in isolated macOS profiles."""
import argparse
import csv
from functools import partial
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import threading
import time

from soak import TOOLS, LocalArt, check, inspect_leaks, prepare


def run(root, tag, binary, data, enabled, expected):
    folder = root / tag
    env = check.profile(folder, data, "cinema", "downloads", "adaptive")
    env.pop("YTM_FAKE_FULLSCREEN")
    prefs = folder / "app.ron"
    prefs.write_text(json.dumps(dict(json.loads(prefs.read_text()), media_controls=str(int(enabled)),
                                     rubioh_quiet="1")))
    env["YTM_SCRIPT"] = check.PLAY + "4:s:first;49:s:last"
    with (folder / "app.log").open("w") as log:
        player = subprocess.Popen([binary], env=env, stdout=log, stderr=log)
        try:
            until = time.monotonic() + 55
            while not (folder / "last.png").is_file():
                if player.poll() is not None or time.monotonic() > until:
                    raise RuntimeError(f"Missing final playback state for {tag}")
                time.sleep(0.1)
            time.sleep(0.5)
            trace = (folder / "engine.log").read_text()
            probes = [json.loads(line.split("window-probe ")[1])
                      for line in trace.splitlines() if "window-probe {" in line]
            if ([p["index"] for p in probes] != [0, expected] or
                    not all(p["playing"] and p["volume"] == 0 and p["art"] for p in probes)
                    or "media controls unavailable" in trace or "media controls attach failed" in trace):
                raise RuntimeError(f"Unexpected playback state for {tag}")
            return dict(case=tag, controls=int(enabled), changes=expected,
                        sha256=hashlib.sha256(binary.read_bytes()).hexdigest(), **inspect_leaks(player.pid))
        finally:
            if player.poll() is None:
                player.terminate()
            try:
                player.wait(5)
            except subprocess.TimeoutExpired:
                player.kill()
                player.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--previous", type=Path)
    args = parser.parse_args()
    root = args.output.resolve()
    root.mkdir(parents=True)
    subprocess.run(["swiftc", "-O", str(TOOLS / "phase1/covers.swift"), "-o", str(root / "draw")], check=True)
    with check.CoverServer(("127.0.0.1", 0), partial(LocalArt, directory=str(root / "art"))) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            short = prepare(root, 20, 3, server.server_port)
            # Same covers and layout in all profiles. Only the single-song
            # control leaves the full-length audio loaded for the entire run.
            long = json.loads(json.dumps(short[0]))
            for i, record in enumerate(long.values()):
                path = root / "music" / f"long{i:02}.m4a"
                shutil.copyfile(root / "music" / "tone.m4a", path)
                stamp = 1797810000 - 120 * i
                os.utime(path, (stamp, stamp))
                record.update(path=str(path), duration_ms=480000)
                record["track"]["duration"] = 480
            cases = [("one", args.binary, (long, short[1]), True, 0),
                     ("on", args.binary, short, True, 15), ("off", args.binary, short, False, 15)]
            if args.previous:
                cases.append(("previous", args.previous, short, True, 15))
            with (root / "media.csv").open("w") as stream:
                writer = None
                for item in cases:
                    row = run(root, *item)
                    if writer is None:
                        writer = csv.DictWriter(stream, row.keys())
                        writer.writeheader()
                    writer.writerow(row)
                    stream.flush()
                    print(row, flush=True)
        finally:
            server.shutdown()


if __name__ == "__main__":
    main()
