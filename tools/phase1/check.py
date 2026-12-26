"""Reproducible, muted Mac window checks. Test profiles never use a real account."""
import argparse
import json
import os
import shutil
from pathlib import Path
import subprocess
import sys
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "phase0"))
import bench

PLAY = "1.5:c:307,207;2.2:m:26,590;"
# At 1240 × 780 with a docked drawer, releases follow the five songs.
FIRST_TRACK = "c:301,192"
FIRST_RELEASE = "c:340,550"
SCROLL_TARGET = "m:540,490"


class CoverServer(ThreadingHTTPServer):
    # All eight covers can be requested together. A smaller listen backlog
    # can delay individual thumbnails until well after the warm-up.
    request_queue_size = 32


def routes():
    steps = PLAY
    now = 3
    for route in ("home", "discover", "album", "search", "artist", "playlist", "explore", "new-releases", "mood",
                  "library", "songs", "liked", "albums", "artists", "podcasts", "history",
                  "uploads", "downloads", "transfer", "jam", "settings"):
        delay = 4 if now < 35 else 1.5
        # In a signed-out feed, albums may be available only in Discover's
        # separate New Releases shelf. Open the first tile through the real UI.
        action = FIRST_RELEASE if route == "album" else f"visit:{route}"
        steps += f"{now}:{action};{now+delay-0.4}:s:{route};"
        now += delay
    return steps + f"{now}:q"


