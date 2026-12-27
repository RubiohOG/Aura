//! Onda in the Mac sidebar. The Dock and the icon picker keep the original bitmap.
use super::{App, glass_bar};
use crate::{appicon, art::Art, theme};
use egui::{Color32, ColorImage, Id, Mesh, Rect, TextureHandle, Ui, pos2};

// Weights for the original ink, cover glass and secondary reflection.
type Palette = [Color32; 3];
const VIOLET: Palette = [Color32::WHITE, Color32::BLACK, Color32::BLACK];

fn mix(a: Palette, b: Palette, t: f32) -> Palette {
    std::array::from_fn(|i| theme::lerp_color(a[i], b[i], t))
}

fn palette(art: &Art) -> Palette {
    let accent = art.accent;
    let [r, g, b, _] = accent.to_array();
    let high = r.max(g).max(b);
    let low = r.min(g).min(b);
    let chroma = high - low;
    if chroma < 10 {
        return [Color32::BLACK, Color32::from_rgb(161, 166, 177), Color32::from_rgb(234, 239, 248)];
    }
    // The text accent has been lifted for contrast. Take some of that white
    // back out of the glass, preserving the hue and soft pastel covers.
    let lift = (chroma / 2).min(low);
    let channel = |c: u8| (f32::from(c - lift) * 245.0 / f32::from((high - lift).max(128))) as u8;
    let glass = Color32::from_rgb(channel(r), channel(g), channel(b));
    // Sample the same two sides as the glass, before applying the user's tint.
    // The more distinct one picks up a second hue on two-tone artwork.
    let distance = |c: Color32| u16::from(c.r().abs_diff(r)) + u16::from(c.g().abs_diff(g)) + u16::from(c.b().abs_diff(b));
    let [left, right] = glass_bar::colors(Some(art));
    let reflection = if distance(left) > distance(right) { left } else { right };
    [Color32::BLACK, glass, theme::lerp_color(reflection, Color32::WHITE, 0.45)]
}

#[derive(Clone, Copy)]
struct Fade {
    changed: Option<f64>,
    from: Palette,
    to: Palette,
    visible: Palette,
}

impl Fade {
    const IDLE: Self = Self { changed: None, from: VIOLET, to: VIOLET, visible: VIOLET };

    fn update(&mut self, changed: f64, blend: f32, art: Option<&Art>, uncovered: bool) {
        // While a new request is pending, keep the last *visible* colors. An
        // actual failure arrives with idle artwork and must reset the mark.
        let Some(art) = art else { return };
        if self.changed != Some(changed) {
            self.changed = Some(changed);
            self.from = self.visible;
            self.to = if uncovered { VIOLET } else { palette(art) };
        }
        self.visible = mix(self.from, self.to, blend);
    }
}

// Separate the white wave and highlights from the original ink. The violet
// glass and cyan reflections in onda.svg give us two independent tint masks.
// Only the neutral layer supplies alpha, so the rounded edge is covered once.
fn layers(pixel: Color32) -> [Color32; 4] {
    let [r, g, b, a] = pixel.to_array();
    let low = r.min(g).min(b);
    let high = r.max(g).max(b);
    let gray = low.saturating_sub((high - low) / 4);
    let reflection = g.saturating_sub(r);
    [
        Color32::from_rgba_premultiplied(gray, gray, gray, a),
        Color32::from_rgb_additive(r - gray, g - gray, b - gray),
        Color32::from_additive_luminance(high - gray - reflection),
        Color32::from_additive_luminance(reflection),
    ]
}

fn atlas(w: u32) -> Option<ColorImage> {
    let image = appicon::get(appicon::CLASSIC).rgba(w)?;
    let side = w as usize;
    let mut atlas = ColorImage::filled([side, 4 * side], Color32::TRANSPARENT);
    for (i, p) in image.pixels().enumerate() {
        let [r, g, b, a] = p.0;
        for (layer, value) in layers(Color32::from_rgba_unmultiplied(r, g, b, a)).into_iter().enumerate() {
            atlas.pixels[layer * side * side + i] = value;
        }
    }
    Some(atlas)
}

