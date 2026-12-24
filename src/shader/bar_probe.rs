//! Optional macOS experiment. Observe the actual paint order just before egui
//! hands it to the renderer. Never read back a framebuffer or keep GPU handles.
use std::sync::{Arc, OnceLock};

use egui::epaint::ClippedShape;
use egui::{Context, FullOutput, PaintCallback, Shape, TextureId, ViewportId};

pub(crate) fn install_bar_probe(ctx: &Context) {
    if cfg!(target_os = "macos") && std::env::var("YTM_EXPERIMENTAL_BAR_REUSE").as_deref() == Ok("1") {
        ctx.add_plugin(Observer::default());
        log::info!("experimental playback bar reuse enabled");
    }
}

pub(crate) fn inspect_bar(ctx: &Context) -> bool {
    ctx.plugin_opt::<Observer>().is_some() && ctx.viewport_id() == ViewportId::ROOT
}

// The default is a miss. A discarded pass, missing callback or unexpected
// transform cannot grant permission to reuse a previous blur.
#[derive(Clone, Default)]
pub(super) struct Probe(Arc<OnceLock<(u64, egui::Rect, f32)>>);

impl Probe {
    pub(super) fn register(self, ctx: &Context, callback: &PaintCallback, radius: f32) {
        ctx.plugin::<Observer>().lock().pending = Some((callback.clone(), radius, self));
    }

    pub(super) fn key(&self, id: egui::Id, info: &egui::PaintCallbackInfo) -> Option<egui::Id> {
        let &(generation, rect, scale) = self.0.get()?;
        (rect == info.viewport && scale == info.pixels_per_point).then(|| id.with(("bar-scene", generation)))
    }
}

#[derive(Default)]
struct Observer {
    pending: Option<(PaintCallback, f32, Probe)>,
    previous: Option<Vec<ClippedShape>>,
    generation: u64,
}

impl egui::Plugin for Observer {
    fn debug_name(&self) -> &'static str {
        "Playback bar backdrop"
    }

    fn output_hook(&mut self, ctx: &Context, output: &mut FullOutput) {
        let Some((bar, radius, probe)) = self.pending.take() else {
            self.previous = None;
            return;
        };
        let scale = output.pixels_per_point;
        let revision = self.inspect(output, &bar, radius, ctx.tessellation_options(|o| *o));
        if let Some(generation) = revision {
            let _ = probe.0.set((generation, bar.rect, scale));
        } else {
            self.previous = None;
            log::trace!("bar scene: unverified");
        }
    }
}

// Include the whole width down to the window edge. Above the bar allow the
// shader's full sampling reach, a complete snap cell, and four physical pixels
// for AA, rounding and the conversion from GL's bottom-left coordinates.
fn band_top(y: f32, radius: f32, scale: f32) -> f32 {
    let (levels, offset) = super::blur_levels((radius * scale).max(1.0));
    let pad = super::blur_reach(levels, offset) + (1 << levels) + 4;
    y - pad as f32 / scale
}

fn supported(shape: &Shape) -> bool {
    match shape {
        Shape::Callback(_) => false,
        Shape::Vec(group) => group.iter().all(supported),
        _ => !matches!(shape.texture_id(), TextureId::User(_)),
    }
}

// Play and download glyphs use three-point paths. A sharp miter can reach
// well past the points. Only cull when every angle is at least 30 degrees:
// twice the area divided by either pair of sides is the sine of that angle.
fn bounded_triangle(points: &[egui::Pos2]) -> bool {
    let &[a, b, c] = points else { return false };
    let ab = b - a;
    let ac = c - a;
    let longest_sq = ab.length_sq().max(ac.length_sq()).max((c - b).length_sq());
    ab.rot90().dot(ac).abs() > 0.5 * longest_sq
}

fn touches(item: &ClippedShape, top: f32) -> bool {
    if item.clip_rect.bottom() < top || matches!(item.shape, Shape::Noop) {
        return false;
    }
    if item.transform_after_tessellation != egui::emath::TSTransform::IDENTITY {
        return true;
    }
    match &item.shape {
        Shape::Path(path) if bounded_triangle(&path.points) => {
            return path.visual_bounding_rect().bottom() + 4.0 * path.stroke.width >= top;
        }
        Shape::Rect(_) | Shape::Mesh(_) | Shape::Circle(_) | Shape::Ellipse(_) | Shape::LineSegment { .. } => (),
        Shape::Text(text) if text.angle == 0.0 && text.underline.is_empty() => (),
        // Keep complex paths, groups and custom text decorations conservatively.
        _ => return true,
    }
    item.shape.visual_bounding_rect().bottom() >= top
}