CASES = {
    "routes": routes(),
    "fresh": "5:s:default;6:q",
    "continuity": PLAY + (
        f"3.7:visit:discover;8:s:public;8.5:{FIRST_TRACK};19:s:started;20:k:l;"
        "22:d:637,678;22.5:m:760,678;22.8:u:760,678;34:s:seek;39:s:resume;"
        "40:c:670,720;51:s:next;115:s:minute;116:q"),
    "stream": PLAY + (
        f"3.7:visit:discover;8:s:public;8.5:{FIRST_TRACK};19:s:started;20:k:l;25:s:listening;"
        f"25.3:{SCROLL_TARGET};25.5:w:30;26.8:c:340,588;31:s:artist;32:q"),
    "persist": PLAY + "4:k:l;5:s:dock;5.5:r:760,480;6.5:k:q;7.5:s:overlay;8.5:close",
    "volume": PLAY + "3.5:c:620,720;4:s:pause;4.5:c:948,719;5:s:half;5.5:c:889,719;6:s:muted;7:q",
    "glass": PLAY + "4:s:start;4.5:m:479,409;5:w:7;6.5:s:scrolled;7:k:l;8.5:s:verse;10:k:q;11.5:s:queue;12:q",
    "sample": PLAY + "3.7:visit:discover;6:s:sample;6.5:k:l;8:s:lyrics;9:k:q;10:s:queue;11:q",
    "local": PLAY + f"3.7:visit:discover;6:s:offline;6.5:{FIRST_TRACK};9:s:played;10:q",
    "artists": PLAY + (
        f"3.5:visit:discover;4:k:q;4.7:r:1190,1050;5.5:m:8,580;7:s:overview;"
        "7.4:r:1530,1050;8:k:l;9.5:s:lyrics;10:r:1240,780;"
        f"11:{SCROLL_TARGET};11.3:w:48;12:m:8,580;13:s:bottom;13.5:c:700,626;14.6:s:opened;15.3:q"),
    "following": PLAY + (
        f"3.5:visit:discover;4.2:k:q;5:r:1450,900;6:{SCROLL_TARGET};6.3:w:48;7:m:8,580;8:s:artists;"
        "8.5:c:221,36;9.5:s:rail;10:c:150,36;11:s:open;11.5:d:249,360;12:m:283,360;"
        "12.3:u:283,360;13:s:resized;14:q"),
    "grid": PLAY + (
        f"3.5:visit:discover;4:m:8,580;5.5:s:queue;6:{FIRST_TRACK};7.5:k:q;"
        "9:s:closed;9.5:r:1450,900;11:s:wide;11.5:r:1920,1060;13:s:desktop;"
        "13.5:k:l;15:s:lyrics;15.5:r:1240,780;17:s:stacked;"
        f"17.5:{SCROLL_TARGET};17.7:w:30;18:m:8,580;19.4:s:artists;"
        f"19.7:{SCROLL_TARGET};20:w:-30;20.6:m:8,580;20.8:r:900,650;22:s:medium;22.5:r:760,480;24:s:small;"
        "24.5:k:q;26:s:overlay;26.5:k:q;27:r:1240,780;29:s:restored;30:q"),
    "cinema": PLAY + (
        "4:k:n;5.5:m:345,310;6.5:s:awake;10:s:idle;10.5:k:q;11.4:s:queue;"
        "15:s:quiet-queue;15.5:k:q;16.3:s:art;21.5:s:quiet-art;22:m:396,215;23:s:wake;24:q"),
    "controls": PLAY + (
        # Click above the rim, preview another position while paused at 25%,
        # then drag from below the rim and release outside it at 75%.
        "3.6:s:start;4:c:620,720;4.5:s:paused;4.7:c:331,670;5.3:s:quarter;5.5:m:850,670;"
        "5.9:s:hover;6.1:c:620,720;6.5:d:520,683;6.8:m:909,642;7.2:s:drag;"
        "7.4:u:909,642;8:s:seek;8.2:c:717,720;8.6:s:repeat;9:c:523,720;9.5:s:shuffle;"
        "10:c:523,720;10.5:c:670,720;12:s:warm;13:c:670,720;15:s:no-art;15.4:k:l;"
        "17:s:plain;17.4:c:670,720;20:s:empty;21:q"),
    "navigation": PLAY + (
        "3.5:c:528,36;4:t:qln;4.4:k:q;4.7:k:l;5:k:n;5.4:s:typing;6:k:Escape;"
        "6.4:c:528,36;6.8:t:music;7.2:k:Enter;10:s:results;10.4:m:518,337;10.7:w:6;"
        "12:s:scroll;12.5:k:n;14:s:expanded;14.5:k:n;16:s:back;17:q"),
    "narrow": PLAY + (
        "3.3:r:1200,780;4.5:s:usual;5:r:760,480;6.5:k:q;7.5:s:overlay;"
        "8:c:636,120;8.6:s:covered;9:k:Escape;9.25:s:deselected;9.55:k:Escape;10.2:s:closed;10.5:r:1200,780;12:s:restored;13:q"),
    "strip": PLAY + "4:s:start;7:s:strip;7.5:m:350,26;8.5:s:controls;9:m:720,550;9.2:s:left;12.1:s:fade;12.4:s:fading;12.8:s:rest;13.2:s:idle;15.9:s:trimmed;17.3:s:returning;18:m:46,20;19.4:s:restoring;21.5:s:back;22.5:q",
    "mini-next": PLAY + "4.0:k:l;4.6:s:first;8:s:mini;11.6:s:skipping;13.7:s:second;15.3:s:returning;16:m:46,20;17.4:s:restoring;19:s:back;19.7:q",
    "layout": PLAY + "4:s:queue;4.5:k:l;6:s:lyrics;6.5:r:900,650;8:s:medium;8.5:r:760,480;10:s:small;10.5:k:l;12:s:float;12.5:k:q;14:s:float-queue;14.5:k:Escape;15.5:r:1240,780;17:s:restored;17.5:k:n;19:s:expanded;19.5:k:n;21:s:back;22:q",
    "home-switch": (
        "3:s:initial;3.3:c:1160,84;5:s:overview;5.4:c:1170,84;6.7:s:feed;"
        "7:c:326,35;8.2:s:forward;8.5:c:287,35;9.8:s:back;"
        "10:c:92,626;11:c:326,35;12:s:settings;12.3:k:Escape;13.4:s:closed;"
        "13.7:r:760,480;15:c:688,85;16.5:s:compact;16.9:c:66,156;18.3:s:sidebar;19:q"),
    "home": "5:s:home;6:r:900,650;8:s:medium;9:r:760,480;11:s:small;12:q",
    "discover": PLAY + "4:visit:discover;7:s:discover;8:k:l;10:s:with-lyrics;11:r:900,650;13:s:medium;14:r:760,480;16:s:small;17:q",
    "mini": PLAY + "4:s:queue;7:s:mini;9:m:120,25;10:s:controls;10.5:m:650,510;10.8:s:left;13.2:s:fade;13.45:s:fading;13.7:s:rest;14:s:idle;15.9:s:trimmed;17.3:s:returning;18:m:46,20;19.4:s:restoring;21.5:s:back;22.5:q",
    "full": PLAY + "4:k:n;7:s:lyrics;8:k:q;10:s:queue;11:k:q;13:s:art;14:q",
    "restore": PLAY + "4:s:first;5:minimize;7:restore;9:s:fast;10:minimize;76:restore;79:s:slow;81:q",
}


