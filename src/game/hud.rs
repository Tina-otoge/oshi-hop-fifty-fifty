//! In-game HUD (DESIGN §5.2, §13.4) and touch overlay (§13.2, §13.3).

use macroquad::math::Rect;

use super::GameState;
use super::player::Flight;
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
pub const SHOOT_CENTER: (f32, f32) = (436.0, 700.0);
pub const SHOOT_RADIUS: f32 = 32.0;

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

    let blink = 0.6 + 0.4 * (g.time * 4.0).sin().abs();
    render::circle(
        v2(168.0, 22.0),
        5.0,
        pal::with_alpha(pal::DANGER, blink),
        None,
    );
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

    render::shard_icon(v2(316.0, 22.0), 16.0);
    let shards = format!("+{}", g.shards());
    let r = render::draw_text(
        &fonts.bold,
        &shards,
        14.0,
        v2(328.0, 17.0),
        pal::INK,
        Align::Left,
        None,
    );
    if g.player.shield {
        let x = (r.x + r.w + 8.0).min(394.0);
        let badge = Rect::new(x, 11.0, 22.0, 22.0);
        render::rounded_rect(badge, 5.0, pal::GOLD, Some((pal::INK, 2.0)));
        render::text_in_rect(&fonts.bold, "S", 11.0, badge, pal::INK);
    }

    render::rounded_rect(PAUSE_RECT, 8.0, pal::CARD, Some((pal::INK, 2.0)));
    let cx = PAUSE_RECT.x + PAUSE_RECT.w / 2.0;
    for dx in [-6.0, 3.0] {
        render::fill_rect(Rect::new(cx + dx, 18.0, 3.5, 22.0), pal::INK);
    }

    if let Some(p) = g.player.power {
        let (label, col) = match p.kind {
            Flight::Spurt => ("FINAL SPURT", pal::GOLD),
            Flight::Halo => ("ECHO HALO", pal::CYAN),
        };
        let bar = Rect::new(150.0, 66.0, 180.0, 12.0);
        render::pill(bar, pal::with_alpha(pal::CARD, 0.9), Some((pal::INK, 2.0)));
        let k = (p.left / p.total).clamp(0.0, 1.0);
        if k > 0.02 {
            let fill = Rect::new(bar.x + 2.0, bar.y + 2.0, (bar.w - 4.0) * k, bar.h - 4.0);
            render::pill(fill, col, None);
        }
        let txt = format!("{label} {:.1}s", p.left.max(0.0));
        render::draw_text(
            &fonts.bold,
            &txt,
            11.0,
            v2(240.0, 83.0),
            pal::INK,
            Align::Center,
            Some((pal::with_alpha(pal::WHITE, 0.85), 1.5)),
        );
    }
}

pub fn draw_touch_hud(g: &GameState, fonts: &Fonts) {
    let c = v2(SHOOT_CENTER.0, SHOOT_CENTER.1);
    let cd = g.shoot_cooldown01();
    render::circle(
        c,
        SHOOT_RADIUS,
        pal::with_alpha(pal::DANGER, 0.72),
        Some((pal::INK, 2.0)),
    );
    let icon = [
        c + v2(0.0, -9.0),
        c + v2(7.0, 0.0),
        c + v2(0.0, 9.0),
        c + v2(-7.0, 0.0),
    ];
    render::polygon(&icon, pal::WHITE, Some((pal::INK, 1.5)));
    if cd > 0.0 {
        render::circle(
            c,
            (SHOOT_RADIUS - 2.0) * cd,
            pal::with_alpha(pal::INK, 0.3),
            None,
        );
    }

    let a = g.touch_hint_alpha();
    if a > 0.0 {
        for (x, s) in [(18.0, "<"), (406.0, ">")] {
            let r = Rect::new(x, 730.0, 56.0, 40.0);
            render::pill(r, pal::with_alpha(pal::INK, 0.16 * a), None);
            render::text_in_rect(
                &fonts.bold,
                s,
                16.0,
                r,
                pal::with_alpha(rgb(0xFFFFFF), 0.8 * a),
            );
        }
    }
}
