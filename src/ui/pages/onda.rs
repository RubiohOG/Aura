//! Layout shared by the dark Mac pages. Artwork belongs to its page, the
//! surrounding glass belongs to the track playing in the shared queue.
use super::{Action, Card, Color32, Rect, Sense, Ui, icon, theme, vec2, widgets};
use crate::ui::shell;
use egui::{Align, Layout, RichText, pos2};

pub(super) const RADIUS: f32 = 21.0;
pub(super) const GAP: f32 = 18.0;
const EXPLORE_ARTISTS: &str = "ex-artists";
pub(in crate::ui) const GUTTER: f32 = 30.0;

/// A reduced header leaves room for playable rows above the floating bar.
pub(in crate::ui) fn short_window(ui: &Ui) -> bool {
    ui.ctx().content_rect().height() < 630.0
}

pub(super) fn header_scale(height: f32) -> f32 {
    ((height - 480.0) / 160.0).clamp(0.0, 1.0)
}

/// Work from the actual space after rails, window zoom, and any pinned panel.
/// A row of large covers should span its column, without a partial last tile.
pub(super) fn columns(width: f32, min: f32, limit: usize) -> (usize, f32) {
    let n = (((width + GAP) / (min + GAP)).floor() as usize).clamp(1, limit);
    let side = ((width - GAP * (n - 1) as f32) / n as f32).max(0.0);
    (n, side)
}

pub(super) fn outline(ui: &Ui, r: Rect, radius: f32) {
    ui.painter().rect_stroke(r, radius, (1.0, theme::glass(0.105)), egui::StrokeKind::Inside);
}

/// A horizontal fade using the same two-by-two ramp as the player header.
/// No framebuffer copies or large per-page blurred images.
pub(super) fn fade(ui: &Ui, r: Rect, radius: f32, tint: Color32) {
    if !ui.is_rect_visible(r) {
        return;
    }
    let ramp = shell::ramp_texture(ui.ctx());
    let uv = Rect::from_min_max(pos2(0.32, 0.75), pos2(0.77, 0.75));
    ui.painter()
        .add(egui::epaint::RectShape::filled(r, radius, tint).with_texture(ramp.id(), uv));
}

pub(in crate::ui) fn photo(ui: &Ui, r: Rect, images: &[crate::model::Thumb], accent: Color32, focus: f32) {
    if !ui.is_rect_visible(r) {
        return;
    }
    ui.painter()
        .rect_filled(r, RADIUS, theme::lerp_color(super::super::rubioh::BASE, accent, 0.32));
    widgets::banner(ui, images, r, RADIUS, focus, Color32::WHITE);
    fade(ui, r, RADIUS, Color32::from_rgb(6, 10, 23));
    shell::picture_wash(
        ui.painter(),
        r,
        egui::CornerRadius::same(RADIUS as u8),
        RADIUS,
        egui::Rangef::new(r.center().y, r.bottom()),
        0.10,
        0.64,
    );
    outline(ui, r, RADIUS);
}

pub(in crate::ui) fn heading(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).font(theme::bold(22.0)).color(theme::text()));
}

pub(in crate::ui) fn title(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).font(theme::bold(35.0)).color(theme::text()));
}

/// A name may contain a biography or the credits of an entire compilation.
/// Keep the actions within the panel, and offer the full name on hover.
pub(super) fn name(ui: &mut Ui, text: &str, size: f32, lines: usize) {
    let width = ui.available_width();
    let g = widgets::galley_wrapped(ui, text, theme::bold(size), theme::text(), width, lines);
    let (r, _) = ui.allocate_exact_size(vec2(width, g.size().y), Sense::hover());
    widgets::galley_tipped(ui, r.min, g, theme::text(), text);
}

pub(super) fn padded(ui: &mut Ui, r: Rect, contents: impl FnOnce(&mut Ui)) {
    let mut body = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(Layout::top_down(Align::Min)));
    body.set_clip_rect(r.intersect(ui.clip_rect()));
    contents(&mut body);
}

