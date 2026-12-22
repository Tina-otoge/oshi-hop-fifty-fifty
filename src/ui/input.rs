//! Unified menu pointer (mouse + primary touch, which macroquad mirrors as the mouse) and a
//! keyboard snapshot (DESIGN §13.1, §13.5). Positions are logical 480x800 coordinates.

use macroquad::input::{self as mq, KeyCode, MouseButton, TouchPhase};
use macroquad::math::{Rect, Vec2};

use super::nav::Dir;
use crate::render;

/// Movement beyond this cancels a tap (scroll lists never buy/equip by accident).
pub const DRAG_THRESHOLD: f32 = 12.0;
/// Pixels scrolled per mouse-wheel event.
pub const WHEEL_STEP: f32 = 48.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    pub pos: Vec2,
    pub down: bool,
    /// Press began / ended this frame.
    pub pressed: bool,
    pub released: bool,
    pub start: Vec2,
    pub start_time: f32,
    /// Largest distance from `start` during the current (or just-ended) press.
    pub max_dist: f32,
    /// Movement since last frame while held.
    pub delta: Vec2,
}

impl Pointer {
    /// Advance one frame from the raw button state and logical position.
    pub fn update(&mut self, down: bool, pos: Vec2, now: f32) {
        let was_down = self.down;
        self.pressed = down && !was_down;
        self.released = !down && was_down;
        self.delta = if was_down && down {
            pos - self.pos
        } else {
            Vec2::ZERO
        };
        if self.pressed {
            self.start = pos;
            self.start_time = now;
            self.max_dist = 0.0;
        }
        if down || self.released {
            self.max_dist = self.max_dist.max(pos.distance(self.start));
        }
        self.pos = pos;
        self.down = down;
    }

    pub fn is_drag(&self) -> bool {
        self.max_dist > DRAG_THRESHOLD
    }

    /// Released inside `r` after a press that also began inside `r`.
    pub fn tapped(&self, r: Rect) -> bool {
        self.released && r.contains(self.start) && r.contains(self.pos)
    }

    /// `tapped` without dragging (rows inside scroll lists).
    pub fn tapped_still(&self, r: Rect) -> bool {
        self.tapped(r) && !self.is_drag()
    }

    /// Currently held on `r` (press feedback).
    pub fn held(&self, r: Rect) -> bool {
        self.down && r.contains(self.start) && r.contains(self.pos)
    }

    pub fn held_still(&self, r: Rect) -> bool {
        self.held(r) && !self.is_drag()
    }

    /// A tap released anywhere (title screen, gacha skip).
    pub fn tapped_anywhere(&self) -> bool {
        self.released && !self.is_drag()
    }

    /// Forget the current press so it cannot trigger anything else.
    pub fn consume(&mut self) {
        self.pressed = false;
        self.released = false;
        self.max_dist = f32::MAX;
    }
}

/// Edge-triggered keys for this frame (WASD mirrors arrows; `back` is Escape or Android Back).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub enter: bool,
    pub space: bool,
    pub back: bool,
    pub tab_prev: bool,
    pub tab_next: bool,
    /// Raw `S` (also counts as `down`); the Jukebox uses it for SHUFFLE.
    pub s: bool,
    pub r: bool,
    pub p: bool,
}

impl Keys {
    pub fn poll() -> Keys {
        let p = mq::is_key_pressed;
        Keys {
            up: p(KeyCode::Up) || p(KeyCode::W),
            down: p(KeyCode::Down) || p(KeyCode::S),
            left: p(KeyCode::Left) || p(KeyCode::A),
            right: p(KeyCode::Right) || p(KeyCode::D),
            enter: p(KeyCode::Enter) || p(KeyCode::KpEnter),
            space: p(KeyCode::Space),
            back: p(KeyCode::Escape) || p(KeyCode::Back),
            tab_prev: p(KeyCode::Q),
            tab_next: p(KeyCode::E) || p(KeyCode::Tab),
            s: p(KeyCode::S),
            r: p(KeyCode::R),
            p: p(KeyCode::P),
        }
    }

    pub fn confirm(&self) -> bool {
        self.enter || self.space
    }

    /// First navigation direction pressed this frame.
    pub fn dir(&self) -> Option<Dir> {
        if self.up {
            Some(Dir::Up)
        } else if self.down {
            Some(Dir::Down)
        } else if self.left {
            Some(Dir::Left)
        } else if self.right {
            Some(Dir::Right)
        } else {
            None
        }
    }

