//! Milestones (DESIGN §3.6, §13.5): read-only drag-scrollable progress cards.

use macroquad::math::Rect;

use super::widgets;
use super::{Ctx, Dest, Nav, Scroll, fmt_thousands};
use crate::content::milestones::{Clause, Cmp, Stat};
use crate::content::{self, AchievementDef};
use crate::economy;
use crate::render::{self, Align, palette as pal, v2};
use crate::save::SaveData;

/// Collection bar under the header: completed milestones over the whole list.
const DONE_BAR: Rect = Rect {
    x: 18.0,
    y: 76.0,
    w: 444.0,
    h: 16.0,
};
const VIEW: Rect = Rect {
    x: 0.0,
    y: 104.0,
    w: 480.0,
    h: 668.0 + render::EXTRA_H,
};
const CARD_H: f32 = 72.0;
const GAP: f32 = 10.0;

/// The clause a progress bar can follow: the condition's only clause, read
/// from the save's cumulative stats. Per-run and multi-clause milestones have none.
fn tracked_clause(a: &AchievementDef) -> Option<Clause> {
    match a.condition {
        [c] if !c.stat.is_per_run() => Some(*c),
        _ => None,
    }
}

/// Whether the condition demands `stat == 0` (a "none of these" clause).
fn none_of(a: &AchievementDef, stat: Stat) -> bool {
    a.condition
        .iter()
        .any(|c| c.stat == stat && c.cmp == Cmp::Eq && c.target == 0)
}

/// `(current, target)` for a per-run milestone the save can still track as a
/// best-ever: the opening combo, the climb before a reuse behind MFC, the bunny-spring
/// streak behind
/// the bnuy milestones, and the challenge runs' meters before the first kill or
/// escape. `None` when there is no such best, so the bar stays at 0/1.
fn best_progress(a: &AchievementDef, save: &SaveData) -> Option<(u32, u32)> {
    let target_of = |stat: Stat| {
        a.condition
            .iter()
            .find(|c| c.stat == stat)
            .map(|c| c.target)
    };
    if let Some(t) = target_of(Stat::RunOpeningCombo) {
        Some((save.best_opening_combo, t))
    } else if let Some(t) = target_of(Stat::RunHeightBeforeReuse) {
        Some((save.best_height_before_reuse, t))
    } else if let Some(t) = target_of(Stat::RunSpringChain) {
        Some((save.best_spring_chain, t))
    } else if none_of(a, Stat::RunKills) {
        target_of(Stat::RunHeight).map(|t| (save.best_height_before_kill, t))
    } else if none_of(a, Stat::RunMissed) {
        target_of(Stat::RunHeight).map(|t| (save.best_height_before_miss, t))
    } else {
        None
    }
}

/// `(current, target)` progress for a milestone. One without a tracked clause
/// or a best-ever counter shows 0/1 until unlocked.
pub fn progress(a: &AchievementDef, save: &SaveData) -> (u32, u32) {
    let (cur, target) = tracked_clause(a)
        .and_then(|c| Some((economy::stat_value(c.stat, save, None)?, c.target)))
        .or_else(|| best_progress(a, save))
        .unwrap_or((0, 1));
    if is_done(a, save) {
        (target, target)
    } else {
        (cur.min(target), target)
    }
}

/// Bar label for an unfinished milestone the bar cannot track.
fn untracked_label(a: &AchievementDef) -> &'static str {
    let none_of = |stat: Stat| none_of(a, stat);
    if none_of(Stat::RunKills) {
        "NO KILLS"
    } else if none_of(Stat::RunMissed) {
        "NO ESCAPES"
    } else if none_of(Stat::RunStomps) {
        "NO STOMPS"
    } else if a.condition.iter().any(|c| c.stat == Stat::RunSpringChain) {
        "IN A ROW"
    } else if a.condition.iter().any(|c| c.stat == Stat::RunOpeningCombo) {
        "NO BREAKS"
    } else {
        "ONE RUN"
    }
}

fn is_done(a: &AchievementDef, save: &SaveData) -> bool {
    save.unlocked_achievements.iter().any(|id| id == a.id)
}

