//! In-game HUD (DESIGN §5.2, §13.4) and touch overlay (§13.2, §13.3).

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::{COMBO_MAX, COMBO_MIN_SHOW, GameState, HYPE_WINDOW_S};
use crate::render::palette::{self as pal, rgb};
use crate::render::shapes::{Affine, Mesh, v2};
use crate::render::{self, Align, Fonts};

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

/// Fresh-pad combo, mid-screen (docs/chat-triggers.md "Fresh-pad streak rules"): a big `N`
/// with `combo` on the next line. Drawn on the background layer (from `sprites::draw_world`)
/// so pads and the player render on top of it. Low opacity from 5; above 20 it picks up color and a
/// wobble, above 50 gold with an outline and a stronger pulse, and 100 cycles the rainbow.
pub fn draw_combo(g: &GameState, fonts: &Fonts) {
    let n = g.fresh_streak;
    if n < COMBO_MIN_SHOW {
        return;
    }
    let t = g.time;
    let rainbow = |t: f32| {
        let cols = [pal::MONEY, pal::RARITY_A, pal::CYAN, pal::LIME, pal::GOLD];
        let x = t * 2.0;
        let i = (x.floor() as usize) % cols.len();
        pal::lerp(cols[i], cols[(i + 1) % cols.len()], x - x.floor())
    };
    // (number size, color, alpha, wobble in degrees)
    let (size, color, alpha, wobble) = if n >= COMBO_MAX {
        (96.0 + (t * 8.0).sin() * 10.0, rainbow(t), 1.0, 10.0)
    } else if n > 50 {
        (84.0 + (t * 6.0).sin() * 8.0, pal::RARITY_S, 0.92, 7.0)
    } else if n > 20 {
        (
            72.0 + (t * 5.0).sin() * 6.0,
            pal::shade(pal::MONEY, 0.55),
            0.85,
            4.0,
        )
    } else {
        (60.0, pal::MUTED, 0.32, 0.0)
    };
    let c = pal::with_alpha(color, alpha);
    let outline = (n > 20).then_some((pal::with_alpha(pal::INK, alpha), 2.5));
    let rot = if wobble > 0.0 {
        (t * 3.0).sin() * wobble
    } else {
        0.0
    };
    let cx = 240.0;
    let num_y = 320.0;
    let num_rect = render::draw_text_rot(
        &fonts.bold,
        &n.to_string(),
        size,
        v2(cx, num_y),
        c,
        rot,
        outline,
    );
    draw_combo_cracks(g, num_rect, rot);
    render::draw_text(
        &fonts.bold,
        "combo",
        22.0,
        v2(cx, num_y + size * 0.73 + 12.0),
        c,
        Align::Center,
        outline,
    );
}

/// Crack fissures across the combo number, one per used-pad reuse that cracked the combo
/// (docs/chat-triggers.md "Fresh-pad streak rules"). Deterministic zigzags spread across the
/// number, rotated with the same wobble so they stay glued to the glyphs.
fn draw_combo_cracks(g: &GameState, num: Rect, rot: f32) {
    let cracks = g.combo_cracks;
    if cracks == 0 {
        return;
    }
    let h = num.h.max(1.0);
    let amp = (num.w * 0.05).min(h * 0.12);
    let mut m = Mesh::new();
    for k in 0..cracks {
        let fx = num.x + num.w * (k as f32 + 1.0) / (cracks as f32 + 1.0);
        let pts: Vec<Vec2> = (0..5)
            .map(|j| {
                let dy = -2.0 + (h + 4.0) * j as f32 / 4.0;
                let dx = ((k + j) % 3) as f32 - 1.0;
                v2(fx + dx * amp, num.y + dy)
            })
            .collect();
        let shadow: Vec<Vec2> = pts.iter().map(|p| *p + v2(1.2, 0.8)).collect();
        m.stroke(&shadow, 3.4, pal::with_alpha(pal::WHITE, 0.22), false);
        m.stroke(&pts, 2.6, pal::with_alpha(pal::INK, 0.65), false);
    }
    let center = v2(num.x + num.w / 2.0, num.y + num.h / 2.0);
    m.transform(&Affine::rotate_about(rot, center));
    m.draw();
}

/// Pinned superchat banner (DESIGN §7.3.1): the latest payout plus the hype train,
/// pinned at the top of the screen just under the HUD bar, with a countdown timer bar.
/// Fades out over the last half second of the window.
pub fn draw_hype(g: &GameState, fonts: &Fonts) {
    let Some(h) = g.hype() else {
        return;
    };
    let fade = (h.t_left / 0.5).clamp(0.0, 1.0);
    let a = |c: Color| pal::with_alpha(c, fade);
    let pink = rgb(0xDB2777);
    let gold = rgb(0xCA8A04);
    let amount = format!("+{}", h.amount);
    let hype = (h.level > 1).then(|| format!("HYPE x{}", h.level));
    let aw = render::text_width(&fonts.bold, &amount, 15.0);
    let hw = hype
        .as_ref()
        .map_or(0.0, |s| 10.0 + render::text_width(&fonts.bold, s, 12.0));
    let w = 12.0 + 18.0 + 6.0 + aw + hw + 12.0;
    let r = Rect::new(240.0 - w / 2.0, BAR_H + 4.0, w, 26.0);
    render::rounded_rect(r, 13.0, a(pal::CARD), Some((a(pal::INK), 1.5)));
    let mut x = r.x + 12.0;
    render::money_icon(&fonts.bold, v2(x + 9.0, r.y + r.h / 2.0), 16.0, a(pink));
    x += 20.0;
    render::draw_text(
        &fonts.bold,
        &amount,
        15.0,
        v2(x, r.y + 6.0),
        a(pink),
        Align::Left,
        None,
    );
    if let Some(s) = hype {
        render::draw_text(
            &fonts.bold,
            &s,
            12.0,
            v2(x + aw + 10.0, r.y + 8.0),
            a(gold),
            Align::Left,
            None,
        );
    }
    let bw = 64.0;
    let br = Rect::new(240.0 - bw / 2.0, r.y + r.h + 4.0, bw, 5.0);
    render::rounded_rect(br, 2.5, a(pal::with_alpha(pal::INK, 0.25)), None);
    let frac = (h.t_left / HYPE_WINDOW_S).clamp(0.0, 1.0);
    if frac > 0.0 {
        render::rounded_rect(
            Rect::new(br.x, br.y, br.w * frac, br.h),
            2.5,
            a(pal::MONEY),
            None,
        );
    }
    let secs = format!("{:.1}s", h.t_left.max(0.0));
    render::draw_text(
        &fonts.bold,
        &secs,
        10.0,
        v2(br.x + br.w + 5.0, br.y - 1.0),
        a(pal::MUTED),
        Align::Left,
        None,
    );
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
