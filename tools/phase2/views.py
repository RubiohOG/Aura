"""Native page captures. Debug builds only. No account or remote music required."""
import argparse
import json
import sys
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "phase1"))
import check

ARTISTS = ["Nilo", "Kairo", "Solène", "Mira", "Cairo", "Vela", "Eames", "Isla", "Aren", "Marin", "Reev", "Lennox", "Jori"]
FACES = [0, 2, 1, 5, 6, 3, 4, 7, 8, 9, 10, 11, 12]
ART = [0, 1, 7, 4, 9, 13, 6, 10, 14, 8, 3, 2, 11, 15, 5, 16, 12]
ALBUMS = ["Violet Hours", "Nocturne", "Low Tide", "Clouds", "Evergreen", "Gold", "In Bloom", "Mirage",
          "Aurora", "Eclipse", "Only Flowers", "Pulse", "Blue Hour", "The Park", "Dunes", "In Rotation", "Golden"]
OWNERS = [0, 0, 0, 10, 1, 2, 5, 7, 11, 12, 7, 4, 9, 5, 6, 5, 2]
LISTS = ["Late Night", "In Rotation", "Studio Picks", "On Repeat", "Summer Vibes", "New Finds",
         "Deep Focus", "Slow Mornings", "Road Trip", "Just Vibes"]
SONGS = ["Afterglow", "Low Tide", "Haze", "Nocturne", "Night Drive", "Higher", "Red Horizon", "Mirage",
         "Before You Go", "Eclipse", "Let Go", "Velvet", "Blue Hour", "Stillness", "Drift", "Bloom", "Golden",
         "Half Awake", "Silver Line", "Daybreak"]
START = check.PLAY + "3.2:k:q;3.6:r:1472,960;4.3:m:7,600;"
SHORT = check.PLAY + "3.2:k:q;3.6:r:760,480;4.3:m:7,343;"
SCRIPTS = {
    "menus": SHORT + "4.5:visit:sample-playlist;5.5:s:playlist-bar;5.9:c:254,418;6.1:m:15,350;6.5:s:playlist-menu;"
                     "6.8:k:End;7.5:s:playlist-timer;8:k:Escape;8.5:k:Escape;9.4:c:721,350;9.9:m:15,340;"
                     "10.3:s:playlist-options;10.5:k:ArrowDown;11.1:k:ArrowDown;11.6:s:playlist-focus;"
                     "11.9:k:End;12.6:s:playlist-info;13:k:Escape;13.4:s:playlist-closed;14:q",
    "preferences": SHORT + "4.5:visit:sample-settings;5.7:s:settings-small;6.1:c:196,157;7.2:s:settings-preview;"
                           "7.6:c:344,36;7.9:t:glass;9:s:settings-filter;9.2:k:Escape;9.8:r:1472,960;10.3:k:q;"
                           "11.6:s:settings-dock;12.1:k:q;12.7:r:760,480;13.7:c:725,35;14.8:s:settings-account;"
                           "15.1:c:206,247;16:s:settings-advanced;16.5:q",
    "compact": SHORT + "4.5:visit:sample-downloads;6:s:downloads-small;6.4:visit:sample-search;7.8:s:search-small;"
                       "8.1:r:1472,960;8.6:visit:sample-library;8.9:m:17,917;10:s:library;10.3:visit:sample-album;"
                       "11.8:s:album-active;12.3:visit:sample-playlist;13.6:c:305,351;14.2:c:288,416;14.6:c:286,474;"
                       "15:s:playlist-selected;15.4:m:644,493;15.6:w:36;16.3:m:17,917;16.8:s:playlist-end;17.5:q",
    "actions": START + "4.5:visit:sample-albums;5.5:c:1438,158;6.4:s:list;6.8:c:1105,159;7.4:t:gold;8.2:s:filter;"
                       "8.5:k:Escape;9:visit:sample-search;10:c:526,85;11:s:results;11.3:c:290,85;12.1:s:back;"
                       "12.5:visit:sample-playlist;13.7:c:305,351;14.8:s:selection;15:k:Escape;15.8:s:clear;16.3:q",
    "social": START + "4.5:visit:sample-lobby;5.9:s:lobby;6.2:visit:sample-room;7.6:s:room;8:visit:sample-guest;9.5:s:guest;"
                      "10:r:760,480;11.2:s:room-small;11.6:visit:sample-settings;13:s:settings-small;"
                      "13.3:r:1472,960;14.9:s:settings;15.3:k:q;16.6:s:settings-queue;17:q",
    "shelves": START + "4.5:visit:sample-library;6.4:s:library;6.8:visit:sample-albums;8:s:albums;8.5:visit:sample-artists;"
                       "10:s:artists;10.4:visit:sample-liked;11.8:s:liked;12:k:q;13.2:s:liked-queue;13.6:r:760,480;"
                       "14.8:s:liked-small;15:visit:sample-albums;16.3:s:albums-small;16.8:q",
    "offline": "1.2:s:before;" + START + "4.5:s:downloads;4.8:visit:sample-downloads;6.4:s:progress;7:r:760,480;8.5:s:small;9:q",
    "browse": START + "4.5:visit:sample-explore;6.3:s:explore;6.7:k:q;7.9:s:explore-queue;8.2:r:760,480;9.3:s:explore-small;"
                      "9.6:visit:sample-search;10.9:s:search-small;11.1:r:1472,960;12.6:s:search-queue;13:k:q;14.5:s:search;15:q",
    "discovery": START + "4.5:visit:sample-explore;6.5:s:explore-main;7:r:1920,1080;8.5:s:explore-wide;"
                         "9:visit:sample-explore-empty;10.5:s:explore-empty;11:q",
    "artist": START + "4.5:visit:sample-artist;6.5:s:artist;7:k:q;8.5:s:queue;9:r:1240,780;10:s:stack;"
                      "10.5:r:900,650;11.8:s:medium;12.1:r:760,480;13.5:s:narrow;14:visit:sample-sparse;15.4:s:sparse;16:q",
    "records": START + "4.5:visit:sample-album;6.2:s:album;6.6:k:q;7.9:s:album-queue;8.4:r:760,480;9.6:s:album-small;"
                       "10:visit:sample-playlist;11.3:s:playlist-small;11.7:r:1472,960;13:s:playlist-queue;"
                       "13.3:k:q;14.6:s:playlist;15:q",
}


