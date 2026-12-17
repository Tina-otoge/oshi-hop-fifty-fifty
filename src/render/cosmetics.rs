//! Jump trails and platform skin palettes (DESIGN §3.5).

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::palette::{self as pal, rgb};
use super::shapes::{Affine, Mesh, arc_pts, ellipse_pts, star_pts, v2};

pub const TRAIL_IDS: [&str; 31] = [
    "ink_dust",
    "sakura_petals",
    "blue_envelope_tears",
    "gacha_gold_sparks",
    "rgb_gamer_trail",
    "rainbow_trail",
    "ember_flicks",
    "frost_flakes",
    "bubble_pop",
    "pixel_confetti",
    "crescent_moons",
    "leaf_drift",
    "static_bolts",
    "paw_prints",
    "scribble_hearts",
    "line",
    "comet_tail",
    "oscilloscope",
    "constellation",
    "double_helix",
    "calligraphy",
    "slime_trail",
    "measuring_tape",
    "neon_tube",
    "phone_cord",
    "breadcrumbs",
    "fireworks",
    "sheet_music",
    "glitch_blocks",
    "contrail",
    "capsule_rain",
];

/// One recorded trail sample, in world space.
#[derive(Clone, Copy, Debug, Default)]
pub struct TrailPoint {
    pub pos: Vec2,
    /// Seconds since it was recorded.
    pub age: f32,
    pub life: f32,
    pub seed: u32,
    /// Path length travelled up to this point. Measured from the run's first point so
    /// marks placed by distance stay put while the oldest points expire.
    pub dist: f32,
}