/// Shelf navigation and continuation requests stay with the native scroll area.
/// Only the tile size and the spacing between sections change.
pub(super) fn shelf(
    ui: &mut Ui,
    id: &str,
    title: &str,
    cards: &[Card],
    acts: &mut Vec<Action>,
    button: Option<widgets::HeaderButton>,
    more: bool,
) -> (bool, bool) {
    if cards.is_empty() {
        return (false, false);
    }
    let round = cards[0].round;
    let full = ui.available_width();
    let (n, side) = if id == EXPLORE_ARTISTS {
        // Leave the names above the player when mixes and artists share a desktop page.
        columns(full, 102.0, 11)
    } else if round {
        columns(full, if full > 700.0 { 125.0 } else { 78.0 }, if full > 700.0 { 9 } else { 5 })
    } else {
        columns(
            full,
            if full < 540.0 {
                115.0
            } else if full > 880.0 {
                166.0
            } else {
                147.0
            },
            7,
        )
    };
    let mut clicked = false;
    let mut nudge = 0;
    ui.horizontal(|ui| {
        ui.set_min_height(38.0);
        let arrows = cards.len() > n;
        let space = button.as_ref().map_or(0.0, |b| widgets::pill_width(ui, b.label, b.glyph) + 10.0) + if arrows { 84.0 } else { 0.0 };
        ui.allocate_ui(vec2((full - space).max(50.0), 30.0), |ui| {
            ui.add(egui::Label::new(RichText::new(title).font(theme::bold(22.0))).truncate());
        });
        if arrows || button.is_some() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if arrows {
                    let (left, right) = widgets::shelf_arrows(ui, id, more);
                    let mut arrow = |on, glyph, hint: &str| {
                        ui.add_enabled_ui(on, |ui| widgets::icon_button(ui, glyph, 16.0, hint, false))
                            .inner
                            .clicked()
                    };
                    if arrow(right, icon::CHEVRON_RIGHT, &crate::tr!("ui-scroll-right", title = title)) {
                        nudge = 1;
                    }
                    if arrow(left, icon::CHEVRON_LEFT, &crate::tr!("ui-scroll-left", title = title)) {
                        nudge = -1;
                    }
                }
                if let Some(b) = button {
                    let mut resp = ui.add_enabled_ui(b.enabled, |ui| widgets::pill(ui, b.label, b.glyph, false)).inner;
                    if let Some(hint) = b.hint {
                        resp = resp.on_hover_text(hint);
                    }
                    clicked = resp.clicked();
                }
            });
        }
    });
    ui.add_space(6.0);
    let end = widgets::h_scroll(ui, id, nudge, cards.len(), side, GAP, |ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for c in cards {
            widgets::card(ui, c, side, false, None, acts);
        }
    })
    .1;
    (end, clicked)
}

