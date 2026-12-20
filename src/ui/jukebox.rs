//! Jukebox (DESIGN §5.2, §13.5): cassette deck with BPM equalizer + SHUFFLE pill, and a
//! scrollable track list. Row body previews (plays the BGM, owned or not);
//! `[ USE ]` sets the run BGM (owned tracks only). Owned rows carry a shuffle
//! checkbox so shuffle can be limited to the tracks the player likes.
//! Keys: Up/Down focus, Space preview, Enter use, S shuffle, C toggle the focused
//! track's shuffle checkbox, A toggle all.

use macroquad::input::{self as mq, KeyCode};
use macroquad::math::Rect;

use super::nav::wrap;
use super::widgets::{self, Style};
use super::{Ctx, Dest, Nav, Scroll, origin_color};
use crate::audio::{Sfx, spectrum};
use crate::content::{self, BgmDef, tracks};
use crate::render::{self, Align, palette as pal, v2};

/// Collection bar between the deck and the list: owned tracks over the whole list.
const OWN_BAR: Rect = Rect {
    x: 18.0,
    y: 254.0,
    w: 444.0,
    h: 16.0,
};
const VIEW: Rect = Rect {
    x: 0.0,
    y: 278.0,
    w: 480.0,
    h: 494.0 + render::EXTRA_H,
};
const ROW_H: f32 = 56.0;
const ROW_GAP: f32 = 8.0;
const SHUFFLE_RECT: Rect = Rect {
    x: 296.0,
    y: 176.0,
    w: 156.0,
    h: 48.0,
};
const ALL_RECT: Rect = Rect {
    x: 184.0,
    y: 176.0,
    w: 104.0,
    h: 48.0,
};
const CHECK_SIZE: f32 = 24.0;
/// Tap target around a row's checkbox (the box itself is too small to hit).
const CHECK_TARGET: f32 = 44.0;

/// What a tap on a track row asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowTap {
    Use,
    Preview,
    ToggleShuffle,
}

#[derive(Default)]
pub struct Jukebox {
    focus: usize,
    scroll: Scroll,
    init: bool,
    /// Smoothed band levels shared by the deck and the now-playing row, so the
    /// bars attack at once and fall gently instead of flickering per frame.
    eq: [f32; spectrum::BANDS],
}

impl Jukebox {
    /// Advances the shared smoothing with this frame's audio levels and returns
    /// the deck's 12 bands plus 4 averaged ones for the now-playing row.
    fn eq_levels(&mut self, cx: &Ctx) -> ([f32; spectrum::BANDS], [f32; 4]) {
        let target = cx.audio.spectrum();
        spectrum::smooth_levels(&mut self.eq, target.as_ref(), cx.dt);
        (self.eq, spectrum::bars_from_bands(&self.eq))
    }
}

fn use_rect(row: Rect) -> Rect {
    Rect::new(row.x + row.w - 100.0, row.y + 4.0, 92.0, 48.0)
}

/// Center of an owned row's shuffle checkbox, between the title block and USE.
fn check_center(row: Rect) -> macroquad::math::Vec2 {
    v2(row.x + row.w - 124.0, row.y + row.h / 2.0)
}

fn check_target(row: Rect) -> Rect {
    let c = check_center(row);
    Rect::new(
        c.x - CHECK_TARGET / 2.0,
        c.y - CHECK_TARGET / 2.0,
        CHECK_TARGET,
        CHECK_TARGET,
    )
}

impl Jukebox {
    fn preview(&self, cx: &mut Ctx, b: &BgmDef) {
        // Locked tracks preview too; only equipping is gated (USE / try_equip).
        cx.audio.play_bgm(b.id);
        cx.sfx(Sfx::UiMove);
    }

    fn use_track(&self, cx: &mut Ctx, b: &BgmDef) {
        if cx.try_equip(b.id) {
            cx.audio.play_bgm(b.id);
        }
    }

    fn toggle_shuffle(&self, cx: &mut Ctx) {
        cx.save.bgm_shuffle = !cx.save.bgm_shuffle;
        cx.sfx(Sfx::UiConfirm);
        cx.persist();
    }

    fn toggle_track_shuffle(&self, cx: &mut Ctx, b: &BgmDef) {
        let included = cx.save.in_shuffle(b.id);
        if cx.save.set_in_shuffle(b.id, !included) {
            cx.sfx(if included {
                Sfx::UiMove
            } else {
                Sfx::UiConfirm
            });
            cx.persist();
        }
    }

