//! Settings (DESIGN §5.2, §13.5): volume steppers/bars, toggle rows, save-code
//! export/import and the reset-save modal. Every change is saved (sliders save when
//! released).

use macroquad::math::Rect;

use super::nav::wrap;
use super::widgets::{self, Style};
use super::{Ctx, Dest, Nav, Steering, fmt_thousands, tilt_available};
use crate::audio::Sfx;
use crate::render::{self, Align, palette as pal, v2};
use crate::save::transfer::{self, ImportError};
use crate::save::{ChatFrequency, SaveData};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Volume(usize),
    Steering,
    TiltSens,
    TouchHud,
    Chat,
    Export,
    Import,
    Reset,
}

enum Modal {
    Wipe,
    /// Hidden debug menu: five taps on the SETTINGS title.
    Debug,
    /// A decoded save code waiting for the player to confirm the overwrite.
    Import(Box<SaveData>),
}

const VOL_LABELS: [&str; 3] = ["MASTER", "BGM", "SFX"];

/// Taps on the SETTINGS title that open the debug menu, each within this many seconds
/// of the last.
const DEBUG_TAPS: u32 = 5;
const DEBUG_TAP_GAP_S: f32 = 1.5;
/// Debug menu runs: just below the Stage 2 line and the World's End line.
const DEBUG_STARTS: [u32; 2] = [2450, 4950];

pub struct Settings {
    from_pause: bool,
    focus: usize,
    modal: Option<Modal>,
    /// Modal button focus: 0 = CANCEL, 1 = the confirm button.
    modal_focus: usize,
    /// IMPORT SAVE asked for the clipboard and waits for it (async on web).
    reading_clipboard: bool,
    /// Taps on the title so far, and when the last one came.
    title_taps: u32,
    last_title_tap: f32,
}

/// Snap a volume to 10% steps in 0..=1.
pub fn snap_volume(v: f32) -> f32 {
    ((v * 10.0).round() / 10.0).clamp(0.0, 1.0)
}

/// Tilt sensitivity stepped 0.6..1.6, wrapping.
pub fn next_tilt_sens(v: f32, delta: i32) -> f32 {
    let steps = ((v - 0.6) * 10.0).round() as i32;
    (wrap(steps.clamp(0, 10) as usize, 11, delta) as f32 * 0.1 + 0.6).clamp(0.6, 1.6)
}

impl Settings {
    pub fn new(from_pause: bool) -> Settings {
        Settings {
            from_pause,
            focus: 0,
            modal: None,
            modal_focus: 0,
            reading_clipboard: false,
            title_taps: 0,
            last_title_tap: 0.0,
        }
    }

    fn exit(&self) -> Nav {
        if self.from_pause {
            Nav::To(Dest::ResumeRun)
        } else {
            Nav::To(Dest::MainMenu)
        }
    }

    /// Save codes and reset are hidden from the pause menu so a run in progress never
    /// straddles a save swap.
    fn items(&self, cx: &Ctx) -> Vec<Item> {
        let mut v = vec![
            Item::Volume(0),
            Item::Volume(1),
            Item::Volume(2),
            Item::Steering,
        ];
        if cx.steering() == Steering::Tilt {
            v.push(Item::TiltSens);
        }
        v.push(Item::TouchHud);
        v.push(Item::Chat);
        if !self.from_pause {
            v.extend([Item::Export, Item::Import, Item::Reset]);
        }
        v
    }

    fn volume_mut(cx: &mut Ctx, i: usize) -> &mut f32 {
        match i {
            0 => &mut cx.save.master_volume,
            1 => &mut cx.save.bgm_volume,
            _ => &mut cx.save.sfx_volume,
        }
    }

    fn set_volume(cx: &mut Ctx, i: usize, v: f32) {
        let v = snap_volume(v);
        let slot = Self::volume_mut(cx, i);
        if (*slot - v).abs() > 1e-4 {
            *slot = v;
            cx.apply_volumes();
            cx.mark_dirty();
            cx.sfx(Sfx::UiMove);
        }
    }

