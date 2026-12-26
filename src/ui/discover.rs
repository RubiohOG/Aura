//! A bounded overview of Home. Its two requests do not own the active page's spinner.
use super::{Action, App, Page, pages, widgets};
use crate::backend::Req;
use crate::model::{Card, Link, ShelfKind, Target, Thumb, Track};
use crate::theme::{self, icon};
use egui::{Color32, Rect, RichText, Sense, Ui, vec2};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

pub(super) mod explore;

#[derive(Default)]
pub(super) struct Discover {
    ticket: u64,
    releases_requested: Option<u64>,
    asked: Option<f64>,
    fallback: bool,
    recent: Vec<Track>,
    plays: HashMap<String, u32>,
    albums: Vec<Card>,
    selection: Option<Selection>,
    pub explore: Option<explore::Picks>,
}

impl Discover {
    pub fn next(&self) -> Self {
        Self {
            ticket: self.ticket.wrapping_add(1),
            ..Self::default()
        }
    }

    pub fn reset(&mut self) {
        *self = self.next();
    }

    pub fn invalidate(&mut self) {
        self.selection = None;
        self.explore = None;
    }

    /// A valid empty history supersedes any local data.
    pub fn history(&mut self, ticket: u64, tracks: Option<Vec<Track>>) -> bool {
        if ticket != self.ticket {
            return false;
        }
        self.fallback = tracks.is_none();
        self.recent = tracks.unwrap_or_default().into_iter().take(100).collect();
        self.plays.clear();
        self.invalidate();
        self.fallback || !self.recent.is_empty()
    }

