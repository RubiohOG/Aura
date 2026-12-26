//! Offline render fixtures for the real pages. Only scripted, muted debug
//! windows with an explicit data directory can use this. Never authenticate.
use super::{App, dev_var};
use crate::backend::{ArtistPage, ArtistReleaseLoad, ArtistReleaseShelf, Collection, Explore, Library, SearchResults};
use crate::model::{Card, Target, Thumb, Track};
use crate::ui::{LIKED_MUSIC, LibTab, Page, pages::SettingsTab};
use crate::ytm::{Mood, MoodGroup, Scope};

pub(crate) fn enabled() -> bool {
    dev_var("YTM_PAGE_FIXTURE") == Some("1")
        && dev_var("YTM_DATA_DIR").is_some()
        && dev_var("YTM_PROBE_RUBIOH").is_some()
        && dev_var("YTM_MUTE").is_some()
        && !crate::backend::reports_plays()
}

#[derive(serde::Deserialize)]
struct Catalog {
    artists: Vec<Card>,
    albums: Vec<Card>,
    playlists: Vec<Card>,
    #[serde(default)]
    mixes: Vec<Card>,
    banner: Vec<Thumb>,
    songs: Vec<Track>,
    record: Vec<Track>,
    moods: Vec<(String, u32)>,
}