    /// Left/right (`delta`) or activate (`delta == 0`) an item.
    fn adjust(&mut self, cx: &mut Ctx, item: Item, delta: i32) {
        match item {
            Item::Volume(i) => {
                let cur = *Self::volume_mut(cx, i);
                let d = if delta == 0 { 0.1 } else { delta as f32 * 0.1 };
                let next = if delta == 0 && cur >= 0.999 {
                    0.0
                } else {
                    cur + d
                };
                Self::set_volume(cx, i, next);
            }
            Item::Steering => {
                let next = cx.steering().next(tilt_available());
                cx.save.touch_control_mode = next.id().to_string();
                cx.sfx(Sfx::UiConfirm);
                cx.persist();
            }
            Item::TiltSens => {
                let d = if delta == 0 { 1 } else { delta };
                cx.save.tilt_sensitivity = next_tilt_sens(cx.save.tilt_sensitivity, d);
                cx.sfx(Sfx::UiMove);
                cx.persist();
            }
            Item::TouchHud => {
                cx.save.touch_hud_mode = cx.touch_hud().next().id().to_string();
                cx.sfx(Sfx::UiConfirm);
                cx.persist();
            }
            Item::Chat => {
                let next = ChatFrequency::from_id(&cx.save.chat_frequency).next();
                cx.save.chat_frequency = next.id().to_string();
                cx.sfx(Sfx::UiConfirm);
                cx.persist();
            }
            Item::Export => {
                if delta == 0 {
                    self.export(cx);
                }
            }
            Item::Import => {
                if delta == 0 && !self.reading_clipboard {
                    crate::clipboard::request_text();
                    self.reading_clipboard = true;
                    cx.sfx(Sfx::UiConfirm);
                }
            }
            Item::Reset => {
                if delta == 0 {
                    self.open_modal(Modal::Wipe);
                    cx.sfx(Sfx::UiConfirm);
                }
            }
        }
    }

    fn open_modal(&mut self, modal: Modal) {
        self.modal = Some(modal);
        self.modal_focus = 0;
    }

    fn export(&mut self, cx: &mut Ctx) {
        match crate::clipboard::set_text(&transfer::export_code(&cx.save)) {
            Ok(()) => {
                cx.sfx(Sfx::UiConfirm);
                cx.toasts.push("SAVE CODE COPIED", pal::MINT);
            }
            Err(e) => {
                eprintln!("export save: {e}");
                cx.toasts.push("COPY FAILED", pal::DANGER);
            }
        }
    }

    /// Finish an IMPORT SAVE once the clipboard text is in: confirm a valid code, toast
    /// anything else.
    fn poll_import(&mut self, cx: &mut Ctx) {
        if !self.reading_clipboard {
            return;
        }
        let Some(text) = crate::clipboard::take_text() else {
            return;
        };
        self.reading_clipboard = false;
        match text.as_deref().map(transfer::import_code) {
            Some(Ok(data)) => self.open_modal(Modal::Import(Box::new(data))),
            Some(Err(ImportError::Damaged)) => {
                cx.toasts.push("SAVE CODE IS DAMAGED", pal::DANGER);
            }
            None | Some(Err(ImportError::NoCode)) => {
                cx.toasts.push("NO SAVE CODE ON THE CLIPBOARD", pal::DANGER);
            }
        }
    }
}

fn vol_row_y(i: usize) -> f32 {
    96.0 + i as f32 * 60.0
}

const MINUS_X: f32 = 108.0;
const BAR: (f32, f32) = (164.0, 220.0);
const PLUS_X: f32 = 392.0;

fn bar_rect(i: usize) -> Rect {
    Rect::new(BAR.0, vol_row_y(i), BAR.1, 48.0)
}