impl TrailPoint {
    pub fn age01(&self) -> f32 {
        (self.age / self.life).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailStyle {
    /// Independent particles (`draw_trail_particle`).
    Bits,
    /// One ribbon through every live point (`trail_paths::draw`).
    Path,
}

#[derive(Clone, Copy, Debug)]
pub struct TrailSpec {
    /// Seconds a point stays alive.
    pub life: f32,
    /// Seconds between recorded points.
    pub interval: f32,
    pub style: TrailStyle,
    /// Record while falling too, not only while rising fast.
    pub always: bool,
}

pub fn trail_spec(trail_id: &str) -> TrailSpec {
    let bits = |life, interval| TrailSpec {
        life,
        interval,
        style: TrailStyle::Bits,
        always: false,
    };
    let path = |life, interval| TrailSpec {
        life,
        interval,
        style: TrailStyle::Path,
        always: true,
    };
    match trail_id {
        "sakura_petals" => bits(0.9, 0.06),
        "gacha_gold_sparks" => bits(0.6, 0.045),
        "ember_flicks" => bits(0.5, 0.04),
        "frost_flakes" => bits(0.8, 0.05),
        "bubble_pop" => bits(1.0, 0.07),
        "leaf_drift" => bits(1.1, 0.07),
        "static_bolts" => bits(0.25, 0.03),
        "paw_prints" => bits(2.2, 0.14),
        "line" => path(10.0, 1.0 / 30.0),
        "comet_tail" => TrailSpec {
            always: false,
            ..path(0.6, 1.0 / 60.0)
        },
        "oscilloscope" => path(2.5, 1.0 / 60.0),
        "constellation" => path(8.0, 1.0 / 30.0),
        "double_helix" => path(1.4, 1.0 / 60.0),
        "calligraphy" => path(3.0, 1.0 / 60.0),
        "slime_trail" => path(5.0, 1.0 / 30.0),
        "measuring_tape" => path(6.0, 1.0 / 30.0),
        "neon_tube" => path(1.8, 1.0 / 60.0),
        "phone_cord" => path(3.0, 1.0 / 60.0),
        "breadcrumbs" => TrailSpec {
            always: true,
            ..bits(20.0, 0.18)
        },
        "fireworks" => bits(1.3, 0.22),
        "sheet_music" => bits(1.6, 0.12),
        "glitch_blocks" => bits(0.2, 0.025),
        "contrail" => bits(3.5, 0.05),
        "capsule_rain" => bits(1.0, 0.07),
        _ => bits(0.40, 0.045),
    }
}

const RAINBOW: [u32; 6] = [0xEF4444, 0xF97316, 0xFACC15, 0x22C55E, 0x38BDF8, 0xA855F7];

pub(super) fn hash01(seed: u32, k: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Draw one trail particle. `pos` is where it spawned, `age01` its life fraction (0..1,
/// seconds in `trail_spec`), `seed` a per-particle random value. Drift/sway is derived from age.
/// Unknown trail ids draw Ink Dust.
pub fn draw_trail_particle(trail_id: &str, pos: Vec2, age01: f32, seed: u32) {
    let age = age01.clamp(0.0, 1.0);
    let life = 1.0 - age;
    let mut m = Mesh::new();
    let spin = hash01(seed, 1) * 360.0;
    let side = if seed.is_multiple_of(2) { 1.0 } else { -1.0 };
    let xf;
    match trail_id {
        "sakura_petals" => {
            let sway = (age * 6.0 + hash01(seed, 2) * 6.0).sin() * 6.0 * side;
            xf = Affine::translate(pos.x + sway + side * age * 8.0, pos.y + age * 10.0)
                .then(&Affine::rotate_about(spin + age * 160.0 * side, Vec2::ZERO));
            let c = pal::with_alpha(rgb(0xF9A8D4), life);
            m.poly(
                &[v2(-3.0, 0.0), v2(0.0, -2.0), v2(3.0, 0.0), v2(0.0, 2.0)],
                c,
            );
            m.poly(
                &[v2(-1.0, 0.0), v2(0.0, -0.8), v2(1.2, 0.0), v2(0.0, 0.8)],
                pal::with_alpha(pal::WHITE, life * 0.6),
            );
        }
        "blue_envelope_tears" => {
            let flutter = (age * 14.0 + spin).sin() * 22.0;
            xf = Affine::translate(pos.x + side * age * 5.0, pos.y + age * 22.0)
                .then(&Affine::rotate_about(flutter, Vec2::ZERO));
            m.rect(
                Rect::new(-5.2, -3.7, 10.4, 7.4),
                pal::with_alpha(pal::INK, life * 0.8),
            );
            m.rect(
                Rect::new(-4.5, -3.0, 9.0, 6.0),
                pal::with_alpha(pal::WHITE, life),
            );
            m.tri(
                v2(-4.5, -3.0),
                v2(4.5, -3.0),
                v2(0.0, 0.6),
                pal::with_alpha(pal::SKY, life),
            );
        }
        "gacha_gold_sparks" => {
            xf = Affine::translate(pos.x, pos.y + age * 6.0)
                .then(&Affine::rotate_about(spin + age * 300.0, Vec2::ZERO));
            let base = if seed.is_multiple_of(2) {
                pal::GOLD
            } else {
                pal::GOLD_LIGHT
            };
            let r = 4.0 * (0.6 + 0.4 * life);
            m.fan(
                &star_pts(Vec2::ZERO, r, r * 0.38, 4, 0.0),
                pal::with_alpha(base, life),
            );
        }
        "rgb_gamer_trail" => {
            const CYCLE: [u32; 5] = [0xEF4444, 0xF59E0B, 0x22C55E, 0x38BDF8, 0xA855F7];
            let idx = (seed as usize + (age * 5.0) as usize) % CYCLE.len();
            xf = Affine::translate(pos.x, pos.y);
            let c = pal::with_alpha(rgb(CYCLE[idx]), life);
            let s = 3.0 * (0.7 + 0.3 * life);
            m.rect(Rect::new(-s, -s, 2.0 * s, 2.0 * s), c);
        }
        // nod: Mario Kart 64 (Rainbow Road's banded track)
        "rainbow_trail" => {
            xf = Affine::translate(pos.x, pos.y + age * 8.0);
            let (w, h) = (7.0, 1.6);
            for (i, c) in RAINBOW.iter().enumerate() {
                m.rect(
                    Rect::new(-w, -h * 3.0 + i as f32 * h, 2.0 * w, h),
                    pal::with_alpha(rgb(*c), life),
                );
            }
            let twinkle = (age * 18.0 + spin).sin().max(0.0) * life;
            if twinkle > 0.0 {
                m.fan(
                    &star_pts(v2(w + 2.0, -h * 3.0), 3.0, 1.0, 4, 0.0),
                    pal::with_alpha(pal::WHITE, twinkle),
                );
            }
        }
        "ember_flicks" => {
            let sway = (age * 9.0 + spin).sin() * 3.0;
            xf = Affine::translate(pos.x + sway, pos.y - age * 14.0);
            let r = 3.4 * (0.4 + 0.6 * life);
            let drop = [v2(0.0, -r * 1.7), v2(r, 0.0), v2(0.0, r), v2(-r, 0.0)];
            m.poly(&drop, pal::with_alpha(rgb(0xEA580C), life));
            let r2 = r * 0.55;
            m.poly(
                &[v2(0.0, -r2 * 1.5), v2(r2, 0.0), v2(0.0, r2), v2(-r2, 0.0)],
                pal::with_alpha(rgb(0xFDE047), life),
            );
        }
        "frost_flakes" => {
            xf = Affine::translate(pos.x + side * age * 5.0, pos.y + age * 14.0)
                .then(&Affine::rotate_about(spin + age * 120.0 * side, Vec2::ZERO));
            let c = pal::with_alpha(rgb(0xBAE6FD), life);
            let r = 4.4;
            for i in 0..3 {
                let a = (i as f32 * 60.0).to_radians();
                let d = v2(a.cos() * r, a.sin() * r);
                m.stroke(&[-d, d], 1.1, c, false);
            }
            m.disc(Vec2::ZERO, 1.2, pal::with_alpha(pal::WHITE, life));
        }
        "bubble_pop" => {
            let wobble = (age * 8.0 + spin).sin() * 3.0;
            xf = Affine::translate(pos.x + wobble, pos.y - age * 16.0);
            let r = 2.6 + 2.2 * age;
            m.poly(
                &ellipse_pts(Vec2::ZERO, r, r, 0.0, 14),
                pal::with_alpha(rgb(0x7DD3FC), 0.35 * life),
            );
            m.stroke(
                &ellipse_pts(Vec2::ZERO, r, r, 0.0, 14),
                0.9,
                pal::with_alpha(rgb(0x38BDF8), 0.8 * life),
                true,
            );
            m.disc(
                v2(-r * 0.4, -r * 0.4),
                0.9,
                pal::with_alpha(pal::WHITE, life),
            );
        }
        "pixel_confetti" => {
            const CONFETTI: [u32; 5] = [0xF472B6, 0xFACC15, 0x34D399, 0x60A5FA, 0xFB923C];
            xf = Affine::translate(pos.x + side * age * 10.0, pos.y + age * 18.0)
                .then(&Affine::rotate_about(spin + age * 400.0 * side, Vec2::ZERO));
            let c = CONFETTI[(seed % CONFETTI.len() as u32) as usize];
            let flip = (age * 12.0 + spin).cos().abs().max(0.25);
            m.rect(
                Rect::new(-3.0, -1.6 * flip, 6.0, 3.2 * flip),
                pal::with_alpha(rgb(c), life),
            );
        }
        "crescent_moons" => {
            xf = Affine::translate(pos.x + (age * 7.0 + spin).sin() * 5.0, pos.y + age * 9.0).then(
                &Affine::rotate_about((age * 5.0 + spin).sin() * 35.0, Vec2::ZERO),
            );
            let r = 4.4;
            let arc = |rx: f32, k: u32| {
                let a = (90.0 + 180.0 * k as f32 / 8.0).to_radians();
                v2(a.cos() * rx, -a.sin() * r)
            };
            let c = pal::with_alpha(rgb(0xFDE68A), life);
            let mut outline = Vec::new();
            for k in 0..=8 {
                let a = arc(r, k);
                let b = arc(r * 0.4, k);
                if k > 0 {
                    m.quad(arc(r, k - 1), a, b, arc(r * 0.4, k - 1), c);
                }
                outline.push(a);
            }
            outline.extend((0..=8).rev().map(|k| arc(r * 0.4, k)));
            m.stroke(&outline, 0.9, pal::with_alpha(pal::INK, 0.6 * life), true);
        }
        "leaf_drift" => {
            let sway = (age * 7.0 + hash01(seed, 2) * 6.0).sin() * 7.0;
            xf = Affine::translate(pos.x + sway, pos.y + age * 16.0)
                .then(&Affine::rotate_about(spin + sway * 6.0, Vec2::ZERO));
            m.poly(
                &[v2(-4.0, 0.0), v2(0.0, -2.4), v2(4.2, 0.0), v2(0.0, 2.4)],
                pal::with_alpha(rgb(0x4ADE80), life),
            );
            m.stroke(
                &[v2(-4.0, 0.0), v2(4.0, 0.0)],
                0.8,
                pal::with_alpha(rgb(0x15803D), life),
                false,
            );
        }
        "static_bolts" => {
            xf = Affine::translate(pos.x, pos.y + age * 4.0).then(&Affine::rotate_about(
                (hash01(seed, 3) - 0.5) * 60.0,
                Vec2::ZERO,
            ));
            let jitter = if ((age * 10.0) as u32).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let bolt = [
                v2(1.5 * jitter, -5.0),
                v2(-1.5, -0.5),
                v2(1.5, 0.5),
                v2(-1.5 * jitter, 5.0),
            ];
            m.stroke(&bolt, 2.4, pal::with_alpha(pal::INK, 0.5 * life), false);
            m.stroke(&bolt, 1.4, pal::with_alpha(rgb(0xFACC15), life), false);
        }
        "paw_prints" => {
            xf = Affine::translate(pos.x, pos.y + age * 2.0).then(&Affine::rotate_about(
                (hash01(seed, 4) - 0.5) * 50.0,
                Vec2::ZERO,
            ));
            let c = pal::with_alpha(rgb(0xF472B6), 0.9 * life);
            m.poly(&ellipse_pts(v2(0.0, 1.4), 3.0, 2.4, 0.0, 12), c);
            for (x, y) in [(-3.4, -1.6), (-1.2, -3.2), (1.2, -3.2), (3.4, -1.6)] {
                m.disc(v2(x, y), 1.1, c);
            }
        }
        "scribble_hearts" => {
            xf = Affine::translate(pos.x + (age * 6.0 + spin).sin() * 4.0, pos.y - age * 14.0);
            let s = 3.2 * (0.6 + 0.4 * life);
            let heart = [
                v2(0.0, s),
                v2(-s * 1.1, -s * 0.1),
                v2(-s * 0.6, -s * 0.9),
                v2(0.0, -s * 0.4),
                v2(s * 0.6, -s * 0.9),
                v2(s * 1.1, -s * 0.1),
            ];
            m.poly(&heart, pal::with_alpha(rgb(0xF9A8D4), life));
            m.stroke(&heart, 1.0, pal::with_alpha(rgb(0xDB2777), life), true);
        }
        // nod: Hansel and Gretel
        "breadcrumbs" => {
            let settle = (age * 40.0).min(1.0);
            xf = Affine::translate(
                pos.x + (hash01(seed, 2) - 0.5) * 8.0,
                pos.y + 4.0 * settle * (2.0 - settle),
            )
            .then(&Affine::rotate_about(spin, Vec2::ZERO));
            let mut crumb = [Vec2::ZERO; 6];
            for (k, p) in crumb.iter_mut().enumerate() {
                let a = (k as f32 * 60.0).to_radians();
                let r = 1.3 + 1.4 * hash01(seed, 10 + k as u32);
                *p = v2(a.cos() * r, a.sin() * r);
            }
            let fade = ((1.0 - age) / 0.1).min(1.0);
            let c = if seed.is_multiple_of(3) {
                0xD97706
            } else {
                0xB45309
            };
            m.poly(&crumb, pal::with_alpha(rgb(c), fade));
            m.disc(
                v2(-0.4, -0.5),
                0.6,
                pal::with_alpha(rgb(0xFDE68A), 0.8 * fade),
            );
        }
        "fireworks" => {
            const SHELLS: [u32; 5] = [0xF472B6, 0xFACC15, 0x38BDF8, 0x4ADE80, 0xC084FC];
            const LAUNCH: f32 = 0.3;
            let c = rgb(SHELLS[(seed % SHELLS.len() as u32) as usize]);
            xf = Affine::translate(pos.x, pos.y);
            if age < LAUNCH {
                let k = age / LAUNCH;
                let y = -20.0 * k * (2.0 - k);
                m.segment(v2(0.0, y), v2(0.0, y + 6.0), 1.2, pal::with_alpha(c, 0.5));
                m.disc(v2(0.0, y), 1.6, pal::with_alpha(pal::WHITE, 1.0));
            } else {
                let e = (age - LAUNCH) / (1.0 - LAUNCH);
                let reach = 4.0 + 16.0 * (1.0 - (1.0 - e) * (1.0 - e));
                let centre = v2(0.0, -20.0);
                if e < 0.15 {
                    m.disc(
                        centre,
                        6.0 * (1.0 - e / 0.15),
                        pal::with_alpha(pal::WHITE, 0.8),
                    );
                }
                for i in 0..10 {
                    let a = (spin + i as f32 * 36.0).to_radians();
                    let p = centre + v2(a.cos() * reach, a.sin() * reach + 10.0 * e * e);
                    m.disc(p, 0.5 + 1.4 * (1.0 - e), pal::with_alpha(c, 1.0 - e));
                }
            }
        }
        "sheet_music" => {
            const INKS: [u32; 3] = [0x24222E, 0x7C3AED, 0xDB2777];
            let sway = (age * 5.0 + spin).sin();
            xf = Affine::translate(pos.x + sway * 5.0, pos.y - age * 26.0)
                .then(&Affine::rotate_about(sway * 12.0, Vec2::ZERO));
            let pop = (age * 10.0).min(1.0);
            let c = pal::with_alpha(rgb(INKS[(seed % 3) as usize]), life * pop);
            let note = |m: &mut Mesh, x: f32| {
                m.poly(&ellipse_pts(v2(x, 0.0), 2.6, 1.9, -20.0, 10), c);
                m.segment(v2(x + 2.3, -0.4), v2(x + 2.3, -10.0), 1.0, c);
            };
            note(&mut m, -3.5);
            if seed.is_multiple_of(3) {
                note(&mut m, 3.5);
                m.quad(
                    v2(-1.7, -10.0),
                    v2(6.3, -11.5),
                    v2(6.3, -9.5),
                    v2(-1.7, -8.0),
                    c,
                );
            } else {
                m.tri(v2(-1.2, -10.0), v2(2.0, -6.5), v2(-1.2, -7.0), c);
            }
        }
        "glitch_blocks" => {
            let step = (age * 4.0) as u32;
            xf = Affine::translate(
                pos.x + (hash01(seed, 10 + step) - 0.5) * 16.0,
                pos.y + (hash01(seed, 20) - 0.5) * 10.0,
            );
            if hash01(seed, 30 + step) > 0.2 {
                let w = 4.0 + 12.0 * hash01(seed, 3);
                let h = 1.5 + 3.0 * hash01(seed, 4);
                let r = |dx: f32| Rect::new(-w / 2.0 + dx, -h / 2.0, w, h);
                m.rect(r(-1.6), pal::with_alpha(rgb(0xFF2D55), 0.75));
                m.rect(r(1.6), pal::with_alpha(rgb(0x22D3EE), 0.75));
                m.rect(r(0.0), pal::with_alpha(pal::INK, 0.85));
            }
        }
        "contrail" => {
            let grow = 1.0 - (1.0 - age) * (1.0 - age);
            xf = Affine::translate(pos.x + side * age * 8.0, pos.y + age * 6.0);
            let r = 2.5 + 9.0 * grow;
            let a = 0.45 * life.powf(1.5);
            m.disc(
                Vec2::ZERO,
                r * 1.25,
                pal::with_alpha(rgb(0x94A3B8), a * 0.45),
            );
            m.disc(Vec2::ZERO, r, pal::with_alpha(pal::WHITE, a));
        }
        "capsule_rain" => {
            const SHELLS: [u32; 5] = [0xF472B6, 0x60A5FA, 0xFACC15, 0x34D399, 0xA855F7];
            xf = Affine::translate(pos.x + side * age * 10.0, pos.y + age * 30.0)
                .then(&Affine::rotate_about(spin + age * 360.0 * side, Vec2::ZERO));
            let (rx, ry) = (3.0, 4.0);
            let c = rgb(SHELLS[(seed % SHELLS.len() as u32) as usize]);
            m.poly(
                &ellipse_pts(Vec2::ZERO, rx, ry, 0.0, 14),
                pal::with_alpha(pal::WHITE, life),
            );
            m.poly(
                &arc_pts(
                    Vec2::ZERO,
                    rx,
                    ry,
                    std::f32::consts::PI,
                    std::f32::consts::TAU,
                    8,
                ),
                pal::with_alpha(c, life),
            );
            m.stroke(
                &ellipse_pts(Vec2::ZERO, rx, ry, 0.0, 14),
                0.8,
                pal::with_alpha(pal::INK, 0.7 * life),
                true,
            );
            m.disc(v2(-1.1, -2.2), 0.7, pal::with_alpha(pal::WHITE, 0.8 * life));
        }
        _ => {
            xf = Affine::translate(pos.x + side * age * 3.0, pos.y + age * 4.0);
            let c = pal::with_alpha(rgb(0x94A3B8), 0.6 * life);
            m.poly(
                &ellipse_pts(Vec2::ZERO, 2.0 + age * 1.5, 2.0 + age * 1.5, 0.0, 10),
                c,
            );
        }
    }
    m.transform(&xf);
    m.draw();
}

pub const SKIN_IDS: [&str; 15] = [
    "sketchbook_mint",
    "endfield_industrial",
    "idol_stage_pastel",
    "hollow_crt_neon",
    "blue_envelope_stack",
    "rainbow_platform",
    "cardboard_box",
    "candy_swirl",
    "frozen_pond",
    "mossy_stone",
    "circuit_board",
    "lava_crust",
    "wooden_plank",
    "cloud_puff",
    "vaporwave_grid",
];

/// Colors for the re-skinnable platforms. `*_edge` is the outline color per type
/// (ink everywhere except Hollow CRT Neon's glowing borders).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkinColors {
    pub normal: Color,
    pub normal_lip: Color,
    pub normal_edge: Color,
    pub moving: Color,
    pub moving_lip: Color,
    pub moving_edge: Color,
    pub ghost: Color,
    pub ghost_lip: Color,
    pub ghost_edge: Color,
    pub breakable: Color,
    pub breakable_lip: Color,
    pub breakable_edge: Color,
    /// Normal-pad decoration (brackets, star, flap lines).
    pub trim: Color,
    /// Moving-pad decoration (chevrons, LED bar, wax seal).
    pub accent: Color,
    /// Fissure/chip color on one-time pads (breakable, ghost). Dark on every skin; on neon
    /// skins it is drawn inside a glow of the pad's edge color so it still reads on charcoal.
    pub crack: Color,
    /// Draw soft neon glow around edges.
    pub neon: bool,
}

const fn skin(
    bodies: [u32; 8],
    edges: [Color; 4],
    trim: u32,
    accent: u32,
    neon: bool,
) -> SkinColors {
    SkinColors {
        normal: rgb(bodies[0]),
        normal_lip: rgb(bodies[1]),
        normal_edge: edges[0],
        moving: rgb(bodies[2]),
        moving_lip: rgb(bodies[3]),
        moving_edge: edges[1],
        ghost: rgb(bodies[4]),
        ghost_lip: rgb(bodies[5]),
        ghost_edge: edges[2],
        breakable: rgb(bodies[6]),
        breakable_lip: rgb(bodies[7]),
        breakable_edge: edges[3],
        trim: rgb(trim),
        accent: rgb(accent),
        crack: pal::INK,
        neon,
    }
}

const INK4: [Color; 4] = [pal::INK, pal::INK, pal::INK, pal::INK];

/// Palette for a platform skin id; unknown ids get Sketchbook Mint.
pub fn skin_colors(skin_id: &str) -> SkinColors {
    match skin_id {
        "endfield_industrial" => skin(
            [
                0x64748B, 0x475569, 0x334155, 0x1E293B, 0x818CF8, 0x6366F1, 0xB45309, 0x78350F,
            ],
            INK4,
            0xFACC15,
            0x38BDF8,
            false,
        ),
        "idol_stage_pastel" => skin(
            [
                0xFBCFE8, 0xF9A8D4, 0xBAE6FD, 0x7DD3FC, 0xFDE68A, 0xFCD34D, 0xD6B4A1, 0xB08968,
            ],
            INK4,
            0xFACC15,
            0xFFFFFF,
            false,
        ),
        "hollow_crt_neon" => SkinColors {
            crack: rgb(0x020617),
            ..skin(
                [
                    0x1E293B, 0x0F172A, 0x1E293B, 0x0F172A, 0x1E293B, 0x0F172A, 0x1E293B, 0x0F172A,
                ],
                [rgb(0xA3E635), rgb(0x22D3EE), rgb(0xEC4899), rgb(0xFB923C)],
                0xA3E635,
                0x22D3EE,
                true,
            )
        },
        "blue_envelope_stack" => skin(
            [
                0xFFFFFF, 0xCBD5E1, 0x0284C7, 0x075985, 0xA855F7, 0x7E22CE, 0xCBD5E1, 0x94A3B8,
            ],
            INK4,
            0x38BDF8,
            0xDC2626,
            false,
        ),
        "rainbow_platform" => SkinColors {
            crack: rgb(0x020617),
            ..skin(
                [
                    0x1E1B4B, 0x0F0D2E, 0x312E81, 0x1E1B4B, 0x3B1F6B, 0x1E1B4B, 0x1E1B4B, 0x0F0D2E,
                ],
                [rgb(0xA855F7), rgb(0x38BDF8), rgb(0xF472B6), rgb(0xFACC15)],
                0xFFFFFF,
                0xFACC15,
                true,
            )
        },
        "cardboard_box" => skin(
            [
                0xD6A878, 0xB08050, 0xC08A5A, 0x8F6038, 0xE2BE95, 0xC49A6C, 0xB08050, 0x8F6038,
            ],
            INK4,
            0xF5E6C8,
            0xF5E6C8,
            false,
        ),
        "candy_swirl" => skin(
            [
                0xFDA4AF, 0xFB7185, 0xFFFFFF, 0xFECDD3, 0xFDE68A, 0xFBBF24, 0xF9A8D4, 0xEC4899,
            ],
            INK4,
            0xFFFFFF,
            0xE11D48,
            false,
        ),
        "frozen_pond" => skin(
            [
                0xBAE6FD, 0x7DD3FC, 0xE0F2FE, 0x93C5FD, 0xDDD6FE, 0xA5B4FC, 0xCFFAFE, 0x67E8F9,
            ],
            INK4,
            0xFFFFFF,
            0x0EA5E9,
            false,
        ),
        "mossy_stone" => skin(
            [
                0x94A3B8, 0x64748B, 0x78716C, 0x57534E, 0xA8A29E, 0x78716C, 0x84CC16, 0x4D7C0F,
            ],
            INK4,
            0x65A30D,
            0xA3E635,
            false,
        ),
        "circuit_board" => skin(
            [
                0x15803D, 0x14532D, 0x166534, 0x052E16, 0x1D4ED8, 0x1E3A8A, 0x854D0E, 0x422006,
            ],
            INK4,
            0xFACC15,
            0xFDE68A,
            false,
        ),
        "lava_crust" => SkinColors {
            crack: rgb(0x020617),
            ..skin(
                [
                    0x292524, 0x1C1917, 0x44403C, 0x292524, 0x3F2A22, 0x1C1917, 0x292524, 0x1C1917,
                ],
                [rgb(0xF97316), rgb(0xFACC15), rgb(0xEF4444), rgb(0xFB923C)],
                0xF97316,
                0xFACC15,
                true,
            )
        },
        "wooden_plank" => skin(
            [
                0xB45309, 0x78350F, 0xD97706, 0x92400E, 0xA16207, 0x713F12, 0x9A6B3C, 0x6B4423,
            ],
            INK4,
            0x78350F,
            0xE5E7EB,
            false,
        ),
        "cloud_puff" => skin(
            [
                0xFFFFFF, 0xE0F2FE, 0xF1F5F9, 0xBAE6FD, 0xE2E8F0, 0xCBD5E1, 0xFEF3C7, 0xFDE68A,
            ],
            INK4,
            0xBAE6FD,
            0x7DD3FC,
            false,
        ),
        "vaporwave_grid" => SkinColors {
            crack: rgb(0x020617),
            ..skin(
                [
                    0x4C1D95, 0x2E1065, 0x5B21B6, 0x2E1065, 0x6D28D9, 0x2E1065, 0x4C1D95, 0x2E1065,
                ],
                [rgb(0xF0ABFC), rgb(0x22D3EE), rgb(0xF472B6), rgb(0xFB7185)],
                0xF0ABFC,
                0x22D3EE,
                true,
            )
        },
        _ => skin(
            [
                0x6EE7B7, 0x34D399, 0x38BDF8, 0x0284C7, 0xC084FC, 0x9333EA, 0xF59E0B, 0xB45309,
            ],
            INK4,
            0x34D399,
            0xFFFFFF,
            false,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_skin_falls_back_to_default() {
        assert_eq!(skin_colors("nope"), skin_colors("sketchbook_mint"));
        assert_eq!(skin_colors("sketchbook_mint").normal, rgb(0x6EE7B7));
        assert_eq!(skin_colors("hollow_crt_neon").ghost_edge, rgb(0xEC4899));
    }

    #[test]
    fn trail_ids_match_the_item_table() {
        use crate::content::{ItemKind, items_of_kind};
        let items: Vec<&str> = items_of_kind(ItemKind::Trail).map(|i| i.id).collect();
        assert_eq!(items.len(), TRAIL_IDS.len());
        for id in TRAIL_IDS {
            assert!(items.contains(&id), "{id} is not a trail item");
            let spec = trail_spec(id);
            assert!(spec.life > spec.interval, "{id}");
        }
        assert_eq!(trail_spec("line").life, 10.0);
        assert_eq!(trail_spec("line").style, TrailStyle::Path);
    }
}
