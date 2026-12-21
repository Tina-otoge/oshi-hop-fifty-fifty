//! Pickups and enemies (DESIGN §2.4, §2.5): data + pure updates.

use macroquad::math::{Rect, Vec2};

use super::player::DT;

pub const PICKUP_HIT: f32 = 28.0;
pub const PICKUP_LIFT: f32 = 18.0;
pub const BOB_AMP: f32 = 4.0;
pub const BOB_HZ: f32 = 2.5;
pub const SHIELD_INVULN: f32 = 0.8;

pub const SLIME_BOB: f32 = 8.0;
pub const CLOUD_SPEED: f32 = 95.0;
pub const CLOUD_MIN_X: f32 = 40.0;
pub const CLOUD_MAX_X: f32 = 440.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerUpKind {
    LastSpurt,
    StudentHalo,
    Shield,
    /// Stage 2: Superstar-height jumps for a while, without the invincibility.
    EnergyDrink,
    /// World's End: a long, fast flight.
    GoddessHalo,
}

#[derive(Clone, Debug)]
pub struct PowerUp {
    /// Rest center (before bobbing).
    pub pos: Vec2,
    pub kind: PowerUpKind,
    pub phase: f32,
}

impl PowerUp {
    pub fn center(&self, time: f32) -> Vec2 {
        let bob = (time * BOB_HZ * std::f32::consts::TAU + self.phase).sin() * BOB_AMP;
        Vec2::new(self.pos.x, self.pos.y + bob)
    }

    pub fn hit_rect(&self, time: f32) -> Rect {
        rect_around(self.center(time), Vec2::splat(PICKUP_HIT))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    Slime,
    Cloud,
    /// World's End: a slime with wings flying up and down.
    WingedSlime,
}

impl EnemyKind {
    pub fn size(self) -> Vec2 {
        match self {
            EnemyKind::Slime | EnemyKind::WingedSlime => Vec2::new(38.0, 28.0),
            EnemyKind::Cloud => Vec2::new(48.0, 30.0),
        }
    }
}

/// Winged slime flight: up and down this far either side of its spawn point.
pub const WING_SPAN_Y: f32 = 90.0;
pub const WING_HZ: f32 = 0.35;

#[derive(Clone, Debug)]
pub struct Enemy {
    /// Rest center; slimes bob around it, clouds patrol along x.
    pub pos: Vec2,
    pub kind: EnemyKind,
    pub t: f32,
    pub dir: f32,
    /// Popped by a stomp: `cull` drops it.
    pub dead: bool,
    /// Knocked away by a Shield: flies off, no longer collides.
    pub knock: Option<Vec2>,
}

impl Enemy {
    pub fn new(kind: EnemyKind, pos: Vec2, phase: f32, dir: f32) -> Self {
        Enemy {
            pos,
            kind,
            t: phase,
            dir,
            dead: false,
            knock: None,
        }
    }

    pub fn center(&self) -> Vec2 {
        match self.kind {
            EnemyKind::Slime if self.knock.is_none() => {
                let bob = (self.t * std::f32::consts::TAU * 0.9).sin() * SLIME_BOB;
                Vec2::new(self.pos.x, self.pos.y + bob)
            }
            EnemyKind::WingedSlime if self.knock.is_none() => {
                let fly = (self.t * std::f32::consts::TAU * WING_HZ).sin() * WING_SPAN_Y;
                Vec2::new(self.pos.x, self.pos.y + fly)
            }
            _ => self.pos,
        }
    }

    /// Hitbox slightly smaller than the art so grazes feel fair.
    pub fn hit_rect(&self) -> Rect {
        rect_around(self.center(), self.kind.size() * 0.85)
    }

    pub fn collidable(&self) -> bool {
        self.knock.is_none()
    }

    pub fn update(&mut self) {
        self.t += DT;
        if let Some(v) = &mut self.knock {
            v.y += 1400.0 * DT;
            self.pos += *v * DT;
            return;
        }
        if self.kind == EnemyKind::Cloud {
            self.pos.x += self.dir * CLOUD_SPEED * DT;
            if self.pos.x < CLOUD_MIN_X {
                self.pos.x = CLOUD_MIN_X;
                self.dir = 1.0;
            } else if self.pos.x > CLOUD_MAX_X {
                self.pos.x = CLOUD_MAX_X;
                self.dir = -1.0;
            }
        }
    }

    pub fn knock_away(&mut self, from_x: f32) {
        let side = if self.pos.x >= from_x { 1.0 } else { -1.0 };
        self.knock = Some(Vec2::new(side * 320.0, -360.0));
    }

    /// Visual spin in degrees (knocked enemies tumbling).
    pub fn spin(&self) -> f32 {
        match (self.knock, self.kind) {
            (Some(_), _) => self.t * 720.0,
            _ => 0.0,
        }
    }
}

pub fn rect_around(c: Vec2, size: Vec2) -> Rect {
    Rect::new(c.x - size.x / 2.0, c.y - size.y / 2.0, size.x, size.y)
}