pub(super) fn artist_header(ui: &mut Ui, artist: &crate::backend::ArtistPage, accent: Color32, controls: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    let pad = (w * 0.034).clamp(16.0, 36.0);
    let window = ui.ctx().content_rect().height();
    let scale = header_scale(window);
    let width = (w - 2.0 * pad) * if artist.banner.is_empty() { 1.0 } else { 0.66 };
    let mut px = egui::lerp(30.0..=(w * 0.067).clamp(38.0, 74.0), scale);
    let g = loop {
        let line = widgets::galley(ui, &artist.name, theme::bold(px), Color32::WHITE, width);
        if !widgets::is_elided(&line, &artist.name) {
            break line;
        }
        if px <= 37.0 {
            let size = egui::lerp(23.0..=34.0, scale);
            break widgets::galley_wrapped(ui, &artist.name, theme::bold(size), Color32::WHITE, width, 2);
        }
        px = (px - 8.0).max(37.0);
    };
    let separate = g.rows.len() > 1 && scale < 0.65;
    let height = if separate { 114.0 } else {
        egui::lerp(146.0..=(w * 0.222).clamp(222.0, 300.0).max((window * 0.27).min(280.0)), scale)
    };
    let (r, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
    if !separate && !ui.is_rect_visible(r) {
        return;
    }
    photo(ui, r, &artist.banner, accent, 0.24);
    let meta = [
        artist
            .subscribers
            .map(|s| crate::tr!("status-subscribers", count = s, shown = crate::i18n::count(s))),
        artist
            .monthly_audience
            .map(|m| crate::tr!("status-monthly-audience", count = m, shown = crate::i18n::count(m))),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("  ·  ");
    let inner = r.shrink2(vec2(pad, egui::lerp(12.0..=pad.min(30.0), scale)));
    let buttons_y = if separate { inner.bottom() + 22.0 } else { inner.bottom() - 38.0 };
    let above = if meta.is_empty() {
        buttons_y - 16.0
    } else {
        widgets::text_at(
            ui,
            pos2(inner.left(), buttons_y - 42.0),
            &meta,
            theme::semibold(14.5),
            Color32::from_gray(237),
            inner.width(),
        );
        buttons_y - 48.0
    };
    let pos = pos2(inner.left(), (above - g.size().y).max(inner.top()));
    if widgets::is_elided(&g, &artist.name) {
        let text_rect = Rect::from_min_size(pos, g.size());
        let name = widgets::named(ui.interact(text_rect, ui.scope_id().with("full-artist-name"), Sense::click()), &artist.name);
        widgets::focus_ring(ui, &name, text_rect, 6.0);
        if name.has_focus() {
            egui::Tooltip::for_widget(&name).show(|ui| { ui.label(&artist.name); });
        }
    }
    widgets::galley_tipped(ui, pos, g, Color32::WHITE, &artist.name);
    if separate {
        ui.add_space(6.0);
        ui.horizontal_wrapped(controls);
        return;
    }
    padded(ui, inner.with_min_y(buttons_y).expand2(vec2(0.0, 2.0)), |ui| {
        ui.horizontal(controls);
    });
}

pub(super) fn compact_action(ui: &mut Ui, label: &str, glyph: char, compact: bool) -> bool {
    if compact {
        widgets::round_action(ui, label, glyph).clicked()
    } else {
        widgets::pill(ui, label, Some(glyph), false).clicked()
    }
}

pub(super) fn portrait(ui: &Ui, r: Rect, card: &Card, accent: Color32) {
    // A square portrait stretched across the entire banner crops out the eyes.
    let tone = theme::lerp_color(super::super::rubioh::BASE, accent, 0.22);
    ui.painter().rect_filled(r, RADIUS, tone);
    let tile = r.with_min_x(r.right() - (r.width() * 0.64).min(r.height() * 1.65));
    if card.thumbs.is_empty() {
        let center = tile.right_center() - vec2(r.height() * 0.5, 0.0);
        widgets::artist_initials(ui, Rect::from_center_size(center, egui::Vec2::splat(r.height() * 0.75)), &card.title);
    } else {
        widgets::banner(ui, &card.thumbs, tile, RADIUS, 0.30, Color32::WHITE);
    }
    let ramp = shell::ramp_texture(ui.ctx());
    let uv = Rect::from_min_max(pos2(0.16, 0.75), pos2(1.0, 0.75));
    ui.painter().add(egui::epaint::RectShape::filled(tile, RADIUS, tone).with_texture(ramp.id(), uv));
    outline(ui, r, RADIUS);
}

fn feature(ui: &mut Ui, card: &Card, label: &str, width: f32, title_size: f32, accent: Color32, acts: &mut Vec<Action>) {
    let short = short_window(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(width, if short { 125.0 } else { 198.0 }), Sense::click());
    if !ui.is_rect_visible(r) {
        return;
    }
    let resp = widgets::named(resp, &card.title).on_hover_cursor(egui::CursorIcon::PointingHand);
    let artist = matches!(card.target, crate::model::Target::Artist(_));
    if artist {
        portrait(ui, r, card, accent);
    } else {
        photo(ui, r, &card.thumbs, accent, 0.35);
    }
    widgets::focus_ring(ui, &resp, r, RADIUS);
    let box_r = r.shrink(if short { 14.0 } else { 24.0 });
    let start = box_r.top();
    let x = box_r.left();
    widgets::text_at(
        ui,
        pos2(x, start),
        &label.to_uppercase(),
        theme::bold(12.0),
        Color32::from_gray(230),
        box_r.width(),
    );
    let title = widgets::galley(
        ui,
        &card.title,
        theme::bold(if short { title_size.min(27.0) } else { title_size }),
        Color32::WHITE,
        box_r.width(),
    );
    widgets::galley_tipped(ui, pos2(x, start + 18.0), title, Color32::WHITE, &card.title);
    if !short {
        widgets::linked_text(
            ui,
            pos2(x, start + 73.0),
            if artist { tr!("nav-artist-preview") } else { &card.subtitle },
            if artist { &[] } else { &card.links },
            theme::regular(14.0),
            Color32::from_gray(230),
            box_r.width(),
            acts,
        );
    }
    padded(ui, box_r.with_min_y(box_r.bottom() - 42.0), |ui| {
        ui.horizontal(|ui| {
            super::play_pill(ui, acts, &card.target, || Some(Action::PlayCollection(card.target.clone(), false)));
            let more = widgets::more_pill(ui, tr!("ui-more-options"));
            widgets::menu_popup(&more).show(|ui| widgets::card_menu_contents(ui, card, false, None, acts));
        });
    });
    if resp.clicked() {
        acts.push(Action::Open(card.target.clone()));
    }
}

/// A mix or playlist can lead, with a new artist beside it. Keep every
/// other pick accessible in its original order, without repeating either lead.
pub(super) fn highlights(ui: &mut Ui, picks: &crate::ui::discover::explore::Picks, accent: Color32, acts: &mut Vec<Action>) {
    let mut artists = picks.artists.as_slice();
    let mut playlists = picks.playlists.as_slice();
    let mut mixes = picks.mixes.as_slice();
    let first = if let Some((card, rest)) = mixes.split_first() {
        mixes = rest;
        Some((card, tr!("nav-mix-for-you")))
    } else if let Some((card, rest)) = playlists.split_first() {
        playlists = rest;
        Some((card, tr!("nav-featured-playlist")))
    } else {
        None
    };
    if let Some((card, label)) = first {
        let width = ui.available_width();
        if width >= 735.0 && let Some((artist, rest)) = artists.split_first() {
            artists = rest;
            let left = ((width - GAP) * 0.565).floor();
            let size = (width * 0.04).clamp(29.0, 41.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                feature(ui, card, label, left, size, accent, acts);
                feature(ui, artist, tr!("nav-artist-spotlight"), width - left - GAP, size, accent, acts);
            });
        } else {
            feature(ui, card, label, width, (width * 0.073).clamp(28.0, 41.0), accent, acts);
        }
        ui.add_space(10.0);
    }
    for (id, title, cards) in [
        ("ex-mixes", tr!("nav-more-mixes"), mixes),
        (EXPLORE_ARTISTS, tr!("nav-artists-to-try"), artists),
        ("ex-playlists", tr!("nav-playlist-picks"), playlists),
    ] {
        if !cards.is_empty() {
            shelf(ui, id, title, cards, acts, None, false);
            ui.add_space(10.0);
        }
    }
}

pub(super) fn moods(ui: &mut Ui, groups: &[crate::ytm::MoodGroup], images: &[Card], acts: &mut Vec<Action>) {
    let count = groups.iter().map(|g| g.moods.len()).sum::<usize>();
    if count == 0 {
        return;
    }
    let id = ui.make_persistent_id("explore-all-moods");
    let mut expanded = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or_default();
    let (cols, side) = mood_columns(ui.available_width(), count);
    ui.horizontal_wrapped(|ui| {
        heading(ui, tr!("nav-mood-genres"));
        if count > cols {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if expanded { tr!("nav-show-less") } else { tr!("nav-show-all") };
                if widgets::pill(ui, label, None, false).clicked() {
                    expanded = !expanded;
                    ui.data_mut(|d| d.insert_temp(id, expanded));
                }
            });
        }
    });
    ui.add_space(7.0);
    let visible = if expanded { count } else { cols };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        for (i, m) in groups.iter().flat_map(|g| &g.moods).take(visible).enumerate() {
            // egui rounds individual positions to device pixels. Leave slack for
            // every cell so the final category cannot wrap on its own.
            let (r, response) = ui.allocate_exact_size(vec2((side - 0.6).max(1.0), 83.0), Sense::click());
            if !ui.is_rect_visible(r) {
                continue;
            }
            let title = super::browse_label(&m.title);
            let resp = widgets::named(response, title).on_hover_cursor(egui::CursorIcon::PointingHand);
            let [_, red, green, blue] = m.color.to_be_bytes();
            let tone = Color32::from_rgb(red, green, blue);
            let bg = theme::lerp_color(super::super::rubioh::BASE, tone, if resp.hovered() { 0.78 } else { 0.61 });
            ui.painter().rect_filled(r, 14.0, bg);
            if let Some(c) = images.get(i % images.len().max(1)) {
                let tile = Rect::from_min_size(r.right_top() + vec2(-83.0, 0.0), egui::Vec2::splat(83.0));
                widgets::banner(ui, &c.thumbs, tile, 14.0, 0.5, theme::lerp_color(tone, Color32::WHITE, 0.45));
                fade(ui, tile, 14.0, bg);
            }
            outline(ui, r, 14.0);
            let g = widgets::galley_wrapped(ui, title, theme::bold(16.0), Color32::WHITE, r.width() - 38.0, 2);
            widgets::galley_tipped(ui, pos2(r.left() + 15.0, r.center().y - g.size().y * 0.5), g, Color32::WHITE, title);
            widgets::focus_ring(ui, &resp, r, 14.0);
            if resp.clicked() {
                acts.push(Action::Go(super::Page::Mood(m.params.clone())));
            }
        }
    });
    ui.add_space(18.0);
}