def fixtures(out, port, duration=480):
    index, lyrics = bench.fixtures(out, port, duration)
    artists = ["Nilo", "Vela", "Mira", "Marin", "Orla", "Cairo", "Aren", "Lúa", "Siro", "Alma"]
    for i, record in enumerate(index.values()):
        artist = artists[i % len(artists)]
        record["track"]["artists"] = [{"name": artist, "id": f"UCtest{artist}"}]
    return index, lyrics


def sample(directory, index, mode):
    songs = [v["track"] for v in index.values()]

    def card(t, artist=False):
        a = t["artists"][0]
        target = {"Artist": a["id"]} if artist else {"Album": "MPREtest" + t["id"]}
        return dict(title=a["name"] if artist else t["title"], subtitle=a["name"],
                    thumbs=t["thumbs"], target=target, links=[a], round=artist)

    # Exercise the wide desktop layout without changing the benchmark fixture.
    recent = songs[1:4] if mode == "following" else songs[1:8] if mode == "grid" else songs[1:6]
    followed = [card(s, True) for s in songs[3:6]] if mode == "following" else []
    data = dict(recent=recent, followed=followed, artists=[card(s, True) for s in songs[:10]],
                albums=[card(s) for s in songs[6:12]])
    (directory / "discover-fixture.json").write_text(json.dumps(data))


def profile(directory, data, mode, page, material):
    directory.mkdir()
    index, lyrics = data
    if mode == "volume":
        # A digital zero file and a paused player, so testing the app slider stays silent.
        index = json.loads(json.dumps(index))
        silence = directory / "silent.m4a"
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "anullsrc=r=44100:cl=stereo",
                        "-t", "480", "-c:a", "aac", str(silence)], check=True)
        for i, (key, record) in enumerate(index.items()):
            path = directory / (key + ".m4a")
            shutil.copyfile(silence, path)
            stamp = 1797810000 - 120 * i
            os.utime(path, (stamp, stamp))
            record["path"] = str(path)
    if mode == "controls":
        index = json.loads(json.dumps(index))
        index["testtrack02"]["track"]["thumbs"] = []
        index["testtrack02"]["track"]["title"] = "Long name " * 22
    (directory / "downloads.json").write_text(json.dumps(index))
    (directory / "lyrics").mkdir()
    for key in index:
        (directory / "lyrics" / f"{key}.json").write_text(lyrics)
    if mode == "controls":
        plain = json.loads(lyrics)
        plain["sources"][0].update(sync="None", provider="LocalPlain")
        plain["tagged"] = "local-plain"
        (directory / "lyrics/testtrack02.json").write_text(json.dumps(plain))
        (directory / "lyrics/testtrack03.json").write_text(json.dumps(dict(sources=[])))
    (directory / "mini_style").write_text("strip" if mode == "strip" else "pill")
    settings = dict(discord_enabled="0", anim_bg="0", reactive_bg="0", mini_lyrics="1",
                    auto_update="0", show_video="0", appearance="dark", mini_pinned="0")
    if mode == "fresh":
        settings = {"discord_enabled": "0"}
    if mode == "persist":
        settings.update(rubioh_adaptive="1", rubioh_tint="0.5")
    if mode == "routes":
        settings["podcasts"] = "1"
    if mode in ("cinema", "strip", "mini", "mini-next", "grid", "following", "artists"):
        settings["rubioh_immersive"] = "1"
    (directory / "app.ron").write_text(json.dumps(settings))
    env = {k: v for k, v in os.environ.items() if not k.startswith("YTM_")}
    env.update(YTM_DATA_DIR=str(directory), YTM_MUSIC_DIR=str(directory.parent / "music"),
               YTM_APPEARANCE="dark", YTM_THEME="aeri", YTM_BACKGROUND="1", YTM_MUTE="1",
               YTM_SCRIPT_DIR=str(directory), YTM_FPS_LOG="1", YTM_PROBE_RUBIOH="1", YTM_PAGE=page, YTM_SIZE="1240x780",
               YTM_LOG=str(directory / "engine.log"), RUST_LOG="warn,ytm_rs=info",
               YTM_RUBIOH="1", YTM_RUBIOH_GLASS=material)
    if mode == "fresh":
        for key in ("YTM_THEME", "YTM_APPEARANCE", "YTM_RUBIOH", "YTM_RUBIOH_GLASS", "YTM_PAGE"):
            env.pop(key, None)
    if mode == "glass":
        env["RUST_LOG"] += ",ytm_rs::shader=trace,ytm_rs::ui::glass_bar=trace"
    if mode == "persist":
        env.pop("YTM_RUBIOH_GLASS", None)
    if mode in ("sample", "local", "grid", "following", "artists"):
        sample(directory, index, mode)
        env["YTM_DISCOVER_FIXTURE"] = mode
    if mode == "mini-next":
        # This hook repeats. Skip once before "second" and never again before "back".
        env["YTM_SKIP"] = "9.5"
    if mode in ("mini", "mini-next", "strip"):
        env["YTM_MINI"] = "5,14.4" if mode == "mini-next" else "5,16.4"
    if mode in ("full", "cinema"):
        env["YTM_FAKE_FULLSCREEN"] = "5"
    return env


