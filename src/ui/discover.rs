//! A bounded overview of Home. Its two requests do not own the active page's spinner.
use super::{Action, App, Page, pages, widgets};
use crate::backend::Req;
use crate::model::{Card, Link, ShelfKind, Target, Thumb, Track};
use crate::theme::{self, icon};
use egui::{Color32, Rect, RichText, Sense, Ui, pos2, vec2};
use std::collections::HashSet;
use std::time::Duration;

#[derive(Default)]
pub(super) struct Discover {
    pub more: bool,
    ticket: u64,
    asked: Option<f64>,
    fallback: bool,
    recent: Vec<Track>,
    albums: Vec<Card>,
    selection: Option<Selection>,
}

impl Discover {
    pub fn next(&self) -> Self {
        Self {
            ticket: self.ticket.wrapping_add(1),
            ..Self::default()
        }
    }

    pub fn reset(&mut self) {
        *self = Self {
            more: self.more,
            ..self.next()
        };
    }

    pub fn invalidate(&mut self) {
        self.selection = None;
    }

    /// A valid empty history supersedes any local data.
    pub fn history(&mut self, ticket: u64, tracks: Option<Vec<Track>>) -> bool {
        if ticket != self.ticket {
            return false;
        }
        self.fallback = tracks.is_none();
        self.recent = tracks.unwrap_or_default().into_iter().take(100).collect();
        self.invalidate();
        self.fallback
    }

    pub fn local(&mut self, ticket: u64, tracks: Vec<Track>) {
        if ticket == self.ticket && self.fallback {
            self.recent = tracks;
            self.invalidate();
        }
    }

    pub fn releases(&mut self, ticket: u64, albums: Vec<Card>) {
        if ticket == self.ticket {
            self.albums = albums;
            self.invalidate();
        }
    }
}

#[derive(Clone, Debug)]
struct Artist {
    id: String,
    name: String,
    thumbs: Vec<Thumb>,
    portrait: bool,
}

fn by(artists: &[Link], thumbs: &[Thumb]) -> Option<Artist> {
    let a = artists
        .iter()
        .find(|a| a.id.as_ref().is_some_and(|id| !id.is_empty()) && !a.name.trim().is_empty())?;
    Some(Artist {
        id: a.id.clone()?,
        name: a.name.clone(),
        thumbs: thumbs.to_vec(),
        portrait: false,
    })
}

fn from_card(c: &Card) -> Option<Artist> {
    match &c.target {
        Target::Artist(id) if !id.is_empty() && !c.title.is_empty() => Some(Artist {
            id: id.clone(),
            name: c.title.clone(),
            thumbs: c.thumbs.clone(),
            portrait: !c.thumbs.is_empty(),
        }),
        Target::Song(t) => by(&t.artists, &t.thumbs),
        Target::Album(_) => by(&c.links, &c.thumbs),
        _ => None,
    }
}

/// Prefer a recently heard subscription, then a different recommendation new
/// to the listener. Prefer a portrait of that artist over album artwork.
fn pair(recent: &[Track], followed: &[Card], suggestions: &[Artist]) -> Vec<Artist> {
    let subs: Vec<_> = followed.iter().filter_map(from_card).collect();
    let seen: HashSet<_> = recent
        .iter()
        .flat_map(|t| t.artists.iter().filter_map(|a| a.id.as_deref()))
        .collect();
    let usual = recent
        .iter()
        .filter_map(|t| by(&t.artists, &t.thumbs))
        .min_by_key(|a| !subs.iter().any(|b| b.id == a.id));
    let Some(left) = usual.or_else(|| suggestions.first().or(subs.first()).cloned()) else {
        return vec![];
    };
    let distinct = |a: &&Artist| a.id != left.id;
    let right = suggestions
        .iter()
        .filter(distinct)
        .min_by_key(|a| seen.contains(a.id.as_str()))
        .cloned()
        .or_else(|| subs.iter().find(distinct).cloned())
        .or_else(|| recent.iter().filter_map(|t| by(&t.artists, &t.thumbs)).find(|a| a.id != left.id));
    std::iter::once(left)
        .chain(right)
        .map(|a| {
            suggestions
                .iter()
                .chain(&subs)
                .find(|b| a.id == b.id && b.portrait)
                .cloned()
                .unwrap_or(a)
        })
        .collect()
}