    pub fn local(&mut self, ticket: u64, local: crate::history::Recent) {
        if ticket != self.ticket || (!self.fallback && self.recent.is_empty()) {
            return;
        }
        if self.fallback {
            self.recent = local.tracks;
        }
        self.plays = local.plays;
        self.invalidate();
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
        Target::Artist(id) if !id.is_empty() && !c.title.trim().is_empty() => Some(Artist {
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

const ARTIST_LIMIT: usize = 5;
const RECENT_LIMIT: usize = 7;

// Keep a release cover for its first credit only. True portraits always win.
fn unique_art(thumbs: &[Thumb], used: &mut HashSet<String>) -> bool {
    crate::model::pick(thumbs, 256).is_some_and(|url| {
        let key = url.split_once("=w").map_or(url, |(base, _)| base);
        !key.is_empty() && used.insert(key.to_owned())
    })
}

#[derive(Default)]
struct ArtistGroups {
    usual: Vec<Artist>,
    recommended: Vec<Artist>,
    // Rows after this index are subscriptions filling gaps in the history.
    heard: usize,
}

impl ArtistGroups {
    fn columns(&self) -> usize {
        usize::from(!self.usual.is_empty()) + usize::from(!self.recommended.is_empty())
    }
}

/// The history has an order, but no reliable timestamps. One place per
/// distinct song, with shared credits counted once for each artist.
fn ranked(recent: &[Track], plays: &HashMap<String, u32>) -> Vec<Artist> {
    let mut positions = HashMap::new();
    let mut songs = HashSet::new();
    let mut candidates = Vec::new();
    for (index, track) in recent.iter().enumerate() {
        if track.id.is_empty() || !songs.insert(&track.id) {
            continue;
        }
        let mut credited = HashSet::new();
        for link in &track.artists {
            let Some(id) = link.id.as_deref().filter(|s| !s.is_empty()) else { continue };
            if link.name.trim().is_empty() || !credited.insert(id) {
                continue;
            }
            let pos = *positions.entry(id).or_insert_with(|| {
                let artist = Artist {
                    id: id.to_owned(),
                    name: link.name.clone(),
                    thumbs: track.thumbs.clone(),
                    portrait: false,
                };
                candidates.push((artist, index, 0_u32));
                candidates.len() - 1
            });
            candidates[pos].2 += 1;
        }
    }
    let score = |(a, index, titles): &(Artist, usize, u32)| {
        let variety = *titles as f32 / (*titles as f32 + 2.0);
        let recency = 10.0 / (10.0 + *index as f32);
        let count = plays.get(&a.id).copied().unwrap_or_default() as f32;
        // A loop on this Mac can break a tie, but cannot outweigh the other signals.
        0.45 * variety + 0.35 * recency + 0.20 * count / (count + 5.0)
    };
    candidates.sort_by(|a, b| score(b).total_cmp(&score(a)));
    candidates.into_iter().take(ARTIST_LIMIT).map(|(a, _, _)| a).collect()
}

fn groups(recent: &[Track], plays: &HashMap<String, u32>, followed: &[Card], suggestions: &[Artist]) -> ArtistGroups {
    let mut usual = ranked(recent, plays);
    let heard = usual.len();
    let mut known: HashSet<_> = recent.iter().flat_map(|t| t.artists.iter().filter_map(|a| a.id.as_deref())).collect();
    for card in followed {
        if let Target::Artist(id) = &card.target {
            known.insert(id.as_str());
            if usual.len() < ARTIST_LIMIT && !usual.iter().any(|a| a.id == *id) && let Some(a) = from_card(card) {
                usual.push(a);
            }
        }
    }

    // Keep two familiar suggestions and three discoveries when possible.
    // Either pool can fill the other one's gaps. Preserve the feed's order.
    let mut familiar = Vec::<usize>::new();
    let mut fresh = Vec::<usize>::new();
    for (index, artist) in suggestions.iter().enumerate() {
        let pool = if known.contains(artist.id.as_str()) { &mut familiar } else { &mut fresh };
        if pool.len() < ARTIST_LIMIT && !usual.iter().any(|a| a.id == artist.id)
            && !pool.iter().any(|&i| suggestions[i].id == artist.id)
        {
            pool.push(index);
        }
        if familiar.len() == ARTIST_LIMIT && fresh.len() == ARTIST_LIMIT {
            break;
        }
    }
    familiar.truncate((ARTIST_LIMIT / 2).max(ARTIST_LIMIT - fresh.len()));
    fresh.truncate(ARTIST_LIMIT - familiar.len());
    fresh.extend(familiar);
    fresh.sort_unstable();
    let mut recommended: Vec<_> = fresh.into_iter().map(|i| suggestions[i].clone()).collect();
    let mut art = HashSet::new();
    for a in usual.iter_mut().chain(&mut recommended).filter(|a| !a.portrait) {
        let portrait = followed.iter().find(|c| matches!(&c.target, Target::Artist(id) if *id == a.id) && !c.thumbs.is_empty())
            .map(|c| &c.thumbs)
            .or_else(|| suggestions.iter().find(|b| b.id == a.id && b.portrait).map(|b| &b.thumbs));
        if let Some(thumbs) = portrait {
            a.thumbs.clone_from(thumbs);
            a.portrait = true;
        } else if !unique_art(&a.thumbs, &mut art) {
            a.thumbs.clear();
        }
    }
    ArtistGroups { usual, recommended, heard }
}

#[derive(Default)]
struct Selection {
    artists: ArtistGroups,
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
        .take(RECENT_LIMIT)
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
            let suggest = !shelf.own && !shelf.speed_dial;
            match &shelf.kind {
                ShelfKind::Songs {
                    tracks, episodes: false, ..
                } => {
                    for t in tracks.iter().filter(|t| !hide || !t.explicit) {
                        if suggest {
                            suggestions.extend(by(&t.artists, &t.thumbs));
                        }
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
                        if suggest {
                            suggestions.extend(from_card(c));
                        }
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
    // Home's order takes precedence over releases, before their personalized sort.
    suggestions.extend(albums.iter().filter_map(|c| from_card(c)));
    let artists = groups(recent, &app.discover.plays, followed, &suggestions);
    albums.sort_by_key(|c| !c.links.iter().any(|a| a.id.as_ref().is_some_and(|id| preferred.contains(id))));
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
        #[serde(default)]
        followed: Vec<Card>,
        albums: Vec<Card>,
    }
    let bytes = std::fs::read(app.backend.data_dir().join("discover-fixture.json")).ok()?;
    let data: Sample = serde_json::from_slice(&bytes).ok()?;
    let suggestions = data.artists.iter().filter_map(from_card).collect::<Vec<_>>();
    Some(Selection {
        artists: groups(&data.recent, &HashMap::new(), &data.followed, &suggestions),
        history: !data.recent.is_empty(),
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
    refresh(app, ui, now);
    if app.discover.selection.as_ref().is_none_or(|s| s.hidden != app.hide_explicit) {
        app.discover.selection = Some(select(app));
    }
}

// Both pages use the same history ticket, including when Explore opens first.
fn refresh(app: &mut App, ui: &Ui, now: f64) {
    let d = &mut app.discover;
    let interval = if d.fallback { 60.0 } else { 900.0 };
    if d.asked.is_none_or(|t| now - t >= interval) {
        d.ticket = d.ticket.wrapping_add(1);
        d.asked = Some(now);
        if app.logged_in {
            app.backend.request(Req::DiscoverHistory(d.ticket));
        }
    }
    if app.page == Page::Discover && d.releases_requested != Some(d.ticket) && (d.albums.is_empty() || !d.fallback) {
        d.releases_requested = Some(d.ticket);
        app.backend.request(Req::DiscoverReleases(d.ticket));
    }
    if d.fallback
        && let Some(t) = d.asked
    {
        ui.ctx().request_repaint_after(Duration::from_secs_f64((t + 60.0 - now).max(0.1)));
    }
}

const COLUMN_GAP: f32 = 20.0;
const COVER_GAP: f32 = 12.0;
const CAPTION: f32 = 42.0;
const SONG_GAP: f32 = 2.0;
const MIN_COVER: f32 = 128.0;
const THREE_COVERS: f32 = 3.0 * MIN_COVER + 2.0 * COVER_GAP;

struct Layout {
    split: bool,
    columns: usize,
    cover: f32,
    song_count: usize,
    song_height: f32,
    artist_columns: usize,
    artist_width: f32,
}

impl Layout {
    // Use the page's actual content width. A docked drawer takes space, a floating one doesn't.
    fn new(width: f32, tracks: usize, albums: usize, artists: usize, row_height: f32) -> Self {
        let half = (width - COLUMN_GAP) * 0.5;
        let split = tracks > 0 && albums > 0 && half >= THREE_COVERS;
        let shelf = if split { half } else { width };
        let columns = if tracks == 0 && albums == 6 && shelf >= 6.0 * 180.0 + 5.0 * COVER_GAP {
            6
        } else if shelf >= THREE_COVERS {
            3
        } else if shelf >= 2.0 * MIN_COVER + COVER_GAP {
            2
        } else {
            1
        };
        let cover = ((shelf + COVER_GAP) / columns as f32 - COVER_GAP).max(0.0);
        // Don't stretch a partial history across the height of two rows of releases.
        let two_rows = split && albums > columns;
        let height = 2.0 * (cover + CAPTION) + COVER_GAP;
        // Add real history entries on wide screens before stretching the rows.
        let capacity = ((height + SONG_GAP) / (row_height.max(82.0) + SONG_GAP)).floor() as usize;
        let song_count = tracks.min(if two_rows { capacity.clamp(5, RECENT_LIMIT) } else { 5 });
        let song_height = if two_rows && song_count >= 5 {
            ((height + SONG_GAP) / song_count as f32 - SONG_GAP).max(row_height)
        } else {
            row_height
        };
        let artist_columns = if artists > 1 && half >= 210.0 { 2 } else { 1 };
        let artist_width = if artist_columns == 2 { half } else { width };
        Self { split, columns, cover, song_count, song_height, artist_columns, artist_width }
    }
}

const ARTIST_ROW: f32 = 66.0;

fn artist_panel(
    ui: &mut Ui,
    label: &str,
    artists: &[Artist],
    heard: usize,
    width: f32,
    tone: Color32,
    mut row: impl FnMut(&Ui, Rect, &Artist, bool),
) {
    ui.add_space(12.0);
    let (heading, _) = ui.allocate_exact_size(vec2(width, 31.0), Sense::hover());
    let size = if width < 270.0 { 17.0 } else { 21.0 };
    widgets::text_at(ui, heading.left_center() - vec2(0.0, size * 0.6), label, theme::bold(size), theme::text(), width);
    let (r, _) = ui.allocate_exact_size(vec2(width, ARTIST_ROW * artists.len() as f32), Sense::hover());
    if !ui.is_rect_visible(r) {
        return;
    }
    let radius = 15.0;
    let painter = ui.painter();
    let base = theme::lerp_color(super::rubioh::BASE, Color32::from_rgb(35, 38, 48), 0.38);
    let tint = theme::lerp_color(base, tone, 0.23);
    painter.rect_filled(r, radius, base);
    painter.rect_filled(r.with_max_x(r.left() + 2.0 * radius), radius, tint);
    super::shell::hgradient(painter, r.with_min_x(r.left() + radius).with_max_x(r.right() - radius), tint, base);
    painter.rect_stroke(r, radius, (1.0, theme::glass(0.12)), egui::StrokeKind::Inside);
    for (index, artist) in artists.iter().enumerate() {
        let item = Rect::from_min_size(r.min + vec2(0.0, ARTIST_ROW * index as f32), vec2(width, ARTIST_ROW));
        if ui.is_rect_visible(item) {
            if index > 0 {
                painter.hline(item.left() + 69.0..=item.right() - 13.0, item.top(), (1.0, theme::glass(0.09)));
            }
            row(ui, item, artist, index >= heard);
        }
    }
}

fn artist(ui: &Ui, r: Rect, a: &Artist, photo: Option<&str>, following: bool) -> bool {
    let resp = ui.interact(r, ui.make_persistent_id(("discover-artist", &a.id)), Sense::click());
    let resp = widgets::named(resp, &a.name).on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(r.shrink(3.0), 12.0, theme::glass(0.08));
    }
    let portrait = photo.map(|url| [Thumb { url: url.to_owned(), width: 544, height: 544 }]);
    let thumbs = portrait.as_ref().map_or(a.thumbs.as_slice(), |v| v.as_slice());
    let avatar = Rect::from_center_size(r.left_center() + vec2(35.0, 0.0), vec2(44.0, 44.0));
    if thumbs.is_empty() {
        widgets::artist_initials(ui, avatar, &a.name);
    } else {
        widgets::paint_cover(ui, avatar, thumbs, 22.0, 1.0);
    }
    ui.painter().circle_stroke(avatar.center(), 22.0, (1.0, theme::glass(0.16)));
    let size = if r.width() < 270.0 { 15.0 } else { 18.0 };
    let width = (r.width() - 107.0).max(0.0);
    let pos = r.left_center() + vec2(69.0, if following { -19.0 } else { -size * 0.6 });
    widgets::text_at(ui, pos, &a.name, theme::bold(size), theme::text(), width);
    if following {
        widgets::text_at(ui, pos + vec2(0.0, 23.0), crate::tr!("rubioh-following"), theme::regular(12.0), theme::text_dim(), width);
    }
    widgets::icon_at(ui, r.right_center() - vec2(21.0, 0.0), icon::CHEVRON_RIGHT, 17.0, theme::text());
    widgets::focus_ring(ui, &resp, r.shrink(2.0), 12.0);
    resp.on_hover_text(&a.name).clicked()
}

fn section(ui: &mut Ui, label: &str, link: Option<Page>, acts: &mut Vec<Action>) {
    ui.add_space(12.0);
    // Reserve the chevron's height even when the heading has no destination.
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 31.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.label(RichText::new(label).font(theme::bold(21.0)));
        if let Some(page) = link
            && widgets::icon_button(ui, icon::CHEVRON_RIGHT, 15.0, label, false).clicked()
        {
            acts.push(Action::Go(page));
        }
    });
}

fn album(ui: &mut Ui, c: &Card, w: f32, acts: &mut Vec<Action>) -> bool {
    let (r, hit) = ui.allocate_exact_size(vec2(w, w + CAPTION), Sense::click());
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
        widgets::linked_text(
            ui,
            cover.left_bottom() + vec2(0.0, 24.0),
            artist,
            c.links.first().map_or(&[], std::slice::from_ref),
            theme::regular(12.0),
            theme::text_dim(),
            w,
            acts,
        );
        widgets::focus_ring(ui, &hit, r, 10.0);
    }
    hit.on_hover_text(&c.title).clicked()
}

pub(super) fn header(ui: &mut Ui, actions: &mut Vec<Action>, discover: bool) {
    let home = crate::tr!("settings-home");
    let overview = crate::tr!("rubioh-discover");
    let (title, label, arrow, destination) = if discover {
        (overview, home, icon::CHEVRON_LEFT, Page::Home)
    } else {
        (home, overview, icon::CHEVRON_RIGHT, Page::Discover)
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(theme::bold(34.0)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::pill(ui, label, Some(arrow), false).clicked() {
                actions.push(Action::Go(destination));
            }
        });
    });
    ui.add_space(6.0);
}

pub(super) fn show(app: &mut App, ui: &mut Ui, now: f64) {
    update(app, ui, now);
    header(ui, &mut app.actions, true);
    let rows = pages::Rows::new(app, now);
    let Some(s) = app.discover.selection.as_ref() else {
        return;
    };
    let base = &crate::preset::active().app.row_look;
    let layout = Layout::new(ui.available_width(), s.tracks.len(), s.albums.len(), s.artists.columns(), base.height);
    let look = crate::preset::RowLook {
        height: layout.song_height,
        thumb_px: base.thumb_px.max((layout.song_height * 0.6).min(64.0)),
        ..base.clone()
    };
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
            ui.spacing_mut().item_spacing.y = SONG_GAP;
            let visible = &s.tracks[..layout.song_count];
            for (i, t) in visible.iter().enumerate() {
                let available = !(local || app.offline) || crate::downloads::is_listed(t);
                let mut opts = rows.opts(&app.liked, t, None, false);
                opts.plays_col = false;
                let resp = ui.add_enabled_ui(available, |ui| widgets::track_row_with_look(ui, t, &opts, None, acts, &look, None)).inner;
                if !available {
                    resp.on_disabled_hover_text(crate::tr!("rubioh-offline"));
                } else if widgets::row_activated(ui, &resp, rows.transfer_pick) {
                    let mut queue = visible.to_vec();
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
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(COVER_GAP, COVER_GAP);
            for row in s.albums.chunks(layout.columns) {
                ui.horizontal(|ui| {
                    for card in row {
                        if album(ui, card, layout.cover, acts) {
                            acts.push(Action::Open(card.target.clone()));
                        }
                    }
                });
            }
        });
    };
    if layout.split {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = COLUMN_GAP;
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
    if s.artists.columns() > 0 {
        let tones = super::glass_bar::reflection_colors(app, ui);
        let groups = &s.artists;
        let usual = if groups.heard < groups.usual.len() {
            crate::tr!("rubioh-your-artists")
        } else {
            crate::tr!("rubioh-on-repeat")
        };
        let panels = [
            (usual, &groups.usual, groups.heard),
            (crate::tr!("rubioh-recommended-artists"), &groups.recommended, groups.recommended.len()),
        ];
        let mut draw = |ui: &mut Ui, index: usize| {
            let (label, artists, heard) = panels[index];
            if artists.is_empty() {
                return;
            }
            // Keep at most one portrait lookup per panel. The rest can use the
            // thumbnails already in Home, subscriptions or the shared cache.
            let lookup = artists.iter().find(|a| !a.portrait).map(|a| &a.id);
            artist_panel(ui, label, artists, heard, layout.artist_width, tones[index], |ui, rect, a, following| {
                if !app.offline && !app.discover.fallback && lookup == Some(&a.id) && !app.artist_pics.contains_key(&a.id) {
                    app.artist_pics.insert(a.id.clone(), None);
                    app.backend.request(Req::ArtistPicture { id: a.id.clone(), name: a.name.clone() });
                }
                let photo = app.artist_pics.get(&a.id).and_then(|p| p.as_ref()).map(|p| p.url.as_str());
                if artist(ui, rect, a, photo, following) {
                    app.actions.push(Action::Open(Target::Artist(a.id.clone())));
                }
            });
        };
        if layout.artist_columns == 2 {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = COLUMN_GAP;
                ui.columns(2, |cols| {
                    draw(&mut cols[0], 0);
                    draw(&mut cols[1], 1);
                });
            });
        } else {
            draw(ui, 0);
            draw(ui, 1);
        }
    }
    if app.load_failed || (s.artists.columns() == 0 && s.tracks.is_empty() && s.albums.is_empty()) {
        if app.load_failed || app.home_loading {
            pages::placeholder(app, ui, now, 2, 140.0);
        } else {
            ui.label(RichText::new(crate::tr!("nav-empty")).color(theme::text_dim()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_and_artists_finish_on_the_same_grid() {
        for width in [836.0, 964.0, 1080.0, 1644.0, 1644.5] {
            let grid = Layout::new(width, 5, 6, 2, 56.0);
            assert!(grid.split);
            assert_eq!(grid.columns, 3);
            let shelf = 3.0 * grid.cover + 2.0 * COVER_GAP;
            assert!((shelf - grid.artist_width).abs() < 0.01);
            assert!((2.0 * shelf + COLUMN_GAP - width).abs() < 0.01);
            let songs = 5.0 * grid.song_height + 4.0 * SONG_GAP;
            let releases = 2.0 * (grid.cover + CAPTION) + COVER_GAP;
            assert!((songs - releases).abs() < 0.01);
        }
    }

    #[test]
    fn wide_history_uses_real_tracks_and_keeps_the_release_grid_aligned() {
        for (width, tracks, expected) in [(965.0, 7, 5), (1360.0, 7, 6), (1644.0, 7, 7), (1644.0, 6, 6)] {
            let grid = Layout::new(width, tracks, 6, 2, 56.0);
            assert_eq!(grid.song_count, expected);
            let height = (grid.song_height + SONG_GAP) * expected as f32 - SONG_GAP;
            assert!((height - (2.0 * (grid.cover + CAPTION) + COVER_GAP)).abs() < 0.01);
        }
        assert_eq!(Layout::new(700.0, 7, 6, 2, 56.0).song_count, 5);
    }

    #[test]
    fn a_docked_panel_keeps_the_covers_readable() {
        for (width, columns, artists) in [(835.0, 3, 2), (624.0, 3, 2), (460.0, 3, 2), (400.0, 2, 1), (250.0, 1, 1)] {
            let grid = Layout::new(width, 5, 6, 2, 56.0);
            assert!(!grid.split);
            assert_eq!(grid.columns, columns);
            assert_eq!(grid.artist_columns, artists);
            assert!(grid.cover >= MIN_COVER);
            assert_eq!(grid.song_height, 56.0);
            assert!(((grid.cover + COVER_GAP) * columns as f32 - COVER_GAP - width).abs() < 0.01);
            assert!(((grid.artist_width + COLUMN_GAP) * artists as f32 - COLUMN_GAP - width).abs() < 0.01);
        }
    }

    #[test]
    fn incomplete_overviews_do_not_reserve_an_empty_column_or_stretch_one_song() {
        let releases = Layout::new(1644.0, 0, 6, 1, 56.0);
        assert!(!releases.split);
        assert_eq!(releases.columns, 6);
        assert_eq!(releases.artist_width, 1644.0);
        assert!(!Layout::new(1644.0, 5, 0, 0, 56.0).split);
        assert_eq!(Layout::new(1644.0, 1, 6, 2, 56.0).song_height, 56.0);
    }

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

    fn ids(list: &[Artist]) -> Vec<&str> {
        list.iter().map(|a| a.id.as_str()).collect()
    }

    #[test]
    fn ten_distinct_artists_keep_known_and_new_suggestions_in_feed_order() {
        let recent = ["a", "b", "c", "d", "e", "f"].map(song);
        let suggestions = ["d", "f", "g", "a", "g", "h", "i", "j", "k"].map(|id| from_card(&artist(id)).unwrap());
        let chosen = groups(&recent, &HashMap::new(), &[artist("h")], &suggestions);
        assert_eq!(ids(&chosen.usual), ["a", "b", "c", "d", "e"]);
        assert_eq!(chosen.heard, 5);
        assert_eq!(ids(&chosen.recommended), ["f", "g", "h", "i", "j"]);
    }

    #[test]
    fn suggestions_balance_both_pools_and_fill_from_either_side() {
        let recent = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"].map(song);
        let suggestions = ["f", "g", "h", "i", "j", "k", "l", "m"].map(|id| from_card(&artist(id)).unwrap());
        let pick = |limit| groups(&recent, &HashMap::new(), &[], &suggestions[..limit]);
        assert_eq!(ids(&pick(8).recommended), ["f", "g", "k", "l", "m"]);
        assert_eq!(ids(&pick(6).recommended), ["f", "g", "h", "i", "k"]);
        assert_eq!(ids(&pick(5).recommended), ["f", "g", "h", "i", "j"]);
    }

    #[test]
    fn the_release_credit_opens_only_the_artist_and_the_cover_opens_only_the_record() {
        let ctx = egui::Context::default();
        let card = Card {
            target: Target::Album("record".into()),
            links: vec![Link { name: "Singer".into(), id: Some("UCtest".into()) }],
            round: false,
            ..artist("Record")
        };
        let render = |events| {
            let mut out = Vec::new();
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(320.0, 300.0))),
                events, ..Default::default()
            };
            ctx.run_ui(raw, |ui| {
                if album(ui, &card, 180.0, &mut out) {
                    out.push(Action::Open(card.target.clone()));
                }
            }).textures_delta.clear();
            out
        };
        render(vec![]);
        for (y, expected) in [(210.0, Target::Artist("UCtest".into())), (90.0, card.target.clone())] {
            let pos = egui::pos2(12.0, y);
            let press = |pressed| egui::Event::PointerButton {
                pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE,
            };
            render(vec![egui::Event::PointerMoved(pos), press(true)]);
            let out = render(vec![press(false)]);
            assert!(matches!(out.as_slice(), [Action::Open(target)] if target == &expected));
        }
    }

    #[test]
    fn each_visible_artist_opens_its_own_target() {
        let recent = ["a", "b", "c", "d", "e"].map(song);
        let suggestions = ["f", "g", "h", "i", "j"].map(|id| from_card(&artist(id)).unwrap());
        let chosen = groups(&recent, &HashMap::new(), &[], &suggestions);
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(840.0, 480.0));
        let render = |events| {
            let mut rows = Vec::new();
            let mut opened = Vec::new();
            let raw = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            ctx.run_ui(raw, |ui| {
                ui.columns(2, |cols| {
                    for (col, artists) in cols.iter_mut().zip([&chosen.usual, &chosen.recommended]) {
                        artist_panel(col, "Artists", artists, 5, 400.0, Color32::GRAY, |ui, r, a, followed| {
                            rows.push(r.center());
                            if super::artist(ui, r, a, None, followed) {
                                opened.push(a.id.clone());
                            }
                        });
                    }
                });
            }).textures_delta.clear();
            (rows, opened)
        };
        let (rows, _) = render(vec![]);
        assert_eq!(rows.len(), 10);
        for (pos, expected) in rows.into_iter().zip("abcdefghij".chars()) {
            let press = |pressed| egui::Event::PointerButton {
                pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE,
            };
            render(vec![egui::Event::PointerMoved(pos), press(true)]);
            let (_, opened) = render(vec![press(false)]);
            assert_eq!(opened, [expected.to_string()]);
        }
    }