    /// If every owned track is included, exclude them all; otherwise include them all.
    fn toggle_all_shuffle(&self, cx: &mut Ctx) {
        let owned: Vec<&'static str> = tracks::all_bgms()
            .into_iter()
            .filter(|b| cx.save.is_unlocked(b.id))
            .map(|b| b.id)
            .collect();
        let include = !all_owned_in_shuffle(&cx.save);
        let mut changed = false;
        for id in owned {
            changed |= cx.save.set_in_shuffle(id, include);
        }
        if changed {
            cx.sfx(if include { Sfx::UiConfirm } else { Sfx::UiMove });
            cx.persist();
        }
    }

    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
        let (mut bgms, locked): (Vec<&BgmDef>, Vec<&BgmDef>) = tracks::all_bgms()
            .into_iter()
            .partition(|b| cx.save.is_unlocked(b.id));
        bgms.extend(locked);
        if !self.init {
            self.init = true;
            self.focus = bgms
                .iter()
                .position(|b| b.id == cx.save.equipped_bgm)
                .unwrap_or(0);
            self.scroll
                .ensure_visible(self.focus as f32 * (ROW_H + ROW_GAP), ROW_H, VIEW.h);
        }
        let keys = cx.input.keys;
        if keys.back {
            return Nav::To(Dest::MainMenu);
        }
        let n = bgms.len();
        // `S` also counts as Down in `Keys::poll`; raw checks win so `S` only shuffles.
        let toggle_focused = mq::is_key_pressed(KeyCode::C);
        let toggle_all = mq::is_key_pressed(KeyCode::A);
        if keys.s {
            self.toggle_shuffle(cx);
        } else if toggle_focused {
            self.toggle_track_shuffle(cx, bgms[self.focus]);
        } else if toggle_all {
            self.toggle_all_shuffle(cx);
        } else if keys.up || keys.down {
            self.focus = wrap(self.focus, n, if keys.up { -1 } else { 1 });
            self.scroll
                .ensure_visible(self.focus as f32 * (ROW_H + ROW_GAP), ROW_H, VIEW.h);
            cx.sfx(Sfx::UiMove);
        }
        if keys.space {
            self.preview(cx, bgms[self.focus]);
        } else if keys.enter {
            self.use_track(cx, bgms[self.focus]);
        }
        let content_h = n as f32 * (ROW_H + ROW_GAP);
        let (input, dt) = (cx.input, cx.dt);
        self.scroll.update(&input, VIEW, content_h, dt);

