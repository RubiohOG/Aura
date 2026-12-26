"""Replay Aura navigation in isolated, muted windows on macOS.

Run with a debug executable and a fresh output directory for the Library fixtures.
Pass --public to use signed-out Home and search metadata with the debug build.
Only the local, digitally silent Downloads fixture is ever played.
"""
import argparse
import json
import sys
import threading
from functools import partial
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "phase2"))
import views
from views import check

LIBRARY = ("1.1:visit:sample-liked;1.8:c:82,155;3.6:c:86,240;4.6:c:914,95;5:t:Late;"
           "5.9:s:filtered;6.1:a:1;6.3:k:ArrowLeft;6.5:a:0;7:s:editing;")
SHELF = "1.1:visit:sample-home;2.2:m:295,390;2.4:w:9;3.65:s:before;"
SCRIPTS = {
    "carousel": SHELF + "4:c:1164,110;5.1:s:middle;5.4:c:1164,110;6.5:m:290,310;6.9:s:end;"
                        "7.4:r:1710,780;8.8:s:wide;9.2:r:1240,780;10.7:s:original;11:q",
    "visits": SHELF + "4:c:1164,110;5.2:m:290,310;5.6:s:first;6:c:89,402;7.2:c:85,160;"
                      "8.5:c:1123,110;9.8:m:277,338;10.2:s:second;10.6:cmd:OpenBracket;"
                      "11.7:cmd:OpenBracket;13.2:s:back;13.5:cmd:CloseBracket;"
                      "14.5:cmd:CloseBracket;15.8:s:forward;16.3:q",
    "partial": SHELF + "4:c:1164,110;5.3:m:290,310;5.7:s:moved;6:visit:sample-home-partial;"
                       "7.4:s:first;7.9:visit:sample-home-finish;9.5:s:full;9.9:visit:sample-home-partial;"
                       "11.1:s:shrink;11.5:m:290,310;11.8:w:-3;13.2:s:manual;"
                       "13.8:visit:sample-home-finish;15.3:s:stayed;15.8:q",
    "shelves": SHELF + "4:c:89,402;5.4:s:downloads;5.8:r:1720,780;7:s:away;7.4:cmd:OpenBracket;"
                       "8.2:m:291,380;8.85:s:wide;9.2:r:1240,780;10.65:s:returned;"
                       "11:m:650,209;11.4:pad:380,12;12.6:s:side;13:pad:10,210;14.5:s:down;15:q",
    "reload": SHELF + "4:c:1164,110;5.3:m:290,310;5.7:s:moved;6:visit:sample-home-offline;7.2:s:kept;"
                      "7.5:visit:sample-home-reordered;8.9:s:reordered;9.2:visit:sample-home-late;"
                      "10.5:s:late;10.9:visit:sample-home-more;12.2:s:more;12.6:q",
    "credits": check.PLAY + "3.1:k:q;3.5:visit:sample-artist;4:visit:sample-explore;5.5:s:explore;"
                            "5.9:c:302,242;7.1:s:linked;7.6:cmd:OpenBracket;8.8:s:back;"
                            "9.1:visit:sample-album;9.6:visit:sample-search;10.8:s:search;"
                            "11.1:c:308,523;12.5:s:album;12.9:c:280,486;14.2:s:artist;"
                            "14.6:cmd:OpenBracket;15.8:s:album2;16.3:cmd:OpenBracket;17.6:s:search2;"
                            "17.9:c:120,730;19:s:player;19.4:visit:sample-albums;20.6:s:library;"
                            "21:c:279,460;22.2:s:byline;22.6:visit:sample-home;23.9:s:home;"
                            "24.3:c:371,420;25.6:s:credit;26:q",
    "library": LIBRARY + "7.4:c:590,152;8.6:s:albums;9:cmd:OpenBracket;10.2:s:back;"
                         "10.6:cmd:CloseBracket;11.8:s:forward;12.1:cmd:OpenBracket;"
                         "13.3:c:490,149;14.5:s:branch;14.9:q",
    "sidebar": LIBRARY + "7.4:c:87,323;8.6:s:albums;9:c:287,36;10.2:s:back;"
                         "10.6:c:326,35;11.8:s:forward;12.2:q",
    "compact": "1.1:visit:sample-liked;1.9:c:81,159;3.65:c:89,239;4.15:r:760,480;"
               "5.4:s:library;5.8:c:461,150;7.2:s:albums;7.7:c:190,34;9.6:s:back;10:q",
    "covers": "1.2:visit:sample-albums;2.65:m:670,425;2.85:w:8;4.7:s:before;5:r:800,600;"
              "6.6:s:narrow;7:r:1240,780;8.5:s:after;9:q",
    "settings": check.PLAY + "3:k:q;3.4:c:89,196;4.1:m:8,312;5.7:c:99,626;6.75:c:615,35;"
                             "7.15:t:glass;7.85:s:filter;8.1:a:1;8.3:k:ArrowLeft;8.5:a:0;9:s:editing;"
                             "9.3:c:1187,721;9.8:m:7,550;10.9:s:player;11.3:k:Escape;12.45:s:back;"
                             "13:k:Escape;14:s:cleared;14.3:k:Escape;15.3:s:closed;15.7:q",
    "filters": "2.1:c:88,200;3.5:c:90,160;5.5:s:home;5.95:c:289,138;8.2:s:first;"
               "8.7:c:375,140;11:s:second;11.3:m:290,276;11.6:w:6;13:s:pos;13.4:c:366,37;"
               "15.8:s:refreshed;16.3:cmd:OpenBracket;18.7:s:back;19.1:cmd:OpenBracket;"
               "21.7:s:base;22.2:cmd:CloseBracket;24.8:s:forward;25.3:c:289,138;27.7:s:clear;28.2:q",
    "home": "3.3:m:541,274;3.65:w:9;5:s:below;5.4:c:88,197;6.8:s:explore;7.2:cmd:OpenBracket;"
            "8.5:s:back;9:cmd:CloseBracket;10.2:s:forward;10.6:a:1;10.7:k:ArrowLeft;10.9:a:0;"
            "12:s:revisit;12.3:c:80,156;13.6:s:top;14:c:1160,84;15.6:s:discover;16:q",
    "search": "2.1:c:566,36;2.5:t:Daft Punk;3.3:k:Enter;5.8:s:results;6.3:c:994,35;6.75:c:545,34;"
              "7.2:t:Justice;8.6:s:draft;9:a:1;9.2:k:ArrowLeft;9.4:k:ArrowRight;9.6:a:0;"
              "10.4:s:editing;10.7:k:Escape;11.8:s:first;12.2:k:Escape;13.5:s:cancel;14:q",
    "scopes": "1.1:visit:sample-search-scopes;2.5:c:576,36;3.5:s:choices;3.9:c:877,301;4.8:s:library;"
              "5.25:c:575,35;6.25:s:choices2;6.6:c:992,160;7.5:s:uploads;8:c:1204,86;9:s:clear;"
              "9.5:cmd:OpenBracket;10.5:s:back;11:cmd:CloseBracket;12.1:s:forward;12.7:c:994,35;"
              "13.7:s:empty;14.1:c:866,98;15:s:dest;15.3:t:Nilo;16.3:s:draft;16.8:k:Enter;18:s:entered;18.3:q",
    "categories": "1.2:visit:sample-search;2.9:s:overview;3.3:c:1180,404;4.35:s:albums;"
                  "4.7:m:561,398;4.95:w:5;6.3:s:scrolled;6.7:c:351,84;7.6:s:songs;"
                  "7.9:m:591,412;8.1:w:3;9.4:s:list;9.8:c:516,84;11:s:restored;"
                  "11.3:cmd:OpenBracket;12.5:s:back;12.9:cmd:CloseBracket;14:s:forward;"
                  "14.4:c:440,85;15.4:s:artists;15.8:c:611,85;16.9:s:playlists;17.2:c:705,85;"
                  "18.4:s:videos;18.8:c:289,85;20:s:all;20.3:q",
    "empty": "1.1:visit:sample-search-scopes;2.5:c:576,36;3.8:c:877,301;4.8:c:705,85;"
             "6:s:restricted;6.4:c:748,445;7.6:s:broader;8:c:748,445;9.2:s:overview;"
             "9.6:cmd:OpenBracket;10.8:s:back;11.1:q",
    "grid": check.PLAY + "3.1:k:q;3.4:c:498,36;3.7:t:Daft Punk;4.3:k:Enter;6.75:c:521,85;"
                         "7.7:m:584,417;8:w:11;9.5:s:before;9.9:k:q;11.2:s:queue;11.6:k:l;"
                         "12.8:s:lyrics;13.2:k:q;14.55:s:again;14.9:k:q;16.1:s:after;"
                         "16.6:c:90,196;17.8:r:760,480;19.2:c:191,34;20.8:s:narrow;"
                         "21.2:r:1240,780;22.8:s:wide;23.1:c:220,36;24.5:s:rail;"
                         "25:c:150,36;26.5:s:restored;27:q",
}
SHELF_CASES = ("carousel", "visits", "partial", "shelves", "reload")
FIXTURES = SHELF_CASES + ("credits", "library", "sidebar", "compact", "covers", "scopes", "categories", "empty")
PUBLIC = ("home", "search", "grid", "filters")


