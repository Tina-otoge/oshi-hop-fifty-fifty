//! `--banner-shot`: 1280x640 social-media banner — the playfield without the HUD bar
//! or superchat ticker, tilted to fill the wide window, with the title logo on top.

use macroquad::window::screen_width;

use super::background;
use super::logo;
use super::shapes::v2;
use super::{Fonts, LOGICAL_W, begin_banner, begin_banner_ui};
use crate::game::GameState;
use crate::game::sprites;

/// Window px per logical px. Low enough to show several rows of platforms; the view
/// slice (1280/ZOOM x 640/ZOOM logical px, tilted) must stay inside the 800-tall
/// logical screen vertically, and any horizontal overshoot past the 480-wide stage
/// is covered by the backdrop repeated at +-480 (see `draw`).
const ZOOM: f32 = 2.0;
/// Playfield tilt, degrees.
const TILT_DEG: f32 = 35.0;
/// Logical point at the banner's center: mid-screen, where a demo run's combo, chat
/// and player sit.
const CENTER: (f32, f32) = (240.0, 380.0);

/// One banner frame: the world (background, combo, chat, pads, player — no HUD)
/// rotated around `CENTER`, then the logo unrotated in window space.
pub fn draw(g: &GameState, fonts: &Fonts, t: f32) {
    begin_banner(v2(CENTER.0, CENTER.1), ZOOM, TILT_DEG);
    // The stage is a 480 px-wide cylinder: repeat the backdrop one stage over on
    // each side so the tilted banner corners stay filled at this zoom.
    for dx in [-LOGICAL_W, LOGICAL_W] {
        background::draw_background_at(
            g.cam_top,
            g.height_m() as f32,
            g.time,
            g.loadout.background,
            v2(dx, 0.0),
        );
    }
    sprites::draw_world(g, fonts);
    begin_banner_ui();
    logo::draw_logo(&fonts.bold, v2(screen_width() / 2.0, 92.0), 1.7, t);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::LOGICAL_H;

    #[test]
    fn banner_slice_fits_the_repeated_stage() {
        let (w, h) = (1280.0, 640.0);
        let (sin, cos) = TILT_DEG.to_radians().sin_cos();
        // Half-extents of the banner's view rect in logical px at this zoom.
        let hw = (w * cos + h * sin) / (2.0 * ZOOM);
        let hh = (w * sin + h * cos) / (2.0 * ZOOM);
        // Vertically the slice must stay inside the logical screen (no gaps).
        assert!(
            CENTER.1 - hh >= 0.0 && CENTER.1 + hh <= LOGICAL_H,
            "vertical half-extent {hh} escapes 0..{LOGICAL_H}"
        );
        // Horizontally the overshoot past the 480-wide stage is one repeat away.
        assert!(
            CENTER.0 - hw >= -LOGICAL_W && CENTER.0 + hw <= 2.0 * LOGICAL_W,
            "horizontal half-extent {hw} escapes the repeated backdrop"
        );
    }
}
