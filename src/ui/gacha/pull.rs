//! Pull overlay (DESIGN §6.3): indigo sky fade, meteor streak, gold meteor for the
//! 50/50 slot, flash, then 1 big card or a 2x5 grid flipping open. Space/Enter/tap/Back
//! skips the meteor, completes the flips, then closes.

use macroquad::math::Rect;

use super::super::widgets::{self, Style};
use super::super::{Ctx, origin_color};
use super::{item_icon, kind_label, result_line};
use crate::audio::Sfx;
use crate::content::{self, ItemKind, copy};
use crate::economy::PullResult;
use crate::render::{self, Align, palette as pal, v2};

const FADE: f32 = 0.18;
const METEOR: f32 = 0.65;
const FLASH: f32 = 0.12;
const STAGGER: f32 = 0.07;
const FLIP: f32 = 0.22;
const REVEAL: f32 = FADE + METEOR;
/// The reveal stays centered on the taller canvas.
const DY: f32 = render::EXTRA_H / 2.0;
const CONTINUE: Rect = Rect {
    x: 130.0,
    y: 700.0 + DY,
    w: 220.0,
    h: 50.0,
};

pub struct PullAnim {
    results: Vec<PullResult>,
    /// Index of the 50/50 card (the oshi banner's 10th pull), if any.
    drama: Option<usize>,
    t: f32,
    started: bool,
    revealed: bool,
}

impl PullAnim {
    pub fn new(results: Vec<PullResult>) -> PullAnim {
        let drama = results.iter().position(|r| r.fifty_fifty.is_some());
        PullAnim {
            results,
            drama,
            t: 0.0,
            started: false,
            revealed: false,
        }
    }

    fn flips_done_at(&self) -> f32 {
        REVEAL + FLASH + STAGGER * self.results.len().saturating_sub(1) as f32 + FLIP
    }

    /// Advance + draw. Returns true when the overlay should close.
    pub fn frame(&mut self, cx: &mut Ctx) -> bool {
        if !self.started {
            self.started = true;
            cx.sfx(Sfx::GachaMeteor);
        }
        let keys = cx.input.keys;
        let skip = keys.confirm() || keys.back || cx.input.pointer.tapped_anywhere();
        self.t += cx.dt;
        let done = self.flips_done_at();
        let mut close = false;
        if skip {
            if self.t < REVEAL {
                self.t = REVEAL;
            } else if self.t < done {
                self.t = done;
            } else {
                close = true;
            }
        }
        if !self.revealed && self.t >= REVEAL {
            self.revealed = true;
            cx.sfx(Sfx::GachaB);
            if let Some(i) = self.drama {
                cx.sfx(if self.results[i].fifty_fifty == Some(false) {
                    Sfx::GachaA
                } else {
                    Sfx::GachaS
                });
                cx.shake.trigger(6.0, 0.22);
            }
        }
        self.draw(cx);
        if self.t >= done && widgets::button(cx, CONTINUE, "CONTINUE", Style::Gold, true) {
            close = true;
        }
        if close {
            cx.sfx(Sfx::UiConfirm);
            cx.input.pointer.consume();
        }
        close
    }

    /// Gold for a won or guaranteed 50/50, violet for a lost one, ink for everything else.
    fn drama_color(&self) -> macroquad::color::Color {
        match self.drama.map(|i| &self.results[i]) {
            Some(r) if r.guaranteed || r.fifty_fifty == Some(true) => pal::GOLD,
            Some(_) => pal::ORIGIN_PARODY,
            None => pal::INK,
        }
    }

