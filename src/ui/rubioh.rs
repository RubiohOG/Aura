//! Mac window layout. Only the docked preference survives a resize or a relaunch.
use super::{Action, App, glass_bar, widgets};
use crate::lyrics::Sync;
use crate::theme::{self, icon};
use egui::{Color32, Rect, Sense, Ui, pos2, vec2};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Panel {
    #[default]
    Auto,
    Closed,
    Queue,
    Lyrics,
}

impl Panel {
    pub fn from_key(key: Option<&str>) -> Self {
        match key {
            Some("closed") => Self::Closed,
            Some("queue") => Self::Queue,
            Some("lyrics") => Self::Lyrics,
            _ => Self::Auto,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Closed => "closed",
            Self::Queue => "queue",
            Self::Lyrics => "lyrics",
        }
    }
}

#[derive(Default)]
pub(super) struct Panels {
    pub enabled: bool,
    pub dock: Panel,
    pub floating: bool,
    pub rail: bool,
    overlay: Panel,
    expand: bool,
    width: f32,
}

impl Panels {
    pub fn new(saved: Option<&str>) -> Self {
        Self {
            dock: Panel::from_key(saved),
            ..Self::default()
        }
    }

    pub fn fit(&mut self, width: f32, enabled: bool) {
        self.enabled = enabled;
        if self.width != width {
            self.expand = false;
            self.width = width;
        }
        self.rail = enabled && width < 1100.0 && !self.expand;
        // An explicitly expanded sidebar can coexist with the overlay.
        let float = enabled && (width < 880.0 || (width < 1016.0 && self.expand));
        if self.floating != float || !enabled {
            self.overlay = Panel::Closed;
        }
        self.floating = float;
    }

    pub fn expand_rail(&mut self) {
        self.expand = true;
        self.rail = false;
    }

    fn shown(&self, has_song: bool) -> Panel {
        let choice = if self.floating { self.overlay } else { self.dock };
        match choice {
            Panel::Auto if has_song => Panel::Queue,
            Panel::Auto => Panel::Closed,
            Panel::Lyrics if !has_song => Panel::Closed,
            other => other,
        }
    }

    pub fn set(&mut self, panel: Panel) {
        if self.floating {
            self.overlay = panel;
        } else {
            self.dock = panel;
        }
    }
}

impl App {
    pub(super) fn immersive(&self) -> bool {
        self.immersive_player && crate::preset::rubioh::enabled() && self.look().chrome.bar_experiment.is_some()
    }

    /// Keep word-synced, video, animated and actively manipulated views at
    /// their normal cadence. The side panel highlights lines, never syllables.
    pub(super) fn calm_browse(&self, ctx: &egui::Context) -> bool {
        self.quiet_motion
            && self.panels.enabled
            && !self.np_open
            && !self.mini.busy()
            && !self.fullscreen
            && !super::shell::browse_moves(self)
            && !self.buffering
            && self.art_blend >= 1.0
            && self.seek_drag.is_none()
            && !ctx.input(|i| i.pointer.any_down() || !i.events.is_empty() || i.smooth_scroll_delta != egui::Vec2::ZERO)
    }

    /// The pill can sweep individual words. The strip only shows whole lines.
    pub(super) fn calm_mini(&self, ctx: &egui::Context) -> bool {
        self.quiet_motion
            && self.mini.simple_progress()
            && self.immersive()
            && !self.buffering
            && self.art_blend >= 1.0
            && self.seek_drag.is_none()
            && !(super::mini::pill_active() && self.mini.lyrics && self.lyric_choice().is_some_and(|s| s.sync == Sync::Word))
            && !egui::Popup::is_any_open(ctx)
            && !ctx.input(|i| i.pointer.any_down() || !i.events.is_empty() || i.smooth_scroll_delta != egui::Vec2::ZERO)
    }

    pub(super) fn side_panel(&self) -> Panel {
        self.panels.shown(self.current().is_some())
    }

    pub(super) fn drawer_open(&self) -> bool {
        if self.panels.enabled {
            self.side_panel() != Panel::Closed
        } else {
            self.queue_open
        }
    }
}

pub(super) const BASE: Color32 = Color32::from_rgb(11, 13, 19);

