//! `--characters <png>` capture: every oshi in the roster with its signature
//! accessory and its name, in a 4-column grid that grows one row per 4 characters
//! until all fit. The window is sized to the grid height (see [`shot_height`]), so
//! the exported PNG is exactly the sheet, no cropping needed.

use macroquad::camera::{set_camera, set_default_camera};
use macroquad::math::Vec2;
use macroquad::texture::get_screen_data;
use macroquad::window::{clear_background, next_frame};

use super::characters::{Pose, draw_character};
use super::palette as pal;
use super::{Align, Fonts, LOGICAL_W, begin_logical_h, draw_text, logical_camera_h, v2};
use crate::content;

/// Grid columns (owner request): 4 across the 480 px logical width.
pub const COLS: usize = 4;
/// Row pitch: a 2x character (up to ~108 px tall with a signature prop) plus the name.
const CELL_H: f32 = 150.0;
/// Character zoom inside a cell (the gallery previews at the same 2x).
const SCALE: f32 = 2.0;
/// Fixed animation time so the shot is deterministic (no mid-blink frames).
const T: f32 = 1.25;

/// Window height for the capture: one row per [`COLS`] characters, unlimited rows.
pub fn shot_height() -> i32 {
    let rows = content::characters().len().div_ceil(COLS).max(1);
    (rows as f32 * CELL_H).ceil() as i32
}

pub async fn run_shot(png: String) {
    let fonts = match Fonts::load() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("font load failed: {e}");
            return;
        }
    };
    let chars = content::characters();
    let h = shot_height() as f32;
    for frame in 0..3 {
        begin_logical_h(Vec2::ZERO, h);
        // begin_logical_h clears opaque; re-clear through the default camera so the
        // sheet gets a flat paper background.
        set_default_camera();
        clear_background(pal::PAPER);
        set_camera(&logical_camera_h(Vec2::ZERO, h));
        let cell_w = LOGICAL_W / COLS as f32;
        for (i, def) in chars.iter().enumerate() {
            let col = (i % COLS) as f32;
            let row = (i / COLS) as f32;
            let cx = (col + 0.5) * cell_w;
            let feet = v2(cx, (row + 1.0) * CELL_H - 22.0);
            let hat = content::signature_item(def.id).map_or("none", |d| d.id);
            let mut pose = Pose::new(feet);
            pose.scale = v2(SCALE, SCALE);
            pose.time = T;
            draw_character(def.id, hat, &pose);
            draw_text(
                &fonts.bold,
                def.name,
                13.0,
                v2(cx, feet.y + 8.0),
                pal::INK,
                Align::Center,
                None,
            );
        }
        if frame == 2 {
            let img = get_screen_data();
            img.export_png(&png);
            println!("saved {png} ({}x{})", img.width, img.height);
        }
        next_frame().await;
    }
}