#[derive(Default)]
struct Selection {
    artists: Vec<Artist>,
    tracks: Vec<Track>,
    albums: Vec<Card>,
    history: bool,
    hidden: bool,
}

fn unique(tracks: &[Track], hide: bool) -> Vec<Track> {
    let mut ids = HashSet::new();
    tracks
        .iter()
        .filter(|t| !(hide && t.explicit) && !t.id.is_empty() && ids.insert(&t.id))
        .take(5)
        .cloned()
        .collect()
}

fn select(app: &App) -> Selection {
    let mut suggestions = Vec::new();
    let mut songs = Vec::new();
    let hide = app.hide_explicit;
    let followed = app.library.as_ref().map_or(&[][..], |l| l.artists.as_slice());
    if let Some(home) = &app.home {
        for shelf in &home.shelves {
            if app.hidden_home.iter().any(|h| pages::same_home_section(h, &shelf.title)) {
                continue;
            }
            match &shelf.kind {
                ShelfKind::Songs {
                    tracks, episodes: false, ..
                } => {
                    for t in tracks.iter().filter(|t| !hide || !t.explicit) {
                        suggestions.extend(by(&t.artists, &t.thumbs));
                        if songs.len() < 30 {
                            songs.push(t.clone());
                        }
                    }
                }
                ShelfKind::Cards(cards) => {
                    for c in cards {
                        if let Target::Song(t) = &c.target {
                            if hide && t.explicit {
                                continue;
                            }
                            if songs.len() < 30 {
                                songs.push(t.clone());
                            }
                        }
                        suggestions.extend(from_card(c));
                    }
                }
                _ => {}
            }
        }
    }
    // Older local history stores no explicit flag. Suppress it under the
    // filter, including its effect on artist and release selection.
    let filtered;
    let recent = if hide && app.discover.fallback {
        &[][..]
    } else if hide {
        filtered = app.discover.recent.iter().filter(|t| !t.explicit).cloned().collect::<Vec<_>>();
        &filtered[..]
    } else {
        &app.discover.recent[..]
    };
    let mut tracks = unique(recent, hide);
    let history = !tracks.is_empty();
    if !history {
        tracks = unique(&songs, hide);
    }
    let mut preferred: HashSet<_> = app.preferred_artist_ids().into_iter().collect();
    preferred.extend(followed.iter().filter_map(|c| {
        if let Target::Artist(id) = &c.target {
            Some(id.clone())
        } else {
            None
        }
    }));
    preferred.extend(recent.iter().flat_map(|t| t.artists.iter().filter_map(|a| a.id.clone())));
    let mut albums: Vec<_> = app
        .discover
        .albums
        .iter()
        .filter(|c| matches!(c.target, Target::Album(_)))
        .collect();
    albums.sort_by_key(|c| !c.links.iter().any(|a| a.id.as_ref().is_some_and(|id| preferred.contains(id))));
    suggestions.extend(albums.iter().filter_map(|c| from_card(c)));
    let artists = pair(recent, followed, &suggestions);
    let albums = albums.into_iter().take(6).cloned().collect();
    Selection {
        artists,
        tracks,
        albums,
        history,
        hidden: hide,
    }
}

/// Only for isolated, signed-out reproducibility runs. Reuse the same selection,
/// row actions and paint paths without requesting real listening history.
fn prepared(app: &App) -> Option<Selection> {
    if app.logged_in
        || super::dev_var("YTM_BACKGROUND").is_none()
        || super::dev_var("YTM_DATA_DIR").is_none()
        || crate::backend::reports_plays()
    {
        return None;
    }
    #[derive(serde::Deserialize)]
    struct Sample {
        recent: Vec<Track>,
        artists: Vec<Card>,
        albums: Vec<Card>,
    }
    let bytes = std::fs::read(app.backend.data_dir().join("discover-fixture.json")).ok()?;
    let data: Sample = serde_json::from_slice(&bytes).ok()?;
    let suggestions = data.artists.iter().filter_map(from_card).collect::<Vec<_>>();
    Some(Selection {
        artists: pair(&data.recent, &[], &suggestions),
        history: true,
        hidden: app.hide_explicit,
        tracks: unique(&data.recent, app.hide_explicit),
        albums: data.albums.into_iter().take(6).collect(),
    })
}