def transport(trace):
    # A clock that advances after recovery does not prove uninterrupted playback.
    # Retain counts, not content IDs, account names or temporary URLs.
    return {
        "source_refused": trace.count("refused its stream"),
        "playback_interrupted": trace.count("playback interrupted at"),
        "hls_selected": " HLS segments from " in trace,
    }


def run(binary, out, mode, env, script):
    env["YTM_SCRIPT"] = script
    with (out / mode / "app.log").open("w") as log:
        subprocess.run([binary], env=env, stdout=log, stderr=log, check=True,
                       timeout=float(script.split(";")[-1].split(":")[0]) + 25)
    folder = out / mode
    missing = [v for v in script.split(";") if ":s:" in v and not (folder / (v.split(":")[-1]+".png")).is_file()]
    if missing:
        raise RuntimeError(f"Missing screenshots {missing}")
    trace = (folder/"engine.log").read_text()
    if mode in ("stream", "continuity"):
        (folder / "transport.json").write_text(json.dumps(transport(trace), indent=2))
    if script.startswith(PLAY) and "testtrack00: playing" not in trace:
        raise RuntimeError(f"Verify playback in {folder}")
    state = {s["shot"]: s for s in [json.loads(line.split("window-probe ")[1])
             for line in trace.splitlines() if "window-probe {" in line]}
    if state:
        (folder / "state.json").write_text(json.dumps(state, indent=2))
    print(mode, "captured", sorted(p.stem for p in folder.glob("*.png")), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("mode", nargs="+", choices=list(CASES))
    parser.add_argument("--reduced", action="store_true", help="Enable Reduce playback animations")
    parser.add_argument("--covers", action="store_true", help="Generate cold and warm album fixtures on macOS")
    parser.add_argument("--material", choices=["adaptive", "tint"], default="adaptive")
    parser.add_argument("--script", help="Override the case's input sequence")
    parser.add_argument("--page", help="Override the startup page")
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True)
    art = bench.ART
    if args.covers:
        art = out / "covers"
        art.mkdir()
        compiler = Path(__file__).with_name("covers.swift")
        subprocess.run(["swiftc", "-O", str(compiler), "-o", str(out / "draw-covers")], check=True)
        subprocess.run([str(out / "draw-covers"), str(art), *bench.COVERS], check=True)
    with CoverServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=str(art))) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            data = ({}, "{}") if set(args.mode) <= {"home-switch", "home", "fresh"} else fixtures(out, server.server_port)
            for mode in args.mode:
                env = profile(out / mode, data, mode, args.page or ("home" if mode == "home" else "downloads"), args.material)
                if mode == "home-switch":
                    env.pop("YTM_PAGE", None)
                if args.reduced:
                    prefs = out / mode / "app.ron"
                    prefs.write_text(json.dumps({**json.loads(prefs.read_text()), "rubioh_quiet": "1"}))
                binary = args.binary.resolve(strict=True)
                run(binary, out, mode, env, args.script or CASES[mode])
                if mode == "persist" and not args.script:
                    first = json.loads((out / mode / "state.json").read_text())
                    (out / mode / "engine.log").rename(out / mode / "before.log")
                    run(binary, out, mode, env, "1:r:1240,780;4:s:reopened;5:q")
                    path = out / mode / "state.json"
                    first.update(json.loads(path.read_text()))
                    path.write_text(json.dumps(first, indent=2))
        finally:
            server.shutdown()


if __name__ == "__main__":
    main()
