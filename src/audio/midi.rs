//! MIDI import for the chiptune synth (PLAN task 3c/M1): parses `.mid` bytes
//! with `midly` and turns them into a [`Song`] the existing synth can render.
//!
//! The synth schedules every note as its own voice, so one [`Channel`] is
//! already polyphonic; imported MIDI channels map 1:1 onto synth channels.

use std::collections::HashMap;

use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};

use super::synth::{Adsr, Channel, Filter, Instrument, NoteEvent, Pitch, Song, Wave};

pub const MAX_FILE_BYTES: usize = 1 << 20;
pub const MAX_LOOP_SECONDS: f32 = 240.0;

const MAX_CHANNELS: usize = 12;
const STEPS_PER_BAR_DEFAULT: u32 = 16;
/// MIDI default tempo, 120 bpm.
const DEFAULT_TEMPO_US: u32 = 500_000;

const LEAD_ENV: Adsr = Adsr::new(0.006, 0.12, 0.72, 0.05);
const BASS_ENV: Adsr = Adsr::new(0.005, 0.10, 0.80, 0.04);
const PAD_ENV: Adsr = Adsr::new(0.02, 0.25, 0.65, 0.12);
const DRUM_ENV: Adsr = Adsr::new(0.0, 0.0, 0.0, 0.0);

#[derive(Debug, Clone, PartialEq)]
pub enum MidiError {
    TooLarge,
    TooLong,
    NoNotes,
    Parse(String),
}

impl MidiError {
    pub fn user_message(&self) -> &'static str {
        match self {
            MidiError::TooLarge => "File too large (max 1 MB)",
            MidiError::TooLong => "Too long (max 4 min)",
            MidiError::NoNotes => "No notes found",
            MidiError::Parse(_) => "Could not read this file",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstrumentPreset {
    Square12,
    Square25,
    Square50,
    Triangle,
    Saw,
    Sine,
    Drums,
    Mute,
}

impl InstrumentPreset {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "square12" => Some(Self::Square12),
            "square25" => Some(Self::Square25),
            "square50" => Some(Self::Square50),
            "triangle" => Some(Self::Triangle),
            "saw" => Some(Self::Saw),
            "sine" => Some(Self::Sine),
            "drums" => Some(Self::Drums),
            "mute" => Some(Self::Mute),
            _ => None,
        }
    }

