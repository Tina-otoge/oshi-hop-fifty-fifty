//! Stages (owner request): the climb is Stage 1 from the floor, Stage 2 from 2,500 m and
//! WORLD'S END from 5,000 m. Crossing a stage line plays a freeze transition (a negative
//! bubble out of the player and back, the stage title, the world cleared bottom to top,
//! the background turned to its next look, a fresh layout revealed top to bottom), then
//! control comes back on a safe pad under the player. Each stage adds mechanics; the
//! background look follows the stage instead of the height.

use crate::content::backgrounds::{BAND_STARTS, band_at};

/// Meters over which `band_at` blends one background look into the next.
const BAND_BLEND_M: f32 = 100.0;

/// Where each new stage starts.
pub const STAGE_2_M: u32 = 2500;
pub const WORLDS_END_M: u32 = 5000;
/// World's End switches the background to its last look this high.
pub const LAST_LOOK_M: f32 = 7500.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    One,
    Two,
    WorldsEnd,
}

impl Stage {
    /// The stage a run is in at `height_m`.
    pub fn at(height_m: u32) -> Stage {
        if height_m >= WORLDS_END_M {
            Stage::WorldsEnd
        } else if height_m >= STAGE_2_M {
            Stage::Two
        } else {
            Stage::One
        }
    }

    /// The next stage and the height it starts at.
    pub fn next(self) -> Option<(Stage, u32)> {
        match self {
            Stage::One => Some((Stage::Two, STAGE_2_M)),
            Stage::Two => Some((Stage::WorldsEnd, WORLDS_END_M)),
            Stage::WorldsEnd => None,
        }
    }

    /// Title shown by the transition into this stage.
    pub fn title(self) -> &'static str {
        match self {
            Stage::One => "STAGE 1",
            Stage::Two => "STAGE 2",
            Stage::WorldsEnd => "WORLD'S END",
        }
    }

    /// Line under the title.
    pub fn subtitle(self) -> Option<&'static str> {
        (self == Stage::WorldsEnd).then_some("infinite")
    }

    /// Name used in the new-stage chat lines (`{stage}`).
    pub fn chat_name(self) -> &'static str {
        match self {
            Stage::One => "stage 1",
            Stage::Two => "stage 2",
            Stage::WorldsEnd => "world's end",
        }
    }

    /// Stage 2 mechanics: spikes, energy drinks, up/down pads. They stay in World's End.
    pub fn has_stage_2(self) -> bool {
        self >= Stage::Two
    }

    /// World's End mechanics: winged slimes, ghost pads, the Goddess Halo.
    pub fn has_worlds_end(self) -> bool {
        self == Stage::WorldsEnd
    }
}

/// Height fed to the background so its look follows the stage: look 1 for Stage 1,
/// look 2 for Stage 2, look 3 for World's End and look 4 from [`LAST_LOOK_M`]. The
/// values sit inside the bands of `content::backgrounds::BAND_STARTS` (0, 1,500, 3,000,
/// 5,000), clear of their 100 m blend windows.
pub fn background_height(stage: Stage, height_m: f32) -> f32 {
    match stage {
        Stage::One => 0.0,
        Stage::Two => 2000.0,
        Stage::WorldsEnd if height_m < LAST_LOOK_M - 100.0 => 3500.0,
        // Blend into look 4 over the 100 m before the switch, like the old bands.
        Stage::WorldsEnd => 4900.0 + (height_m - (LAST_LOOK_M - 100.0)).clamp(0.0, 200.0),
    }
}

/// Transition timeline, in seconds from the moment the line is crossed.
pub const BUBBLE_OUT_S: f32 = 0.45;
pub const BUBBLE_IN_S: f32 = 0.9;
pub const TITLE_AT_S: f32 = 0.6;
pub const CLEAR_FROM_S: f32 = 1.0;
pub const CLEAR_TO_S: f32 = 1.8;
pub const LOOK_TO_S: f32 = 2.3;
pub const REVEAL_TO_S: f32 = 3.1;
/// Control comes back here; the title then fades over `TITLE_FADE_S`.
pub const END_S: f32 = 3.4;
pub const TITLE_FADE_S: f32 = 0.8;

/// A stage transition in progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shift {
    pub from: Stage,
    pub to: Stage,
    pub t: f32,
}

impl Shift {
    pub fn new(from: Stage, to: Stage) -> Shift {
        Shift { from, to, t: 0.0 }
    }

    /// True while the world is frozen.
    pub fn holds(&self) -> bool {
        self.t < END_S
    }