        widgets::screen_bg(cx);
        let (deck_levels, row_levels) = self.eq_levels(cx);
        let mut action: Option<(usize, RowTap)> = None;
        for (i, b) in bgms.iter().enumerate() {
            let y = VIEW.y + 4.0 + i as f32 * (ROW_H + ROW_GAP) - self.scroll.offset;
            if y + ROW_H < VIEW.y || y > VIEW.y + VIEW.h {
                continue;
            }
            let r = Rect::new(18.0, y, 444.0, ROW_H);
            if let Some(tap) = self.draw_row(cx, b, r, i == self.focus, &row_levels)
                && VIEW.contains(cx.input.pointer.pos)
            {
                action = Some((i, tap));
            }
        }
        widgets::mask_outside(VIEW);
        widgets::scrollbar(VIEW, self.scroll.offset, content_h);
        let owned = bgms.iter().filter(|b| cx.save.is_unlocked(b.id)).count() as u32;
        widgets::progress_line(cx, OWN_BAR, "OWNED", owned, bgms.len() as u32);
        if let Some((i, tap)) = action {
            self.focus = i;
            match tap {
                RowTap::Use => self.use_track(cx, bgms[i]),
                RowTap::Preview => self.preview(cx, bgms[i]),
                RowTap::ToggleShuffle => self.toggle_track_shuffle(cx, bgms[i]),
            }
        }
        let deck = self.draw_deck(cx, &deck_levels);
        if deck.shuffle {
            self.toggle_shuffle(cx);
        }
        if deck.toggle_all {
            self.toggle_all_shuffle(cx);
        }
        if widgets::back_button(cx) {
            return Nav::To(Dest::MainMenu);
        }
        Nav::Stay
    }

    /// Returns the tap the row received, if any.
    fn draw_row(
        &self,
        cx: &Ctx,
        b: &BgmDef,
        r: Rect,
        focused: bool,
        eq_levels: &[f32],
    ) -> Option<RowTap> {
        let p = &cx.input.pointer;
        let ur = use_rect(r);
        let cr = check_target(r);
        let held = p.held_still(r) && !ur.contains(p.pos) && !cr.contains(p.pos);
        let rr = Rect::new(r.x, r.y + if held { 2.0 } else { 0.0 }, r.w, r.h);
        let unlocked = cx.save.is_unlocked(b.id);
        let playing = cx.audio.current_bgm() == Some(b.id);
        let is_eq = cx.save.equipped_bgm == b.id;
        let def = content::item(b.id);
        let border = def.map_or(pal::INK, origin_color);
        let fill = if playing {
            pal::rgb(0xECFEFF)
        } else if unlocked {
            pal::CARD
        } else {
            pal::rgb(0xE2E8F0)
        };
        render::panel_colored(rr, fill, border);
        let tc = if unlocked { pal::INK } else { pal::MUTED };
        let text_x = if playing {
            render::icons::equalizer(v2(rr.x + 22.0, rr.y + 20.0), 16.0, eq_levels);
            rr.x + 38.0
        } else {
            rr.x + 14.0
        };
        let title_rect = render::draw_text(
            &cx.fonts.bold,
            b.title,
            16.0,
            v2(text_x, rr.y + 12.0),
            tc,
            Align::Left,
            None,
        );
        let sub = if unlocked {
            let bpm = format!("{} BPM", b.bpm);
            let room = check_center(r).x - CHECK_TARGET / 2.0 - 6.0 - (r.x + 14.0);
            match def.and_then(super::obtained_text) {
                Some(how) => {
                    let full = format!("{bpm} - {how}");
                    if render::text_width(&cx.fonts.bold, &full, 11.0) <= room {
                        full
                    } else {
                        how
                    }
                }
                None => bpm,
            }
        } else if let Some(content::Source::Owns(ids)) = def.map(|d| d.source) {
            super::owned_set_lock_text(ids)
        } else if matches!(def.map(|d| d.source), Some(content::Source::Achievement(_))) {
            "LOCKED - MILESTONE".to_string()
        } else {
            "LOCKED - GACHA".to_string()
        };
        let sub_x = if unlocked {
            rr.x + 14.0
        } else {
            render::icons::padlock(v2(rr.x + 20.0, rr.y + 40.0), 10.0, pal::MUTED);
            rr.x + 28.0
        };
        render::draw_text(
            &cx.fonts.bold,
            &sub,
            11.0,
            v2(sub_x, rr.y + 34.0),
            pal::MUTED,
            Align::Left,
            None,
        );
        if content::BGMS.iter().any(|builtin| builtin.id == b.id) {
            ai_badge(cx, v2(title_rect.x + title_rect.w + 8.0, rr.y + 9.0));
        }
        let (label, style) = if is_eq {
            ("IN USE", Style::Primary)
        } else if unlocked {
            ("USE", Style::Normal)
        } else {
            ("USE", Style::Disabled)
        };
        let used = widgets::button_ex(cx, ur, label, 13.0, style, false, true);
        if unlocked {
            draw_checkbox(cx, r, cx.save.in_shuffle(b.id), cx.save.bgm_shuffle);
        }
        if focused {
            widgets::focus_ring(rr, cx.time);
        }
        if used {
            Some(RowTap::Use)
        } else if p.tapped_still(r) && !ur.contains(p.start) {
            if unlocked && cr.contains(p.start) {
                Some(RowTap::ToggleShuffle)
            } else {
                Some(RowTap::Preview)
            }
        } else {
            None
        }
    }

    /// Cassette deck card; reports which of its pills were tapped.
    fn draw_deck(&self, cx: &Ctx, eq_levels: &[f32]) -> DeckTaps {
        let deck = Rect::new(12.0, 64.0, 456.0, 176.0);
        render::panel_colored(deck, pal::rgb(0x1E1B2E), pal::INK);
        let cur = cx
            .audio
            .current_bgm()
            .and_then(content::bgm)
            .or_else(|| content::bgm(&cx.save.equipped_bgm));
        let f = &cx.fonts;
        // Narrowed and moved left to leave room for the toggle-all pill.
        render::icons::equalizer(v2(114.0, 156.0), 136.0, eq_levels);
        let (title, mood) = cur.map_or(("", ""), |b| (b.title, b.mood));
        render::draw_text(
            &f.bold,
            "NOW PLAYING",
            11.0,
            v2(280.0, 80.0),
            pal::MINT_LIGHT,
            Align::Left,
            None,
        );
        let mut y = 98.0;
        for line in render::wrap_text(&f.bold, title, 16.0, 176.0)
            .iter()
            .take(2)
        {
            render::draw_text(
                &f.bold,
                line,
                16.0,
                v2(280.0, y),
                pal::WHITE,
                Align::Left,
                None,
            );
            y += 20.0;
        }
        for line in render::wrap_text(&f.regular, mood, 11.0, 176.0)
            .iter()
            .take(3)
        {
            render::draw_text(
                &f.regular,
                line,
                11.0,
                v2(280.0, y + 2.0),
                pal::CARD_SHADOW,
                Align::Left,
                None,
            );
            y += 14.0;
        }
        let label = if cx.save.bgm_shuffle {
            "SHUFFLE: ON"
        } else {
            "SHUFFLE: OFF"
        };
        let style = if cx.save.bgm_shuffle {
            Style::Primary
        } else {
            Style::Normal
        };
        let all_in = all_owned_in_shuffle(&cx.save);
        let all_label = if all_in { "ALL OFF" } else { "ALL ON" };
        DeckTaps {
            shuffle: widgets::button_ex(cx, SHUFFLE_RECT, label, 13.0, style, false, false),
            toggle_all: widgets::button_ex(
                cx,
                ALL_RECT,
                all_label,
                12.0,
                Style::Normal,
                false,
                false,
            ),
        }
    }
}

