//! Procedural icon set (DESIGN §15). Every symbol that is not a real word is drawn from
//! these shapes instead of a font glyph. Geometry is in units of `s` (the edge of the
//! icon's bounding square) relative to the center, so it stays crisp at any size; the ink
//! outline width is fixed in pixels and does not scale.

use std::f32::consts::{PI, TAU};

use super::Font;
use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::palette::{self as pal, fade, with_alpha};
use super::shapes::{Mesh, arc_pts, ellipse_pts, rounded_rect_pts, v2};
use super::{Align, draw_text, text_in_rect, text_width};

/// Bar colors cycling across an equalizer.
pub const EQ_COLORS: [Color; 3] = [pal::MINT, pal::MONEY, pal::SKY];
/// Padlock body / shackle (DESIGN §15).
pub const LOCK_BODY: Color = pal::rgb(0x94A3B8);
pub const LOCK_SHACKLE: Color = pal::CARD_SHADOW;

/// Liberation Sans cap height as a fraction of the font size (matches `render`).
const CAP: f32 = 0.73;

/// Outline width: 1.5 px under 14 px, 2 px otherwise.
pub fn ink_width(s: f32) -> f32 {
    if s < 14.0 { 1.5 } else { 2.0 }
}

fn is_ink(c: Color) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    near(c.r, pal::INK.r) && near(c.g, pal::INK.g) && near(c.b, pal::INK.b)
}

fn at(c: Vec2, s: f32, x: f32, y: f32) -> Vec2 {
    v2(c.x + x * s, c.y + y * s)
}

fn pts(c: Vec2, s: f32, raw: &[(f32, f32)]) -> Vec<Vec2> {
    raw.iter().map(|&(x, y)| at(c, s, x, y)).collect()
}

fn rect_pts(c: Vec2, s: f32, x0: f32, y0: f32, x1: f32, y1: f32, rad: f32) -> Vec<Vec2> {
    rounded_rect_pts(
        Rect::new(c.x + x0 * s, c.y + y0 * s, (x1 - x0) * s, (y1 - y0) * s),
        rad * s,
    )
}

/// Band between two closed outlines with matching point counts.
fn ring(m: &mut Mesh, outer: &[Vec2], inner: &[Vec2], color: Color) {
    let n = outer.len().min(inner.len());
    for i in 0..n {
        let j = (i + 1) % n;
        m.tri(outer[i], outer[j], inner[i], color);
        m.tri(inner[i], outer[j], inner[j], color);
    }
}

fn outlined(m: &mut Mesh, p: &[Vec2], fill: Color, ink_w: f32) {
    m.poly(p, fill);
    m.stroke(p, ink_w, pal::INK, true);
}

// --- Locks and direction ------------------------------------------------------------

pub fn padlock(c: Vec2, s: f32, color: Color) {
    let mut m = Mesh::new();
    let hub = v2(c.x, c.y - 0.04 * s);
    let outer = arc_pts(hub, 0.26 * s, 0.26 * s, PI, TAU, 12);
    let inner = arc_pts(hub, 0.16 * s, 0.16 * s, TAU, PI, 12);
    ring(&mut m, &outer, &inner, LOCK_SHACKLE);
    m.stroke(&outer, 1.5, pal::INK, false);
    m.stroke(&inner, 1.5, pal::INK, false);
    let body = rect_pts(c, s, -0.36, -0.04, 0.36, 0.46, 0.08);
    outlined(&mut m, &body, color, ink_width(s));
    m.disc(at(c, s, 0.0, 0.16), 0.06 * s, pal::INK);
    let key = pts(c, s, &[(-0.04, 0.18), (0.04, 0.18), (0.0, 0.32)]);
    m.poly(&key, pal::INK);
    m.draw();
}

pub fn back_arrow(c: Vec2, s: f32, color: Color) {
    let p = pts(
        c,
        s,
        &[
            (-0.45, 0.0),
            (-0.05, -0.36),
            (-0.05, -0.13),
            (0.45, -0.13),
            (0.45, 0.13),
            (-0.05, 0.13),
            (-0.05, 0.36),
        ],
    );
    let mut m = Mesh::new();
    m.poly(&p, color);
    if !is_ink(color) {
        m.stroke(&p, 2.0, pal::INK, true);
    }
    m.draw();
}

pub fn chevron_left(c: Vec2, s: f32, color: Color) {
    chevron(c, s, color, 1.0);
}