    fn rank(self) -> u8 {
        match self {
            Self::Square12 => 0,
            Self::Square25 => 1,
            Self::Square50 => 2,
            Self::Triangle => 3,
            Self::Saw => 4,
            Self::Sine => 5,
            Self::Drums => 6,
            Self::Mute => 7,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiOptions {
    pub bpm_scale: f32,
    pub channel_overrides: Vec<(u8, InstrumentPreset)>,
}

impl Default for MidiOptions {
    fn default() -> Self {
        Self {
            bpm_scale: 1.0,
            channel_overrides: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MidiMeta {
    pub track_name: Option<String>,
    pub copyright: Option<String>,
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedSong {
    pub song: Song,
    pub meta: MidiMeta,
    pub bpm: u32,
    pub loop_seconds: f32,
}

type NoteGroups = HashMap<(u8, InstrumentPreset), (Vec<NoteEvent>, u64)>;

#[derive(Debug, Clone, Copy)]
struct PendingNote {
    channel: u8,
    key: u8,
    vel: u8,
    preset: InstrumentPreset,
    start: u64,
}

#[derive(Debug, Clone, Copy)]
struct RawNote {
    channel: u8,
    key: u8,
    vel: u8,
    preset: InstrumentPreset,
    start: u64,
    end: u64,
}

pub fn import(bytes: &[u8], opts: &MidiOptions) -> Result<ImportedSong, MidiError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(MidiError::TooLarge);
    }
    let smf = Smf::parse(bytes).map_err(|e| MidiError::Parse(e.to_string()))?;
    let ticks_per_beat = match smf.header.timing {
        Timing::Metrical(t) => t.as_int(),
        Timing::Timecode(..) => {
            return Err(MidiError::Parse("SMPTE timing is not supported".to_owned()));
        }
    };
    if ticks_per_beat == 0 {
        return Err(MidiError::Parse("zero ticks per beat".to_owned()));
    }

    let mut meta = MidiMeta::default();
    let mut tempo: Option<(u64, u32)> = None;
    let mut signature: Option<(u64, u32)> = None;
    let mut notes: Vec<RawNote> = Vec::new();

    for (track_index, track) in smf.tracks.iter().enumerate() {
        let mut tick = 0u64;
        let mut programs = [0u8; 16];
        let mut pending: Vec<PendingNote> = Vec::new();
        for event in track {
            tick = tick.saturating_add(u64::from(event.delta.as_int()));
            match event.kind {
                TrackEventKind::Midi { channel, message } => {
                    let channel = channel.as_int();
                    match message {
                        MidiMessage::NoteOn { key, vel } => {
                            let key = key.as_int();
                            if vel.as_int() == 0 {
                                close_note(&mut pending, &mut notes, channel, key, tick);
                            } else {
                                let preset =
                                    channel_preset(channel, programs[usize::from(channel)], opts);
                                if preset != InstrumentPreset::Mute {
                                    pending.push(PendingNote {
                                        channel,
                                        key,
                                        vel: vel.as_int(),
                                        preset,
                                        start: tick,
                                    });
                                }
                            }
                        }
                        MidiMessage::NoteOff { key, .. } => {
                            close_note(&mut pending, &mut notes, channel, key.as_int(), tick);
                        }
                        MidiMessage::ProgramChange { program } => {
                            programs[usize::from(channel)] = program.as_int();
                        }
                        _ => {}
                    }
                }
                TrackEventKind::Meta(message) => match message {
                    MetaMessage::TrackName(name)
                        if track_index == 0 && meta.track_name.is_none() =>
                    {
                        meta.track_name = decode_text(name);
                    }
                    MetaMessage::Copyright(data) if meta.copyright.is_none() => {
                        meta.copyright = decode_text(data);
                    }
                    MetaMessage::Text(data) if meta.text.is_none() => {
                        meta.text = decode_text(data);
                    }
                    MetaMessage::Tempo(us) => {
                        tempo = earliest(tempo, tick, us.as_int());
                    }
                    MetaMessage::TimeSignature(num, den, _, _) => {
                        if let Some(spb) = steps_per_bar(num, den) {
                            signature = earliest(signature, tick, spb);
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        for note in pending.drain(..) {
            notes.push(RawNote {
                channel: note.channel,
                key: note.key,
                vel: note.vel,
                preset: note.preset,
                start: note.start,
                end: tick.max(note.start),
            });
        }
    }

    if notes.is_empty() {
        return Err(MidiError::NoNotes);
    }

    let tempo_us = match tempo {
        Some((_, us)) if us > 0 => f64::from(us),
        _ => f64::from(DEFAULT_TEMPO_US),
    };
    let scale = if opts.bpm_scale.is_finite() && opts.bpm_scale > 0.0 {
        opts.bpm_scale.clamp(0.1, 10.0)
    } else {
        1.0
    };
    let bpm = (60_000_000.0 / tempo_us * f64::from(scale)).clamp(1.0, 1000.0);

    let steps_per_bar = signature.map_or(STEPS_PER_BAR_DEFAULT, |(_, spb)| spb);
    // The synth's `Song::step_seconds` treats a bar as four beats, so a 16th
    // note only lasts 15/bpm seconds when `steps_per_bar` is 16. Compensate the
    // tempo for other meters so imported notes keep their written duration.
    let song_bpm = bpm * f64::from(STEPS_PER_BAR_DEFAULT) / f64::from(steps_per_bar);
    let quant = u64::from(ticks_per_beat) / 4;
    let quant = quant.max(1);

    let mut min_start = u64::MAX;
    let mut max_end = 0u64;
    let mut spans: Vec<(u64, u64)> = Vec::with_capacity(notes.len());
    for note in &notes {
        let start = round_div(note.start, quant);
        let end = round_div(note.end, quant);
        let len = end.saturating_sub(start).max(1);
        min_start = min_start.min(start);
        max_end = max_end.max(start.saturating_add(len));
        spans.push((start, len));
    }
    let bars = max_end.div_ceil(u64::from(steps_per_bar)).max(1);
    let total_steps = match bars.checked_mul(u64::from(steps_per_bar)) {
        Some(total) if total <= u64::from(u32::MAX) => total,
        _ => return Err(MidiError::TooLong),
    };
    let loop_seconds = total_steps as f64 * 240.0 / song_bpm / f64::from(steps_per_bar);
    if !loop_seconds.is_finite() || loop_seconds > f64::from(MAX_LOOP_SECONDS) {
        return Err(MidiError::TooLong);
    }

    let mut groups: NoteGroups = HashMap::new();
    for (note, (start, len)) in notes.iter().zip(&spans) {
        let step = u32::try_from(start - min_start).map_err(|_| MidiError::TooLong)?;
        let len = u32::try_from(*len).map_err(|_| MidiError::TooLong)?;
        let pitch = match note.preset {
            InstrumentPreset::Drums => drum_pitch(note.key),
            _ => Pitch::Midi(note.key),
        };
        let entry = groups.entry((note.channel, note.preset)).or_default();
        entry.0.push(NoteEvent { step, len, pitch });
        entry.1 += u64::from(note.vel) + 1;
    }

    let mut entries: Vec<_> = groups.into_iter().collect();
    if entries.len() > MAX_CHANNELS {
        entries.sort_by(|a, b| {
            b.1.1
                .cmp(&a.1.1)
                .then_with(|| b.1.0.len().cmp(&a.1.0.len()))
        });
        entries.truncate(MAX_CHANNELS);
    }
    entries.sort_by_key(|((channel, preset), _)| (*channel, preset.rank()));

    let mut channels = Vec::with_capacity(entries.len());
    for ((_, preset), (mut events, _)) in entries {
        let Some(inst) = instrument(preset) else {
            continue;
        };
        events.sort_by_key(|n| n.step);
        channels.push(Channel {
            inst,
            notes: events,
        });
    }

    let song = Song {
        bpm: song_bpm as f32,
        steps_per_bar,
        bars: bars as u32,
        channels,
    };
    Ok(ImportedSong {
        loop_seconds: song.loop_seconds(),
        bpm: bpm.round() as u32,
        song,
        meta,
    })
}

fn close_note(
    pending: &mut Vec<PendingNote>,
    notes: &mut Vec<RawNote>,
    channel: u8,
    key: u8,
    tick: u64,
) {
    let Some(index) = pending
        .iter()
        .rposition(|n| n.channel == channel && n.key == key)
    else {
        return;
    };
    let note = pending.remove(index);
    notes.push(RawNote {
        channel: note.channel,
        key: note.key,
        vel: note.vel,
        preset: note.preset,
        start: note.start,
        end: tick.max(note.start),
    });
}

fn channel_preset(channel: u8, program: u8, opts: &MidiOptions) -> InstrumentPreset {
    if let Some((_, preset)) = opts.channel_overrides.iter().find(|(ch, _)| *ch == channel) {
        return *preset;
    }
    if channel == 9 {
        InstrumentPreset::Drums
    } else {
        preset_from_program(program)
    }
}

fn preset_from_program(program: u8) -> InstrumentPreset {
    match program {
        0..=7 | 24..=31 => InstrumentPreset::Square25,
        8..=15 => InstrumentPreset::Square12,
        16..=23 | 80..=87 => InstrumentPreset::Square50,
        32..=39 | 64..=79 => InstrumentPreset::Triangle,
        40..=63 | 88..=95 => InstrumentPreset::Saw,
        _ => InstrumentPreset::Square25,
    }
}

fn drum_pitch(key: u8) -> Pitch {
    match key {
        35 | 36 | 41 | 43 | 45 => Pitch::Kick,
        38 | 39 | 40 | 47 | 48 | 50 => Pitch::Snare,
        _ => Pitch::Hat,
    }
}

fn instrument(preset: InstrumentPreset) -> Option<Instrument> {
    match preset {
        InstrumentPreset::Square12 => {
            Some(Instrument::new(Wave::Square(0.125), LEAD_ENV, 0.16).filter(Filter::Low(6500.0)))
        }
        InstrumentPreset::Square25 => {
            Some(Instrument::new(Wave::Square(0.25), LEAD_ENV, 0.15).filter(Filter::Low(6000.0)))
        }
        InstrumentPreset::Square50 => {
            Some(Instrument::new(Wave::Square(0.5), LEAD_ENV, 0.13).filter(Filter::Low(5000.0)))
        }
        InstrumentPreset::Triangle => {
            Some(Instrument::new(Wave::Triangle, BASS_ENV, 0.22).gate(0.98))
        }
        InstrumentPreset::Saw => Some(
            Instrument::new(Wave::Saw, LEAD_ENV, 0.12)
                .filter(Filter::Low(2600.0))
                .gate(0.85),
        ),
        InstrumentPreset::Sine => Some(Instrument::new(Wave::Sine, PAD_ENV, 0.18).gate(0.97)),
        InstrumentPreset::Drums => Some(Instrument::new(Wave::Noise, DRUM_ENV, 0.32)),
        InstrumentPreset::Mute => None,
    }
}

fn earliest(current: Option<(u64, u32)>, tick: u64, value: u32) -> Option<(u64, u32)> {
    match current {
        Some((t, _)) if t <= tick => current,
        _ => Some((tick, value)),
    }
}

fn steps_per_bar(num: u8, den: u8) -> Option<u32> {
    let denominator = 1u32.checked_shl(u32::from(den))?;
    let steps = u32::from(num) * STEPS_PER_BAR_DEFAULT / denominator;
    (1..=64).contains(&steps).then_some(steps)
}

fn round_div(tick: u64, quant: u64) -> u64 {
    tick.saturating_add(quant / 2) / quant
}

fn decode_text(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

pub fn title_from_filename(stem: &str) -> String {
    let stem = match stem.get(stem.len().saturating_sub(4)..) {
        Some(ext) if ext.eq_ignore_ascii_case(".mid") => &stem[..stem.len() - 4],
        _ => stem,
    };
    let mut title = String::new();
    for word in stem.split(['_', '-']).flat_map(str::split_whitespace) {
        if !title.is_empty() {
            title.push(' ');
        }
        for (i, ch) in word.chars().enumerate() {
            if i == 0 {
                title.extend(ch.to_uppercase());
            } else {
                title.extend(ch.to_lowercase());
            }
        }
    }
    if title.is_empty() {
        return "Untitled".to_owned();
    }
    ellipsize(&title, 28)
}

pub fn credit_fallback(meta: &MidiMeta) -> Option<String> {
    let raw = meta.copyright.as_deref().or(meta.text.as_deref())?;
    let trimmed: String = raw.trim().chars().take(40).collect();
    (!trimmed.is_empty()).then_some(trimmed)
}

pub fn title_fallback(meta: &MidiMeta) -> Option<String> {
    let name = meta.track_name.as_deref()?.trim();
    let generic = name.eq_ignore_ascii_case("track 1") || name.eq_ignore_ascii_case("untitled");
    (!name.is_empty() && !generic).then(|| name.to_owned())
}

fn ellipsize(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(3)).collect();
    out.push_str("...");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::synth::{SAMPLE_RATE, render_song};
    use midly::num::{u4, u7, u15, u24, u28};
    use midly::{Format, Fps, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};

    fn event(delta: u32, kind: TrackEventKind<'static>) -> midly::TrackEvent<'static> {
        midly::TrackEvent {
            delta: u28::new(delta),
            kind,
        }
    }

    fn note_on(channel: u8, key: u8, vel: u8, delta: u32) -> midly::TrackEvent<'static> {
        event(
            delta,
            TrackEventKind::Midi {
                channel: u4::new(channel),
                message: MidiMessage::NoteOn {
                    key: u7::new(key),
                    vel: u7::new(vel),
                },
            },
        )
    }

    fn note_off(channel: u8, key: u8, delta: u32) -> midly::TrackEvent<'static> {
        event(
            delta,
            TrackEventKind::Midi {
                channel: u4::new(channel),
                message: MidiMessage::NoteOff {
                    key: u7::new(key),
                    vel: u7::new(64),
                },
            },
        )
    }

    fn program(channel: u8, program: u8, delta: u32) -> midly::TrackEvent<'static> {
        event(
            delta,
            TrackEventKind::Midi {
                channel: u4::new(channel),
                message: MidiMessage::ProgramChange {
                    program: u7::new(program),
                },
            },
        )
    }

    fn meta(delta: u32, message: MetaMessage<'static>) -> midly::TrackEvent<'static> {
        event(delta, TrackEventKind::Meta(message))
    }

    fn tempo(delta: u32, micros: u32) -> midly::TrackEvent<'static> {
        meta(delta, MetaMessage::Tempo(u24::new(micros)))
    }

    fn signature(delta: u32, num: u8, den: u8) -> midly::TrackEvent<'static> {
        meta(delta, MetaMessage::TimeSignature(num, den, 24, 8))
    }

    fn end() -> midly::TrackEvent<'static> {
        meta(0, MetaMessage::EndOfTrack)
    }

    fn file_with_timing(timing: Timing, tracks: Vec<Vec<midly::TrackEvent<'static>>>) -> Vec<u8> {
        let smf = Smf {
            header: Header::new(Format::Parallel, timing),
            tracks,
        };
        let mut bytes = Vec::new();
        smf.write_std(&mut bytes).expect("in-memory write");
        bytes
    }

    fn file(tpb: u16, tracks: Vec<Vec<midly::TrackEvent<'static>>>) -> Vec<u8> {
        file_with_timing(Timing::Metrical(u15::new(tpb)), tracks)
    }

    /// Original five-note scale, one sixteenth per note, 96 ticks per beat.
    fn scale() -> Vec<u8> {
        let mut track = Vec::new();
        for key in [60u8, 62, 64, 67, 72] {
            track.push(note_on(0, key, 100, 0));
            track.push(note_off(0, key, 24));
        }
        track.push(end());
        file(96, vec![track])
    }

    fn pitches(channel: &Channel) -> Vec<Pitch> {
        channel.notes.iter().map(|n| n.pitch).collect()
    }

    #[test]
    fn quantizes_to_sixteenth_steps() {
        let imported = import(&scale(), &MidiOptions::default()).unwrap();
        assert_eq!(imported.song.channels.len(), 1);
        let notes = &imported.song.channels[0].notes;
        assert_eq!(
            notes.iter().map(|n| n.step).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4]
        );
        assert!(notes.iter().all(|n| n.len == 1));
        assert_eq!(imported.song.steps_per_bar, 16);
        assert_eq!(imported.song.bars, 1);
        assert_eq!(imported.bpm, 120);
    }

    #[test]
    fn trims_leading_silence_and_rounds_bars() {
        let mut track = vec![
            note_on(0, 72, 90, 96),
            note_off(0, 72, 24),
            note_on(0, 74, 90, 96),
            note_off(0, 74, 48),
            end(),
        ];
        let imported = import(&file(96, vec![track]), &MidiOptions::default()).unwrap();
        let notes = &imported.song.channels[0].notes;
        assert_eq!(notes.iter().map(|n| n.step).collect::<Vec<_>>(), vec![0, 5]);
        assert_eq!(imported.song.bars, 1);
        assert!((imported.loop_seconds - 2.0).abs() < 1e-4);

        track = vec![note_on(0, 60, 90, 0), note_off(0, 60, 20 * 24), end()];
        let imported = import(&file(96, vec![track]), &MidiOptions::default()).unwrap();
        assert_eq!(imported.song.bars, 2);
        assert_eq!(imported.song.total_steps(), 32);
    }

    #[test]
    fn honors_three_four_time_signature() {
        let track = vec![
            signature(0, 3, 2),
            note_on(0, 60, 90, 0),
            note_off(0, 60, 12 * 24),
            note_on(0, 64, 90, 0),
            note_off(0, 64, 12 * 24),
            end(),
        ];
        let imported = import(&file(96, vec![track]), &MidiOptions::default()).unwrap();
        assert_eq!(imported.song.steps_per_bar, 12);
        assert_eq!(imported.song.bars, 2);
        assert_eq!(imported.song.total_steps(), 24);
        assert!((imported.loop_seconds - imported.song.loop_seconds()).abs() < 1e-4);
        assert!(imported.loop_seconds > 0.0);
    }

    #[test]
    fn polyphonic_chords_share_one_channel() {
        let track = vec![
            note_on(0, 60, 90, 0),
            note_on(0, 64, 90, 0),
            note_on(0, 67, 90, 0),
            note_off(0, 60, 24),
            note_off(0, 64, 0),
            note_off(0, 67, 0),
            end(),
        ];
        let imported = import(&file(96, vec![track]), &MidiOptions::default()).unwrap();
        assert_eq!(imported.song.channels.len(), 1);
        let notes = &imported.song.channels[0].notes;
        assert_eq!(notes.len(), 3);
        assert_eq!(
            pitches(&imported.song.channels[0]),
            vec![Pitch::Midi(60), Pitch::Midi(64), Pitch::Midi(67)]
        );
        assert!(notes.iter().all(|n| n.step == 0 && n.len == 1));
    }

    #[test]
    fn maps_drum_keys_on_channel_ten() {
        let mut track = Vec::new();
        for key in [36u8, 38, 42, 41, 47, 35, 40, 57] {
            track.push(note_on(9, key, 100, 0));
            track.push(note_off(9, key, 24));
        }
        track.push(end());
        let imported = import(&file(96, vec![track]), &MidiOptions::default()).unwrap();
        assert_eq!(imported.song.channels.len(), 1);
        assert_eq!(
            pitches(&imported.song.channels[0]),
            vec![
                Pitch::Kick,
                Pitch::Snare,
                Pitch::Hat,
                Pitch::Kick,
                Pitch::Snare,
                Pitch::Kick,
                Pitch::Snare,
                Pitch::Hat,
            ]
        );
        assert_eq!(imported.song.channels[0].inst.wave, Wave::Noise);
    }

    #[test]
    fn maps_gm_programs_to_presets() {
        let track = vec![
            program(0, 32, 0),
            note_on(0, 40, 90, 0),
            program(1, 0, 0),
            note_on(1, 60, 90, 0),
            program(2, 40, 0),
            note_on(2, 67, 90, 0),
            note_off(0, 40, 24),
            note_off(1, 60, 0),
            note_off(2, 67, 0),
            end(),
        ];
        let imported = import(&file(96, vec![track]), &MidiOptions::default()).unwrap();
        assert_eq!(imported.song.channels.len(), 3);
        let waves: Vec<_> = imported.song.channels.iter().map(|c| c.inst.wave).collect();
        assert_eq!(waves, vec![Wave::Triangle, Wave::Square(0.25), Wave::Saw]);
    }

    #[test]
    fn caps_synth_channels_at_twelve() {
        let mut track = Vec::new();
        for channel in 0u8..16 {
            track.push(program(channel, 24, 0));
            track.push(note_on(channel, 60, 60, 0));
            track.push(note_off(channel, 60, 24));
        }
        track.push(end());
        let imported = import(&file(96, vec![track]), &MidiOptions::default()).unwrap();
        assert_eq!(imported.song.channels.len(), 12);
    }

    #[test]
    fn applies_channel_overrides_including_mute() {
        let track = vec![
            note_on(0, 60, 90, 0),
            note_on(1, 62, 90, 0),
            note_on(2, 64, 90, 0),
            note_off(0, 60, 24),
            note_off(1, 62, 0),
            note_off(2, 64, 0),
            end(),
        ];
        let opts = MidiOptions {
            bpm_scale: 1.0,
            channel_overrides: vec![
                (0, InstrumentPreset::Sine),
                (1, InstrumentPreset::Mute),
                (2, InstrumentPreset::Drums),
            ],
        };
        let imported = import(&file(96, vec![track]), &opts).unwrap();
        assert_eq!(imported.song.channels.len(), 2);
        assert_eq!(imported.song.channels[0].inst.wave, Wave::Sine);
        assert_eq!(imported.song.channels[1].inst.wave, Wave::Noise);
        assert_eq!(pitches(&imported.song.channels[1]), vec![Pitch::Hat]);
        assert_eq!(
            InstrumentPreset::from_name("square25"),
            Some(InstrumentPreset::Square25)
        );
        assert_eq!(InstrumentPreset::from_name("nope"), None);
    }

    #[test]
    fn bpm_scale_changes_tempo_and_loop_length() {
        let bytes = scale();
        let plain = import(&bytes, &MidiOptions::default()).unwrap();
        let fast = import(
            &bytes,
            &MidiOptions {
                bpm_scale: 2.0,
                ..MidiOptions::default()
            },
        )
        .unwrap();
        assert_eq!(plain.bpm, 120);
        assert_eq!(fast.bpm, 240);
        assert!((plain.loop_seconds - 2.0 * fast.loop_seconds).abs() < 1e-4);
    }

    #[test]
    fn reads_meta_fallbacks() {
        let track = vec![
            meta(0, MetaMessage::TrackName(b"Cool Tune")),
            meta(0, MetaMessage::Copyright(b"(c) Somebody")),
            meta(0, MetaMessage::Text(b"liner note")),
            note_on(0, 60, 90, 0),
            note_off(0, 60, 24),
            end(),
        ];
        let imported = import(&file(96, vec![track]), &MidiOptions::default()).unwrap();
        assert_eq!(imported.meta.track_name.as_deref(), Some("Cool Tune"));
        assert_eq!(imported.meta.copyright.as_deref(), Some("(c) Somebody"));
        assert_eq!(
            credit_fallback(&imported.meta).as_deref(),
            Some("(c) Somebody")
        );
        assert_eq!(title_fallback(&imported.meta).as_deref(), Some("Cool Tune"));

        let generic = MidiMeta {
            track_name: Some("Track 1".to_owned()),
            copyright: None,
            text: None,
        };
        assert_eq!(title_fallback(&generic), None);
        assert_eq!(credit_fallback(&generic), None);

        let long = MidiMeta {
            track_name: Some("Untitled".to_owned()),
            copyright: Some("x".repeat(60)),
            text: None,
        };
        let credit = credit_fallback(&long).unwrap();
        assert_eq!(credit.chars().count(), 40);
        assert_eq!(title_fallback(&long), None);
    }

    #[test]
    fn filename_titles_are_humanized() {
        assert_eq!(title_from_filename("my_cool-song_v2"), "My Cool Song V2");
        assert_eq!(title_from_filename("my_song.mid"), "My Song");
        let long = title_from_filename("a_very_long_song_name_that_keeps_going_and_going");
        assert!(long.chars().count() <= 28);
        assert!(long.ends_with("..."));
        assert_eq!(title_from_filename(""), "Untitled");
    }

    #[test]
    fn reports_import_errors() {
        let huge = vec![0u8; MAX_FILE_BYTES + 1];
        assert_eq!(
            import(&huge, &MidiOptions::default()).unwrap_err(),
            MidiError::TooLarge
        );
        assert!(matches!(
            import(b"definitely not a midi file", &MidiOptions::default()),
            Err(MidiError::Parse(_))
        ));
        assert_eq!(
            import(&file(96, vec![vec![end()]]), &MidiOptions::default()).unwrap_err(),
            MidiError::NoNotes
        );

        let mut long = vec![
            note_on(0, 60, 100, 0),
            note_off(0, 60, 24),
            note_on(0, 67, 100, 46440),
            note_off(0, 67, 24),
            end(),
        ];
        assert_eq!(
            import(&file(96, vec![long.clone()]), &MidiOptions::default()).unwrap_err(),
            MidiError::TooLong
        );

        long = vec![
            note_on(0, 60, 100, 0),
            note_off(0, 60, 24),
            note_on(0, 67, 100, 0x0FFF_FFFF),
            note_off(0, 67, 24),
            end(),
        ];
        assert_eq!(
            import(&file(96, vec![long]), &MidiOptions::default()).unwrap_err(),
            MidiError::TooLong
        );

        let smpte = file_with_timing(
            Timing::Timecode(Fps::Fps25, 40),
            vec![vec![note_on(0, 60, 90, 0), note_off(0, 60, 24), end()]],
        );
        assert!(matches!(
            import(&smpte, &MidiOptions::default()),
            Err(MidiError::Parse(_))
        ));

        assert_eq!(
            MidiError::TooLarge.user_message(),
            "File too large (max 1 MB)"
        );
        assert_eq!(MidiError::TooLong.user_message(), "Too long (max 4 min)");
        assert_eq!(MidiError::NoNotes.user_message(), "No notes found");
        assert_eq!(
            MidiError::Parse(String::new()).user_message(),
            "Could not read this file"
        );
    }

    #[test]
    fn tolerates_zero_tempo_unclosed_notes_and_velocity_zero() {
        let zero_tempo = vec![
            tempo(0, 0),
            note_on(0, 60, 100, 0),
            note_off(0, 60, 24),
            end(),
        ];
        let imported = import(&file(96, vec![zero_tempo]), &MidiOptions::default()).unwrap();
        assert_eq!(imported.bpm, 120);

        let unclosed = vec![
            note_on(0, 60, 100, 0),
            note_on(0, 60, 0, 48),
            note_on(0, 64, 100, 0),
            end(),
        ];
        let imported = import(&file(96, vec![unclosed]), &MidiOptions::default()).unwrap();
        let notes = &imported.song.channels[0].notes;
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].len, 2);
        assert_eq!(notes[1].step, 2);
    }

    #[test]
    fn imported_song_renders_expected_loop() {
        let imported = import(&scale(), &MidiOptions::default()).unwrap();
        let pcm = render_song(&imported.song, SAMPLE_RATE);
        assert_eq!(pcm.len(), imported.song.loop_len(SAMPLE_RATE));
        assert_eq!(pcm.len(), (SAMPLE_RATE as f32 * 2.0) as usize);
        assert!(pcm.iter().any(|s| *s != 0));
        let peak = pcm.iter().map(|s| i32::from(*s).abs()).max().unwrap();
        assert!(peak > 1000, "peak {peak}");
    }
}
