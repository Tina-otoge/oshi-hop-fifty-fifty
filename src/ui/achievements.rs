//! Milestones (DESIGN §3.6, §13.5): read-only drag-scrollable progress cards.

use macroquad::math::Rect;

use super::widgets;
use super::{Ctx, Dest, Nav, Scroll, fmt_thousands};
use crate::content::{self, ACHIEVEMENTS, AchievementDef};
use crate::render::{self, Align, palette as pal, v2};
use crate::save::SaveData;

const VIEW: Rect = Rect {
    x: 0.0,
    y: 104.0,
    w: 480.0,
    h: 668.0,
};
const CARD_H: f32 = 72.0;
const GAP: f32 = 10.0;

/// `(current, target)` progress for a milestone, from the save's cumulative stats.
/// Zero Cycle has no cumulative counter: it shows 0/1 until unlocked.
pub fn progress(a: &AchievementDef, save: &SaveData) -> (u32, u32) {
    let done = is_done(a, save);
    let (cur, target) = match a.id {
        "debut_stream" => (save.best_height_m, 250),
        "partner_verified" => (save.best_height_m, 1000),
        "front_page_trending" => (save.best_height_m, 2500),
        "whale_ascent_5000" => (save.best_height_m, 5000),
        "first_blood" => (save.total_enemies_defeated, 10),
        "bouncy_castle" => (save.total_springs_hit, 25),
        "gacha_addict" => (save.total_pulls, 30),
        "rate_up_regular" => (save.total_pulls, 100),
        _ => (0, 1),
    };
    if done {
        (target, target)
    } else {
        (cur.min(target), target)
    }
}

fn is_done(a: &AchievementDef, save: &SaveData) -> bool {
    save.unlocked_achievements.iter().any(|id| id == a.id)
}

/// Milestones still to do first, finished ones at the bottom, each group in table order.
fn display_order(save: &SaveData) -> impl Iterator<Item = &'static AchievementDef> + '_ {
    let todo = ACHIEVEMENTS.iter().filter(|a| !is_done(a, save));
    let done = ACHIEVEMENTS.iter().filter(|a| is_done(a, save));
    todo.chain(done)
}

#[derive(Default)]
pub struct Achievements {
    scroll: Scroll,
}

impl Achievements {
    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
        let keys = cx.input.keys;
        if keys.back {
            return Nav::To(Dest::MainMenu);
        }
        let content_h = ACHIEVEMENTS.len() as f32 * (CARD_H + GAP) + 8.0;
        if keys.up {
            self.scroll.offset -= CARD_H + GAP;
        } else if keys.down {
            self.scroll.offset += CARD_H + GAP;
        }
        let (input, dt) = (cx.input, cx.dt);
        self.scroll.update(&input, VIEW, content_h, dt);

        widgets::screen_bg(cx);
        for (i, a) in display_order(&cx.save).enumerate() {
            let y = VIEW.y + 6.0 + i as f32 * (CARD_H + GAP) - self.scroll.offset;
            if y + CARD_H < VIEW.y || y > VIEW.y + VIEW.h {
                continue;
            }
            draw_card(cx, a, Rect::new(18.0, y, 444.0, CARD_H));
        }
        widgets::mask_outside(VIEW);
        widgets::scrollbar(VIEW, self.scroll.offset, content_h);
        let done = cx.save.unlocked_achievements.len();
        widgets::header(cx, "MILESTONES", 22.0);
        let sub = format!("{done}/{} UNLOCKED", ACHIEVEMENTS.len());
        render::draw_text(
            &cx.fonts.bold,
            &sub,
            11.0,
            v2(240.0, 74.0),
            pal::MUTED,
            Align::Center,
            None,
        );
        if widgets::back_button(cx) {
            return Nav::To(Dest::MainMenu);
        }
        Nav::Stay
    }
}