pub fn chevron_right(c: Vec2, s: f32, color: Color) {
    chevron(c, s, color, -1.0);
}

fn chevron(c: Vec2, s: f32, color: Color, dir: f32) {
    let p = pts(
        c,
        s,
        &[(0.18 * dir, -0.36), (-0.18 * dir, 0.0), (0.18 * dir, 0.36)],
    );
    let mut m = Mesh::new();
    let w = 0.16 * s;
    if !is_ink(color) {
        m.stroke(&p, w + 4.0, pal::INK, false);
    }
    m.stroke(&p, w, color, false);
    m.draw();
}

// --- Status and alerts --------------------------------------------------------------

/// Notification dot scale pulse, 1.0 -> 1.15 -> 1.0 over 1.2 s.
pub fn notif_pulse(t: f32) -> f32 {
    1.0 + 0.15 * (0.5 - 0.5 * (t / 1.2 * TAU).cos())
}

/// LIVE dot alpha pulse, 0.6..1.0 at 1 Hz.
pub fn live_alpha(t: f32) -> f32 {
    0.8 + 0.2 * (t * TAU).sin()
}

pub fn notification_dot(c: Vec2, s: f32, color: Color, t: f32) {
    let r = 0.5 * s * notif_pulse(t);
    let mut m = Mesh::new();
    m.disc(c, r, pal::INK);
    m.disc(c, (r - 2.0).max(r * 0.4), pal::WHITE);
    m.disc(c, (r - 4.0).max(r * 0.15), color);
    m.draw();
}

pub fn live_dot(c: Vec2, s: f32, color: Color, t: f32) {
    let mut m = Mesh::new();
    m.disc(c, 0.5 * s, fade(color, live_alpha(t)));
    m.draw();
}

pub fn check(c: Vec2, s: f32, color: Color) {
    let p = pts(c, s, &[(-0.32, 0.02), (-0.08, 0.28), (0.34, -0.26)]);
    let mut m = Mesh::new();
    m.stroke(&p, 0.16 * s + 3.0, pal::INK, false);
    m.stroke(&p, 0.16 * s, color, false);
    m.draw();
}

pub fn shield(c: Vec2, s: f32, color: Color) {
    // Medieval heater shield: flat top, straight sides, bottom curving to a point.
    // The outline is in units of s and scales uniformly by k about c, arc included.
    let outline = |k: f32| {
        let w = 0.42 * k;
        let top = -0.44 * k;
        let side = 0.1422 * k;
        let a0 = 0.2158_f32;
        let mut p = vec![at(c, s, -w, top), at(c, s, w, top), at(c, s, w, side)];
        p.extend(arc_pts(
            v2(c.x, c.y + 0.05 * k * s),
            0.43 * k * s,
            0.43 * k * s,
            a0,
            PI - a0,
            24,
        ));
        p
    };
    let outer = outline(1.0);
    let mid = outline(1.0 - ink_width(s) / s);
    let inner = outline(1.0 - ink_width(s) / s - 2.0 / s);
    let mut m = Mesh::new();
    m.poly(&outer, pal::INK);
    m.poly(&mid, color);
    m.poly(&inner, pal::lerp(color, pal::WHITE, 0.7));
    let glint = arc_pts(
        c,
        0.28 * s,
        0.28 * s,
        200f32.to_radians(),
        245f32.to_radians(),
        10,
    );
    m.stroke(&glint, 2.0, pal::WHITE, false);
    m.draw();
}

pub fn heart(c: Vec2, s: f32, color: Color) {
    let mut m = Mesh::new();
    m.poly(&heart_points(c, s, 1.0), pal::INK);
    m.poly(&heart_points(c, s, 1.0 - ink_width(s) / s), color);
    m.draw();
}

/// Heart without the ink outline, for faint overlays where an opaque outline would pop.
pub fn heart_plain(c: Vec2, s: f32, color: Color) {
    let mut m = Mesh::new();
    m.poly(&heart_points(c, s, 1.0), color);
    m.draw();
}

/// Parametric heart sampled into a polygon, scaled by `k`; the outlined variant draws a
/// slightly larger ink heart behind, same trick as `shield`.
pub fn heart_points(c: Vec2, s: f32, k: f32) -> Vec<Vec2> {
    (0..24)
        .map(|i| {
            let t = i as f32 / 24.0 * TAU;
            let x = 16.0 * t.sin().powi(3);
            let y =
                13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            at(c, s * k / 17.0, x, -y)
        })
        .collect()
}