    #[test]
    fn subscriptions_only_fill_missing_rows_and_never_repeat() {
        let followed = ["b", "d", "d", "e", "f"].map(artist);
        let suggestions = ["e", "a", "g", "g"].map(|id| from_card(&artist(id)).unwrap());
        let chosen = groups(&["a", "b", "c"].map(song), &HashMap::new(), &followed, &suggestions);
        assert_eq!(chosen.heard, 3);
        assert_eq!(ids(&chosen.usual), ["a", "b", "c", "d", "e"]);
        assert_eq!(ids(&chosen.recommended), ["g"]);
        let empty = groups(&[], &HashMap::new(), &[], &suggestions);
        assert!(empty.usual.is_empty());
        assert_eq!(ids(&empty.recommended), ["e", "a", "g"]);
        assert_eq!(empty.columns(), 1);
        assert_eq!(groups(&[], &HashMap::new(), &[], &[]).columns(), 0);
    }

    #[test]
    fn recency_variety_and_local_repeats_are_independent() {
        let mut tracks = ["a", "b", "b"].map(song);
        tracks[1].artists.push(song("b").artists.remove(0));
        let counts = HashMap::from([("b".to_string(), 8), ("other".to_string(), 100)]);
        assert_eq!(ids(&ranked(&tracks, &HashMap::new())), ["a", "b"]);
        assert_eq!(ids(&ranked(&tracks, &counts)), ["b", "a"]);
        tracks[2].id = "another song".into();
        assert_eq!(ids(&ranked(&tracks, &HashMap::new())), ["b", "a"]);
    }