impl Settings {
    /// Rect of the focusable control for `item` at list position `pos`. Below the
    /// volumes: one toggle per row, EXPORT and IMPORT side by side, then RESET.
    fn item_rect(items: &[Item], pos: usize) -> Rect {
        let row = |r: usize| 290.0 + r as f32 * 72.0;
        let toggles = items
            .iter()
            .filter(|i| {
                matches!(
                    i,
                    Item::Steering | Item::TiltSens | Item::TouchHud | Item::Chat
                )
            })
            .count();
        match items[pos] {
            Item::Volume(i) => Rect::new(14.0, vol_row_y(i), 452.0, 48.0),
            Item::Export => Rect::new(18.0, row(toggles), 214.0, 52.0),
            Item::Import => Rect::new(248.0, row(toggles), 214.0, 52.0),
            Item::Reset => Rect::new(110.0, row(toggles + 1) + 10.0, 260.0, 50.0),
            _ => Rect::new(18.0, row(pos - 3), 444.0, 52.0),
        }
    }

    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
        self.poll_import(cx);
        if self.modal.is_some() {
            return self.modal_frame(cx);
        }
        let items = self.items(cx);
        self.focus = self.focus.min(items.len() - 1);
        let keys = cx.input.keys;
        if keys.back {
            cx.flush();
            return self.exit();
        }
        if keys.up || keys.down {
            self.focus = wrap(self.focus, items.len(), if keys.up { -1 } else { 1 });
            cx.sfx(Sfx::UiMove);
        }
        if keys.left || keys.right {
            let d = if keys.left { -1 } else { 1 };
            match items[self.focus] {
                Item::Volume(_) | Item::TiltSens | Item::Chat => {
                    self.adjust(cx, items[self.focus], d);
                }
                // The two save-code buttons share a row.
                Item::Export if d > 0 => self.focus += 1,
                Item::Import if d < 0 => self.focus -= 1,
                _ => {}
            }
        }
        if keys.confirm() {
            self.adjust(cx, items[self.focus], 0);
        }

