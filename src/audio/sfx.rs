//! Procedural SFX recipes from DESIGN.md §8.

use super::synth::{self, Adsr, Filter, Voice, Wave};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Jump,
    Spring,
    Bumper,
    BreakPad,
    GhostPad,
    EnemyPop,
    ShieldBreak,
    PowerupStart,
    Superstar,
    Superchat,
    GameOver,
    UiMove,
    UiConfirm,
    UiDenied,
    GachaMeteor,
    GachaB,
    GachaA,
    GachaS,
    StageBoom,
    BrickBreak,
    PadClick,
}

pub const ALL: &[Sfx] = &[
    Sfx::Jump,
    Sfx::Spring,
    Sfx::Bumper,
    Sfx::BreakPad,
    Sfx::GhostPad,
    Sfx::EnemyPop,
    Sfx::ShieldBreak,
    Sfx::PowerupStart,
    Sfx::Superstar,
    Sfx::Superchat,
    Sfx::GameOver,
    Sfx::UiMove,
    Sfx::UiConfirm,
    Sfx::UiDenied,
    Sfx::GachaMeteor,
    Sfx::GachaB,
    Sfx::GachaA,
    Sfx::GachaS,
    Sfx::StageBoom,
    Sfx::BrickBreak,
    Sfx::PadClick,
];

impl Sfx {
    /// The DESIGN §8 id, e.g. `"break_pad"`.
    pub fn id(self) -> &'static str {
        match self {
            Sfx::Jump => "jump",
            Sfx::Spring => "spring",
            Sfx::Bumper => "bumper",
            Sfx::BreakPad => "break_pad",
            Sfx::GhostPad => "ghost_pad",
            Sfx::EnemyPop => "enemy_pop",
            Sfx::ShieldBreak => "shield_break",
            Sfx::PowerupStart => "powerup_start",
            Sfx::Superstar => "superstar",
            Sfx::Superchat => "superchat",
            Sfx::GameOver => "game_over",
            Sfx::UiMove => "ui_move",
            Sfx::UiConfirm => "ui_confirm",
            Sfx::UiDenied => "ui_denied",
            Sfx::GachaMeteor => "gacha_meteor",
            Sfx::GachaB => "gacha_b",
            Sfx::GachaA => "gacha_a",
            Sfx::GachaS => "gacha_s",
            Sfx::StageBoom => "stage_boom",
            Sfx::BrickBreak => "brick_break",
            Sfx::PadClick => "pad_click",
        }
    }

    pub fn from_id(id: &str) -> Option<Sfx> {
        ALL.iter().copied().find(|s| s.id() == id)
    }
}

/// Percussive envelope: tiny attack, linear fall to silence over `gate`.
fn pluck(release: f32) -> Adsr {
    Adsr::new(0.002, 10.0, 0.0, release)
}

fn held(release: f32) -> Adsr {
    Adsr::new(0.003, 0.05, 0.8, release)
}

fn square(duty: f32, f: f32, gate: f32, env: Adsr) -> Voice {
    Voice::new(Wave::Square(duty), f, gate, env, 1.0)
}

fn note(name: &str) -> f32 {
    synth::note_freq(synth::parse_note(name).unwrap_or(69))
}

/// Builds a pluck that decays over `gate` (the decay stage spans the gate).
fn decaying(mut v: Voice) -> Voice {
    v.env.decay = v.gate;
    v
}

/// Superchat SFX tiers by paid amount (DESIGN §8). Same thresholds as the coin throw
/// and the ticker's colour ladder: Small below 10, Medium 10..=15, Big 16 and up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SuperchatTier {
    Small,
    Medium,
    Big,
}

pub const SUPERCHAT_MEDIUM_FROM: u32 = 10;
pub const SUPERCHAT_BIG_FROM: u32 = 16;
/// Pitch buckets the hype-train level picks between (level `0,1 -> 0`, `2,3 -> 1`, ...).
pub const SUPERCHAT_PITCH_STEPS: usize = 5;
const SUPERCHAT_PITCH_SEMITONES: f32 = 1.5;
/// Hard ceiling on the biggest tier's length (owner rule).
pub const SUPERCHAT_MAX_S: f32 = 1.2;

impl SuperchatTier {
    pub const ALL: [SuperchatTier; 3] = [
        SuperchatTier::Small,
        SuperchatTier::Medium,
        SuperchatTier::Big,
    ];