def catalog(port, index, custom, long):
    def thumb(asset, i, w=512, h=512):
        name = f"{asset}{i}" if custom else check.bench.COVERS[(i or 0) % len(check.bench.COVERS)]
        return [dict(url=f"http://127.0.0.1:{port}/{name}.jpg", width=w, height=h)]

    def artist(i):
        return dict(name=ARTISTS[i], id=f"UCtest{i}")

    def card(title, subtitle, kind, i, img, links=()):
        target = {kind: {"Artist": "UCtest", "Playlist": "PLtest", "Album": "MPREtest"}[kind]+str(i)}
        return dict(title=title, subtitle=subtitle, target=target, thumbs=img, round=kind == "Artist", links=links)

    artists = [card(a, "Artist", "Artist", i, thumb("face", FACES[i])) for i, a in enumerate(ARTISTS)]
    albums = [card(a, ARTISTS[OWNERS[i]], "Album", i, thumb("cover", ART[i]), [artist(OWNERS[i])])
              for i, a in enumerate(ALBUMS)]
    playlists = [card(name, "Rubioh", "Playlist", i, thumb("cover", cover))
                 for i, (name, cover) in enumerate(zip(LISTS, [7, 16, 8, 5, 1, 6, 9, 3, 12, 11]))]
    mixes = []
    for i, (name, cover) in enumerate(zip(
            ["My Supermix", "Discover Mix", "Replay Mix", "My Mix 1", "My Mix 2", "My Mix 3", "My Mix 4", "My Mix 5"],
            [0, 7, 1, 4, 9, 3, 10, 13])):
        by = ", ".join(ARTISTS[i:i+3])
        item = card(name, by, "Playlist", i, thumb("cover", cover))
        item["target"] = {"Playlist": f"RDTMAtest{i}"}
        mixes.append(item)
    if long:
        for cards in (artists, albums, playlists, mixes):
            cards[0]["title"] = "Long catalog title with a large number of credits " * 4
        artists[1]["title"] = artists[0]["title"]
    first = [0, 2, 3, 1, 4, 5]
    songs = []
    for i, item in enumerate(index.values()):
        a = first[i] if i < 6 else i % len(ALBUMS)
        by = [artist(0)] if i < 6 else [artist(OWNERS[a])]
        if i in (2, 4, 5):
            by.append(artist({2: 3, 4: 1, 5: 2}[i]))
        track = item["track"]
        track.update(title=SONGS[i], artists=by, thumbs=albums[a]["thumbs"],
                     album=dict(name=ALBUMS[a], id=f"MPREtest{a}"), duration=236-i*3)
        songs.append(track)
    record = [dict(songs[i], artists=[artist(0)], album=songs[0]["album"], thumbs=albums[0]["thumbs"])
              for i in [17, 0, 2, 18, 3, 8, 11, 13, 9, 19]]
    moods = list(zip(["Chill", "Pop", "Focus", "Electronic", "Latin"], [0x23498b, 0x873247, 0x1b5751, 0x50418a, 0x914421]))
    return dict(artists=artists, albums=albums, playlists=playlists, mixes=mixes, songs=songs, record=record, moods=moods,
                banner=thumb("banner", "", 1536, 512))


