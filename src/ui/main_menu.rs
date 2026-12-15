//! Main menu (DESIGN §5.2): currency bar, logo, live chibi preview, PLAY + 2x3 grid + QUIT.

use macroquad::math::Rect;

use super::nav::grid_nav;
use super::widgets::{self, Style};
use super::{Ctx, Dest, Nav, fmt_thousands};
use crate::audio::Sfx;
use crate::content::{self, ItemKind, copy};
use crate::economy;
use crate::render::{self, Align, icons, palette as pal, v2};

/// Focus layout: PLAY / 3 rows of 2 / QUIT.
const ROWS: [usize; 5] = [1, 2, 2, 2, 1];
const BACK_AGAIN: &str = "Tap Back again to exit";

#[derive(Default)]
pub struct MainMenu {
    focus: usize,
    /// Time until which a second Back quits.
    back_armed_until: f32,
}

fn rects() -> [Rect; 8] {
    let cell = |col: f32, row: f32| Rect::new(22.0 + col * 224.0, 418.0 + row * 66.0, 212.0, 56.0);
    [
        Rect::new(60.0, 340.0, 360.0, 58.0),
        cell(0.0, 0.0),
        cell(1.0, 0.0),
        cell(0.0, 1.0),
        cell(1.0, 1.0),
        cell(0.0, 2.0),
        cell(1.0, 2.0),
        Rect::new(134.0, 630.0, 212.0, 48.0),
    ]
}

fn dest(i: usize) -> Nav {
    match i {
        0 => Nav::To(Dest::NewRun),
        1 => Nav::To(Dest::CharSelect),
        2 => Nav::To(Dest::Gacha),
        3 => Nav::To(Dest::Wardrobe),
        4 => Nav::To(Dest::Jukebox),
        5 => Nav::To(Dest::Achievements),
        6 => Nav::To(Dest::Settings { from_pause: false }),
        _ => Nav::Quit,
    }
}

impl MainMenu {
    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
        let keys = cx.input.keys;
        if keys.back {
            if cx.time < self.back_armed_until {
                return Nav::Quit;
            }
            self.back_armed_until = cx.time + 2.0;
            cx.toasts.push(BACK_AGAIN, pal::MUTED);
        }
        if let Some(d) = keys.dir() {
            let f = grid_nav(&ROWS, self.focus, d);
            if f != self.focus {
                self.focus = f;
                cx.sfx(Sfx::UiMove);
            }
        }
        let mut nav = Nav::Stay;
        if keys.confirm() {
            nav = dest(self.focus);
        }
        if let Some(i) = self.draw(cx) {
            self.focus = i;
            nav = dest(i);
        }
        if nav != Nav::Stay {
            cx.sfx(Sfx::UiConfirm);
        }
        nav
    }

    /// Draws the menu; returns a tapped item.
    fn draw(&self, cx: &Ctx) -> Option<usize> {
        widgets::screen_bg(cx);
        let f = &cx.fonts;
        let bar = Rect::new(0.0, 0.0, render::LOGICAL_W, 36.0);
        render::fill_rect(bar, pal::with_alpha(pal::PAPER, 0.9));
        render::fill_rect(Rect::new(0.0, 36.0, 480.0, 2.0), pal::CARD_SHADOW);
        let s = &cx.save;
        render::shard_icon(v2(22.0, 18.0), 14.0);
        let shards = format!("SHARDS: {}", fmt_thousands(s.shards));
        render::draw_text(
            &f.bold,
            &shards,
            16.0,
            v2(34.0, 12.0),
            pal::SHARD,
            Align::Left,
            None,
        );
        let sparks = format!("SPARKS: {}", fmt_thousands(s.sparks));
        render::draw_text(
            &f.bold,
            &sparks,
            16.0,
            v2(466.0, 12.0),
            pal::RARITY_A,
            Align::Right,
            None,
        );

        render::draw_text(
            &f.bold,
            copy::TITLE,
            34.0,
            v2(240.0, 66.0),
            pal::INK,
            Align::Center,
            Some((pal::CARD_SHADOW, 2.0)),
        );
        render::draw_text(
            &f.regular,
            copy::SUBTITLE,
            13.0,
            v2(240.0, 112.0),
            pal::MUTED,
            Align::Center,
            None,
        );
        widgets::bouncing_chibi(
            &s.equipped_character,
            &s.equipped_hat,
            &s.equipped_platform,
            v2(240.0, 292.0),
            2.0,
            cx.time,
        );

        let owned = content::items_of_kind(ItemKind::Character)
            .filter(|d| s.is_unlocked(d.id))
            .count();
        let total = content::items_of_kind(ItemKind::Character).count();
        let can_pull = s.shards >= economy::SINGLE_PULL_PRICE;
        let labels = [
            copy::MENU_ITEMS[0].to_string(),
            format!("{} {owned}/{total}", copy::MENU_ITEMS[1]),
            copy::MENU_ITEMS[2].to_string(),
            copy::MENU_ITEMS[3].to_string(),
            copy::MENU_ITEMS[4].to_string(),
            copy::MENU_ITEMS[5].to_string(),
            copy::MENU_ITEMS[6].to_string(),
            copy::MENU_ITEMS[7].to_string(),
        ];
        let mut hit = None;
        for (i, r) in rects().into_iter().enumerate() {
            let style = match i {
                0 => Style::Primary,
                2 if can_pull => Style::Gold,
                _ => Style::Normal,
            };
            let size = if i == 0 { 22.0 } else { 16.0 };
            if widgets::button_ex(cx, r, &labels[i], size, style, i == self.focus, false) {
                hit = Some(i);
            }
        }
        if can_pull {
            let r = rects()[2];
            icons::notification_dot(v2(r.x + r.w - 10.0, r.y + 10.0), 12.0, pal::DANGER, cx.time);
        }

        let best = format!("BEST: {}m", fmt_thousands(s.best_height_m));
        render::draw_text(
            &f.bold,
            &best,
            13.0,
            v2(18.0, 744.0),
            pal::INK,
            Align::Left,
            None,
        );
        render::draw_text(
            &f.bold,
            "TAP, OR ARROWS AND ENTER",
            11.0,
            v2(462.0, 746.0),
            pal::MUTED,
            Align::Right,
            None,
        );
        hit
    }
}
