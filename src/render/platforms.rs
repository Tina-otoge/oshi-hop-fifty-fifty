//! Platforms (DESIGN §2.3) with skin re-colors (§3.5).

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::cosmetics::{SkinColors, skin_colors};
use super::palette::{self as pal, rgb};
use super::shapes::{Affine, Mesh, rounded_rect_pts, star_pts, v2};

pub const PLATFORM_W: f32 = 72.0;
pub const PLATFORM_H: f32 = 14.0;
pub const ZIPLINE_H: f32 = 16.0;
const RAINBOW_BANDS: [u32; 6] = [0xEF4444, 0xF97316, 0xFACC15, 0x22C55E, 0x38BDF8, 0xA855F7];

/// Visual state of one platform. `draw_platform` centers it on `center`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlatformLook {
    /// Solid unlimited bounces.
    SketchPad,
    /// Moving pad; `dir` is the current horizontal direction (-1/1) for the chevrons.
    Conveyor { dir: f32 },
    /// Up/down mover (Stage 2+): the conveyor's colors, chevrons pointing the way it
    /// travels (`up`).
    Lift { up: bool },
    /// Breakable decoy; `shatter` 0 = intact, 0..1 = shards falling/fading after touch.
    CopiumGlass { shatter: f32 },
    /// Break-after-use pad; `bounces_left` (1 or 2, rolled 50/50 on spawn) shows as
    /// pips, `vanish` 0..1 flashes white and fades (0.20 s in-game).
    GhostPing { bounces_left: u8, vanish: f32 },
    /// Mega-bounce pylon (72x16, ignores skins).
    Zipline,
    /// Hop-Boo spring attachment. `center` is the pod's bottom-center (the host pad's top
    /// surface). `stretch` 0 = rest, 1 = fully stretched, negative = compressed.
    HopBoo { stretch: f32 },
}

fn luminance(c: Color) -> f32 {
    0.299 * c.r + 0.587 * c.g + 0.114 * c.b
}

/// Base pad: outline (edge), lip strip at the bottom, body, top highlight.
fn pad(m: &mut Mesh, r: Rect, body: Color, lip: Color, edge: Color, neon: bool) {
    let o = 2.0;
    if neon {
        let g = Rect::new(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0);
        m.poly(
            &rounded_rect_pts(g, 8.0),
            pal::with_alpha(edge, 0.22 * edge.a),
        );
    }
    let outer = Rect::new(r.x - o, r.y - o, r.w + 2.0 * o, r.h + 2.0 * o);
    m.poly(&rounded_rect_pts(outer, 6.0), edge);
    m.poly(&rounded_rect_pts(r, 4.0), lip);
    m.poly(
        &rounded_rect_pts(Rect::new(r.x, r.y, r.w, r.h - 4.0), 4.0),
        body,
    );
    let hl = pal::with_alpha(pal::WHITE, 0.35 * body.a);
    m.rect(Rect::new(r.x + 4.0, r.y + 1.5, r.w - 8.0, 1.5), hl);
}

/// Draw a platform for the equipped skin (unknown skin ids use Sketchbook Mint).
/// `width` is normally `PLATFORM_W`; `time` drives small animations.
pub fn draw_platform(look: PlatformLook, skin_id: &str, center: Vec2, width: f32, time: f32) {
    platform_mesh(look, skin_id, center, width, time).draw();
}

/// Same pad drawn at `alpha` opacity (World's End ghost pads).
pub fn draw_platform_faded(
    look: PlatformLook,
    skin_id: &str,
    center: Vec2,
    width: f32,
    time: f32,
    alpha: f32,
) {
    let mut m = platform_mesh(look, skin_id, center, width, time);
    m.fade(alpha);
    m.draw();
}

/// Same pad rotated `tilt_deg` around its center (logo underline).
pub fn draw_platform_tilted(
    look: PlatformLook,
    skin_id: &str,
    center: Vec2,
    width: f32,
    time: f32,
    tilt_deg: f32,
) {
    let mut m = platform_mesh(look, skin_id, center, width, time);
    m.transform(&Affine::rotate_about(tilt_deg, center));
    m.draw();
}

