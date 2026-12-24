"""Local Apple Development signing checks. Never import or export a signing key."""
import argparse
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tempfile

BUNDLE = "com.rubioh.ytmusic"
FIELDS = ("RUBIOH_SIGN_IDENTITY", "RUBIOH_TEAM_ID")


def output(*args):
    return subprocess.check_output(args, stderr=subprocess.STDOUT, text=True)


def check(condition, reason):
    if not condition:
        raise ValueError(reason)


def signing_settings():
    # Keep overrides together. A partial override must never select a different team.
    if any(key in os.environ for key in FIELDS):
        check(all(key in os.environ for key in FIELDS), "Set both signing variables together.")
        return {key: os.environ[key] for key in FIELDS}

    path = Path.home() / ".config" / "aura" / "signing.env"
    info = path.lstat()
    check(stat.S_ISREG(info.st_mode) and info.st_uid == os.getuid() and not info.st_mode & 0o022,
          "Use a signing.env file owned by you and writable only by you.")
    # Parse the two public identifiers as data. Never execute the file as shell code.
    values = {}
    for line in path.read_text(encoding="ascii").splitlines():
        key, sep, value = line.strip().removeprefix("export ").partition("=")
        check(sep and key in FIELDS and key not in values, "Invalid entry in signing.env.")
        values[key] = value
    check(len(values) == len(FIELDS), "Both signing identifiers are required in signing.env.")
    return values


def expected_team(settings):
    team = settings["RUBIOH_TEAM_ID"]
    check(re.fullmatch("[A-Z0-9]{10}", team), "Set RUBIOH_TEAM_ID to the expected Apple team.")
    return team


def identity():
    settings = signing_settings()
    fingerprint = settings["RUBIOH_SIGN_IDENTITY"].upper()
    check(re.fullmatch("[0-9A-F]{40}", fingerprint),
          "Set RUBIOH_SIGN_IDENTITY to a valid Apple Development identity fingerprint.")
    expected_team(settings)
    lines = output("/usr/bin/security", "find-identity", "-v", "-p", "codesigning").splitlines()
    matches = [line for line in lines if re.match(
        rf'^\s*\d+\)\s+{fingerprint}\s+"Apple Development: ', line)]
    check(len(matches) == 1, "The selected Apple Development identity is missing or ambiguous.")
    return fingerprint


def verify(app):
    team = expected_team(signing_settings())
    output("/usr/bin/codesign", "--verify", "--deep", "--strict", app)
    info = output("/usr/bin/codesign", "-dvv", app).splitlines()
    check(f"Identifier={BUNDLE}" in info and f"TeamIdentifier={team}" in info,
          "Unexpected application identifier or team.")
    check(any(line.startswith("Authority=Apple Development: ") for line in info),
          "Apple Development signature required.")
    requirement = f'identifier "{BUNDLE}" and anchor apple generic and certificate leaf[subject.OU] = "{team}"'
    output("/usr/bin/codesign", "--verify", "-R", "=" + requirement, app)


def compatible(first, second):
    verify(first)
    verify(second)
    with tempfile.TemporaryDirectory() as work:
        for index, (source, target) in enumerate(((first, second), (second, first))):
            path = Path(work) / f"{index}.req"
            output("/usr/bin/codesign", "--display", "-r", path, source)
            rules = [s.removeprefix("designated => ") for s in path.read_text().splitlines()
                     if s.startswith("designated => ")]
            check(len(rules) == 1 and rules[0].strip(), "Missing designated requirement.")
            path.write_text(rules[0])
            output("/usr/bin/codesign", "--verify", "-R", path, target)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path, nargs="?")
    parser.add_argument("--previous", type=Path)
    args = parser.parse_args()
    if not args.app:
        print(identity())
    elif args.previous:
        compatible(args.previous, args.app)
    else:
        verify(args.app)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"Signing check failed: {error}")