    fn draw(&self, cx: &Ctx) {
        let color = self.drama_color();
        let sky = (self.t / FADE).clamp(0.0, 1.0);
        let full = Rect::new(0.0, 0.0, render::LOGICAL_W, render::LOGICAL_H);
        render::fill_rect(full, pal::with_alpha(pal::GACHA_SKY, sky));
        for i in 0..30u32 {
            let x = ((i * 97 + 13) % 480) as f32;
            let y = ((i * 211 + 41) % render::LOGICAL_H as u32) as f32;
            let tw = 0.4 + 0.6 * (cx.time * 2.0 + i as f32).sin().abs();
            render::circle(v2(x, y), 1.3, pal::with_alpha(pal::WHITE, tw * sky), None);
        }
        if self.t < REVEAL {
            let (a, b, tail) = if self.drama.is_some() {
                (v2(40.0, 80.0 + DY), v2(240.0, 380.0 + DY), 20)
            } else {
                (v2(40.0, 540.0 + DY), v2(240.0, 320.0 + DY), 9)
            };
            let k = ((self.t - FADE) / METEOR).clamp(0.0, 1.0);
            let head = a + (b - a) * k;
            for i in 0..tail {
                let back = i as f32 * 0.035;
                let p = a + (b - a) * (k - back).max(0.0);
                let fade = 1.0 - i as f32 / tail as f32;
                render::circle(
                    p,
                    9.0 * fade + 1.0,
                    pal::with_alpha(color, 0.8 * fade),
                    None,
                );
            }
            if k > 0.0 {
                render::circle(head, 12.0, pal::WHITE, Some((color, 4.0)));
            }
            return;
        }
        let since = self.t - REVEAL;
        if since < FLASH {
            let a = 1.0 - since / FLASH;
            let c = pal::lerp(pal::WHITE, color, 0.3);
            render::fill_rect(full, pal::with_alpha(c, a));
        }
        if self.results.len() == 1 {
            self.draw_card(cx, 0, Rect::new(110.0, 150.0 + DY, 260.0, 320.0), true);
        } else {
            for i in 0..self.results.len() {
                let (col, row) = ((i % 5) as f32, (i / 5) as f32);
                let r = Rect::new(14.0 + col * 92.0, 160.0 + DY + row * 140.0, 84.0, 132.0);
                self.draw_card(cx, i, r, false);
            }
        }
        if self.t >= self.flips_done_at() {
            self.draw_summary(cx);
        }
    }

    fn draw_card(&self, cx: &Ctx, i: usize, r: Rect, big: bool) {
        let res = &self.results[i];
        let drama = self.drama == Some(i);
        let color = if drama {
            self.drama_color()
        } else {
            content::item(res.item_id).map_or(pal::INK, origin_color)
        };
        let start = REVEAL + FLASH + STAGGER * i as f32;
        let k = ((self.t - start) / FLIP).clamp(0.0, 1.0);
        let face = k >= 0.5;
        let sx = (k * std::f32::consts::PI).cos().abs().max(0.04);
        let w = r.w * sx;
        let rr = Rect::new(r.x + (r.w - w) / 2.0, r.y, w, r.h);
        if !face {
            render::panel_colored(rr, pal::rgb(0x1E1B2E), color);
            render::icons::sealed_card(
                v2(rr.x + rr.w / 2.0, rr.y + rr.h / 2.0),
                rr.h * 0.55,
                color,
                cx.time,
            );
            return;
        }
        let fill = if drama { pal::rgb(0xFFFBEB) } else { pal::CARD };
        render::panel_colored(rr, fill, color);
        render::rounded_rect(
            rr,
            10.0,
            pal::with_alpha(pal::WHITE, 0.0),
            Some((color, if big { 5.0 } else { 3.0 })),
        );
        let Some(def) = content::item(res.item_id) else {
            return;
        };
        let f = &cx.fonts;
        let cxp = r.x + r.w / 2.0;
        let (icon_y, scale, name_size) = if big {
            (r.y + 120.0, 2.4, 22.0)
        } else {
            (r.y + 52.0, 0.9, 11.0)
        };
        item_icon(def, "none", v2(cxp, icon_y), scale, cx.time);
        let ny = if big { r.y + 200.0 } else { r.y + 80.0 };
        let max_w = r.w - 10.0;
        let mut y = ny;
        for line in render::wrap_text(&f.bold, content::item_name(def), name_size, max_w)
            .iter()
            .take(2)
        {
            render::draw_text(
                &f.bold,
                line,
                name_size,
                v2(cxp, y),
                pal::INK,
                Align::Center,
                None,
            );
            y += name_size + 3.0;
        }
        if big {
            let sub = kind_label(def.kind);
            render::draw_text(
                &f.bold,
                sub,
                13.0,
                v2(cxp, y + 4.0),
                color,
                Align::Center,
                Some((pal::INK, 1.0)),
            );
            if def.kind == ItemKind::Background && res.is_new {
                render::draw_text(
                    &f.regular,
                    copy::gacha_line("new_background"),
                    11.0,
                    v2(cxp, y + 22.0),
                    pal::MUTED,
                    Align::Center,
                    None,
                );
            }
        }
        let tag_y = if big {
            r.y + r.h - 34.0
        } else {
            r.y + r.h - 22.0
        };
        if res.is_new {
            widgets::tag(
                cx,
                "NEW!",
                v2(cxp, tag_y),
                pal::MONEY,
                pal::WHITE,
                Align::Center,
            );
        } else if res.level_up == Some(crate::content::SIGNATURE_COPIES) {
            widgets::tag(
                cx,
                "LV.5",
                v2(cxp, tag_y),
                pal::ORIGIN_SIGNATURE,
                pal::WHITE,
                Align::Center,
            );
        } else if let Some(lv) = res.level_up {
            let t = format!("LV {lv}");
            widgets::tag(cx, &t, v2(cxp, tag_y), pal::MINT, pal::INK, Align::Center);
        } else {
            widgets::tag(
                cx,
                "DUPE",
                v2(cxp, tag_y),
                pal::MUTED,
                pal::WHITE,
                Align::Center,
            );
        }
    }

