//! Spark Exchange Shop tab (DESIGN §3.3, §13.5): scrollable rows with direct-buy currency
//! pills. A tap buys immediately (drags never buy); failures flash red + `ui_denied`.

use macroquad::math::Rect;

use super::super::nav::wrap;
use super::super::widgets::{self, Style};
use super::super::{Ctx, Scroll, rarity_char};
use super::{item_icon, kind_label};
use crate::audio::Sfx;
use crate::content::{self, ItemDef, ItemKind, Rarity, Source, copy};
use crate::economy::{self, Currency, ShopError};
use crate::render::{self, Align, palette as pal, v2};

const VIEW: Rect = Rect {
    x: 0.0,
    y: 124.0,
    w: 480.0,
    h: 648.0,
};
const ROW_H: f32 = 60.0;
const GAP: f32 = 8.0;
/// Space above the first row for the "everything owned" banner.
const LIST_TOP: f32 = 8.0;

#[derive(Default)]
pub struct Shop {
    focus: usize,
    /// 0 = sparks pill, 1 = shards pill.
    col: usize,
    scroll: Scroll,
    /// (row, seconds left) of a red "can't afford" flash.
    deny: Option<(usize, f32)>,
}

/// Gacha-eligible items, S first, then A, then B (table order within a tier).
pub fn shop_items() -> Vec<&'static ItemDef> {
    let mut v: Vec<&'static ItemDef> = Vec::new();
    for r in [Rarity::S, Rarity::A, Rarity::B] {
        v.extend(content::gacha_pool(r));
    }
    v
}

fn pills(def: &ItemDef, row: Rect) -> Vec<(Currency, u32, Rect)> {
    let mut out = Vec::new();
    let mut x = row.x + row.w - 92.0;
    for cur in [Currency::Shards, Currency::Sparks] {
        if let Some(p) = economy::price(def.id, cur) {
            out.push((cur, p, Rect::new(x, row.y + 6.0, 84.0, 48.0)));
            x -= 92.0;
        }
    }
    out.reverse();
    out
}

impl Shop {
    fn buy(&mut self, cx: &mut Ctx, i: usize, def: &ItemDef, cur: Currency) {
        match economy::buy(&mut cx.save, def.id, cur) {
            Ok(()) => {
                cx.sfx(Sfx::UiConfirm);
                cx.persist();
                cx.toasts.push(format!("UNLOCKED: {}", def.name), pal::MINT);
            }
            Err(e) => {
                cx.sfx(Sfx::UiDenied);
                self.deny = Some((i, 0.45));
                if e == ShopError::CantAfford && cur == Currency::Shards {
                    cx.toasts.push(copy::NOT_ENOUGH_SHARDS, pal::DANGER);
                }
            }
        }
    }

    pub fn frame(&mut self, cx: &mut Ctx) {
        let items = shop_items();
        let n = items.len();
        let all_owned = items.iter().all(|d| cx.save.is_unlocked(d.id));
        let top = if all_owned { LIST_TOP + 40.0 } else { LIST_TOP };
        let keys = cx.input.keys;
        if keys.up || keys.down {
            self.focus = wrap(self.focus, n, if keys.up { -1 } else { 1 });
            let y = top + self.focus as f32 * (ROW_H + GAP);
            self.scroll.ensure_visible(y, ROW_H, VIEW.h);
            cx.sfx(Sfx::UiMove);
        }
        if keys.left || keys.right {
            self.col = 1 - self.col.min(1);
            cx.sfx(Sfx::UiMove);
        }
        if keys.confirm() && n > 0 {
            let def = items[self.focus];
            let options = pills(def, Rect::new(0.0, 0.0, 444.0, ROW_H));
            if let Some(&(cur, _, _)) = options.get(self.col.min(options.len().saturating_sub(1))) {
                self.buy(cx, self.focus, def, cur);
            }
        }
        if let Some((_, t)) = &mut self.deny {
            *t -= cx.dt;
            if *t <= 0.0 {
                self.deny = None;
            }
        }
        let content_h = top + n as f32 * (ROW_H + GAP);
        let (input, dt) = (cx.input, cx.dt);
        self.scroll.update(&input, VIEW, content_h, dt);

        if all_owned {
            let y = VIEW.y + LIST_TOP + 8.0 - self.scroll.offset;
            render::draw_text(
                &cx.fonts.bold,
                copy::ALL_OWNED,
                13.0,
                v2(240.0, y),
                pal::RARITY_S,
                Align::Center,
                Some((pal::INK, 1.5)),
            );
        }
        let mut action = None;
        for (i, def) in items.iter().enumerate() {
            let y = VIEW.y + top + i as f32 * (ROW_H + GAP) - self.scroll.offset;
            if y + ROW_H < VIEW.y || y > VIEW.y + VIEW.h {
                continue;
            }
            let r = Rect::new(18.0, y, 444.0, ROW_H);
            if let Some(cur) = self.draw_row(cx, i, def, r)
                && VIEW.contains(cx.input.pointer.pos)
            {
                action = Some((i, cur));
            }
        }
        widgets::mask_outside(VIEW);
        widgets::scrollbar(VIEW, self.scroll.offset, content_h);
        if let Some((i, cur)) = action {
            self.focus = i;
            self.col = if cur == Currency::Sparks { 0 } else { 1 };
            self.buy(cx, i, items[i], cur);
        }
    }

