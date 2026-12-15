//! Multi-touch gameplay controls (DESIGN §13.2-§13.4), pure and unit-tested: steering
//! zones with "most recently pressed finger wins", DRAG follow, SHOOT button hold, quick-tap
//! fire, and the pause button. The mouse is fed in as one more finger.

use macroquad::math::{Rect, Vec2};

use crate::game::hud::{BAR_H, PAUSE_RECT, SHOOT_CENTER, SHOOT_RADIUS};
use crate::ui::Steering;

pub const QUICK_TAP_SECS: f32 = 0.16;
pub const QUICK_TAP_MOVE: f32 = 18.0;
/// Upper playfield band where a quick tap fires in ZONES mode.
pub const TAP_FIRE_Y: (f32, f32) = (60.0, 540.0);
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
    Shoot,
    Pause,
    Ignore,
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    role: Role,
    start: Vec2,
    start_time: f32,
    pos: Vec2,
    max_dist: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TouchOutput {
    pub steer: f32,
    pub drag_x: Option<f32>,
    /// SHOOT button is held (fires on cooldown).
    pub shoot_held: bool,
    /// One-off aimed shot from a quick tap (ZONES) or a TILT-mode tap.
    pub shoot_tap: Option<Vec2>,
    pub pause: bool,
}

#[derive(Default)]
pub struct TouchControls {
    /// Active fingers in press order.
    fingers: Vec<Finger>,
}

fn in_shoot(p: Vec2) -> bool {
    p.distance(Vec2::new(SHOOT_CENTER.0, SHOOT_CENTER.1)) <= SHOOT_RADIUS + 4.0
}

fn in_rect(r: Rect, p: Vec2) -> bool {
    r.contains(p)
}

impl TouchControls {
    pub fn clear(&mut self) {
        self.fingers.clear();
    }

