//! In-game HUD (DESIGN §5.2, §13.4) and touch overlay (§13.2, §13.3).

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::{COMBO_MAX, COMBO_MIN_SHOW, GameState, combo_crack_allowance};
use crate::render::palette::{self as pal, rgb};
use crate::render::shapes::v2;
use crate::render::{self, Align, Fonts};

pub use super::{COIN_FADE_S, Coins};

pub const BAR_H: f32 = 58.0;
pub const PAUSE_RECT: Rect = Rect {
    x: 424.0,
    y: 5.0,
    w: 52.0,
    h: 48.0,
};

/// `1240` -> `"1,240"`.
pub fn fmt_thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn draw_hud(g: &GameState, fonts: &Fonts) {
    render::fill_rect(
        Rect::new(0.0, 0.0, 480.0, BAR_H),
        pal::with_alpha(pal::PAPER, 0.88),
    );
    render::fill_rect(Rect::new(0.0, BAR_H - 2.0, 480.0, 2.0), pal::CARD_SHADOW);

    let dist = format!("{}m", fmt_thousands(g.height_m()));
    render::draw_text(
        &fonts.bold,
        &dist,
        22.0,
        v2(12.0, 9.0),
        pal::INK,
        Align::Left,
        None,
    );
    let best = format!("BEST {}m", fmt_thousands(g.best_m()));
    render::draw_text(
        &fonts.bold,
        &best,
        11.0,
        v2(12.0, 38.0),
        pal::MUTED,
        Align::Left,
        None,
    );

    render::icons::live_dot(v2(168.0, 22.0), 10.0, pal::DANGER, g.time);
    let live = format!("LIVE {}", fmt_thousands(g.viewers()));
    render::draw_text(
        &fonts.bold,
        &live,
        12.0,
        v2(178.0, 17.5),
        pal::INK,
        Align::Left,
        None,
    );

    render::money_icon(&fonts.bold, v2(316.0, 22.0), 18.0, pal::MONEY);
    let money = format!("+{}", g.money());
    let r = render::draw_text(
        &fonts.bold,
        &money,
        14.0,
        v2(328.0, 17.0),
        pal::INK,
        Align::Left,
        None,
    );
    if g.player.shield {
        let x = (r.x + r.w + 8.0).min(394.0);
        render::icons::shield(v2(x + 9.0, 22.0), 18.0, pal::SILVER);
    }

    render::rounded_rect(PAUSE_RECT, 8.0, pal::CARD, Some((pal::INK, 2.0)));
    render::icons::pause(
        v2(
            PAUSE_RECT.x + PAUSE_RECT.w / 2.0,
            PAUSE_RECT.y + PAUSE_RECT.h / 2.0,
        ),
        22.0,
        pal::INK,
    );
}

/// Alpha of every combo tier and its hearts.
const COMBO_ALPHA: f32 = 0.32;
/// How far tier hues are pulled toward `MUTED`, so higher tiers tint rather than glow.
const COMBO_TINT_MUTE: f32 = 0.5;

/// Base number size of each combo tier; the pulse zooms around it (`draw_display`), so
/// only these sizes are ever rasterized.
const COMBO_SIZES: [f32; 4] = [60.0, 72.0, 84.0, 96.0];

/// Rasterize the combo digits ahead of the run (see `danmaku::warm_glyphs`).
pub fn warm_glyphs(fonts: &Fonts) {
    for size in COMBO_SIZES {
        render::warm_text(&fonts.bold, "0123456789", size);
    }
}

