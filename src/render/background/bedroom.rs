//! Just Chatting Corner (DESIGN-BACKGROUNDS §3.5): polka-dot wallpaper, gutter shelves with
//! plush blobs, fairy lights, window shafts, monitor glow and glow star stickers.

use macroquad::math::Rect;

use super::super::palette as pal;
use super::super::shapes::{Mesh, v2};
use super::{BuildCtx, Colors, Drift, Recipe, Weights, hex, rrect};

pub const RECIPE: Recipe = Recipe {
    stops: [
        [0xF6EFE6, 0xEADFD2, 0xF9A8D4],
        [0xFBE6CF, 0xEFD3B6, 0xFDBA74],
        [0x221C33, 0x2E2645, 0xC084FC],
        [0x17132A, 0x241D3D, 0xD9F99D],
    ],
    build,
    dynamic,
};

const TILE_WALL: f32 = 480.0;
const TILE_SHELF: f32 = 1040.0;
const TILE_LIGHT: f32 = 600.0;

fn build(ctx: &mut BuildCtx) {
    let c = ctx.colors;
    // L1 wallpaper: polka dots r 2 every 40 px, staggered.
    let dot = pal::with_alpha(c.pattern, 0.9);
    ctx.tile(TILE_WALL, 0.10, Drift::None, |m| {
        let mut row = 0u32;
        let mut y = 0.0;
        while y < TILE_WALL {
            let mut x = if row.is_multiple_of(2) { 0.0 } else { 20.0 };
            while x < 480.0 {
                m.disc(v2(x, y), 2.0, dot);
                x += 40.0;
            }
            y += 40.0;
            row += 1;
        }
    });
    // L2 shelves: one plank every 260 px alternating sides, full look kept in the gutter.
    let band = ctx.band;
    ctx.tile(TILE_SHELF, 0.35, Drift::None, |m| {
        let plank = if band >= 2 {
            pal::shade(hex(0x3A3152), -0.1)
        } else {
            hex(0xD6C3AE)
        };
        for i in 0..4u32 {
            let side = if i.is_multiple_of(2) {
                Rect::new(0.0, 0.0, 58.0, 6.0)
            } else {
                Rect::new(422.0, 0.0, 58.0, 6.0)
            };
            let y = 120.0 + i as f32 * 260.0;
            let plank_rect = Rect::new(side.x, y, side.w, side.h);
            m.rect(plank_rect, plank);
            // Plush blob: disc body + two ear triangles, plus a figure box.
            let bx = side.x + 20.0;
            let body = pal::shade(
                if i.is_multiple_of(2) {
                    hex(0xE9C9D3)
                } else {
                    hex(0xC9DCE9)
                },
                if band >= 2 { -0.65 } else { 0.0 },
            );
            m.disc(v2(bx, y - 9.0), 9.0, body);
            m.tri(
                v2(bx - 7.0, y - 14.0),
                v2(bx - 3.0, y - 22.0),
                v2(bx - 1.0, y - 13.0),
                body,
            );
            m.tri(
                v2(bx + 7.0, y - 14.0),
                v2(bx + 3.0, y - 22.0),
                v2(bx + 1.0, y - 13.0),
                body,
            );
            let boxc = pal::shade(
                if i.is_multiple_of(2) {
                    hex(0xC9DCE9)
                } else {
                    hex(0xE9C9D3)
                },
                if band >= 2 { -0.65 } else { 0.0 },
            );
            m.rect(Rect::new(side.x + 36.0, y - 18.0, 12.0, 18.0), boxc);
        }
    });
    // L3 fairy lights: a 1 px sagging wire between the gutters (every 600 px).
    ctx.tile(TILE_LIGHT, 0.60, Drift::None, |m| {
        let wire = pal::with_alpha(c.pattern, 0.35);
        let mut pts = Vec::with_capacity(13);
        for i in 0..=12 {
            let t = i as f32 / 12.0;
            let x = 58.0 + t * 364.0;
            let sag = (t * std::f32::consts::PI).sin() * 40.0;
            pts.push(v2(x, 60.0 + sag));
        }
        m.stroke(&pts, 1.0, wire, false);
        let bulb = pal::with_alpha(c.accent, 0.35);
        for i in 0..9u32 {
            let t = (i as f32 + 0.5) / 9.0;
            let sag = (t * std::f32::consts::PI).sin() * 40.0;
            m.disc(v2(58.0 + t * 364.0, 60.0 + sag), 2.5, bulb);
        }
    });
}

fn dynamic(m: &mut Mesh, band: usize, c: Colors, w: Weights, _height: f32, cam: f32, time: f32) {
    // Bulbs twinkle (drawn over the cached bulbs, small on purpose).
    let _ = c;
    let a0 = if band >= 2 { 0.7 } else { 0.35 };
    let top = -(cam * 0.60).rem_euclid(TILE_LIGHT);
    for i in 0..9u32 {
        let t = (i as f32 + 0.5) / 9.0;
        let sag = (t * std::f32::consts::PI).sin() * 40.0;
        let a = a0 * (0.6 + 0.4 * (time * (1.2 + 0.8 * super::hash(i)) + i as f32).sin());
        let x = 58.0 + t * 364.0;
        let mut y = top + 60.0 + sag;
        while y < 800.0 {
            m.disc(v2(x, y), 2.5, pal::with_alpha(c.accent, a));
            y += TILE_LIGHT;
        }
    }
    // Band 1: window light shafts.
    let sw = w.at(0);
    if band == 1 && sw > 0.0 {
        let drift = (time * std::f32::consts::TAU * 0.1).sin() * 6.0;
        let col = pal::with_alpha(pal::WHITE, 0.10);
        for k in 0..2u32 {
            let x = 60.0 + k as f32 * 220.0 + drift;
            m.quad(
                v2(x, 0.0),
                v2(x + 54.0, 0.0),
                v2(x + 54.0 + 60.0, 500.0),
                v2(x + 60.0, 500.0),
                col,
            );
        }
    }
    // Band 2: monitor glow bottom-left.
    if band >= 2 {
        let a = 0.10 + 0.08 * (0.5 + 0.5 * (time * std::f32::consts::TAU * 0.25).sin());
        rrect(
            m,
            Rect::new(-10.0, 700.0, 120.0, 80.0),
            12.0,
            pal::with_alpha(hex(0xC084FC), a),
        );
    }
    // Band 3: 14 glow star stickers (5-point, f 0.15).
    let fw = w.at(2);
    if fw > 0.0 {
        let span = 1000.0;
        for i in 0..14u32 {
            let x = 30.0 + super::hash(i * 5) * 420.0;
            let y = (super::hash(i * 7) * span - cam * 0.15).rem_euclid(span);
            let r = 3.0 + super::hash(i * 3) * 2.0;
            m.fan(
                &super::super::shapes::star_pts(v2(x, y), r, r * 0.45, 5, 0.0),
                pal::with_alpha(hex(0xD9F99D), 0.5 * fw),
            );
        }
    }
}
