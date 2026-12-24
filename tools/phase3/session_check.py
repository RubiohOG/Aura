"""Read-only macOS checks for Aura. Never open the session file or the Keychain."""
import argparse
from datetime import datetime
import json
import os
from pathlib import Path
import re
import stat
import subprocess


def boot_time():
    value = subprocess.check_output(["/usr/sbin/sysctl", "-n", "kern.boottime"], text=True)
    return int(re.search(r"sec = (\d+)", value).group(1))


def inspect_run(profile, boot):
    log = profile / "aeri.log"
    marker = profile / "google-session.format"
    session = profile / "google-session.enc"
    private = False
    if session.exists():
        info = session.lstat()
        private = (stat.S_ISREG(info.st_mode) and info.st_uid == os.getuid()
                   and stat.S_IMODE(info.st_mode) == 0o600 and info.st_size > 0)

    times = []
    writes = 0
    restored = False
    premium = None
    issues = 0
    with log.open(errors="replace") as events:
        for line in events:
            stamp = re.match(r"^\[(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)Z ", line)
            if not stamp:
                continue
            at = datetime.fromisoformat(stamp[1] + "+00:00")
            if at.timestamp() < boot:
                continue
            if "Google session restored from encrypted file" in line:
                restored = True
            if "Google session encrypted file updated" in line:
                writes += 1
            if "Google session refresh completed" in line:
                times.append(at)
            if "account has Premium: " in line:
                premium = "account has Premium: true" in line
            if any(msg in line for msg in ("Google session Keychain operation pending",
                                           "refreshing session cookies failed",
                                           "signed-in session no longer valid")):
                issues += 1

    gaps = [int((b - a).total_seconds()) for a, b in zip(times, times[1:])]
    # The format marker is created on migration. It is not rewritten on rotation.
    previous_boot = marker.is_file() and marker.stat().st_mtime < boot <= log.stat().st_birthtime
    return dict(private_file=private, restored=restored, premium=premium, errors=issues,
                pending=(profile / "google-session.pending").exists(), writes=writes,
                refresh_local=[t.astimezone().strftime("%H:%M:%S") for t in times],
                intervals_seconds=gaps, format_predates_boot=previous_boot)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--after-reboot", action="store_true")
    parser.add_argument("--two-cycles", action="store_true")
    args = parser.parse_args()
    profile = Path.home() / "Library/Application Support/yt-music-by-rubioh"
    result = inspect_run(profile, boot_time())
    print(json.dumps(result, indent=2))
    clean = (result["private_file"] and result["restored"] and result["premium"]
             and not result["errors"] and not result["pending"])
    if args.after_reboot:
        clean = clean and result["format_predates_boot"]
    if args.two_cycles:
        gaps = result["intervals_seconds"]
        clean = clean and any(599 <= a <= 660 and 599 <= b <= 660 for a, b in zip(gaps, gaps[1:]))
    return 0 if clean else 1


if __name__ == "__main__":
    raise SystemExit(main())
