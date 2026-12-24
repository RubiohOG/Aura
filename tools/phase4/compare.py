"""Compare two local Mac builds, alternating which one runs first in each mode."""
import argparse
import csv
from functools import partial
import hashlib
from http.server import SimpleHTTPRequestHandler
from pathlib import Path
import subprocess
import sys
import threading

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "phase1"))
import check
import measure


MODES = ("mini", "strip-quiet", "discover-wide", "discover-glass", "discover-lyrics",
         "compact", "full-quiet-lyrics", "full-queue", "full-art", "hidden")


class LocalArt(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--seconds", type=int, default=25)
    parser.add_argument("--track-seconds", type=int, default=480,
                        help="Test track duration including the 15 s warm-up (default 480)")
    parser.add_argument("--rounds", type=int, default=1)
    parser.add_argument("--modes", choices=MODES, nargs="+", default=MODES)
    args = parser.parse_args()
    if not 10 <= args.seconds <= 420 or args.rounds < 1:
        parser.error("Choose at least one round and 10 to 420 seconds")
    if not args.seconds + 25 <= args.track_seconds <= 480:
        parser.error("Use a track at least 25 seconds longer than the sample and at most 480 seconds long")
    if len(set(args.modes)) != len(args.modes):
        parser.error("Use --rounds to repeat measurements")
    builds = [("before", args.before.resolve(strict=True)), ("after", args.after.resolve(strict=True))]
    root = args.output.resolve()
    root.mkdir(parents=True)
    source = Path(check.bench.__file__).with_name("sample.c")
    for label, binary in builds:
        folder = root / label
        folder.mkdir()
        (folder / "sha256").write_text(hashlib.sha256(binary.read_bytes()).hexdigest() + "\n")
        subprocess.run(["clang", "-O2", str(source), "-o", str(folder / "sample")], check=True)

    handler = partial(LocalArt, directory=str(check.bench.ART))
    with check.CoverServer(("127.0.0.1", 0), handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            fixtures = {label: check.fixtures(root / label, server.server_port, args.track_seconds) for label, _ in builds}
            with (root / "samples.csv").open("w") as results:
                writer = None
                for n in range(args.rounds):
                    for i, mode in enumerate(args.modes):
                        visibility = set()
                        for label, binary in (builds if (n + i) % 2 == 0 else builds[::-1]):
                            row = measure.run(binary, root / label, fixtures[label], mode, n + 1,
                                              args.seconds, recommended=True, rendered=True)
                            row = dict(build=label, track_seconds=args.track_seconds, **row)
                            visibility.add(row["visibility"])
                            if writer is None:
                                writer = csv.DictWriter(results, fieldnames=row)
                                writer.writeheader()
                            writer.writerow(row)
                            results.flush()
                            print(row, flush=True)
                        if len(visibility) != 1:
                            raise RuntimeError(f"Different visibility reported by macOS, repeat {mode}")
        finally:
            server.shutdown()


if __name__ == "__main__":
    main()
