//! BGM note data from DESIGN.md §4. Each track is the written 4-bar phrase
//! followed by a varied repeat (different lead timbre, dotted-eighth echo and a
//! snare fill), giving an 8-bar seamless loop.

use super::synth::{Adsr, Channel, Filter, Instrument, Song, Wave};

/// All BGM ids in DESIGN §4 track order.
pub const IDS: &[&str] = &[
    "sketchbook_debut",
    "heartbreak_5050",
    "schale_coffee_break",
    "hollow_cassette",
    "turf_final_spurt",
    "endfield_conveyor",
    "pulling_at_3am",
];

const STEPS: u32 = 16;
const ECHO_DELAY: u32 = 3;

const LEAD_ENV: Adsr = Adsr::new(0.005, 0.12, 0.7, 0.04);
const BASS_ENV: Adsr = Adsr::new(0.004, 0.1, 0.8, 0.03);
const SOFT_ENV: Adsr = Adsr::new(0.03, 0.3, 0.6, 0.18);
const DRUM_ENV: Adsr = Adsr::new(0.0, 0.0, 0.0, 0.0);

fn lead(duty: f32) -> Instrument {
    Instrument::new(Wave::Square(duty), LEAD_ENV, 0.2).filter(Filter::Low(7000.0))
}

fn bass() -> Instrument {
    Instrument::new(Wave::Triangle, BASS_ENV, 0.36)
}

fn drums(gain: f32) -> Instrument {
    Instrument::new(Wave::Noise, DRUM_ENV, gain)
}