        widgets::screen_bg(cx);
        widgets::header(cx, "SETTINGS", 22.0);
        if cx.input.pointer.tapped(Rect::new(170.0, 0.0, 140.0, 44.0)) {
            self.note_title_tap(cx);
        }
        let mut hit: Option<(usize, i32)> = None;
        for (pos, &item) in items.iter().enumerate() {
            let focused = pos == self.focus;
            match item {
                Item::Volume(i) => {
                    if let Some(d) = self.draw_volume(cx, i, focused) {
                        hit = Some((pos, d));
                    }
                }
                Item::Export | Item::Import => {
                    let r = Self::item_rect(&items, pos);
                    let label = match item {
                        Item::Export => "EXPORT SAVE",
                        _ if self.reading_clipboard => "READING...",
                        _ => "IMPORT SAVE",
                    };
                    if widgets::button(cx, r, label, Style::Normal, focused) {
                        hit = Some((pos, 0));
                    }
                }
                Item::Reset => {
                    let r = Self::item_rect(&items, pos);
                    if widgets::button(cx, r, "RESET SAVE DATA", Style::Danger, focused) {
                        hit = Some((pos, 0));
                    }
                }
                _ => {
                    let r = Self::item_rect(&items, pos);
                    let label = self.toggle_label(cx, item);
                    if widgets::button_ex(cx, r, &label, 16.0, Style::Normal, focused, false) {
                        hit = Some((pos, 0));
                    }
                }
            }
        }
        if let Some((pos, d)) = hit {
            self.focus = pos;
            if d != 2 {
                self.adjust(cx, items[pos], d);
            }
        }
        if !tilt_available() {
            let pos = items.iter().position(|&i| i == Item::Steering).unwrap_or(0);
            let r = Self::item_rect(&items, pos);
            let note = "TILT (UNAVAILABLE)";
            render::draw_text(
                &cx.fonts.bold,
                note,
                11.0,
                v2(r.x + r.w - 12.0, r.y + r.h + 4.0),
                pal::MUTED,
                Align::Right,
                None,
            );
        }
        let hint = "CHANGES SAVE AUTOMATICALLY";
        render::draw_text(
            &cx.fonts.bold,
            hint,
            11.0,
            v2(240.0, 744.0 + render::EXTRA_H),
            pal::MUTED,
            Align::Center,
            None,
        );
        if widgets::back_button(cx) {
            cx.flush();
            return self.exit();
        }
        Nav::Stay
    }

    fn toggle_label(&self, cx: &Ctx, item: Item) -> String {
        match item {
            Item::Steering => format!("TOUCH STEERING: {}", cx.steering().label()),
            Item::TiltSens => format!("TILT SENSITIVITY: {:.1}", cx.save.tilt_sensitivity),
            Item::TouchHud => format!("TOUCH HUD: {}", cx.touch_hud().label()),
            Item::Chat => format!(
                "CHAT: {}",
                ChatFrequency::from_id(&cx.save.chat_frequency).label()
            ),
            _ => String::new(),
        }
    }

    /// Volume row: label, [-], draggable bar, [+]. Returns a step delta (+/-1) when a
    /// stepper was tapped, or 2 when the bar set the value directly.
    fn draw_volume(&self, cx: &mut Ctx, i: usize, focused: bool) -> Option<i32> {
        let y = vol_row_y(i);
        let f = cx.fonts.bold;
        render::draw_text(
            &f,
            VOL_LABELS[i],
            16.0,
            v2(22.0, y + 16.0),
            pal::INK,
            Align::Left,
            None,
        );
        let minus = Rect::new(MINUS_X, y, 48.0, 48.0);
        let plus = Rect::new(PLUS_X, y, 48.0, 48.0);
        let mut out = None;
        if widgets::icon_button(
            cx,
            minus,
            Some(&|c, s, col| render::icons::minus(c, s, col)),
            None,
            22.0,
            Style::Normal,
            false,
        ) {
            out = Some(-1);
        }
        if widgets::icon_button(
            cx,
            plus,
            Some(&|c, s, col| render::icons::plus(c, s, col)),
            None,
            22.0,
            Style::Normal,
            false,
        ) {
            out = Some(1);
        }
        let bar = bar_rect(i);
        let p = cx.input.pointer;
        if p.down && bar.contains(p.start) {
            let v = (p.pos.x - bar.x) / bar.w;
            Self::set_volume(cx, i, v);
            out = Some(2);
        }
        let v = *Self::volume_mut(cx, i);
        let track = Rect::new(bar.x, bar.y + 14.0, bar.w, 20.0);
        render::pill(track, pal::CARD, Some((pal::INK, 2.0)));
        if v > 0.0 {
            let fill = Rect::new(track.x, track.y, (track.w * v).max(track.h), track.h);
            render::pill(fill, pal::MINT, Some((pal::INK, 2.0)));
        }
        let knob = v2(track.x + track.w * v, track.y + track.h / 2.0);
        render::circle(knob, 12.0, pal::CARD, Some((pal::INK, 2.0)));
        let pct = format!("{}%", (v * 100.0).round() as u32);
        render::text_in_rect(&f, &pct, 11.0, track, pal::INK);
        if focused {
            widgets::focus_ring(Rect::new(14.0, y, 452.0, 48.0), cx.time);
        }
        out
    }

    /// Debug capture (`--screen-shot settings_debug`): the debug menu open.
    pub fn shot_debug(&mut self) {
        self.open_modal(Modal::Debug);
    }

    fn note_title_tap(&mut self, cx: &mut Ctx) {
        if cx.time - self.last_title_tap > DEBUG_TAP_GAP_S {
            self.title_taps = 0;
        }
        self.title_taps += 1;
        self.last_title_tap = cx.time;
        if self.title_taps >= DEBUG_TAPS {
            self.title_taps = 0;
            self.open_modal(Modal::Debug);
            cx.sfx(Sfx::UiConfirm);
        }
    }

    /// The debug menu: start a debug run below a stage line, or close.
    fn debug_frame(&mut self, cx: &mut Ctx) -> Nav {
        let keys = cx.input.keys;
        let count = DEBUG_STARTS.len() + 1;
        if keys.back {
            self.modal = None;
            return Nav::Stay;
        }
        if keys.up || keys.down {
            self.modal_focus = wrap(self.modal_focus, count, if keys.up { -1 } else { 1 });
            cx.sfx(Sfx::UiMove);
        }
        let mut choice = keys.confirm().then_some(self.modal_focus);
        widgets::screen_bg(cx);
        widgets::dim(0.6);
        let dy = render::EXTRA_H / 2.0;
        let card = Rect::new(60.0, 240.0 + dy, 360.0, 300.0);
        render::panel(card);
        let f = &cx.fonts;
        render::draw_text(
            &f.bold,
            "DEBUG",
            22.0,
            v2(240.0, 272.0 + dy),
            pal::INK,
            Align::Center,
            None,
        );
        super::caption(
            f,
            "Debug runs never save; restart to leave.",
            240.0,
            300.0 + dy,
        );
        for i in 0..count {
            let r = Rect::new(100.0, 330.0 + dy + i as f32 * 66.0, 280.0, 52.0);
            let (label, style) = match DEBUG_STARTS.get(i) {
                Some(m) => (format!("START AT {} M", fmt_thousands(*m)), Style::Normal),
                None => ("CLOSE".to_string(), Style::Normal),
            };
            if widgets::button(cx, r, &label, style, self.modal_focus == i) {
                choice = Some(i);
            }
        }
        match choice.map(|i| DEBUG_STARTS.get(i)) {
            Some(Some(&m)) => {
                self.modal = None;
                cx.enter_debug(m);
                cx.sfx(Sfx::UiConfirm);
                Nav::To(Dest::NewRun(super::play::RunIntro::None))
            }
            Some(None) => {
                self.modal = None;
                cx.sfx(Sfx::UiMove);
                Nav::Stay
            }
            None => Nav::Stay,
        }
    }

    fn modal_frame(&mut self, cx: &mut Ctx) -> Nav {
        if matches!(self.modal, Some(Modal::Debug)) {
            return self.debug_frame(cx);
        }
        let keys = cx.input.keys;
        let mut sel = self.modal_focus;
        if keys.back {
            self.modal = None;
            return Nav::Stay;
        }
        if keys.left || keys.right {
            sel = 1 - sel;
            cx.sfx(Sfx::UiMove);
        }
        let mut choice = if keys.confirm() { Some(sel) } else { None };
        widgets::screen_bg(cx);
        widgets::dim(0.6);
        let dy = render::EXTRA_H / 2.0;
        let card = Rect::new(40.0, 280.0 + dy, 400.0, 200.0);
        render::panel(card);
        let (title, confirm, lines) = match &self.modal {
            Some(Modal::Import(data)) => (
                "REPLACE THIS SAVE?",
                "IMPORT",
                [
                    "Your progress becomes the save code's.".to_string(),
                    format!(
                        "CODE: BEST {}m, {} MONEY",
                        fmt_thousands(data.best_height_m),
                        fmt_thousands(data.money)
                    ),
                ],
            ),
            _ => (
                "WIPE ALL PROGRESS?",
                "WIPE SAVE",
                [
                    "Money, unlocks and milestones will be lost.".to_string(),
                    String::new(),
                ],
            ),
        };
        let f = &cx.fonts;
        render::draw_text(
            &f.bold,
            title,
            22.0,
            v2(240.0, 310.0 + dy),
            pal::DANGER,
            Align::Center,
            None,
        );
        super::caption(f, &lines[0], 240.0, 344.0 + dy);
        super::caption(f, &lines[1], 240.0, 364.0 + dy);
        let cancel = Rect::new(82.0, 398.0 + dy, 140.0, 52.0);
        let ok = Rect::new(258.0, 398.0 + dy, 140.0, 52.0);
        if widgets::button(cx, cancel, "CANCEL", Style::Normal, sel == 0) {
            choice = Some(0);
        }
        if widgets::button(cx, ok, confirm, Style::Danger, sel == 1) {
            choice = Some(1);
        }
        self.modal_focus = sel;
        match choice {
            Some(1) => match self.modal.take() {
                Some(Modal::Import(data)) => {
                    cx.import_save(*data);
                    cx.sfx(Sfx::UiConfirm);
                    cx.toasts.push("SAVE IMPORTED", pal::MINT);
                }
                _ => {
                    cx.wipe_save();
                    cx.sfx(Sfx::UiConfirm);
                    cx.toasts.push("SAVE WIPED. FRESH DEBUT!", pal::DANGER);
                }
            },
            Some(_) => {
                self.modal = None;
                cx.sfx(Sfx::UiMove);
            }
            None => {}
        }
        Nav::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_snaps_to_tenths() {
        assert_eq!(snap_volume(0.44), 0.4);
        assert_eq!(snap_volume(0.46), 0.5);
        assert_eq!(snap_volume(1.3), 1.0);
        assert_eq!(snap_volume(-0.2), 0.0);
    }

    #[test]
    fn tilt_sensitivity_wraps_in_range() {
        assert!((next_tilt_sens(1.0, 1) - 1.1).abs() < 1e-4);
        assert!((next_tilt_sens(1.6, 1) - 0.6).abs() < 1e-4);
        assert!((next_tilt_sens(0.6, -1) - 1.6).abs() < 1e-4);
    }
}