fn platform_mesh(look: PlatformLook, skin_id: &str, center: Vec2, width: f32, time: f32) -> Mesh {
    let sk = skin_colors(skin_id);
    let mut m = Mesh::new();
    let r = Rect::new(
        center.x - width / 2.0,
        center.y - PLATFORM_H / 2.0,
        width,
        PLATFORM_H,
    );
    match look {
        PlatformLook::SketchPad => {
            pad(&mut m, r, sk.normal, sk.normal_lip, sk.normal_edge, sk.neon);
            normal_trim(&mut m, r, skin_id, &sk);
        }
        PlatformLook::Conveyor { dir } => {
            pad(&mut m, r, sk.moving, sk.moving_lip, sk.moving_edge, sk.neon);
            conveyor_trim(&mut m, r, skin_id, &sk, dir, time);
        }
        PlatformLook::Lift { up } => {
            pad(&mut m, r, sk.moving, sk.moving_lip, sk.moving_edge, sk.neon);
            lift_trim(&mut m, r, &sk, up, time);
        }
        PlatformLook::CopiumGlass { shatter } => copium(&mut m, r, &sk, shatter),
        PlatformLook::GhostPing {
            bounces_left,
            vanish,
        } => ghost(&mut m, r, &sk, crack_of(look), bounces_left, vanish, time),
        PlatformLook::Zipline => zipline(&mut m, center, width, time),
        PlatformLook::HopBoo { stretch } => hop_boo(&mut m, center, stretch, time),
    }
    m
}