pub fn pause(c: Vec2, s: f32, color: Color) {
    let mut m = Mesh::new();
    for (x0, x1) in [(-0.26, -0.08), (0.08, 0.26)] {
        let p = rect_pts(c, s, x0, -0.30, x1, 0.30, 0.05);
        outlined(&mut m, &p, color, ink_width(s));
    }
    m.draw();
}

/// Camera (result-screen SCREENSHOT button): ink silhouette with an inset colored
/// body, viewfinder bump, lens ring and flash dot.
pub fn camera(c: Vec2, s: f32, color: Color) {
    let mut m = Mesh::new();
    let k = 1.0 - ink_width(s) / s;
    let body = rect_pts(c, s, -0.46, -0.22, 0.46, 0.38, 0.10);
    let bump = rect_pts(c, s, -0.18, -0.40, 0.14, -0.22, 0.05);
    m.poly(&body, pal::INK);
    m.poly(&bump, pal::INK);
    m.poly(
        &rect_pts(c, s, -0.46 * k, -0.22 * k, 0.46 * k, 0.38 * k, 0.10 * k),
        color,
    );
    m.poly(
        &rect_pts(c, s, -0.18 * k, -0.40 * k, 0.14 * k, -0.22 * k, 0.05 * k),
        color,
    );
    let ring = |r: f32| arc_pts(c, r * s, r * s, 0.0, TAU, 24);
    m.poly(&ring(0.20), pal::INK);
    m.poly(&ring(0.20 * k), color);
    m.disc(c, 0.05 * s, pal::INK);
    m.disc(
        at(c, s, 0.32, -0.10),
        0.045 * s,
        pal::lerp(color, pal::INK, 0.4),
    );
    m.draw();
}

/// Clipboard (result-screen COPY button): board with a clip on top and text lines.
pub fn clipboard(c: Vec2, s: f32, color: Color) {
    let mut m = Mesh::new();
    let k = 1.0 - ink_width(s) / s;
    let board = rect_pts(c, s, -0.34, -0.28, 0.34, 0.42, 0.08);
    let clip = rect_pts(c, s, -0.13, -0.42, 0.13, -0.26, 0.06);
    m.poly(&board, pal::INK);
    m.poly(&clip, pal::INK);
    m.poly(
        &rect_pts(c, s, -0.34 * k, -0.28 * k, 0.34 * k, 0.42 * k, 0.08 * k),
        color,
    );
    m.poly(
        &rect_pts(c, s, -0.13 * k, -0.42 * k, 0.13 * k, -0.26 * k, 0.06 * k),
        color,
    );
    let line = pal::lerp(color, pal::INK, 0.4);
    for y in [-0.04, 0.11, 0.26] {
        m.stroke(&pts(c, s, &[(-0.20, y), (0.20, y)]), 0.055 * s, line, false);
    }
    m.draw();
}

/// Share (result-screen SHARE button on Android): open box with an arrow up-right.
pub fn share(c: Vec2, s: f32, color: Color) {
    let mut m = Mesh::new();
    let w = 0.10 * s + ink_width(s);
    // Box open at the top-right corner.
    let boxp = pts(
        c,
        s,
        &[(-0.40, -0.02), (-0.40, 0.40), (0.40, 0.40), (0.40, 0.08)],
    );
    m.stroke(&boxp, w, pal::INK, false);
    m.stroke(&boxp, w - ink_width(s), color, false);
    // Arrow shaft and head pointing up-right out of the box.
    let shaft = pts(c, s, &[(-0.08, 0.08), (0.26, -0.26)]);
    m.stroke(&shaft, w, pal::INK, false);
    m.stroke(&shaft, w - ink_width(s), color, false);
    let head = pts(c, s, &[(0.00, -0.30), (0.30, -0.30), (0.30, 0.00)]);
    m.stroke(&head, w, pal::INK, false);
    m.stroke(&head, w - ink_width(s), color, false);
    m.draw();
}

// --- Music --------------------------------------------------------------------------

/// Shortest a bar gets, so idle bars still read as an equalizer.
pub const EQ_MIN: f32 = 0.16;

