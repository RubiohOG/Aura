"""Verify captured window states. Does not require access to a music account."""
import argparse
import json
from pathlib import Path
import sqlite3
import subprocess

# Only expect what can be recovered from app state. Image quality is checked separately.
RULES = {
    "home-switch": {
        "initial": dict(route="home", can_back=False, can_forward=False, playing=False, queue_len=0),
        "overview": dict(route="discover", can_back=True, can_forward=False),
        "feed": dict(route="home", can_back=False, can_forward=True),
        "forward": dict(route="discover", can_back=True, can_forward=False),
        "back": dict(route="home", can_back=False, can_forward=True),
        "settings": dict(route="settings", can_back=True, can_forward=False),
        "closed": dict(route="home", can_back=False, can_forward=True),
        "compact": dict(route="discover", width=760),
        "sidebar": dict(route="home", width=760, can_back=False, can_forward=True, playing=False, queue_len=0),
    },
    "fresh": {"default": dict(custom=True, adaptive=False, home=True)},
    "home": {"home": dict(home=True, playing=False), "medium": dict(home=True, width=900),
             "small": dict(home=True, width=760, height=480)},
    "full": {"lyrics": dict(fullscreen=True, immersive=False, lyrics=True),
             "queue": dict(fullscreen=True, queue_tab=True), "art": dict(fullscreen=True, art_tab=True)},
    "continuity": {
        "started": dict(playing=True, queue_len=5, index=0, volume=0.0),
        "seek": dict(playing=True, index=0, lyrics=True, volume=0.0),
        "resume": dict(playing=True, index=0),
        "next": dict(playing=True, index=1, queue_len=5),
        "minute": dict(playing=True, index=1, volume=0.0),
    },
    "stream": {
        "public": dict(route="discover", playing=True),
        "started": dict(route="discover", playing=True, queue_len=5, index=0, volume=0.0),
        "listening": dict(route="discover", playing=True, panel="lyrics", queue_len=5, index=0),
        "artist": dict(route="artist", playing=True, index=0),
    },
    "persist": {
        "dock": dict(dock="lyrics", panel="lyrics"),
        "overlay": dict(dock="lyrics", panel="queue", overlay=True),
        "reopened": dict(dock="lyrics", adaptive=True, tint=0.5),
    },
    "volume": {"pause": dict(playing=False), "muted": dict(volume=0.0, playing=False)},
    "glass": {
        "start": dict(adaptive=True, panel="queue"),
        "scrolled": dict(adaptive=True, playing=True),
        "verse": dict(panel="lyrics", lyrics=True),
        "queue": dict(panel="queue", lyrics=False),
    },
    "layout": {
        "queue": dict(panel="queue", playing=True),
        "lyrics": dict(panel="lyrics", lyrics=True),
        "medium": dict(width=900, panel="lyrics"),
        "small": dict(width=760, height=480, panel="closed", lyrics=False),
        "float": dict(panel="lyrics", lyrics=True),
        "float-queue": dict(panel="queue", lyrics=False),
        "restored": dict(panel="lyrics", width=1240),
        "expanded": dict(expanded=True),
        "back": dict(expanded=False, panel="lyrics"),
    },
    "controls": {
        "start": dict(index=0, playing=True),
        "paused": dict(index=0, playing=False),
        "hover": dict(index=0, playing=False, expanded=False),
        "quarter": dict(index=0, playing=False, expanded=False),
        "drag": dict(index=0, playing=True, expanded=False),
        "seek": dict(index=0, playing=True, expanded=False),
        "shuffle": dict(shuffle=True),
        "warm": dict(index=1, art=True),
        "no-art": dict(index=2, art=False),
        "plain": dict(lyrics=True, timing="None"),
        "empty": dict(index=3, lyrics=True, timing=None),
    },
    "narrow": {
        "usual": dict(width=1200),
        "overlay": dict(width=760, panel="queue", index=0),
        "covered": dict(width=760, panel="queue", index=0),
        "deselected": dict(width=760, panel="queue", index=0),
        "closed": dict(width=760, panel="closed"),
        "restored": dict(width=1200, panel="queue"),
    },
    "discover": {
        "discover": dict(route="discover", more_home=False),
        "with-lyrics": dict(route="discover", panel="lyrics"),
        "small": dict(route="discover", width=760, panel="closed"),
    },
    "navigation": {
        "typing": dict(panel="queue", expanded=False),
        "results": dict(search=True),
        "expanded": dict(expanded=True, search=True),
        "back": dict(expanded=False, search=True),
    },
    "cinema": {
        "awake": dict(immersive=True, fullscreen=True, lyrics=True),
        "idle": dict(fullscreen=True, lyrics=True),
        "queue": dict(fullscreen=True, lyrics=False, queue_tab=True),
        "quiet-queue": dict(fullscreen=True, lyrics=False, queue_tab=True),
        "art": dict(fullscreen=True, art_tab=True),
        "quiet-art": dict(fullscreen=True, lyrics=False, art_tab=True),
        "wake": dict(fullscreen=True, playing=True),
    },
    "mini-next": {
        "first": dict(panel="lyrics", index=0),
        "mini": dict(mini=True),
        "second": dict(mini=True, index=1),
        "back": dict(panel="lyrics", mini=False, index=1, art=True),
    },
    "restore": {"fast": dict(playing=True), "slow": dict(playing=True, art=True)},
    "sample": {"sample": dict(route="discover", more_home=False), "lyrics": dict(lyrics=True)},
    "local": {"offline": dict(route="discover"), "played": dict(playing=True, index=0, queue_len=5)},
    "artists": {
        "overview": dict(route="discover", playing=True, panel="closed", width=1190, adaptive=True, immersive=True),
        "lyrics": dict(route="discover", panel="lyrics", width=1530),
        "bottom": dict(route="discover", panel="lyrics", width=1240),
        "opened": dict(route="artist", playing=True, index=0),
    },
    "following": {name: dict(playing=True, route="discover", panel="closed", width=1450)
                  for name in ("artists", "rail", "open", "resized")},
    "grid": {
        "queue": dict(route="discover", panel="queue", width=1240),
        "closed": dict(playing=True, panel="closed", queue_len=5, index=0),
        "wide": dict(width=1450, panel="closed", route="discover"),
        "desktop": dict(width=1920, panel="closed", route="discover"),
        "lyrics": dict(width=1920, panel="lyrics", lyrics=True),
        "stacked": dict(width=1240, panel="lyrics", scroll=0),
        "artists": dict(playing=True, panel="lyrics"),
        "medium": dict(width=900, panel="lyrics"),
        "small": dict(width=760, panel="closed"),
        "overlay": dict(width=760, panel="queue", overlay=True),
        "restored": dict(width=1240, panel="lyrics", scroll=0, queue_len=5),
    },
}
for name in ("mini", "strip"):
    RULES[name] = {
        "idle": dict(mini=True, playing=True),
        "trimmed": dict(mini=True, playing=True, index=0, art=True, lyrics=True, occluded=False, right_pt=40),
        "back": dict(mini=False, playing=True, index=0, art=True, panel="queue", width=1240, height=780, right_pt=40),
    }
