//! Jump trails and platform skin palettes (DESIGN §3.5).

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::palette::{self as pal, rgb};
use super::shapes::{Affine, Mesh, ellipse_pts, star_pts, v2};

pub const TRAIL_IDS: [&str; 5] = [
    "ink_dust",
    "sakura_petals",
    "blue_envelope_tears",
    "gacha_gold_sparks",
    "rgb_gamer_trail",
];

fn hash01(seed: u32, k: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Draw one trail particle. `pos` is where it spawned, `age01` its life fraction (0..1,
/// DESIGN: 0.40 s), `seed` a per-particle random value. Drift/sway is derived from age.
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
                pal::with_alpha(pal::RARITY_B, life),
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

pub const SKIN_IDS: [&str; 5] = [
    "sketchbook_mint",
    "endfield_industrial",
    "idol_stage_pastel",
    "hollow_crt_neon",
    "blue_envelope_stack",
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
}
