//! Player tuning (perks) and pure physics (DESIGN §2.2, §3.4).

use macroquad::math::Vec2;

use crate::content::Perk;

pub const DT: f32 = 1.0 / 60.0;
pub const GRAVITY: f32 = 1750.0;
pub const TERMINAL_VY: f32 = 950.0;
pub const HITBOX_W: f32 = 30.0;
pub const HITBOX_H: f32 = 40.0;
pub const WRAP_MIN: f32 = -16.0;
pub const WRAP_MAX: f32 = 496.0;
pub const GHOST_EDGE: f32 = 24.0;
pub const DECEL: f32 = 1800.0;
pub const DRAG_DEADZONE: f32 = 12.0;
pub const DRAG_RANGE: f32 = 60.0;
pub const STOMP_VY: f32 = -820.0;
pub const TUMBLE_VY: f32 = -260.0;
pub const TUMBLE_SPIN: f32 = 540.0;
pub const FLIP_TIME: f32 = 0.35;
pub const SQUASH: Vec2 = Vec2::new(1.22, 0.78);
pub const STRETCH: Vec2 = Vec2::new(0.90, 1.12);
pub const POWER_EXIT_VY: f32 = -520.0;
/// Last part of a flight power-up blends its speed toward `POWER_EXIT_VY`.
pub const POWER_EXIT_BLEND: f32 = 0.25;
pub const SPURT_VY: f32 = -1020.0;
pub const HALO_VY: f32 = -760.0;

/// "+N% higher" means apex height, so velocity scales with the square root.
fn higher(v: f32, pct: f32) -> f32 {
    v * (1.0 + pct).sqrt()
}

/// Every number a perk can change, resolved once per run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub jump_vy: f32,
    pub spring_vy: f32,
    pub zipline_vy: f32,
    pub max_speed: f32,
    pub accel: f32,
    pub spurt_time: f32,
    pub halo_time: f32,
    pub ghost_bounces: u8,
    /// Bonus Money on every superchat payout (Trashcan Diver: +2).
    pub superchat_bonus: u32,
    pub start_shield: bool,
    pub stomp_vy: f32,
    /// Hits a Whale Shield absorbs before it breaks (Deep Pockets raises it to 2).
    pub shield_hits: u8,
}

impl Tuning {
    pub fn for_perk(perk: Perk) -> Self {
        Self::for_perk_at(perk, 1)
    }

    /// Perk tuning at the character's level: from `SKILL_LEVEL` up, the
    /// character's skill boosts its perk numbers (DESIGN §3.4).
    pub fn for_perk_at(perk: Perk, level: u32) -> Self {
        let mut t = Tuning {
            jump_vy: -730.0,
            spring_vy: -1260.0,
            zipline_vy: -1050.0,
            max_speed: 380.0,
            accel: 2600.0,
            spurt_time: 2.6,
            halo_time: 1.6,
            ghost_bounces: 1,
            superchat_bonus: 0,
            start_shield: false,
            stomp_vy: STOMP_VY,
            shield_hits: 1,
        };
        match perk {
            Perk::ComfyVibes => {}
            Perk::TrashcanDiver => t.superchat_bonus = 2,
            Perk::BlueEnvelopeDodge => t.start_shield = true,
            Perk::BigStomp => t.stomp_vy = higher(t.stomp_vy, 0.25),
            Perk::DeepPockets => t.shield_hits = 2,
            Perk::DoubleBark => {
                t.spring_vy = higher(t.spring_vy, 0.15);
                t.zipline_vy = higher(t.zipline_vy, 0.15);
            }
            Perk::FlashFreezeDash => {
                t.max_speed *= 1.12;
                t.accel *= 1.15;
            }
            Perk::FinalSpurt => {
                t.spurt_time *= 1.25;
                t.halo_time *= 1.25;
            }
            Perk::EchoResonance => {
                t.jump_vy = -752.0;
                t.ghost_bounces = 2;
            }
            Perk::Binky
            | Perk::CompostCredit
            | Perk::BusyBee
            | Perk::CostumeParty
            | Perk::ClockedIn
            | Perk::PebbleTax
            | Perk::SafeMode
            | Perk::Regenerate
            | Perk::GlassCharm => {}
        }
        if level >= crate::content::SKILL_LEVEL {
            skill_boost(&mut t, perk);
        }
        t
    }
}