fn normal_trim(m: &mut Mesh, r: Rect, skin_id: &str, sk: &SkinColors) {
    let (l, t, rr, b) = (r.x, r.y, r.x + r.w, r.y + r.h - 4.0);
    match skin_id {
        "endfield_industrial" => {
            let c = sk.trim;
            for (x, sx) in [(l + 2.0, 1.0), (rr - 2.0, -1.0)] {
                m.stroke(
                    &[v2(x + sx * 7.0, t + 2.0), v2(x, t + 2.0), v2(x, b - 0.5)],
                    1.6,
                    c,
                    false,
                );
            }
        }
        "idol_stage_pastel" => {
            let c = v2(r.x + r.w / 2.0, t + 5.0);
            m.fan(&star_pts(c, 5.0, 2.2, 5, 0.0), pal::INK);
            m.fan(&star_pts(c, 3.8, 1.6, 5, 0.0), sk.trim);
        }
        "hollow_crt_neon" => {
            for i in 0..3 {
                let y = t + 2.5 + i as f32 * 2.6;
                m.rect(
                    Rect::new(l + 3.0, y, r.w - 6.0, 0.8),
                    pal::with_alpha(sk.trim, 0.25),
                );
            }
        }
        "blue_envelope_stack" => {
            let mid = v2(r.x + r.w / 2.0, b - 1.0);
            m.stroke(
                &[v2(l + 2.0, t + 1.5), mid, v2(rr - 2.0, t + 1.5)],
                1.3,
                sk.trim,
                false,
            );
            m.disc(mid, 2.3, sk.accent);
        }
        // nod: Mario Kart 64 (Rainbow Road's banded track)
        "rainbow_platform" => {
            let band = (r.w - 8.0) / RAINBOW_BANDS.len() as f32;
            for (i, c) in RAINBOW_BANDS.iter().enumerate() {
                m.rect(
                    Rect::new(l + 4.0 + i as f32 * band, t + 4.0, band, 3.0),
                    rgb(*c),
                );
            }
            m.fan(
                &star_pts(v2(l + 9.0, t + 2.0), 2.4, 0.8, 4, 0.0),
                pal::WHITE,
            );
            m.fan(
                &star_pts(v2(rr - 12.0, b - 2.5), 1.8, 0.6, 4, 0.0),
                pal::WHITE,
            );
        }
        "cardboard_box" => {
            let c = v2(r.x + r.w / 2.0, t);
            m.rect(
                Rect::new(c.x - 7.0, t, 14.0, r.h - 4.0),
                pal::with_alpha(sk.trim, 0.8),
            );
            for dx in [-2.0, 2.0] {
                m.rect(
                    Rect::new(c.x + dx, t + 1.0, 0.7, r.h - 6.0),
                    pal::with_alpha(pal::INK, 0.2),
                );
            }
            m.rect(
                Rect::new(l + 5.0, b - 2.5, 14.0, 0.8),
                pal::with_alpha(pal::INK, 0.25),
            );
        }
        "candy_swirl" => {
            let mut x = l + 4.0;
            while x < rr - 8.0 {
                m.poly(
                    &[
                        v2(x, b),
                        v2(x + 3.5, b),
                        v2(x + 8.5, t + 1.5),
                        v2(x + 5.0, t + 1.5),
                    ],
                    pal::with_alpha(sk.accent, 0.85),
                );
                x += 11.0;
            }
        }
        "frozen_pond" => {
            for (x, len) in [(0.18, 7.0), (0.5, 10.0), (0.74, 6.0)] {
                let x = l + r.w * x;
                m.stroke(&[v2(x, t + 4.0), v2(x + len, t + 7.0)], 1.0, sk.trim, false);
            }
            m.fan(&star_pts(v2(rr - 9.0, t + 5.0), 2.6, 0.9, 4, 0.0), sk.trim);
        }
        "mossy_stone" => {
            for (x, w) in [(0.1, 14.0), (0.46, 10.0), (0.74, 16.0)] {
                let x = l + r.w * x;
                m.poly(
                    &[
                        v2(x, t + 1.0),
                        v2(x + w * 0.25, t - 2.5),
                        v2(x + w * 0.5, t + 0.5),
                        v2(x + w * 0.75, t - 3.0),
                        v2(x + w, t + 1.0),
                    ],
                    sk.trim,
                );
            }
            m.rect(
                Rect::new(l + 8.0, b - 3.0, 12.0, 0.9),
                pal::with_alpha(pal::INK, 0.22),
            );
        }
        "circuit_board" => {
            let y = t + 5.0;
            m.stroke(
                &[
                    v2(l + 4.0, y),
                    v2(l + 22.0, y),
                    v2(l + 28.0, y + 3.5),
                    v2(rr - 24.0, y + 3.5),
                    v2(rr - 18.0, y),
                    v2(rr - 4.0, y),
                ],
                1.2,
                sk.trim,
                false,
            );
            m.disc(v2(l + 4.0, y), 1.6, sk.accent);
            m.disc(v2(rr - 4.0, y), 1.6, sk.accent);
        }
        "lava_crust" => {
            let glow = pal::with_alpha(sk.trim, 0.9);
            m.stroke(
                &[
                    v2(l + 6.0, t + 3.5),
                    v2(l + 16.0, t + 7.0),
                    v2(l + 24.0, t + 4.0),
                    v2(l + 36.0, t + 8.0),
                ],
                1.3,
                glow,
                false,
            );
            m.stroke(
                &[
                    v2(rr - 20.0, t + 3.0),
                    v2(rr - 12.0, t + 7.0),
                    v2(rr - 5.0, t + 4.0),
                ],
                1.1,
                glow,
                false,
            );
        }
        "wooden_plank" => {
            for (x, w) in [(0.12, 22.0), (0.45, 18.0), (0.7, 14.0)] {
                let x = l + r.w * x;
                m.rect(
                    Rect::new(x, t + 4.5, w, 0.8),
                    pal::with_alpha(sk.trim, 0.55),
                );
            }
            for x in [l + 4.0, rr - 4.0] {
                m.disc(v2(x, t + 5.0), 1.3, sk.accent);
            }
        }
        "cloud_puff" => {
            let white = pal::with_alpha(pal::WHITE, 0.95);
            for (x, rad) in [(0.22, 5.0), (0.5, 7.0), (0.78, 5.0)] {
                let c = v2(l + r.w * x, t - 1.0);
                m.disc(c + v2(0.0, 0.8), rad + 1.6, pal::INK);
                m.disc(c, rad, white);
            }
            m.rect(
                Rect::new(l + 8.0, b - 3.0, r.w - 16.0, 1.2),
                pal::with_alpha(sk.accent, 0.5),
            );
        }
        "vaporwave_grid" => {
            for i in 0..3 {
                let y = t + 3.0 + i as f32 * 3.0;
                m.rect(
                    Rect::new(l + 3.0, y, r.w - 6.0, 0.8),
                    pal::with_alpha(sk.trim, 0.5),
                );
            }
            let mut x = l + 8.0;
            while x < rr - 6.0 {
                m.rect(
                    Rect::new(x, t + 2.0, 0.8, b - t - 3.0),
                    pal::with_alpha(sk.accent, 0.4),
                );
                x += 10.0;
            }
        }
        _ => {
            m.rect(
                Rect::new(l + 6.0, t + 5.0, r.w - 12.0, 0.8),
                pal::with_alpha(pal::WHITE, 0.5),
            );
        }
    }
}