fn mood_columns(width: f32, count: usize) -> (usize, f32) {
    let (n, side) = columns(width, 184.0, count.clamp(1, 6));
    if n > 2 && count > n && count % n == 1 {
        columns(width, 184.0, n - 1)
    } else {
        (n, side)
    }
}

#[test]
fn moods_fit_the_last_category_and_balance_the_next_row() {
    assert_eq!(mood_columns(1636.0, 5).0, 5);
    assert_eq!(mood_columns(1636.0, 6).0, 6);
    assert_eq!(mood_columns(880.0, 5).0, 3);
}

pub(super) fn view_button(ui: &mut Ui, list: bool, selected: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(egui::Vec2::splat(35.0), Sense::click());
    let label = if list { tr!("nav-list-view") } else { tr!("nav-grid-view") };
    let resp = widgets::named(resp, label)
        .on_hover_text(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let color = if selected { theme::text() } else { theme::text_dim() };
    ui.painter().rect_filled(
        r,
        10.0,
        theme::glass(if selected {
            0.145
        } else if resp.hovered() {
            0.10
        } else {
            0.05
        }),
    );
    if list {
        for y in [-5.0, 0.0, 5.0] {
            ui.painter().circle_filled(r.center() + vec2(-7.0, y), 1.2, color);
            ui.painter()
                .line_segment([r.center() + vec2(-3.0, y), r.center() + vec2(7.0, y)], (1.6, color));
        }
    } else {
        for x in [-4.5, 4.5] {
            for y in [-4.5, 4.5] {
                ui.painter().rect_stroke(
                    Rect::from_center_size(r.center() + vec2(x, y), egui::Vec2::splat(5.8)),
                    1.6,
                    (1.25, color),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }
    widgets::focus_ring(ui, &resp, r, 10.0);
    resp.clicked()
}

pub(super) fn card_line(ui: &mut Ui, c: &Card, pin: Option<widgets::Side>, acts: &mut Vec<Action>) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 68.0), Sense::click());
    if !ui.is_rect_visible(r) {
        return;
    }
    let resp = widgets::named(resp, &c.title).on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(r, 12.0, theme::glass(0.06));
    }
    widgets::focus_ring(ui, &resp, r, 12.0);
    let img = Rect::from_min_size(r.min + vec2(9.0, 9.0), egui::Vec2::splat(50.0));
    widgets::paint_cover(ui, img, &c.thumbs, if c.round { 25.0 } else { 8.0 }, 1.0);
    let x = img.right() + 15.0;
    let width = r.right() - x - 70.0;
    widgets::text_at(ui, pos2(x, r.top() + 14.0), &c.title, theme::bold(16.0), theme::text(), width);
    widgets::linked_text(
        ui,
        pos2(x, r.top() + 36.0),
        &c.subtitle,
        &c.links,
        theme::regular(14.0),
        theme::text_dim(),
        width,
        acts,
    );
    let mut menu = |ui: &mut Ui| widgets::card_menu_contents(ui, c, false, pin, acts);
    widgets::right_click_menu(&resp).show(|ui| menu(ui));
    padded(
        ui,
        Rect::from_center_size(r.right_center() - vec2(28.0, 0.0), egui::Vec2::splat(44.0)),
        |ui| {
            let open = widgets::more_pill(ui, tr!("ui-more-options"));
            widgets::menu_popup(&open).show(|ui| menu(ui));
        },
    );
    if resp.clicked() {
        acts.push(Action::Open(c.target.clone()));
    }
}