def verify(case, shots):
    def require(ok, message):
        if not ok:
            raise RuntimeError(f"{case}: {message}")

    def expect(shot, **wanted):
        for key, value in wanted.items():
            got = shots[shot][key]
            require(value == got, f"{shot}.{key}: expected {value}, got {got}")

    def same(a, b):
        require(abs(shots[a]["scroll"] - shots[b]["scroll"]) < 1, f"scroll changed from {a} to {b}")

    for shot in shots:
        require(shots[shot].get("occluded") is not True, f"{shot} was occluded, repeat the run")
        expect(shot, volume=0, custom=True, immersive=True, adaptive=True, reduce_motion=True,
               playing=case in ("settings", "grid", "credits"), failed=False)
    if case in ("library", "sidebar", "compact"):
        expect("albums", route="albums")
        expect("back", route="library", can_forward=True)
        if case == "compact":
            expect("back", width=760, height=480)
            return
        for shot in ("filtered", "editing", "back"):
            expect(shot, route="library", filtered=True)
        expect("forward", route="albums")
        if case == "library":
            expect("branch", route="liked", can_forward=False)
    if case == "carousel":
        expect("middle", moved_columns=[4])
        for shot in ("end", "wide", "original"):
            expect(shot, route="home", moved_columns=[6], grid_index=1)
        same("end", "original")
    if case == "visits":
        for shot in ("first", "back", "second", "forward"):
            expect(shot, route="home", moved_columns=[4] if shot in ("first", "back") else [])
            same("first", shot)
        expect("back", can_forward=True)
        expect("forward", can_forward=False)
    if case == "shelves":
        expect("before", grid_index=1, moved_columns=[])
        expect("wide", route="home", grid_index=1, width=1720)
        require(abs(shots["before"]["scroll"] - shots["wide"]["scroll"] - 256) < 1,
                "folding Listen again moved the next shelf")
        same("before", "returned")
        same("returned", "side")
        require(len(shots["side"]["moved_columns"]) == 1, "horizontal gesture missed its shelf")
        expect("down", route="home", moved_columns=shots["side"]["moved_columns"])
        require(shots["down"]["scroll"] > shots["side"]["scroll"] + 100, "vertical gesture lost")
    if case == "partial":
        expect("first", home_shelves=1, route="home")
        expect("moved", moved_columns=[4], grid_index=1)
        expect("full", moved_columns=[4], grid_index=1, home_shelves=6)
        same("moved", "full")
        expect("stayed", home_shelves=6, route="home")
        require(shots["manual"]["scroll"] < shots["shrink"]["scroll"] - 100, "manual scroll was not applied")
        same("manual", "stayed")
    if case == "reload":
        for shot in ("moved", "kept", "reordered", "late", "more"):
            expect(shot, route="home", grid_index=1, home_shelves=6 if shot == "more" else 5,
                   moved_columns=[4] if shot in ("moved", "kept") else [5])
            same("before", shot)
    if case == "credits":
        for route, names in (("explore", ("explore", "back")), ("artist", ("linked", "artist", "player", "byline", "credit")),
                             ("albums", ("library",)), ("home", ("home",)),
                             ("album", ("album", "album2")), ("search", ("search", "search2"))):
            for shot in names:
                expect(shot, route=route)
    if case in ("settings", "grid", "credits"):
        positions = [s["progress"] for s in shots.values()]
        require(all(a < b for a, b in zip(positions, positions[1:])), "playback stalled")
        for shot in shots:
            expect(shot, index=0, queue_len=20)
    if case == "settings":
        for shot in ("filter", "editing", "back"):
            expect(shot, settings=True, settings_filtered=True, expanded=False)
        expect("player", expanded=True)
        expect("cleared", settings=True, settings_filtered=False)
        expect("closed", route="explore", settings=False)
    if case == "filters":
        for shot in ("home", "base", "clear"):
            expect(shot, route="home", home_filtered=False, home_chip=None)
        for shot in ("first", "back", "forward"):
            expect(shot, route="home", home_filtered=True, home_chip=0)
        for shot in ("second", "pos", "refreshed"):
            expect(shot, route="home", home_filtered=True, home_chip=1)
        require(shots["pos"]["scroll"] > 100, "filtered feed did not scroll")
        expect("clear", can_forward=False)
    if case == "home":
        require(shots["below"]["scroll"] > 100, "did not scroll Home")
        for shot in ("back", "revisit"):
            expect(shot, route="home", can_forward=True)
            same("below", shot)
        expect("forward", route="explore")
        expect("top", route="home", scroll=0, can_forward=True)
        expect("discover", route="discover")
    if case == "search":
        for shot in shots:
            expect(shot, route="search", section=None, failed=False)
        expect("results", draft=False)
        for shot in ("draft", "editing"):
            expect(shot, draft=True, search_focus=True)
        expect("first", suggesting=False, draft=shots["editing"]["suggesting"])
        expect("cancel", suggesting=False, draft=False, search_focus=False)
    if case == "scopes":
        for shot in shots:
            expect(shot, route="search", section=None)
        for shot in ("choices", "choices2", "empty", "dest", "draft"):
            expect(shot, suggesting=True, search_focus=True)
        for shot in ("library", "entered"):
            expect(shot, scope="Library", suggesting=False, draft=False)
        for shot in ("uploads", "back"):
            expect(shot, scope="Uploads", suggesting=False, draft=False)
        for shot in ("clear", "forward"):
            expect(shot, scope="Everywhere", suggesting=False, draft=False)
    if case == "empty":
        for shot in shots:
            expect(shot, route="search", draft=False)
        expect("restricted", scope="Library", section="Videos")
        for shot in ("broader", "back"):
            expect(shot, scope="Everywhere", section="Videos")
        expect("overview", scope="Everywhere", section=None)
    if case == "categories":
        for shot in shots:
            expect(shot, route="search", scope="Everywhere", draft=False)
        for shot in ("overview", "all"):
            expect(shot, section=None, scroll=0)
        for shot in ("albums", "songs", "artists", "playlists", "videos"):
            expect(shot, section=shot.title(), scroll=0)
        require(shots["scrolled"]["grid_index"] is not None, "no visible album")
        for shot in ("scrolled", "list"):
            require(shots[shot]["scroll"] > 100, f"did not scroll {shot}")
        for shot in ("restored", "forward"):
            expect(shot, section="Albums", grid_index=shots["scrolled"]["grid_index"])
            same("scrolled", shot)
        expect("back", section="Songs", can_forward=True)
        same("list", "back")
    if case in ("grid", "covers"):
        index = shots["before"]["grid_index"]
        require(index is not None, "no visible card")
        for shot in shots:
            expect(shot, grid_index=index)
        same("before", "after")
        if case == "grid":
            for shot in shots:
                expect(shot, route="search", section="Albums")
            expect("queue", panel="queue")
            expect("lyrics", panel="lyrics")
            expect("after", panel="closed")
            expect("narrow", width=760)
            require(abs(shots["queue"]["scroll"] - shots["before"]["scroll"] - 260) < 1,
                    "four to three columns should compensate one row")
            for shot in ("lyrics", "again", "narrow"):
                same("queue", shot)
            for shot in ("wide", "restored"):
                same("before", shot)


