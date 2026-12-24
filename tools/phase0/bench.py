"""Reproduce the phase 0 measurements on macOS with an isolated, muted profile."""

import argparse
import concurrent.futures
import csv
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import threading
import time

ROOT = Path(__file__).resolve().parents[2]
ART = ROOT / "assets/themes/covers"
COVERS = ["dynamic-background", "sustain", "glassy-blur", "clarity-theme",
          "spinning-record", "apple-music", "fluent", "minimal"]
TITLES = ["Afterglow", "Red Horizon", "Dusk", "Norte", "Luz azul", "Halo", "Orilla",
          "Estela", "Medianoche", "Boreal", "Ritmo", "Cristal", "Órbita", "Nunca es tarde",
          "La última ola", "Vértigo", "Lunar", "Atlas", "Sobre el mar", "Vuelta a casa"]
VERSE = ["Sobre el mar de medianoche", "Cada ola guarda un nombre", "Una luz cruza la orilla",
         "Y la noche se hace azul", "Se dibuja en el agua", "La ciudad vuelve a respirar"]


def fixtures(out, port, duration=480):
    # The same AAC and original, line-timed test text for every repeat. No music account needed.
    music = out / "music"
    music.mkdir()
    tone = music / "tone.m4a"
    subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i",
                    f"sine=frequency=220:sample_rate=44100:duration={duration}", "-ac", "2",
                    "-c:a", "aac", "-b:a", "128k", str(tone)], check=True)
    index = {}
    for i, title in enumerate(TITLES):
        key = f"testtrack{i:02}"
        path = music / f"{key}.m4a"
        shutil.copyfile(tone, path)
        stamp = 1797810000 - 120 * i  # Keep the Downloads page in the same order.
        os.utime(path, (stamp, stamp))
        cover = f"http://127.0.0.1:{port}/{COVERS[i % len(COVERS)]}.jpg"
        track = dict(id=key, title=title, artists=[dict(name="Nilo")], album=dict(name="Horizons"),
                     duration=duration, thumbs=[dict(url=cover, width=256, height=256)])
        index[key] = dict(path=str(path), duration_ms=duration * 1000, track=track)
    lines = [dict(start=t * 1000, dur=min(3, duration - t) * 1000, text=VERSE[t // 3 % len(VERSE)], parts=[],
                  instrumental=False, translations=[], timed_roman=[]) for t in range(0, duration, 3)]
    lyrics = dict(lines=lines, sync="Line", provider="LocalSynced", language="es", songwriters=[])
    return index, json.dumps(dict(sources=[lyrics], tagged="local-synced"))


def transitions(directory, env):
    """Keep the capture after each peak measurement, so PNG encoding does not look like UI cost."""
    events = []
    # macOS can delay the first move of a background window. Warm up the switch
    # and verify the full-size window before recording three more cycles.
    mini = ["4", "5.5"]
    steps = ["1.5:c:310,204", "3:m:26,590", "6:s:warm", "7:s:start"]

    def step(t, label, action=None):
        events.append((t, label))
        if action:
            steps.append(f"{t}:{action}")
        else:
            steps.append(f"{t+0.15}:m:30,550")
            steps.append(f"{t+0.50}:m:26,590")
        steps.append(f"{t+1.9}:s:{label}")

    for i in range(3):
        t = 9 + 7 * i
        step(t, f"mini{i}")
        step(t + 3.5, f"main{i}")
        mini.extend([str(t), str(t + 3.5)])
    for i in range(3):
        t = 30 + 14 * i
        step(t, f"lyrics{i}", "k:l")
        step(t + 3.5, f"art{i}", "k:l")
        step(t + 7, f"queue{i}", "k:q")
        step(t + 10.5, f"back{i}", "k:n")
    (directory / "mini_style").write_text("pill")
    (directory / "events.json").write_text(json.dumps(events))
    # Keep now playing windowed here. The fake full-screen flag forces the
    # page to stay hidden even after closing the panel with N.
    env.update(YTM_MINI=",".join(mini), YTM_SCRIPT=";".join(steps))


def launch(binary, directory, mode, variant, data):
    directory.mkdir()
    index, lyrics = data
    (directory / "downloads.json").write_text(json.dumps(index))
    (directory / "lyrics").mkdir()
    for key in index:
        (directory / "lyrics" / f"{key}.json").write_text(lyrics)
    settings = dict(discord_enabled="0", anim_bg="0", reactive_bg="0", mini_lyrics="1",
                    auto_update="0", show_video="0", appearance="dark", mini_pinned="0")
    env = {k: v for k, v in os.environ.items() if not k.startswith("YTM_")}
    env.update(YTM_MUTE="1", YTM_MUSIC_DIR=str(directory.parent / "music"),
               YTM_SIZE="1240x780", YTM_PAGE="downloads", YTM_APPEARANCE="dark",
               YTM_THEME="aeri", YTM_BACKGROUND="1", YTM_DATA_DIR=str(directory),
               YTM_FPS_LOG="1", YTM_SCRIPT_DIR=str(directory),
               YTM_LOG=str(directory / "engine.log"), RUST_LOG="warn,ytm_rs=info")
    args = [str(binary)]
    if variant != "original":
        env["YTM_RUBIOH_GLASS"] = variant
    if mode == "transitions":
        transitions(directory, env)
    elif mode == "hidden":
        settings["autostart"] = "minimized"
        args.append("--autostart")
        env["YTM_SMOKE"] = "id:testtrack00,testtrack01"
    else:
        script = "1.5:c:310,204;3:m:26,590;"
        if mode == "mini":
            (directory / "mini_style").write_text("pill")
            env["YTM_MINI"] = "5"
        if mode == "full":
            script += "4:c:1208,740;" if variant == "original" else "4:c:1190,720;"
            env["YTM_FAKE_FULLSCREEN"] = "5.5"
        # Stop injecting frames before sampling. A script that stays active forces redraws.
        env["YTM_SCRIPT"] = script + "10.5:s:ready"
    (directory / "app.ron").write_text(json.dumps(settings))
    return subprocess.Popen(args, env=env)


def measure(out, data, case, *, run=None, seconds=120):
    binary, mode, variant = case
    directory = out / f"{variant}-{mode}"
    if run is not None:
        directory = out / f"{variant}-{mode}-{run}"
    process = launch(binary, directory, mode, "adaptive" if variant == "previous" else variant, data)
    try:
        if mode == "transitions":
            with (directory / "transitions.csv").open("w") as stream:
                subprocess.run([str(out / "sample"), str(process.pid), "720", "100"], stdout=stream, check=True)
            events = json.loads((directory / "events.json").read_text())
            if "testtrack00: playing" not in (directory / "engine.log").read_text():
                raise RuntimeError(f"Check playback in {directory}")
            if not all((directory / f"{label}.png").exists() for _, label in events):
                raise RuntimeError(f"Incomplete transition sequence in {directory}")
            print(f"{directory.name} captured. Inspect each screenshot before interpreting the peaks.")
            return
        time.sleep(15)
        log = (directory / "engine.log").read_text()
        if process.poll() is not None or "testtrack00: playing" not in log:
            raise RuntimeError(f"Check playback in {directory}")
        if run is not None:
            enabled = "playback bar experiment: Adaptive" in log
            if enabled != (variant != "original") or "gl: " not in log:
                raise RuntimeError(f"Unexpected bar or renderer in {directory}")
        if mode != "hidden" and not (directory / "ready.png").exists():
            raise RuntimeError(f"Missing screenshot in {directory}")
        periods = 3 if run is None else 1
        for i in range(periods):
            sample = directory / f"sample-{i}.csv"
            with sample.open("w") as stream:
                subprocess.run([str(out / "sample"), str(process.pid), str(seconds)], stdout=stream, check=True)
            with sample.open() as stream:
                rows = list(csv.DictReader(stream))
            ram = statistics.median(float(row["footprint_MB"]) for row in rows)
            cpu = statistics.mean(float(row["cpu_pct"]) for row in rows)
            power = sum(float(row["energy_mJ"]) for row in rows) / float(rows[-1]["elapsed_s"])
            print(f"{directory.name} {i+1}/{periods}   {ram:.1f} MB   {cpu:.2f}% CPU   {power:.1f} mW CPU", flush=True)
    finally:
        if process.poll() is None:
            process.terminate()
        try:
            process.wait(timeout=4)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("out", type=Path, help="New directory for this batch")
    parser.add_argument("suite", choices=["original", "adaptive", "bars", "transitions", "compare"])
    parser.add_argument("--reference", type=Path, help="Unmodified release binary")
    parser.add_argument("--previous", type=Path, help="Previous adaptive release for the serial comparison")
    parser.add_argument("--seconds", type=int, default=120, help="Sampling period for each serial run")
    args = parser.parse_args()
    if args.suite in ("bars", "transitions", "compare") and not args.reference:
        parser.error(f"{args.suite} requires --reference")
    if args.suite == "compare" and (not args.previous or args.seconds < 1):
        parser.error("compare requires --previous and a positive sampling period")
    if args.suite != "compare" and args.seconds != 120:
        parser.error("--seconds is specific to compare")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    subprocess.run(["clang", "-O2", str(Path(__file__).with_name("sample.c")), "-o", str(out / "sample")], check=True)
    binary = args.binary.resolve(strict=True)
    if args.suite == "compare":
        cases = [(args.reference.resolve(strict=True), "main", "original"),
                 (args.previous.resolve(strict=True), "main", "previous"),
                 (binary, "main", "adaptive")]
    elif args.suite == "transitions":
        cases = [(args.reference.resolve(strict=True), "transitions", "original"),
                 (binary, "transitions", "adaptive")]
    elif args.suite == "bars":
        cases = [(args.reference.resolve(strict=True), "main", "original")]
        cases.extend((binary, "main", v) for v in ("tint", "live", "adaptive"))
    else:
        cases = [(binary, mode, args.suite) for mode in ("main", "mini", "full", "hidden")]
    handler = partial(SimpleHTTPRequestHandler, directory=str(ART))
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        data = fixtures(out, server.server_port)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            if args.suite == "compare":
                # Each binary runs first, second and third once. Never measure
                # two players concurrently, and start with fresh caches every time.
                for i in range(len(cases)):
                    for case in cases[i:] + cases[:i]:
                        measure(out, data, case, run=i+1, seconds=args.seconds)
                return
            with concurrent.futures.ThreadPoolExecutor(len(cases)) as pool:
                list(pool.map(partial(measure, out, data), cases))
        finally:
            server.shutdown()


if __name__ == "__main__":
    main()
