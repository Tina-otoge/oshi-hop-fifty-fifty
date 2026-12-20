//! Character Select (DESIGN §5.2, §13.5): live preview stage + scrollable portrait grid.
//! Tapping/confirming an unlocked card equips it; locked cards browse at full art + buzz.

use macroquad::math::Rect;

use super::nav::grid_nav;
use super::widgets;
use super::{Ctx, Dest, Nav, Scroll, lock_text, obtained_text, origin_color};
use crate::audio::Sfx;
use crate::content::{self, characters};
use crate::render::{self, Align, Pose, palette as pal, v2};
use crate::save::SaveData;

const COLS: usize = 4;
const CARD: f32 = 104.0;
/// Card plus the gap to the next row/column.
const CELL: f32 = 116.0;
/// The status line sits between the stage panel and the grid.
const STATUS_Y: f32 = 254.0;
/// Flavor text under the archetype, inside the stage. It stops above the
/// OUTFIT pill (y 210), which a two-line blurb at this size never reaches.
const BLURB_Y: f32 = 164.0;
const BLURB_SIZE: f32 = 12.0;
const BLURB_LINE_H: f32 = 16.0;
const BLURB_W: f32 = 262.0;
/// Two stacked collection lines (OWNED, LV.MAX) between the status line and the grid.
const BARS_Y: f32 = 276.0;
const BAR_H: f32 = 16.0;
const BAR_GAP: f32 = 4.0;
const VIEW: Rect = Rect {
    x: 0.0,
    y: 318.0,
    w: 480.0,
    h: 472.0 + render::EXTRA_H,
};

#[derive(Default)]
pub struct CharSelect {
    focus: usize,
    scroll: Scroll,
    init: bool,
}

/// One entry per grid row, 4 cards each, last row partial.
fn rows(n: usize) -> Vec<usize> {
    let mut rows = vec![COLS; n / COLS];
    if !n.is_multiple_of(COLS) {
        rows.push(n % COLS);
    }
    rows
}

/// Content-space top of the focused card's row (scroll offset is separate).
fn grid_top(i: usize) -> f32 {
    (i / COLS) as f32 * CELL
}

fn grid_content_h(n: usize) -> f32 {
    rows(n).len() as f32 * CELL
}

fn card_rect(i: usize) -> Rect {
    let (col, row) = ((i % COLS) as f32, (i / COLS) as f32);
    Rect::new(14.0 + col * CELL, VIEW.y + row * CELL, CARD, CARD)
}

/// Locked cards can be browsed but never equipped.
fn can_equip(save: &SaveData, id: &str) -> bool {
    save.is_unlocked(id)
}

const LOCK_LABEL: &str = "LOCKED";

const OUTFIT_COUNT: u8 = 3;
const OUTFIT_BTN_W: f32 = 84.0;
const OUTFIT_BTN_GAP: f32 = 6.0;