    pub fn from_amount(amount: u32) -> Self {
        if amount >= SUPERCHAT_BIG_FROM {
            SuperchatTier::Big
        } else if amount >= SUPERCHAT_MEDIUM_FROM {
            SuperchatTier::Medium
        } else {
            SuperchatTier::Small
        }
    }

    pub fn index(self) -> usize {
        match self {
            SuperchatTier::Small => 0,
            SuperchatTier::Medium => 1,
            SuperchatTier::Big => 2,
        }
    }
}

/// Hype-train pitch bucket: every two levels step up a semitone and a half.
pub fn superchat_pitch_step(hype_level: u32) -> usize {
    (hype_level as usize / 2).min(SUPERCHAT_PITCH_STEPS - 1)
}

/// Semitone lift of a pitch bucket (the tests read this to check the climb).
pub fn superchat_pitch_semitones(step: usize) -> f32 {
    step.min(SUPERCHAT_PITCH_STEPS - 1) as f32 * SUPERCHAT_PITCH_SEMITONES
}

/// Bright rising arpeggio plus a coin shimmer, growing with the tier (DESIGN §8):
/// notes, a final chord and a noise sparkle are added as the amount grows. `step` is
/// the hype-train pitch bucket.
fn superchat_recipe(tier: SuperchatTier, step: usize) -> (Vec<(f32, Voice)>, f32) {
    let lift = superchat_pitch_semitones(step);
    let semi = |n: &str| note(n) * 2f32.powf(lift / 12.0);
    let notes: &[&str] = match tier {
        SuperchatTier::Small => &["E6", "G6", "B6"],
        SuperchatTier::Medium => &["E6", "G6", "B6", "E7", "G7"],
        SuperchatTier::Big => &["C6", "E6", "G6", "B6", "C7", "E7", "G7"],
    };
    let (spacing, gate) = match tier {
        SuperchatTier::Small => (0.045, 0.055),
        SuperchatTier::Medium => (0.040, 0.060),
        SuperchatTier::Big => (0.040, 0.070),
    };
    let mut v: Vec<(f32, Voice)> = Vec::new();
    for (i, n) in notes.iter().enumerate() {
        let s = square(0.25, semi(n), gate, held(0.006));
        v.push((i as f32 * spacing, s.filter(Filter::Low(9000.0))));
    }
    let tail = notes.len() as f32 * spacing;
    let ping = |t: f32, n: &str| {
        let coin = Voice::new(Wave::Triangle, semi(n), 0.06, pluck(0.02), 0.8);
        (t, decaying(coin).sweep(semi(n) * 0.98, 0.07))
    };
    match tier {
        SuperchatTier::Small => v.push(ping(tail, "G6")),
        SuperchatTier::Medium => {
            v.push(ping(tail, "G6"));
            v.push(ping(tail + 0.06, "E7"));
        }
        SuperchatTier::Big => {
            // A full major chord lands the big tier instead of a single coin ping.
            for n in ["C7", "E7", "G7"] {
                let chord = square(0.5, semi(n), 0.16, held(0.05));
                v.push((tail, chord.filter(Filter::Low(7000.0))));
            }
            v.push(ping(tail + 0.10, "C8"));
        }
    }
    let shimmer_gate = match tier {
        SuperchatTier::Small => 0.06,
        SuperchatTier::Medium => 0.09,
        SuperchatTier::Big => 0.14,
    };
    let shimmer = Voice::new(Wave::Noise, 1.0, shimmer_gate, pluck(0.02), 0.22);
    let seed = match tier {
        SuperchatTier::Small => 71,
        SuperchatTier::Medium => 73,
        SuperchatTier::Big => 79,
    };
    v.push((0.01, shimmer.filter(Filter::High(4000.0)).seed(seed)));
    let level = match tier {
        SuperchatTier::Small => 0.62,
        SuperchatTier::Medium => 0.66,
        SuperchatTier::Big => 0.70,
    };
    (v, level)
}

