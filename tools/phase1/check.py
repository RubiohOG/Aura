"""Reproducible, muted Mac window checks. Test profiles never use a real account."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "phase0"))
import bench

PLAY = "1.5:c:295,200;2.2:m:26,590;"
CASES = {
    "layout": PLAY + "4:s:queue;4.5:k:l;6:s:lyrics;6.5:r:900,650;8:s:medium;8.5:r:760,480;10:s:small;10.5:k:l;12:s:float;12.5:k:q;14:s:float-queue;14.5:k:Escape;15.5:r:1240,780;17:s:restored;17.5:k:n;19:s:expanded;19.5:k:n;21:s:back;22:q",
    "home": "5:s:home;6:r:900,650;8:s:medium;9:r:760,480;11:s:small;12:q",
    "discover": PLAY + "4:c:46,151;7:s:discover;8:k:l;10:s:with-lyrics;11:r:900,650;13:s:medium;14:r:760,480;16:s:small;17:q",
    "mini": PLAY + "4:s:queue;7:s:mini;9:m:120,25;10:s:controls;11:m:650,510;14:s:idle;17:s:back;18:q",
    "full": PLAY + "4:k:n;7:s:lyrics;8:k:q;10:s:queue;11:k:q;13:s:art;14:q",
    "restore": PLAY + "4:s:first;5:minimize;7:restore;9:s:fast;10:minimize;76:restore;79:s:slow;81:q",
}


def fixtures(out, port):
    index, lyrics = bench.fixtures(out, port)
    artists = ["Nilo", "Vela", "Mira", "Marin", "Orla", "Cairo"]
    for i, record in enumerate(index.values()):
        artist = artists[i % len(artists)]
        record["track"]["artists"] = [{"name": artist, "id": f"UCtest{artist}"}]
    return index, lyrics


def profile(directory, data, mode, page, material):
    directory.mkdir()
    index, lyrics = data
    (directory / "downloads.json").write_text(json.dumps(index))
    (directory / "lyrics").mkdir()
    for key in index:
        (directory / "lyrics" / f"{key}.json").write_text(lyrics)
    (directory / "mini_style").write_text("pill")
    settings = dict(discord_enabled="0", anim_bg="0", reactive_bg="0", mini_lyrics="1",
                    auto_update="0", show_video="0", appearance="dark", mini_pinned="0")
    (directory / "app.ron").write_text(json.dumps(settings))
    env = {k: v for k, v in os.environ.items() if not k.startswith("YTM_")}
    env.update(YTM_DATA_DIR=str(directory), YTM_MUSIC_DIR=str(directory.parent / "music"),
               YTM_APPEARANCE="dark", YTM_THEME="aeri", YTM_BACKGROUND="1", YTM_MUTE="1",
               YTM_SCRIPT_DIR=str(directory), YTM_FPS_LOG="1", YTM_PAGE=page, YTM_SIZE="1240x780",
               YTM_LOG=str(directory / "engine.log"), RUST_LOG="warn,ytm_rs=info",
               YTM_RUBIOH="1", YTM_RUBIOH_GLASS=material)
    if mode == "mini":
        env["YTM_MINI"] = "5,15"
    if mode == "full":
        env["YTM_FAKE_FULLSCREEN"] = "5"
    return env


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
    if script.startswith(PLAY) and "testtrack00: playing" not in trace:
        raise RuntimeError(f"Verify playback in {folder}")
    print(mode, "OK", sorted(p.stem for p in folder.glob("*.png")), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("mode", nargs="+", choices=list(CASES))
    parser.add_argument("--material", choices=["adaptive", "tint"], default="adaptive")
    parser.add_argument("--script", help="Override the case's input sequence")
    parser.add_argument("--page", help="Override the startup page")
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True)
    with ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=str(bench.ART))) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            data = fixtures(out, server.server_port)
            for mode in args.mode:
                env = profile(out / mode, data, mode, args.page or ("home" if mode == "home" else "downloads"), args.material)
                run(args.binary.resolve(strict=True), out, mode, env, args.script or CASES[mode])
        finally:
            server.shutdown()


if __name__ == "__main__":
    main()