/// One bar's height as a fraction of `s`: the level (0..1) mapped onto
/// [`EQ_MIN`]`..1.0`.
pub fn eq_bar_height(level: f32) -> f32 {
    EQ_MIN + (1.0 - EQ_MIN) * level.clamp(0.0, 1.0)
}

/// Bar width as a fraction of `s` for `n` bars across the icon's width.
pub fn eq_bar_width(n: usize) -> f32 {
    1.0 / (1.5 * n as f32)
}

pub fn eq_color(i: usize) -> Color {
    EQ_COLORS[i % EQ_COLORS.len()]
}

/// Draws one bar per level (0..1). With no audio, pass all zeros so the icon
/// sits still at [`EQ_MIN`].
pub fn equalizer(c: Vec2, s: f32, levels: &[f32]) {
    let n = levels.len();
    let bw = eq_bar_width(n) * s;
    let gap = bw * 0.5;
    let x0 = c.x - s / 2.0;
    let bottom = c.y + s / 2.0;
    let mut m = Mesh::new();
    for (i, &level) in levels.iter().enumerate() {
        let h = eq_bar_height(level) * s;
        let r = Rect::new(x0 + i as f32 * (bw + gap), bottom - h, bw, h);
        let p = rounded_rect_pts(r, (bw * 0.25).min(3.0));
        m.poly(&p, eq_color(i));
        m.stroke(&p, 1.5, pal::INK, true);
    }
    m.draw();
}

pub fn music_note(c: Vec2, s: f32, color: Color) {
    let mut m = Mesh::new();
    let head = ellipse_pts(at(c, s, -0.14, 0.28), 0.17 * s, 0.13 * s, -20.0, 20);
    m.poly(&head, color);
    m.stroke(&head, 1.5, pal::INK, true);
    let stem = rect_pts(c, s, 0.02, -0.42, 0.12, 0.28, 0.0);
    m.poly(&stem, color);
    let flag = pts(
        c,
        s,
        &[(0.12, -0.42), (0.40, -0.20), (0.30, -0.08), (0.12, -0.22)],
    );
    m.poly(&flag, color);
    m.poly(&stem, color);
    m.stroke(&flag, 1.5, pal::INK, true);
    m.draw();
}

/// Built-in icon a MIDI track can pick with `icon = <name>` in its sidecar.
/// Unknown or absent names draw [`music_note`]. Padlock is deliberately absent:
/// it means locked, not a track style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TrackIcon {
    #[default]
    MusicNote,
    Heart,
    Shield,
    Sparkle,
    Check,
    Coin,
}

impl TrackIcon {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "music_note" => Some(Self::MusicNote),
            "heart" => Some(Self::Heart),
            "shield" => Some(Self::Shield),
            "sparkle" => Some(Self::Sparkle),
            "check" => Some(Self::Check),
            "coin" | "money" => Some(Self::Coin),
            _ => None,
        }
    }

    pub fn draw(self, c: Vec2, s: f32, color: Color, t: f32) {
        match self {
            Self::MusicNote => music_note(c, s, color),
            Self::Heart => heart(c, s, color),
            Self::Shield => shield(c, s, color),
            Self::Sparkle => sparkle(c, s, color, t),
            Self::Check => check(c, s, color),
            Self::Coin => coin(c, s, color),
        }
    }
}

/// Gold coin with an inset rim and a stamped bar; `color` is the face, and its alpha
/// fades the whole coin.
pub fn coin(c: Vec2, s: f32, color: Color) {
    let circle = |r: f32| arc_pts(c, r * s, r * s, 0.0, 2.0 * PI, 28);
    let a = color.a;
    let mut m = Mesh::new();
    m.poly(&circle(0.44), with_alpha(pal::INK, a));
    m.poly(&circle(0.44 - ink_width(s) / s), color);
    let rim = with_alpha(pal::lerp(color, pal::INK, 0.35), a);
    m.stroke(&circle(0.3), 1.5_f32.min(0.08 * s), rim, true);
    let bar = pts(c, s, &[(0.0, -0.16), (0.0, 0.16)]);
    m.stroke(&bar, 0.1 * s, rim, false);
    let glint = arc_pts(
        c,
        0.36 * s,
        0.36 * s,
        200f32.to_radians(),
        250f32.to_radians(),
        8,
    );
    m.stroke(
        &glint,
        2.0_f32.min(0.1 * s),
        with_alpha(pal::WHITE, a),
        false,
    );
    m.draw();
}