/// Voices with start times in seconds, and the target peak level (0..1).
fn recipe(sfx: Sfx) -> (Vec<(f32, Voice)>, f32) {
    let mut v: Vec<(f32, Voice)> = Vec::new();
    let level = match sfx {
        Sfx::Jump => {
            let s = square(0.25, 260.0, 0.08, pluck(0.005));
            v.push((0.0, decaying(s.sweep(520.0, 0.085))));
            0.7
        }
        Sfx::Spring => {
            let env = Adsr::new(0.003, 0.2, 0.35, 0.02);
            let s = square(0.5, 220.0, 0.19, env).sweep(920.0, 0.21);
            let s = s.vibrato(25.0, 1.0).filter(Filter::Low(6000.0));
            v.push((0.0, s));
            0.75
        }
        Sfx::Bumper => {
            let env = Adsr::new(0.004, 0.16, 0.5, 0.02);
            let saw = Voice::new(Wave::Saw, 350.0, 0.16, env, 0.5);
            let tri = Voice::new(Wave::Triangle, 350.0, 0.16, env, 0.6);
            let saw = saw.sweep(1180.0, 0.18).filter(Filter::Low(5000.0));
            v.push((0.0, saw));
            v.push((0.0, tri.sweep(1180.0, 0.18)));
            0.65
        }
        Sfx::BreakPad => {
            let crack = Voice::new(Wave::Noise, 1.0, 0.09, pluck(0.02), 0.6);
            let crack = crack.filter(Filter::Low(3500.0)).seed(11);
            let thud = Voice::new(Wave::Triangle, 140.0, 0.09, pluck(0.02), 1.0);
            v.push((0.0, decaying(crack)));
            v.push((0.0, decaying(thud.sweep(60.0, 0.11))));
            0.75
        }
        Sfx::GhostPad => {
            let env = Adsr::new(0.01, 0.1, 0.5, 0.03);
            let t = Voice::new(Wave::Triangle, 660.0, 0.11, env, 1.0);
            v.push((0.0, t.sweep(330.0, 0.14).vibrato(18.0, 0.3)));
            0.5
        }
        Sfx::EnemyPop => {
            let pop = Voice::new(Wave::Noise, 1.0, 0.035, pluck(0.005), 0.8);
            let pop = pop.filter(Filter::Low(5000.0)).seed(23);
            let chirp = square(0.5, 440.0, 0.08, held(0.01)).sweep(880.0, 0.09);
            v.push((0.0, decaying(pop)));
            v.push((0.01, chirp.filter(Filter::Low(6000.0))));
            0.7
        }
        _ => return recipe_more(sfx),
    };
    (v, level)
}

fn recipe_more(sfx: Sfx) -> (Vec<(f32, Voice)>, f32) {
    let mut v: Vec<(f32, Voice)> = Vec::new();
    let level = match sfx {
        Sfx::ShieldBreak => {
            for (i, n) in ["C6", "G5", "E5", "C5"].iter().enumerate() {
                let s = square(0.125, note(n), 0.05, pluck(0.04));
                let s = decaying(s.filter(Filter::Low(7000.0)));
                v.push((i as f32 * 0.05, s));
            }
            let crash = Voice::new(Wave::Noise, 1.0, 0.12, pluck(0.03), 0.5);
            let crash = crash.filter(Filter::High(2000.0)).seed(31);
            v.push((0.0, decaying(crash)));
            0.75
        }
        Sfx::PowerupStart => {
            for (i, n) in ["C5", "E5", "G5", "C6"].iter().enumerate() {
                let rel = if i == 3 { 0.02 } else { 0.005 };
                let s = square(0.5, note(n), 0.04, held(rel));
                v.push((i as f32 * 0.045, s));
            }
            0.65
        }
        Sfx::Superstar => {
            for (i, n) in ["C6", "E6", "G6", "C7"].iter().enumerate() {
                let start = i as f32 * 0.07;
                let s = square(0.25, note(n), 0.09, held(0.03));
                v.push((start, s.filter(Filter::Low(8000.0))));
            }
            let shimmer = Voice::new(Wave::Triangle, note("E7"), 0.18, pluck(0.06), 0.5);
            v.push((0.18, decaying(shimmer)));
            0.85
        }
        // The plain id renders the smallest tier at the base pitch; gameplay plays
        // `render_superchat` with the paid tier and the hype-train pitch instead.
        Sfx::Superchat => return superchat_recipe(SuperchatTier::Small, 0),
        Sfx::GameOver => {
            let notes = ["E4", "Eb4", "D4", "C4"];
            for (i, n) in notes.iter().enumerate() {
                let f = note(n);
                let (gate, rel, to) = match notes.get(i + 1) {
                    Some(next) => (0.12, 0.01, note(next)),
                    None => (0.08, 0.05, f * 0.94),
                };
                let s = square(0.5, f, gate, held(rel)).sweep(to, 0.13);
                v.push((i as f32 * 0.13, s.filter(Filter::Low(3000.0))));
            }
            0.7
        }
        Sfx::UiMove => {
            let s = square(0.5, 720.0, 0.019, pluck(0.003));
            v.push((0.0, decaying(s)));
            0.4
        }
        Sfx::UiConfirm => {
            let lo = square(0.5, 520.0, 0.028, held(0.003));
            let hi = square(0.5, 780.0, 0.035, pluck(0.005));
            v.push((0.0, lo));
            v.push((0.03, decaying(hi)));
            0.6
        }
        Sfx::UiDenied => {
            let s = square(0.5, 160.0, 0.1, held(0.01)).sweep(120.0, 0.11);
            v.push((0.0, s.filter(Filter::Low(2000.0))));
            0.6
        }
        _ => return recipe_gacha(sfx),
    };
    (v, level)
}

