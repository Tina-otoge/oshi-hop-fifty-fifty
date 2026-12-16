//! Jukebox (DESIGN §5.2, §13.5): cassette deck with BPM equalizer + SHUFFLE pill, and a
//! scrollable track list. Row body previews (plays the BGM, owned or not);
//! `[ USE ]` sets the run BGM (owned tracks only).
//! Keys: Up/Down focus, Space preview, Enter use, S shuffle.

use macroquad::math::Rect;

use super::nav::wrap;
use super::widgets::{self, Style};
use super::{Ctx, Dest, Nav, Scroll, item_rarity, rarity_char};
use crate::audio::{Sfx, spectrum};
use crate::content::{self, BgmDef, tracks};
use crate::render::{self, Align, palette as pal, v2};

const VIEW: Rect = Rect {
    x: 0.0,
    y: 252.0,
    w: 480.0,
    h: 520.0,
};
const ROW_H: f32 = 56.0;
const ROW_GAP: f32 = 8.0;
const SHUFFLE_RECT: Rect = Rect {
    x: 296.0,
    y: 176.0,
    w: 156.0,
    h: 48.0,
};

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

    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
        let bgms = tracks::all_bgms();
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
        if keys.s {
            self.toggle_shuffle(cx);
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
        let mut action: Option<(usize, bool)> = None;
        for (i, b) in bgms.iter().enumerate() {
            let y = VIEW.y + 4.0 + i as f32 * (ROW_H + ROW_GAP) - self.scroll.offset;
            if y + ROW_H < VIEW.y || y > VIEW.y + VIEW.h {
                continue;
            }
            let r = Rect::new(18.0, y, 444.0, ROW_H);
            if let Some(use_it) = self.draw_row(cx, b, r, i == self.focus, &row_levels)
                && VIEW.contains(cx.input.pointer.pos)
            {
                action = Some((i, use_it));
            }
        }
        widgets::mask_outside(VIEW);
        widgets::scrollbar(VIEW, self.scroll.offset, content_h);
        if let Some((i, use_it)) = action {
            self.focus = i;
            if use_it {
                self.use_track(cx, bgms[i]);
            } else {
                self.preview(cx, bgms[i]);
            }
        }
        if self.draw_deck(cx, &deck_levels) {
            self.toggle_shuffle(cx);
        }
        if widgets::back_button(cx) {
            return Nav::To(Dest::MainMenu);
        }
        Nav::Stay
    }

    /// Returns `Some(true)` when USE was tapped, `Some(false)` for the row body.
    fn draw_row(
        &self,
        cx: &Ctx,
        b: &BgmDef,
        r: Rect,
        focused: bool,
        eq_levels: &[f32],
    ) -> Option<bool> {
        let p = &cx.input.pointer;
        let ur = use_rect(r);
        let held = p.held_still(r) && !ur.contains(p.pos);
        let rr = Rect::new(r.x, r.y + if held { 2.0 } else { 0.0 }, r.w, r.h);
        let unlocked = cx.save.is_unlocked(b.id);
        let playing = cx.audio.current_bgm() == Some(b.id);
        let is_eq = cx.save.equipped_bgm == b.id;
        let def = content::item(b.id);
        let border = def
            .and_then(item_rarity)
            .map_or(pal::INK, |r| render::rarity_color(rarity_char(r)));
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
        render::draw_text(
            &cx.fonts.bold,
            b.title,
            16.0,
            v2(text_x, rr.y + 12.0),
            tc,
            Align::Left,
            None,
        );
        let sub = if unlocked {
            format!("{} BPM", b.bpm)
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
        let (label, style) = if is_eq {
            ("IN USE", Style::Primary)
        } else if unlocked {
            ("USE", Style::Normal)
        } else {
            ("USE", Style::Disabled)
        };
        let used = widgets::button_ex(cx, ur, label, 13.0, style, false, true);
        if focused {
            widgets::focus_ring(rr, cx.time);
        }
        if used {
            Some(true)
        } else if p.tapped_still(r) && !ur.contains(p.start) {
            Some(false)
        } else {
            None
        }
    }

    /// Cassette deck card; returns true when SHUFFLE was tapped.
    fn draw_deck(&self, cx: &Ctx, eq_levels: &[f32]) -> bool {
        let deck = Rect::new(12.0, 64.0, 456.0, 176.0);
        render::panel_colored(deck, pal::rgb(0x1E1B2E), pal::INK);
        let cur = cx
            .audio
            .current_bgm()
            .and_then(content::bgm)
            .or_else(|| content::bgm(&cx.save.equipped_bgm));
        let f = &cx.fonts;
        render::icons::equalizer(v2(154.0, 156.0), 160.0, eq_levels);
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
        widgets::button_ex(cx, SHUFFLE_RECT, label, 13.0, style, false, false)
    }
}
