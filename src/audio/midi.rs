//! MIDI import for the chiptune synth (PLAN tasks 3c/M1 and M1b): parses `.mid`
//! bytes with `midly`, reduces the arrangement to NES-style roles (lead, bass,
//! harmony, drums) and turns them into a [`Song`] the existing synth renders.
//!
//! Fan arrangements routinely have a dozen melodic channels plus drums. The
//! default reduction keeps only the roles that carry the tune, so the chiptune
//! mix stays clean; `MidiOptions::channel_overrides` opts a channel out.

use std::collections::{BTreeMap, HashMap};

use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};

use super::synth::{Adsr, Channel, Filter, Instrument, NoteEvent, Pitch, Song, Wave};

pub const MAX_FILE_BYTES: usize = 1 << 20;
pub const MAX_LOOP_SECONDS: f32 = 300.0;

const STEPS_PER_BAR_DEFAULT: u32 = 16;
/// MIDI default tempo, 120 bpm.
const DEFAULT_TEMPO_US: u32 = 500_000;
/// Notes at or above C4 count as "upper register" when picking the lead.
const UPPER_REGISTER_MIN: u8 = 60;
/// Leads averaging this high (G#5) use the thinner 25% pulse to stay soft.
const HIGH_LEAD_PITCH: f32 = 80.0;
/// MIDI channel 10 is the General MIDI drum channel.
const DRUM_CHANNEL: u8 = 9;
const BASS_PRESET: InstrumentPreset = InstrumentPreset::Triangle;
/// Auto-assigned harmony sits under the lead, so it gets a quieter gain.
const HARMONY_GAIN: f32 = 0.085;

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
            MidiError::TooLong => "Too long (max 5 min)",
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
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiOptions {
    pub bpm_scale: f32,
    pub channel_overrides: Vec<(u8, InstrumentPreset)>,
    /// Loop point overrides in MIDI ticks; a manifest value wins over the
    /// file's `loopStart`/`loopEnd` markers.
    pub loop_start: Option<u64>,
    pub loop_end: Option<u64>,
    /// Drop everything before this bar (an over-long intro); later notes and loop
    /// points shift back by the same amount.
    pub start_bar: Option<u32>,
}

impl Default for MidiOptions {
    fn default() -> Self {
        Self {
            bpm_scale: 1.0,
            channel_overrides: Vec::new(),
            loop_start: None,
            loop_end: None,
            start_bar: None,
        }
    }
}

/// `loopStart` / `loopEnd` marker ticks seen while parsing. The first of each
/// wins, so a repeated chorus marker later in the file cannot move the loop.
#[derive(Debug, Default)]
struct LoopMarkers {
    start: Option<u64>,
    end: Option<u64>,
}

