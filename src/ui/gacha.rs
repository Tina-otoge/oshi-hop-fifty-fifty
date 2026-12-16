//! Gacha banners (DESIGN §3.2, §5.2, §13.5): three banner tabs — the STANDARD
//! OSHI BANNER with target oshi selection + pity readout, plus STAGE and BGM
//! banners with flat rates — and the pull overlay.

pub mod pull;

use macroquad::math::{Rect, Vec2};

use super::nav::{grid_nav, wrap};
use super::widgets::{self, Style};
use super::{Ctx, Dest, Nav, fmt_thousands};
use crate::audio::Sfx;
use crate::content::{self, ItemDef, ItemKind, Rarity, copy};
use crate::economy::{self, Banner, PullResult, ShopError};
use crate::render::{self, Align, PlatformLook, Pose, palette as pal, v2};
use crate::save::SaveData;

const TAB_LABELS: [&str; 3] = ["OSHI BANNER", "STAGE BANNER", "BGM BANNER"];
const ARROW_L: Rect = Rect {
    x: 36.0,
    y: 214.0,
    w: 52.0,
    h: 52.0,
};
const ARROW_R: Rect = Rect {
    x: 392.0,
    y: 214.0,
    w: 52.0,
    h: 52.0,
};
const PULL1: Rect = Rect {
    x: 22.0,
    y: 528.0,
    w: 212.0,
    h: 58.0,
};
const PULL10: Rect = Rect {
    x: 246.0,
    y: 528.0,
    w: 212.0,
    h: 58.0,
};

/// Banner pity readout: (`S-PITY: n/25`, `NEXT S: 50/50|GUARANTEED!`, guaranteed, `A-PITY: n/10`).
pub fn pity_lines(save: &SaveData) -> (String, String, bool, String) {
    let s = format!("S-PITY: {}/{}", save.pity_s, economy::HARD_PITY);
    let next = if save.guaranteed_target {
        "NEXT S: GUARANTEED!".to_string()
    } else {
        "NEXT S: 50/50".to_string()
    };
    let a = format!("A-PITY: {}/{}", save.pity_a, economy::A_PITY);
    (s, next, save.guaranteed_target, a)
}

/// Headline for a pull batch (DESIGN §7.4), keyed on the best result.
pub fn result_line(results: &[PullResult]) -> &'static str {
    if let Some(s) = results.iter().find(|r| r.rarity == Rarity::S) {
        if s.guaranteed {
            copy::PULL_S_GUARANTEED
        } else if s.fifty_fifty == Some(true) {
            copy::PULL_S_WON
        } else {
            copy::PULL_S_LOST
        }
    } else if results.iter().any(|r| r.rarity == Rarity::A) {
        copy::PULL_A_BEST
    } else {
        copy::PULL_B_ONLY
    }
}

/// Small procedural icon for any item (cards, banner previews). `s` ~ 1.0 fits a 48 px box.
pub fn item_icon(def: &ItemDef, c: Vec2, s: f32, time: f32) {
    match def.kind {
        ItemKind::Character => {
            let mut pose = Pose::new(v2(c.x, c.y + 22.0 * s));
            pose.scale = v2(s, s);
            pose.time = time;
            render::draw_character(def.id, "none", &pose);
        }
        ItemKind::Hat => {
            let mut pose = Pose::new(v2(c.x, c.y + 30.0 * s));
            pose.scale = v2(s * 1.1, s * 1.1);
            pose.time = time;
            render::draw_character(render::characters::SILHOUETTE, def.id, &pose);
        }
        ItemKind::Trail => {
            for k in 0..7u32 {
                let age = ((time * 0.8 + k as f32 / 7.0).fract()).min(0.95);
                let a = k as f32 * 0.9;
                let p = v2(
                    c.x + a.cos() * 12.0 * s,
                    c.y + a.sin() * 12.0 * s - age * 6.0,
                );
                render::draw_trail_particle(def.id, p, age * 0.6, k * 5 + 1);
            }
        }
        ItemKind::PlatformSkin => {
            render::draw_platform(PlatformLook::SketchPad, def.id, c, 44.0 * s, time);
        }
        ItemKind::Background => {
            render::draw_background_in(
                Rect::new(c.x - 22.0 * s, c.y - 22.0 * s, 44.0 * s, 44.0 * s),
                0.0,
                0.0,
                0.6,
                def.id,
            );
            render::rounded_rect(
                Rect::new(c.x - 22.0 * s, c.y - 22.0 * s, 44.0 * s, 44.0 * s),
                3.0,
                pal::with_alpha(pal::WHITE, 0.0),
                Some((pal::INK, 1.5)),
            );
        }
        ItemKind::Bgm => content::tracks::icon(def.id).draw(c, 34.0 * s, pal::INK, time),
    }
}