RULES["routes"] = {name: dict(route=name, playing=True, index=0, failed=False)
                   for name in ("home", "discover", "search", "album", "artist", "playlist", "explore",
                                "new-releases", "mood", "library", "songs", "liked", "albums",
                                "artists", "podcasts", "history", "uploads", "downloads",
                                "transfer", "jam", "settings")}


def bright_pixels(path, width, height, regions):
    """Count bright control and text pixels at reference scale. Do not retain decoded frames."""
    gray = subprocess.check_output(["ffmpeg", "-v", "error", "-i", str(path),
        "-vf", f"scale={width}:{height}", "-pix_fmt", "gray", "-f", "rawvideo", "-"])
    if len(gray) != width * height:
        raise ValueError(f"Unexpected image size in {path.name}")
    return [sum(value > 198 for y in range(top, bottom)
                for value in gray[width * y + left:width * y + right])
            for left, top, right, bottom in regions]


def check_grid(folder):
    """Measure straight edges at logical resolution, away from antialiased corners."""
    problems = []
    # macOS can clamp the requested size to the available display.
    state = json.loads((folder / "state.json").read_text())
    # Each tuple records the sidebar width and the open drawer.
    if folder.name == "following":
        cases = [(shot, side, False) for shot, side in
                 (("artists", 236), ("rail", 100), ("open", 236), ("resized", 270))]
    else:
        cases = [("wide", 236, False), ("stacked", 236, True),
                 ("artists", 236, True), ("medium", 100, True),
                 ("small", 100, False), ("overlay", 100, True),
                 ("desktop", 236, False), ("lyrics", 236, True)]
    for shot, side, drawer in cases:
        width = round(state[shot]["width"])
        height = round(state[shot]["height"])
        pixels = subprocess.check_output(["ffmpeg", "-v", "error", "-i", str(folder / (shot + ".png")),
                                          "-vf", f"scale={width}:{height}", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])

        def color(x, y):
            i = (width * y + x) * 3
            return pixels[i:i + 3]

        def check(x, y, inside, threshold=4):
            delta = max(abs(a - b) for a, b in zip(color(x, y), color(6, 6)))
            if (delta > threshold) != inside:
                problems.append(f"{shot}: unexpected edge at ({x}, {y})")

        margin = 16
        left = side + 2 * margin
        right = width - margin - (340 if drawer else 0)
        bar = height - 88 - margin
        for x in [64] + ([width - 58] if drawer else []):
            for y in (margin, bar - margin):
                check(x, y - 1, y != margin)
                check(x, y, y == margin)
            # Ignore the soft shadow, but require the bright player rim.
            for y in (bar, height - margin):
                check(x, y - 1, y != bar, 20)
                check(x, y, y == bar, 20)
        for x in (margin, width - margin):
            check(x - 1, height - 60, x != margin, 14)
            check(x, height - 60, x == margin, 14)
        check(margin - 1, 100, False)
        check(margin, 100, True)
        check(margin + side - 3, 100, True)
        check(margin + side + 3, 100, False)
        # Sample the field before the overlay covers the end of the search row.
        search_x = left + 210
        check(search_x, margin - 1, False)
        check(search_x, margin, True)
        check(search_x, margin + 39, True)
        check(search_x, margin + 40, False)

        def spans(y, edges):
            for start, end in edges:
                for x, inside in ((start - 4, False), (start + 3, True), (end - 4, True), (end + 3, False)):
                    check(round(x), y, inside)

        half = (right - left - 20) / 2
        columns = [(left, left + half), (right - half, right)]
        if shot in ("wide", "desktop", "lyrics", "stacked"):
            start = left if shot == "stacked" else right - half
            tile = (right - start - 24) / 3
            covers = [(start + i * (tile + 12), start + i * (tile + 12) + tile) for i in range(3)]
            spans(200, [(left, right)] if shot == "stacked" else [columns[0], *covers])
            if shot == "stacked":
                spans(565, covers)
            if shot == "wide":
                spans(85, [(right - 100, right)])
                spans(715, columns)
        if shot == "artists":
            for i in range(5):
                spans(bar - margin - 33 - 66 * i, columns)
            for x in (left + 110, right - 110):
                check(x, bar - margin - 1, True)
                check(x, bar - margin, False)
    return problems