fn conveyor_trim(m: &mut Mesh, r: Rect, skin_id: &str, sk: &SkinColors, dir: f32, time: f32) {
    let d = if dir < 0.0 { -1.0 } else { 1.0 };
    let cy = r.y + 5.0;
    if skin_id == "endfield_industrial" {
        let led = pal::with_alpha(sk.accent, 0.7 + 0.3 * (time * 6.0).sin());
        m.rect(Rect::new(r.x + 6.0, r.y + r.h - 6.5, r.w - 12.0, 1.6), led);
    }
    let chevron = if luminance(sk.moving) > 0.72 {
        pal::INK
    } else {
        pal::WHITE
    };
    let shift = (time * 10.0 * d).rem_euclid(8.0) - 4.0;
    for i in -1..=1 {
        let x = r.x + r.w / 2.0 + i as f32 * 14.0 + shift * 0.5;
        let pts = [
            v2(x - d * 2.5, cy - 3.0),
            v2(x + d * 1.5, cy),
            v2(x - d * 2.5, cy + 3.0),
        ];
        m.stroke(&pts, 1.6, chevron, false);
    }
    if skin_id == "blue_envelope_stack" {
        m.disc(v2(r.x + 6.0, cy), 1.8, sk.accent);
    }
}

/// Lift trim: a row of chevrons pointing the way the pad travels, nudging along it.
fn lift_trim(m: &mut Mesh, r: Rect, sk: &SkinColors, up: bool, time: f32) {
    let chevron = if luminance(sk.moving) > 0.72 {
        pal::INK
    } else {
        pal::WHITE
    };
    let d = if up { -1.0 } else { 1.0 };
    let nudge = (time * 6.0).rem_euclid(1.0) * 1.5 * d;
    let cy = r.y + 5.0 + nudge;
    for i in -2..=2 {
        let x = r.x + r.w / 2.0 + i as f32 * 11.0;
        let pts = [
            v2(x - 3.5, cy - d * 1.5),
            v2(x, cy + d * 1.5),
            v2(x + 3.5, cy - d * 1.5),
        ];
        m.stroke(&pts, 1.6, chevron, false);
    }
}

/// Pale cyan-blue the intact pane's body is tinted toward; kept close enough to the skin's
/// own pad that the decoy passes for a solid platform at a glance.
const GLASS_PALE: Color = rgb(0xE0F2FE);
/// Shatter shard tint, independent of the skin so falling glass reads the same everywhere.
const GLASS: Color = rgb(0x7DD3FC);

/// Copium Glass decoy: reads as a normal pad intact (`glass_pane`), then breaks into
/// translucent glass shards.
fn copium(m: &mut Mesh, r: Rect, sk: &SkinColors, shatter: f32) {
    if shatter <= 0.0 {
        glass_pane(m, r, sk, 1.0);
        glass_fracture(m, r, 1.0);
        return;
    }
    let s = shatter.clamp(0.0, 1.0);
    let a = 1.0 - s * s;
    let center = v2(r.x + r.w / 2.0, r.y + r.h / 2.0);
    let scale = v2(r.w / PLATFORM_W, r.h / PLATFORM_H);
    let fill = pal::with_alpha(skin_tint(sk), 0.42 * a);
    let edge = pal::with_alpha(pal::WHITE, 0.9 * a);
    // The pane cracks into angular glass triangles along the fissure. Each spins about its
    // own centroid while drifting apart and falling, catching the light on its bright edge.
    for (i, piece) in SHARDS.iter().enumerate() {
        let mut tri = [Vec2::ZERO; 3];
        for (p, &(x, y)) in tri.iter_mut().zip(piece.iter()) {
            *p = center + v2(x * scale.x, y * scale.y);
        }
        let mid = (tri[0] + tri[1] + tri[2]) / 3.0;
        for p in &mut tri {
            *p = mid + (*p - mid) * 0.85;
        }
        let dir = if mid.x < center.x { -1.0 } else { 1.0 };
        let phase = i as f32;
        let drift = v2(
            dir * (10.0 * s + 16.0 * s * s) + phase.sin() * 5.0 * s,
            -8.0 * s + 170.0 * s * s,
        );
        let spin = dir * (s * 70.0 + phase * 11.0 * s);
        let sparkle = (s * 6.0 + phase * 1.9).sin().max(0.0);
        shard(m, tri, mid, (fill, edge, sparkle), drift, spin);
    }
}

