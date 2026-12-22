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

pub(super) fn configure(look: &mut Preset) {
    let Some(mode) = std::env::var("YTM_RUBIOH_GLASS").ok().and_then(|v| parse(&v)) else {
        return;
    };
    log::info!("playback bar experiment: {mode:?}");
    let c = &mut look.chrome;
    c.bar_experiment = Some(mode);
    c.player_bar = PlayerBar::Floating;
    c.bar_height = 88.0;
    c.bar_radius = 26.0;
    c.bar_margin = [16.0, 16.0];
    c.bar_pad = Some([18.0, 0.0]);
    c.bar_title_px = 16.0;
    c.bar_title_weight = Weight::Semibold;
    c.bar_byline_px = 13.0;
    c.thumb_radius = Some(10.0);
    c.thumb_px = Some(60.0);
    c.play_button = PlayButton::Ghost;
    c.transport_gap = 0.78;
    c.progress_color = "white".into();
    c.progress_radius = 2.0;
    c.progress_thumb_px = 5.0;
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