def visual_checks(folder):
    problems = []
    if folder.name == "controls":
        # The pointer can leave the line during a drag. Its marker and time
        # stay on the rim, then disappear once the pointer is away on release.
        for shot, x in (("hover", 850), ("drag", 909), ("seek", 909)):
            # Only sample the top of the dot so a bright cover cannot pass as a marker.
            dot, tip = bright_pixels(folder / f"{shot}.png", 1240, 780,
                                     [(x - 5, 671, x + 5, 676), (x - 44, 640, x + 44, 666)])
            if shot == "seek":
                if dot > 4 or tip > 20:
                    problems.append("Seek preview stayed visible after release")
            elif dot < 8 or tip < 50:
                problems.append(f"Missing timeline marker or time during {shot}")
    if folder.name in ("grid", "following"):
        problems.extend(check_grid(folder))
    if folder.name == "strip":
        # The playback disc disappears and text replaces it on the left.
        regions = [(245, 60, 358, 98), (108, 60, 198, 98)]
        playing, _ = bright_pixels(folder / "strip.png", 400, 112, regions)
        idle, verse = bright_pixels(folder / "idle.png", 400, 112, regions)
        if playing < 500 or idle >= playing * 0.6 or verse < 30:
            problems.append("Mini controls did not make way for a verse")
    if folder.name == "cinema":
        for shot in ("awake", "idle", "quiet-art", "quiet-queue", "wake"):
            top, bottom = bright_pixels(folder / (shot + ".png"), 1240, 780,
                                        [(800, 0, 1210, 63), (320, 690, 960, 748)])
            if shot in ("awake", "wake"):
                if top < 100 or bottom < 50:
                    problems.append(f"Missing controls in {shot}")
            elif top > 25 or bottom > 25:
                problems.append(f"Controls are still visible in {shot}")
    return problems


