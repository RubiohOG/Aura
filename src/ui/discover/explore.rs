//! Personal listening comes from Home. Explore's country charts are a separate source.
use super::{App, Card, HashSet, Link, Req, ShelfKind, Target, Thumb, Track, Ui, pages};
use crate::model::Shelf;

#[derive(Default)]
pub(in crate::ui) struct Picks {
    pub mixes: Vec<Card>,
    pub playlists: Vec<Card>,
    pub artists: Vec<Card>,
    hidden: bool,
    credits: HashSet<String>,
}

impl Picks {
    pub(in crate::ui) fn portrait(&mut self, id: &str, url: &str) {
        if self.credits.remove(id)
            && let Some(card) = self.artists.iter_mut().find(|c| matches!(&c.target, Target::Artist(key) if key == id))
        {
            card.thumbs = vec![Thumb { url: url.into(), width: 544, height: 544 }];
        }
    }

    fn needs_more(&self, pages: u8) -> bool {
        pages < 2 && (self.mixes.len() < 6 || self.artists.len() < 8)
    }
}

pub(in crate::ui) fn prepare(app: &mut App, ui: &Ui, now: f64) {
    if app.logged_in && !app.offline {
        super::refresh(app, ui, now);
    }
    let Some(home) = &mut app.home else { return };
    let d = &mut app.discover;
    if d.explore.as_ref().is_none_or(|p| p.hidden != app.hide_explicit) {
        let recent = if app.hide_explicit && d.fallback { &[][..] } else { &d.recent };
        let followed = app.library.as_ref().map_or(&[][..], |l| l.artists.as_slice());
        let mut picks = select(&home.shelves, followed, recent, &app.hidden_home, app.hide_explicit);
        for id in picks.credits.clone() {
            if let Some(Some(pic)) = app.artist_pics.get(&id) {
                picks.portrait(&id, &pic.url);
            }
        }
        d.explore = Some(picks);
    }
    let Some(picks) = &mut d.explore else { return };
    // A recommendation can come from an album credit. Only look up the
    // featured portrait, sharing the request and its result with Discover.
    if app.logged_in && !app.offline
        && ui.available_width() >= 735.0
        && (!picks.mixes.is_empty() || !picks.playlists.is_empty())
        && let Some(card) = picks.artists.first()
        && let Target::Artist(id) = &card.target
        && picks.credits.contains(id) && !app.artist_pics.contains_key(id)
    {
        app.artist_pics.insert(id.clone(), None);
        app.backend.request(Req::ArtistPicture { id: id.clone(), name: card.title.clone() });
    }

    // The first Home response can contain only Listen again and Quick picks.
    // Share its cursor and pending request with Home. Never page a selected mood.
    if app.logged_in
        && !app.offline
        && !app.home_loading
        && app.navigation.home_filter().is_none()
        && !home.chips.iter().any(|c| c.selected)
        && home.loading_more.is_none()
        && picks.needs_more(home.explore_pages)
        && let Some(token) = home.continuation.clone()
    {
        home.explore_pages += 1;
        home.loading_more = Some(now);
        app.backend.request_load(Req::HomeMore(token, app.home_videos), app.home_load);
    }
}

// Use the playlist family, since both shelf and mix titles are translated.
// Editorial playlists and track/artist radio also have RD ids.
fn personal_mix(id: &str) -> bool {
    id.starts_with("RDTMA") || id.starts_with("RDMM")
}

struct Candidate<'a> {
    id: &'a str,
    name: &'a str,
    thumbs: &'a [Thumb],
    portrait: bool,
}

#[derive(Default)]
struct Pool<'a> {
    known: HashSet<&'a str>,
    collaborators: HashSet<&'a str>,
    candidates: Vec<Candidate<'a>>,
}

impl<'a> Pool<'a> {
    fn add(&mut self, id: &'a str, name: &'a str, thumbs: &'a [Thumb], own: bool, artist: bool) {
        if own {
            self.known.insert(id);
        } else if !id.is_empty() && !name.trim().is_empty() && !crate::ytm::is_show(id) {
            self.candidates.push(Candidate {
                id,
                name,
                thumbs,
                portrait: artist && !thumbs.is_empty(),
            });
        }
    }