fn update(app: &mut App, ui: &Ui, now: f64) {
    if let Some(mode) = super::dev_var("YTM_DISCOVER_FIXTURE").filter(|_| !app.logged_in) {
        if app.discover.selection.is_none() {
            app.discover.selection = prepared(app);
            app.discover.fallback = mode == "local";
        }
        if app.discover.selection.is_some() {
            return;
        }
    }
    // Retry an unavailable history only while this page is visible.
    let d = &mut app.discover;
    let interval = if d.fallback { 60.0 } else { 900.0 };
    if d.asked.is_none_or(|t| now - t >= interval) {
        d.ticket = d.ticket.wrapping_add(1);
        d.asked = Some(now);
        if app.logged_in {
            app.backend.request(Req::DiscoverHistory(d.ticket));
        }
        if d.albums.is_empty() || !d.fallback {
            app.backend.request(Req::DiscoverReleases(d.ticket));
        }
    }
    if d.fallback
        && let Some(t) = d.asked
    {
        ui.ctx().request_repaint_after(Duration::from_secs_f64((t + 60.0 - now).max(0.1)));
    }
    if d.selection.as_ref().is_none_or(|s| s.hidden != app.hide_explicit) {
        let s = select(app);
        if !app.offline && !app.discover.fallback {
            for a in &s.artists {
                if !a.portrait && !app.artist_pics.contains_key(&a.id) {
                    app.artist_pics.insert(a.id.clone(), None);
                    app.backend.request(Req::ArtistPicture {
                        id: a.id.clone(),
                        name: a.name.clone(),
                    });
                }
            }
        }
        app.discover.selection = Some(s);
    }
}

fn artist(ui: &mut Ui, a: &Artist, photo: Option<&str>, w: f32) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(w, w * 9.0 / 16.0), Sense::click());
    let resp = widgets::named(resp, &a.name).on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(r) {
        let portrait = photo.map(|url| {
            [Thumb {
                url: url.to_owned(),
                width: 544,
                height: 544,
            }]
        });
        let thumbs = portrait.as_ref().map_or(a.thumbs.as_slice(), |v| v.as_slice());
        widgets::paint_cover_wide(ui, r, thumbs, 18.0, 1.0);
        let painter = ui.painter();
        painter.rect_filled(r, 18.0, Color32::from_black_alpha(if resp.hovered() { 20 } else { 45 }));
        // Shade the lower half for legible type on bright covers.
        let mut mesh = egui::Mesh::default();
        for i in 0..=8u32 {
            let (at, inset, alpha) = if i == 0 {
                (r.top() + r.height() * 0.22, 0.0, 0)
            } else {
                let t = std::f32::consts::FRAC_PI_2 * (i - 1) as f32 / 7.0;
                (
                    r.bottom() - 18.0 + 17.5 * t.sin(),
                    18.0 - 17.5 * t.cos(),
                    (155.0 + 32.0 * t.sin()) as u8,
                )
            };
            for x in [r.left() + inset, r.right() - inset] {
                mesh.colored_vertex(pos2(x, at), Color32::from_black_alpha(alpha));
            }
            if i > 0 {
                let k = i * 2;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k, k + 1);
            }
        }
        painter.add(mesh);
        painter.rect_stroke(
            r,
            18.0,
            (1.0, theme::glass(if resp.hovered() { 0.42 } else { 0.14 })),
            egui::StrokeKind::Inside,
        );
        let size = (w * 0.091).clamp(20.0, 34.0);
        widgets::text_at(
            ui,
            r.left_bottom() + vec2(16.0, -size - 19.0),
            &a.name,
            theme::bold(size),
            Color32::WHITE,
            w - 54.0,
        );
        widgets::icon_at(
            ui,
            r.right_bottom() - vec2(24.0, 17.0 + size * 0.44),
            icon::CHEVRON_RIGHT,
            18.0,
            Color32::WHITE,
        );
        widgets::focus_ring(ui, &resp, r, 18.0);
    }
    resp.clicked()
}