pub(super) fn favorites(ui: &mut Ui, meta: &str, controls: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    let large = width > 615.0;
    let side = if large { 134.0 } else { 88.0 };
    let (r, _) = ui.allocate_exact_size(vec2(width, side + 48.0), Sense::hover());
    let pink = Color32::from_rgb(255, 87, 144);
    let violet = Color32::from_rgb(104, 62, 203);
    ui.painter().rect_filled(r, RADIUS, theme::glass(0.04));
    fade(ui, r, RADIUS, theme::with_alpha(theme::lerp_color(violet, pink, 0.5), 0.35));
    outline(ui, r, RADIUS);
    if width > 785.0 {
        widgets::heart(
            ui,
            r.right_center() - vec2(165.0, 0.0),
            side * 1.14,
            1.0,
            Color32::TRANSPARENT,
            theme::glass(0.045),
        );
    }
    let tile = Rect::from_min_size(r.min + vec2(24.0, 24.0), egui::Vec2::splat(side));
    ui.painter().rect_filled(tile, 17.0, pink);
    let ramp = shell::ramp_texture(ui.ctx());
    let uv = Rect::from_min_max(pos2(0.27, 0.27), pos2(0.74, 0.74));
    ui.painter()
        .add(egui::epaint::RectShape::filled(tile, 17.0, violet).with_texture(ramp.id(), uv));
    widgets::heart(ui, tile.center(), side * 0.52, 1.0, Color32::WHITE, Color32::WHITE);
    let x = tile.right() + 24.0;
    let w = r.right() - x - 16.0;
    widgets::text_at(
        ui,
        pos2(x, r.top() + 29.0),
        tr!("nav-liked-songs"),
        theme::bold(if large { 40.0 } else { 28.0 }),
        theme::text(),
        w,
    );
    widgets::text_at(
        ui,
        pos2(x, r.top() + if large { 84.0 } else { 72.0 }),
        meta,
        theme::regular(15.0),
        theme::text_dim(),
        w,
    );
    if large {
        padded(ui, Rect::from_min_size(pos2(x, r.bottom() - 67.0), vec2(w, 55.0)), |ui| {
            ui.horizontal(controls);
        });
    } else {
        ui.add_space(8.0);
        ui.horizontal_wrapped(controls);
    }
    ui.add_space(10.0);
}

