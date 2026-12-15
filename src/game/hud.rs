//! In-game HUD (DESIGN §5.2, §13.4) and touch overlay (§13.2, §13.3).

use macroquad::math::Rect;

use super::{COMBO_MAX, COMBO_MIN_SHOW, GameState};
use crate::render::palette::{self as pal, rgb};
use crate::render::shapes::v2;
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
        render::icons::shield(v2(x + 9.0, 22.0), 18.0, pal::GOLD);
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
    // Deeper rose instead of raw MONEY: the bright pink reads as too loud mid-screen.
    let pink = pal::shade(pal::MONEY, -0.35);
    let rainbow = |t: f32| {
        let cols = [pink, pal::RARITY_A, pal::CYAN, pal::LIME, pal::GOLD];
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
        (72.0 + (t * 5.0).sin() * 6.0, pink, 0.75, 4.0)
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
    render::draw_text_rot(
        &fonts.bold,
        &n.to_string(),
        size,
        v2(cx, num_y),
        c,
        rot,
        outline,
    );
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
