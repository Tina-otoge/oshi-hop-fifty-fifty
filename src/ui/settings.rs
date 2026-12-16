//! Settings (DESIGN §5.2, §13.5): volume steppers/bars, toggle rows, reset-save modal.
//! Every change is saved (sliders save when released).

use macroquad::math::Rect;

use super::nav::wrap;
use super::widgets::{self, Style};
use super::{Ctx, Dest, Nav, Steering, tilt_available};
use crate::audio::Sfx;
use crate::save::ChatFrequency;
use crate::render::{self, Align, palette as pal, v2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Volume(usize),
    Steering,
    TiltSens,
    TouchHud,
    Chat,
    Reset,
}

const VOL_LABELS: [&str; 3] = ["MASTER", "BGM", "SFX"];

pub struct Settings {
    from_pause: bool,
    focus: usize,
    /// `Some(focus)` while the reset modal is open (0 = CANCEL, 1 = WIPE SAVE).
    modal: Option<usize>,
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
        }
    }

    fn exit(&self) -> Nav {
        if self.from_pause {
            Nav::To(Dest::ResumeRun)
        } else {
            Nav::To(Dest::MainMenu)
        }
    }

    /// Reset is hidden from the pause menu so a run in progress never straddles a wipe.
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
            v.push(Item::Reset);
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
            Item::Reset => {
                if delta == 0 {
                    self.modal = Some(0);
                    cx.sfx(Sfx::UiConfirm);
                }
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
    /// Rect of the focusable control for `item` at list position `pos`.
    fn item_rect(items: &[Item], pos: usize) -> Rect {
        match items[pos] {
            Item::Volume(i) => Rect::new(14.0, vol_row_y(i), 452.0, 48.0),
            Item::Reset => Rect::new(110.0, 310.0 + (pos as f32 - 3.0) * 72.0, 260.0, 50.0),
            _ => Rect::new(18.0, 290.0 + (pos as f32 - 3.0) * 72.0, 444.0, 52.0),
        }
    }

    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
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
            if matches!(
                items[self.focus],
                Item::Volume(_) | Item::TiltSens | Item::Chat
            ) {
                self.adjust(cx, items[self.focus], d);
            }
        }
        if keys.confirm() {
            self.adjust(cx, items[self.focus], 0);
        }

        widgets::screen_bg(cx);
        widgets::header(cx, "SETTINGS", 22.0);
        let mut hit: Option<(usize, i32)> = None;
        for (pos, &item) in items.iter().enumerate() {
            let focused = pos == self.focus;
            match item {
                Item::Volume(i) => {
                    if let Some(d) = self.draw_volume(cx, i, focused) {
                        hit = Some((pos, d));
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
            v2(240.0, 744.0),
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
        let f = cx.fonts.bold.clone();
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

    fn modal_frame(&mut self, cx: &mut Ctx) -> Nav {
        let keys = cx.input.keys;
        let mut sel = self.modal.unwrap_or(0);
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
        let card = Rect::new(40.0, 280.0, 400.0, 200.0);
        render::panel(card);
        let f = &cx.fonts;
        render::draw_text(
            &f.bold,
            "WIPE ALL PROGRESS?",
            22.0,
            v2(240.0, 310.0),
            pal::DANGER,
            Align::Center,
            None,
        );
        super::caption(
            f,
            "Money, unlocks and milestones will be lost.",
            240.0,
            350.0,
        );
        let cancel = Rect::new(82.0, 398.0, 140.0, 52.0);
        let wipe = Rect::new(258.0, 398.0, 140.0, 52.0);
        if widgets::button(cx, cancel, "CANCEL", Style::Normal, sel == 0) {
            choice = Some(0);
        }
        if widgets::button(cx, wipe, "WIPE SAVE", Style::Danger, sel == 1) {
            choice = Some(1);
        }
        self.modal = Some(sel);
        match choice {
            Some(1) => {
                self.modal = None;
                cx.wipe_save();
                cx.sfx(Sfx::UiConfirm);
                cx.toasts.push("SAVE WIPED. FRESH DEBUT!", pal::DANGER);
            }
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