struct Track {
    bpm: f32,
    lead: Instrument,
    /// Lead timbre for the second pass.
    lead2: Instrument,
    bass: Instrument,
    drums: Instrument,
    lead_bars: [&'static str; 4],
    bass_bars: [&'static str; 4],
    perc: &'static str,
    /// Replaces the perc bar on the very last bar of the loop.
    fill: &'static str,
}

fn push_bars(ch: &mut Channel, start: u32, bars: &[&str]) {
    let mut step = start;
    for bar in bars {
        let end = ch.push(step, bar);
        debug_assert_eq!(end - step, STEPS, "bar is not 16 steps: {bar:?}");
        step += STEPS;
    }
}

fn build(t: &Track) -> Song {
    let pass2 = 4 * STEPS;

    let mut lead1 = Channel::new(t.lead);
    push_bars(&mut lead1, 0, &t.lead_bars);

    let mut lead2 = Channel::new(t.lead2);
    push_bars(&mut lead2, pass2, &t.lead_bars);

    let mut echo_inst = t.lead2;
    echo_inst.gain *= 0.35;
    echo_inst.filter = Filter::Low(2500.0);
    let mut echo = Channel::new(echo_inst);
    push_bars(&mut echo, pass2 + ECHO_DELAY, &t.lead_bars);

    let mut bass = Channel::new(t.bass);
    push_bars(&mut bass, 0, &t.bass_bars);
    push_bars(&mut bass, pass2, &t.bass_bars);

    let mut perc = Channel::new(t.drums);
    let mut perc_bars = [t.perc; 8];
    perc_bars[7] = t.fill;
    push_bars(&mut perc, 0, &perc_bars);

    Song {
        bpm: t.bpm,
        steps_per_bar: STEPS,
        bars: 8,
        loop_start: 0,
        loop_end: 0,
        channels: vec![lead1, lead2, echo, bass, perc],
    }
}

pub fn song(bgm_id: &str) -> Option<Song> {
    let track = match bgm_id {
        "sketchbook_debut" => Track {
            bpm: 132.0,
            lead: lead(0.25),
            lead2: lead(0.125),
            bass: bass(),
            drums: drums(0.38),
            lead_bars: [
                "E5:2 G5:2 A5:2 G5:2 E5:4 C5:2 D5:2",
                "E5:2 G5:2 C6:2 B5:2 A5:4 -:4",
                "F5:2 A5:2 C6:2 A5:2 G5:2 E5:2 D5:2 C5:2",
                "D5:2 E5:2 G5:2 E5:2 D5:4 -:4",
            ],
            bass_bars: [
                "C3:4 G3:4 C3:4 G3:4",
                "A2:4 E3:4 A2:4 E3:4",
                "F2:4 C3:4 G2:4 D3:4",
                "G2:4 D3:4 G2:2 A2:2 B2:4",
            ],
            perc: "K - H - S - H - K - H K S - H -",
            fill: "K - H - S - H - K - H K S S S S",
        },
        "heartbreak_5050" => Track {
            bpm: 142.0,
            lead: lead(0.5),
            lead2: lead(0.25),
            bass: bass(),
            drums: drums(0.4),
            lead_bars: [
                "A4:2 C5:2 E5:4 D5:2 C5:2 B4:4",
                "C5:2 E5:2 G5:4 F5:2 E5:2 D5:4",
                "E5:2 A5:2 G5:2 E5:2 F5:2 E5:2 D5:2 C5:2",
                "B4:4 E5:4 A4:4 -:4",
            ],
            bass_bars: [
                "A2:2 A2:2 E3:2 A2:2 G2:2 G2:2 D3:2 G2:2",
                "F2:2 F2:2 C3:2 F2:2 G2:2 G2:2 D3:2 G2:2",
                "A2:2 A2:2 E3:2 A2:2 D2:2 D2:2 A2:2 D2:2",
                "E2:4 E3:4 A2:4 E2:4",
            ],
            perc: "K H H - S H K - K H H K S - H S",
            fill: "K H H - S H K - K H S S S S S S",
        },
        "schale_coffee_break" => Track {
            bpm: 126.0,
            lead: lead(0.25),
            lead2: lead(0.5).filter(Filter::Low(4500.0)),
            bass: bass(),
            drums: drums(0.34),
            lead_bars: [
                "A5:3 G5:3 F5:2 -:2 C5:2 D5:2 F5:2",
                "G5:3 A5:3 Bb5:2 -:2 A5:2 G5:2 F5:2",
                "D5:2 F5:2 A5:2 C6:2 Bb5:3 A5:3 G5:2",
                "A5:2 G5:2 F5:2 D5:2 C5:4 -:4",
            ],
            bass_bars: [
                "F2:4 -:2 F2:2 C3:4 F2:4",
                "Bb2:4 -:2 Bb2:2 F3:4 Bb2:4",
                "D2:4 A2:4 G2:4 D3:4",
                "C2:4 G2:4 C3:2 Bb2:2 A2:2 G2:2",
            ],
            perc: "K - - H S - H - - H K - S - H -",
            fill: "K - - H S - H - - H K - S S S S",
        },
        _ => return song_more(bgm_id),
    };
    Some(build(&track))
}

fn song_more(bgm_id: &str) -> Option<Song> {
    let track = match bgm_id {
        "hollow_cassette" => Track {
            bpm: 118.0,
            lead: lead(0.5).gate(0.45),
            lead2: lead(0.25).gate(0.45),
            bass: bass().gate(0.6),
            drums: drums(0.4),
            lead_bars: [
                "D5:2 -:2 F5:2 A5:2 -:2 G5:2 F5:2 D5:2",
                "C5:2 D5:2 -:2 F5:2 E5:2 D5:2 C5:4",
                "D5:2 -:2 A5:2 B5:2 C6:2 B5:2 A5:2 F5:2",
                "G5:2 F5:2 E5:2 D5:2 C5:2 A4:2 D5:4",
            ],
            bass_bars: [
                "D2:2 D3:2 -:2 D2:2 F2:2 G2:2 A2:2 -:2",
                "C2:2 C3:2 -:2 C2:2 E2:2 G2:2 A2:2 G2:2",
                "D2:2 D3:2 -:2 D2:2 F2:2 G2:2 B2:2 A2:2",
                "G2:2 G2:2 A2:2 C3:2 D3:2 C3:2 A2:2 G2:2",
            ],
            perc: "K - H K S - H - K H - K S - H H",
            fill: "K - H K S - H - K H - K S S S S",
        },
        "turf_final_spurt" => Track {
            bpm: 164.0,
            lead: lead(0.25),
            lead2: lead(0.5).filter(Filter::Low(5000.0)),
            bass: bass(),
            drums: drums(0.36),
            lead_bars: [
                "G5:2 G5:1 A5:1 B5:2 D6:2 B5:2 G5:2 A5:4",
                "A5:2 A5:1 B5:1 C6:2 E6:2 D6:2 C6:2 B5:4",
                "E6:2 D6:2 C6:2 B5:2 A5:2 B5:2 C6:2 D6:2",
                "B5:2 G5:2 A5:2 F#5:2 G5:4 -:4",
            ],
            bass_bars: [
                "G2:2 G2:1 G2:1 D3:2 G2:2 G2:2 G2:1 G2:1 D3:2 G2:2",
                "C3:2 C3:1 C3:1 G3:2 C3:2 D3:2 D3:1 D3:1 A3:2 D3:2",
                "E2:2 E2:1 E2:1 B2:2 E2:2 C3:2 C3:1 C3:1 G3:2 C3:2",
                "D3:2 D3:1 D3:1 A3:2 D3:2 G2:4 D2:4",
            ],
            perc: "K H K K S H K K K H K K S H S H",
            fill: "K H K K S H K K K H K K S S S S",
        },
        "endfield_conveyor" => Track {
            bpm: 136.0,
            lead: lead(0.5).gate(0.7),
            lead2: lead(0.25).gate(0.7),
            bass: Instrument::new(Wave::Saw, BASS_ENV, 0.2)
                .filter(Filter::Low(1100.0))
                .gate(0.7),
            drums: drums(0.42),
            lead_bars: [
                "E5:2 B4:2 G5:2 B4:2 F#5:2 B4:2 E5:2 D5:2",
                "C5:2 G4:2 E5:2 G4:2 D5:2 A4:2 F#5:2 D5:2",
                "E5:2 G5:2 B5:2 G5:2 A5:2 G5:2 F#5:2 E5:2",
                "D5:2 F#5:2 A5:2 F#5:2 B5:4 -:4",
            ],
            bass_bars: [
                "E2:2 E2:2 E3:2 E2:2 E2:2 E2:2 E3:2 D2:2",
                "C2:2 C2:2 C3:2 C2:2 D2:2 D2:2 D3:2 D2:2",
                "E2:2 E2:2 E3:2 E2:2 C2:2 C2:2 C3:2 C2:2",
                "D2:2 D2:2 D3:2 D2:2 B1:4 B2:4",
            ],
            perc: "K - H - S - H - K - H - S H K -",
            fill: "K - H - S - H - K - H - S S S S",
        },
        "pulling_at_3am" => Track {
            bpm: 106.0,
            lead: Instrument::new(Wave::Triangle, SOFT_ENV, 0.34).gate(0.95),
            lead2: Instrument::new(Wave::Square(0.125), SOFT_ENV, 0.16)
                .filter(Filter::Low(2200.0))
                .gate(0.95),
            bass: Instrument::new(Wave::Triangle, Adsr::new(0.02, 0.4, 0.75, 0.25), 0.34)
                .gate(0.97),
            drums: drums(0.26),
            lead_bars: [
                "G5:4 F5:2 Eb5:2 D5:4 C5:4",
                "Eb5:4 G5:2 Bb5:2 Ab5:4 G5:4",
                "F5:4 Eb5:2 D5:2 C5:4 Bb4:4",
                "D5:4 Eb5:2 D5:2 C5:6 -:2",
            ],
            bass_bars: ["C2:8 G2:8", "Ab2:8 Eb3:8", "F2:8 Bb2:8", "G2:8 C2:8"],
            perc: "K - - - S - - H - - K - S - H -",
            fill: "K - - - S - - H - - K - S - S S",
        },
        _ => return None,
    };
    Some(build(&track))
}

/// Superstar loop tempo; the last seconds of the effect play the same loop at
/// [`SUPERSTAR_HURRY`] times this.
const SUPERSTAR_BPM: f32 = 176.0;
pub const SUPERSTAR_HURRY: f32 = 1.35;

/// The Superstar power-up loop (DESIGN §2.4), an original 4-bar phrase that replaces the
/// run BGM while the effect lasts. `hurry` renders the faster warning variant.
// nod: Super Mario star power music (the vibe only: fast, bright, wall-to-wall drums)
pub fn superstar(hurry: bool) -> Song {
    let bpm = if hurry {
        SUPERSTAR_BPM * SUPERSTAR_HURRY
    } else {
        SUPERSTAR_BPM
    };
    let lead_bars = [
        "A5:2 C#6:1 E6:1 -:2 E6:2 D6:1 C#6:1 B5:2 A5:2 B5:2",
        "C#6:2 E6:2 A6:2 -:2 G#6:1 F#6:1 E6:2 C#6:4",
        "D6:2 F#6:1 A6:1 -:2 A6:2 G#6:1 F#6:1 E6:2 D6:2 C#6:2",
        "E6:2 B5:1 E6:1 G#6:2 B6:2 A6:1 G#6:1 F#6:2 E6:4",
    ];
    let bass_bars = [
        "A2:2 A3:2 A2:1 A2:1 A3:2 A2:2 A3:2 E3:2 A3:2",
        "F#2:2 F#3:2 F#2:1 F#2:1 F#3:2 F#2:2 F#3:2 C#3:2 F#3:2",
        "D2:2 D3:2 D2:1 D2:1 D3:2 D2:2 D3:2 A2:2 D3:2",
        "E2:2 E3:2 E2:1 E2:1 E3:2 E2:2 E3:2 B2:2 E3:2",
    ];
    let perc = "K - H K S - H K - K H - S - H H";
    let fill = "K - H K S - H K S - S S S S S S";

    let mut lead = Channel::new(lead(0.25).gate(0.8));
    push_bars(&mut lead, 0, &lead_bars);
    let mut double = Channel::new(
        Instrument::new(Wave::Square(0.5), LEAD_ENV, 0.08)
            .filter(Filter::Low(3000.0))
            .gate(0.8)
            .transpose(-12),
    );
    push_bars(&mut double, 0, &lead_bars);
    let mut bass_ch = Channel::new(bass().gate(0.7));
    push_bars(&mut bass_ch, 0, &bass_bars);
    let mut perc_ch = Channel::new(drums(0.38));
    push_bars(&mut perc_ch, 0, &[perc, perc, perc, fill]);

    Song {
        bpm,
        steps_per_bar: STEPS,
        bars: 4,
        loop_start: 0,
        loop_end: 0,
        channels: vec![lead, double, bass_ch, perc_ch],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::synth::{self, SAMPLE_RATE};

    #[test]
    fn every_bgm_has_a_song() {
        for id in IDS {
            assert!(song(id).is_some(), "missing song {id}");
        }
        assert!(song("nope").is_none());
    }

    #[test]
    fn songs_render_cleanly() {
        let limit = 0.97 * f64::from(i16::MAX);
        for id in IDS {
            let s = song(id).unwrap();
            assert!(s.loop_seconds() >= 8.0, "{id} loop too short");
            let pcm = synth::render_song(&s, SAMPLE_RATE);
            assert_eq!(pcm.len(), s.loop_len(SAMPLE_RATE), "{id} loop length");
            let peak = pcm.iter().map(|x| i32::from(*x).abs()).max().unwrap();
            assert!(f64::from(peak) < limit, "{id} peak {peak}");
            let energy: f64 = pcm.iter().map(|x| f64::from(*x).powi(2)).sum();
            let rms = (energy / pcm.len() as f64).sqrt();
            assert!(rms > 1500.0, "{id} too quiet: rms {rms}");
        }
    }

    #[test]
    fn songs_loop_seamlessly() {
        for id in IDS {
            synth::tests::assert_seamless(&song(id).unwrap());
        }
    }

    #[test]
    fn superstar_renders_cleanly_and_loops_at_both_tempos() {
        let limit = 0.97 * f64::from(i16::MAX);
        for hurry in [false, true] {
            let s = superstar(hurry);
            let pcm = synth::render_song(&s, SAMPLE_RATE);
            let peak = pcm.iter().map(|x| i32::from(*x).abs()).max().unwrap();
            assert!(f64::from(peak) < limit, "hurry={hurry} peak {peak}");
            synth::tests::assert_seamless(&s);
        }
        let ratio = superstar(false).loop_seconds() / superstar(true).loop_seconds();
        assert!((ratio - SUPERSTAR_HURRY).abs() < 1e-3, "{ratio}");
    }

    #[test]
    fn bars_fill_the_loop() {
        for id in IDS {
            let s = song(id).unwrap();
            for ch in &s.channels {
                let last = ch.notes.iter().map(|n| n.step + n.len).max().unwrap();
                assert!(last <= s.total_steps() + ECHO_DELAY, "{id} overruns");
            }
        }
    }
}