fn recipe_gacha(sfx: Sfx) -> (Vec<(f32, Voice)>, f32) {
    let mut v: Vec<(f32, Voice)> = Vec::new();
    let level = match sfx {
        Sfx::GachaMeteor => {
            let env = Adsr::new(0.35, 0.1, 0.8, 0.15);
            let whoosh = Voice::new(Wave::Noise, 1.0, 0.45, env, 0.6);
            let whoosh = whoosh.filter(Filter::Low(1800.0)).seed(47);
            let env = Adsr::new(0.05, 0.1, 0.8, 0.12);
            let rise = Voice::new(Wave::Triangle, 220.0, 0.48, env, 0.8);
            v.push((0.0, whoosh));
            v.push((0.0, rise.sweep(880.0, 0.6)));
            0.7
        }
        Sfx::GachaB => {
            for n in ["E5", "B5"] {
                let s = square(0.25, note(n), 0.16, pluck(0.02));
                v.push((0.0, decaying(s.filter(Filter::Low(5000.0)))));
            }
            0.6
        }
        Sfx::GachaA => {
            for (i, n) in ["F5", "A5", "C6"].iter().enumerate() {
                let start = i as f32 * 0.07;
                let s = square(0.25, note(n), 0.28 - start, pluck(0.04));
                let s = s.vibrato(9.0, 0.1).filter(Filter::Low(6000.0));
                v.push((start, decaying(s)));
            }
            0.7
        }
        Sfx::GachaS => {
            let notes = ["C5", "E5", "G5", "B5", "C6", "E6"];
            let env = Adsr::new(0.004, 0.08, 0.55, 0.1);
            for (i, n) in notes.iter().enumerate() {
                let start = i as f32 * 0.06;
                let s = square(0.25, note(n), 0.55 - start, env);
                v.push((start, s.filter(Filter::Low(6000.0))));
            }
            let bass = Voice::new(Wave::Triangle, note("C4"), 0.55, held(0.1), 1.2);
            v.push((0.0, bass));
            0.85
        }
        _ => return recipe_stage(sfx),
    };
    (v, level)
}