fn draw_card(cx: &Ctx, a: &AchievementDef, r: Rect) {
    let (cur, target) = progress(a, &cx.save);
    let done = cur >= target && cx.save.unlocked_achievements.iter().any(|id| id == a.id);
    let border = if done { pal::GOLD } else { pal::INK };
    let fill = if done { pal::rgb(0xFFFBEB) } else { pal::CARD };
    render::panel_colored(r, fill, border);
    let f = &cx.fonts;
    render::draw_text(
        &f.bold,
        a.name,
        16.0,
        v2(r.x + 14.0, r.y + 10.0),
        pal::INK,
        Align::Left,
        None,
    );
    render::draw_text(
        &f.regular,
        a.desc,
        13.0,
        v2(r.x + 14.0, r.y + 31.0),
        pal::MUTED,
        Align::Left,
        None,
    );
    let mut reward = format!("+${}", fmt_thousands(a.reward_money));
    if let Some(item) = a.reward_item.and_then(content::item) {
        let name = content::item_name(item);
        reward = if item.kind == content::ItemKind::Background {
            format!("{reward} + Background: {name}")
        } else {
            format!("{reward} + {name}")
        };
    }
    let rc = if done { pal::MUTED } else { pal::MONEY };
    render::draw_text(
        &f.bold,
        &reward,
        11.0,
        v2(r.x + r.w - 12.0, r.y + 12.0),
        rc,
        Align::Right,
        None,
    );

    let bar = Rect::new(r.x + 14.0, r.y + 52.0, r.w - 120.0, 10.0);
    render::pill(bar, pal::rgb(0xE2E8F0), Some((pal::INK, 1.0)));
    let frac = cur as f32 / target.max(1) as f32;
    if frac > 0.0 {
        let fr = Rect::new(bar.x, bar.y, (bar.w * frac).max(bar.h), bar.h);
        let c = if done { pal::GOLD } else { pal::MINT };
        render::pill(fr, c, None);
    }
    let label = if done {
        "DONE!".to_string()
    } else if a.id == "zero_cycle" {
        "NO STOMPS".to_string()
    } else {
        format!("{}/{}", fmt_thousands(cur), fmt_thousands(target))
    };
    render::draw_text(
        &f.bold,
        &label,
        11.0,
        v2(r.x + r.w - 12.0, r.y + 51.0),
        pal::INK,
        Align::Right,
        None,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_clamps_and_completes() {
        let mut s = SaveData {
            best_height_m: 400,
            total_pulls: 12,
            ..SaveData::default()
        };
        let get = |id: &str, s: &SaveData| progress(content::achievement(id).unwrap(), s);
        assert_eq!(get("debut_stream", &s), (250, 250));
        assert_eq!(get("partner_verified", &s), (400, 1000));
        assert_eq!(get("gacha_addict", &s), (12, 30));
        assert_eq!(get("zero_cycle", &s), (0, 1));
        s.unlocked_achievements.push("zero_cycle".into());
        assert_eq!(get("zero_cycle", &s), (1, 1));
    }

    #[test]
    fn finished_milestones_sort_last() {
        let first = ACHIEVEMENTS[0].id;
        let save = SaveData {
            unlocked_achievements: vec![first.to_owned()],
            ..SaveData::default()
        };
        let order: Vec<&str> = display_order(&save).map(|a| a.id).collect();
        assert_eq!(order.len(), ACHIEVEMENTS.len());
        assert_eq!(order.last(), Some(&first));
        assert_eq!(order[0], ACHIEVEMENTS[1].id);
    }

    #[test]
    fn rate_up_regular_tracks_pulls() {
        let s = SaveData {
            total_pulls: 64,
            ..SaveData::default()
        };
        let a = content::achievement("rate_up_regular").unwrap();
        assert_eq!(progress(a, &s), (64, 100));
        let done = SaveData {
            total_pulls: 120,
            ..SaveData::default()
        };
        assert_eq!(progress(a, &done), (100, 100));
    }
}