/// Muted state of `music_note`: greyed note with a diagonal strike in `color`.
pub fn music_note_muted(c: Vec2, s: f32, color: Color) {
    music_note(c, s, pal::MUTED);
    let mut m = Mesh::new();
    let strike = pts(c, s, &[(-0.44, 0.44), (0.44, -0.44)]);
    m.stroke(&strike, 2.5, color, false);
    m.draw();
}

// --- Accents ------------------------------------------------------------------------

fn sparkle_shape(m: &mut Mesh, c: Vec2, s: f32, scale: f32, color: Color) {
    let raw = [
        (0.0, -0.5),
        (0.12, -0.12),
        (0.5, 0.0),
        (0.12, 0.12),
        (0.0, 0.5),
        (-0.12, 0.12),
        (-0.5, 0.0),
        (-0.12, -0.12),
    ];
    let p: Vec<Vec2> = raw.iter().map(|&(x, y)| at(c, s * scale, x, y)).collect();
    m.fan(&p, color);
    m.stroke(&p, 1.5, pal::INK, true);
}

pub fn sparkle(c: Vec2, s: f32, color: Color, t: f32) {
    let scale = 0.925 + 0.075 * (t * 1.5 * TAU).sin();
    let mut m = Mesh::new();
    sparkle_shape(&mut m, c, s, scale, color);
    sparkle_shape(&mut m, at(c, s, 0.34, -0.34), s, 0.35 * scale, color);
    m.draw();
}

pub fn sealed_card(c: Vec2, s: f32, accent: Color, t: f32) {
    let card = Rect::new(c.x - 0.31 * s, c.y - 0.44 * s, 0.62 * s, 0.88 * s);
    let mut m = Mesh::new();
    outlined(
        &mut m,
        &rounded_rect_pts(card, 0.07 * s),
        pal::NIGHT_GRID,
        ink_width(s),
    );
    let inset = 0.05 * s;
    let inner = Rect::new(
        card.x + inset,
        card.y + inset,
        card.w - 2.0 * inset,
        card.h - 2.0 * inset,
    );
    m.stroke(&rounded_rect_pts(inner, 0.02 * s), 2.0, accent, true);
    m.disc(c, 0.16 * s, pal::INK);
    m.disc(
        c,
        (0.16 * s - 2.0).max(0.0),
        fade(accent, 0.9 + 0.1 * (t * TAU).sin()),
    );
    sparkle_shape(&mut m, c, 0.22 * s, 1.0, pal::WHITE);
    m.draw();
}

// --- Small controls -----------------------------------------------------------------

fn rounded_bar(c: Vec2, s: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Vec2> {
    rect_pts(c, s, x0, y0, x1, y1, (x1 - x0).min(y1 - y0) / 2.0)
}

pub fn minus(c: Vec2, s: f32, color: Color) {
    let mut m = Mesh::new();
    let bar = rounded_bar(c, s, -0.32, -0.09, 0.32, 0.09);
    outlined(&mut m, &bar, color, ink_width(s));
    m.draw();
}

pub fn plus(c: Vec2, s: f32, color: Color) {
    let mut m = Mesh::new();
    m.poly(&rounded_bar(c, s, -0.32, -0.09, 0.32, 0.09), color);
    m.poly(&rounded_bar(c, s, -0.09, -0.32, 0.09, 0.32), color);
    // The cross union as one closed polygon, so the outline never cuts across the middle.
    let union = pts(
        c,
        s,
        &[
            (-0.09, -0.32),
            (0.09, -0.32),
            (0.09, -0.09),
            (0.32, -0.09),
            (0.32, 0.09),
            (0.09, 0.09),
            (0.09, 0.32),
            (-0.09, 0.32),
            (-0.09, 0.09),
            (-0.32, 0.09),
            (-0.32, -0.09),
            (-0.09, -0.09),
        ],
    );
    m.stroke(&union, ink_width(s), pal::INK, true);
    m.draw();
}

// --- Keycaps and touch hints --------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyDir {
    Left,
    Right,
    Up,
    Down,
    Space,
}

fn arrow_rot(dir: KeyDir) -> f32 {
    match dir {
        KeyDir::Right | KeyDir::Space => 0.0,
        KeyDir::Left => PI,
        KeyDir::Up => -PI / 2.0,
        KeyDir::Down => PI / 2.0,
    }
}