/// Fresh-pad combo, mid-screen (docs/chat-triggers.md "Fresh-pad streak rules"): a big `N`
/// with `combo` on the next line. Drawn on the background layer (from `sprites::draw_world`)
/// so pads and the player render on top of it. Every tier keeps the base tier's contrast
/// (owner: the combo must never compete with the pads): tiers from 20 only add a hue matched
/// to `MUTED`'s luminance, size and wobble; 100 cycles the rainbow.
pub fn draw_combo(g: &GameState, fonts: &Fonts) {
    let n = g.fresh_streak;
    if n < COMBO_MIN_SHOW {
        return;
    }
    let t = g.time;
    let rainbow = |t: f32| {
        let cols = [pal::MONEY, rgb(0xA855F7), pal::CYAN, pal::LIME, pal::GOLD];
        let x = t * 2.0;
        let i = (x.floor() as usize) % cols.len();
        pal::lerp(cols[i], cols[(i + 1) % cols.len()], x - x.floor())
    };
    // (base size, pulsed size, hue, wobble in degrees)
    let (base, size, hue, wobble) = if n >= COMBO_MAX {
        let b = COMBO_SIZES[3];
        (b, b + (t * 8.0).sin() * 10.0, rainbow(t), 10.0)
    } else if n >= 50 {
        let b = COMBO_SIZES[2];
        (b, b + (t * 6.0).sin() * 8.0, pal::GOLD, 7.0)
    } else if n >= 20 {
        let b = COMBO_SIZES[1];
        (b, b + (t * 5.0).sin() * 6.0, pal::MONEY, 4.0)
    } else {
        let b = COMBO_SIZES[0];
        (b, b, pal::MUTED, 0.0)
    };
    let tint = pal::lerp(hue, pal::MUTED, COMBO_TINT_MUTE);
    let c = pal::with_alpha(pal::match_luminance(tint, pal::MUTED), COMBO_ALPHA);
    let rot = if wobble > 0.0 {
        (t * 3.0).sin() * wobble
    } else {
        0.0
    };
    let cx = 240.0;
    let num_y = 320.0;
    render::draw_display(
        &fonts.bold,
        &n.to_string(),
        base,
        size / base,
        v2(cx, num_y + size * 0.73 / 2.0),
        c,
        rot,
    );
    let label_y = num_y + size * 0.73 + 12.0;
    render::draw_text(
        &fonts.bold,
        "combo",
        22.0,
        v2(cx, label_y),
        c,
        Align::Center,
        None,
    );
    draw_combo_hearts(g, n, c, cx, label_y + 22.0 * 0.73 + 20.0);
}

/// Retry hearts under the `combo` label (docs/chat-triggers.md "Fresh-pad streak rules"):
/// one heart per crack the current combo tier allows, in the combo's own color while a reuse
/// is still left and fainter once that crack is consumed.
fn draw_combo_hearts(g: &GameState, n: u32, color: Color, cx: f32, y: f32) {
    let total = combo_crack_allowance(n);
    if total == 0 {
        return;
    }
    let left = total - g.combo_cracks.min(total);
    let hs = 11.0;
    let gap = hs * 2.0 + 4.0;
    let x0 = cx - gap * total as f32 / 2.0 + gap / 2.0;
    for i in 0..total {
        let color = if i < left {
            color
        } else {
            pal::fade(color, 0.35)
        };
        render::icons::heart_plain(v2(x0 + i as f32 * gap, y), hs, color);
    }
}

/// Ticker chip colours, smallest payout to biggest (DESIGN §7.3.1).
const HYPE_TIERS: [Color; 7] = [
    rgb(0x3B82F6),
    rgb(0x06B6D4),
    rgb(0x22C55E),
    rgb(0xFACC15),
    rgb(0xF97316),
    rgb(0xD946EF),
    rgb(0xEF4444),
];
/// Chip height and the vertical gap under the HUD bar.
const CHIP_H: f32 = 24.0;
const CHIP_GAP: f32 = 5.0;
/// Seconds a new chip takes to slide in from the left.
const CHIP_SLIDE_S: f32 = 0.22;

