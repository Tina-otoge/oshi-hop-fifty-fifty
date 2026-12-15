//! Multi-touch gameplay controls (DESIGN §13.2-§13.4), pure and unit-tested: steering
//! zones with "most recently pressed finger wins", DRAG follow and the pause button. The
//! mouse is fed in as one more finger.

use macroquad::math::{Rect, Vec2};

use crate::game::hud::{BAR_H, PAUSE_RECT};
use crate::ui::Steering;

pub const MOUSE_ID: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Began,
    Moved,
    Ended,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FingerEvent {
    pub id: u64,
    pub phase: Phase,
    pub pos: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Steer,
    Pause,
    Ignore,
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    role: Role,
    pos: Vec2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TouchOutput {
    pub steer: f32,
    pub drag_x: Option<f32>,
    pub pause: bool,
}

#[derive(Default)]
pub struct TouchControls {
    /// Active fingers in press order.
    fingers: Vec<Finger>,
}

fn in_rect(r: Rect, p: Vec2) -> bool {
    r.contains(p)
}

impl TouchControls {
    pub fn clear(&mut self) {
        self.fingers.clear();
    }

    pub fn update(&mut self, events: &[FingerEvent], mode: Steering) -> TouchOutput {
        let mut out = TouchOutput::default();
        for e in events {
            match e.phase {
                Phase::Began => {
                    self.fingers.retain(|f| f.id != e.id);
                    let role = if in_rect(PAUSE_RECT, e.pos) {
                        Role::Pause
                    } else if e.pos.y > BAR_H && mode != Steering::Tilt {
                        Role::Steer
                    } else {
                        Role::Ignore
                    };
                    self.fingers.push(Finger {
                        id: e.id,
                        role,
                        pos: e.pos,
                    });
                }
                Phase::Moved => {
                    if let Some(f) = self.fingers.iter_mut().find(|f| f.id == e.id) {
                        f.pos = e.pos;
                    }
                }
                Phase::Ended | Phase::Cancelled => {
                    let Some(i) = self.fingers.iter().position(|f| f.id == e.id) else {
                        continue;
                    };
                    let f = self.fingers.remove(i);
                    if e.phase == Phase::Ended
                        && f.role == Role::Pause
                        && in_rect(PAUSE_RECT, e.pos)
                    {
                        out.pause = true;
                    }
                }
            }
        }
        if let Some(f) = self.fingers.iter().rev().find(|f| f.role == Role::Steer) {
            match mode {
                Steering::Zones => out.steer = if f.pos.x < 240.0 { -1.0 } else { 1.0 },
                Steering::Drag => out.drag_x = Some(f.pos.x),
                Steering::Tilt => {}
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::v2;

    fn ev(id: u64, phase: Phase, x: f32, y: f32) -> FingerEvent {
        FingerEvent {
            id,
            phase,
            pos: v2(x, y),
        }
    }

    #[test]
    fn most_recent_steering_finger_wins_and_falls_back() {
        let mut t = TouchControls::default();
        let o = t.update(&[ev(1, Phase::Began, 100.0, 600.0)], Steering::Zones);
        assert_eq!(o.steer, -1.0);
        let o = t.update(&[ev(2, Phase::Began, 400.0, 600.0)], Steering::Zones);
        assert_eq!(o.steer, 1.0);
        let o = t.update(&[ev(2, Phase::Ended, 400.0, 600.0)], Steering::Zones);
        assert_eq!(o.steer, -1.0);
        let o = t.update(&[ev(1, Phase::Ended, 100.0, 600.0)], Steering::Zones);
        assert_eq!(o.steer, 0.0);
    }

    #[test]
    fn taps_in_the_playfield_only_steer() {
        let mut t = TouchControls::default();
        t.update(&[ev(1, Phase::Began, 100.0, 600.0)], Steering::Zones);
        // A tap low on the right side is just another steering finger.
        let o = t.update(&[ev(2, Phase::Began, 436.0, 700.0)], Steering::Zones);
        assert_eq!(o.steer, 1.0);
        let o = t.update(&[ev(2, Phase::Ended, 436.0, 700.0)], Steering::Zones);
        assert!(!o.pause);
        // A tap in the top HUD bar is not a steering finger, so finger 1 keeps steering.
        let o = t.update(&[ev(3, Phase::Began, 300.0, 30.0)], Steering::Zones);
        assert_eq!(o.steer, -1.0);
        t.clear();
        assert_eq!(t.update(&[], Steering::Zones).steer, 0.0);
    }

    #[test]
    fn drag_mode_reports_finger_x_and_pause_needs_release_inside() {
        let mut t = TouchControls::default();
        let o = t.update(&[ev(1, Phase::Began, 120.0, 500.0)], Steering::Drag);
        assert_eq!((o.steer, o.drag_x), (0.0, Some(120.0)));
        let o = t.update(&[ev(1, Phase::Moved, 260.0, 500.0)], Steering::Drag);
        assert_eq!(o.drag_x, Some(260.0));
        t.update(&[ev(2, Phase::Began, 450.0, 30.0)], Steering::Drag);
        let o = t.update(&[ev(2, Phase::Ended, 450.0, 30.0)], Steering::Drag);
        assert!(o.pause);
        t.update(&[ev(3, Phase::Began, 450.0, 30.0)], Steering::Drag);
        let o = t.update(&[ev(3, Phase::Ended, 300.0, 300.0)], Steering::Drag);
        assert!(!o.pause);
    }
}