/// Glass pane broken into seven lopsided triangles (design space, pad center at the origin).
const SHARDS: [[(f32, f32); 3]; 7] = [
    [(-36.0, -7.0), (-18.0, -7.0), (-27.0, 1.5)],
    [(-18.0, -7.0), (-2.0, -7.0), (-10.0, 2.5)],
    [(-2.0, -7.0), (14.0, -7.0), (6.0, 0.5)],
    [(14.0, -7.0), (36.0, -7.0), (24.0, 3.0)],
    [(-32.0, 7.0), (-8.0, 7.0), (-16.0, -1.0)],
    [(-8.0, 7.0), (18.0, 7.0), (4.0, 0.0)],
    [(18.0, 7.0), (36.0, 7.0), (23.0, -2.0)],
];

/// One glass triangle (absolute screen coords): translucent fill, one lighter facet, a
/// bright catching edge and an occasional glint, spun about `pivot` and offset by `drift`.
fn shard(
    m: &mut Mesh,
    tri: [Vec2; 3],
    pivot: Vec2,
    (fill, edge, sparkle): (Color, Color, f32),
    drift: Vec2,
    spin_deg: f32,
) {
    let mut mesh = Mesh::new();
    mesh.tri(tri[0], tri[1], tri[2], fill);
    mesh.tri(tri[0], tri[1], pivot, pal::lerp(fill, pal::WHITE, 0.35));
    mesh.stroke(&tri, 1.0, edge, true);
    if sparkle > 0.0 {
        mesh.disc(
            tri[2] + (pivot - tri[2]) * 0.35,
            1.7,
            pal::with_alpha(pal::WHITE, sparkle),
        );
    }
    mesh.transform(
        &Affine::translate(drift.x, drift.y).then(&Affine::rotate_about(spin_deg, pivot)),
    );
    m.verts.extend(mesh.verts);
}

fn skin_tint(sk: &SkinColors) -> Color {
    // The skin's breakable color nudges the glass hue without making it opaque.
    pal::lerp(GLASS, sk.breakable, 0.18)
}

/// Intact glass pane. It must pass for a solid landable pad at a glance (it is bait): same
/// footprint and ink outline as a normal pad, body tinted only partway toward icy pale.
fn glass_pane(m: &mut Mesh, r: Rect, sk: &SkinColors, a: f32) {
    let body = pal::with_alpha(pal::lerp(sk.normal, GLASS_PALE, 0.36), 0.72 * a);
    let lip = pal::with_alpha(pal::lerp(sk.normal_lip, GLASS_PALE, 0.30), 0.8 * a);
    let edge = pal::with_alpha(sk.normal_edge, a);
    if sk.neon {
        let g = Rect::new(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0);
        m.poly(&rounded_rect_pts(g, 8.0), pal::with_alpha(edge, 0.2 * a));
    }
    let outer = Rect::new(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0);
    m.poly(&rounded_rect_pts(outer, 6.0), edge);
    m.poly(&rounded_rect_pts(r, 4.0), lip);
    m.poly(
        &rounded_rect_pts(Rect::new(r.x, r.y, r.w, r.h - 4.0), 4.0),
        body,
    );
    m.rect(
        Rect::new(r.x + 4.0, r.y + 1.5, r.w - 8.0, 1.5),
        pal::with_alpha(pal::WHITE, 0.35 * a),
    );
    let streak = |m: &mut Mesh, x0: f32, w: f32, alpha: f32| {
        let top = r.y + 1.0;
        let bot = r.y + r.h - 2.0;
        let pts = [
            v2(r.x + x0, bot),
            v2(r.x + x0 + w, bot),
            v2(r.x + x0 + w + 8.0, top),
            v2(r.x + x0 + 8.0, top),
        ];
        m.poly(&pts, pal::with_alpha(pal::WHITE, alpha * a));
    };
    streak(m, r.w * 0.20, 3.0, 0.45);
    streak(m, r.w * 0.30, 1.2, 0.35);
    let g = v2(r.x + r.w * 0.80, r.y + r.h * 0.38);
    m.fan(
        &star_pts(g, 2.6, 0.9, 4, 0.0),
        pal::with_alpha(pal::WHITE, 0.75 * a),
    );
}