    fn local(id: &str) -> crate::history::Recent {
        crate::history::Recent { tracks: vec![song(id)], plays: HashMap::from([(id.to_string(), 5)]) }
    }

    #[test]
    fn local_counts_do_not_replace_remote_tracks() {
        let mut d = Discover::default();
        assert!(d.history(0, Some(vec![song("remote")])));
        d.local(0, local("other"));
        assert_eq!(d.recent[0].id, "remote");
        assert_eq!(d.plays["other"], 5);
        d.reset();
        assert!(d.plays.is_empty());
    }

    #[test]
    fn stale_network_and_local_results_do_not_cross_accounts() {
        let mut d = Discover::default();
        assert!(d.history(0, None));
        d.local(0, local("a"));
        assert_eq!(d.recent[0].id, "a");
        d = d.next();
        d.local(0, local("b"));
        d.releases(0, vec![artist("c")]);
        assert!(!d.history(0, Some(vec![song("a")])));
        assert!(d.recent.is_empty() && d.albums.is_empty());
        assert!(d.history(1, None));
        d.local(1, local("new"));
        assert!(!d.history(1, Some(vec![])));
        d.local(1, local("late"));
        assert!(d.recent.is_empty() && d.plays.is_empty());
        assert!(!d.fallback);
    }

    #[test]
    fn recommendations_keep_order_and_obey_explicit_filter() {
        let mut songs = ["a", "b", "c", "b", "d", "e", "f", "g"].map(song);
        songs[2].explicit = true;
        assert_eq!(
            unique(&songs, true).into_iter().map(|t| t.id).collect::<Vec<_>>(),
            ["a", "b", "d", "e", "f", "g"]
        );
        assert_eq!(unique(&songs, false)[2].id, "c");
    }
}
