"""Rehearse a Mac bundle replacement in a temporary directory with trusted local builds only."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tempfile
import uuid

BINARY = "Contents/MacOS/ytm-rs"


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def verify(app):
    subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
    plist = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    require(plist["CFBundleIdentifier"] == "com.rubioh.ytmusic", "Unexpected bundle identifier")
    require(plist["CFBundleExecutable"] == "ytm-rs", "Unexpected executable")
    require((app / "Contents/Resources/ytm-rs.icns").is_file(), "Missing icon")
    binary = app / BINARY
    require(os.access(binary, os.X_OK), "Not executable")
    return hashlib.sha256(binary.read_bytes()).hexdigest()


def smoke_test(app, root, simulate_lock=False):
    # A new profile for this run. No account, global media controls or audio.
    profile = root / "profile"
    log = root / "smoke.log"
    env = {k: v for k, v in os.environ.items() if not k.startswith("YTM_")}
    env.update(YTM_DATA_DIR=str(profile), YTM_MUSIC_DIR=str(root / "music"),
               YTM_BACKGROUND="1", YTM_MUTE="1", YTM_PAGE="downloads",
               YTM_LOG=str(log), RUST_LOG="warn,ytm_rs=info", YTM_PROBE_RUBIOH="1",
               YTM_SCRIPT_DIR=str(root), YTM_SCRIPT="2:s:opened;2.5:visit:settings;4:s:settings;5:q")
    if simulate_lock:
        env["YTM_SIMULATE_LOCKED"] = "1"
    subprocess.run([app / BINARY], env=env, cwd=root, check=True, timeout=35,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    states = [json.loads(line.split("window-probe ")[1])
              for line in log.read_text().splitlines() if "window-probe {" in line]
    require([s["shot"] for s in states] == ["opened", "settings"], "Missing launch checks")
    require(states[-1]["settings"], "Settings unavailable")
    for s in states:
        require(not s["playing"] and s["volume"] == 0 and not s["failed"], "Unexpected audio state")
        require(s.get("account_unavailable") is simulate_lock, "Unexpected Keychain state")
        require(s["adaptive"] and s["immersive"] and s["reduce_motion"], "Preferences lost")


def locked_playback(app, root):
    """Drive only the temporary app's own UI. No system input, real account or audible music."""
    profile = root / "limited"
    profile.mkdir()
    silent = root / "music" / "silence.m4a"
    subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "anullsrc=r=44100:cl=stereo",
                    "-t", "60", "-c:a", "aac", silent], check=True)
    track = dict(id="testtrack00", title="Afterglow", artists=[dict(name="Nilo")],
                 album=dict(name="Horizons"), duration=60, thumbs=[])
    record = dict(track=track, path=str(silent), duration_ms=60000)
    (profile / "downloads.json").write_text(json.dumps({track["id"]: record}))
    saved = dict(queue=[dict(track, id="testtrack01", title="Original Queue")],
                 index=0, position_ms=13000, duration_ms=60000)
    prefs = dict(autoplay="0", media_controls="0", discord_enabled="0", auto_update="0",
                 rubioh_adaptive="1", rubioh_immersive="1", rubioh_quiet="1",
                 session=json.dumps(saved), appearance="dark")
    (profile / "app.ron").write_text(json.dumps(prefs))
    env = {k: v for k, v in os.environ.items() if not k.startswith("YTM_")}
    env.update(YTM_DATA_DIR=str(profile), YTM_MUSIC_DIR=str(root / "music"), YTM_BACKGROUND="1",
               YTM_MUTE="1", YTM_PAGE="downloads", YTM_PROBE_RUBIOH="1", YTM_SIZE="1240x780",
               YTM_SCRIPT_DIR=str(root), YTM_SIMULATE_LOCKED="1", YTM_SAVE_SESSION="1",
               RUST_LOG="warn,ytm_rs=info")

    def launch(label, script):
        log = root / (label + ".log")
        env.update(YTM_SCRIPT=script, YTM_LOG=str(log))
        subprocess.run([app / BINARY], env=env, cwd=root, check=True, timeout=35,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        states = [json.loads(line.split("window-probe ")[1])
                  for line in log.read_text().splitlines() if "window-probe {" in line]
        require(states and all(s["volume"] == 0 for s in states), "Missing or unmuted probe")
        require(not list(profile.glob("*.secret*")), "Unencrypted credentials created")
        return states

    before, during, after = launch("listen", "1.1:s:open;1.5:c:307,153;2.2:m:26,590;"
                                            "4:s:music;4.5:c:866,36;6:s:account;7:q")
    require(before["progress"] == 13 and before["account_unavailable"], "Missing paused queue")
    require(during["playing"] and after["playing"] and after["progress"] > during["progress"]
            and after["settings"] and "playing the downloaded file" in (root / "listen.log").read_text(),
            "Download did not keep playing in Settings")
    retry, logout = launch("signout", "1.5:c:866,36;2.5:c:790,196;3.5:s:retry;4.5:c:790,278;6:s:logout;7:q")
    require(retry["progress"] == 13 and retry["queue_len"] == 1 and retry["account_unavailable"],
            "Temporary playback replaced the original queue")
    pending = profile / "google-session.pending"
    require(not logout["account_unavailable"] and pending.read_text() == "signed-out",
            "Sign-out not recorded")
    reopened, = launch("restart", "1.5:c:866,36;3:s:restart;4:q")
    require(not reopened["account_unavailable"] and pending.read_text() == "signed-out",
            "Pending sign-out lost on restart")


def fixture(app, step, nonce):
    result = subprocess.run([app / BINARY, "--aura-keychain-rehearsal", f"{step}:{nonce}"],
                            env={k: v for k, v in os.environ.items() if not k.startswith("YTM_")},
                            capture_output=True, check=True, timeout=20, text=True)
    require(result.stdout.strip() == "Aura Keychain rehearsal passed", "Missing fixture confirmation")


def rehearse(previous, candidate, root, *, keychain=False, simulate_lock=False):
    require(not (keychain and simulate_lock), "Choose either the signed or simulated check")
    if keychain:
        script = Path(__file__).resolve().parents[2] / "macos" / "aura_sign.py"
        subprocess.run([sys.executable, "-B", script, candidate, "--previous", previous], check=True)
    old_hash, new_hash = verify(previous), verify(candidate)
    require(old_hash != new_hash, "Two different builds are required")
    apps = root / "Applications"
    apps.mkdir()
    live = apps / previous.name
    installed = apps / candidate.name
    staged = root / "next" / candidate.name
    rollback = root / "previous" / previous.name
    rollback.parent.mkdir()
    shutil.copytree(previous, live)
    require(verify(live) == old_hash, "Old copy differs")
    shutil.copytree(candidate, staged)
    require(verify(staged) == new_hash, "New copy differs")

    # Work on a second disposable copy to prove the integrity check can fail.
    bad = root / "damaged" / candidate.name
    shutil.copytree(staged, bad)
    (bad / "Contents/Resources/ytm-rs.icns").write_bytes(b"damaged")
    rejected = subprocess.run(["codesign", "--verify", "--deep", "--strict", bad],
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    require(rejected.returncode != 0 and verify(live) == old_hash, "Damaged copy not rejected")

    profile = root / "profile"
    profile.mkdir()
    (root / "music").mkdir()
    prefs = dict(rubioh_adaptive="1", rubioh_immersive="1", rubioh_quiet="1",
                 media_controls="0", discord_enabled="0", auto_update="0", appearance="dark")
    (profile / "app.ron").write_text(json.dumps(prefs))
    marker = profile / "keep.txt"
    marker.write_text("test data")
    nonce = uuid.uuid4()
    if simulate_lock:
        (profile / "offline-playlists.json").write_text('{"login":"test","channels":{}}')
    try:
        if keychain:
            fixture(live, "create", nonce)
        live.rename(rollback)
        try:
            staged.rename(installed)
            if keychain:
                fixture(installed, "update", nonce)
            smoke_test(installed, root, simulate_lock)
            if simulate_lock:
                locked_playback(installed, root)
            require(verify(installed) == new_hash, "Unexpected binary after launch")
        finally:
            if installed.exists():
                installed.rename(staged)
            rollback.rename(live)
        if keychain:
            fixture(live, "verify", nonce)
        if simulate_lock:
            require((profile / "offline-playlists.json").read_text() == '{"login":"test","channels":{}}',
                    "Offline playlists changed while locked")
        require(not list(profile.glob("*.secret*")), "Unexpected credential file")
    finally:
        if keychain:
            fixture(previous, "remove", nonce)
    require(verify(live) == old_hash, "Rollback failed")
    require(marker.read_text() == "test data", "Profile lost")
    print(json.dumps(dict(previous=old_hash, candidate=new_hash, damaged_rejected=True,
                          settings_opened=True, preferences_preserved=True, rollback=True,
                          simulated_lock=simulate_lock, locked_playback=simulate_lock,
                          pending_logout=simulate_lock, keychain_round_trip=keychain)))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("candidate", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--keychain", action="store_true", help="Check signed builds with a unique dummy Keychain item")
    mode.add_argument("--simulate-lock", action="store_true", help="Debug build only, simulate an inaccessible Keychain")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="ytm-rehearsal-") as tmp:
        rehearse(args.previous.resolve(strict=True), args.candidate.resolve(strict=True), Path(tmp),
                 keychain=args.keychain, simulate_lock=args.simulate_lock)