impl Observer {
    fn inspect(
        &mut self,
        output: &FullOutput,
        bar: &PaintCallback,
        radius: f32,
        options: egui::epaint::TessellationOptions,
    ) -> Option<u64> {
        // Texture pixels can change under a stable ID, including the font atlas.
        if !output.textures_delta.is_empty()
            || options != Default::default()
            || !output.pixels_per_point.is_normal()
            || output.pixels_per_point <= 0.0
        {
            return None;
        }
        let end = output.shapes.iter().position(|item| matches!(&item.shape, Shape::Callback(c) if c == bar))?;
        let under = &output.shapes[..end];
        if !under.iter().all(|s| supported(&s.shape)) {
            return None;
        }
        let top = band_top(bar.rect.top(), radius, output.pixels_per_point);
        let relevant = || under.iter().filter(|item| touches(item, top));
        if self.previous.as_ref().is_some_and(|last| last.iter().eq(relevant())) {
            return Some(self.generation);
        }
        // Keep only the last band. Do not retain earlier pages or songs.
        let last = self.previous.get_or_insert_with(Vec::new);
        last.clear();
        last.extend(relevant().cloned());
        self.generation = self.generation.wrapping_add(1);
        Some(self.generation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, PaintCallbackInfo, Plugin, Rect, pos2, vec2};

    fn bar() -> PaintCallback {
        PaintCallback { rect: Rect::from_min_size(pos2(16.0, 676.0), vec2(1208.0, 88.0)), callback: Arc::new(()) }
    }

    fn tile(y: f32, color: Color32) -> ClippedShape {
        let rect = Rect::from_min_size(pos2(350.0, y), vec2(120.0, 32.0));
        ClippedShape::new(Rect::EVERYTHING, Shape::rect_filled(rect, 5.0, color))
    }

    fn frame(bar: &PaintCallback) -> FullOutput {
        FullOutput {
            pixels_per_point: 1.0,
            shapes: vec![
                tile(220.0, Color32::BLUE),
                tile(560.0, Color32::GREEN),
                tile(700.0, Color32::RED),
                ClippedShape::new(Rect::EVERYTHING, bar.clone()),
                tile(710.0, Color32::WHITE),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn only_ordered_content_behind_the_bar_and_its_sampling_margin_matters() {
        let bar = bar();
        let mut out = frame(&bar);
        let mut observer = Observer::default();
        let mut stamp = |output: &FullOutput| observer.inspect(output, &bar, 18.0, Default::default()).unwrap();
        let first = stamp(&out);
        out.shapes[0] = tile(290.0, Color32::WHITE);
        out.shapes[4] = tile(715.0, Color32::GRAY);
        assert_eq!(stamp(&out), first);
        out.shapes[1] = tile(560.0, Color32::BLUE);
        let changed = stamp(&out);
        assert_ne!(changed, first);
        out.shapes.swap(1, 2);
        let reordered = stamp(&out);
        assert_ne!(reordered, changed);
        out.shapes[1].clip_rect.max.y = 500.0;
        assert_ne!(stamp(&out), reordered);
        out.shapes[0].transform_after_tessellation.translation.y = 400.0;
        let transformed = stamp(&out);
        out.shapes[0].transform_after_tessellation.translation.y += 1.0;
        assert_ne!(stamp(&out), transformed);
    }

    #[test]
    fn uploads_callbacks_and_external_images_cannot_claim_a_match() {
        let ctx = Context::default();
        let b = bar();
        let mut observer = Observer::default();
        let mut key = |out: &mut FullOutput| {
            let probe = Probe::default();
            observer.pending = Some((b.clone(), 18.0, probe.clone()));
            observer.output_hook(&ctx, out);
            probe.0.get().map(|t| t.0)
        };
        let mut out = frame(&b);
        let old = key(&mut out).unwrap();
        out.textures_delta.free(TextureId::Managed(2));
        assert_eq!(key(&mut out), None);
        out.textures_delta.clear();
        assert_ne!(key(&mut out), Some(old));
        out.textures_delta.push(
            TextureId::Managed(2),
            egui::epaint::ImageDelta::full(
                egui::ColorImage::filled([1, 1], Color32::RED),
                egui::TextureOptions::LINEAR,
            ),
        );
        assert_eq!(key(&mut out), None);
        out.textures_delta.clear();
        out.shapes[1].shape = Shape::Vec(vec![bar().into()]);
        assert_eq!(key(&mut out), None);
        out.shapes[1].shape = Shape::image(TextureId::User(3), b.rect, Rect::EVERYTHING, Color32::RED);
        assert_eq!(key(&mut out), None);
        out.shapes.clear();
        assert_eq!(key(&mut out), None);
    }

    #[test]
    fn probe_must_match_the_actual_callback_geometry_and_scale() {
        let b = bar();
        let mut info = PaintCallbackInfo {
            viewport: b.rect,
            clip_rect: b.rect,
            pixels_per_point: 1.0,
            screen_size_px: [1240, 780],
        };
        let probe = Probe::default();
        let id = egui::Id::unique("bar");
        assert_eq!(probe.key(id, &info), None);
        probe.0.set((1, b.rect, 1.0)).unwrap();
        assert!(probe.key(id, &info).is_some());
        info.pixels_per_point = 2.0;
        assert_eq!(probe.key(id, &info), None);
        info.pixels_per_point = 1.0;
        info.viewport.min.y += 1.0;
        assert_eq!(probe.key(id, &info), None);
    }

    #[test]
    fn comparison_covers_the_shader_crop_at_fractional_and_retina_scales() {
        use super::super::{blur_levels, blur_reach, crop_px};
        for scale in [0.75, 1.0, 1.25, 1.5, 2.0, 3.0] {
            for height in [479, 780, 1057, 1920] {
                for radius in [1.0_f32, 12.0, 18.0, 32.0] {
                    let top = height as f32 / scale - 104.25;
                    let (levels, offset) = blur_levels((radius * scale).max(1.0));
                    let full = [16, 16, 1224, height - (top * scale).round() as i32];
                    let crop = crop_px(full, full, blur_reach(levels, offset), 1 << levels, [1240, height]).unwrap();
                    assert!(band_top(top, radius, scale) * scale <= (height - crop[3]) as f32);
                }
            }
        }
        assert!(bounded_triangle(&[pos2(0.0, 0.0), pos2(10.0, 5.0), pos2(0.0, 10.0)]));
        assert!(!bounded_triangle(&[pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(30.0, 0.1)]));
    }
}