/// Stage buttons, one per outfit, laid out under the blurb.
fn outfit_btn(i: u8) -> Rect {
    Rect::new(
        196.0 + f32::from(i) * (OUTFIT_BTN_W + OUTFIT_BTN_GAP),
        210.0,
        OUTFIT_BTN_W,
        26.0,
    )
}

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
    /// QA capture (`--screen-shot char_select_locked`): focus a character the save lacks.
    pub fn focus_locked(&mut self, save: &SaveData) {
        self.init = true;
        if let Some(i) = characters().iter().position(|c| !can_equip(save, c.id)) {
            self.focus = i;
        }
        self.scroll
            .ensure_visible(grid_top(self.focus), CARD, VIEW.h);
    }

    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
        if !self.init {
            self.init = true;
            self.focus = characters()
                .iter()
                .position(|c| c.id == cx.save.equipped_character)
                .unwrap_or(0);
            self.scroll
                .ensure_visible(grid_top(self.focus), CARD, VIEW.h);
        }
        let keys = cx.input.keys;
        if keys.back {
            return Nav::To(Dest::MainMenu);
        }
        let grid = rows(characters().len());
        if let Some(d) = keys.dir() {
            let f = grid_nav(&grid, self.focus, d);
            if f != self.focus {
                self.focus = f;
                self.scroll
                    .ensure_visible(grid_top(self.focus), CARD, VIEW.h);
                cx.sfx(Sfx::UiMove);
            }
        }
        let mut activate = keys.confirm();
        let content_h = grid_content_h(characters().len());
        let (input, dt) = (cx.input, cx.dt);
        self.scroll.update(&input, VIEW, content_h, dt);

        widgets::screen_bg(cx);
        for i in 0..characters().len() {
            let r = card_rect(i);
            let y = r.y - self.scroll.offset;
            if y + CARD < VIEW.y || y > VIEW.y + VIEW.h {
                continue;
            }
            if self.draw_card(cx, i, y) && VIEW.contains(cx.input.pointer.pos) {
                self.focus = i;
                activate = true;
                self.scroll.ensure_visible(grid_top(i), CARD, VIEW.h);
            }
        }
        widgets::mask_outside(VIEW);
        widgets::scrollbar(VIEW, self.scroll.offset, content_h);
        if activate {
            let id = characters()[self.focus].id;
            if can_equip(&cx.save, id) {
                cx.try_equip(id);
            } else {
                cx.sfx(Sfx::UiDenied);
            }
        }
        let focus_id = characters()[self.focus].id;
        if can_equip(&cx.save, focus_id) {
            for i in 0..OUTFIT_COUNT {
                if cx.input.pointer.tapped(outfit_btn(i)) {
                    if cx.save.set_outfit(focus_id, i) {
                        cx.sfx(Sfx::UiConfirm);
                        cx.persist();
                    } else {
                        cx.sfx(Sfx::UiDenied);
                    }
                }
            }
        }
        // The stage (panel plus its fixed lock/status and blurb lines) is
        // drawn over the paper mask above and below the grid viewport.
        self.draw_stage(cx);
        let ((own, total), (lv_max, _)) = super::character_collection(&cx.save);
        for (i, (label, cur)) in [("OWNED", own), ("LV.MAX", lv_max)].into_iter().enumerate() {
            let y = BARS_Y + i as f32 * (BAR_H + BAR_GAP);
            widgets::progress_line(cx, Rect::new(18.0, y, 444.0, BAR_H), label, cur, total);
        }
        if widgets::back_button(cx) {
            return Nav::To(Dest::MainMenu);
        }
        Nav::Stay
    }

    /// Draws one portrait card at view-space `top`; returns true when tapped.
    fn draw_card(&self, cx: &Ctx, i: usize, top: f32) -> bool {
        let c = &characters()[i];
        let r = Rect::new(card_rect(i).x, top, CARD, CARD);
        let p = &cx.input.pointer;
        let held = p.held_still(r);
        let rr = Rect::new(r.x, r.y + if held { 2.0 } else { 0.0 }, r.w, r.h);
        let unlocked = cx.save.is_unlocked(c.id);
        let def = content::item(c.id);
        let border = def.map_or(pal::INK, origin_color);
        let fill = if unlocked { pal::CARD } else { pal::LOCKED };
        render::panel_colored(rr, fill, border);
        let mut pose = Pose::new(v2(rr.x + 52.0, rr.y + 80.0));
        pose.scale = v2(1.25, 1.25);
        pose.time = cx.time + i as f32 * 0.4;
        render::draw_character_outfit(
            c.id,
            &cx.save.loadout(c.id).hat,
            cx.save.character_outfit(c.id),
            &pose,
        );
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
                v2(rr.x + 7.0, rr.y + 7.0),
                pal::MUTED,
                Align::Left,
                None,
            );
        }
        if i == self.focus {
            widgets::focus_ring(rr, cx.time);
        }
        p.tapped_still(r)
    }

    fn draw_stage(&self, cx: &Ctx) {
        let c = &characters()[self.focus];
        let unlocked = cx.save.is_unlocked(c.id);
        let stage = Rect::new(12.0, 64.0, 456.0, 180.0);
        render::panel(stage);
        let look = cx.save.loadout(c.id);
        let inner = Rect::new(stage.x + 3.0, stage.y + 3.0, stage.w - 6.0, stage.h - 6.0);
        let (_, height) = super::wardrobe::band_cycle(cx.time);
        render::draw_background_in(inner, cx.time * 40.0, height, cx.time, &look.background);
        render::fill_rect(
            Rect::new(188.0, inner.y, inner.x + inner.w - 188.0, inner.h),
            pal::with_alpha(pal::CARD, 0.78),
        );
        let feet = v2(100.0, 210.0 - ((cx.time * 3.5).sin().abs() * 18.0));
        let mut pose = Pose::new(feet);
        pose.scale = v2(2.0, 2.0);
        pose.time = cx.time;
        pose.rising = true;
        render::draw_platform(
            render::PlatformLook::SketchPad,
            &look.platform,
            v2(100.0, 217.0),
            96.0,
            cx.time,
        );
        super::wardrobe::trail_particles(cx.time, &look.trail, feet);
        render::draw_character_outfit(c.id, &look.hat, cx.save.character_outfit(c.id), &pose);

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
        let tag = match def.map(|d| d.source) {
            Some(content::Source::Gacha) => None,
            Some(content::Source::Achievement(_)) => Some("MILESTONE"),
            _ => Some("STARTER"),
        };
        if let Some(tag) = tag {
            widgets::tag(
                cx,
                tag,
                v2(196.0, 106.0),
                pal::MINT_LIGHT,
                pal::INK,
                Align::Left,
            );
        }
        render::draw_text(
            &f.bold,
            c.archetype,
            14.0,
            v2(196.0, 140.0),
            pal::MUTED,
            Align::Left,
            None,
        );
        // Level pips (top-right of the stage) + next unlock.
        if unlocked {
            let level = cx.save.character_level(c.id);
            // Ten pips fit the stage's top-right corner at an 11 px pitch.
            for i in 0..content::MAX_CHARACTER_LEVEL {
                let filled = i < level;
                let cpos = v2(356.0 + i as f32 * 11.0, 78.0);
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
        }

        if unlocked {
            let current = cx.save.character_outfit(c.id);
            let max = cx.save.max_outfit(c.id);
            for i in 0..OUTFIT_COUNT {
                let r = outfit_btn(i);
                let (label, fill, ring, color) = if i > max {
                    let need = content::outfit_unlock_level(i);
                    (
                        format!("UNLOCK AT LV.{need}"),
                        pal::CARD,
                        pal::CARD_SHADOW,
                        pal::MUTED,
                    )
                } else if i == current {
                    (format!("OUTFIT {}", i + 1), pal::INK, pal::MINT, pal::WHITE)
                } else {
                    (format!("OUTFIT {}", i + 1), pal::CARD, pal::INK, pal::INK)
                };
                render::pill(r, fill, Some((ring, 1.5)));
                let size = if i > max { 9.0 } else { 12.0 };
                render::draw_text(
                    &f.bold,
                    &label,
                    size,
                    v2(r.x + r.w / 2.0, r.y + (r.h - size) / 2.0 - 1.0),
                    color,
                    Align::Center,
                    None,
                );
            }
        }
        if !unlocked {
            let how = def.map_or(String::new(), lock_text);
            let how = how.strip_prefix("LOCKED - ").unwrap_or(&how);
            let bw = lock_badge_width(cx);
            let tw = render::text_width(&f.bold, how, 13.0);
            let start = 240.0 - (bw + 8.0 + tw) / 2.0;
            draw_lock_badge(cx, start, STATUS_Y - 4.0);
            render::draw_text(
                &f.bold,
                how,
                13.0,
                v2(start + bw + 8.0, STATUS_Y),
                pal::DANGER,
                Align::Left,
                None,
            );
        } else {
            let status = if cx.save.equipped_character == c.id {
                "EQUIPPED - ready to go live"
            } else {
                cx.hint("TAP OR ENTER TO EQUIP", "TAP TO EQUIP")
            };
            render::draw_text(
                &f.bold,
                status,
                13.0,
                v2(240.0, STATUS_Y),
                pal::MUTED,
                Align::Center,
                None,
            );
        }
        if let Some(d) = def {
            let mut y = BLURB_Y;
            for line in render::wrap_text(&f.regular, content::blurb(d.id), BLURB_SIZE, BLURB_W) {
                render::draw_text(
                    &f.regular,
                    &line,
                    BLURB_SIZE,
                    v2(196.0, y),
                    pal::INK,
                    Align::Left,
                    None,
                );
                y += BLURB_LINE_H;
            }
            if let Some(how) = unlocked.then(|| obtained_text(d)).flatten() {
                render::draw_text(
                    &f.bold,
                    &how,
                    11.0,
                    v2(196.0, y + 2.0),
                    pal::MUTED,
                    Align::Left,
                    None,
                );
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

    #[test]
    fn grid_rows_cover_the_whole_roster() {
        assert_eq!(rows(18), [4, 4, 4, 4, 2]);
        assert_eq!(rows(8), [4, 4]);
        assert_eq!(rows(4), [4]);
        assert!(rows(0).is_empty());
        assert_eq!(rows(1), [1]);
    }

    #[test]
    fn last_row_scrolls_fully_into_view() {
        let n = characters().len();
        let content_h = grid_content_h(n);
        let last = n - 1;
        let mut scroll = Scroll::default();
        scroll.offset = Scroll::max_offset(content_h, VIEW.h);
        scroll.clamp(content_h, VIEW.h);
        let bottom = VIEW.y + grid_top(last) + CARD - scroll.offset;
        assert!(bottom <= VIEW.y + VIEW.h, "last card bottom {bottom}");
        assert!(grid_top(0) < grid_top(last));
    }
}
