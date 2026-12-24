"""Measure an already playing Mac bundle. Never starts playback or changes power settings."""
import argparse
import csv
from datetime import datetime, timezone
import json
from pathlib import Path
import re
import subprocess
import tempfile
import time

BUNDLES = ("/Aura.app/Contents/MacOS/ytm-rs", "/YT Music by Rubioh.app/Contents/MacOS/ytm-rs")


def on_battery():
    # Keep only the source and charge level. The hardware identifier is unnecessary.
    text = subprocess.check_output(["pmset", "-g", "batt"], text=True)
    percent = re.search(r"(\d+)%;", text)
    if "Battery Power" not in text or not percent:
        raise SystemExit("Battery Power required. No settings have been changed.")
    return int(percent.group(1))


def player():
    listing = subprocess.check_output(["ps", "-ax", "-o", "pid=,comm="], text=True)
    matches = [int(s.split(maxsplit=1)[0]) for s in listing.splitlines() if s.endswith(BUNDLES)]
    if len(matches) != 1:
        raise SystemExit("Open exactly one copy of Aura.app.")
    return matches[0]


def run(mode, path, seconds):
    on_battery()
    pid = player()
    source = Path(__file__).resolve().parents[1] / "phase0" / "sample.c"
    with tempfile.TemporaryDirectory() as tmp:
        sampler = Path(tmp) / "sample"
        subprocess.run(["clang", "-O2", str(source), "-o", str(sampler)], check=True)
        print(f"Keep {mode} active. Sampling starts in 15 seconds.", flush=True)
        time.sleep(15)
        path.mkdir(parents=True, exist_ok=False)
        charge = on_battery()
        stamp = datetime.now(timezone.utc).isoformat()
        with (path / "samples.csv").open("w") as stream:
            proc = subprocess.Popen([str(sampler), str(pid), str(seconds)], stdout=stream)
            try:
                while True:
                    try:
                        result = proc.wait(timeout=10)
                        if result:
                            raise SystemExit("The player or the sampler stopped. Discard this session.")
                        break
                    except subprocess.TimeoutExpired:
                        on_battery()
            finally:
                if proc.poll() is None:
                    proc.terminate()
                    proc.wait()
        end = on_battery()
    with (path / "samples.csv").open() as stream:
        samples = list(csv.DictReader(stream))
    elapsed = float(samples[-1]["elapsed_s"])
    summary = dict(mode=mode, start_utc=stamp, power="battery", start_percent=charge,
                   end_percent=end, seconds=elapsed,
                   cpu_mW=sum(float(r["energy_mJ"]) for r in samples)/elapsed,
                   audible_checked=None, audio_dropouts=None, visual_stutters=None)
    (path/"summary.json").write_text(json.dumps(summary, indent=2))
    print("Record listening observations in summary.json. CPU power excludes the display and GPU.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["main", "full", "mini"])
    parser.add_argument("out", type=Path)
    parser.add_argument("--seconds", type=int, default=120)
    args = parser.parse_args()
    if args.seconds < 1:
        parser.error("--seconds must be positive")
    run(args.mode, args.out, args.seconds)