/// Milestones still to do first, finished ones at the bottom, each group in table order.
fn display_order(save: &SaveData) -> impl Iterator<Item = &'static AchievementDef> + '_ {
    let todo = content::achievements().iter().filter(|a| !is_done(a, save));
    let done = content::achievements().iter().filter(|a| is_done(a, save));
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
        let content_h = content::achievements().len() as f32 * (CARD_H + GAP) + 8.0;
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
        let done = content::achievements()
            .iter()
            .filter(|a| is_done(a, &cx.save))
            .count();
        widgets::header(cx, "MILESTONES", 22.0);
        widgets::progress_line(
            cx,
            DONE_BAR,
            "COMPLETED",
            done as u32,
            content::achievements().len() as u32,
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
        a.title,
        16.0,
        v2(r.x + 14.0, r.y + 10.0),
        pal::INK,
        Align::Left,
        None,
    );
    render::draw_text(
        &f.regular,
        a.description,
        13.0,
        v2(r.x + 14.0, r.y + 31.0),
        pal::MUTED,
        Align::Left,
        None,
    );
    let money =
        (a.reward_money > 0).then(|| format!("+{}{}", render::COIN, fmt_thousands(a.reward_money)));
    let items = a
        .reward_items
        .iter()
        .filter_map(|id| content::item(id))
        .map(|item| {
            let name = content::item_name(item);
            if item.kind == content::ItemKind::Background {
                format!("Background: {name}")
            } else {
                name.to_string()
            }
        });
    let reward = money
        .into_iter()
        .chain(items)
        .collect::<Vec<_>>()
        .join(" + ");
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
    let tracked = tracked_clause(a);
    let label = if done {
        "DONE!".to_string()
    } else if tracked.is_some_and(|c| c.stat == Stat::MilestonesPercent) {
        format!("{cur}%")
    } else if tracked.is_some() || best_progress(a, &cx.save).is_some() {
        format!("{}/{}", fmt_thousands(cur), fmt_thousands(target))
    } else {
        untracked_label(a).to_string()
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
        assert_eq!(get("height_500", &s), (400, 500));
        s.best_height_m = 900;
        assert_eq!(get("height_500", &s), (500, 500));
        assert_eq!(get("pulls_50", &s), (12, 50));
        assert_eq!(get("pacifist_run", &s), (0, 2500));
        s.unlocked_achievements.push("pacifist_run".into());
        assert_eq!(get("pacifist_run", &s), (2500, 2500));
    }

    #[test]
    fn per_run_milestones_count_the_save_bests() {
        let s = SaveData {
            best_opening_combo: 120,
            best_height_before_reuse: 1300,
            best_spring_chain: 5,
            best_height_before_kill: 2400,
            best_height_before_miss: 1800,
            ..SaveData::default()
        };
        let get = |id: &str| progress(content::achievement(id).unwrap(), &s);
        assert_eq!(
            get("combo_full_573"),
            (1300, 2500),
            "MFC counts the best climb before a reuse"
        );
        assert_eq!(get("spring_chain_3"), (3, 3));
        assert_eq!(get("spring_chain_5"), (5, 5), "the biggest bunny streak");
        assert_eq!(get("spring_chain_8"), (5, 8));
        assert_eq!(
            get("pacifist_run"),
            (2400, 2500),
            "meters before the first kill"
        );
        assert_eq!(
            get("genocide_run"),
            (1800, 2500),
            "meters before the first escape"
        );

        let done = SaveData {
            best_height_before_kill: 2600,
            unlocked_achievements: vec!["pacifist_run".into()],
            ..SaveData::default()
        };
        let a = content::achievement("pacifist_run").unwrap();
        assert_eq!(progress(a, &done), (2500, 2500));
    }

    #[test]
    fn finished_milestones_sort_last() {
        let first = content::achievements()[0].id;
        let save = SaveData {
            unlocked_achievements: vec![first.to_owned()],
            ..SaveData::default()
        };
        let order: Vec<&str> = display_order(&save).map(|a| a.id).collect();
        assert_eq!(order.len(), content::achievements().len());
        assert_eq!(order.last(), Some(&first));
        assert_eq!(order[0], content::achievements()[1].id);
    }

    #[test]
    fn whale_tracks_pulls() {
        let s = SaveData {
            total_pulls: 64,
            ..SaveData::default()
        };
        let a = content::achievement("pulls_100").unwrap();
        assert_eq!(progress(a, &s), (64, 100));
        let done = SaveData {
            total_pulls: 120,
            ..SaveData::default()
        };
        assert_eq!(progress(a, &done), (100, 100));
    }
}
