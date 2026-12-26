//! Opt-in playback bar experiment. Only the built-in Aeri preset is affected.
use super::{PlayButton, PlayerBar, Preset, Weight};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Tint,
    Live,
    Adaptive,
}

fn parse(value: &str) -> Option<Mode> {
    match value {
        "tint" => Some(Mode::Tint),
        "live" => Some(Mode::Live),
        "adaptive" => Some(Mode::Adaptive),
        _ => None,
    }
}

/// The Mac fork defaults to tint. Aeri and the original bar experiment remain
/// available separately for comparisons and for other platforms.
pub fn enabled() -> bool {
    static ACTIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ACTIVE.get_or_init(|| std::env::var("YTM_RUBIOH").map_or(cfg!(target_os = "macos") && !cfg!(test), |v| v == "1"))
}

pub const INSET: i8 = 16;
pub const SEARCH_HEIGHT: f32 = 40.0;

pub(super) fn configure(look: &mut Preset) {
    if enabled() {
        let a = &mut look.app;
        a.nav_item.radius = Some(12.0);
        a.nav_item.height = 40.0;
        a.nav_item.slide = 2.0;
        a.nav_item.playlists_label = "Playlists".into();
        a.nav_item.selected = 0.18;
        a.search_look.height = SEARCH_HEIGHT;
        a.search_look.max_px = 650.0;
        a.search_look.focus_ring = 1.0;
        a.search_look.drop_radius = Some(16.0);
        a.search_look.drop_ring = 0.12;
        a.search_look.item_radius = 10.0;
        a.sidebar = super::SidebarStyle::Transparent;
        a.sheet = None;
        a.row_look.radius = 11.0;
        a.row_look.hover_border = 0.07;
        a.row_look.menu_dots_across = true;
        a.row_look.current_color = "accent".into();
        a.row_look.current = 0.145;
        a.controls.ghost_outline = 0.09;
        a.menu_look.row_radius = Some(9.0);
        a.card_look.image_outline = 0.1;
        a.card_look.title_weight = Weight::Semibold;
        a.chip_look.fill = Some(0.07);
        a.chip_look.border = 0.06;
        a.chip_radius = Some(17.0);
        a.chip_look.selected_fill = "accent".into();
        a.chip_look.selected_alpha = 0.24;
        a.chip_look.selected_text = "white".into();
    }
    let Some(mode) = std::env::var("YTM_RUBIOH_GLASS").ok().and_then(|v| parse(&v)).or_else(|| enabled().then_some(Mode::Tint)) else {
        return;
    };
    log::info!("playback bar experiment: {mode:?}");
    let c = &mut look.chrome;
    c.bar_experiment = Some(mode);
    c.player_bar = PlayerBar::Floating;
    c.bar_height = 88.0;
    c.bar_radius = 26.0;
    c.bar_margin = [f32::from(INSET); 2];
    c.bar_pad = Some([18.0, 0.0]);
    c.bar_title_px = 16.0;
    c.bar_title_weight = Weight::Semibold;
    c.bar_byline_px = 13.0;
    c.thumb_radius = Some(10.0);
    c.thumb_px = Some(60.0);
    c.play_button = PlayButton::Ghost;
    c.transport_gap = 0.78;
    c.progress_color = "white".into();
    c.progress_at = super::ProgressAt::Top;
    c.progress_px = 1.5;
    c.progress_track = 0.07;
    c.progress_radius = 1.0;
    c.progress_thumb_px = 4.0;
    c.bar_border_alpha = Some(0.20);
    c.bar_shadow = Some([8.0, 24.0, 0.42]);
    look.app.bar_alpha = 0.76;
    // Keep the content under the bar in every variant, even the tint-only control.
    look.app.glass.bar = Some([18.0, 1.12, 0.94]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_modes_enable_the_experiment() {
        assert_eq!(parse(""), None);
        assert_eq!(parse("off"), None);
        assert_eq!(parse("adaptive"), Some(Mode::Adaptive));
        assert_eq!(parse("live"), Some(Mode::Live));
        assert_eq!(parse("tint"), Some(Mode::Tint));
    }
}
