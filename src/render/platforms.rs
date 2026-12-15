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
        PlatformLook::CopiumGlass { shatter } => copium(&mut m, r, &sk, shatter),
        PlatformLook::GhostPing {
            bounces_left,
            vanish,
        } => ghost(&mut m, r, &sk, crack_of(look), bounces_left, vanish, time),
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

fn copium(m: &mut Mesh, r: Rect, sk: &SkinColors, shatter: f32) {
    if shatter <= 0.0 {
        pad(
            m,
            r,
            sk.breakable,
            sk.breakable_lip,
            sk.breakable_edge,
            sk.neon,
        );
        fissure(m, r, Crack::Deep, sk.breakable, sk.breakable_edge, sk, 1.0);
        return;
    }
    let s = shatter.clamp(0.0, 1.0);
    let a = 1.0 - s * s;
    let col = |c: Color| pal::fade(c, a);
    let center = v2(r.x + r.w / 2.0, r.y + r.h / 2.0);
    let scale = v2(r.w / PLATFORM_W, r.h / PLATFORM_H);
    for side in [-1.0f32, 1.0] {
        let mut half = Mesh::new();
        split_half(
            &mut half,
            side,
            scale,
            [
                col(sk.breakable_edge),
                col(sk.breakable_lip),
                col(sk.breakable),
                col(pal::lerp(sk.breakable, pal::WHITE, 0.35)),
            ],
        );
        let branch: &[(f32, f32)] = if side < 0.0 { &BRANCH_L } else { &BRANCH_R };
        let pts: Vec<Vec2> = branch.iter().map(|&p| design_local(p, scale)).collect();
        half.stroke(&pts, 1.3, col(sk.crack), false);
        let pivot = v2(side * 18.0 * scale.x, 0.0);
        let dx = side * (1.5 + s * 18.0);
        let dy = s * 4.0 + s * s * 80.0;
        half.transform(
            &Affine::translate(center.x + dx, center.y + dy)
                .then(&Affine::rotate_about(-side * s * 40.0, pivot)),
        );
        m.verts.extend(half.verts);
    }
    for (i, &(fx, fy)) in FISSURE[1..4].iter().enumerate() {
        let k = i as f32 - 1.0;
        let p = design_local((fx, fy), scale) + center;
        let c = p + v2(k * 22.0 * s, -26.0 * s + 150.0 * s * s);
        let sz = 2.6 - 0.4 * i as f32;
        let mut chip = Mesh::new();
        chip.tri(
            v2(-sz, sz),
            v2(sz, sz * 0.6),
            v2(0.0, -sz),
            col(sk.breakable),
        );
        chip.stroke(
            &[v2(-sz, sz), v2(sz, sz * 0.6), v2(0.0, -sz)],
            0.8,
            col(sk.breakable_edge),
            true,
        );
        chip.transform(
            &Affine::translate(c.x, c.y)
                .then(&Affine::rotate_about(k * 300.0 * s + 40.0 * s, Vec2::ZERO)),
        );
        m.verts.extend(chip.verts);
    }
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

/// Design point relative to the pad center, scaled to the pad size.
fn design_local((x, y): (f32, f32), scale: Vec2) -> Vec2 {
    v2(
        (x - PLATFORM_W / 2.0) * scale.x,
        (y - PLATFORM_H / 2.0) * scale.y,
    )
}

fn fissure_x(y: f32) -> f32 {
    let first = FISSURE[0];
    if y <= first.1 {
        return first.0;
    }
    for w in FISSURE.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if y <= y1 {
            return x0 + (x1 - x0) * (y - y0) / (y1 - y0);
        }
    }
    FISSURE[FISSURE.len() - 1].0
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

/// One half of a pad split along `FISSURE`, in coordinates relative to the pad center.
/// `side` -1 = left half, 1 = right half. `colors` = [edge, lip, body, highlight].
fn split_half(m: &mut Mesh, side: f32, scale: Vec2, colors: [Color; 4]) {
    let [edge, lip, body, hl] = colors;
    let outer = if side < 0.0 { 0.0 } else { PLATFORM_W };
    // (y0, y1, outer inset, gap from the fissure, color)
    let layers = [
        (-2.0, PLATFORM_H + 2.0, -2.0, 0.0, edge),
        (0.0, PLATFORM_H, 0.0, 1.2, lip),
        (0.0, PLATFORM_H - 4.0, 0.0, 1.2, body),
        (1.5, 3.0, 4.0, 2.5, hl),
    ];
    for (y0, y1, inset, gap, color) in layers {
        let ox = outer - side * inset;
        let mut ys = vec![y0];
        ys.extend(FISSURE.iter().map(|p| p.1).filter(|&y| y > y0 && y < y1));
        ys.push(y1);
        for w in ys.windows(2) {
            let (ya, yb) = (w[0], w[1]);
            let xa = fissure_x(ya) - side * gap;
            let xb = fissure_x(yb) - side * gap;
            m.quad(
                design_local((ox, ya), scale),
                design_local((xa, ya), scale),
                design_local((xb, yb), scale),
                design_local((ox, yb), scale),
                color,
            );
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
            PlatformLook::Zipline,
            PlatformLook::HopBoo { stretch: 0.0 },
        ] {
            assert_eq!(crack_of(look), Crack::None);
        }
    }
}
