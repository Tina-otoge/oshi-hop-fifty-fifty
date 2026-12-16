//! Character Select (DESIGN §5.2, §13.5): live preview stage + 2x4 portrait cards.
//! Tapping/confirming an unlocked card equips it; locked cards browse at full art + buzz.

use macroquad::math::Rect;

use super::nav::grid_nav;
use super::widgets;
use super::{Ctx, Dest, Nav, item_rarity, lock_text, rarity_char};
use crate::audio::Sfx;
use crate::content::{self, CHARACTERS};
use crate::render::{self, Align, Pose, palette as pal, v2};
use crate::save::SaveData;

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

/// Locked cards can be browsed but never equipped.
fn can_equip(save: &SaveData, id: &str) -> bool {
    save.is_unlocked(id)
}

const LOCK_LABEL: &str = "LOCKED";

/// Stage button cycling the focused character's unlocked outfits.
const OUTFIT_BTN: Rect = Rect {
    x: 348.0,
    y: 210.0,
    w: 112.0,
    h: 26.0,
};

fn lock_badge_width(cx: &Ctx) -> f32 {
    render::text_width(&cx.fonts.bold, LOCK_LABEL, 11.0) + 25.0
}

/// Dark "LOCKED" pill with the drawn padlock, left edge at `x`.
fn draw_lock_badge(cx: &Ctx, x: f32, y: f32) -> Rect {
    let r = Rect::new(x, y, lock_badge_width(cx), 18.0);
    render::pill(r, pal::INK, Some((pal::DANGER, 1.5)));
    render::icons::padlock(v2(r.x + 10.0, r.y + 9.0), 14.0, pal::CARD_SHADOW);
    render::draw_text(
        &cx.fonts.bold,
        LOCK_LABEL,
        11.0,
        v2(r.x + 18.0, r.y + 5.0),
        pal::WHITE,
        Align::Left,
        None,
    );
    r
}

