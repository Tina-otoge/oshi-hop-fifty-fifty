//! Procedural SFX recipes from DESIGN.md §8.

use super::synth::{self, Adsr, Filter, Voice, Wave};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Jump,
    Spring,
    Zipline,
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
}

pub const ALL: &[Sfx] = &[
    Sfx::Jump,
    Sfx::Spring,
    Sfx::Zipline,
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
];

impl Sfx {
    /// The DESIGN §8 id, e.g. `"break_pad"`.
    pub fn id(self) -> &'static str {
        match self {
            Sfx::Jump => "jump",
            Sfx::Spring => "spring",
            Sfx::Zipline => "zipline",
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
        Sfx::Zipline => {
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
        Sfx::Superchat => {
            // Small fanfare: quick major arpeggio up, then the coin ping.
            for (i, n) in ["E6", "G6", "B6", "E7"].iter().enumerate() {
                let s = square(0.25, note(n), 0.06, held(0.004));
                v.push((i as f32 * 0.05, s.filter(Filter::Low(7000.0))));
            }
            let coin = Voice::new(Wave::Triangle, note("G6"), 0.08, pluck(0.005), 0.7);
            v.push((0.2, decaying(coin)));
            0.6
        }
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
        _ => 0.0,
    };
    (v, level)
}

/// Renders one effect as mono i16, peak-normalized to its recipe level.
pub fn render_sfx(sfx: Sfx, sr: u32) -> Vec<i16> {
    let (voices, level) = recipe(sfx);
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
        assert_eq!(ALL.len(), 18);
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
}