/// Thin light hairline crack, the one-time-pad tell without a deep fissure.
fn glass_fracture(m: &mut Mesh, r: Rect, a: f32) {
    let pts: Vec<Vec2> = FISSURE[..4].iter().map(|&p| design_pt(r, p)).collect();
    let shadow: Vec<Vec2> = pts[1..].iter().map(|p| *p + v2(0.8, 0.5)).collect();
    m.stroke(&shadow, 0.8, pal::with_alpha(pal::INK, 0.18 * a), false);
    m.stroke(&pts[1..], 0.9, pal::with_alpha(pal::WHITE, 0.9 * a), false);
}

/// How cracked a pad is drawn. Only one-time pads (they break or vanish after use) get a
/// fissure, so reusable pads stay clean and the difference reads at a glance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Crack {
    None,
    /// Thin partial crack: a Ghost Ping with more than one bounce left.
    Hairline,
    /// Full fissure with branches, chipped edges and split notches.
    Deep,
}

fn crack_of(look: PlatformLook) -> Crack {
    match look {
        PlatformLook::CopiumGlass { .. } => Crack::Deep,
        PlatformLook::GhostPing { bounces_left, .. } if bounces_left > 1 => Crack::Hairline,
        PlatformLook::GhostPing { .. } => Crack::Deep,
        _ => Crack::None,
    }
}

// Crack geometry in design space: a 72x14 pad with its top-left at (0, 0). The main
// fissure runs top to bottom (y strictly increasing) and is also the line the Copium Glass
// splits along when it breaks.
const FISSURE: [(f32, f32); 5] = [
    (31.0, -1.5),
    (28.0, 3.0),
    (34.0, 6.5),
    (29.5, 10.0),
    (33.0, 15.5),
];
const BRANCH_L: [(f32, f32); 4] = [(28.0, 3.0), (22.0, 5.5), (17.0, 3.5), (11.5, 6.0)];
const BRANCH_R: [(f32, f32); 4] = [(34.0, 6.5), (41.0, 8.0), (46.5, 4.5), (53.0, 7.0)];
const TWIG: [(f32, f32); 2] = [(46.5, 4.5), (49.5, 0.5)];
/// Split notches where the fissure meets the top and bottom edges.
const WEDGES: [[(f32, f32); 3]; 2] = [
    [(26.0, -1.5), (35.0, -1.5), (28.0, 3.0)],
    [(27.0, 15.5), (36.0, 15.5), (29.5, 10.0)],
];
/// Small chips bitten out of the edges.
const CHIPS: [[(f32, f32); 3]; 3] = [
    [(8.0, -1.5), (14.5, -1.5), (11.0, 2.6)],
    [(56.5, -1.5), (63.0, -1.5), (60.0, 2.8)],
    [(45.5, 15.5), (52.5, 15.5), (49.0, 11.5)],
];

fn design_pt(r: Rect, (x, y): (f32, f32)) -> Vec2 {
    v2(r.x + x * r.w / PLATFORM_W, r.y + y * r.h / PLATFORM_H)
}