/// Reflect only the current track. Neither sidebar samples the scrolling page.
pub(super) fn surface(app: &App, ui: &Ui, rect: Rect, right: bool) {
    if !rect.is_positive() {
        return;
    }
    let colors = glass_bar::reflection_colors(app, ui);
    let tone = colors[usize::from(right)];
    let base = theme::lerp_color(BASE, Color32::from_rgb(31, 33, 44), if right { 0.64 } else { 0.28 });
    let radius = if right { 21.0 } else { 18.0 };
    let painter = ui.painter();
    painter.rect_filled(rect, radius, theme::lerp_color(base, tone, if right { 0.13 } else { 0.065 }));
    // A soft glow attached to the cover, shaded down to the edge of the material.
    type Glow = (Rect, Color32, std::sync::Arc<egui::Mesh>);
    let key = egui::Id::unique(("rubioh-glow", right));
    if rect.width() > radius * 2.0 {
        if let Some((_, _, mesh)) = ui.data(|d| d.get_temp::<Glow>(key)).filter(|(r, t, _)| *r == rect && *t == tone) {
            painter.add(egui::Shape::Mesh(mesh));
        } else {
            let center = rect.min + rect.size() * vec2(if right { 0.69 } else { 0.23 }, if right { 0.31 } else { 0.71 });
            let mut mesh = egui::Mesh::default();
            let w = (rect.width() - 2.0 * radius).max(0.0);

            for j in 0..=10 {
                let y = egui::lerp(rect.top() + 5.0..=rect.bottom() - 5.0, j as f32 / 10.0);
                for i in 0..=6 {
                    let x = rect.left() + radius + w * i as f32 / 6.0;
                    let d = (pos2(x, y) - center) / rect.size();
                    let fade = (1.0 - 4.0 * d.y * d.y).max(0.0) * (1.0 - 1.6 * d.x * d.x).max(0.0);
                    let edge = (i.min(6 - i) as f32 * 0.7).min(1.0) * (j.min(10 - j) as f32).min(1.0);
                    mesh.colored_vertex(pos2(x, y), theme::with_alpha(tone, 0.17 * fade * edge));
                    if i > 0 && j > 0 {
                        let k = mesh.vertices.len() as u32 - 1;
                        mesh.add_triangle(k - 8, k - 1, k);
                        mesh.add_triangle(k - 8, k, k - 7);
                    }
                }
            }
            let mesh = std::sync::Arc::new(mesh);
            ui.data_mut(|d| d.insert_temp(key, (rect, tone, mesh.clone())));
            painter.add(egui::Shape::Mesh(mesh));
        }
    }
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, theme::glass(if right { 0.13 } else { 0.075 })),
        egui::StrokeKind::Inside,
    );
}

pub(super) fn title(ui: &mut Ui, center_y: f32) -> Rect {
    use egui::emath::GuiRounding as _;
    let (r, _) = ui.allocate_exact_size(vec2(120.0, 36.0), Sense::hover());
    let name = widgets::galley(ui, crate::tr!("rubioh-brand"), theme::bold(20.0), theme::text(), r.width());
    let gap = 5.0;
    let remaining = r.width() - name.mesh_bounds.width() - gap;
    let byline = widgets::galley(ui, crate::tr!("rubioh-byline"), theme::regular(11.0), theme::text_dim(), remaining);
    // Both faces share one baseline. Center their combined ink, including the y's descender.
    let baseline = |text: &egui::Galley| {
        text.rows.first().and_then(|row| row.glyphs.first().map(|g| row.pos.y + g.pos.y)).unwrap_or_default()
    };
    let offset = baseline(&name) - baseline(&byline);
    let bounds = name.mesh_bounds.union(byline.mesh_bounds.translate(vec2(0.0, offset)));
    let y = center_y - bounds.center().y;
    let x = r.left() + name.mesh_bounds.width() + gap;
    let ppp = ui.ctx().pixels_per_point();
    let pos = pos2(r.left() - name.mesh_bounds.left(), y);
    ui.painter().galley(pos.round_to_pixels(ppp), name, theme::text());
    if remaining >= byline.mesh_bounds.width() {
        let pos = pos2(x - byline.mesh_bounds.left(), y + offset);
        ui.painter().galley(pos.round_to_pixels(ppp), byline, theme::text_dim());
    }
    r
}