/// Whether every owned track is in the shuffle pool (the toggle-all action then excludes all).
fn all_owned_in_shuffle(save: &crate::save::SaveData) -> bool {
    all_bgms_owned_in_shuffle(&tracks::all_bgms(), save)
}

fn all_bgms_owned_in_shuffle(bgms: &[&BgmDef], save: &crate::save::SaveData) -> bool {
    let mut owned = false;
    for b in bgms {
        if save.is_unlocked(b.id) {
            owned = true;
            if !save.in_shuffle(b.id) {
                return false;
            }
        }
    }
    owned
}

/// Drawn shuffle checkbox on an owned row: mint + check when included, empty
/// otherwise; faded while shuffle itself is OFF but still tappable.
fn draw_checkbox(cx: &Ctx, row: Rect, included: bool, shuffle_on: bool) {
    let c = check_center(row);
    let r = Rect::new(
        c.x - CHECK_SIZE / 2.0,
        c.y - CHECK_SIZE / 2.0,
        CHECK_SIZE,
        CHECK_SIZE,
    );
    let held = cx.input.pointer.held_still(check_target(row));
    let r = if held {
        Rect::new(r.x, r.y + 2.0, r.w, r.h)
    } else {
        r
    };
    let dim = |col: macroquad::color::Color| {
        if shuffle_on {
            col
        } else {
            pal::fade(col, 0.45)
        }
    };
    if included {
        render::rounded_rect(r, 6.0, dim(pal::MINT), Some((dim(pal::INK), 2.0)));
        render::icons::check(c, CHECK_SIZE * 0.7, dim(pal::INK));
    } else {
        render::rounded_rect(r, 6.0, dim(pal::CARD), Some((dim(pal::INK), 2.0)));
    }
}

/// Which deck pills were tapped.
struct DeckTaps {
    shuffle: bool,
    toggle_all: bool,
}

/// The seven built-in tracks were composed by coding agents; the owner wants that disclosed.
fn ai_badge(cx: &Ctx, top_left: macroquad::math::Vec2) {
    const LABEL: &str = "AI GENERATED";
    const SIZE: f32 = 9.0;
    let w = render::text_width(&cx.fonts.bold, LABEL, SIZE) + 12.0;
    let r = Rect::new(top_left.x, top_left.y, w, 16.0);
    render::shapes::pill(r, pal::rgb(0xF1F5F9), Some((pal::rgb(0x64748B), 1.5)));
    render::text_in_rect(&cx.fonts.bold, LABEL, SIZE, r, pal::rgb(0x334155));
}
