//! Material and top-edge timeline for the floating playback bar.
use super::{App, shell, widgets};
use crate::{art, preset::rubioh::Mode, theme};
use egui::{Color32, Id, Rect, Ui, pos2, vec2};
use std::sync::Arc;

/// Use the cover accent already crossfading with the artwork. A missing cover
/// should not leave the previous track's color on the timeline.
pub(super) fn progress_accent(app: &App) -> Color32 {
    if !app.art_uncovered && app.cover_colours().is_some() {
        app.cover_accent()
    } else {
        Color32::from_rgb(181, 190, 210)
    }
}

fn progress_colors(accent: Color32, track: Color32, light: bool) -> [Color32; 2] {
    if light {
        [0.0, 0.22].map(|t| theme::deepen(theme::lerp_color(accent, Color32::BLACK, t), track, 3.0))
    } else {
        [0.30, 0.59].map(|t| theme::lerp_color(accent, Color32::WHITE, t))
    }
}

/// Feather the inside edge over one physical pixel. A flat mesh would round
/// 1.5 pt down to a single row on a 1x display. At 2x all three rows are solid.
pub(super) fn paint_progress(ui: &Ui, filled: Rect, accent: Color32, track: Color32) {
    if filled.width() <= 0.0 {
        return;
    }
    let [start, end] = progress_colors(accent, track, theme::light());
    let half_pixel = 0.5 / ui.ctx().pixels_per_point();
    let mut mesh = egui::Mesh::default();
    mesh.reserve_vertices(6);
    mesh.reserve_triangles(4);
    for y in [filled.top(), filled.bottom() - half_pixel] {
        mesh.colored_vertex(pos2(filled.left(), y), start);
        mesh.colored_vertex(pos2(filled.right(), y), end);
    }
    mesh.colored_vertex(filled.left_bottom() + vec2(0.0, half_pixel), Color32::TRANSPARENT);
    mesh.colored_vertex(filled.right_bottom() + vec2(0.0, half_pixel), Color32::TRANSPARENT);
    for i in [0, 2] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Keep the bubble inside the bar even for an hour-long track at either end.
fn tip_rect(line: Rect, x: f32, size: egui::Vec2) -> Rect {
    let room = ((line.width() - size.x) * 0.5).max(0.0);
    let center = x.clamp(line.center().x - room, line.center().x + room);
    Rect::from_center_size(pos2(center, line.top() - 10.0 - size.y * 0.5), size)
}

pub(super) fn time_tip(ui: &Ui, painter: &egui::Painter, line: Rect, x: f32, time: &str, end: &str, accent: Color32) {
    let first = widgets::time_galley(ui, time, theme::semibold(12.0), Color32::WHITE);
    let rest = widgets::time_galley(ui, &format!(" / {end}"), theme::regular(12.0), Color32::from_gray(202));
    let text = vec2(first.size().x + rest.size().x, first.size().y.max(rest.size().y));
    let bg = widgets::keep_in_window(ui, tip_rect(line, x, text + vec2(22.0, 11.0)));
    let radius = bg.height() * 0.5;
    let tint = theme::lerp_color(Color32::from_rgb(27, 25, 35), accent, 0.10);
    painter.rect_filled(bg.translate(vec2(0.0, 2.0)), radius, theme::shade(0.24));
    painter.rect_filled(bg, radius, tint);
    painter.rect_stroke(bg, radius, egui::Stroke::new(1.0, Color32::from_white_alpha(36)), egui::StrokeKind::Inside);
    let at = bg.center() - text * 0.5;
    painter.galley(at + vec2(first.size().x, 0.0), rest, Color32::WHITE);
    painter.galley(at, first, Color32::WHITE);
}

fn wash(c: Color32) -> Color32 {
    // Limit both extremes. An almost white sleeve must still read as smoked glass.
    let peak = c.r().max(c.g()).max(c.b()).max(1) as f32;
    let factor = (172.0 / peak).min(2.6);
    let scale = |v| (v as f32 * factor).round() as u8;
    Color32::from_rgb(scale(c.r()), scale(c.g()), scale(c.b()))
}

pub(super) fn colors(art: Option<&art::Art>) -> [Color32; 2] {
    let Some(art) = art else {
        return [Color32::from_rgb(39, 43, 53); 2];
    };
    let side = art::SIZE as usize;
    // The existing art texture is already blurred. Sample opposite thirds,
    // leaving the hue intact even on monochrome artwork.
    [side / 6, 5 * side / 6].map(|x| {
        let mut rgb = [0_u16; 3];
        for y in [side / 6, side / 2, 5 * side / 6] {
            let at = (y * side + x) * 4;
            for (sum, byte) in rgb.iter_mut().zip(&art.rgba[at..at + 3]) {
                *sum += *byte as u16;
            }
        }
        let [r, g, b] = rgb.map(|sum| (sum / 3) as u8);
        wash(theme::lerp_color(Color32::from_rgb(r, g, b), art.accent, 0.25))
    })
}

/// Keep the same color interpolation as the cover. The stored values are per
/// window and independent of the textures shared by the glass shader.
#[derive(Clone, Copy)]
struct Reflection {
    changed: f64,
    from: [Color32; 2],
    to: [Color32; 2],
    current: [Color32; 2],
}

// A single entry per bar, including during resizes and song transitions.
// The progress line and time labels can change without rebuilding this mesh.
#[derive(Clone, Default)]
struct Highlights {
    last: Option<(Rect, f32, [Color32; 2], Arc<egui::Mesh>)>,
}

impl Highlights {
    fn mesh(&mut self, rect: Rect, radius: f32, colors: [Color32; 2]) -> Arc<egui::Mesh> {
        if let Some((r, corner, hues, mesh)) = &self.last
            && (*r, *corner, *hues) == (rect, radius, colors)
        {
            return Arc::clone(mesh);
        }
        let mesh = Arc::new(highlight_mesh(rect, radius, colors));
        self.last = Some((rect, radius, colors, Arc::clone(&mesh)));
        mesh
    }
}

pub(super) fn reflection_colors(app: &App, ui: &Ui) -> [Color32; 2] {
    let art = app.cover_colours().filter(|_| !app.art_uncovered);
    let target = colors(art).map(|c| theme::lerp_color(Color32::from_rgb(39, 43, 53), c, app.cover_tint));
    let id = ui.scope_id().with("bar-reflection");
    ui.ctx().data_mut(|d| {
        let item = d.get_temp_mut_or_insert_with(id, || Reflection {
            changed: app.art_changed,
            from: target,
            to: target,
            current: target,
        });
        if item.changed != app.art_changed || item.to != target {
            item.from = item.current;
            item.to = target;
            item.changed = app.art_changed;
        }
        item.current = if app.art_blend >= 1.0 {
            target
        } else {
            std::array::from_fn(|i| theme::lerp_color(item.from[i], item.to[i], app.art_blend))
        };
        item.current
    })
}

pub(super) fn reflection(app: &App, ui: &Ui, rect: Rect, radius: f32) -> Arc<egui::Mesh> {
    let colors = reflection_colors(app, ui);
    let id = ui.scope_id().with("bar-mesh");
    ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Highlights>(id).mesh(rect, radius, colors))
}