    fn credits(&mut self, links: &'a [Link], thumbs: &'a [Thumb], own: bool) {
        let related = !own && links.iter().filter_map(|a| a.id.as_deref()).any(|id| self.known.contains(id));
        for link in links {
            if let Some(id) = &link.id {
                if related {
                    self.collaborators.insert(id);
                }
                self.add(id, &link.name, thumbs, own, false);
            }
        }
    }
}

fn select(shelves: &[Shelf], followed: &[Card], recent: &[Track], hidden: &[String], hide: bool) -> Picks {
    let mut picks = Picks {
        hidden: hide,
        ..Picks::default()
    };
    let mut pool = Pool::default();
    let mut lists = HashSet::new();
    let visible = |t: &Track| !hide || !t.explicit;
    for card in followed {
        if let Target::Artist(id) = &card.target {
            pool.known.insert(id.as_str());
        }
    }
    for track in recent.iter().filter(|t| visible(t)) {
        pool.known.extend(track.artists.iter().filter_map(|a| a.id.as_deref()));
    }

    for shelf in shelves {
        if hidden.iter().any(|h| pages::same_home_section(h, &shelf.title)) {
            continue;
        }
        let own = shelf.own || shelf.speed_dial;
        match &shelf.kind {
            ShelfKind::Songs {
                tracks, episodes: false, ..
            } => {
                for t in tracks.iter().filter(|t| visible(t)) {
                    pool.credits(&t.artists, &t.thumbs, own);
                }
            }
            ShelfKind::Songs { .. } => {}
            ShelfKind::Cards(cards) => {
                for card in cards {
                    match &card.target {
                        Target::Playlist(id) if !card.title.trim().is_empty() && !id.is_empty() => {
                            if personal_mix(id) {
                                if picks.mixes.len() < 16 && lists.insert(id) {
                                    picks.mixes.push(card.clone());
                                }
                            } else if !own
                                && !id.starts_with("RD")
                                && id != "LM"
                                && !crate::ytm::is_show(id)
                                && picks.playlists.len() < 12
                                && lists.insert(id)
                            {
                                picks.playlists.push(card.clone());
                            }
                        }
                        Target::Artist(id) => pool.add(id, &card.title, &card.thumbs, own, true),
                        Target::Album(_) => pool.credits(&card.links, &card.thumbs, own),
                        Target::Song(t) if visible(t) => pool.credits(&t.artists, &t.thumbs, own),
                        _ => {}
                    }
                }
            }
        }
    }

    // Surface new collaborators of known artists. Prefer portraits over
    // release art and keep the service's order within each group.
    pool.candidates.sort_by_key(|a| (!pool.collaborators.contains(a.id), !a.portrait, a.thumbs.is_empty()));
    let mut used = HashSet::new();
    for a in pool.candidates.into_iter().filter(|a| pool.known.insert(a.id)).take(16) {
        if !a.portrait {
            picks.credits.insert(a.id.into());
        }
        picks.artists.push(Card {
            title: a.name.into(),
            subtitle: String::new(),
            thumbs: if a.portrait || super::unique_art(a.thumbs, &mut used) { a.thumbs.to_vec() } else { vec![] },
            target: Target::Artist(a.id.into()),
            round: true,
            links: vec![],
            album: None,
        });
    }
    picks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str, target: fn(String) -> Target) -> Card {
        Card {
            title: id.into(),
            subtitle: String::new(),
            thumbs: vec![],
            target: target(id.into()),
            round: false,
            links: vec![],
            album: None,
        }
    }

    fn shelf(cards: Vec<Card>) -> Shelf {
        Shelf {
            title: "おすすめ".into(),
            strapline: None,
            strap_thumb: None,
            own: false,
            speed_dial: false,
            kind: ShelfKind::Cards(cards),
        }
    }

    fn track(id: &str) -> Track {
        Track {
            artists: vec![Link {
                id: Some(id.into()),
                name: id.into(),
            }],
            ..Track::default()
        }
    }

    #[test]
    fn actual_mixes_survive_listen_again_and_translated_titles() {
        let list = |id| card(id, Target::Playlist);
        let mut own = shelf(vec![list("LM"), list("RDTMA1"), list("PLprivate")]);
        own.speed_dial = true;
        let feed = shelf(vec![
            list("RDTMA1"),
            list("RDMM2"),
            list("MPSPshow"),
            list("RDAMVMradio"),
            list("LM"),
            list("PLmusic"),
            list("PLmusic"),
        ]);
        let picks = select(&[own, feed], &[], &[], &[], false);
        assert_eq!(picks.mixes, [list("RDTMA1"), list("RDMM2")]);
        assert_eq!(picks.playlists, [list("PLmusic")]);
        assert!(picks.artists.is_empty());
    }

    #[test]
    fn new_collaborator_keeps_their_portrait_and_artist_target() {
        let artist = |id| card(id, Target::Artist);
        let mut release = card("album", Target::Album);
        release.links = [track("heard"), track("new")].into_iter().flat_map(|t| t.artists).collect();
        let mut portrait = artist("new");
        portrait.thumbs.push(Thumb {
            url: "portrait".into(),
            width: 256,
            height: 256,
        });
        let feed = shelf(vec![release, artist("followed"), artist("repeat"), portrait, artist("new")]);
        let mut own = shelf(vec![artist("repeat")]);
        own.own = true;
        let picks = select(&[feed, own], &[artist("followed")], &[track("heard")], &[], false);
        assert_eq!(picks.artists.len(), 1);
        assert_eq!(picks.artists[0].target, Target::Artist("new".into()));
        assert_eq!(picks.artists[0].thumbs[0].url, "portrait");
        assert!(picks.artists[0].round);
    }

    #[test]
    fn shared_release_favors_new_collaborators_without_repeating_the_cover() {
        let mut unrelated = card("other", Target::Artist);
        unrelated.thumbs.push(Thumb { url: "photo".into(), width: 256, height: 256 });
        let mut release = card("album", Target::Album);
        release.links = ["known", "first", "second"].into_iter().flat_map(|id| track(id).artists).collect();
        release.thumbs.push(Thumb { url: "shared".into(), width: 256, height: 256 });
        let mut picks = select(&[shelf(vec![unrelated, release])], &[], &[track("known")], &[], false);
        assert_eq!(picks.artists.iter().map(|a| a.title.as_str()).collect::<Vec<_>>(), ["first", "second", "other"]);
        assert_eq!(picks.artists[0].thumbs[0].url, "shared");
        assert!(picks.artists[1].thumbs.is_empty());
        picks.portrait("second", "cached");
        picks.portrait("other", "unused");
        assert_eq!(picks.artists[1].thumbs[0].url, "cached");
        assert_eq!(picks.artists[2].thumbs[0].url, "photo");
    }

    #[test]
    fn hidden_sections_episodes_and_filtered_songs_are_not_seeds() {
        let rows = |episodes| Shelf {
            title: "Songs".into(),
            kind: ShelfKind::Songs {
                tracks: vec![
                    Track {
                        explicit: true,
                        ..track("filtered")
                    },
                    track("clean"),
                ],
                rows: 4,
                episodes,
            },
            ..shelf(vec![])
        };
        let other = shelf(vec![card("RDTMA1", Target::Playlist)]);
        let picks = select(&[other, rows(false)], &[], &[], &["おすすめ".into()], true);
        assert!(picks.mixes.is_empty());
        assert_eq!(picks.artists.len(), 1);
        assert_eq!(picks.artists[0].title, "clean");
        assert!(select(&[rows(true)], &[], &[], &[], false).artists.is_empty());
    }

    #[test]
    fn pagination_stops_with_enough_choices_or_after_two_extra_pages() {
        let mut picks = Picks::default();
        assert!(picks.needs_more(0));
        assert!(picks.needs_more(1));
        assert!(!picks.needs_more(2));
        picks.mixes = vec![card("RDTMA", Target::Playlist); 6];
        picks.artists = vec![card("id", Target::Artist); 8];
        assert!(!picks.needs_more(0));
    }
}