pub fn kind_label(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Character => "CHARACTER",
        ItemKind::Bgm => "BGM",
        ItemKind::Hat => "HAT",
        ItemKind::Trail => "TRAIL",
        ItemKind::PlatformSkin => "PLATFORM",
        ItemKind::Background => "BACKGROUND",
    }
}

#[derive(Default)]
pub struct Gacha {
    tab: usize,
    focus: usize,
    anim: Option<pull::PullAnim>,
}

impl Gacha {
    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
        if let Some(anim) = &mut self.anim {
            widgets::screen_bg(cx);
            if anim.frame(cx) {
                self.anim = None;
            }
            return Nav::Stay;
        }
        let keys = cx.input.keys;
        if keys.back {
            return Nav::To(Dest::MainMenu);
        }
        if keys.tab_prev || keys.tab_next {
            self.tab = wrap(self.tab, 3, if keys.tab_prev { -1 } else { 1 });
            cx.sfx(Sfx::UiMove);
        }
        widgets::screen_bg(cx);
        let banner = Banner::ALL[self.tab];
        if banner.has_pity() {
            self.banner(cx, banner);
        } else {
            self.simple_banner(cx, banner);
        }
        let rects = [
            Rect::new(12.0, 64.0, 148.0, 48.0),
            Rect::new(166.0, 64.0, 148.0, 48.0),
            Rect::new(320.0, 64.0, 148.0, 48.0),
        ];
        if let Some(t) = widgets::tabs(cx, &rects, &TAB_LABELS, self.tab)
            && t != self.tab
        {
            self.tab = t;
            cx.sfx(Sfx::UiMove);
        }
        widgets::currency(cx, 466.0, 26.0);
        if widgets::back_button(cx) {
            return Nav::To(Dest::MainMenu);
        }
        Nav::Stay
    }
}

impl Gacha {
    fn cycle_target(&self, cx: &mut Ctx, delta: i32) {
        let pool = content::gacha_pool(Rarity::S);
        if pool.is_empty() {
            return;
        }
        let cur = pool
            .iter()
            .position(|d| d.id == cx.save.target_s_character)
            .unwrap_or(0);
        cx.save.target_s_character = pool[wrap(cur, pool.len(), delta)].id.to_string();
        cx.sfx(Sfx::UiMove);
        cx.persist();
    }

    pub(crate) fn do_pull(&mut self, cx: &mut Ctx, banner: Banner, count: u32) {
        let before = cx.save.unlocked_achievements.len();
        match economy::pull(&mut cx.save, &mut cx.rng, banner, count) {
            Ok(results) => {
                cx.persist();
                cx.announce_achievements(before);
                self.anim = Some(pull::PullAnim::new(results));
                cx.input.pointer.consume();
            }
            Err(ShopError::CantAfford) => {
                cx.sfx(Sfx::UiDenied);
                cx.toasts.push(copy::NOT_ENOUGH_MONEY, pal::DANGER);
            }
            Err(_) => cx.sfx(Sfx::UiDenied),
        }
    }