    /// True while anything (the title) is still drawn.
    pub fn visible(&self) -> bool {
        self.t < END_S + TITLE_FADE_S
    }

    /// Size of the negative bubble, 0..1 of the screen: out, then back in.
    pub fn bubble(&self) -> f32 {
        let ease = |k: f32| {
            let k = k.clamp(0.0, 1.0);
            k * k * (3.0 - 2.0 * k)
        };
        if self.t < BUBBLE_OUT_S {
            ease(self.t / BUBBLE_OUT_S)
        } else {
            1.0 - ease((self.t - BUBBLE_OUT_S) / (BUBBLE_IN_S - BUBBLE_OUT_S))
        }
    }

    /// 0..1 progress of the bottom-to-top clear (1 = everything gone).
    pub fn cleared(&self) -> f32 {
        ((self.t - CLEAR_FROM_S) / (CLEAR_TO_S - CLEAR_FROM_S)).clamp(0.0, 1.0)
    }

    /// 0..1 progress of the background turning to the next look.
    pub fn look(&self) -> f32 {
        ((self.t - CLEAR_TO_S) / (LOOK_TO_S - CLEAR_TO_S)).clamp(0.0, 1.0)
    }

    /// 0..1 progress of the top-to-bottom reveal of the new layout.
    pub fn revealed(&self) -> f32 {
        ((self.t - LOOK_TO_S) / (REVEAL_TO_S - LOOK_TO_S)).clamp(0.0, 1.0)
    }

    /// The new layout is generated as the reveal starts.
    pub fn regenerated(&self) -> bool {
        self.t >= LOOK_TO_S
    }

    /// Title opacity: fades in from `TITLE_AT_S`, out after control returns.
    pub fn title_alpha(&self) -> f32 {
        let fade_in = ((self.t - TITLE_AT_S) / 0.25).clamp(0.0, 1.0);
        let fade_out = 1.0 - ((self.t - END_S) / TITLE_FADE_S).clamp(0.0, 1.0);
        fade_in * fade_out
    }

    /// Background height mid-transition: the old look until the clear is done, then a
    /// crossfade into the new one, walked through the 100 m blend window at the start
    /// of the new look's band (the looks of consecutive stages are consecutive bands).
    pub fn background_height(&self, height_m: f32) -> f32 {
        let k = self.look();
        if k <= 0.0 {
            return background_height(self.from, height_m);
        }
        if k >= 1.0 {
            return background_height(self.to, height_m);
        }
        let (band, _) = band_at(background_height(self.to, height_m));
        BAND_STARTS[band] + BAND_BLEND_M * k
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_start_at_their_lines() {
        assert_eq!(Stage::at(0), Stage::One);
        assert_eq!(Stage::at(2499), Stage::One);
        assert_eq!(Stage::at(2500), Stage::Two);
        assert_eq!(Stage::at(5000), Stage::WorldsEnd);
        assert_eq!(Stage::One.next(), Some((Stage::Two, 2500)));
        assert_eq!(Stage::WorldsEnd.next(), None);
        assert!(Stage::WorldsEnd.has_stage_2() && Stage::WorldsEnd.has_worlds_end());
        assert!(!Stage::One.has_stage_2());
    }

    #[test]
    fn each_stage_shows_its_own_background_look() {
        assert_eq!(band_at(background_height(Stage::One, 2400.0)), (0, 0.0));
        assert_eq!(band_at(background_height(Stage::Two, 4900.0)).0, 1);
        assert_eq!(band_at(background_height(Stage::WorldsEnd, 6000.0)).0, 2);
        assert_eq!(band_at(background_height(Stage::WorldsEnd, 9000.0)).0, 3);
    }

    #[test]
    fn the_transition_runs_in_order() {
        let mut s = Shift::new(Stage::One, Stage::Two);
        assert_eq!(s.bubble(), 0.0);
        s.t = BUBBLE_OUT_S;
        assert_eq!(s.bubble(), 1.0);
        s.t = BUBBLE_IN_S;
        assert_eq!(s.bubble(), 0.0);
        s.t = CLEAR_TO_S;
        assert_eq!((s.cleared(), s.look()), (1.0, 0.0));
        assert_eq!(
            s.background_height(2500.0),
            background_height(Stage::One, 2500.0)
        );
        s.t = LOOK_TO_S;
        assert_eq!(
            s.background_height(2500.0),
            background_height(Stage::Two, 2500.0)
        );
        assert!(s.regenerated() && s.holds());
        s.t = END_S;
        assert!(!s.holds() && s.visible() && s.title_alpha() == 1.0);
        s.t = END_S + TITLE_FADE_S;
        assert!(!s.visible());
    }
}