fn section(ui: &mut Ui, label: &str, link: Option<Page>, acts: &mut Vec<Action>) {
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(theme::bold(21.0)));
        if let Some(page) = link
            && widgets::icon_button(ui, icon::CHEVRON_RIGHT, 15.0, label, false).clicked()
        {
            acts.push(Action::Go(page));
        }
    });
}

fn album(ui: &mut Ui, c: &Card, w: f32) -> bool {
    let (r, hit) = ui.allocate_exact_size(vec2(w, w + 42.0), Sense::click());
    let hit = widgets::named(hit, &c.title).on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(r) {
        let cover = Rect::from_min_size(r.min, vec2(w, w));
        widgets::paint_cover(ui, cover, &c.thumbs, 10.0, 1.0);
        ui.painter().rect_stroke(
            cover,
            10.0,
            (1.0, theme::glass(if hit.hovered() { 0.42 } else { 0.12 })),
            egui::StrokeKind::Inside,
        );
        widgets::text_at(
            ui,
            cover.left_bottom() + vec2(0.0, 6.0),
            &c.title,
            theme::semibold(13.5),
            theme::text(),
            w,
        );
        let artist = c.links.first().map_or(c.subtitle.as_str(), |a| &a.name);
        widgets::text_at(
            ui,
            cover.left_bottom() + vec2(0.0, 24.0),
            artist,
            theme::regular(12.0),
            theme::text_dim(),
            w,
        );
        widgets::focus_ring(ui, &hit, r, 10.0);
    }
    hit.on_hover_text(&c.title).clicked()
}