    pub fn update(
        &mut self,
        events: &[FingerEvent],
        now: f32,
        mode: Steering,
        shoot_visible: bool,
    ) -> TouchOutput {
        let mut out = TouchOutput::default();
        for e in events {
            match e.phase {
                Phase::Began => {
                    self.fingers.retain(|f| f.id != e.id);
                    let role = if in_rect(PAUSE_RECT, e.pos) {
                        Role::Pause
                    } else if shoot_visible && in_shoot(e.pos) {
                        Role::Shoot
                    } else if e.pos.y > BAR_H {
                        if mode == Steering::Tilt {
                            out.shoot_tap = Some(e.pos);
                            Role::Ignore
                        } else {
                            Role::Steer
                        }
                    } else {
                        Role::Ignore
                    };
                    self.fingers.push(Finger {
                        id: e.id,
                        role,
                        start: e.pos,
                        start_time: now,
                        pos: e.pos,
                        max_dist: 0.0,
                    });
                }
                Phase::Moved => {
                    if let Some(f) = self.fingers.iter_mut().find(|f| f.id == e.id) {
                        f.pos = e.pos;
                        f.max_dist = f.max_dist.max(e.pos.distance(f.start));
                    }
                }
                Phase::Ended | Phase::Cancelled => {
                    let Some(i) = self.fingers.iter().position(|f| f.id == e.id) else {
                        continue;
                    };
                    let mut f = self.fingers.remove(i);
                    f.max_dist = f.max_dist.max(e.pos.distance(f.start));
                    if e.phase == Phase::Cancelled {
                        continue;
                    }
                    match f.role {
                        Role::Pause if in_rect(PAUSE_RECT, e.pos) => out.pause = true,
                        Role::Steer if mode == Steering::Zones => {
                            let quick =
                                now - f.start_time < QUICK_TAP_SECS && f.max_dist < QUICK_TAP_MOVE;
                            let band = (TAP_FIRE_Y.0..=TAP_FIRE_Y.1).contains(&f.start.y);
                            if quick && band {
                                out.shoot_tap = Some(e.pos);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        out.shoot_held = self.fingers.iter().any(|f| f.role == Role::Shoot);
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
        let o = t.update(
            &[ev(1, Phase::Began, 100.0, 600.0)],
            0.0,
            Steering::Zones,
            true,
        );
        assert_eq!(o.steer, -1.0);
        let o = t.update(
            &[ev(2, Phase::Began, 400.0, 600.0)],
            0.1,
            Steering::Zones,
            true,
        );
        assert_eq!(o.steer, 1.0);
        let o = t.update(
            &[ev(2, Phase::Ended, 400.0, 600.0)],
            0.5,
            Steering::Zones,
            true,
        );
        assert_eq!(o.steer, -1.0);
        let o = t.update(
            &[ev(1, Phase::Ended, 100.0, 600.0)],
            0.6,
            Steering::Zones,
            true,
        );
        assert_eq!(o.steer, 0.0);
    }

    #[test]
    fn shoot_button_does_not_hijack_steering() {
        let mut t = TouchControls::default();
        t.update(
            &[ev(1, Phase::Began, 100.0, 600.0)],
            0.0,
            Steering::Zones,
            true,
        );
        let o = t.update(
            &[ev(2, Phase::Began, 436.0, 700.0)],
            0.1,
            Steering::Zones,
            true,
        );
        assert!(o.shoot_held);
        assert_eq!(o.steer, -1.0);
        let hidden = TouchControls::default().update(
            &[ev(3, Phase::Began, 436.0, 700.0)],
            0.0,
            Steering::Zones,
            false,
        );
        assert!(!hidden.shoot_held);
        assert_eq!(hidden.steer, 1.0);
    }

    #[test]
    fn quick_tap_in_upper_band_fires_but_hold_or_drag_does_not() {
        let mut t = TouchControls::default();
        t.update(
            &[ev(1, Phase::Began, 300.0, 200.0)],
            0.0,
            Steering::Zones,
            true,
        );
        let o = t.update(
            &[ev(1, Phase::Ended, 302.0, 201.0)],
            0.1,
            Steering::Zones,
            true,
        );
        assert_eq!(o.shoot_tap, Some(v2(302.0, 201.0)));

        t.update(
            &[ev(2, Phase::Began, 300.0, 200.0)],
            1.0,
            Steering::Zones,
            true,
        );
        let o = t.update(
            &[ev(2, Phase::Ended, 300.0, 200.0)],
            1.5,
            Steering::Zones,
            true,
        );
        assert_eq!(o.shoot_tap, None);

        t.update(
            &[ev(3, Phase::Began, 300.0, 200.0)],
            2.0,
            Steering::Zones,
            true,
        );
        t.update(
            &[ev(3, Phase::Moved, 340.0, 200.0)],
            2.05,
            Steering::Zones,
            true,
        );
        let o = t.update(
            &[ev(3, Phase::Ended, 302.0, 200.0)],
            2.1,
            Steering::Zones,
            true,
        );
        assert_eq!(o.shoot_tap, None);

        t.update(
            &[ev(4, Phase::Began, 300.0, 650.0)],
            3.0,
            Steering::Zones,
            true,
        );
        let o = t.update(
            &[ev(4, Phase::Ended, 300.0, 650.0)],
            3.05,
            Steering::Zones,
            true,
        );
        assert_eq!(o.shoot_tap, None);
    }

    #[test]
    fn drag_mode_reports_finger_x_and_pause_needs_release_inside() {
        let mut t = TouchControls::default();
        let o = t.update(
            &[ev(1, Phase::Began, 120.0, 500.0)],
            0.0,
            Steering::Drag,
            true,
        );
        assert_eq!((o.steer, o.drag_x), (0.0, Some(120.0)));
        let o = t.update(
            &[ev(1, Phase::Moved, 260.0, 500.0)],
            0.1,
            Steering::Drag,
            true,
        );
        assert_eq!(o.drag_x, Some(260.0));
        t.update(
            &[ev(2, Phase::Began, 450.0, 30.0)],
            0.2,
            Steering::Drag,
            true,
        );
        let o = t.update(
            &[ev(2, Phase::Ended, 450.0, 30.0)],
            0.3,
            Steering::Drag,
            true,
        );
        assert!(o.pause);
        t.update(
            &[ev(3, Phase::Began, 450.0, 30.0)],
            0.4,
            Steering::Drag,
            true,
        );
        let o = t.update(
            &[ev(3, Phase::Ended, 300.0, 300.0)],
            0.5,
            Steering::Drag,
            true,
        );
        assert!(!o.pause);
    }
}