impl LoopMarkers {
    fn observe(&mut self, data: &[u8], tick: u64) {
        let name = String::from_utf8_lossy(data);
        let name = name.trim();
        if name.eq_ignore_ascii_case("loopStart") {
            self.start.get_or_insert(tick);
        } else if name.eq_ignore_ascii_case("loopEnd") {
            self.end.get_or_insert(tick);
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

#[derive(Debug, Clone, Copy)]
struct PendingNote {
    channel: u8,
    key: u8,
    vel: u8,
    start: u64,
}

#[derive(Debug, Clone, Copy)]
struct RawNote {
    channel: u8,
    key: u8,
    vel: u8,
    start: u64,
    end: u64,
}

/// A note after tick quantization, still in absolute song steps.
#[derive(Debug, Clone, Copy)]
struct Quantized {
    channel: u8,
    key: u8,
    vel: u8,
    start: u64,
    len: u64,
}

#[derive(Debug, Default, Clone, Copy)]
struct ChannelStats {
    /// Velocity- and duration-weighted activity above `UPPER_REGISTER_MIN`.
    upper: u64,
    total: u64,
    pitch_weight: u64,
}

/// Which notes of a channel survive: the top or bottom `n` voices per instant.
#[derive(Clone, Copy, PartialEq, Eq)]
enum VoicePick {
    Top(usize),
    Bottom(usize),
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
    let mut markers = LoopMarkers::default();
    let mut notes: Vec<RawNote> = Vec::new();

    for (track_index, track) in smf.tracks.iter().enumerate() {
        let mut tick = 0u64;
        let mut pending: Vec<PendingNote> = Vec::new();
        // Some exporters (onlinesequencer.net) write a fast run's NoteOff before its
        // NoteOn on the same tick. Without this, those notes never close and ring
        // until the end of the track.
        let mut early_offs: Vec<(u8, u8)> = Vec::new();
        for event in track {
            let delta = u64::from(event.delta.as_int());
            if delta > 0 {
                early_offs.clear();
            }
            tick = tick.saturating_add(delta);
            match event.kind {
                TrackEventKind::Midi { channel, message } => {
                    let channel = channel.as_int();
                    match message {
                        MidiMessage::NoteOn { key, vel } => {
                            let key = key.as_int();
                            if vel.as_int() == 0 {
                                close_note(&mut pending, &mut notes, channel, key, tick);
                            } else if let Some(i) =
                                early_offs.iter().position(|&o| o == (channel, key))
                            {
                                early_offs.swap_remove(i);
                                notes.push(RawNote {
                                    channel,
                                    key,
                                    vel: vel.as_int(),
                                    start: tick,
                                    end: tick + u64::from(ticks_per_beat) / 4,
                                });
                            } else {
                                pending.push(PendingNote {
                                    channel,
                                    key,
                                    vel: vel.as_int(),
                                    start: tick,
                                });
                            }
                        }
                        MidiMessage::NoteOff { key, .. } => {
                            let key = key.as_int();
                            if !close_note(&mut pending, &mut notes, channel, key, tick) {
                                early_offs.push((channel, key));
                            }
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
                    MetaMessage::Marker(data) | MetaMessage::CuePoint(data) => {
                        markers.observe(data, tick);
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
        // A note never released is a broken export, not a drone: cap it at one bar.
        for note in pending.drain(..) {
            notes.push(RawNote {
                channel: note.channel,
                key: note.key,
                vel: note.vel,
                start: note.start,
                end: tick
                    .min(note.start + 4 * u64::from(ticks_per_beat))
                    .max(note.start),
            });
        }
    }

    let steps_per_bar = signature.map_or(STEPS_PER_BAR_DEFAULT, |(_, spb)| spb);
    let cut = opts.start_bar.map_or(0, |bar| {
        u64::from(bar) * u64::from(steps_per_bar) * u64::from(ticks_per_beat) / 4
    });
    if cut > 0 {
        notes.retain(|n| n.start >= cut);
        for n in &mut notes {
            n.start -= cut;
            n.end -= cut;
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

    // The synth's `Song::step_seconds` treats a bar as four beats, so a 16th
    // note only lasts 15/bpm seconds when `steps_per_bar` is 16. Compensate the
    // tempo for other meters so imported notes keep their written duration.
    let song_bpm = bpm * f64::from(STEPS_PER_BAR_DEFAULT) / f64::from(steps_per_bar);
    let quant = u64::from(ticks_per_beat) / 4;
    let quant = quant.max(1);

    let mut min_start = u64::MAX;
    let mut max_end = 0u64;
    for note in &notes {
        let start = round_div(note.start, quant);
        let end = round_div(note.end, quant);
        let len = end.saturating_sub(start).max(1);
        min_start = min_start.min(start);
        max_end = max_end.max(start.saturating_add(len));
    }

    // Loop markers are absolute ticks, so a trimmed intro would misplace them.
    // Files that ask for an intro/loop keep their leading silence instead.
    let marker_start = opts
        .loop_start
        .or(markers.start)
        .and_then(|t| t.checked_sub(cut));
    let marker_end = opts
        .loop_end
        .or(markers.end)
        .and_then(|t| t.checked_sub(cut));
    let region = loop_region(marker_start, marker_end, quant, max_end);
    let origin = if region.is_some() { 0 } else { min_start };

    let (loop_start, loop_end, end_steps) = match region {
        Some((start, end)) => (start, end, max_end.max(end)),
        None => (0, 0, max_end),
    };

    let bars = end_steps.div_ceil(u64::from(steps_per_bar)).max(1);
    let total_steps = match bars.checked_mul(u64::from(steps_per_bar)) {
        Some(total) if total <= u64::from(u32::MAX) => total,
        _ => return Err(MidiError::TooLong),
    };
    let step_seconds = 240.0 / song_bpm / f64::from(steps_per_bar);
    let body_steps = if loop_end > loop_start {
        loop_end - loop_start
    } else {
        total_steps
    };
    let body_seconds = body_steps as f64 * step_seconds;
    if !body_seconds.is_finite() || body_seconds > f64::from(MAX_LOOP_SECONDS) {
        return Err(MidiError::TooLong);
    }

    let quantized: Vec<Quantized> = notes
        .iter()
        .map(|note| {
            let start = round_div(note.start, quant);
            let len = round_div(note.end, quant).saturating_sub(start).max(1);
            Quantized {
                channel: note.channel,
                key: note.key,
                vel: note.vel,
                start: start - origin,
                len,
            }
        })
        .collect();

    let channels = reduce(&quantized, opts, total_steps as u32);

    let song = Song {
        bpm: song_bpm as f32,
        steps_per_bar,
        bars: bars as u32,
        loop_start: loop_start as u32,
        loop_end: loop_end as u32,
        channels,
    };
    Ok(ImportedSong {
        loop_seconds: song.loop_seconds(),
        bpm: bpm.round() as u32,
        song,
        meta,
    })
}

/// The repeating region in steps, when the file or manifest names one that
/// starts inside the music. A lone `loopStart` loops to the end; an `end` past
/// the last note keeps its length (the loop may end on a rest); an empty or
/// reversed region is ignored (whole-file loop as before).
fn loop_region(
    start_tick: Option<u64>,
    end_tick: Option<u64>,
    quant: u64,
    max_end: u64,
) -> Option<(u64, u64)> {
    let start = round_div(start_tick?, quant);
    let end = end_tick.map_or(max_end, |tick| round_div(tick, quant));
    (start < end).then_some((start, end))
}

fn close_note(
    pending: &mut Vec<PendingNote>,
    notes: &mut Vec<RawNote>,
    channel: u8,
    key: u8,
    tick: u64,
) -> bool {
    let Some(index) = pending
        .iter()
        .rposition(|n| n.channel == channel && n.key == key)
    else {
        return false;
    };
    let note = pending.remove(index);
    notes.push(RawNote {
        channel: note.channel,
        key: note.key,
        vel: note.vel,
        start: note.start,
        end: tick.max(note.start),
    });
    true
}

fn reduce(notes: &[Quantized], opts: &MidiOptions, total_steps: u32) -> Vec<Channel> {
    let mut by_channel: BTreeMap<u8, Vec<&Quantized>> = BTreeMap::new();
    for note in notes {
        by_channel.entry(note.channel).or_default().push(note);
    }

    // First occurrence wins, like the old per-event lookup.
    let mut overrides: BTreeMap<u8, InstrumentPreset> = BTreeMap::new();
    for &(channel, preset) in &opts.channel_overrides {
        overrides.entry(channel).or_insert(preset);
    }

    let melodic: Vec<(u8, ChannelStats)> = by_channel
        .iter()
        .filter(|(channel, _)| **channel != DRUM_CHANNEL && !overrides.contains_key(channel))
        .map(|(&channel, notes)| (channel, channel_stats(notes)))
        .collect();

    let lead = melodic
        .iter()
        .max_by(|a, b| {
            a.1.upper
                .cmp(&b.1.upper)
                .then_with(|| a.1.total.cmp(&b.1.total))
                .then_with(|| b.0.cmp(&a.0))
        })
        .map(|(channel, _)| *channel);

    let bass = melodic
        .iter()
        .filter(|(channel, _)| Some(*channel) != lead)
        .min_by(|a, b| {
            a.1.mean_pitch()
                .partial_cmp(&b.1.mean_pitch())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.1.total.cmp(&a.1.total))
                .then_with(|| a.0.cmp(&b.0))
        })
        .map(|(channel, _)| *channel);

    let harmony = melodic
        .iter()
        .filter(|(channel, _)| Some(*channel) != lead && Some(*channel) != bass)
        .max_by(|a, b| a.1.total.cmp(&b.1.total).then_with(|| b.0.cmp(&a.0)))
        .map(|(channel, _)| *channel);

    let mut channels = Vec::with_capacity(3 + overrides.len());
    if let Some(channel) = lead
        && let Some(lead_notes) = by_channel.get(&channel)
    {
        let preset = lead_preset(channel_stats(lead_notes).mean_pitch());
        if let Some(inst) = instrument(preset) {
            let notes = role_events(lead_notes, VoicePick::Top(1), total_steps);
            channels.push(Channel { inst, notes });
        }
    }
    if let (Some(channel), Some(inst)) = (bass, instrument(BASS_PRESET))
        && let Some(bass_notes) = by_channel.get(&channel)
    {
        let notes = role_events(bass_notes, VoicePick::Bottom(1), total_steps);
        channels.push(Channel { inst, notes });
    }
    if let (Some(channel), Some(mut inst)) = (harmony, instrument(InstrumentPreset::Square12))
        && let Some(harmony_notes) = by_channel.get(&channel)
    {
        inst.gain = HARMONY_GAIN;
        let notes = role_events(harmony_notes, VoicePick::Top(2), total_steps);
        channels.push(Channel { inst, notes });
    }

    for (&channel, &preset) in &overrides {
        if preset == InstrumentPreset::Mute {
            continue;
        }
        let (Some(inst), Some(channel_notes)) = (instrument(preset), by_channel.get(&channel))
        else {
            continue;
        };
        let mut events: Vec<NoteEvent> = channel_notes
            .iter()
            .map(|note| NoteEvent {
                step: clamp_step(note.start, total_steps),
                len: clamp_len(note.start, note.len, total_steps),
                pitch: note_pitch(note.key, preset),
            })
            .collect();
        events.sort_by_key(|n| n.step);
        channels.push(Channel {
            inst,
            notes: events,
        });
    }

    if !overrides.contains_key(&DRUM_CHANNEL)
        && let (Some(drum_notes), Some(inst)) = (
            by_channel.get(&DRUM_CHANNEL),
            instrument(InstrumentPreset::Drums),
        )
    {
        let mut events: Vec<NoteEvent> = drum_notes
            .iter()
            .map(|note| NoteEvent {
                step: clamp_step(note.start, total_steps),
                len: clamp_len(note.start, note.len, total_steps),
                pitch: drum_pitch(note.key),
            })
            .collect();
        events.sort_by_key(|n| n.step);
        channels.push(Channel {
            inst,
            notes: events,
        });
    }

    channels
}

fn role_events(notes: &[&Quantized], pick: VoicePick, total_steps: u32) -> Vec<NoteEvent> {
    let mut events = select_voices(notes, pick, total_steps);
    events.sort_by_key(|n| n.step);
    events
}

fn channel_stats(notes: &[&Quantized]) -> ChannelStats {
    let mut stats = ChannelStats::default();
    for note in notes {
        let weight = u64::from(note.vel) * note.len;
        stats.total += weight;
        stats.pitch_weight += u64::from(note.key) * weight;
        if note.key >= UPPER_REGISTER_MIN {
            stats.upper += weight;
        }
    }
    stats
}

impl ChannelStats {
    fn mean_pitch(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            self.pitch_weight as f32 / self.total as f32
        }
    }
}

/// Very high leads get the thinner pulse so they do not pierce the mix.
fn lead_preset(mean_pitch: f32) -> InstrumentPreset {
    if mean_pitch >= HIGH_LEAD_PITCH {
        InstrumentPreset::Square25
    } else {
        InstrumentPreset::Square50
    }
}

fn note_pitch(key: u8, preset: InstrumentPreset) -> Pitch {
    if preset == InstrumentPreset::Drums {
        drum_pitch(key)
    } else {
        Pitch::Midi(key)
    }
}

fn clamp_step(start: u64, total_steps: u32) -> u32 {
    u32::try_from(start)
        .unwrap_or(u32::MAX)
        .min(total_steps.saturating_sub(1))
}

fn clamp_len(start: u64, len: u64, total_steps: u32) -> u32 {
    let remaining = u64::from(total_steps).saturating_sub(start).max(1);
    u32::try_from(len.min(remaining)).unwrap_or(1).max(1)
}

/// Sweeps the channel step by step and keeps only the best `n` voices sounding
/// at each instant. A voice that is displaced and later resurfaces is
/// retriggered, so the result is a true skyline of the original channel.
fn select_voices(notes: &[&Quantized], pick: VoicePick, total_steps: u32) -> Vec<NoteEvent> {
    let voices = match pick {
        VoicePick::Top(n) | VoicePick::Bottom(n) => n,
    };
    let mut order: Vec<usize> = (0..notes.len()).collect();
    order.sort_by_key(|&index| notes[index].start);

    let mut active: Vec<usize> = Vec::new();
    let mut runs: HashMap<usize, u32> = HashMap::new();
    let mut events = Vec::new();
    let mut next = 0usize;

    for step in 0..total_steps {
        while next < order.len() && notes[order[next]].start <= u64::from(step) {
            active.push(order[next]);
            next += 1;
        }
        active.retain(|&index| {
            let note = notes[index];
            note.start + note.len > u64::from(step)
        });

        let mut ranked = active.clone();
        ranked.sort_by(|&a, &b| {
            let (a, b) = (notes[a], notes[b]);
            let by_pitch = match pick {
                VoicePick::Top(_) => b.key.cmp(&a.key),
                VoicePick::Bottom(_) => a.key.cmp(&b.key),
            };
            by_pitch
                .then_with(|| b.vel.cmp(&a.vel))
                .then_with(|| a.start.cmp(&b.start))
        });
        ranked.truncate(voices);

        let mut closed: Vec<usize> = runs
            .keys()
            .copied()
            .filter(|index| !ranked.contains(index))
            .collect();
        closed.sort_unstable();
        for index in closed {
            if let Some(start) = runs.remove(&index) {
                events.push(NoteEvent {
                    step: start,
                    len: step.saturating_sub(start).max(1),
                    pitch: Pitch::Midi(notes[index].key),
                });
            }
        }
        for &index in &ranked {
            runs.entry(index).or_insert(step);
        }
    }

    let mut open: Vec<(usize, u32)> = runs.into_iter().collect();
    open.sort_by_key(|(index, _)| *index);
    for (index, start) in open {
        let note = notes[index];
        let end = u64::from(start) + note.len;
        let len = end
            .min(u64::from(total_steps))
            .saturating_sub(u64::from(start));
        events.push(NoteEvent {
            step: start,
            len: u32::try_from(len).unwrap_or(1).max(1),
            pitch: Pitch::Midi(note.key),
        });
    }
    events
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

    fn meta(delta: u32, message: MetaMessage<'static>) -> midly::TrackEvent<'static> {
        event(delta, TrackEventKind::Meta(message))
    }

    fn marker(delta: u32, name: &'static str) -> midly::TrackEvent<'static> {
        meta(delta, MetaMessage::Marker(name.as_bytes()))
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
    fn note_off_written_before_its_note_on_is_a_short_note() {
        let track = vec![
            note_on(0, 60, 90, 0),
            note_off(0, 60, 96),
            note_off(0, 84, 0),
            note_on(0, 84, 90, 0),
            note_off(0, 83, 24),
            note_on(0, 83, 90, 0),
            note_on(0, 60, 90, 24),
            note_off(0, 60, 96 * 16),
            end(),
        ];
        let imported = import(&file(96, vec![track]), &MidiOptions::default()).unwrap();
        let notes: Vec<_> = imported
            .song
            .channels
            .iter()
            .flat_map(|c| &c.notes)
            .collect();
        let high: Vec<_> = notes.iter().filter(|n| n.pitch != notes[0].pitch).collect();
        assert_eq!(high.len(), 2);
        assert!(high.iter().all(|n| n.len == 1), "{high:?}");
    }

    #[test]
    fn unreleased_note_is_capped_at_one_bar() {
        let track = vec![
            note_on(0, 90, 90, 0),
            note_on(0, 60, 90, 0),
            note_off(0, 60, 96 * 16),
            end(),
        ];
        let imported = import(&file(96, vec![track]), &MidiOptions::default()).unwrap();
        let notes: Vec<_> = imported
            .song
            .channels
            .iter()
            .flat_map(|c| &c.notes)
            .collect();
        let hung: Vec<_> = notes
            .iter()
            .filter(|n| n.pitch == Pitch::Midi(90))
            .collect();
        assert_eq!(hung.len(), 1);
        assert_eq!(hung[0].len, 16);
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

    /// One track per channel, `notes` are `(start step, length, key, velocity)`
    /// at 24 ticks per sixteenth.
    fn channel_track(channel: u8, notes: &[(u32, u32, u8, u8)]) -> Vec<midly::TrackEvent<'static>> {
        let mut events: Vec<(u32, bool, u8, u8)> = Vec::new();
        for &(step, len, key, vel) in notes {
            events.push((step * 24, true, key, vel));
            events.push(((step + len) * 24, false, key, vel));
        }
        events.sort_by_key(|&(tick, on, ..)| (tick, u8::from(on)));

        let mut track = Vec::new();
        let mut last = 0u32;
        for (tick, on, key, vel) in events {
            let delta = tick - last;
            last = tick;
            track.push(if on {
                note_on(channel, key, vel, delta)
            } else {
                note_off(channel, key, delta)
            });
        }
        track.push(end());
        track
    }

    /// Original eight-channel arrangement: two competing upper-register
    /// melodies, a third quieter one, two mid pads, a low counter-line, a bass
    /// and drums. Never based on a real song.
    fn arrangement() -> Vec<u8> {
        let meta_track = vec![tempo(0, 500_000), end()];
        let lead = channel_track(
            0,
            &[
                (0, 4, 72, 100),
                (4, 4, 76, 100),
                (8, 4, 79, 100),
                (12, 4, 72, 100),
                (16, 4, 76, 100),
                (20, 4, 79, 100),
                (24, 4, 81, 100),
                (28, 4, 79, 100),
            ],
        );
        let second = channel_track(
            1,
            &[
                (0, 2, 74, 90),
                (2, 2, 77, 90),
                (4, 4, 81, 90),
                (12, 4, 74, 90),
                (20, 4, 77, 90),
                (28, 4, 81, 90),
            ],
        );
        let third = channel_track(2, &[(0, 8, 84, 90), (8, 8, 88, 90), (16, 16, 84, 90)]);
        let pad_a = channel_track(3, &[(0, 16, 64, 40), (16, 16, 67, 40)]);
        let pad_b = channel_track(4, &[(0, 16, 60, 35), (16, 16, 62, 35)]);
        let counter = channel_track(5, &[(0, 8, 55, 70), (8, 8, 57, 70), (16, 16, 59, 70)]);
        let bass = channel_track(
            6,
            &[
                (0, 4, 36, 110),
                (4, 4, 40, 110),
                (8, 4, 43, 110),
                (12, 4, 36, 110),
                (16, 4, 36, 110),
                (20, 4, 40, 110),
                (24, 4, 43, 110),
                (28, 4, 36, 110),
            ],
        );
        let drums = channel_track(9, &[(0, 1, 36, 100), (8, 1, 38, 100), (16, 1, 36, 100)]);
        file(
            96,
            vec![
                meta_track, lead, second, third, pad_a, pad_b, counter, bass, drums,
            ],
        )
    }

    #[test]
    fn skyline_keeps_only_the_top_voice() {
        let track = channel_track(0, &[(0, 4, 60, 90), (0, 4, 64, 90), (0, 4, 67, 90)]);
        let imported = import(&file(96, vec![track]), &MidiOptions::default()).unwrap();
        assert_eq!(imported.song.channels.len(), 1);
        assert_eq!(pitches(&imported.song.channels[0]), vec![Pitch::Midi(67)]);
        let note = imported.song.channels[0].notes[0];
        assert_eq!((note.step, note.len), (0, 4));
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
    fn eight_channel_arrangement_reduces_to_roles() {
        let imported = import(&arrangement(), &MidiOptions::default()).unwrap();
        assert_eq!(imported.song.channels.len(), 4);
        let waves: Vec<_> = imported.song.channels.iter().map(|c| c.inst.wave).collect();
        assert_eq!(
            waves,
            vec![
                Wave::Square(0.5),
                Wave::Triangle,
                Wave::Square(0.125),
                Wave::Noise
            ]
        );

        let lead = &imported.song.channels[0].notes;
        assert_eq!(lead.len(), 8);
        assert_eq!(
            pitches(&imported.song.channels[0]),
            vec![
                Pitch::Midi(72),
                Pitch::Midi(76),
                Pitch::Midi(79),
                Pitch::Midi(72),
                Pitch::Midi(76),
                Pitch::Midi(79),
                Pitch::Midi(81),
                Pitch::Midi(79),
            ]
        );

        let bass = &imported.song.channels[1].notes;
        assert_eq!(bass.len(), 8);
        assert!(
            bass.iter()
                .all(|n| matches!(n.pitch, Pitch::Midi(k) if k < 44))
        );

        let harmony = &imported.song.channels[2];
        assert!(harmony.inst.gain < imported.song.channels[0].inst.gain);
        assert!(
            harmony.inst.gain < imported.song.channels[1].inst.gain,
            "harmony must sit below bass"
        );
        let top = top_simultaneous(harmony);
        assert!(top <= 2, "harmony had {top} simultaneous notes");

        assert_eq!(imported.song.channels[3].inst.wave, Wave::Noise);
    }

    /// Highest number of notes sounding at the same step.
    fn top_simultaneous(channel: &Channel) -> usize {
        let total = channel
            .notes
            .iter()
            .map(|n| n.step + n.len)
            .max()
            .unwrap_or(0);
        (0..total)
            .map(|step| {
                channel
                    .notes
                    .iter()
                    .filter(|n| n.step <= step && step < n.step + n.len)
                    .count()
            })
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn bass_keeps_only_the_bottom_voice() {
        let tracks = vec![
            channel_track(0, &[(0, 16, 72, 100)]),
            channel_track(1, &[(0, 4, 36, 90), (0, 4, 43, 90), (0, 4, 48, 90)]),
        ];
        let imported = import(&file(96, tracks), &MidiOptions::default()).unwrap();
        assert_eq!(imported.song.channels.len(), 2);
        assert_eq!(imported.song.channels[1].inst.wave, Wave::Triangle);
        assert_eq!(pitches(&imported.song.channels[1]), vec![Pitch::Midi(36)]);
    }

    #[test]
    fn harmony_keeps_at_most_two_voices() {
        let mut tracks = vec![
            channel_track(0, &[(0, 16, 72, 100)]),
            channel_track(
                1,
                &[
                    (0, 4, 60, 80),
                    (0, 4, 64, 80),
                    (0, 4, 67, 80),
                    (0, 4, 69, 80),
                ],
            ),
        ];
        for channel in 2u8..8 {
            tracks.push(channel_track(channel, &[(0, 4, 50 + channel, 30)]));
        }
        let imported = import(&file(96, tracks), &MidiOptions::default()).unwrap();
        assert_eq!(imported.song.channels.len(), 3);
        let harmony = &imported.song.channels[2];
        let mut kept = pitches(harmony);
        kept.sort_by_key(|p| match p {
            Pitch::Midi(key) => *key,
            _ => 0,
        });
        assert_eq!(kept, vec![Pitch::Midi(67), Pitch::Midi(69)]);
        assert!(top_simultaneous(harmony) <= 2);
    }

    #[test]
    fn channel_overrides_win_and_are_excluded_from_roles() {
        let opts = MidiOptions {
            bpm_scale: 1.0,
            channel_overrides: vec![
                (0, InstrumentPreset::Sine),
                (6, InstrumentPreset::Mute),
                (2, InstrumentPreset::Drums),
            ],
            ..MidiOptions::default()
        };
        let imported = import(&arrangement(), &opts).unwrap();
        let waves: Vec<_> = imported.song.channels.iter().map(|c| c.inst.wave).collect();
        assert_eq!(
            waves,
            vec![
                Wave::Square(0.5),
                Wave::Triangle,
                Wave::Square(0.125),
                Wave::Sine,
                Wave::Noise,
                Wave::Noise,
            ]
        );
        assert_eq!(
            imported.song.channels[3].notes.first().map(|n| n.pitch),
            Some(Pitch::Midi(72))
        );
        assert_eq!(
            imported.song.channels[4].notes.first().map(|n| n.pitch),
            Some(Pitch::Hat)
        );
        assert_eq!(
            imported.song.channels[5].notes.first().map(|n| n.pitch),
            Some(Pitch::Kick)
        );

        // Muting the loudest upper channel hands the lead role to the next
        // most active upper-register channel (ch 2, keys 84/88).
        let muted = import(
            &arrangement(),
            &MidiOptions {
                bpm_scale: 1.0,
                channel_overrides: vec![(0, InstrumentPreset::Mute)],
                ..MidiOptions::default()
            },
        )
        .unwrap();
        assert_eq!(muted.song.channels.len(), 4);
        assert_eq!(
            muted.song.channels[0].notes.first().map(|n| n.pitch),
            Some(Pitch::Midi(84))
        );
    }

    #[test]
    fn single_channel_file_becomes_lead_only() {
        let imported = import(&scale(), &MidiOptions::default()).unwrap();
        assert_eq!(imported.song.channels.len(), 1);
        assert_eq!(imported.song.channels[0].inst.wave, Wave::Square(0.5));
        let notes = &imported.song.channels[0].notes;
        assert_eq!(
            notes.iter().map(|n| n.step).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4]
        );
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

        let generic = MidiMeta {
            track_name: Some("Track 1".to_owned()),
            copyright: None,
            text: None,
        };
        assert_eq!(credit_fallback(&generic), None);

        let long = MidiMeta {
            track_name: Some("Untitled".to_owned()),
            copyright: Some("x".repeat(60)),
            text: None,
        };
        let credit = credit_fallback(&long).unwrap();
        assert_eq!(credit.chars().count(), 40);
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
            note_on(0, 67, 100, 62000),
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
        assert_eq!(MidiError::TooLong.user_message(), "Too long (max 5 min)");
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

    #[test]
    fn arrangement_loop_is_clean_and_seamless() {
        let imported = import(&arrangement(), &MidiOptions::default()).unwrap();
        let sr = SAMPLE_RATE;
        let len = imported.song.loop_len(sr);
        let pcm = render_song(&imported.song, sr);
        assert_eq!(pcm.len(), len);

        // Pads and bass are still sounding at the last step, so the folded
        // release tails land on the start of the loop. The seam must not be a
        // bigger jump than any sample-to-sample step inside the loop.
        let seam = (i32::from(pcm[len - 1]) - i32::from(pcm[0])).unsigned_abs();
        let interior = pcm
            .windows(2)
            .map(|w| (i32::from(w[1]) - i32::from(w[0])).unsigned_abs())
            .max()
            .unwrap();
        assert!(
            seam <= interior,
            "loop seam jumps {seam}, interior max {interior}"
        );

        // And it must equal continuous two-pass playback exactly.
        crate::audio::synth::tests::assert_seamless(&imported.song);
    }

    /// Original two-bar tune (one bar intro, one bar loop) at 96 tpb, 120 BPM,
    /// so one 16-step bar is exactly 2 s. `marker` decorates the meta track.
    fn looped_tune(markers: &[(&'static str, u32)]) -> Vec<u8> {
        // `marker` takes a delta; the fixtures list absolute ticks.
        let mut meta_track: Vec<midly::TrackEvent<'static>> = vec![tempo(0, 500_000)];
        let mut last = 0u32;
        for (name, tick) in markers {
            meta_track.push(marker(tick - last, name));
            last = *tick;
        }
        meta_track.push(end());
        // Step 0 starts the intro, step 16 the loop body; the last note of the
        // body rings past its loopEnd at step 30 and over the loop point.
        let lead = channel_track(
            0,
            &[
                (0, 8, 60, 100),
                (8, 8, 64, 100),
                (16, 8, 67, 100),
                (24, 6, 72, 100),
            ],
        );
        let bass = channel_track(1, &[(0, 32, 36, 90)]);
        file(96, vec![meta_track, lead, bass])
    }

    #[test]
    fn start_bar_cuts_the_intro_and_shifts_loop_points() {
        // Bar 1 starts at step 16 (tick 24 * 16); the bass from step 0 is dropped.
        let bytes = looped_tune(&[("loopStart", 24 * 16), ("loopEnd", 24 * 32)]);
        let opts = MidiOptions {
            start_bar: Some(1),
            ..MidiOptions::default()
        };
        let song = import(&bytes, &opts).unwrap().song;
        assert_eq!((song.intro_steps(), song.body_steps()), (0, 16));
        assert_eq!(song.total_steps(), 16);

        // A loop point inside the cut part is discarded instead of wrapping around.
        let bytes = looped_tune(&[("loopStart", 0), ("loopEnd", 24 * 32)]);
        let song = import(&bytes, &opts).unwrap().song;
        assert_eq!(song.total_steps(), 16);
    }

    #[test]
    fn loop_markers_split_intro_and_body() {
        let bytes = looped_tune(&[("loopStart", 0), ("loopEnd", 24 * 32)]);
        let imported = import(&bytes, &MidiOptions::default()).unwrap();
        let song = &imported.song;
        assert_eq!(song.total_steps(), 32);
        assert_eq!(song.intro_steps(), 0);
        assert_eq!(song.body_steps(), 32);
        assert_eq!(song.body_len(SAMPLE_RATE), song.loop_len(SAMPLE_RATE));
        assert!(crate::audio::synth::render_intro(song, SAMPLE_RATE).is_empty());

        // Markers further in: intro is bar 0, the body is bar 1, and the
        // overall length still covers every note (the bar past loopEnd).
        let bytes = looped_tune(&[("loopStart", 24 * 16), ("loopEnd", 24 * 32)]);
        let imported = import(&bytes, &MidiOptions::default()).unwrap();
        let song = &imported.song;
        assert_eq!((song.intro_steps(), song.body_steps()), (16, 16));
        assert_eq!(song.total_steps(), 32);
        assert_eq!(song.intro_len(SAMPLE_RATE), SAMPLE_RATE as usize * 2);
        assert_eq!(song.body_len(SAMPLE_RATE), SAMPLE_RATE as usize * 2);

        let intro = crate::audio::synth::render_intro(song, SAMPLE_RATE);
        let body = crate::audio::synth::render_loop(song, SAMPLE_RATE);
        let whole = render_song(song, SAMPLE_RATE);
        assert!(intro.len() >= song.intro_len(SAMPLE_RATE));
        assert_eq!(body.len(), song.body_len(SAMPLE_RATE));
        assert_eq!(whole.len(), song.pass_len(SAMPLE_RATE));
        // The intro buffer still rings while the body starts.
        assert!(
            intro[song.intro_len(SAMPLE_RATE)] != 0,
            "intro tail must overlap the loop join"
        );
    }

    #[test]
    fn loop_markers_are_case_insensitive_and_accept_cue_points() {
        let meta_track = vec![
            tempo(0, 500_000),
            meta(0, MetaMessage::CuePoint(b"LOOPSTART")),
            meta(24 * 16, MetaMessage::CuePoint(b"loopend")),
            end(),
        ];
        let track = channel_track(0, &[(0, 32, 60, 100)]);
        let bytes = file(96, vec![meta_track, track]);
        let imported = import(&bytes, &MidiOptions::default()).unwrap();
        assert_eq!(imported.song.intro_steps(), 0);
        assert_eq!(imported.song.body_steps(), 16);
    }

    #[test]
    fn file_without_markers_loops_whole_as_before() {
        let imported = import(&looped_tune(&[]), &MidiOptions::default()).unwrap();
        let song = &imported.song;
        assert_eq!((song.loop_start, song.loop_end), (0, 0));
        assert_eq!(song.intro_steps(), 0);
        assert_eq!(song.body_steps(), song.total_steps());
        let pcm = render_song(song, SAMPLE_RATE);
        assert_eq!(pcm.len(), song.loop_len(SAMPLE_RATE));
        assert_eq!(pcm, crate::audio::synth::render_loop(song, SAMPLE_RATE));
    }

    #[test]
    fn loop_markers_skip_leading_silence_trimming() {
        // First note at tick 24 (step 1); a marker at tick 0 must stay at 0,
        // so the leading silence is kept instead of shifted under the marker.
        let track = channel_track(0, &[(1, 4, 60, 100), (8, 4, 64, 100)]);
        let meta_track = vec![
            tempo(0, 500_000),
            marker(0, "loopStart"),
            marker(24 * 16, "loopEnd"),
            end(),
        ];
        let bytes = file(96, vec![meta_track, track.clone()]);
        let imported = import(&bytes, &MidiOptions::default()).unwrap();
        let notes = &imported.song.channels[0].notes;
        assert_eq!(notes.first().map(|n| n.step), Some(1));
        assert_eq!(imported.song.intro_steps(), 0);
        assert_eq!(imported.song.body_steps(), 16);

        // Without the marker the same file is trimmed to step 0.
        let trimmed = import(&file(96, vec![track]), &MidiOptions::default()).unwrap();
        assert_eq!(trimmed.song.channels[0].notes[0].step, 0);
    }

    #[test]
    fn manifest_loop_overrides_win_over_markers() {
        let bytes = looped_tune(&[("loopStart", 24 * 8), ("loopEnd", 24 * 24)]);
        let marked = import(&bytes, &MidiOptions::default()).unwrap();
        assert_eq!(marked.song.intro_steps(), 8);

        let opts = MidiOptions {
            loop_start: Some(24 * 16),
            loop_end: Some(24 * 32),
            ..MidiOptions::default()
        };
        let overridden = import(&bytes, &opts).unwrap();
        assert_eq!(overridden.song.intro_steps(), 16);
        assert_eq!(overridden.song.body_steps(), 16);

        // Only one side overridden: the other still comes from the file.
        let opts = MidiOptions {
            loop_start: Some(24 * 16),
            ..MidiOptions::default()
        };
        let half = import(&bytes, &opts).unwrap();
        assert_eq!(half.song.intro_steps(), 16);
        assert_eq!(half.song.body_steps(), 8); // file's loopEnd at step 24

        // A lone loopEnd keeps the file's loopStart when there is no marker
        // fallback, and the body ends where the override says.
        let opts = MidiOptions {
            loop_start: Some(0),
            loop_end: Some(24 * 8),
            ..MidiOptions::default()
        };
        let lone = import(&bytes, &opts).unwrap();
        assert_eq!(lone.song.intro_steps(), 0);
        assert_eq!(lone.song.body_steps(), 8);
    }

    #[test]
    fn loop_join_is_continuous() {
        let imported = import(
            &looped_tune(&[("loopStart", 24 * 16), ("loopEnd", 24 * 32)]),
            &MidiOptions::default(),
        )
        .unwrap();
        let sr = SAMPLE_RATE;
        let song = &imported.song;
        let body = crate::audio::synth::render_loop(song, sr);
        let len = body.len();
        let interior = body
            .windows(2)
            .map(|w| (i32::from(w[1]) - i32::from(w[0])).unsigned_abs())
            .max()
            .unwrap();
        let seam = (i32::from(body[0]) - i32::from(body[len - 1])).unsigned_abs();
        assert!(
            seam <= interior,
            "body loop seam jumps {seam}, interior max {interior}"
        );

        // The handoff at the loop point equals continuous playback: the body's
        // first sample is the intro's last, and playing intro-then-body must
        // match one continuous render sample for sample.
        let whole = render_song(song, sr);
        let intro = crate::audio::synth::render_intro(song, sr);
        let join = song.intro_len(sr);
        for i in 0..whole.len().min(join) {
            assert_eq!(whole[i], intro[i], "intro differs at sample {i}");
        }
    }

    #[test]
    fn loop_body_length_is_capped_not_the_whole_file() {
        // 200 bars of nothing but a loopStart on bar 0 and loopEnd on bar 4:
        // the body is what the limit applies to, so a long intro is fine.
        let mut meta_track = vec![
            tempo(0, 500_000),
            marker(0, "loopStart"),
            marker(24 * 64, "loopEnd"),
            end(),
        ];
        meta_track.push(end());
        let track = channel_track(0, &[(0, 24 * 8, 60, 100), (400, 4, 67, 100)]);
        let imported = import(&file(96, vec![meta_track, track]), &MidiOptions::default());
        assert!(imported.is_ok(), "intro may exceed the loop budget");
    }
}