    /// Draws a row; returns the currency pill tapped.
    fn draw_row(&self, cx: &Ctx, i: usize, def: &ItemDef, r: Rect) -> Option<Currency> {
        let owned = cx.save.is_unlocked(def.id);
        let rank = match def.source {
            Source::Gacha(r) => r,
            _ => Rarity::B,
        };
        let color = render::rarity_color(rarity_char(rank));
        let denied = matches!(self.deny, Some((row, _)) if row == i);
        let fill = if denied {
            pal::rgb(0xFECDD3)
        } else if owned {
            pal::rgb(0xF1F5F9)
        } else {
            pal::CARD
        };
        render::panel_colored(r, fill, color);
        item_icon(def, v2(r.x + 30.0, r.y + 30.0), 0.8, cx.time);
        let f = &cx.fonts;
        let tc = if owned { pal::MUTED } else { pal::INK };
        let name_w = if owned { 260.0 } else { 160.0 };
        let name = render::wrap_text(&f.bold, def.name, 13.0, name_w);
        let mut y = r.y + 12.0;
        for line in name.iter().take(2) {
            render::draw_text(
                &f.bold,
                line,
                13.0,
                v2(r.x + 60.0, y),
                tc,
                Align::Left,
                None,
            );
            y += 16.0;
        }
        let sub = if def.kind == ItemKind::Background {
            format!("Background - {}", def.blurb)
        } else {
            format!("{}-RANK {}", rarity_char(rank), kind_label(def.kind))
        };
        render::draw_text(
            &f.bold,
            &sub,
            11.0,
            v2(r.x + 60.0, r.y + 44.0),
            color,
            Align::Left,
            None,
        );
        if i == self.focus {
            widgets::focus_ring(r, cx.time);
        }
        if owned {
            widgets::tag_icon(
                cx,
                &|c, s, col| render::icons::check(c, s, col),
                "OWNED",
                v2(r.x + r.w - 12.0, r.y + 21.0),
                pal::MINT,
                pal::INK,
                Align::Right,
            );
            return None;
        }
        let mut hit = None;
        let options = pills(def, r);
        for (k, &(cur, price, pr)) in options.iter().enumerate() {
            let label = match cur {
                Currency::Sparks => format!("{price} SPK"),
                Currency::Shards => format!("{price} SHD"),
            };
            let afford = match cur {
                Currency::Sparks => cx.save.sparks >= price,
                Currency::Shards => cx.save.shards >= price,
            };
            let style = if afford { Style::Gold } else { Style::Disabled };
            let focused = i == self.focus && k == self.col.min(options.len() - 1);
            if widgets::button_ex(cx, pr, &label, 13.0, style, focused, true) {
                hit = Some(cur);
            }
        }
        hit
    }
}
