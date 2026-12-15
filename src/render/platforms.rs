//! Platforms (DESIGN §2.3) with skin re-colors (§3.5).

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::cosmetics::{SkinColors, skin_colors};
use super::palette::{self as pal, rgb};
use super::shapes::{Affine, Mesh, rounded_rect_pts, star_pts, v2};

pub const PLATFORM_W: f32 = 72.0;
pub const PLATFORM_H: f32 = 14.0;
pub const ZIPLINE_H: f32 = 16.0;

/// Visual state of one platform. `draw_platform` centers it on `center`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlatformLook {
    /// Solid unlimited bounces.
    SketchPad,
    /// Moving pad; `dir` is the current horizontal direction (-1/1) for the chevrons.
    Conveyor { dir: f32 },
    /// Breakable decoy; `shatter` 0 = intact, 0..1 = shards falling/fading after touch.
    CopiumGlass { shatter: f32 },
    /// One-shot pad; `bounces_left` (1, or 2 for Shore-Echo) shows as pips,
    /// `vanish` 0..1 flashes white and fades (0.20 s in-game).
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
        PlatformLook::CopiumGlass { shatter } => copium(&mut m, r, skin_id, &sk, shatter),
        PlatformLook::GhostPing {
            bounces_left,
            vanish,
        } => ghost(&mut m, r, &sk, bounces_left, vanish, time),
        PlatformLook::Zipline => zipline(&mut m, center, width, time),
        PlatformLook::HopBoo { stretch } => hop_boo(&mut m, center, stretch, time),
    }
    m.draw();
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

fn copium(m: &mut Mesh, r: Rect, skin_id: &str, sk: &SkinColors, shatter: f32) {
    let crack = if skin_id == "hollow_crt_neon" {
        sk.breakable_edge
    } else {
        pal::with_alpha(pal::INK, 0.75)
    };
    if shatter <= 0.0 {
        pad(
            m,
            r,
            sk.breakable,
            sk.breakable_lip,
            sk.breakable_edge,
            sk.neon,
        );
        let (l, t, rr, b) = (r.x, r.y, r.x + r.w, r.y + r.h - 1.0);
        m.stroke(
            &[
                v2(l + 18.0, t + 0.5),
                v2(l + 23.0, t + 6.0),
                v2(l + 21.0, t + 8.0),
                v2(l + 27.0, b),
            ],
            1.2,
            crack,
            false,
        );
        m.stroke(
            &[
                v2(rr - 28.0, t + 0.5),
                v2(rr - 22.0, t + 5.0),
                v2(rr - 17.0, b),
            ],
            1.2,
            crack,
            false,
        );
        return;
    }
    let s = shatter.clamp(0.0, 1.0);
    let a = 1.0 - s;
    let qw = r.w / 4.0;
    for i in 0..4 {
        let k = i as f32 - 1.5;
        let mut shard = Mesh::new();
        let local = Rect::new(-qw / 2.0 + 1.0, -r.h / 2.0, qw - 2.0, r.h);
        pad(
            &mut shard,
            local,
            pal::fade(sk.breakable, a),
            pal::fade(sk.breakable_lip, a),
            pal::fade(sk.breakable_edge, a),
            false,
        );
        let cx = r.x + qw * (i as f32 + 0.5) + k * s * 16.0;
        let cy = r.y + r.h / 2.0 + s * s * 70.0 + (i % 2) as f32 * s * 10.0;
        shard.transform(
            &Affine::translate(cx, cy).then(&Affine::rotate_about(k * s * 70.0, Vec2::ZERO)),
        );
        m.verts.extend(shard.verts);
    }
}

fn ghost(m: &mut Mesh, r: Rect, sk: &SkinColors, bounces: u8, vanish: f32, time: f32) {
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
    while x + 5.0 < r.x + r.w - 6.0 {
        m.rect(Rect::new(x, y, 5.0, 1.6), dash);
        x += 9.0;
    }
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
pub fn sample_looks(time: f32) -> [PlatformLook; 7] {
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
        PlatformLook::Zipline,
        PlatformLook::HopBoo {
            stretch: (time * 3.0).sin().max(-0.6),
        },
    ]
}