pub(super) fn preview(ui: &mut Ui, track: &super::Track, accent: Color32, adaptive: bool, playing: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 159.0), Sense::hover());
    if !ui.is_rect_visible(r) {
        return;
    }
    photo(ui, r, &track.thumbs, accent, 0.5);
    let player = Rect::from_center_size(r.center(), vec2((r.width() - 28.0).min(435.0), 86.0));
    let bg = if adaptive {
        theme::lerp_color(super::super::rubioh::BASE, accent, 0.36)
    } else {
        Color32::from_gray(37)
    };
    ui.painter().rect_filled(player, 19.0, theme::with_alpha(bg, 0.91));
    ui.painter()
        .rect_stroke(player, 19.0, (1.0, theme::glass(0.23)), egui::StrokeKind::Inside);
    let art = Rect::from_min_size(player.min + vec2(12.0, 12.0), egui::Vec2::splat(62.0));
    widgets::paint_cover(ui, art, &track.thumbs, 10.0, 1.0);
    let x = art.right() + 14.0;
    let transport = player.width() > 345.0;
    let width = player.right() - x - if transport { 146.0 } else { 60.0 };
    widgets::text_at(
        ui,
        pos2(x, player.center().y - 21.0),
        &track.title,
        theme::semibold(15.0),
        Color32::WHITE,
        width,
    );
    widgets::text_at(
        ui,
        pos2(x, player.center().y + 2.0),
        &track.artist_line(),
        theme::regular(14.0),
        Color32::from_gray(224),
        width,
    );
    let at = player.right_center() - vec2(if transport { 75.0 } else { 34.0 }, 0.0);
    ui.painter().circle_filled(at, 20.0, theme::glass(0.18));
    widgets::play_pause_glyph(ui, at, 7.0, Color32::WHITE, playing);
    if transport {
        widgets::icon_at(ui, at - vec2(43.0, 0.0), icon::SKIP_BACK, 16.0, Color32::WHITE);
        widgets::icon_at(ui, at + vec2(43.0, 0.0), icon::SKIP_FORWARD, 16.0, Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn featured_mix_and_artist_open_or_play_their_own_target() {
        check_feature_hits(780.0, 152.0);
        check_feature_hits(480.0, 92.0);
    }

    fn check_feature_hits(height: f32, play_y: f32) {
        use crate::model::Target;
        let ctx = egui::Context::default();
        for target in [Target::Playlist("RDTMAtest".into()), Target::Artist("UCtest".into())] {
            let card = Card {
                title: "Test".into(), target: target.clone(), subtitle: String::new(),
                round: false, links: vec![], thumbs: vec![], album: None,
            };
            let render = |events| {
                let mut actions = Vec::new();
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, height))),
                    events, ..Default::default()
                };
                ctx.run_ui(raw, |ui| {
                    feature(ui, &card, "Test", 520.0, 36.0, Color32::GRAY, &mut actions);
                }).textures_delta.clear();
                actions
            };
            render(vec![]);
            for (pos, play) in [(pos2(350.0, 64.0), false), (pos2(49.0, play_y), true)] {
                let press = |pressed| egui::Event::PointerButton {
                    pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE,
                };
                render(vec![egui::Event::PointerMoved(pos), press(true)]);
                let actions = render(vec![press(false)]);
                if play {
                    assert!(matches!(actions.as_slice(), [Action::PlayCollection(t, false)] if *t == target));
                } else {
                    assert!(matches!(actions.as_slice(), [Action::Open(t)] if *t == target));
                }
            }
        }
    }

    #[test]
    fn short_headers_grow_smoothly_and_stop_at_normal_height() {
        assert_eq!(header_scale(400.0), 0.0);
        assert_eq!(header_scale(480.0), 0.0);
        assert_eq!(header_scale(560.0), 0.5);
        assert_eq!(header_scale(640.0), 1.0);
        assert_eq!(header_scale(1080.0), 1.0);
    }

    #[test]
    fn cards_fill_every_available_column() {
        for width in 180..=2100 {
            let w = width as f32;
            for (min, cap) in [(115.0, 3), (194.0, 8), (78.0, 6)] {
                let (n, side) = columns(w, min, cap);
                assert!((1..=cap).contains(&n));
                assert!(side >= w.min(min));
                assert!((side * n as f32 + GAP * (n - 1) as f32 - w).abs() < 0.001);
                assert_eq!(widgets::shelf_visible(w, side, GAP), n);
            }
        }
    }
}