/// Fissure, branch cracks and edge chips on top of an already drawn pad.
fn fissure(m: &mut Mesh, r: Rect, crack: Crack, body: Color, edge: Color, sk: &SkinColors, a: f32) {
    let pts = |src: &[(f32, f32)]| -> Vec<Vec2> { src.iter().map(|&p| design_pt(r, p)).collect() };
    let core = pal::fade(sk.crack, a);
    match crack {
        Crack::None => {}
        Crack::Hairline => {
            let main = pts(&FISSURE[..3]);
            let stub = pts(&BRANCH_L[..2]);
            if sk.neon {
                let glow = pal::fade(edge, a);
                m.stroke(&main, 2.8, glow, false);
                m.stroke(&stub, 2.2, glow, false);
                m.stroke(&main, 1.0, core, false);
                m.stroke(&stub, 0.7, core, false);
            } else {
                m.stroke(&main, 1.5, core, false);
                m.stroke(&stub, 1.1, core, false);
            }
            m.poly(&pts(&[(28.5, -1.5), (34.0, -1.5), (28.8, 2.0)]), core);
        }
        Crack::Deep => {
            let main = pts(&FISSURE);
            let branches = [pts(&BRANCH_L), pts(&BRANCH_R), pts(&TWIG)];
            if sk.neon {
                let glow = pal::fade(edge, a);
                m.stroke(&main, 4.2, glow, false);
                for b in &branches {
                    m.stroke(b, 3.0, glow, false);
                }
                m.stroke(&main, 1.8, core, false);
                for b in &branches {
                    m.stroke(b, 1.1, core, false);
                }
            } else {
                let glint = pal::fade(pal::lerp(body, pal::WHITE, 0.6), a);
                let off = v2(0.8, 1.0);
                let shifted = |v: &[Vec2]| -> Vec<Vec2> { v.iter().map(|p| *p + off).collect() };
                m.stroke(&shifted(&main), 1.6, glint, false);
                for b in &branches {
                    m.stroke(&shifted(b), 1.1, glint, false);
                }
                m.stroke(&main, 2.6, core, false);
                for b in &branches {
                    m.stroke(b, 1.6, core, false);
                }
            }
            for w in WEDGES.iter().chain(CHIPS.iter()) {
                m.poly(&pts(w), core);
            }
        }
    }
}

fn ghost(
    m: &mut Mesh,
    r: Rect,
    sk: &SkinColors,
    crack: Crack,
    bounces: u8,
    vanish: f32,
    time: f32,
) {
    let v = vanish.clamp(0.0, 1.0);
    let flash = (v * 3.0).min(1.0);
    let alpha = (0.88 + 0.08 * (time * 5.0).sin()) * (1.0 - v);
    let col = |c: Color| pal::fade(pal::lerp(c, pal::WHITE, flash), alpha);
    let grow = v * 6.0;
    let r = Rect::new(
        r.x - grow,
        r.y - grow * 0.2,
        r.w + grow * 2.0,
        r.h + grow * 0.4,
    );
    pad(
        m,
        r,
        col(sk.ghost),
        col(sk.ghost_lip),
        pal::fade(sk.ghost_edge, alpha),
        sk.neon,
    );
    let dash = col(pal::shade(sk.ghost, 0.6));
    let y = r.y + 4.5;
    let mut x = r.x + 7.0;
    let gap = design_pt(r, (24.0, 0.0)).x..design_pt(r, (38.0, 0.0)).x;
    while x + 5.0 < r.x + r.w - 6.0 {
        let in_gap = gap.contains(&x) || gap.contains(&(x + 5.0));
        if crack == Crack::None || !in_gap {
            m.rect(Rect::new(x, y, 5.0, 1.6), dash);
        }
        x += 9.0;
    }
    fissure(m, r, crack, col(sk.ghost), sk.ghost_edge, sk, alpha);
    if bounces > 1 {
        for i in 0..bounces.min(3) {
            m.disc(
                v2(r.x + r.w - 6.0 - i as f32 * 5.0, r.y + r.h - 6.5),
                1.5,
                col(pal::WHITE),
            );
        }
    }
}

fn zipline(m: &mut Mesh, center: Vec2, width: f32, time: f32) {
    let r = Rect::new(
        center.x - width / 2.0,
        center.y - ZIPLINE_H / 2.0,
        width,
        ZIPLINE_H,
    );
    pad(m, r, pal::GOLD, rgb(0xCA8A04), pal::INK, false);
    let (t, b) = (r.y + 0.5, r.y + r.h - 4.5);
    for f in [0.22, 0.5, 0.78] {
        let x = r.x + r.w * f;
        m.poly(
            &[v2(x - 6.0, b), v2(x - 1.5, b), v2(x + 4.5, t), v2(x, t)],
            rgb(0x1E1B2E),
        );
    }
    let blink = 0.55 + 0.45 * (time * 5.0).sin();
    let lc = v2(center.x, r.y - 1.5);
    m.disc(lc, 6.0, pal::with_alpha(pal::CYAN, 0.25 * blink));
    m.disc(lc, 2.8, pal::INK);
    m.disc(lc, 1.9, pal::lerp(rgb(0x0E7490), pal::CYAN, blink));
}