/// Cache only a settled page. When the backdrop moves (including while the
/// user has stopped interacting), every frame must sample its current pixels.
pub(super) fn backdrop(app: &App, ui: &Ui, now: f64) -> Option<Id> {
    // Pointer motion can be harmless, but only the final paint order can
    // establish that. All other interactions still take the live path.
    let inspect = crate::shader::inspect_bar(ui.ctx());
    let active = ui.input(|input| {
        input.pointer.any_down()
            || input.smooth_scroll_delta != egui::Vec2::ZERO
            || input.events.iter().any(|e| !inspect || !matches!(e, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_)))
    });
    let busy = active
        || app.np_open
        || app.art_blend < 1.0
        || shell::browse_moves(app)
        || app.settings_open
        || app.buffering
        || now - app.page_changed < 0.5;
    let key = ui.scope_id().with("bar-last-change");
    let last = ui.ctx().data_mut(|data| {
        let last = data.get_temp_mut_or_insert_with(key, || now);
        if busy {
            *last = now;
        }
        *last
    });
    if now - last < 0.45 {
        return None;
    }
    // Refresh on the next natural redraw at least once per second to pick
    // up asynchronous changes (e.g. a thumbnail that arrived after scrolling).
    // No timer wakes a paused or minimized window.
    Some(Id::unique((
        &app.page,
        app.page_changed.to_bits(),
        app.page_scrolled.to_bits(),
        app.current_id(),
        app.art_changed.to_bits(),
        (app.queue_open, app.side_panel(), app.panels.floating),
        ui.ctx().pixels_per_point().to_bits(),
        now.floor() as u64,
    )))
}

pub(super) fn paint(app: &App, ui: &Ui, rect: Rect, radius: f32, mode: Mode, blur: Option<[f32; 3]>, now: f64) {
    let painter = ui.painter();
    let blur = blur.filter(|_| mode != Mode::Tint);
    if let Some(look) = blur {
        let key = if mode == Mode::Adaptive { backdrop(app, ui, now) } else { None };
        if key.is_none() {
            log::trace!("bar blur: live");
        }
        crate::shader::frost_bar(
            painter,
            rect,
            crate::shader::Frost {
                look,
                radius,
                opacity: 1.0,
                fade: 0.0,
            },
            key,
        );
    }
    if blur.is_none() {
        log::trace!("bar blur: tint");
    }
    let a = if blur.is_some() { 188 } else { 224 };
    painter.rect_filled(rect, radius, Color32::from_rgba_unmultiplied(8, 10, 17, a));
    painter.add(egui::Shape::mesh(reflection(app, ui, rect, radius)));
}