fn recipe_stage(sfx: Sfx) -> (Vec<(f32, Voice)>, f32) {
    let mut v: Vec<(f32, Voice)> = Vec::new();
    let level = match sfx {
        // An explosion played back slow: a dark, swelling noise roar, a sub-bass drop
        // that wobbles like a dragged tape, and a muffled rumble tail.
        Sfx::StageBoom => {
            let env = Adsr::new(0.08, 0.5, 0.45, 0.6);
            let roar = Voice::new(Wave::Noise, 1.0, 0.75, env, 1.0);
            v.push((0.0, roar.filter(Filter::Low(380.0)).seed(71)));
            let env = Adsr::new(0.05, 0.4, 0.5, 0.55);
            let sub = Voice::new(Wave::Sine, 95.0, 0.8, env, 1.3);
            v.push((0.0, sub.sweep(28.0, 1.3).vibrato(3.0, 0.8)));
            let env = Adsr::new(0.02, 0.3, 0.0, 0.1);
            let crack = Voice::new(Wave::Noise, 1.0, 0.3, env, 0.5);
            v.push((0.0, crack.filter(Filter::Low(1200.0)).seed(73)));
            let env = Adsr::new(0.3, 0.4, 0.3, 0.4);
            let tail = Voice::new(Wave::Triangle, 55.0, 0.7, env, 0.6);
            v.push((0.35, tail.sweep(35.0, 1.0).vibrato(2.0, 0.5)));
            0.9
        }
        // A brick crumbling: a gritty crack, a few falling chips, a dull thud.
        Sfx::BrickBreak => {
            let crack = Voice::new(Wave::Noise, 1.0, 0.05, pluck(0.01), 0.9);
            v.push((0.0, decaying(crack.filter(Filter::Low(2600.0)).seed(81))));
            for (i, at) in [0.03, 0.055, 0.08].iter().enumerate() {
                let chip = Voice::new(Wave::Noise, 1.0, 0.025, pluck(0.005), 0.45);
                let chip = chip.filter(Filter::High(1800.0)).seed(83 + i as u32);
                v.push((*at, decaying(chip)));
            }
            let thud = square(0.5, 110.0, 0.07, pluck(0.01)).sweep(55.0, 0.08);
            v.push((0.0, decaying(thud.filter(Filter::Low(900.0)))));
            0.6
        }
        // A short dry click, like a piece snapping into place.
        Sfx::PadClick => {
            let tick = square(0.5, 1900.0, 0.012, pluck(0.003));
            v.push((0.0, decaying(tick)));
            let knock = Voice::new(Wave::Triangle, 420.0, 0.025, pluck(0.005), 0.8);
            v.push((0.0, decaying(knock.sweep(260.0, 0.03))));
            0.45
        }
        _ => 0.0,
    };
    (v, level)
}

/// Renders one effect as mono i16, peak-normalized to its recipe level.
pub fn render_sfx(sfx: Sfx, sr: u32) -> Vec<i16> {
    let (voices, level) = recipe(sfx);
    render_voices(&voices, level, sr)
}

/// Renders the superchat fanfare for a paid amount and hype-train level.
pub fn render_superchat(amount: u32, hype_level: u32, sr: u32) -> Vec<i16> {
    render_superchat_tier(
        SuperchatTier::from_amount(amount),
        superchat_pitch_step(hype_level),
        sr,
    )
}

/// Renders one superchat fanfare variant (the table the AudioSystem pre-renders).
pub fn render_superchat_tier(tier: SuperchatTier, step: usize, sr: u32) -> Vec<i16> {
    let (voices, level) = superchat_recipe(tier, step);
    render_voices(&voices, level, sr)
}