    fn draw_summary(&self, cx: &Ctx) {
        let f = &cx.fonts;
        let color = self.drama_color();
        let y = DY
            + if self.results.len() == 1 {
                500.0
            } else {
                450.0
            };
        let line = result_line(&self.results);
        for (i, l) in render::wrap_text(&f.bold, line, 16.0, 440.0)
            .iter()
            .enumerate()
        {
            render::draw_text(
                &f.bold,
                l,
                16.0,
                v2(240.0, y + i as f32 * 22.0),
                color,
                Align::Center,
                Some((pal::INK, 2.0)),
            );
        }
        let levels = self.results.iter().filter(|r| r.level_up.is_some()).count();
        let sig = self
            .results
            .iter()
            .find_map(|r| r.signature_unlocked.and_then(content::item));
        if let Some(hat) = sig {
            let line = super::super::signature_unlock_text(hat.id);
            render::draw_text(
                &f.bold,
                &line,
                14.0,
                v2(240.0, y + 56.0),
                pal::ORIGIN_SIGNATURE,
                Align::Center,
                Some((pal::WHITE, 1.5)),
            );
        }
        let next_y = if sig.is_some() { 24.0 } else { 0.0 };
        if levels > 0 {
            render::draw_text(
                &f.regular,
                copy::gacha_line("duplicate_level"),
                13.0,
                v2(240.0, y + 56.0 + next_y),
                pal::CARD_SHADOW,
                Align::Center,
                None,
            );
            let t = if levels == 1 {
                "+1 LEVEL".to_string()
            } else {
                format!("+{levels} LEVELS")
            };
            render::draw_text(
                &f.bold,
                &t,
                16.0,
                v2(240.0, y + 78.0 + next_y),
                pal::MINT,
                Align::Center,
                Some((pal::WHITE, 1.0)),
            );
        } else if self.results.iter().all(|r| !r.is_new) {
            super::super::caption(f, copy::gacha_line("duplicate"), 240.0, y + 56.0 + next_y);
        }
        render::draw_text(
            &f.bold,
            cx.hint("TAP ANYWHERE OR PRESS ENTER", "TAP ANYWHERE"),
            11.0,
            v2(240.0, 670.0 + DY),
            pal::CARD_SHADOW,
            Align::Center,
            None,
        );
    }
}