fn highlight_mesh(rect: Rect, radius: f32, [left, right]: [Color32; 2]) -> egui::Mesh {
    // Follow the curved silhouette, including the thin top and bottom highlights.
    let mut mesh = egui::Mesh::default();
    let stops = [0.0, 0.015, 0.09, 0.48, 0.87, 0.985, 1.0];
    const ARC: usize = 8;
    const BODY: usize = 16;
    const SEGMENTS: usize = 2 * ARC + BODY;
    mesh.vertices.reserve((SEGMENTS + 1) * stops.len());
    mesh.indices.reserve(6 * SEGMENTS * (stops.len() - 1));
    for i in 0..=SEGMENTS {
        let edge = i.min(SEGMENTS - i);
        let (x, inset) = if edge < ARC {
            let angle = std::f32::consts::FRAC_PI_2 * edge as f32 / ARC as f32;
            let (sin, cos) = angle.sin_cos();
            let x = radius * (1.0 - cos);
            (if i < ARC { rect.left() + x } else { rect.right() - x }, radius * (1.0 - sin))
        } else {
            (
                rect.left() + radius + (rect.width() - 2.0 * radius) * (i - ARC) as f32 / BODY as f32,
                0.0,
            )
        };
        let t = (x - rect.left()) / rect.width();
        let hue = theme::lerp_color(left, right, t);
        let strength = (2.0 * t - 1.0).abs().powi(2);
        let alphas = [0.76, 0.44, 0.26, 0.17, 0.27, 0.43, 0.66];
        for (j, z) in stops.iter().enumerate() {
            let y = rect.top() + inset + z * (rect.height() - 2.0 * inset);
            let alpha = alphas[j] * (0.12 + 0.88 * strength);
            let index = mesh.vertices.len() as u32;
            mesh.colored_vertex(pos2(x, y), theme::with_alpha(hue, alpha));
            if i > 0 && j > 0 {
                let prev = index - stops.len() as u32;
                mesh.add_triangle(prev - 1, index - 1, index);
                mesh.add_triangle(prev - 1, index, prev);
            }
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn highlights_reuse_only_matching_colors_and_geometry() {
        let mut cache = Highlights::default();
        let r = Rect::from_min_size(pos2(16.0, 20.0), egui::vec2(1208.0, 88.0));
        let cool = [Color32::BLUE, Color32::GRAY];
        let warm = [Color32::RED, Color32::GRAY];
        let first = cache.mesh(r, 26.0, cool);
        assert!(Arc::ptr_eq(&first, &cache.mesh(r, 26.0, cool)));
        let next = cache.mesh(r, 26.0, warm);
        assert!(!Arc::ptr_eq(&first, &next));
        assert_eq!(Arc::strong_count(&first), 1);
        let round = cache.mesh(r, 30.0, warm);
        assert!(!Arc::ptr_eq(&next, &round));
        assert!(!Arc::ptr_eq(&round, &cache.mesh(r.translate(egui::vec2(0.0, 1.0)), 30.0, warm)));
    }

    #[test]
    fn time_tip_follows_the_pointer_and_stays_above_the_track() {
        for width in [676.0, 1159.0, 1160.0, 1836.0] {
            let line = Rect::from_min_size(pos2(42.0, 676.0), vec2(width, 1.5));
            for x in [0.0, line.left(), line.center().x, line.right(), line.right() + 60.0] {
                let tip = tip_rect(line, x, vec2(124.0, 26.0));
                assert!(tip.left() >= line.left() && tip.right() <= line.right());
                assert_eq!(tip.bottom(), line.top() - 10.0);
                assert_eq!(tip.center().x, x.clamp(line.left() + 62.0, line.right() - 62.0));
            }
        }
    }

    #[test]
    fn progress_uses_the_cover_hue_and_brightens_towards_the_playhead() {
        let [start, end] = progress_colors(Color32::from_rgb(108, 147, 226), Color32::BLACK, false);
        assert!(start.b() > start.r() && end.b() > end.r());
        assert!(end.r() > start.r() && end.g() > start.g());
        for c in progress_colors(Color32::from_gray(180), Color32::BLACK, false) {
            assert_eq!(c.r(), c.b());
        }
    }
    #[test]
    fn highlights_are_bounded_and_do_not_color_gray_art() {
        assert_eq!(wash(Color32::WHITE), Color32::from_gray(172));
        assert_eq!(wash(Color32::BLACK), Color32::BLACK);
        let art = art::Art {
            rgba: vec![80; (4 * art::SIZE * art::SIZE) as usize],
            accent: Color32::from_gray(120),
            brightness: 0.4,
        };
        assert_eq!(colors(Some(&art)), [Color32::from_gray(172); 2]);
        assert_eq!(colors(None)[0], colors(None)[1]);
    }
}