pub(super) fn visit(app: &mut App, route: &str) -> Option<()> {
    if !enabled() || app.logged_in {
        return None;
    }
    let bytes = std::fs::read(app.backend.data_dir().join("catalog.json")).ok()?;
    let Catalog {
        artists,
        albums,
        playlists,
        mixes,
        banner,
        songs,
        record,
        moods,
    } = serde_json::from_slice(&bytes).ok()?;
    // Exercise the same response path as Home without depending on live feeds or
    // sending test IDs to the service. Invalidate the launch request as well.
    if matches!(route, "home" | "home-offline" | "home-reordered" | "home-late" | "home-more" | "home-partial" | "home-finish") {
        use crate::backend::Resp;
        use crate::model::{Shelf, ShelfKind};
        use crate::ytm::HomePage;
        let mut shelves: Vec<Shelf> = serde_json::from_slice(&std::fs::read(app.backend.data_dir().join("shelves.json")).ok()?).ok()?;
        let mut load = app.home_load;
        if matches!(route, "home" | "home-reordered" | "home-offline" | "home-partial") {
            load = app.next_load();
            app.home_load = load;
            app.home_loading = true;
            app.home_stale = true;
        }
        let videos = app.home_videos;
        let page = |shelves| HomePage { chips: vec![], shelves, continuation: Some("partial".to_owned()), videos };
        let reply = match route {
            "home-offline" => Resp::Offline,
            "home-late" => {
                load = load.saturating_sub(1);
                Resp::Home(page(Vec::new()))
            }
            "home-partial" => Resp::Home(page(shelves.drain(..1).collect())),
            "home-finish" => Resp::HomeMore("partial".into(), page(shelves.split_off(1))),
            "home-more" => Resp::HomeMore("partial".into(), page(vec![shelves.pop()?])),
            "home-reordered" => {
                if let ShelfKind::Cards(cards) = &mut shelves.get_mut(1)?.kind {
                    cards.rotate_right(1);
                }
                shelves.pop();
                Resp::Home(page(shelves))
            }
            _ => {
                // Discard the launch feed's chips too, regardless of network timing.
                app.home = None;
                app.page = Page::Home;
                app.page_changed = -1.0;
                shelves.pop();
                Resp::Home(page(shelves))
            }
        };
        app.on_resp(Resp::HomeReply { load, reply: Box::new(reply) }, 0.0);
        if route == "home-partial" {
            app.home.as_mut()?.loading_more = Some(0.0);
        }
        return Some(());
    }
    let lead = artists.first()?;
    let Target::Artist(id) = &lead.target else { return None };
    app.settings_open = false;
    app.loading = false;
    app.load_failed = false;
    app.page_changed = -1.0;
    app.search_all = None;
    app.search_text.clear();
    app.liked = songs.iter().step_by(2).map(|t| t.id.clone()).collect();
    app.library = Some(Library {
        playlists: playlists.clone(),
        albums: albums.clone(),
        artists: artists.clone(),
        podcasts: Vec::new(),
        playlists_failed: false,
        albums_failed: false,
        artists_failed: false,
    });
    app.page = match route {
        "artist" | "sparse" => {
            let sparse = route == "sparse";
            app.artist = Some(ArtistPage {
                id: id.clone(),
                name: lead.title.clone(),
                banner: if sparse { vec![] } else { banner },
                subscribers: Some(1_200_000),
                monthly_audience: None,
                subscribed: true,
                channel_id: Some(id.clone()),
                mix: None,
                asked: std::time::Instant::now(),
                description: None,
                top: songs.iter().take(if sparse { 2 } else { 6 }).cloned().collect(),
                top_playlist: Some("PLtest".into()),
                releases: if sparse {
                    vec![]
                } else {
                    vec![ArtistReleaseShelf {
                        title: tr!("nav-albums").to_owned(),
                        cards: albums.iter().take(6).cloned().collect(),
                        load: ArtistReleaseLoad::Exhausted,
                    }]
                },
                videos: vec![],
                library: vec![],
                library_list: None,
                playlists: vec![],
                similar: artists[1..].to_vec(),
            });
            Page::Artist(id.clone())
        }
        "album" | "playlist" | "liked" => {
            let album = route == "album";
            let card = if album { albums.first()? } else { playlists.first()? };
            let id = match &card.target {
                _ if route == "liked" => LIKED_MUSIC.to_string(),
                Target::Album(id) | Target::Playlist(id) => id.clone(),
                _ => return None,
            };
            let tracks = if album { record } else { songs };
            if route == "liked" {
                app.liked = tracks.iter().map(|t| t.id.clone()).collect();
            }
            let c = Collection {
                id: id.clone(),
                is_album: album,
                save_id: None,
                mix: None,
                title: card.title.clone(),
                subtitle: card.subtitle.clone(),
                artists: card.links.clone(),
                description: None,
                thumbs: card.thumbs.clone(),
                tracks,
                album_credit_videos: vec![],
                set_ids: vec![],
                count: None,
                owned: false,
                sorts: vec![],
                suggestions_token: None,
            };
            let start = app.lists.load(&id, album, false)?;
            app.lists.arrived(start.load, c, false, &[])?;
            match route {
                "album" => Page::Album(id),
                "liked" => Page::Library(LibTab::Songs),
                _ => Page::Playlist(id),
            }
        }
        "explore" | "explore-empty" => {
            use crate::model::{Shelf, ShelfKind};
            let mut cards = mixes;
            cards.extend(artists);
            app.library.as_mut()?.artists.truncate(1);
            app.discover.invalidate();
            app.home = (route == "explore").then(|| crate::ui::HomeState {
                chips: vec![],
                shelves: vec![Shelf {
                    title: tr!("rubioh-recommended").to_owned(),
                    strapline: None,
                    strap_thumb: None,
                    own: false,
                    speed_dial: false,
                    kind: ShelfKind::Cards(cards),
                }],
                continuation: None,
                explore_pages: 0,
                loading_more: None,
                picks_loading: false,
                picks_expanded: false,
            });
            app.explore = Some(Explore {
                new_all: albums.clone(),
                new_albums: albums,
                charts: playlists,
                top: songs,
                moods: vec![MoodGroup {
                    title: tr!("nav-explore").to_owned(),
                    moods: moods
                        .into_iter()
                        .map(|(title, color)| Mood {
                            params: title.clone(),
                            title,
                            color,
                        })
                        .collect(),
                }],
            });
            Page::Explore
        }
        "search" | "search-scopes" => {
            let query = lead.title.clone();
            app.search_text = query.clone();
            app.search_scope = (query.clone(), Scope::Everywhere);
            app.search_artist = Some(crate::backend::SearchArtist {
                id: id.clone(), banner, subscribers: Some(1_200_000), ..Default::default()
            });
            let results = |scope, count| SearchResults {
                query: query.clone(),
                scope,
                top: Some(lead.clone()),
                spelling: None,
                tracks: songs.iter().take(count).cloned().collect(),
                tracks_more: None,
                tracks_more_loading: false,
                videos: vec![],
                videos_more: None,
                videos_more_loading: false,
                albums: albums.iter().take(count).cloned().collect(),
                artists: artists.iter().take(count).cloned().collect(),
                playlists: playlists.iter().take(count).cloned().collect(),
                all_artists: vec![],
                all_albums: vec![],
                all_playlists: vec![],
                community: vec![],
                podcasts: vec![],
                episodes: vec![],
            };
            app.scoped.clear();
            if route == "search-scopes" {
                app.scoped = vec![results(Scope::Library, 6), results(Scope::Uploads, 2)];
                app.suggestions = (query.clone(), vec![], vec![lead.clone(), albums.first()?.clone()]);
            }
            app.search = Some(results(Scope::Everywhere, usize::MAX));
            Page::Search(query)
        }
        "library" => Page::Library(LibTab::Playlists),
        "albums" => Page::Library(LibTab::Albums),
        "artists" => Page::Library(LibTab::Artists),
        "downloads" => {
            let title = albums.first()?.title.clone();
            app.download_runs = vec![crate::backend::DownloadRun {
                key: "MPREtest0".into(),
                title,
                total: 10,
                done: 6,
                saved: 6,
                skipped: 0,
                failed: vec![],
                failed_ids: vec![],
                cancelled: false,
                quiet: false,
                folder: None,
                kept_as: None,
            }];
            Page::Library(LibTab::Downloads)
        }
        "lobby" => Page::Jam,
        "room" | "guest" => {
            app.jam = crate::ui::jam::sample_session(route == "room");
            Page::Jam
        }
        "settings" => {
            app.settings_tab = SettingsTab::Appearance;
            app.settings_page = true;
            app.go(Page::Settings);
            return Some(());
        }
        _ => return None,
    };
    Some(())
}