/// Render the current item once above either list. In a short window switch to
/// a horizontal header to leave room for the list and its existing actions.
pub(super) fn track_header(app: &mut App, ui: &mut Ui) {
    let Some(t) = app.queue.current() else { return };
    let w = ui.available_width();
    let h = ui.available_height();
    let compact = h < 535.0 || w < 235.0 || app.queue.sel.on;
    if !compact {
        let (r, _) = ui.allocate_exact_size(vec2(w, 27.0), Sense::hover());
        widgets::text_at(ui, r.min, crate::tr!("ui-now-playing"), theme::bold(20.0), theme::text(), w - 32.0);
        widgets::icon_at(ui, r.right_center() - vec2(12.0, 0.0), icon::MUSIC, 18.0, app.accent_color());
        ui.add_space(6.0);
    }
    let short = h < 385.0;
    let side = if short { 40.0 } else if compact { 48.0 } else { (h * 0.405).min(w).min(315.0) };
    let height = if short { side } else if compact { side + 6.0 } else { side + 65.0 };
    let (row, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
    let img = Rect::from_min_size(
        row.min + if compact { vec2(0.0, (height - side) * 0.5) } else { vec2((w - side) * 0.5, 0.0) },
        egui::Vec2::splat(side),
    );
    let radius = if compact { 9.0 } else { 14.0 };
    ui.painter().rect_filled(img, radius, theme::glass(0.045));
    widgets::paint_song_cover(ui, img, t, radius);
    ui.painter()
        .rect_stroke(img, radius, (1.0, theme::glass(0.09)), egui::StrokeKind::Inside);
    let origin = if compact {
        row.min + vec2(side + 11.0, (height - 40.0) * 0.5)
    } else {
        row.min + vec2(0.0, side + 11.0)
    };
    let width = (row.right() - origin.x - 37.0).max(0.0);
    widgets::text_at(
        ui,
        origin,
        &t.title,
        theme::bold(if compact { 15.0 } else { 19.0 }),
        theme::text(),
        width,
    );
    widgets::linked_text(
        ui,
        origin + vec2(0.0, if compact { 21.0 } else { 26.0 }),
        &t.artist_line(),
        &t.artists,
        theme::regular(13.0),
        theme::text_dim(),
        width,
        &mut app.actions,
    );
    let like = Rect::from_center_size(pos2(row.right() - 16.0, origin.y + 20.0), vec2(32.0, 32.0));
    let mut open = false;
    let liked = app.heard_liked();
    let id = ui.scope_id();
    let hit = widgets::named(ui.interact(img, id.with("album"), Sense::click()), crate::tr!("ui-now-playing"))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if hit.clicked() {
        open = true;
    }
    widgets::focus_ring(ui, &hit, img, radius);
    let name = if liked {
        crate::tr!("ui-unlike")
    } else {
        crate::tr!("ui-like-song")
    };
    let heart = widgets::named(ui.interact(like, id.with("heart"), Sense::click()), name)
        .on_hover_text(name)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    widgets::heart(
        ui,
        like.center(),
        19.0,
        if liked { 1.0 } else { 0.0 },
        theme::text(),
        app.accent_color(),
    );
    widgets::focus_ring(ui, &heart, like, 12.0);
    if heart.clicked()
        && let Some(like) = app.heard_like_action(!liked)
    {
        app.actions.push(like);
    }
    if open {
        app.actions.push(Action::OpenNowPlaying(true));
    }
    ui.separator();
}

/// Static browsing only. Never let a slower repaint skip a physical pixel
/// or the next elapsed second. Short tracks keep the existing 100 ms cadence.
pub(super) fn bar_gap(pos: Option<f32>, total: f32, pixels: f32, speed: f32, remaining: bool) -> std::time::Duration {
    let pixel = total / (pixels * speed);
    if !pixel.is_finite() || pixel <= 0.0 || pos.is_some_and(|p| !p.is_finite() || remaining) {
        return std::time::Duration::from_millis(100);
    }
    let gap = pixel.clamp(0.1, 0.2);
    std::time::Duration::from_secs_f32(pos.map_or(gap, |p| gap.min(((1.0 - p.fract()) / speed).max(0.033))))
}

fn current_line(lines: &[crate::lyrics::Line], time: f64) -> Option<usize> {
    let end = lines.partition_point(|line| f64::from(line.start) <= time * 1000.0);
    end.checked_sub(1)
}

/// The strip intentionally displays just the active line. Falling back to
/// metadata is preferable to showing timestamps from a previous track.
pub(super) fn strip_line<'a>(app: &'a App, ctx: &egui::Context) -> Option<&'a str> {
    let (id, _) = app.lyrics.as_ref().filter(|(id, _)| Some(id.as_str()) == app.current_id())?;
    let song = app.lyric_choice().filter(|s| s.sync != Sync::None)?;
    let offset = app.lyric_prefs.offset(id, song.provider, song.sync == Sync::Word) + app.audio.status.lyric_latency().as_secs_f64();
    let time = app.audio.status.position_smooth().as_secs_f64() - offset;
    wake_for_line(app, ctx, &song.lines, time);
    let line = &song.lines[current_line(&song.lines, time)?];
    (!line.instrumental && !line.text.is_empty()).then_some(line.text.as_str())
}