def verify(name, snapshots):
    if name in {"menus", "preferences", "compact"}:
        progress = [s["progress"] for s in snapshots.values()]
        if not progress or progress[-1] <= progress[0]:
            raise RuntimeError(f"No playback progress during {name}")
    # The signal is the real playback and page state at the rendered frame.
    for shot, s in snapshots.items():
        if not (s["custom"] and s["adaptive"] and s["reduce_motion"] and s["immersive"]) or s["failed"]:
            raise RuntimeError(f"Unexpected page state at {shot}: {s}")
        if shot != "before" and (not s["playing"] or s["index"] != 0 or s["progress"] <= 0):
            raise RuntimeError(f"Playback did not continue at {shot}: {s}")
        route = shot.split("-")[0]
        if name == "artist":
            route = "artist"
        elif name == "social" and route != "settings":
            route = "jam"
        elif name == "offline":
            route = "downloads"
        elif name == "actions":
            route = {"list": "albums", "filter": "albums", "results": "search", "back": "search",
                     "selection": "playlist", "clear": "playlist"}[shot]
            if route == "search" and s["section"] != ("Albums" if shot == "results" else None):
                raise RuntimeError(f"Unexpected search category at {shot}: {s['section']}")
        if s["route"] != route:
            raise RuntimeError(f"{shot} opened {s['route']} instead of {route}")
        if name == "preferences" and not s["settings"]:
            raise RuntimeError(f"Settings closed at {shot}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("cases", nargs="+")
    parser.add_argument("--art", type=Path)
    parser.add_argument("--script")
    parser.add_argument("--long", action="store_true")
    args = parser.parse_args()
    root = args.out.resolve()
    root.mkdir(parents=True)
    art = args.art or check.bench.ART
    with check.CoverServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=str(art))) as srv:
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        try:
            index, lyrics = check.bench.fixtures(root, srv.server_port)
            sample = catalog(srv.server_port, index, bool(args.art), args.long)
            for name in args.cases:
                folder = root / name
                env = check.profile(folder, (index, lyrics), "pages", "downloads", "adaptive")
                env["YTM_PAGE_FIXTURE"] = "1"
                prefs = folder / "app.ron"
                prefs.write_text(json.dumps({**json.loads(prefs.read_text()), "rubioh_quiet": "1", "rubioh_immersive": "1"}))
                (folder / "catalog.json").write_text(json.dumps(sample))
                check.run(args.binary.resolve(strict=True), root, name, env, args.script or SCRIPTS[name])
                if not args.script:
                    verify(name, json.loads((folder / "state.json").read_text()))
        finally:
            srv.shutdown()


if __name__ == "__main__":
    main()
