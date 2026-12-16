//! DESIGN §6.1 palette plus the recurring cosmetic/character colors.

use macroquad::color::Color;

const fn hex(v: u32) -> Color {
    Color::from_rgba((v >> 16) as u8, (v >> 8) as u8, v as u8, 255)
}

pub const PAPER: Color = hex(0xFAF7F0);
pub const PAPER_GRID: Color = hex(0xE2ECF5);
pub const MARGIN: Color = hex(0xF9C6D0);
pub const SUNSET: Color = hex(0xFFF1E0);
pub const SUNSET_GRID: Color = hex(0xF2DEC9);
pub const NIGHT: Color = hex(0x1A1D2E);
pub const NIGHT_GRID: Color = hex(0x2A2F4A);
pub const COSMIC: Color = hex(0x120F24);
pub const COSMIC_GRID: Color = hex(0x271F47);
pub const INK: Color = hex(0x24222E);
pub const MUTED: Color = hex(0x64748B);
pub const CARD: Color = hex(0xFFFFFF);
pub const CARD_SHADOW: Color = hex(0xCBD5E1);
pub const MINT: Color = hex(0x34D399);
pub const MINT_LIGHT: Color = hex(0x6EE7B7);
pub const MONEY: Color = hex(0xF472B6);
/// Origin accent for original items (a deeper mint than `MINT` so it reads on white cards).
pub const ORIGIN_ORIGINAL: Color = hex(0x0F9F6E);
/// Origin accent for parody items.
pub const ORIGIN_PARODY: Color = hex(0xA855F7);
/// Origin accent for signature items (unlocked by owning 5 copies of an oshi).
pub const ORIGIN_SIGNATURE: Color = hex(0xEA580C);
/// Sky-cyan accent (equalizer bars, blue-envelope trail).
pub const SKY: Color = hex(0x38BDF8);
pub const DANGER: Color = hex(0xF43F5E);
pub const GACHA_SKY: Color = hex(0x0F1020);
pub const LOCKED: Color = hex(0x334155);
pub const WHITE: Color = hex(0xFFFFFF);

pub const SKIN: Color = hex(0xFFF1E6);
pub const EYE: Color = hex(0x1E1B2E);
pub const BLUSH: Color = Color::from_rgba(0xF9, 0xA8, 0xD4, 170);
pub const GOLD: Color = hex(0xFACC15);
pub const GOLD_LIGHT: Color = hex(0xFEF08A);
pub const SILVER: Color = hex(0xD7DEE8);
pub const SILVER_LIGHT: Color = hex(0xF5F8FB);
pub const CYAN: Color = hex(0x22D3EE);
pub const CYAN_LIGHT: Color = hex(0xCFFAFE);
pub const LIME: Color = hex(0xA3E635);
pub const CRIMSON: Color = hex(0xE11D48);
pub const RED: Color = hex(0xEF4444);

pub(crate) const fn rgb(v: u32) -> Color {
    hex(v)
}

/// Same color with alpha replaced (0..1).
pub const fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

/// Same color with alpha multiplied by `a` (0..1).
pub fn fade(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

pub fn lerp(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    // Precise form: returns exactly `a` at t=0 and exactly `b` at t=1.
    let m = |x: f32, y: f32| x * (1.0 - t) + y * t;
    Color::new(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), m(a.a, b.a))
}

/// Mix toward white (`t > 0`) or black (`t < 0`), keeping alpha.
pub fn shade(c: Color, t: f32) -> Color {
    let target = if t >= 0.0 {
        WHITE
    } else {
        Color::new(0.0, 0.0, 0.0, 1.0)
    };
    let mut out = lerp(c, target, t.abs());
    out.a = c.a;
    out
}

fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// WCAG relative luminance (0 = black, 1 = white), ignoring alpha.
pub fn luminance(c: Color) -> f32 {
    0.2126 * to_linear(c.r) + 0.7152 * to_linear(c.g) + 0.0722 * to_linear(c.b)
}

/// Same hue as `c`, scaled to the relative luminance of `reference`, so a tinted
/// color sits on any background with the same contrast as `reference`. Keeps `c`'s alpha.
pub fn match_luminance(c: Color, reference: Color) -> Color {
    let lum = luminance(c);
    if lum <= f32::EPSILON {
        return Color::new(reference.r, reference.g, reference.b, c.a);
    }
    let k = luminance(reference) / lum;
    let ch = |v: f32| to_srgb((to_linear(v) * k).min(1.0));
    Color::new(ch(c.r), ch(c.g), ch(c.b), c.a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_unpacks_channels() {
        assert_eq!(INK, Color::from_rgba(0x24, 0x22, 0x2E, 255));
    }

    #[test]
    fn lerp_endpoints() {
        assert_eq!(lerp(PAPER, NIGHT, 0.0), PAPER);
        assert_eq!(lerp(PAPER, NIGHT, 1.0), NIGHT);
        assert!((fade(with_alpha(INK, 0.5), 0.5).a - 0.25).abs() < 1e-6);
    }

    #[test]
    fn match_luminance_keeps_contrast_and_alpha() {
        for c in [GOLD, MONEY, CYAN, LIME, INK, WHITE] {
            let m = match_luminance(with_alpha(c, 0.4), MUTED);
            assert!((luminance(m) - luminance(MUTED)).abs() < 0.01, "{c:?}");
            assert!((m.a - 0.4).abs() < 1e-6);
        }
        let black = Color::new(0.0, 0.0, 0.0, 1.0);
        assert!((luminance(match_luminance(black, MUTED)) - luminance(MUTED)).abs() < 1e-6);
    }
}