impl CharSelect {
    /// QA capture (`--shot-screen char_select_locked`): focus a character the save lacks.
    pub fn focus_locked(&mut self, save: &SaveData) {
        self.init = true;
        if let Some(i) = CHARACTERS.iter().position(|c| !can_equip(save, c.id)) {
            self.focus = i;
        }
    }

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
            let id = CHARACTERS[self.focus].id;
            if can_equip(&cx.save, id) {
                cx.try_equip(id);
            } else {
                cx.sfx(Sfx::UiDenied);
            }
        }
        let focus_id = CHARACTERS[self.focus].id;
        if can_equip(&cx.save, focus_id)
            && cx.save.max_outfit(focus_id) > 0
            && cx.input.pointer.tapped(OUTFIT_BTN)
        {
            cx.save.cycle_outfit(focus_id);
            cx.sfx(Sfx::UiConfirm);
            cx.persist();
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
        let mut pose = Pose::new(v2(rr.x + 52.0, rr.y + 80.0));
        pose.scale = v2(1.25, 1.25);
        pose.time = cx.time + i as f32 * 0.4;
        render::draw_character_outfit(c.id, "none", cx.save.character_outfit(c.id), &pose);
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
        } else if !unlocked {
            draw_lock_badge(cx, rr.x + rr.w - 6.0 - lock_badge_width(cx), rr.y + 6.0);
        }
        if unlocked {
            let lv = format!("LV {}", cx.save.character_level(c.id));
            render::draw_text(
                &cx.fonts.bold,
                &lv,
                10.0,
                v2(rr.x + 6.0, rr.y + rr.h - 8.0),
                pal::MUTED,
                Align::Left,
                None,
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
        render::draw_character_outfit(c.id, hat, cx.save.character_outfit(c.id), &pose);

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
        match def.and_then(item_rarity) {
            Some(r) => {
                let rank = rarity_char(r);
                render::icons::rank_badge(&f.bold, v2(205.0, 119.0), 18.0, rank, cx.time);
                render::draw_text(
                    &f.bold,
                    &format!("{rank}-RANK"),
                    11.0,
                    v2(220.0, 113.0),
                    render::rarity_color(rank),
                    Align::Left,
                    None,
                );
            }
            None => {
                widgets::tag(
                    cx,
                    "STARTER",
                    v2(196.0, 110.0),
                    pal::MINT_LIGHT,
                    pal::INK,
                    Align::Left,
                );
            }
        }
        render::draw_text(
            &f.bold,
            c.perk_name,
            16.0,
            v2(196.0, 140.0),
            pal::MONEY,
            Align::Left,
            None,
        );
        // Level pips (top-right of the stage) + next unlock.
        if unlocked {
            let level = cx.save.character_level(c.id);
            for i in 0..content::MAX_CHARACTER_LEVEL {
                let filled = i < level;
                let cpos = v2(398.0 + i as f32 * 15.0, 78.0);
                if filled {
                    render::circle(cpos, 5.0, pal::MINT, Some((pal::INK, 1.2)));
                } else {
                    render::circle(cpos, 5.0, pal::CARD, Some((pal::CARD_SHADOW, 1.6)));
                }
            }
            let lv = format!("LV {level}/{}", content::MAX_CHARACTER_LEVEL);
            render::draw_text(
                &f.bold,
                &lv,
                10.0,
                v2(460.0, 92.0),
                pal::INK,
                Align::Right,
                None,
            );
            if level < content::MAX_CHARACTER_LEVEL {
                let next = content::unlock_at(level + 1);
                if !next.is_empty() {
                    let t = format!("LV{} {}", level + 1, next);
                    render::draw_text(
                        &f.regular,
                        &t,
                        10.0,
                        v2(460.0, 104.0),
                        pal::MUTED,
                        Align::Right,
                        None,
                    );
                }
            }
            if level >= content::SKILL_LEVEL {
                widgets::tag(
                    cx,
                    "SKILL ON",
                    v2(460.0, 112.0),
                    pal::MINT_LIGHT,
                    pal::INK,
                    Align::Right,
                );
            }
        }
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

        if unlocked && cx.save.max_outfit(c.id) > 0 {
            let label = format!("OUTFIT {}", cx.save.character_outfit(c.id) + 1);
            render::pill(OUTFIT_BTN, pal::INK, Some((pal::MINT, 1.5)));
            render::draw_text(
                &f.bold,
                &label,
                12.0,
                v2(OUTFIT_BTN.x + OUTFIT_BTN.w / 2.0, OUTFIT_BTN.y + 6.0),
                pal::WHITE,
                Align::Center,
                None,
            );
        }
        if !unlocked {
            let how = def.map_or("", lock_text);
            let how = how.strip_prefix("LOCKED - ").unwrap_or(how);
            let bw = lock_badge_width(cx);
            let tw = render::text_width(&f.bold, how, 13.0);
            let start = 240.0 - (bw + 8.0 + tw) / 2.0;
            draw_lock_badge(cx, start, 502.0);
            render::draw_text(
                &f.bold,
                how,
                13.0,
                v2(start + bw + 8.0, 506.0),
                pal::DANGER,
                Align::Left,
                None,
            );
        } else {
            let status = if cx.save.equipped_character == c.id {
                "EQUIPPED - ready to go live"
            } else {
                "TAP OR ENTER TO EQUIP"
            };
            render::draw_text(
                &f.bold,
                status,
                13.0,
                v2(240.0, 506.0),
                pal::MUTED,
                Align::Center,
                None,
            );
        }
        if let Some(d) = def {
            let mut y = 532.0;
            for line in render::wrap_text(&f.regular, d.blurb, 13.0, 420.0) {
                super::caption(f, &line, 240.0, y);
                y += 18.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_owned_characters_can_equip() {
        let save = SaveData::default();
        assert!(can_equip(&save, "mochi_tan"));
        assert!(!can_equip(&save, "twin_wan"));
        assert!(!can_equip(&save, "racco"));
    }
}