fn key_arrow(c: Vec2, s: f32, dir: KeyDir) {
    let m = arrow_rot(dir);
    let (sin, cos) = m.sin_cos();
    let raw = [
        (-0.25, -0.045),
        (-0.04, -0.045),
        (-0.04, -0.14),
        (0.25, 0.0),
        (-0.04, 0.14),
        (-0.04, 0.045),
        (-0.25, 0.045),
    ];
    let p: Vec<Vec2> = raw
        .iter()
        .map(|&(x, y)| v2(c.x + (x * cos - y * sin) * s, c.y + (x * sin + y * cos) * s))
        .collect();
    let mut mesh = Mesh::new();
    mesh.poly(&p, pal::INK);
    mesh.draw();
}

/// Face size in pixels for a keycap of scale `s` (DESIGN §15: 30x30, SPACE 72x30).
pub fn keycap_size(dir: KeyDir, s: f32) -> (f32, f32) {
    let k = s / 30.0;
    match dir {
        KeyDir::Space => (72.0 * k, 30.0 * k),
        _ => (30.0 * k, 30.0 * k),
    }
}

/// White key face with a shadow lip, `w x h` centered on `c`, for a keycap of scale `s`.
fn keycap_face(c: Vec2, w: f32, h: f32, s: f32) {
    let k = s / 30.0;
    let face = Rect::new(c.x - w / 2.0, c.y - h / 2.0, w, h);
    let mut m = Mesh::new();
    let lip = Rect::new(face.x, face.y + 3.0 * k, w, h);
    m.poly(&rounded_rect_pts(lip, 6.0 * k), pal::CARD_SHADOW);
    let face_pts = rounded_rect_pts(face, 6.0 * k);
    m.poly(&face_pts, pal::CARD);
    m.stroke(&face_pts, ink_width(s), pal::INK, true);
    m.draw();
}

/// Width of a [`keycap_label`] of scale `s`: square, widening for longer labels.
pub fn keycap_label_width(font: &Font, s: f32, label: &str) -> f32 {
    let k = s / 30.0;
    (30.0 * k).max(text_width(font, label, 15.0 * k) + 14.0 * k)
}

/// A keyboard key with a written label (`R`, `ESC`) centered on `c`, e.g. a shortcut
/// hint on a button.
pub fn keycap_label(font: &Font, c: Vec2, s: f32, label: &str) {
    let k = s / 30.0;
    keycap_face(c, keycap_label_width(font, s, label), 30.0 * k, s);
    let size = 15.0 * k;
    let tw = text_width(font, label, size);
    text_in_rect(
        font,
        label,
        size,
        Rect::new(c.x - tw / 2.0, c.y - size * CAP / 2.0, tw, size * CAP),
        pal::INK,
    );
}

pub fn keycap(font: &Font, c: Vec2, s: f32, dir: KeyDir) {
    let (w, h) = keycap_size(dir, s);
    let k = s / 30.0;
    keycap_face(c, w, h, s);
    if dir == KeyDir::Space {
        let size = 11.0 * k;
        let tw = text_width(font, "SPACE", size);
        text_in_rect(
            font,
            "SPACE",
            size,
            Rect::new(c.x - tw / 2.0, c.y - size * CAP / 2.0, tw, size * CAP),
            pal::INK,
        );
    } else {
        key_arrow(c, s * 0.62, dir);
    }
}

