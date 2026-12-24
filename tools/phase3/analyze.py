"""Validate the run and summarize like-for-like intervals without exporting engine logs."""
import argparse
import csv
from datetime import datetime
import json
from pathlib import Path
import re
from statistics import median

from soak import WINDOWS


def phase(t):
    # The boundary probe at 180 s is the last check of the previous round.
    local = t % 180 or 179.999
    return next((name for left, right, name in WINDOWS if left <= local < right), "other")


def check_state(s, mode, style):
    expected = dict(playing=True, buffering=False, failed=False, volume=0,
                    adaptive=True, immersive=True, reduce_motion=True)
    if mode != "other":
        background = mode in ("background", "trimmed")
        full = mode in ("lyrics", "queue", "art")
        mini = mode == "mini"
        expected.update(minimized=background, expanded=full, fullscreen=full, mini=mini,
                        route="settings" if mode == "settings" else "downloads")
        if not background:
            width, height = (1240, 780)
            if mini:
                width, height = (400, 112) if style == "strip" else (292, 58)
            expected.update(art=True, occluded=False, right_pt=40, width=width, height=height)
        if full:
            expected.update(lyrics=mode == "lyrics", queue_tab=mode == "queue", art_tab=mode == "art")
        if mode in ("lyrics", "mini"):
            expected.update(lyrics=True, timing="Line")
    return [f"{s['shot']} {k}={s.get(k)} expected {v}" for k, v in expected.items() if s.get(k) != v]


def write_csv(root, file, rows):
    with (root / file).open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0].keys())
        writer.writeheader()
        writer.writerows(rows)


def summarize(name, rows):
    ram = [s["footprint_MB"] for s in rows]
    seconds = sum(s["dt"] for s in rows)
    return dict(group=name, n=len(rows), median_MB=round(median(ram), 3),
                peak_MB=max(ram), min_MB=min(ram),
                cpu_pct=round(sum(s["cpu_pct"] * s["dt"] for s in rows) / seconds, 3),
                power_mW=round(sum(s["energy_mJ"] for s in rows) / seconds, 3),
                wakeups_s=round(sum(s["wakeups"] for s in rows) / seconds, 2))