pub(super) fn paint(app: &App, ui: &Ui, rect: Rect) {
    // Upload once per physical size. A change of song or tint only changes
    // vertex colors on the same small mesh, using the existing cover fade.
    let w = (rect.width() * ui.ctx().pixels_per_point()).round() as u32;
    let key = Id::unique(("onda-sidebar", w));
    let texture = ui.data(|d| d.get_temp::<TextureHandle>(key)).or_else(|| {
        let tex = ui.ctx().load_texture("onda-sidebar", atlas(w)?, egui::TextureOptions::LINEAR);
        ui.data_mut(|d| d.insert_temp(key, tex.clone()));
        Some(tex)
    });
    let Some(texture) = texture else { return };
    let colors = ui.data_mut(|d| {
        let fade = d.get_temp_mut_or_insert_with(Id::unique("onda-fade"), || Fade::IDLE);
        if app.current().is_none() {
            *fade = Fade::IDLE;
        } else {
            fade.update(app.art_changed, app.art_blend, app.cover_colours(), app.art_uncovered);
        }
        // Changing Cover color mid-transition must not restart the fade.
        mix(VIOLET, fade.visible, app.cover_tint)
    });
    let mut mesh = Mesh::with_texture(texture.id());
    mesh.reserve_vertices(16);
    mesh.reserve_triangles(8);
    for (i, color) in std::iter::once(Color32::WHITE).chain(colors).enumerate() {
        if color != Color32::BLACK {
            let top = i as f32 * 0.25;
            mesh.add_rect_with_uv(rect, Rect::from_min_max(pos2(0.0, top), pos2(1.0, top + 0.25)), color);
        }
    }
    ui.painter().add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover(accent: Color32) -> Art {
        let mut art = crate::art::idle();
        art.accent = accent;
        art
    }

    #[test]
    fn neutral_ink_reconstructs_the_original_and_preserves_edges() {
        let image = image::load_from_memory(include_bytes!("../../assets/icon/onda.png")).unwrap().into_rgba8();
        for p in image.pixels() {
            let [r, g, b, a] = p.0;
            let pixel = Color32::from_rgba_unmultiplied(r, g, b, a);
            let [base, original, glass, reflection] = layers(pixel);
            assert_eq!(base.a(), a);
            assert_eq!((original.a(), glass.a(), reflection.a()), (0, 0, 0));
            for i in 0..3 {
                assert_eq!(base[i] + original[i], pixel[i]);
                assert!(base[i] + glass[i] + reflection[i] <= a);
            }
        }
        assert_eq!(layers(Color32::WHITE), [Color32::WHITE, Color32::TRANSPARENT, Color32::TRANSPARENT, Color32::TRANSPARENT]);
    }

    #[test]
    fn tint_only_scales_the_current_fade() {
        let mut fade = Fade::IDLE;
        let blue = cover(Color32::BLUE);
        let red = cover(Color32::RED);
        fade.update(1.0, 1.0, Some(&blue), false);
        let start = fade.visible;
        fade.update(2.0, 0.5, Some(&red), false);
        assert_eq!(fade.visible, mix(start, palette(&red), 0.5));
        assert_eq!(mix(VIOLET, fade.visible, 0.0), VIOLET);
        assert_eq!(mix(VIOLET, fade.visible, 0.5)[0], Color32::from_gray(128));
        assert_eq!(mix(VIOLET, fade.visible, 1.0), fade.visible);
        fade.update(2.0, 1.0, Some(&red), false);
        assert_eq!(fade.visible, palette(&red));
    }

    #[test]
    fn skipping_holds_the_visible_color_until_a_cover_or_a_failure_arrives() {
        let mut fade = Fade::IDLE;
        let red = cover(Color32::RED);
        fade.update(1.0, 0.4, Some(&red), false);
        let visible = fade.visible;
        assert_ne!(visible, VIOLET);
        fade.update(1.0, 0.8, None, false);
        assert_eq!(fade.visible, visible);
        let blue = cover(Color32::BLUE);
        fade.update(2.0, 0.0, Some(&blue), false);
        assert_eq!(fade.visible, visible);
        fade.update(2.0, 1.0, Some(&blue), false);
        assert_eq!(fade.visible, palette(&blue));
        fade.update(3.0, 1.0, Some(&crate::art::idle()), true);
        assert_eq!(fade.visible, VIOLET);
    }

    #[test]
    fn monochrome_is_silver_and_two_tone_art_keeps_a_second_hue() {
        let [_, silver, _] = palette(&cover(Color32::GRAY));
        assert!(silver.r().abs_diff(silver.b()) < 20);
        let mut art = cover(Color32::RED);
        for row in art.rgba.as_chunks_mut::<{ crate::art::SIZE as usize * 4 }>().0 {
            for (i, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let tone = if i < crate::art::SIZE as usize / 2 { Color32::RED } else { Color32::BLUE };
                p.copy_from_slice(&tone.to_array());
            }
        }
        let [_, glass, reflection] = palette(&art);
        assert!(glass.r() > glass.b());
        assert!(reflection.b() > reflection.r());
    }
}