/// Pinned superchat ticker (DESIGN §7.3.1): one chip per superchat just under the HUD
/// bar, newest on the left, each with its own timer draining the chip's fill. Chips
/// are laid out sequentially and clipped at the right screen edge; the hype train rides
/// a small gold tag at the left while two or more chips are on screen. Widths are
/// measured per frame (no per-frame heap allocation); labels and the tag are cached.
pub fn draw_hype(g: &GameState, fonts: &Fonts) {
    let chips = g.hype();
    if chips.is_empty() {
        return;
    }
    let y = BAR_H + 4.0;
    let mut x = 8.0;
    let tag = g.hype_tag();
    if !tag.is_empty() {
        let tw = render::text_width(&fonts.bold, tag, 11.0);
        let r = Rect::new(x, y + 3.0, tw + 14.0, CHIP_H - 6.0);
        render::rounded_rect(r, (CHIP_H - 6.0) / 2.0, pal::GOLD, Some((pal::INK, 1.2)));
        render::text_in_rect(&fonts.bold, tag, 11.0, r, pal::INK);
        x += r.w + CHIP_GAP;
    }
    for c in chips {
        let lw = render::text_width(&fonts.bold, &c.label, 13.0);
        let w = 8.0 + 13.0 + 4.0 + lw + 9.0;
        if x >= 480.0 {
            break;
        }
        let slide = (1.0 - (c.age / CHIP_SLIDE_S).clamp(0.0, 1.0)).powi(2);
        let fade = (c.t_left / 0.3).clamp(0.0, 1.0) * (1.0 - slide * 0.5);
        let a = |k: Color| pal::with_alpha(k, fade);
        let r = Rect::new(x - 14.0 * slide, y, w, CHIP_H);
        let color = HYPE_TIERS[c.tier];
        render::rounded_rect(r, 7.0, a(color), Some((a(pal::INK), 1.2)));
        let frac = (c.t_left / c.duration).clamp(0.0, 1.0);
        if frac < 1.0 {
            let drained = Rect::new(
                r.x + r.w * frac,
                r.y + 1.2,
                r.w * (1.0 - frac) - 1.2,
                r.h - 2.4,
            );
            render::fill_rect(drained, pal::with_alpha(pal::INK, 0.30 * fade));
        }
        render::money_icon(
            &fonts.bold,
            v2(r.x + 8.0 + 6.5, r.y + CHIP_H / 2.0),
            13.0,
            a(pal::WHITE),
        );
        render::draw_text(
            &fonts.bold,
            &c.label,
            13.0,
            v2(r.x + 25.0, r.y + (CHIP_H - 13.0 * 0.73) / 2.0),
            a(pal::WHITE),
            Align::Left,
            Some((a(pal::INK), 1.2)),
        );
        x += w + CHIP_GAP;
    }
}

/// Coins in flight from superchat donors (DESIGN §7.3.1): a drawn spin sprite arcing
/// under gravity toward the ticker chip under the HUD, fading out once it lands. The
/// sparkle trails only exist for the big tier, so a cheap payout stays a handful of
/// draws.
pub fn draw_coins(coins: &super::Coins) {
    if coins.is_empty() {
        return;
    }
    // One mesh for the whole throw: 16-gon face per coin, shrunk across the spin axis.
    let mut m = render::Mesh::new();
    let n = 16;
    let mut outer = [Vec2::ZERO; 16];
    let mut inner = [Vec2::ZERO; 16];
    for c in coins.iter() {
        let p = c.pos();
        let sink = ((c.age - c.flight).max(0.0) / super::COIN_FADE_S).clamp(0.0, 1.0);
        let alpha = 1.0 - sink;
        let sx = (c.spin.sin().abs() * 0.75 + 0.25).clamp(0.25, 1.0);
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            outer[i] = v2(
                p.x + a.cos() * c.size * 0.5 * sx,
                p.y + a.sin() * c.size * 0.5,
            );
            inner[i] = v2(
                p.x + (outer[i].x - p.x) * 0.72,
                p.y + (outer[i].y - p.y) * 0.72,
            );
        }
        m.poly(&outer, pal::with_alpha(pal::INK, alpha));
        m.poly(&inner, pal::with_alpha(c.color, alpha));
    }
    m.draw();
    for c in coins.iter() {
        if !c.sparkle || c.age <= c.flight * 0.5 {
            continue;
        }
        let sink = ((c.age - c.flight).max(0.0) / super::COIN_FADE_S).clamp(0.0, 1.0);
        let s = c.size * 0.6 * (1.0 - sink);
        if s > 1.0 {
            render::icons::sparkle(
                c.pos(),
                s,
                pal::with_alpha(pal::GOLD_LIGHT, 1.0 - sink),
                c.spin,
            );
        }
    }
}

pub fn draw_touch_hud(g: &GameState) {
    let a = g.touch_hint_alpha();
    if a > 0.0 {
        for (x, dir) in [(18.0, -1.0), (406.0, 1.0)] {
            let r = Rect::new(x, 730.0, 56.0, 40.0);
            render::pill(r, pal::with_alpha(pal::INK, 0.16 * a), None);
            let c = v2(r.x + r.w / 2.0, r.y + r.h / 2.0);
            let col = pal::with_alpha(rgb(0xFFFFFF), 0.8 * a);
            if dir < 0.0 {
                render::icons::chevron_left(c, 22.0, col);
            } else {
                render::icons::chevron_right(c, 22.0, col);
            }
        }
    }
}