/// The level-3 skill: each perk's primary number steps up. Perks without a
/// tuning number get a small jump-power boost instead.
fn skill_boost(t: &mut Tuning, perk: Perk) {
    match perk {
        Perk::ComfyVibes | Perk::ClockedIn | Perk::PebbleTax => {
            t.jump_vy = higher(t.jump_vy, 0.08);
        }
        Perk::TrashcanDiver => t.superchat_bonus += 1,
        Perk::BlueEnvelopeDodge => t.shield_hits += 1,
        Perk::BigStomp => t.stomp_vy = higher(t.stomp_vy, 0.15),
        Perk::DeepPockets => t.shield_hits += 1,
        Perk::DoubleBark => {
            t.spring_vy = higher(t.spring_vy, 0.10);
            t.zipline_vy = higher(t.zipline_vy, 0.10);
        }
        Perk::FlashFreezeDash => {
            t.max_speed *= 1.08;
            t.accel *= 1.09;
        }
        Perk::FinalSpurt => {
            t.spurt_time *= 1.2;
            t.halo_time *= 1.2;
        }
        Perk::EchoResonance => t.ghost_bounces += 1,
        Perk::Binky
        | Perk::CompostCredit
        | Perk::BusyBee
        | Perk::CostumeParty
        | Perk::SafeMode
        | Perk::Regenerate
        | Perk::GlassCharm => {
            t.jump_vy = higher(t.jump_vy, 0.08);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flight {
    Spurt,
    Halo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Power {
    pub kind: Flight,
    pub left: f32,
    pub total: f32,
}

impl Power {
    pub fn vy(&self) -> f32 {
        match self.kind {
            Flight::Spurt => SPURT_VY,
            Flight::Halo => HALO_VY,
        }
    }
}

/// `pos` is the bottom-center of the hitbox (the feet).
#[derive(Clone, Debug)]
pub struct Player {
    pub pos: Vec2,
    pub vel: Vec2,
    pub facing: f32,
    pub scale: Vec2,
    pub flip: f32,
    pub power: Option<Power>,
    pub shield: bool,
    pub invuln: f32,
    /// `Some(seconds)` once hit: collisions off, spinning, falling out.
    pub tumble: Option<f32>,
}

impl Player {
    pub fn new(feet: Vec2) -> Self {
        Player {
            pos: feet,
            vel: Vec2::ZERO,
            facing: 1.0,
            scale: Vec2::ONE,
            flip: 0.0,
            power: None,
            shield: false,
            invuln: 0.0,
            tumble: None,
        }
    }

    pub fn top(&self) -> f32 {
        self.pos.y - HITBOX_H
    }

    pub fn center(&self) -> Vec2 {
        Vec2::new(self.pos.x, self.pos.y - HITBOX_H / 2.0)
    }

    pub fn invulnerable(&self) -> bool {
        self.power.is_some() || self.invuln > 0.0
    }

    /// Horizontal steering input in -1..1, from keys/zones/tilt or a drag target.
    pub fn steer_input(&self, steer: f32, drag_target_x: Option<f32>) -> f32 {
        match drag_target_x {
            Some(tx) => {
                let dx = tx - self.pos.x;
                if dx.abs() < DRAG_DEADZONE {
                    0.0
                } else {
                    (dx / DRAG_RANGE).clamp(-1.0, 1.0)
                }
            }
            None => steer.clamp(-1.0, 1.0),
        }
    }

    /// One step of horizontal acceleration toward `input * max_speed`, then move + wrap.
    pub fn step_horizontal(&mut self, input: f32, tune: &Tuning) {
        let vx = self.vel.x;
        let new_vx = if input.abs() > 1e-3 && self.tumble.is_none() {
            approach(vx, input * tune.max_speed, tune.accel * DT)
        } else {
            approach(vx, 0.0, DECEL * DT)
        };
        self.vel.x = new_vx;
        if new_vx.abs() > 1.0 {
            self.facing = new_vx.signum();
        }
        self.pos.x += new_vx * DT;
        self.wrap();
    }

    pub fn wrap(&mut self) {
        if self.pos.x < WRAP_MIN {
            self.pos.x = WRAP_MAX;
        } else if self.pos.x > WRAP_MAX {
            self.pos.x = WRAP_MIN;
        }
    }

    /// Ghost copy offset (+-480) when near a horizontal edge, for seamless wrap rendering.
    pub fn ghost_offset(&self) -> Option<f32> {
        if self.pos.x < GHOST_EDGE {
            Some(480.0)
        } else if self.pos.x > 480.0 - GHOST_EDGE {
            Some(-480.0)
        } else {
            None
        }
    }

    /// One step of vertical motion: flight power-up or exact constant-gravity integration.
    /// Returns `true` when a flight power-up just ended.
    pub fn step_vertical(&mut self) -> bool {
        if let Some(mut p) = self.power {
            p.left -= DT;
            let vy = p.vy();
            self.vel.y = if p.left < POWER_EXIT_BLEND {
                let k = 1.0 - (p.left / POWER_EXIT_BLEND).clamp(0.0, 1.0);
                vy + (POWER_EXIT_VY - vy) * k
            } else {
                vy
            };
            self.pos.y += self.vel.y * DT;
            if p.left <= 0.0 {
                self.vel.y = POWER_EXIT_VY;
                self.power = None;
                return true;
            }
            self.power = Some(p);
            return false;
        }
        let vy = self.vel.y;
        let next = (vy + GRAVITY * DT).min(TERMINAL_VY);
        // Average of start/end velocity = exact for constant acceleration.
        self.pos.y += (vy + next) * 0.5 * DT;
        self.vel.y = next;
        false
    }

    /// Visual timers: squash/stretch easing, flip, tumble spin, invulnerability.
    pub fn step_visuals(&mut self) {
        let target = if self.vel.y < -500.0 {
            STRETCH
        } else {
            Vec2::ONE
        };
        self.scale += (target - self.scale) * 0.35;
        self.flip = (self.flip - DT).max(0.0);
        if let Some(t) = &mut self.tumble {
            *t += DT;
        }
        self.invuln = (self.invuln - DT).max(0.0);
    }

    pub fn bounce(&mut self, vy: f32) {
        self.vel.y = vy;
        self.scale = SQUASH;
    }

    pub fn start_tumble(&mut self) {
        self.tumble = Some(0.0);
        self.power = None;
        self.vel.y = TUMBLE_VY;
    }

    /// Rotation in degrees for the pose (zipline front flip or tumble spin).
    pub fn rotation(&self) -> f32 {
        if let Some(t) = self.tumble {
            return t * TUMBLE_SPIN * self.facing;
        }
        if self.flip > 0.0 {
            let k = 1.0 - self.flip / FLIP_TIME;
            return k * 360.0 * self.facing;
        }
        0.0
    }
}

pub fn approach(v: f32, target: f32, step: f32) -> f32 {
    if v < target {
        (v + step).min(target)
    } else {
        (v - step).max(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_level_boosts_perk_numbers() {
        let base = Tuning::for_perk(Perk::EchoResonance);
        let skilled = Tuning::for_perk_at(Perk::EchoResonance, crate::content::SKILL_LEVEL);
        // Level 1/2 identical to base; level 3+ steps the perk up.
        assert_eq!(Tuning::for_perk_at(Perk::EchoResonance, 2), base);
        assert_eq!(skilled.ghost_bounces, base.ghost_bounces + 1);
        assert_eq!(
            Tuning::for_perk_at(Perk::TrashcanDiver, crate::content::SKILL_LEVEL).superchat_bonus,
            3
        );
        assert_eq!(
            Tuning::for_perk_at(Perk::DeepPockets, crate::content::SKILL_LEVEL).shield_hits,
            3
        );
        // Perks with no tuning number get the generic jump boost.
        let safe_base = Tuning::for_perk(Perk::SafeMode);
        assert!(
            Tuning::for_perk_at(Perk::SafeMode, crate::content::SKILL_LEVEL).jump_vy
                < safe_base.jump_vy
        );
        assert_eq!(
            Tuning::for_perk_at(Perk::SafeMode, 1).jump_vy,
            safe_base.jump_vy
        );
    }
}