pub(super) fn show(app: &mut App, ui: &mut Ui, now: f64) -> bool {
    if app.discover.more {
        if widgets::pill(ui, crate::tr!("rubioh-discover"), Some(icon::CHEVRON_LEFT), false).clicked() {
            app.discover.more = false;
            app.discover.invalidate();
        }
        return true;
    }
    update(app, ui, now);
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::tr!("rubioh-discover")).font(theme::bold(34.0)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::pill(ui, crate::tr!("rubioh-more"), Some(icon::CHEVRON_RIGHT), false).clicked() {
                app.discover.more = true;
            }
        });
    });
    ui.add_space(6.0);
    let rows = pages::Rows::new(app, now);
    let Some(s) = app.discover.selection.as_ref() else {
        return false;
    };
    if !s.artists.is_empty() {
        let w = (ui.available_width() - 14.0 * (s.artists.len() - 1) as f32) / s.artists.len() as f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            for a in &s.artists {
                let photo = app.artist_pics.get(&a.id).and_then(|p| p.as_ref()).map(|p| p.url.as_str());
                if artist(ui, a, photo, w.min(490.0)) {
                    app.actions.push(Action::Open(Target::Artist(a.id.clone())));
                }
            }
        });
    }
    let tracks = |ui: &mut Ui, acts: &mut Vec<Action>| {
        let local = s.history && app.discover.fallback;
        let heading = if local {
            crate::tr!("rubioh-local")
        } else if s.history {
            crate::tr!("rubioh-recent")
        } else {
            crate::tr!("rubioh-recommended")
        };
        section(
            ui,
            heading,
            (s.history && !local).then_some(Page::Library(super::LibTab::History)),
            acts,
        );
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (i, t) in s.tracks.iter().enumerate() {
                let available = !(local || app.offline) || crate::downloads::is_listed(t);
                let mut opts = rows.opts(&app.liked, t, None, false);
                opts.plays_col = false;
                let resp = ui.add_enabled_ui(available, |ui| widgets::track_row(ui, t, &opts, acts)).inner;
                if !available {
                    resp.on_disabled_hover_text(crate::tr!("rubioh-offline"));
                } else if widgets::row_activated(ui, &resp, rows.transfer_pick) {
                    let mut queue = s.tracks.clone();
                    let mut index = i;
                    if local || app.offline {
                        index = queue[..i].iter().filter(|t| crate::downloads::is_listed(t)).count();
                        queue.retain(crate::downloads::is_listed);
                    }
                    acts.push(rows.play(Action::Play(queue, index)));
                }
            }
        });
    };
    let releases = |ui: &mut Ui, acts: &mut Vec<Action>| {
        section(ui, crate::tr!("rubioh-releases"), Some(Page::NewReleases), acts);
        let cols = 3;
        let w = ((ui.available_width() - 12.0 * (cols - 1) as f32) / cols as f32).min(188.0);
        for row in s.albums.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for card in row {
                    if album(ui, card, w) {
                        acts.push(Action::Open(card.target.clone()));
                    }
                }
            });
        }
    };
    if !s.tracks.is_empty() && !s.albums.is_empty() && ui.available_width() >= 560.0 {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            ui.columns(2, |cols| {
                cols[0].spacing_mut().item_spacing.x = 6.0;
                cols[1].spacing_mut().item_spacing.x = 6.0;
                tracks(&mut cols[0], &mut app.actions);
                releases(&mut cols[1], &mut app.actions);
            });
        });
    } else {
        if !s.tracks.is_empty() {
            tracks(ui, &mut app.actions);
        }
        if !s.albums.is_empty() {
            releases(ui, &mut app.actions);
        }
    }
    if app.load_failed || (s.artists.is_empty() && s.tracks.is_empty() && s.albums.is_empty()) {
        if app.load_failed || app.home_loading {
            pages::placeholder(app, ui, now, 2, 140.0);
        } else {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    fn song(id: &str) -> Track {
        Track {
            id: id.into(),
            artists: vec![Link {
                id: Some(id.into()),
                name: id.into(),
            }],
            ..Track::default()
        }
    }
    fn artist(id: &str) -> Card {
        Card {
            title: id.into(),
            subtitle: String::new(),
            links: vec![],
            round: true,
            target: Target::Artist(id.into()),
            album: None,
            thumbs: vec![],
        }
    }

    #[test]
    fn known_subscription_and_unfamiliar_suggestion_take_priority() {
        let suggestions = ["a", "b", "a", "c"].map(|id| from_card(&artist(id)).unwrap());
        let chosen = pair(&[song("a"), song("b")], &[artist("b")], &suggestions);
        assert_eq!(chosen.iter().map(|a| &*a.id).collect::<Vec<_>>(), ["b", "c"]);
        assert_eq!(pair(&[], &[], &suggestions[..1]).len(), 1);
        assert!(pair(&[], &[], &[]).is_empty());
        let ordinary = pair(&[], &[], &suggestions);
        assert_eq!(ordinary.len(), 2);
        assert_ne!(ordinary[0].id, ordinary[1].id);
    }

    #[test]
    fn stale_network_and_local_results_do_not_cross_accounts() {
        let mut d = Discover::default();
        assert!(d.history(0, None));
        d.local(0, vec![song("a")]);
        assert_eq!(d.recent[0].id, "a");
        d = d.next();
        d.local(0, vec![song("b")]);
        d.releases(0, vec![artist("c")]);
        assert!(!d.history(0, Some(vec![song("a")])));
        assert!(d.recent.is_empty() && d.albums.is_empty());
        assert!(d.history(1, None));
        d.local(1, vec![song("new")]);
        assert!(!d.history(1, Some(vec![])));
        d.local(1, vec![song("late")]);
        assert!(d.recent.is_empty());
        assert!(!d.fallback);
    }

    #[test]
    fn recommendations_keep_order_and_obey_explicit_filter() {
        let mut songs = ["a", "b", "c", "b", "d", "e", "f", "g"].map(song);
        songs[2].explicit = true;
        assert_eq!(
            unique(&songs, true).into_iter().map(|t| t.id).collect::<Vec<_>>(),
            ["a", "b", "d", "e", "f"]
        );
        assert_eq!(unique(&songs, false)[2].id, "c");
    }
}