pub fn tap_ripple(c: Vec2, s: f32, color: Color, t: f32) {
    let p = (t / 1.2).fract();
    let mut m = Mesh::new();
    m.disc(c, 0.14 * s, color);
    for (r0, a) in [(0.30, 0.6), (0.46, 0.3)] {
        let r = (r0 + 0.08 * p) * s;
        m.stroke(
            &ellipse_pts(c, r, r, 0.0, 24),
            2.0,
            fade(color, a * (1.0 - p)),
            true,
        );
    }
    m.draw();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneSide {
    Left,
    Right,
}

/// One half of the phone outline (rounded outer corners, straight inner edge).
fn half_phone_pts(c: Vec2, s: f32, side: ZoneSide) -> Vec<Vec2> {
    let (corner_x, top0, top1, bot0, bot1) = if side == ZoneSide::Left {
        (-0.25, -PI / 2.0, -PI, PI, PI / 2.0)
    } else {
        (0.25, -PI / 2.0, 0.0, 0.0, PI / 2.0)
    };
    let mut p = vec![v2(c.x, c.y - 0.5 * s)];
    p.extend(arc_pts(
        at(c, s, corner_x, -0.4),
        0.1 * s,
        0.1 * s,
        top0,
        top1,
        5,
    ));
    p.extend(arc_pts(
        at(c, s, corner_x, 0.4),
        0.1 * s,
        0.1 * s,
        bot0,
        bot1,
        5,
    ));
    p.push(v2(c.x, c.y + 0.5 * s));
    p
}

pub fn tap_zone(c: Vec2, s: f32, color: Color, side: ZoneSide, t: f32) {
    let dir = if side == ZoneSide::Left { -1.0 } else { 1.0 };
    let phone = Rect::new(c.x - 0.35 * s, c.y - 0.5 * s, 0.7 * s, s);
    let mut m = Mesh::new();
    let body = rounded_rect_pts(phone, 0.1 * s);
    m.poly(&body, pal::CARD);
    m.poly(&half_phone_pts(c, s, side), with_alpha(color, 0.35));
    m.stroke(&body, ink_width(s), pal::INK, true);
    m.draw();
    tap_ripple(v2(c.x + dir * 0.175 * s, c.y), 0.4 * s, pal::INK, t);
}

// --- QA gallery ---------------------------------------------------------------------

/// `--screen-shot icons`: every icon on the sketchbook background at two sizes.
pub fn draw_qa_sheet(fonts: &super::Fonts, t: f32) {
    super::draw_background(t * 10.0, 0.0, t);
    draw_text(
        &fonts.bold,
        "ICON SET",
        22.0,
        v2(240.0, 12.0),
        pal::INK,
        Align::Center,
        Some((pal::PAPER, 2.0)),
    );
    let f = &fonts.bold;
    let cell = |col: usize, row: usize, label: &str, draw: &dyn Fn(Vec2, f32)| {
        let x = 66.0 + col as f32 * 116.0;
        let y = 132.0 + row as f32 * 88.0;
        draw(v2(x - 18.0, y), 40.0);
        draw(v2(x + 30.0, y + 8.0), 22.0);
        draw_text(
            f,
            label,
            10.0,
            v2(x, y + 40.0),
            pal::MUTED,
            Align::Center,
            None,
        );
    };
    cell(0, 0, "padlock", &|c, s| padlock(c, s, LOCK_BODY));
    cell(1, 0, "back_arrow", &|c, s| back_arrow(c, s, pal::INK));
    cell(2, 0, "chevron_left", &|c, s| chevron_left(c, s, pal::INK));
    cell(3, 0, "chevron_right", &|c, s| chevron_right(c, s, pal::INK));
    cell(0, 1, "sealed_card", &|c, s| {
        sealed_card(c, s, pal::ORIGIN_ORIGINAL, t)
    });
    cell(1, 1, "sparkle", &|c, s| sparkle(c, s, pal::GOLD, t));
    cell(2, 1, "check", &|c, s| check(c, s, pal::MINT));
    cell(3, 1, "notification_dot", &|c, s| {
        notification_dot(c, s, pal::DANGER, t)
    });
    let eq_levels: [f32; 12] = std::array::from_fn(|i| 0.25 + 0.7 * ((i * 7 % 12) as f32 / 11.0));
    cell(0, 2, "equalizer 12", &|c, s| equalizer(c, s, &eq_levels));
    cell(1, 2, "equalizer 4", &|c, s| {
        equalizer(c, s, &[0.9, 0.35, 0.65, 0.2])
    });
    cell(2, 2, "music_note", &|c, s| music_note(c, s, pal::INK));
    cell(3, 2, "origin mint", &|c, s| {
        sealed_card(c, s, pal::ORIGIN_ORIGINAL, t)
    });
    cell(0, 3, "sealed_card", &|c, s| {
        sealed_card(c, s, pal::ORIGIN_PARODY, t)
    });
    cell(1, 3, "minus", &|c, s| minus(c, s, pal::INK));
    cell(2, 3, "plus", &|c, s| plus(c, s, pal::INK));
    cell(3, 3, "origin violet", &|c, s| {
        sealed_card(c, s, pal::ORIGIN_PARODY, t)
    });
    cell(0, 4, "keycap L", &|c, s| {
        keycap(&fonts.bold, c, s.min(26.0), KeyDir::Left)
    });
    cell(1, 4, "keycap R", &|c, s| {
        keycap(&fonts.bold, c, s.min(26.0), KeyDir::Right)
    });
    cell(2, 4, "keycap Up", &|c, s| {
        keycap(&fonts.bold, c, s.min(26.0), KeyDir::Up)
    });
    cell(3, 4, "keycap Down", &|c, s| {
        keycap(&fonts.bold, c, s.min(26.0), KeyDir::Down)
    });
    cell(0, 5, "keycap SPACE", &|c, s| {
        keycap(&fonts.bold, c, s.min(24.0), KeyDir::Space)
    });
    cell(1, 5, "tap_ripple", &|c, s| tap_ripple(c, s, pal::INK, t));
    cell(2, 5, "tap_zone L", &|c, s| {
        tap_zone(c, s, pal::MONEY, ZoneSide::Left, t)
    });
    cell(3, 5, "tap_zone R", &|c, s| {
        tap_zone(c, s, pal::MONEY, ZoneSide::Right, t)
    });
    cell(0, 6, "pause", &|c, s| pause(c, s, pal::INK));
    cell(1, 6, "shield", &|c, s| shield(c, s, pal::SILVER));
    cell(2, 6, "live_dot", &|c, s| live_dot(c, s, pal::DANGER, t));
    cell(3, 6, "music_note_muted", &|c, s| {
        music_note_muted(c, s, pal::INK)
    });
    cell(0, 7, "camera", &|c, s| camera(c, s, pal::INK));
    cell(1, 7, "camera mint", &|c, s| camera(c, s, pal::MINT));
    cell(2, 7, "clipboard", &|c, s| clipboard(c, s, pal::INK));
    cell(3, 7, "share", &|c, s| share(c, s, pal::INK));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equalizer_bars_map_levels_between_the_minimum_and_full() {
        assert_eq!(eq_bar_height(0.0), EQ_MIN);
        assert_eq!(eq_bar_height(1.0), 1.0);
        assert_eq!(eq_bar_height(-1.0), EQ_MIN);
        assert_eq!(eq_bar_height(4.0), 1.0);
        let mid = eq_bar_height(0.5);
        assert!(mid > EQ_MIN && mid < 0.62, "{mid}");
        for step in 0..=20 {
            let h = eq_bar_height(step as f32 / 20.0);
            assert!((EQ_MIN..=1.0).contains(&h), "{h}");
        }
    }

    #[test]
    fn equalizer_with_no_audio_sits_at_the_minimum() {
        let levels = [0.0f32; 12];
        for level in levels {
            assert_eq!(eq_bar_height(level), EQ_MIN);
        }
    }

    #[test]
    fn equalizer_bars_fit_the_icon_width() {
        let w = eq_bar_width(12);
        let total = 12.0 * w + 11.0 * (w * 0.5);
        assert!(total <= 1.0 + 1e-6);
        assert!(total > 0.9);
    }

    #[test]
    fn equalizer_colors_cycle() {
        assert_eq!(eq_color(0), pal::MINT);
        assert_eq!(eq_color(1), pal::MONEY);
        assert_eq!(eq_color(2), pal::SKY);
        assert_eq!(eq_color(5), pal::SKY);
    }

    #[test]
    fn pulses_stay_in_range() {
        for step in 0..40 {
            let t = step as f32 * 0.05;
            let n = notif_pulse(t);
            assert!((1.0..=1.15 + 1e-5).contains(&n), "{n}");
            let a = live_alpha(t);
            assert!((0.6 - 1e-5..=1.0 + 1e-5).contains(&a), "{a}");
        }
        assert!((notif_pulse(0.0) - 1.0).abs() < 1e-6);
        assert!((notif_pulse(0.6) - 1.15).abs() < 1e-4);
        assert!((notif_pulse(1.2) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn ink_outline_thins_below_14_px() {
        assert_eq!(ink_width(13.0), 1.5);
        assert_eq!(ink_width(14.0), 2.0);
        assert_eq!(ink_width(48.0), 2.0);
    }

    #[test]
    fn space_keycap_is_2_4_wide() {
        assert_eq!(keycap_size(KeyDir::Space, 30.0), (72.0, 30.0));
        assert_eq!(keycap_size(KeyDir::Left, 30.0), (30.0, 30.0));
    }
}