    fn banner(&mut self, cx: &mut Ctx, banner: Banner) {
        let keys = cx.input.keys;
        if self.focus == 0 && (keys.left || keys.right) {
            self.cycle_target(cx, if keys.left { -1 } else { 1 });
        } else if let Some(d) = keys.dir() {
            let f = grid_nav(&[1, 2], self.focus, d);
            if f != self.focus {
                self.focus = f;
                cx.sfx(Sfx::UiMove);
            }
        }
        if keys.confirm() {
            match self.focus {
                0 => self.cycle_target(cx, 1),
                1 => self.do_pull(cx, banner, 1),
                _ => self.do_pull(cx, banner, 10),
            }
            if self.anim.is_some() {
                return;
            }
        }

        let card = Rect::new(20.0, 126.0, 440.0, 380.0);
        render::panel_colored(card, pal::CARD, pal::RARITY_S);
        let f = cx.fonts.clone();
        render::draw_text(
            &f.bold,
            banner.title(),
            22.0,
            v2(240.0, 144.0),
            pal::INK,
            Align::Center,
            Some((pal::GOLD_LIGHT, 2.0)),
        );
        super::caption(
            &f,
            "Pick your Target Oshi - pity is kept when switching",
            240.0,
            176.0,
        );

        let target = content::item(&cx.save.target_s_character);
        let glow = 0.5 + 0.5 * (cx.time * 2.5).sin();
        render::circle(
            v2(240.0, 252.0),
            62.0,
            pal::with_alpha(pal::GOLD_LIGHT, 0.35 + 0.25 * glow),
            None,
        );
        if let Some(t) = target {
            let mut pose = Pose::new(v2(240.0, 300.0));
            pose.scale = v2(2.0, 2.0);
            pose.time = cx.time;
            render::draw_character(t.id, "none", &pose);
            let name = format!("TARGET: {}", t.name.to_uppercase());
            let rank = super::item_rarity(t).map_or('S', super::rarity_char);
            let size = 16.0;
            let tw = render::text_width(&f.bold, &name, size);
            let start = 240.0 - (tw + 8.0 + 18.0) / 2.0;
            render::draw_text(
                &f.bold,
                &name,
                size,
                v2(start, 318.0),
                pal::INK,
                Align::Left,
                None,
            );
            render::icons::rank_badge(
                &f.bold,
                v2(start + tw + 8.0 + 9.0, 318.0 + size * 0.73 / 2.0),
                18.0,
                rank,
                cx.time,
            );
            if let Some(c) = content::character(t.id) {
                let perk = format!("\"{}: {}\"", c.perk_name, c.perk_desc);
                let mut y = 342.0;
                for line in render::wrap_text(&f.regular, &perk, 13.0, 400.0)
                    .iter()
                    .take(2)
                {
                    super::caption(&f, line, 240.0, y);
                    y += 17.0;
                }
            }
            if cx.save.is_unlocked(t.id) {
                widgets::tag_icon(
                    cx,
                    &|c, s, col| render::icons::check(c, s, col),
                    "OWNED",
                    v2(240.0, 192.0),
                    pal::MINT,
                    pal::INK,
                    Align::Center,
                );
            }
        }
        let mut arrow = None;
        if widgets::icon_button(
            cx,
            ARROW_L,
            Some(&|c, s, col| render::icons::chevron_left(c, s, col)),
            None,
            24.0,
            Style::Normal,
            self.focus == 0,
        ) {
            arrow = Some(-1);
        }
        if widgets::icon_button(
            cx,
            ARROW_R,
            Some(&|c, s, col| render::icons::chevron_right(c, s, col)),
            None,
            24.0,
            Style::Normal,
            self.focus == 0,
        ) {
            arrow = Some(1);
        }

        let (s, next, guaranteed, a) = pity_lines(&cx.save);
        render::fill_rect(Rect::new(44.0, 392.0, 392.0, 2.0), pal::CARD_SHADOW);
        render::draw_text(
            &f.bold,
            &s,
            16.0,
            v2(60.0, 410.0),
            pal::INK,
            Align::Left,
            None,
        );
        let nc = if guaranteed {
            pal::rgb(0xCA8A04)
        } else {
            pal::INK
        };
        render::draw_text(
            &f.bold,
            &next,
            16.0,
            v2(420.0, 410.0),
            nc,
            Align::Right,
            None,
        );
        render::draw_text(
            &f.bold,
            &a,
            16.0,
            v2(60.0, 440.0),
            pal::RARITY_A,
            Align::Left,
            None,
        );
        let total = format!("TOTAL PULLS: {}", fmt_thousands(cx.save.total_pulls));
        render::draw_text(
            &f.bold,
            &total,
            11.0,
            v2(420.0, 443.0),
            pal::MUTED,
            Align::Right,
            None,
        );
        let bar = Rect::new(60.0, 470.0, 360.0, 10.0);
        render::pill(bar, pal::rgb(0xE2E8F0), Some((pal::INK, 1.0)));
        let frac = cx.save.pity_s as f32 / economy::HARD_PITY as f32;
        if frac > 0.0 {
            render::pill(
                Rect::new(bar.x, bar.y, (bar.w * frac).max(10.0), 10.0),
                pal::RARITY_S,
                None,
            );
        }

        let money = cx.save.money();
        let style = |cost: u32| {
            if money >= cost {
                Style::Gold
            } else {
                Style::Disabled
            }
        };
        let l1 = format!("1x PULL: {}", economy::SINGLE_PULL_PRICE);
        let l10 = format!("10x PULL: {}", economy::TEN_PULL_PRICE);
        let p1 = widgets::button(
            cx,
            PULL1,
            &l1,
            style(economy::SINGLE_PULL_PRICE),
            self.focus == 1,
        );
        let p10 = widgets::button(
            cx,
            PULL10,
            &l10,
            style(economy::TEN_PULL_PRICE),
            self.focus == 2,
        );
        let rates = "Rates: S 4% (Soft@15, Hard@25) | A 22% (Pity@10)";
        render::draw_text(
            &f.bold,
            rates,
            11.0,
            v2(240.0, 606.0),
            pal::MUTED,
            Align::Center,
            None,
        );
        super::caption(
            &f,
            "Duplicate characters power up a level instead.",
            240.0,
            626.0,
        );

        if let Some(d) = arrow {
            self.focus = 0;
            self.cycle_target(cx, d);
        } else if p1 {
            self.focus = 1;
            self.do_pull(cx, banner, 1);
        } else if p10 {
            self.focus = 2;
            self.do_pull(cx, banner, 10);
        }
    }