fn outlined(m: &mut Mesh, pts: &[Vec2], fill: Color) {
    m.stroke(pts, 4.0, pal::INK, true);
    m.poly(pts, fill);
}

fn hop_boo(m: &mut Mesh, base: Vec2, stretch: f32, time: f32) {
    let charcoal = rgb(0x2D2A3E);
    let lift = stretch.max(0.0) * 12.0;
    let sy = if stretch < 0.0 {
        1.0 + stretch * 0.35
    } else {
        1.0 + stretch * 0.25
    };
    let sx = 1.0 / sy.sqrt();
    let mut s = Mesh::new();
    if lift > 0.5 {
        let n = 5u32;
        let mut coil = vec![v2(0.0, 0.0)];
        for i in 1..n {
            let x = if i.is_multiple_of(2) { -4.0 } else { 4.0 };
            coil.push(v2(x, -lift * i as f32 / n as f32));
        }
        coil.push(v2(0.0, -lift));
        s.stroke(&coil, 1.6, pal::INK, false);
    }
    let wiggle = (time * 3.0).sin() * 0.8;
    let y0 = -lift;
    for side in [-1.0f32, 1.0] {
        let ear = [
            v2(side * 3.0, y0 - 11.0),
            v2(side * 7.5, y0 - 11.0),
            v2(side * (9.0 + wiggle), y0 - 23.5),
            v2(side * (5.0 + wiggle), y0 - 25.0),
        ];
        outlined(&mut s, &ear, charcoal);
        let inner = [
            v2(side * 4.6, y0 - 12.0),
            v2(side * 6.4, y0 - 12.0),
            v2(side * (7.4 + wiggle), y0 - 21.5),
            v2(side * (5.6 + wiggle), y0 - 22.5),
        ];
        s.poly(&inner, rgb(0x5B5675));
    }
    let pod = rounded_rect_pts(Rect::new(-10.0, y0 - 14.0, 20.0, 14.0), 6.0);
    outlined(&mut s, &pod, charcoal);
    s.rect(
        Rect::new(-6.0, y0 - 12.5, 12.0, 1.4),
        pal::with_alpha(pal::WHITE, 0.3),
    );
    for side in [-1.0f32, 1.0] {
        let e = v2(side * 4.0, y0 - 8.0);
        s.disc(e, 3.2, pal::with_alpha(pal::LIME, 0.3));
        s.disc(e, 1.9, pal::LIME);
    }
    s.transform(&Affine::translate(base.x, base.y).then(&Affine::scale(sx, sy)));
    m.verts.extend(s.verts);
}

/// Every look in a fixed order (handy for previews and the gallery).
pub fn sample_looks(time: f32) -> [PlatformLook; 8] {
    [
        PlatformLook::SketchPad,
        PlatformLook::Conveyor { dir: 1.0 },
        PlatformLook::CopiumGlass { shatter: 0.0 },
        PlatformLook::CopiumGlass {
            shatter: (time * 0.5).fract(),
        },
        PlatformLook::GhostPing {
            bounces_left: 2,
            vanish: 0.0,
        },
        PlatformLook::GhostPing {
            bounces_left: 1,
            vanish: 0.0,
        },
        PlatformLook::Zipline,
        PlatformLook::HopBoo {
            stretch: (time * 3.0).sin().max(-0.6),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_time_pads_are_cracked() {
        let ghost = |bounces_left| PlatformLook::GhostPing {
            bounces_left,
            vanish: 0.0,
        };
        assert_eq!(
            crack_of(PlatformLook::CopiumGlass { shatter: 0.0 }),
            Crack::Deep
        );
        assert_eq!(crack_of(ghost(1)), Crack::Deep);
        assert_eq!(crack_of(ghost(2)), Crack::Hairline);
        for look in [
            PlatformLook::SketchPad,
            PlatformLook::Conveyor { dir: 1.0 },
            PlatformLook::Lift { up: true },
            PlatformLook::Zipline,
            PlatformLook::HopBoo { stretch: 0.0 },
        ] {
            assert_eq!(crack_of(look), Crack::None);
        }
    }
}