    pub fn any(&self) -> bool {
        *self != Keys::default()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub pointer: Pointer,
    pub keys: Keys,
    /// Mouse wheel in logical px (positive = wheel up = scroll toward the top).
    pub wheel: f32,
    /// Also folded into `keys.back`; screens where BACK quits the game check it to opt out.
    pub right_click: bool,
    touch_cancel: TouchCancel,
}

/// macroquad never releases its simulated mouse button when the system cancels a touch
/// (Android does so on every edge-swipe Back), so the button reads as held until the next
/// touch ends. This masks it meanwhile.
#[derive(Clone, Copy, Debug, Default)]
struct TouchCancel {
    active: bool,
}

impl TouchCancel {
    /// The real button state, from macroquad's and this frame's touch phases.
    fn filter(&mut self, down: bool, started: bool, cancelled: bool) -> bool {
        if cancelled {
            self.active = true;
        } else if started || !down {
            self.active = false;
        }
        down && !self.active
    }
}

impl Input {
    /// Poll macroquad for this frame. Returns whether any touch is active.
    pub fn poll(&mut self, now: f32) -> bool {
        let (mx, my) = mq::mouse_position();
        let pos = render::screen_to_logical(Vec2::new(mx, my));
        let touches = mq::touches();
        let any = |phase| touches.iter().any(|t| t.phase == phase);
        let cancelled = any(TouchPhase::Cancelled);
        let down = self.touch_cancel.filter(
            mq::is_mouse_button_down(MouseButton::Left),
            any(TouchPhase::Started),
            cancelled,
        );
        self.pointer.update(down, pos, now);
        if cancelled {
            self.pointer.consume();
        }
        self.keys = Keys::poll();
        self.right_click = mq::is_mouse_button_pressed(MouseButton::Right);
        self.keys.back |= self.right_click;
        let (_, wy) = mq::mouse_wheel();
        self.wheel = if wy == 0.0 {
            0.0
        } else {
            wy.signum() * WHEEL_STEP
        };
        !touches.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::v2;

    fn press_move_release(path: &[Vec2]) -> Pointer {
        let mut p = Pointer::default();
        p.update(false, path[0], 0.0);
        for (i, &pos) in path.iter().enumerate() {
            p.update(true, pos, i as f32 * 0.016);
        }
        p.update(false, *path.last().unwrap(), 1.0);
        p
    }

    #[test]
    fn short_press_is_a_tap() {
        let r = Rect::new(0.0, 0.0, 100.0, 50.0);
        let p = press_move_release(&[v2(10.0, 10.0), v2(15.0, 14.0)]);
        assert!(p.released && !p.down);
        assert!(p.tapped(r) && p.tapped_still(r) && p.tapped_anywhere());
    }

    #[test]
    fn drag_cancels_list_tap_but_not_button_tap() {
        let r = Rect::new(0.0, 0.0, 100.0, 100.0);
        let p = press_move_release(&[v2(50.0, 10.0), v2(50.0, 40.0), v2(50.0, 12.0)]);
        assert!(p.is_drag());
        assert!(p.tapped(r));
        assert!(!p.tapped_still(r));
        assert!(!p.tapped_anywhere());
    }

    #[test]
    fn cancelled_touch_releases_until_the_next_touch() {
        let mut c = TouchCancel::default();
        assert!(c.filter(true, true, false));
        assert!(!c.filter(true, false, true));
        assert!(!c.filter(true, false, false), "still stuck in macroquad");
        assert!(c.filter(true, true, false), "a new touch is a fresh press");
        assert!(c.filter(true, false, false));
        assert!(!c.filter(false, false, false));
    }

    #[test]
    fn release_outside_does_not_tap() {
        let r = Rect::new(0.0, 0.0, 50.0, 50.0);
        let p = press_move_release(&[v2(10.0, 10.0), v2(80.0, 10.0)]);
        assert!(!p.tapped(r));
    }

    #[test]
    fn delta_tracks_movement_while_held() {
        let mut p = Pointer::default();
        p.update(true, v2(0.0, 100.0), 0.0);
        assert!(p.pressed && p.delta == Vec2::ZERO);
        p.update(true, v2(0.0, 80.0), 0.1);
        assert!(!p.pressed);
        assert_eq!(p.delta, v2(0.0, -20.0));
        p.consume();
        assert!(p.is_drag());
    }
}