    /// Flat-rate banner (stage / BGM): no target, no pity readout.
    fn simple_banner(&mut self, cx: &mut Ctx, banner: Banner) {
        let keys = cx.input.keys;
        if let Some(d) = keys.dir() {
            let f = grid_nav(&[1, 2], self.focus, d);
            if f != self.focus {
                self.focus = f;
                cx.sfx(Sfx::UiMove);
            }
        }
        if keys.confirm() {
            match self.focus {
                1 => self.do_pull(cx, banner, 1),
                _ => self.do_pull(cx, banner, 10),
            }
            if self.anim.is_some() {
                return;
            }
        }

        let card = Rect::new(20.0, 126.0, 440.0, 380.0);
        render::panel_colored(card, pal::CARD, pal::RARITY_A);
        let f = cx.fonts.clone();
        render::draw_text(
            &f.bold,
            banner.title(),
            22.0,
            v2(240.0, 144.0),
            pal::INK,
            Align::Center,
            Some((pal::RARITY_A, 2.0)),
        );
        super::caption(&f, "Flat rates - no pity on this banner", 240.0, 176.0);

        // A few pool items as a preview strip.
        let pool = banner.pool(Rarity::S);
        let previews: Vec<&ItemDef> = if pool.is_empty() {
            banner.pool(Rarity::A)
        } else {
            pool
        }
        .into_iter()
        .take(4)
        .collect();
        for (i, def) in previews.iter().enumerate() {
            let x = 240.0 + (i as f32 - (previews.len() as f32 - 1.0) / 2.0) * 100.0;
            item_icon(def, v2(x, 262.0), 1.4, cx.time);
            let name = render::wrap_text(&f.bold, def.name, 11.0, 92.0);
            if let Some(line) = name.first() {
                render::draw_text(
                    &f.bold,
                    line,
                    11.0,
                    v2(x, 316.0),
                    pal::INK,
                    Align::Center,
                    None,
                );
            }
        }

        let total = format!("TOTAL PULLS: {}", fmt_thousands(cx.save.total_pulls));
        render::draw_text(
            &f.bold,
            &total,
            11.0,
            v2(420.0, 443.0),
            pal::MUTED,
            Align::Right,
            None,
        );

        let money = cx.save.money();
        let style = |cost: u32| {
            if money >= cost {
                Style::Gold
            } else {
                Style::Disabled
            }
        };
        let l1 = format!("1x PULL: {}", economy::SINGLE_PULL_PRICE);
        let l10 = format!("10x PULL: {}", economy::TEN_PULL_PRICE);
        let p1 = widgets::button(
            cx,
            PULL1,
            &l1,
            style(economy::SINGLE_PULL_PRICE),
            self.focus == 1,
        );
        let p10 = widgets::button(
            cx,
            PULL10,
            &l10,
            style(economy::TEN_PULL_PRICE),
            self.focus == 2,
        );
        let rates = "Rates: S 4% | A 22% | B 74% - no pity";
        render::draw_text(
            &f.bold,
            rates,
            11.0,
            v2(240.0, 606.0),
            pal::MUTED,
            Align::Center,
            None,
        );
        super::caption(
            &f,
            "Duplicate characters power up a level instead.",
            240.0,
            626.0,
        );

        if p1 {
            self.focus = 1;
            self.do_pull(cx, banner, 1);
        } else if p10 {
            self.focus = 2;
            self.do_pull(cx, banner, 10);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn res(rarity: Rarity, ff: Option<bool>, guaranteed: bool) -> PullResult {
        PullResult {
            item_id: "x",
            rarity,
            is_new: true,

            level_up: None,
            fifty_fifty: ff,
            guaranteed,
        }
    }

    #[test]
    fn kind_labels_cover_every_item_kind() {
        assert_eq!(kind_label(ItemKind::Background), "BACKGROUND");
        assert_eq!(kind_label(ItemKind::PlatformSkin), "PLATFORM");
        for def in content::ITEMS {
            assert!(!kind_label(def.kind).is_empty());
        }
    }

    #[test]
    fn pity_text_shows_counts_and_guarantee() {
        let mut s = SaveData {
            pity_s: 14,
            pity_a: 4,
            ..SaveData::default()
        };
        let (sp, next, g, ap) = pity_lines(&s);
        assert_eq!(sp, "S-PITY: 14/25");
        assert_eq!(next, "NEXT S: 50/50");
        assert!(!g);
        assert_eq!(ap, "A-PITY: 4/10");
        s.guaranteed_target = true;
        let (_, next, g, _) = pity_lines(&s);
        assert_eq!(next, "NEXT S: GUARANTEED!");
        assert!(g);
    }

    #[test]
    fn result_line_prefers_best_rarity() {
        let b = res(Rarity::B, None, false);
        assert_eq!(result_line(&[b]), copy::PULL_B_ONLY);
        assert_eq!(
            result_line(&[b, res(Rarity::A, None, false)]),
            copy::PULL_A_BEST
        );
        assert_eq!(
            result_line(&[b, res(Rarity::S, Some(true), false)]),
            copy::PULL_S_WON
        );
        assert_eq!(
            result_line(&[res(Rarity::S, Some(false), false)]),
            copy::PULL_S_LOST
        );
        assert_eq!(
            result_line(&[res(Rarity::S, Some(true), true)]),
            copy::PULL_S_GUARANTEED
        );
    }
}