def audit(folder):
    failures = []
    if not (folder / "state.json").is_file():
        return ["Missing window probes"]
    state = json.loads((folder/"state.json").read_text())
    mode = folder.name
    if mode not in RULES or not state:
        return ["Missing test rules or state"]
    for shot, expected in RULES[mode].items():
        if shot not in state:
            failures.append(f"{shot} missing")
            continue
        row = state[shot]
        for k, v in expected.items():
            if k not in row or row[k] != v:
                failures.append(f"{shot}.{k} expected {v}, found {row.get(k)}")
    if failures:
        return failures
    if mode in ("mini", "strip") and not state["idle"]["progress"] < state["trimmed"]["progress"] < state["back"]["progress"]:
        failures.append("Playback stopped during the mini player round trip")
    if mode == "grid" and state["artists"]["scroll"] <= state["stacked"]["scroll"]:
        failures.append("Could not reach the bottom of Discover with a docked panel")
    if mode == "continuity":
        if state["seek"]["progress"] < 45 or state["resume"]["progress"] - state["seek"]["progress"] < 3:
            failures.append("Playback did not resume after seeking in the stream")
        if state["minute"]["progress"] - state["next"]["progress"] < 60:
            failures.append("The next recommendation did not advance for a minute")
    if mode == "stream" and state["listening"]["progress"] - state["started"]["progress"] < 4:
        failures.append("No steady playback after selecting a recommendation")
    if mode == "controls":
        if abs(state["quarter"]["progress"] - state["hover"]["progress"]) > 0.1:
            failures.append("Preview changed the playback position")
        if abs(state["quarter"]["progress"] - 120) > 1:
            failures.append("Click above the player missed the quarter mark")
        if abs(state["drag"]["progress"] - 120) > 3:
            failures.append("Dragging committed the seek before release")
        if abs(state["seek"]["progress"] - 360) > 2:
            failures.append("Dragging outside the player missed the three-quarter mark")
        if state["start"]["repeat"] == state["repeat"]["repeat"]:
            failures.append("Repeat did not advance")
    if mode == "volume" and not 0.25 < state["half"]["volume"] < 0.75:
        failures.append("Volume slider did not reach its middle")
    if mode == "navigation":
        if state["scroll"]["scroll"] < 1 or abs(state["scroll"]["scroll"]-state["back"]["scroll"]) > 3:
            failures.append("Search scroll was lost or never moved")
    if mode == "restore" and state["slow"]["progress"] - state["fast"]["progress"] < 60:
        failures.append("Playback did not progress for a minute")
    db = (folder/"history.db").resolve()
    if db.is_file():
        with sqlite3.connect(db.as_uri() + "?mode=ro") as connection:
            if connection.execute("select count(*) from plays").fetchone()[0]:
                failures.append("A test play was recorded")
    for caption in state:
        if not (folder / f"{caption}.png").is_file():
            failures.append(f"{caption} has no screenshot")
    if not failures:
        failures.extend(visual_checks(folder))
    return failures


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folders", type=Path, nargs="+")
    ok = True
    for folder in parser.parse_args().folders:
        issues = audit(folder)
        detail = folder / "transport.json"
        note = ""
        if detail.is_file():
            metrics = json.loads(detail.read_text())
            note = f" ({metrics['playback_interrupted']} playback interruptions in log)"
        print(folder.name, "OK" + note if not issues else issues)
        ok &= not issues
    raise SystemExit(0 if ok else 1)
