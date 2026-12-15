//! Character Select (DESIGN §5.2, §13.5): live preview stage + 2x4 portrait cards.
//! Tapping/confirming an unlocked card equips it; locked cards preview + buzz.

use macroquad::math::Rect;

use super::nav::grid_nav;
use super::widgets;
use super::{Ctx, Dest, Nav, item_rarity, lock_text, rarity_char};
use crate::audio::Sfx;
use crate::content::{self, CHARACTERS};
use crate::render::{self, Align, Pose, palette as pal, v2};

const ROWS: [usize; 2] = [4, 4];

#[derive(Default)]
pub struct CharSelect {
    focus: usize,
    init: bool,
}

fn card_rect(i: usize) -> Rect {
    let (col, row) = ((i % 4) as f32, (i / 4) as f32);
    Rect::new(14.0 + col * 116.0, 262.0 + row * 116.0, 104.0, 104.0)
}

impl CharSelect {
    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
        if !self.init {
            self.init = true;
            self.focus = CHARACTERS
                .iter()
                .position(|c| c.id == cx.save.equipped_character)
                .unwrap_or(0);
        }
        let keys = cx.input.keys;
        if keys.back {
            return Nav::To(Dest::MainMenu);
        }
        if let Some(d) = keys.dir() {
            let f = grid_nav(&ROWS, self.focus, d);
            if f != self.focus {
                self.focus = f;
                cx.sfx(Sfx::UiMove);
            }
        }
        let mut activate = keys.confirm();
        widgets::screen_bg(cx);
        for i in 0..CHARACTERS.len() {
            if self.draw_card(cx, i) {
                self.focus = i;
                activate = true;
            }
        }
        if activate {
            cx.try_equip(CHARACTERS[self.focus].id);
        }
        self.draw_stage(cx);
        if widgets::back_button(cx) {
            return Nav::To(Dest::MainMenu);
        }
        Nav::Stay
    }

    /// Draws one portrait card; returns true when tapped.
    fn draw_card(&self, cx: &Ctx, i: usize) -> bool {
        let c = &CHARACTERS[i];
        let r = card_rect(i);
        let p = &cx.input.pointer;
        let held = p.held(r);
        let rr = Rect::new(r.x, r.y + if held { 2.0 } else { 0.0 }, r.w, r.h);
        let unlocked = cx.save.is_unlocked(c.id);
        let def = content::item(c.id);
        let rank = def.and_then(item_rarity).map(rarity_char);
        let border = rank.map_or(pal::INK, render::rarity_color);
        let fill = if unlocked { pal::CARD } else { pal::LOCKED };
        render::panel_colored(rr, fill, border);
        if unlocked {
            let mut pose = Pose::new(v2(rr.x + 52.0, rr.y + 80.0));
            pose.scale = v2(1.25, 1.25);
            pose.time = cx.time + i as f32 * 0.4;
            render::draw_character(c.id, "none", &pose);
        } else {
            let q = Rect::new(rr.x, rr.y + 10.0, rr.w, 60.0);
            render::text_in_rect(&cx.fonts.bold, "?", 34.0, q, pal::MUTED);
        }
        let tc = if unlocked { pal::INK } else { pal::CARD_SHADOW };
        render::draw_text(
            &cx.fonts.bold,
            c.name,
            11.0,
            v2(rr.x + 52.0, rr.y + 86.0),
            tc,
            Align::Center,
            None,
        );
        if cx.save.equipped_character == c.id {
            widgets::tag(
                cx,
                "ON",
                v2(rr.x + rr.w - 6.0, rr.y + 6.0),
                pal::MINT,
                pal::INK,
                Align::Right,
            );
        }
        if i == self.focus {
            widgets::focus_ring(rr, cx.time);
        }
        p.tapped(r)
    }

    fn draw_stage(&self, cx: &Ctx) {
        let c = &CHARACTERS[self.focus];
        let unlocked = cx.save.is_unlocked(c.id);
        let stage = Rect::new(12.0, 64.0, 456.0, 180.0);
        render::panel(stage);
        let mut pose = Pose::new(v2(100.0, 210.0 - ((cx.time * 3.5).sin().abs() * 18.0)));
        pose.scale = v2(2.0, 2.0);
        pose.time = cx.time;
        pose.rising = true;
        if !unlocked {
            pose.alpha = 0.3;
        }
        render::draw_platform(
            render::PlatformLook::SketchPad,
            &cx.save.equipped_platform,
            v2(100.0, 217.0),
            96.0,
            cx.time,
        );
        let hat = if cx.save.equipped_character == c.id {
            cx.save.equipped_hat.as_str()
        } else {
            "none"
        };
        render::draw_character(c.id, hat, &pose);

        let f = &cx.fonts;
        render::draw_text(
            &f.bold,
            c.name,
            22.0,
            v2(196.0, 80.0),
            pal::INK,
            Align::Left,
            None,
        );
        let def = content::item(c.id);
        let label = match def.and_then(item_rarity) {
            Some(r) => format!("{}-RANK", rarity_char(r)),
            None => "STARTER".to_string(),
        };
        let fill = def
            .and_then(item_rarity)
            .map_or(pal::MINT_LIGHT, |r| render::rarity_color(rarity_char(r)));
        widgets::tag(cx, &label, v2(196.0, 110.0), fill, pal::INK, Align::Left);
        render::draw_text(
            &f.bold,
            c.perk_name,
            16.0,
            v2(196.0, 140.0),
            pal::SHARD,
            Align::Left,
            None,
        );
        let mut y = 162.0;
        for line in render::wrap_text(&f.regular, c.perk_desc, 13.0, 260.0) {
            render::draw_text(
                &f.regular,
                &line,
                13.0,
                v2(196.0, y),
                pal::INK,
                Align::Left,
                None,
            );
            y += 17.0;
        }

        let status = if !unlocked {
            def.map_or("", lock_text)
        } else if cx.save.equipped_character == c.id {
            "EQUIPPED - ready to go live"
        } else {
            "TAP OR ENTER TO EQUIP"
        };
        let col = if unlocked { pal::MUTED } else { pal::DANGER };
        render::draw_text(
            &f.bold,
            status,
            13.0,
            v2(240.0, 506.0),
            col,
            Align::Center,
            None,
        );
        if let Some(d) = def {
            let mut y = 532.0;
            for line in render::wrap_text(&f.regular, d.blurb, 13.0, 420.0) {
                super::caption(f, &line, 240.0, y);
                y += 18.0;
            }
        }
    }
}