/// Use the same offset and playback clock as the text being painted, including
/// the first line after silence. The progress bar may not move for another 500 ms.
pub(super) fn wake_for_line(app: &App, ctx: &egui::Context, lines: &[crate::lyrics::Line], time: f64) {
    if cfg!(target_os = "macos") && app.quiet_motion && app.immersive() && app.playing()
        && let Some(wait) = next_line_in(lines, time, app.audio.status.speed() as f64)
    {
        ctx.request_repaint_after(wait);
    }
}

fn next_line_in(lines: &[crate::lyrics::Line], time: f64, speed: f64) -> Option<std::time::Duration> {
    let next = lines.partition_point(|line| f64::from(line.start) <= time * 1000.0);
    let seconds = (f64::from(lines.get(next)?.start) / 1000.0 - time) / speed;
    (0.0..=0.5).contains(&seconds).then(|| std::time::Duration::from_secs_f64(seconds.max(0.001)))
}

pub(super) fn lyrics(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(crate::tr!("settings-lyrics")).font(theme::bold(18.0)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::icon_button(ui, icon::X, 15.0, crate::tr!("rubioh-close"), false).clicked() {
                app.panels.set(Panel::Closed);
            }
            if widgets::icon_button(ui, icon::LIST_MUSIC, 16.0, crate::tr!("ui-queue"), false).clicked() {
                app.panels.set(Panel::Queue);
            }
        });
    });
    let Some((id, _)) = app.lyrics.as_ref().filter(|(id, _)| Some(id.as_str()) == app.current_id()) else {
        ui.label(crate::tr!("player-loading-lyrics"));
        return;
    };
    let chosen = app.lyric_choice().filter(|l| {
        !l.lines.is_empty() && (!app.lyric_prefs.style(app.look()).hide_instrumental_only || !l.lines.iter().all(|x| x.instrumental))
    });
    let Some(song) = chosen else {
        ui.label(crate::tr!("player-no-lyrics"));
        if widgets::pill(ui, crate::tr!("player-search-lyrics"), Some(icon::SEARCH), false).clicked() {
            app.open_manual_lyrics_dialog();
        }
        return;
    };
    let synced = song.sync != Sync::None;
    let offset = app.lyric_prefs.offset(id, song.provider, song.sync == Sync::Word) + app.audio.status.lyric_latency().as_secs_f64();
    let time = app.audio.status.position_smooth().as_secs_f64() - offset;
    if synced {
        wake_for_line(app, ui.ctx(), &song.lines, time);
    }
    let current = if synced { current_line(&song.lines, time) } else { None };
    let height = ui.available_height();
    let mut seek = None;
    let line_height = 54.0;
    let margin = if synced {
        (height * 0.42 - line_height / 2.0).max(0.0)
    } else {
        0.0
    };
    let mut area = egui::ScrollArea::vertical()
        .id_salt(("side-lyrics", id, song.provider.key()))
        .auto_shrink(false)
        .min_scrolled_height(0.0);
    // Let the user scroll between verses. Follow playback on the next line.
    let key = ui.scope_id().with("last-verse");
    let verse = (egui::Id::unique((id, song.provider.key())), current);
    if ui.data(|d| d.get_temp::<(egui::Id, Option<usize>)>(key)) != Some(verse) {
        ui.data_mut(|d| d.insert_temp(key, verse));
        if synced {
            area = area.vertical_scroll_offset(line_height * current.unwrap_or(0) as f32);
        }
    }
    area.show_viewport(ui, |ui, viewport| {
        let width = ui.available_width();
        ui.set_min_height(line_height * song.lines.len() as f32 + 2.0 * margin);
        let start = ((viewport.top() - margin) / line_height).max(0.0) as usize;
        let end = (((viewport.bottom() - margin) / line_height).ceil() as usize).min(song.lines.len());
        let at = ui.min_rect().min;
        for (i, line) in song.lines.iter().enumerate().take(end).skip(start) {
            let selected = Some(i) == current;
            let rect = Rect::from_min_size(at + vec2(0.0, margin + line_height * i as f32), vec2(width, line_height));
            let hit = ui.interact(rect, ui.scope_id().with(i), if synced { Sense::click() } else { Sense::hover() });
            let color = if selected || hit.hovered() {
                theme::text()
            } else {
                theme::text_dim()
            };
            let text = if line.instrumental { "♪  ♪  ♪" } else { line.text.as_str() };
            let font = if selected { theme::bold(18.0) } else { theme::semibold(15.5) };
            let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width - 8.0);
            job.wrap.max_rows = 2;
            let g = ui.fonts_mut(|f| f.layout_job(job));
            let truncated = g.elided;
            ui.painter()
                .galley(pos2(rect.left() + 4.0, rect.center().y - g.size().y * 0.5), g, color);
            let hit = if truncated { hit.on_hover_text(text) } else { hit };
            if synced {
                let hit = widgets::named(hit, text).on_hover_cursor(egui::CursorIcon::PointingHand);
                widgets::focus_ring(ui, &hit, rect, 9.0);
                if hit.clicked() {
                    seek = Some((line.start as f64 / 1000.0 + offset).max(0.0) as f32);
                }
            }
        }
    });
    if let Some(s) = seek {
        app.actions.push(Action::Seek(s));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_bar_respects_elapsed_seconds_and_existing_fast_cadence() {
        let ms = |pos, total, px, speed, left| bar_gap(Some(pos), total, px, speed, left).as_millis();
        assert_eq!(ms(2.0, 480.0, 400.0, 1.0, false), 200);
        assert_eq!(ms(2.0, 480.0, 1600.0, 2.0, false), 150);
        assert_eq!(ms(2.0, 30.0, 1600.0, 1.0, false), 100);
        assert_eq!(ms(2.875, 480.0, 400.0, 1.0, false), 125);
        assert_eq!(ms(2.0, 0.0, 400.0, 1.0, false), 100);
        assert_eq!(ms(2.0, 480.0, 400.0, 1.0, true), 100);
    }

    #[test]
    fn a_folded_clock_only_tracks_the_progress_line() {
        for remaining in [false, true] {
            assert_eq!(bar_gap(None, 180.0, 730.0, 1.0, remaining).as_millis(), 200);
            assert_eq!(bar_gap(None, 180.0, 1200.0, 1.0, remaining).as_millis(), 150);
            assert_eq!(bar_gap(None, 180.0, 1200.0, 2.0, remaining).as_millis(), 100);
        }
    }

    #[test]
    fn overlay_does_not_change_dock() {
        let mut p = Panels::new(None);
        p.fit(1200.0, true);
        assert_eq!(p.shown(false), Panel::Closed);
        assert_eq!(p.shown(true), Panel::Queue);
        p.set(Panel::Lyrics);
        p.fit(900.0, true);
        assert!(p.rail && !p.floating);
        p.fit(760.0, true);
        assert!(p.floating && p.rail);
        assert_eq!(p.shown(true), Panel::Closed);
        p.set(Panel::Queue);
        p.fit(1200.0, true);
        assert!(!p.rail && !p.floating);
        assert_eq!(p.shown(true), Panel::Lyrics);
        p.fit(760.0, true);
        assert_eq!(p.shown(true), Panel::Closed);
    }
    #[test]
    fn mini_wakes_for_the_next_distinct_verse_at_playback_speed() {
        use std::time::Duration;
        let lines = [1000, 1000, 1250, 4000].map(|start| crate::lyrics::Line { start, ..Default::default() });
        assert_eq!(next_line_in(&lines, 0.75, 1.0), Some(Duration::from_millis(250)));
        assert_eq!(next_line_in(&lines, 1.0, 2.0), Some(Duration::from_millis(125)));
        assert_eq!(next_line_in(&lines, 1.0, 0.5), Some(Duration::from_millis(500)));
        assert_eq!(next_line_in(&lines, 1.25, 1.0), None);
        assert_eq!(next_line_in(&lines, 4.0, 1.0), None);
        assert_eq!(next_line_in(&[], 0.0, 1.0), None);
    }

    #[test]
    fn current_verse_tracks_seeking_in_both_directions() {
        let lines = [1000, 2500, 4800].map(|start| crate::lyrics::Line {
            start,
            ..Default::default()
        });
        assert_eq!(current_line(&lines, 0.8), None);
        assert_eq!(current_line(&lines, 1.0), Some(0));
        assert_eq!(current_line(&lines, 2.50), Some(1));
        assert_eq!(current_line(&lines, 5.0), Some(2));
        assert_eq!(current_line(&lines, 2.49), Some(0));
        assert_eq!(current_line(&[], 100.0), None);
    }
    #[test]
    fn closed_stays_closed() {
        let mut p = Panels::new(Some("closed"));
        p.fit(760.0, true);
        p.set(Panel::Lyrics);
        p.fit(1240.0, true);
        assert_eq!(p.shown(true), Panel::Closed);
        assert_eq!(Panel::from_key(Some(p.dock.key())), Panel::Closed);
    }
}