class Quiet(check.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def run(binary, out, case, port):
    folder = out / case
    index = {}
    if case in FIXTURES or case in ("grid", "settings"):
        for i, title in enumerate(check.bench.TITLES):
            key = f"testtrack{i:02}"
            cover = f"http://127.0.0.1:{port}/{check.bench.COVERS[i % 8]}.jpg"
            track = dict(id=key, title=title, artists=[dict(name="Nilo")], album=dict(name="Horizons"),
                         duration=480, thumbs=[dict(url=cover, width=256, height=256)])
            index[key] = dict(track=track, duration_ms=480000)
    if case in FIXTURES:
        sample = views.catalog(port, index, False, False)
    mode = "volume" if index else "pages"  # phase 1 uses digital zero files for volume checks
    env = check.profile(folder, (index, "{}"), mode, "downloads", "adaptive")
    # check.profile strips inherited YTM_* values. Only the debug build honors
    # these rehearsal flags. The window never takes real macOS focus.
    env.update(YTM_SIMULATE_LOCKED="1", YTM_TEST_FOCUS="1")
    if case in FIXTURES:
        env["YTM_PAGE_FIXTURE"] = "1"
        if case in SHELF_CASES or case == "credits":
            albums = sample["albums"]
            def shelf(title, cards, dial=False):
                return dict(title=title, speed_dial=dial, kind=dict(Cards=cards))
            shelves = [shelf("Listen again", albums[:12], True), shelf("Albums for you", albums[:10]),
                       shelf("New releases", albums[6:]), shelf("Forgotten favorites", albums[4:7]),
                       shelf("More like this", albums), shelf("More albums", albums[3:])]
            (folder / "shelves.json").write_text(json.dumps(shelves))
        if case == "credits":
            sample["mixes"][0]["links"] = [dict(name=a["title"], id=a["target"]["Artist"])
                                            for a in sample["artists"][:3]]
        (folder / "catalog.json").write_text(json.dumps(sample))
    if not index:
        env.pop("YTM_PAGE")
    prefs = folder / "app.ron"
    prefs.write_text(json.dumps({**json.loads(prefs.read_text()), "rubioh_immersive": "1",
                                 "rubioh_adaptive": "1", "rubioh_quiet": "1",
                                 "media_controls": "0", "language": "en-US"}))
    check.run(binary, out, case, env, SCRIPTS[case])
    shots = json.loads((folder / "state.json").read_text())
    expected = [step.split(":")[-1] for step in SCRIPTS[case].split(";") if ":s:" in step]
    if case == "credits" and "Artist failed:" in (folder / "engine.log").read_text():
        raise RuntimeError("The synthetic artist must open locally")
    if list(shots) != expected:
        raise RuntimeError(f"{case}: missing or out-of-order window probes")
    if case in FIXTURES and not all(s.get("account_unavailable") for s in shots.values()):
        raise RuntimeError(f"{case}: expected the isolated debug profile with the Keychain locked")
    verify(case, shots)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--public", action="store_true", help="use signed-out public search and Home")
    parser.add_argument("--case", choices=SCRIPTS, action="append")
    args = parser.parse_args()
    cases = args.case or (PUBLIC if args.public else FIXTURES) + ("settings",)
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    (out / "music").mkdir(exist_ok=True)
    with check.CoverServer(("127.0.0.1", 0), partial(Quiet, directory=str(check.bench.ART))) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            for case in cases:
                run(args.binary.resolve(strict=True), out, case, server.server_port)
        finally:
            server.shutdown()
    print(f"Passed {len(cases)} navigation cases")


if __name__ == "__main__":
    main()
