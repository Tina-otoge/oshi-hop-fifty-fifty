//! `--banner-shot`: 1280x640 social-media banner — the playfield without the HUD bar
//! or superchat ticker, tilted to fill the wide window, with the title logo on top.

use macroquad::window::screen_width;

use super::logo;
use super::shapes::v2;
use super::{Fonts, begin_banner, begin_banner_ui};
use crate::game::GameState;
use crate::game::sprites;

/// Window px per logical px. The stage is 480 logical px wide, so tilted at `TILT_DEG`
/// its horizontal span is 480 * cos(35°) ≈ 393 px; `ZOOM` keeps 393 * ZOOM >= 1280 so
/// the playfield still covers the banner's full width at the tilt.
const ZOOM: f32 = 3.4;
/// Playfield tilt, degrees.
const TILT_DEG: f32 = 35.0;

/// One banner frame: the world (background, combo, chat, pads, player — no HUD)
/// rotated around the mid-screen slice where a demo run's action sits, then the logo
/// unrotated in window space.
pub fn draw(g: &GameState, fonts: &Fonts, t: f32) {
    begin_banner(v2(240.0, 380.0), ZOOM, TILT_DEG);
    sprites::draw_world(g, fonts);
    begin_banner_ui();
    logo::draw_logo(&fonts.bold, v2(screen_width() / 2.0, 92.0), 1.7, t);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilted_stage_still_covers_the_banner_width() {
        let span = 480.0 * TILT_DEG.to_radians().cos() * ZOOM;
        assert!(
            span >= 1280.0,
            "tilted stage span {span} must cover 1280 px"
        );
    }
}