def analyze(folder, output):
    meta = json.loads((folder / "plan.json").read_text())
    if meta["pilot"]:
        raise ValueError("The rehearsal uses a different schedule")
    n = meta["cycles"]
    duration = n * 180
    output.mkdir(parents=True)
    errors = []
    with (folder / "samples.csv").open() as stream:
        samples = []
        last = 0.0
        for i, record in enumerate(csv.DictReader(stream), 1):
            s = {k: float(v) for k, v in record.items()}
            dt = round(s["elapsed_s"] - last, 6)
            last = s["elapsed_s"]
            if abs(last - i) > 0.5 or dt <= 0:
                errors.append(f"Sample clock at {i} s")
            s.update(dt=dt, cycle=(i-1)//180+1 if i <= duration else 0,
                     mode=phase(i-0.5) if i <= duration else "tail")
            samples.append(s)
    if len(samples) != meta["seconds"]:
        raise ValueError("Incomplete sample series")
    write_csv(output, "samples.csv", samples)
    # Include transitions and the cold start in totals. Exclude the final guard.
    core = samples[:duration]
    rounds = [core[i:i+180] for i in range(0, duration, 180)]
    modes = sorted({s["mode"] for s in core})
    all_stats = [summarize("total", core)] + [
        summarize(m, [s for s in core if s["mode"] == m]) for m in modes]
    write_csv(output, "modes.csv", all_stats)
    write_csv(output, "cycles.csv", [summarize(i, rows) for i, rows in enumerate(rounds, 1)])
    write_csv(output, "series.csv", [dict(cycle=i, **summarize(m, [s for s in rows if s["mode"] == m]))
                                     for i, rows in enumerate(rounds, 1) for m in modes])
    states = json.loads((folder / "states.json").read_text())
    expected = list(range(5, duration+11, 5))
    if [s["shot"] for s in states] != [f"t{t}" for t in expected]:
        raise ValueError("Missing or repeated playback observations")
    if states[0]["index"] != 0:
        errors.append("Unexpected initial queue index")
    drift = []
    for t, s in zip(expected, states):
        mode = phase(t) if t <= duration else "downloads"
        s.update(mode=mode, delay_s=round(s["elapsed_s"] - t, 4))
        if abs(s["delay_s"]) > 1:
            errors.append(f"Late probe at {t} s")
        errors.extend(check_state(s, mode, meta["style"]))
    for a, b in zip(states, states[1:]):
        delta = b["index"] - a["index"]
        elapsed = b["elapsed_s"] - a["elapsed_s"]
        advanced = delta * 30 + b["progress"] - a["progress"]
        drift.append(abs(advanced - elapsed))
        if delta not in (0, 1) or advanced <= 0 or drift[-1] > 1:
            errors.append(f"Playback clock at {b['shot']} advanced {advanced:.3f} s in {elapsed:.3f} s")
    if states[-1]["index"] != n * 6:
        errors.append("Unexpected number of song changes at last check")
    write_csv(output, "states.csv", states)
    trace_bytes = (folder / "profile/engine.log").read_bytes()
    inspection = folder / "leaks.json"
    boundary = len(trace_bytes)
    if inspection.is_file():
        diagnostics = json.loads(inspection.read_text())
        boundary = diagnostics.pop("trace_bytes")
        if not 0 < boundary <= len(trace_bytes):
            raise ValueError("Invalid diagnostic boundary")
        after = trace_bytes[boundary:].decode()
        diagnostics.update(warnings=after.count(" WARN "), log_errors=after.count(" ERROR "))
        (output / "leaks.json").write_text(json.dumps(diagnostics, indent=2))
    trace = trace_bytes[:boundary].decode()
    for msg in ("panicked", "playback failed", "playback interrupted", "window-probe missing", "can't read"):
        if msg.encode() in trace_bytes or msg in (folder / "stderr.log").read_text():
            errors.append(msg)
    # These messages are emitted on draws, not periodically while minimized.
    # Preserve the log's one-second resolution without exporting dates or URIs.
    diagnostics = re.findall(r"^\[([\dT:-]+)Z [^\n]*?mem: (\d+) textures ([\d.]+) MB \(loader ([\d.]+)\); font atlas \d+x\d+; "
                             r"bytes ([\d.]+) MB, decoded ([\d.]+) MB; (\d+) audio buffers", trace, re.MULTILINE)
    if not diagnostics:
        raise ValueError("Missing texture and audio counters")
    keys = ("textures", "allocated_MiB", "covers_MiB", "encoded_MiB", "decoded_MiB", "audio_buffers")
    start = datetime.fromisoformat(diagnostics[0][0])
    cache = []
    for stamp, *values in diagnostics:
        second = round((datetime.fromisoformat(stamp) - start).total_seconds())
        cache.append(dict(approx_s=second, **dict(zip(keys, values))))
    write_csv(output, "cache.csv", cache)
    # Keep guard checks visible even when a diagnostic paused the process after the run.
    core_count = duration // 5
    report = dict(sha256=meta["sha256"], seconds=duration, cycles=n, style=meta["style"],
                  core_observations=core_count, core_changes=states[core_count-1]["index"],
                  core_max_clock_error_s=round(max(drift[:core_count-1]), 4),
                  observations=len(states), changes=states[-1]["index"], max_clock_error_s=round(max(drift), 4),
                  energy_J=round(sum(s["energy_mJ"] for s in core)/1000, 3),
                  warnings=trace.count(" WARN "), log_errors=trace.count(" ERROR "), issues=errors)
    (output / "result.json").write_text(json.dumps(report, indent=2))
    print(report)
    if errors or report["log_errors"]:
        raise SystemExit("Check the run before interpreting measurements")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    analyze(args.run, args.output)