fn render_voices(voices: &[(f32, Voice)], level: f32, sr: u32) -> Vec<i16> {
    let srf = sr as f32;
    let starts: Vec<usize> = voices
        .iter()
        .map(|(t, _)| (t * srf).round() as usize)
        .collect();
    let len = voices
        .iter()
        .zip(&starts)
        .map(|((_, v), s)| s + v.len_samples(sr))
        .max()
        .unwrap_or(0);
    let mut buf = vec![0.0f32; len];
    for ((_, v), s) in voices.iter().zip(&starts) {
        v.render_into(&mut buf, *s, sr);
    }
    // Short fade at the very end guarantees the buffer stops at zero.
    let fade = (0.003 * srf) as usize;
    for (i, x) in buf.iter_mut().rev().take(fade).enumerate() {
        *x *= i as f32 / fade as f32;
    }
    let peak = buf.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    if peak > 0.0 {
        let k = level / peak;
        buf.iter_mut().for_each(|x| *x *= k);
    }
    synth::to_i16(&buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::synth::SAMPLE_RATE;

    #[test]
    fn all_sfx_render() {
        assert_eq!(ALL.len(), 21);
        for &s in ALL {
            let pcm = render_sfx(s, SAMPLE_RATE);
            assert!(!pcm.is_empty(), "{s:?} empty");
            assert!(
                pcm.len() < (2.5 * SAMPLE_RATE as f32) as usize,
                "{s:?} too long"
            );
            let peak = pcm.iter().map(|x| i32::from(*x).abs()).max().unwrap();
            assert!(peak > 3000, "{s:?} silent");
            assert!(f64::from(peak) < 0.97 * f64::from(i16::MAX), "{s:?} clips");
            assert_eq!(Sfx::from_id(s.id()), Some(s));
        }
    }

    #[test]
    fn durations_follow_design() {
        let ms = |s| render_sfx(s, SAMPLE_RATE).len() as f32 * 1000.0 / SAMPLE_RATE as f32;
        assert!((ms(Sfx::Jump) - 85.0).abs() < 10.0);
        assert!((ms(Sfx::UiMove) - 22.0).abs() < 5.0);
        assert!((ms(Sfx::GameOver) - 520.0).abs() < 30.0);
        assert!((ms(Sfx::GachaS) - 650.0).abs() < 30.0);
        assert!(
            ms(Sfx::Superstar) <= 800.0,
            "superstar chime under 0.8 s: {}",
            ms(Sfx::Superstar)
        );
    }

    fn seconds(pcm: &[i16]) -> f32 {
        pcm.len() as f32 / SAMPLE_RATE as f32
    }

    #[test]
    fn superchat_tiers_split_at_the_ticker_thresholds() {
        assert_eq!(SuperchatTier::from_amount(4), SuperchatTier::Small);
        assert_eq!(SuperchatTier::from_amount(9), SuperchatTier::Small);
        assert_eq!(SuperchatTier::from_amount(10), SuperchatTier::Medium);
        assert_eq!(SuperchatTier::from_amount(15), SuperchatTier::Medium);
        assert_eq!(SuperchatTier::from_amount(16), SuperchatTier::Big);
        assert_eq!(SuperchatTier::from_amount(60), SuperchatTier::Big);
        assert_eq!(SuperchatTier::ALL.map(SuperchatTier::index), [0, 1, 2]);
    }

    #[test]
    fn superchat_tiers_get_longer_and_fuller() {
        let small = render_superchat(4, 0, SAMPLE_RATE);
        let medium = render_superchat(12, 0, SAMPLE_RATE);
        let big = render_superchat(20, 0, SAMPLE_RATE);
        assert!(seconds(&small) <= 0.35, "small: {}", seconds(&small));
        assert!(seconds(&medium) > seconds(&small));
        assert!(seconds(&big) > seconds(&medium));
        assert!(seconds(&big) <= SUPERCHAT_MAX_S, "big: {}", seconds(&big));
    }

    #[test]
    fn superchat_never_clips_or_goes_silent() {
        for tier in SuperchatTier::ALL {
            for step in 0..SUPERCHAT_PITCH_STEPS {
                let pcm = render_superchat_tier(tier, step, SAMPLE_RATE);
                let peak = pcm.iter().map(|x| i32::from(*x).abs()).max().unwrap();
                assert!(peak > 3000, "{tier:?}/{step} silent");
                assert!(
                    f64::from(peak) <= f64::from(i16::MAX),
                    "{tier:?}/{step} clips"
                );
                assert!(!pcm.is_empty(), "{tier:?}/{step} empty");
            }
        }
    }

    #[test]
    fn superchat_pitch_climbs_with_the_hype_train_and_tops_out() {
        assert_eq!(superchat_pitch_step(0), 0);
        assert_eq!(superchat_pitch_step(1), 0);
        assert_eq!(superchat_pitch_step(2), 1);
        assert!(superchat_pitch_semitones(1) > superchat_pitch_semitones(0));
        assert!(
            superchat_pitch_semitones(SUPERCHAT_PITCH_STEPS - 1)
                > superchat_pitch_semitones(SUPERCHAT_PITCH_STEPS - 2)
        );
        assert_eq!(superchat_pitch_step(99), SUPERCHAT_PITCH_STEPS - 1);
        for step in 1..SUPERCHAT_PITCH_STEPS {
            assert!(superchat_pitch_semitones(step) > superchat_pitch_semitones(step - 1));
        }
        // The rendered fanfare really climbs: the transposed variant crosses zero more
        // often over the same opening window.
        let crossings = |step: usize| {
            let pcm = render_superchat_tier(SuperchatTier::Small, step, SAMPLE_RATE);
            let window = pcm.len().min(SAMPLE_RATE as usize / 8);
            let s = &pcm[..window];
            s.windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count()
        };
        assert!(crossings(SUPERCHAT_PITCH_STEPS - 1) > crossings(0));
    }
}
