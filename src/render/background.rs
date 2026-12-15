//! Scrolling graph-paper background with the height-based sky shift (DESIGN §6.1).

use macroquad::color::Color;
use macroquad::math::Rect;

use super::palette::{self as pal};
use super::shapes::{Mesh, star_pts, v2};
use super::{LOGICAL_H, LOGICAL_W};

const GRID: f32 = 24.0;
const MARGIN_X: f32 = 34.0;

/// Background, grid color and how "night" (0..1) / "cosmic" (0..1) the sky is at a height.
pub fn sky_at(height_m: f32) -> (Color, Color, f32, f32) {
    let step = |from: f32| ((height_m - from) / 100.0).clamp(0.0, 1.0);
    let (sunset, night, cosmic) = (step(1500.0), step(3000.0), step(5000.0));
    let mut bg = pal::lerp(pal::PAPER, pal::SUNSET, sunset);
    let mut grid = pal::lerp(pal::PAPER_GRID, pal::SUNSET_GRID, sunset);
    bg = pal::lerp(bg, pal::NIGHT, night);
    grid = pal::lerp(grid, pal::NIGHT_GRID, night);
    bg = pal::lerp(bg, pal::COSMIC, cosmic);
    grid = pal::lerp(grid, pal::COSMIC_GRID, cosmic);
    (bg, grid, night, cosmic)
}

fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x2545_F491) ^ 0x9E37_79B9;
    x ^= x >> 13;
    x = x.wrapping_mul(0x5bd1_e995);
    x ^= x >> 15;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Fill the 480x800 logical screen. `camera_y` is the world y at the top of the screen
/// (grid scrolls with it), `height_m` the climb height used for the sky, `time` in seconds.
pub fn draw_background(camera_y: f32, height_m: f32, time: f32) {
    let (bg, grid, night, cosmic) = sky_at(height_m);
    let mut m = Mesh::new();
    m.rect(Rect::new(0.0, 0.0, LOGICAL_W, LOGICAL_H), bg);
    let off = (-camera_y).rem_euclid(GRID);
    let mut y = off - GRID;
    while y < LOGICAL_H {
        m.rect(Rect::new(0.0, y, LOGICAL_W, 1.0), grid);
        y += GRID;
    }
    let mut x = GRID / 2.0;
    while x < LOGICAL_W {
        m.rect(Rect::new(x, 0.0, 1.0, LOGICAL_H), grid);
        x += GRID;
    }
    let margin = pal::with_alpha(pal::MARGIN, 1.0 - 0.7 * night);
    m.rect(Rect::new(MARGIN_X, 0.0, 1.0, LOGICAL_H), margin);

    if night > 0.0 {
        let span = LOGICAL_H + 200.0;
        for i in 0..24u32 {
            let sx = hash(i * 3) * LOGICAL_W;
            let sy = (hash(i * 3 + 1) * span - camera_y * 0.15).rem_euclid(span) - 100.0;
            let tw = 0.5 + 0.5 * (time * (1.5 + hash(i * 3 + 2) * 2.5) + i as f32).sin();
            let r = 1.0 + hash(i * 7) * 1.2;
            m.disc(
                v2(sx, sy),
                r,
                pal::with_alpha(pal::WHITE, night * (0.35 + 0.65 * tw)),
            );
        }
    }
    if cosmic > 0.0 {
        let span = LOGICAL_H + 200.0;
        for i in 0..18u32 {
            let sx = hash(i * 5 + 100) * LOGICAL_W;
            let sy = (hash(i * 5 + 101) * span - camera_y * 0.08).rem_euclid(span) - 100.0;
            let tw = 0.5 + 0.5 * (time * 2.0 + i as f32 * 1.7).sin();
            let c = if i.is_multiple_of(2) {
                pal::GOLD
            } else {
                pal::SHARD
            };
            let r = 2.0 + 2.0 * tw;
            m.fan(
                &star_pts(v2(sx, sy), r, r * 0.35, 4, 0.0),
                pal::with_alpha(c, cosmic * (0.4 + 0.6 * tw)),
            );
        }
    }
    m.draw();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sky_bands() {
        assert_eq!(sky_at(0.0).0, pal::PAPER);
        assert_eq!(sky_at(2000.0).0, pal::SUNSET);
        assert_eq!(sky_at(4000.0).1, pal::NIGHT_GRID);
        assert_eq!(sky_at(9000.0).0, pal::COSMIC);
        let mid = sky_at(1550.0).0;
        assert!(mid != pal::PAPER && mid != pal::SUNSET);
    }
}
