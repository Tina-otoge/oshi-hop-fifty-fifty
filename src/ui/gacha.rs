//! Gacha banners (DESIGN §3.2, §5.2, §13.5): the OSHI banner (pity target 50/50
//! cycle) plus STAGE and BGM banners, each showing its pool as a paged 3x4 grid,
//! and the pull overlay.

pub mod preview;
pub mod pull;

use macroquad::math::{Rect, Vec2};

use super::widgets::{self, Style};
use super::{Ctx, Dest, Dir, Nav, fmt_thousands, origin_color};
use crate::audio::Sfx;
use crate::content::{self, ItemDef, ItemKind, copy};
use crate::economy::{self, Banner, PullResult, ShopError};
use crate::render::{self, Align, PlatformLook, Pose, palette as pal, v2};
use crate::save::SaveData;

const TAB_LABELS: [&str; 3] = ["OSHI BANNER", "MERCH BANNER", "BGM BANNER"];
const GRID_COLS: usize = 3;
const GRID_ROWS: usize = 4;
pub const PAGE_SIZE: usize = GRID_COLS * GRID_ROWS;
const GRID_X: f32 = 20.0;
/// The grid and pager sit a little lower on the taller canvas, the banner lines lower
/// still, and the pull buttons near the bottom (in reach of the thumb).
const GRID_DY: f32 = render::EXTRA_H / 3.0;
const INFO_DY: f32 = render::EXTRA_H * 2.0 / 3.0;
const PULL_DY: f32 = render::EXTRA_H;
const GRID_Y: f32 = 162.0 + GRID_DY;
const CARD_W: f32 = 140.0;
const CARD_H: f32 = 74.0;
const GAP_X: f32 = 10.0;
const GAP_Y: f32 = 8.0;
const PREV: Rect = Rect {
    x: 150.0,
    y: 490.0 + GRID_DY,
    w: 52.0,
    h: 36.0,
};
const NEXT: Rect = Rect {
    x: 278.0,
    y: 490.0 + GRID_DY,
    w: 52.0,
    h: 36.0,
};
/// Pull buttons share the row between x 22 and 458, 12 px apart.
const PULL_ROW_X: f32 = 22.0;
const PULL_ROW_W: f32 = 436.0;
const PULL_GAP: f32 = 12.0;
const PULL_Y: f32 = 598.0 + PULL_DY;
const PULL_H: f32 = 58.0;

fn pull_rect(i: usize, n: usize) -> Rect {
    let w = (PULL_ROW_W - PULL_GAP * (n as f32 - 1.0)) / n as f32;
    Rect::new(PULL_ROW_X + i as f32 * (w + PULL_GAP), PULL_Y, w, PULL_H)
}

/// Pity status line for the oshi banner.
pub fn pity_status(save: &SaveData) -> String {
    let Some(n) = Banner::Oshi.pity_countdown(save) else {
        return "NO PITY TARGET - PULLS ARE RANDOM".to_string();
    };
    if save.guaranteed_target {
        format!("GUARANTEED IN {n} PULLS")
    } else {
        format!("50/50 IN {n} PULLS")
    }
}

pub fn target_text(save: &SaveData) -> String {
    match content::item(&save.target_oshi) {
        Some(def) if !save.target_oshi.is_empty() => {
            format!("TARGET: {}", content::item_name(def).to_uppercase())
        }
        _ => "TARGET: NONE".to_string(),
    }
}

/// Headline for a pull batch, keyed on the cycle's 50/50 when present.
pub fn result_line(results: &[PullResult]) -> &'static str {
    if results.iter().any(|r| r.guaranteed) {
        return copy::gacha_line("guaranteed");
    }
    match results.iter().find_map(|r| r.fifty_fifty) {
        Some(true) => copy::gacha_line("won_5050"),
        Some(false) => copy::gacha_line("lost_5050"),
        None if results.iter().any(|r| r.is_new) => copy::gacha_line("result_new"),
        None => copy::gacha_line("result_dupes_only"),
    }
}

/// Banner pool with unowned items first and owned last, each group in pool order.
pub(crate) fn ordered_pool(pool: Vec<&'static ItemDef>, save: &SaveData) -> Vec<&'static ItemDef> {
    let (unowned, owned): (Vec<_>, Vec<_>) =
        pool.into_iter().partition(|def| !save.is_unlocked(def.id));
    unowned.into_iter().chain(owned).collect()
}

/// Grid pages for `n` items (always at least one).
pub fn page_count(n: usize) -> usize {
    n.div_ceil(PAGE_SIZE).max(1)
}

/// The items on `page` (clamped into range), in display order.
pub(crate) fn page_slice<'a>(items: &'a [&'static ItemDef], page: usize) -> &'a [&'static ItemDef] {
    let pages = items.chunks(PAGE_SIZE).count().max(1);
    let start = page.min(pages - 1) * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(items.len());
    if start >= items.len() {
        &[]
    } else {
        &items[start..end]
    }
}

/// Small procedural icon for any item (cards, banner previews). `s` ~ 1.0 fits a 48 px box.
/// `hat` is worn by character icons ("" for none).
pub fn item_icon(def: &ItemDef, hat: &str, c: Vec2, s: f32, time: f32) {
    match def.kind {
        ItemKind::Character => {
            let mut pose = Pose::new(v2(c.x, c.y + 22.0 * s));
            pose.scale = v2(s, s);
            pose.time = time;
            render::draw_character(def.id, hat, &pose);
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
        ItemKind::Hat => "PROP",
        ItemKind::Trail => "TRAIL",
        ItemKind::PlatformSkin => "PLATFORM",
        ItemKind::Background => "BACKGROUND",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    Prev,
    Next,
    Card(usize),
    /// Index into `economy::pull_counts(banner)`.
    Pull(usize),
}

/// What the banner screen's widgets were tapped for this frame.
#[derive(Default)]
struct Taps {
    card: Option<usize>,
    flip: i32,
    /// Pull count of the tapped pull button.
    pull: Option<u32>,
}

#[derive(Default)]
pub struct Gacha {
    tab: usize,
    page: usize,
    focus: Option<Focus>,
    preview: preview::Preview,
    anim: Option<pull::PullAnim>,
}

fn card_rect(slot: usize) -> Rect {
    let (col, row) = ((slot % GRID_COLS) as f32, (slot / GRID_COLS) as f32);
    Rect::new(
        GRID_X + col * (CARD_W + GAP_X),
        GRID_Y + row * (CARD_H + GAP_Y),
        CARD_W,
        CARD_H,
    )
}

impl Gacha {
    /// QA capture: open a later grid page.
    pub fn show_page(&mut self, page: usize) {
        self.page = page;
    }

    /// QA capture (`--screen-shot gacha_stage`): the Stage banner without the
    /// signature hats in its pool.
    pub fn show_stage(&mut self) {
        self.tab = 1;
        self.page = 0;
    }

    /// QA capture (`--screen-shot gacha_preview` / `gacha_preview_5`): open the
    /// overlay on `id`, optionally on the 5-copies view.
    pub fn shot_preview(&mut self, cx: &mut Ctx, id: &str, signature: bool) {
        if let Some(def) = content::item(id) {
            self.preview
                .open_on(cx, def, Banner::ALL[self.tab].has_pity());
            if signature {
                self.preview.show_signature();
            }
        }
    }

    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
        if let Some(anim) = &mut self.anim {
            widgets::screen_bg(cx);
            if anim.frame(cx) {
                self.anim = None;
            }
            return Nav::Stay;
        }
        let keys = cx.input.keys;
        let banner = Banner::ALL[self.tab];
        let pool = ordered_pool(banner.pool(&cx.save), &cx.save);
        let pages = page_count(pool.len());
        self.page = self.page.min(pages - 1);
        let page_items = page_slice(&pool, self.page).to_vec();
        if let Some(Focus::Card(i)) = self.focus
            && i >= page_items.len()
        {
            self.focus = None;
        }

        if self.preview.is_open() {
            widgets::screen_bg(cx);
            self.draw_screen(cx, banner, &pool, pages, &page_items);
            self.draw_chrome(cx);
            widgets::dim(0.55);
            if self.preview.frame(cx) {
                self.preview.dismiss(cx);
            }
            return Nav::Stay;
        }
        if keys.back {
            return Nav::To(Dest::MainMenu);
        }
        if keys.tab_prev || keys.tab_next {
            self.tab = super::nav::wrap(self.tab, 3, if keys.tab_prev { -1 } else { 1 });
            self.page = 0;
            cx.sfx(Sfx::UiMove);
        }

        self.keyboard(cx, banner, &page_items);

        widgets::screen_bg(cx);
        let mut open: Option<&'static ItemDef> = None;
        let taps = self.draw_screen(cx, banner, &pool, pages, &page_items);
        if let Some(i) = taps.card {
            self.focus = Some(Focus::Card(i));
            open = page_items.get(i).copied();
        }
        if taps.flip != 0 {
            self.flip(cx, taps.flip, pages);
        }

        if keys.confirm() {
            match self.focus {
                Some(Focus::Prev) => self.flip(cx, -1, pages),
                Some(Focus::Next) => self.flip(cx, 1, pages),
                Some(Focus::Pull(i)) => {
                    if let Some(&count) = economy::pull_counts(banner).get(i) {
                        self.do_pull(cx, banner, count);
                    }
                }
                Some(Focus::Card(i)) => open = page_items.get(i).copied(),
                None => {}
            }
        }
        if self.anim.is_some() {
            return Nav::Stay;
        }
        if let Some(count) = taps.pull {
            let i = economy::pull_counts(banner)
                .iter()
                .position(|&c| c == count);
            self.focus = i.map(Focus::Pull);
            self.do_pull(cx, banner, count);
        }

        let rects = [
            Rect::new(12.0, 64.0, 148.0, 48.0),
            Rect::new(166.0, 64.0, 148.0, 48.0),
            Rect::new(320.0, 64.0, 148.0, 48.0),
        ];
        if self.anim.is_none()
            && let Some(t) = widgets::tabs(cx, &rects, &TAB_LABELS, self.tab)
            && t != self.tab
        {
            self.tab = t;
            self.page = 0;
            self.focus = None;
            cx.sfx(Sfx::UiMove);
        }
        widgets::currency(cx, 466.0, 26.0);
        if widgets::back_button(cx) {
            return Nav::To(Dest::MainMenu);
        }
        if let Some(def) = open {
            self.preview.open_on(cx, def, banner.has_pity());
            cx.sfx(Sfx::UiConfirm);
            cx.input.pointer.consume();
        }
        Nav::Stay
    }

    /// Tab row, currency and BACK, drawn on top of the banner screen (and behind the
    /// preview overlay) without acting on taps.
    fn draw_chrome(&self, cx: &mut Ctx) {
        let rects = [
            Rect::new(12.0, 64.0, 148.0, 48.0),
            Rect::new(166.0, 64.0, 148.0, 48.0),
            Rect::new(320.0, 64.0, 148.0, 48.0),
        ];
        for (i, (&r, label)) in rects.iter().zip(TAB_LABELS).enumerate() {
            let on = i == self.tab;
            let fill = if on { pal::MINT_LIGHT } else { pal::CARD };
            let border = if on { pal::INK } else { pal::MUTED };
            render::pill(r, fill, Some((border, 2.0)));
            render::text_in_rect(
                &cx.fonts.bold,
                label,
                16.0,
                r,
                if on { pal::INK } else { pal::MUTED },
            );
        }
        widgets::currency(cx, 466.0, 26.0);
        widgets::icon_button(
            cx,
            widgets::BACK_RECT,
            Some(&|c, s, col| render::icons::back_arrow(c, s, col)),
            Some("BACK"),
            18.0,
            Style::Normal,
            false,
        );
    }

    /// Draw the banner screen (grid, pager, pity row, pulls, tabs) without acting on taps,
    /// so it can sit behind the preview overlay. Returns what was tapped this frame.
    fn draw_screen(
        &self,
        cx: &mut Ctx,
        banner: Banner,
        pool: &[&'static ItemDef],
        pages: usize,
        page_items: &[&'static ItemDef],
    ) -> Taps {
        let f = cx.fonts.clone();
        render::draw_text(
            &f.bold,
            banner.title(),
            20.0,
            v2(240.0, 118.0),
            pal::INK,
            Align::Center,
            None,
        );
        let owned = pool.iter().filter(|d| cx.save.is_unlocked(d.id)).count();
        let summary = if banner.has_pity() {
            format!(
                "{} - {} / {} OWNED",
                target_text(&cx.save),
                owned,
                pool.len()
            )
        } else {
            format!("UNIFORM ODDS - {} / {} OWNED", owned, pool.len())
        };
        super::caption(&f, &summary, 240.0, 144.0);

        let mut taps = Taps::default();
        for (i, def) in page_items.iter().enumerate() {
            if self.draw_card(cx, def, card_rect(i), self.focus == Some(Focus::Card(i))) {
                taps.card = Some(i);
            }
        }
        if page_items.is_empty() {
            // Every oshi at the level cap: the pool is empty (DESIGN §3.2).
            super::caption(&f, copy::gacha_line("all_owned"), 240.0, 300.0 + GRID_DY);
        }

        let prev_style = if self.page > 0 {
            Style::Normal
        } else {
            Style::Disabled
        };
        let next_style = if self.page + 1 < pages {
            Style::Normal
        } else {
            Style::Disabled
        };
        if widgets::icon_button(
            cx,
            PREV,
            Some(&|c, s, col| render::icons::chevron_left(c, s, col)),
            None,
            20.0,
            prev_style,
            self.focus == Some(Focus::Prev),
        ) {
            taps.flip = -1;
        }
        if widgets::icon_button(
            cx,
            NEXT,
            Some(&|c, s, col| render::icons::chevron_right(c, s, col)),
            None,
            20.0,
            next_style,
            self.focus == Some(Focus::Next),
        ) {
            taps.flip = 1;
        }
        if banner.has_pity() {
            self.pity_line(cx);
        }
        let count = format!("{} / {}", self.page + 1, pages);
        render::draw_text(
            &f.bold,
            &count,
            16.0,
            v2(240.0, 514.0 + GRID_DY),
            pal::INK,
            Align::Center,
            None,
        );

        let money = cx.save.money();
        let style = |count: u32, cost: u32| {
            if money >= cost && banner.can_pull(&cx.save, count) {
                Style::Gold
            } else {
                Style::Disabled
            }
        };
        let counts = economy::pull_counts(banner);
        // Three buttons are narrower, so their label drops the word PULL.
        let (word, size) = if counts.len() > 2 {
            ("", 15.0)
        } else {
            (" PULL", 16.0)
        };
        for (i, &count) in counts.iter().enumerate() {
            let Some(price) = economy::pull_price(banner, count) else {
                continue;
            };
            let label = format!("{count}x{word}: {}{}", render::COIN, fmt_thousands(price));
            let focused = self.focus == Some(Focus::Pull(i));
            if widgets::button_ex(
                cx,
                pull_rect(i, counts.len()),
                &label,
                size,
                style(count, price),
                focused,
                false,
            ) {
                taps.pull = Some(count);
            }
        }
        let dupes = if banner.gives_duplicates() {
            "Duplicates level the oshi up."
        } else {
            "No duplicates: every pull is something new."
        };
        super::caption(&f, dupes, 240.0, 676.0 + PULL_DY);
        taps
    }

    /// Arrow-key focus over the cards, page arrows and pulls.
    fn keyboard(&mut self, cx: &mut Ctx, banner: Banner, page_items: &[&'static ItemDef]) {
        let n = page_items.len();
        let Some(dir) = cx.input.keys.dir() else {
            return;
        };
        let next = match self.focus {
            None => Focus::Card(0),
            Some(Focus::Card(i)) => match dir {
                Dir::Left if i % GRID_COLS > 0 => Focus::Card(i - 1),
                Dir::Left => Focus::Prev,
                Dir::Right if i % GRID_COLS + 1 < GRID_COLS && i + 1 < n => Focus::Card(i + 1),
                Dir::Right => Focus::Next,
                Dir::Up if i >= GRID_COLS => Focus::Card(i - GRID_COLS),
                Dir::Up => Focus::Prev,
                Dir::Down if i + GRID_COLS < n => Focus::Card(i + GRID_COLS),
                Dir::Down => Focus::Pull(0),
            },
            Some(Focus::Prev) => match dir {
                Dir::Right => Focus::Next,
                Dir::Down => Focus::Card(0),
                _ => Focus::Prev,
            },
            Some(Focus::Next) => match dir {
                Dir::Left => Focus::Prev,
                Dir::Down => Focus::Card(n.saturating_sub(1).min(2)),
                _ => Focus::Next,
            },
            Some(Focus::Pull(i)) => {
                let last = economy::pull_counts(banner).len() - 1;
                match dir {
                    Dir::Up => Focus::Card(last_row_col(n, (i * (GRID_COLS - 1)) / last.max(1))),
                    Dir::Right => Focus::Pull((i + 1).min(last)),
                    Dir::Left => Focus::Pull(i.saturating_sub(1)),
                    _ => Focus::Pull(i),
                }
            }
        };
        if self.focus != Some(next) {
            self.focus = Some(next);
            cx.sfx(Sfx::UiMove);
        }
    }

    fn flip(&mut self, cx: &mut Ctx, delta: i32, pages: usize) {
        let next = (self.page as i32 + delta).clamp(0, pages as i32 - 1) as usize;
        if next != self.page {
            self.page = next;
            cx.sfx(Sfx::UiMove);
        }
    }

    fn pity_line(&self, cx: &Ctx) {
        let f = cx.fonts.clone();
        let status = pity_status(&cx.save);
        let guaranteed = cx.save.guaranteed_target && !cx.save.target_oshi.is_empty();
        render::draw_text(
            &f.bold,
            &status,
            15.0,
            v2(240.0, 560.0 + INFO_DY),
            if guaranteed {
                pal::ORIGIN_ORIGINAL
            } else {
                pal::INK
            },
            Align::Center,
            None,
        );
    }

    pub(crate) fn do_pull(&mut self, cx: &mut Ctx, banner: Banner, count: u32) {
        let pool = banner.pullable(&cx.save);
        // Nothing (or not enough) left to pull on this banner: buzz and say so
        // instead of charging (DESIGN §3.2).
        if pool.is_empty() {
            cx.sfx(Sfx::UiDenied);
            cx.toasts
                .push(copy::gacha_line("all_owned"), pal::ORIGIN_ORIGINAL);
            return;
        }
        if !banner.can_pull(&cx.save, count) {
            cx.sfx(Sfx::UiDenied);
            cx.toasts
                .push(copy::gacha_line("too_few_left"), pal::ORIGIN_ORIGINAL);
            return;
        }
        let all_owned = pool.iter().all(|d| cx.save.is_unlocked(d.id));
        let before = cx.save.unlocked_achievements.len();
        match economy::pull(&mut cx.save, &mut cx.rng, banner, count) {
            Ok(results) => {
                cx.persist();
                cx.announce_achievements(before);
                if all_owned {
                    cx.toasts
                        .push(copy::gacha_line("all_owned"), pal::ORIGIN_ORIGINAL);
                }
                let sigs: Vec<&'static str> = results
                    .iter()
                    .filter_map(|r| r.signature_unlocked)
                    .collect();
                for hat in sigs {
                    cx.toasts
                        .push(super::signature_unlock_text(hat), pal::ORIGIN_SIGNATURE);
                }
                for id in results.iter().filter_map(|r| r.set_unlocked) {
                    let name = content::item(id).map_or(id, content::item_name);
                    cx.toasts
                        .push(format!("NEW BGM: {}", name.to_uppercase()), pal::MONEY);
                }
                self.anim = Some(pull::PullAnim::new(results));
                cx.input.pointer.consume();
            }
            Err(ShopError::CantAfford) => {
                cx.sfx(Sfx::UiDenied);
                cx.toasts
                    .push(copy::gacha_line("not_enough_money"), pal::DANGER);
            }
            Err(_) => cx.sfx(Sfx::UiDenied),
        }
    }

    /// One grid card: origin accent border, OWNED veil + sticker (owned characters show a
    /// level bar instead), TARGET sticker.
    fn draw_card(&self, cx: &Ctx, def: &ItemDef, r: Rect, focused: bool) -> bool {
        let is_character = def.kind == ItemKind::Character;
        let owned = cx.save.is_unlocked(def.id);
        let veiled = owned && !is_character;
        let is_target = !def.id.is_empty() && cx.save.target_oshi == def.id;
        let accent = origin_color(def);
        let border = if veiled { pal::CARD_SHADOW } else { accent };
        let held = cx.input.pointer.held_still(r);
        let rr = Rect::new(r.x, r.y + if held { 2.0 } else { 0.0 }, r.w, r.h);
        let fill = if veiled {
            pal::rgb(0xE2E8F0)
        } else {
            pal::CARD
        };
        render::panel_colored(rr, fill, border);
        let icon_hat = if def.kind == ItemKind::Character {
            content::signature_item(def.id).map_or("none", |h| h.id)
        } else {
            "none"
        };
        item_icon(def, icon_hat, v2(rr.x + 30.0, rr.y + 42.0), 0.6, cx.time);
        let name_color = if veiled { pal::MUTED } else { pal::INK };
        let mut y = rr.y + 14.0;
        for line in render::wrap_text(&cx.fonts.bold, content::item_name(def), 10.0, 76.0)
            .iter()
            .take(2)
        {
            render::draw_text(
                &cx.fonts.bold,
                line,
                10.0,
                v2(rr.x + 58.0, y),
                name_color,
                Align::Left,
                None,
            );
            y += 12.0;
        }
        if is_target {
            sticker(cx, "TARGET", v2(rr.x + 4.0, rr.y + 4.0), pal::GOLD_LIGHT);
        }
        if owned && is_character {
            widgets::progress_line_sized(
                cx,
                Rect::new(rr.x + 8.0, rr.y + rr.h - 17.0, rr.w - 16.0, 11.0),
                "LV",
                cx.save.character_level(def.id),
                content::MAX_CHARACTER_LEVEL,
                9.0,
            );
        }
        if veiled {
            sticker(
                cx,
                "OWNED",
                v2(rr.x + rr.w - 58.0, rr.y + rr.h - 21.0),
                pal::MINT_LIGHT,
            );
        }
        if focused {
            widgets::focus_ring(rr, cx.time);
        }
        cx.input.pointer.tapped_still(r)
    }
}

/// The last grid row's card in `col` (clamped to the page).
fn last_row_col(n: usize, col: usize) -> usize {
    if n == 0 {
        return 0;
    }
    ((n - 1) / GRID_COLS * GRID_COLS + col).min(n - 1)
}

/// Small tilted label with a drop shadow, drawn over a card corner.
fn sticker(cx: &Ctx, text: &str, pos: Vec2, fill: macroquad::color::Color) {
    let w = render::text_width(&cx.fonts.bold, text, 9.0) + 12.0;
    let r = Rect::new(pos.x, pos.y, w, 15.0);
    render::fill_rounded_rect(
        Rect::new(r.x + 1.5, r.y + 2.0, r.w, r.h),
        7.0,
        pal::with_alpha(pal::INK, 0.35),
    );
    render::pill(r, fill, Some((pal::INK, 1.5)));
    render::text_in_rect(&cx.fonts.bold, text, 9.0, r, pal::INK);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn res(is_new: bool, ff: Option<bool>, guaranteed: bool) -> PullResult {
        PullResult {
            item_id: "x",
            is_new,
            level_up: None,
            signature_unlocked: None,
            set_unlocked: None,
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
    fn pity_text_follows_the_target_and_guarantee() {
        let mut s = SaveData::default();
        assert_eq!(pity_status(&s), "NO PITY TARGET - PULLS ARE RANDOM");
        assert_eq!(target_text(&s), "TARGET: NONE");
        s.target_oshi = "twin_wan".into();
        assert_eq!(pity_status(&s), "50/50 IN 10 PULLS");
        assert_eq!(target_text(&s), "TARGET: FIFTY-FIFI");
        s.oshi_pity = 7;
        assert_eq!(pity_status(&s), "50/50 IN 3 PULLS");
        s.guaranteed_target = true;
        assert_eq!(pity_status(&s), "GUARANTEED IN 3 PULLS");
    }

    #[test]
    fn result_line_prefers_the_fifty_fifty() {
        assert_eq!(
            result_line(&[res(true, None, false)]),
            copy::gacha_line("result_new")
        );
        assert_eq!(
            result_line(&[res(false, None, false)]),
            copy::gacha_line("result_dupes_only")
        );
        assert_eq!(
            result_line(&[res(true, Some(true), false)]),
            copy::gacha_line("won_5050")
        );
        assert_eq!(
            result_line(&[res(true, Some(false), false)]),
            copy::gacha_line("lost_5050")
        );
        assert_eq!(
            result_line(&[res(true, Some(true), true)]),
            copy::gacha_line("guaranteed")
        );
    }

    #[test]
    fn ordered_pool_puts_unowned_first_and_keeps_order() {
        let mut save = SaveData::default();
        save.unlock("racco");
        save.unlock("shroomi");
        let pool = Banner::Oshi.pool(&save);
        let ordered = ordered_pool(pool.clone(), &save);
        let owned_ids: Vec<&str> = ordered
            .iter()
            .filter(|d| save.is_unlocked(d.id))
            .map(|d| d.id)
            .collect();
        let first_owned = ordered.iter().position(|d| save.is_unlocked(d.id));
        if let Some(at) = first_owned {
            assert!(
                ordered[at..].iter().all(|d| save.is_unlocked(d.id)),
                "owned items must all sort last"
            );
        }
        // Stable within each group: dropping the owned entries keeps pool order.
        let expected: Vec<&str> = pool
            .iter()
            .filter(|d| !save.is_unlocked(d.id))
            .map(|d| d.id)
            .collect();
        let unowned: Vec<&str> = ordered
            .iter()
            .filter(|d| !save.is_unlocked(d.id))
            .map(|d| d.id)
            .collect();
        assert_eq!(unowned, expected);
        let expected_owned: Vec<&str> = pool
            .iter()
            .filter(|d| save.is_unlocked(d.id))
            .map(|d| d.id)
            .collect();
        assert_eq!(owned_ids, expected_owned);
    }

    #[test]
    fn pages_hold_twelve_items() {
        assert_eq!(page_count(0), 1);
        assert_eq!(page_count(1), 1);
        assert_eq!(page_count(12), 1);
        assert_eq!(page_count(13), 2);
        assert_eq!(page_count(24), 2);
        assert_eq!(page_count(25), 3);
        let pool = Banner::Oshi.pool(&SaveData::default());
        let first = page_slice(&pool, 0);
        assert_eq!(first.len(), PAGE_SIZE.min(pool.len()));
        assert_eq!(first[0].id, pool[0].id);
        if pool.len() > PAGE_SIZE {
            let second = page_slice(&pool, 1);
            assert_eq!(second.len(), pool.len() - PAGE_SIZE);
            assert_eq!(second[0].id, pool[PAGE_SIZE].id);
        }
        // Out-of-range pages clamp to the last page.
        let last: Vec<&str> = page_slice(&pool, page_count(pool.len()) - 1)
            .iter()
            .map(|d| d.id)
            .collect();
        let clamped: Vec<&str> = page_slice(&pool, 99).iter().map(|d| d.id).collect();
        assert_eq!(last, clamped);
        assert!(page_slice(&pool, 0).len() <= PAGE_SIZE);
    }
}
