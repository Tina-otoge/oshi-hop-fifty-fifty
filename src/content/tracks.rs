//! BGM track registry: bundled `assets/bgm/` sources (embedded by `build.rs`:
//! MIDI files as-is, recorded webm/mp3/opus/ogg transcoded to Vorbis) plus
//! runtime `<data dir>/midi/*.mid`, each with an optional same-stem `.ini`
//! sidecar that can retitle/credit a track. Bundled files only ever add new
//! tracks; they never replace a built-in BGM slot.
//!
//! [`build`] is pure (no globals, no I/O beyond decoding embedded bytes) so it
//! is fully unit-testable; [`install`] stores the result in a [`OnceLock`] once
//! at startup, before the save is loaded, and the query functions below read it.

use std::collections::HashSet;
use std::sync::OnceLock;

use crate::audio::midi::{self, InstrumentPreset, MidiOptions};
use crate::audio::recorded::{self, Recorded};
use crate::audio::synth::Song;
use crate::content::ini::Ini;
use crate::content::{self, BgmDef, ItemDef, ItemKind, Source};
use crate::render::icons::TrackIcon;

mod bundled {
    include!(concat!(env!("OUT_DIR"), "/bundled_bgm.rs"));

    use super::BgmKind;

    /// One embedded source: the original file name (used for titles and
    /// sorting), how to decode its `bytes`, and its optional `.ini` sidecar.
    pub struct BundledBgm {
        pub file: &'static str,
        pub kind: BgmKind,
        pub bytes: &'static [u8],
        pub ini: Option<&'static str>,
    }
}

/// Credit shown for the seven built-in BGMs (DESIGN §14.1).
pub const BUILTIN_CREDIT: &str = "OSHI HOP Studio";
/// Credit used when neither the `.ini` sidecar nor the MIDI meta names one.
pub const UNKNOWN_ARRANGER: &str = "Unknown arranger";
/// Custom files accepted for one session (PLAN limits override DESIGN §14.6).
pub const MAX_CUSTOM_FILES: usize = 32;
/// Total rendered BGM audio budget in seconds (bundled + custom). Recorded
/// tracks count their whole decoded length.
pub const MAX_TOTAL_SECONDS: f32 = 40.0 * 60.0;
/// Message for files past [`MAX_CUSTOM_FILES`]; not a `MidiError` case.
const TOO_MANY_FILES: &str = "Too many MIDI files (max 32)";

/// How a bundled source is decoded, mirroring what `build.rs` embedded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BgmKind {
    /// A `.mid` file, imported by [`crate::audio::midi`].
    Midi,
    /// A recorded source ffmpeg transcoded to Ogg Vorbis (mono 44.1 kHz).
    Recorded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackOrigin {
    BuiltIn,
    Bundled,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenMidi {
    pub file_name: String,
    pub message: &'static str,
}

/// A custom `.mid` read from [`crate::save::midi_dir`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CustomFile {
    /// File name including the `.mid` extension (used for title fallbacks).
    pub file_name: String,
    pub bytes: Vec<u8>,
    /// Same-stem `.ini` sidecar values, when they parsed.
    pub title: Option<String>,
    /// Shown as the Jukebox deck sub-line (the `mood` slot).
    pub description: Option<String>,
    pub credit: Option<String>,
    pub icon: TrackIcon,
}

pub struct RegisteredTrack {
    pub def: &'static BgmDef,
    pub item: &'static ItemDef,
    pub origin: TrackOrigin,
    /// Dev/online metadata only (arranger attribution for the owner's track
    /// list). Never render this in-game: UI code only ever sees [`BgmDef`],
    /// which has no credit field.
    pub credit: &'static str,
    pub icon: TrackIcon,
    /// Synth-rendered audio. A recorded track has no song; its PCM lives in
    /// `recorded`.
    pub song: Option<&'static Song>,
    /// Decoded recorded audio, when this track came from a recorded source.
    pub recorded: Option<&'static Recorded>,
    /// Lowercased file name; both lists are listed in this order.
    sort_name: String,
}

#[derive(Default)]
pub struct Registry {
    /// Sorted by file name.
    bundled: Vec<RegisteredTrack>,
    /// Sorted by filename, so custom tracks keep the alphabetical order.
    custom: Vec<RegisteredTrack>,
    broken: Vec<BrokenMidi>,
}

impl Registry {
    fn tracks(&self) -> impl Iterator<Item = &RegisteredTrack> {
        self.bundled.iter().chain(self.custom.iter())
    }

    pub fn track(&self, id: &str) -> Option<&RegisteredTrack> {
        self.tracks().find(|t| t.def.id == id)
    }

    pub fn item(&self, id: &str) -> Option<&'static ItemDef> {
        self.tracks().find(|t| t.item.id == id).map(|t| t.item)
    }

    pub fn bgm(&self, id: &str) -> Option<&'static BgmDef> {
        self.tracks().find(|t| t.def.id == id).map(|t| t.def)
    }

    /// Registry synth audio only; built-in synth songs are not here.
    pub fn song(&self, id: &str) -> Option<&'static Song> {
        self.tracks().find(|t| t.def.id == id).and_then(|t| t.song)
    }

    /// Registry recorded audio, decoded to synth-shaped PCM.
    pub fn recorded(&self, id: &str) -> Option<&'static Recorded> {
        self.tracks()
            .find(|t| t.def.id == id)
            .and_then(|t| t.recorded)
    }

    /// Dev/online metadata only; must never be shown in-game.
    pub fn credit(&self, id: &str) -> Option<&'static str> {
        self.tracks().find(|t| t.def.id == id).map(|t| t.credit)
    }

    pub fn origin(&self, id: &str) -> Option<TrackOrigin> {
        self.track(id).map(|t| t.origin)
    }

    /// Bundled or custom tracks, each list sorted by file name.
    pub fn tracks_of_origin(&self, origin: TrackOrigin) -> &[RegisteredTrack] {
        match origin {
            TrackOrigin::Bundled => &self.bundled,
            TrackOrigin::Custom => &self.custom,
            TrackOrigin::BuiltIn => &[],
        }
    }

    /// Built-in BGMs in table order, then bundled, then custom.
    pub fn all_bgms(&self) -> Vec<&'static BgmDef> {
        let mut out: Vec<&'static BgmDef> = content::BGMS.iter().collect();
        out.extend(self.tracks().map(|t| t.def));
        out
    }

    pub fn achievement_ids(&self, achievement: &str) -> Vec<&'static str> {
        self.tracks()
            .filter(|t| matches!(t.item.source, Source::Achievement(a) if a == achievement))
            .map(|t| t.item.id)
            .collect()
    }

    pub fn items_of_kind(&self, kind: ItemKind) -> Vec<&'static ItemDef> {
        self.tracks()
            .map(|t| t.item)
            .filter(|i| i.kind == kind)
            .collect()
    }

    pub fn gacha_items(&self) -> Vec<&'static ItemDef> {
        self.tracks()
            .map(|t| t.item)
            .filter(|i| i.source == Source::Gacha)
            .collect()
    }

    pub fn broken(&self) -> &[BrokenMidi] {
        &self.broken
    }

    /// Push a synthetic bundled track so other modules can test registry-driven
    /// grants without the global `OnceLock`.
    #[cfg(test)]
    pub(crate) fn push_test_bundled(&mut self, id: &'static str, source: Source) -> &'static str {
        let def = leak_bgm(id, id, "", 120);
        let item = leak_item(id, id, source);
        let song = Box::leak(Box::new(crate::audio::synth::Song {
            bpm: 120.0,
            steps_per_bar: 16,
            bars: 1,
            loop_start: 0,
            loop_end: 0,
            channels: Vec::new(),
        }));
        self.bundled.push(RegisteredTrack {
            def,
            item,
            origin: TrackOrigin::Bundled,
            credit: BUILTIN_CREDIT,
            icon: TrackIcon::MusicNote,
            song: Some(song),
            recorded: None,
            sort_name: id.to_owned(),
        });
        id
    }
}

/// One `<stem>.ini` sidecar, all keys optional. `None` values mean the key was
/// absent (fallbacks apply), not that it was empty.
#[derive(Debug, Default, Clone)]
struct Sidecar {
    title: Option<String>,
    description: Option<String>,
    credit: Option<String>,
    icon: Option<TrackIcon>,
    unlock: Option<String>,
    bpm_scale: Option<f32>,
    channels: Vec<(u8, InstrumentPreset)>,
    /// Loop points are MIDI ticks on synth tracks and seconds on recorded
    /// tracks, so they stay raw until the track kind interprets them.
    loop_start: Option<String>,
    loop_end: Option<String>,
    start_bar: Option<u32>,
    /// Audio-only gain (`0..=2`); ignored by MIDI tracks.
    volume: Option<f32>,
}

/// Parse the sidecar of `file` (used for warnings). Unknown keys and unreadable
/// values warn and are ignored; the track still loads.
fn parse_sidecar(raw: Option<&str>, file: &str) -> Sidecar {
    let label = format!("{}.ini", stem_of(file));
    let Some(raw) = raw else {
        return Sidecar::default();
    };
    let ini = Ini::parse(raw);
    let mut out = Sidecar::default();
    let warn = |key: &str| eprintln!("midi: {label}: ignoring unknown key {key:?}");
    for key in ini.keys() {
        let value = ini.get(key).unwrap_or("").trim();
        match key {
            "id" => {
                eprintln!("midi: {label}: ignoring id, a bundled track id is always its file name")
            }
            "title" => out.title = non_empty(value),
            "description" => out.description = non_empty(value),
            "credits" | "credit" => out.credit = non_empty(value),
            "icon" => match TrackIcon::from_name(value) {
                Some(icon) => out.icon = Some(icon),
                None => eprintln!("midi: {label}: unknown icon {value:?}; using music_note"),
            },
            "unlock" => out.unlock = non_empty(value),
            "bpm_scale" => match value.parse::<f32>() {
                Ok(scale) => out.bpm_scale = Some(scale),
                Err(_) => eprintln!("midi: {label}: bpm_scale {value:?} is not a number"),
            },
            "loop_start" => out.loop_start = non_empty(value),
            "loop_end" => out.loop_end = non_empty(value),
            "start_bar" => match value.parse::<u32>() {
                Ok(bar) => out.start_bar = Some(bar),
                Err(_) => eprintln!("midi: {label}: start_bar {value:?} is not a number"),
            },
            "volume" => match value.parse::<f32>() {
                Ok(volume) => out.volume = Some(volume),
                Err(_) => eprintln!("midi: {label}: volume {value:?} is not a number"),
            },
            _ => {
                let channel = key
                    .strip_prefix("channel.")
                    .and_then(|n| n.parse::<u8>().ok());
                match channel {
                    Some(ch) if ch < 16 => match InstrumentPreset::from_name(value) {
                        Some(preset) => out.channels.push((ch, preset)),
                        None => eprintln!(
                            "midi: {label}: unknown instrument preset {value:?} on channel {ch}"
                        ),
                    },
                    Some(ch) => eprintln!("midi: {label}: channel {ch} is out of range 0-15"),
                    None => warn(key),
                }
            }
        }
    }
    out.channels.sort_by_key(|(ch, _)| *ch);
    out
}

impl Sidecar {
    /// `loop_start`/`loop_end` in MIDI ticks; a non-integer value warns and is
    /// ignored, since these keys are seconds on recorded tracks.
    fn loop_ticks(&self, raw: Option<&str>, key: &str, file: &str) -> Option<u64> {
        let value = raw?.trim();
        match value.parse::<u64>() {
            Ok(ticks) => Some(ticks),
            Err(_) => {
                eprintln!(
                    "midi: {}.ini: {key} {value:?} is not a whole number of ticks",
                    stem_of(file)
                );
                None
            }
        }
    }

    /// `loop_start`/`loop_end` in seconds for a recorded track.
    fn loop_seconds(&self, raw: Option<&str>, key: &str, file: &str) -> Option<f32> {
        let value = raw?.trim();
        match value.parse::<f32>() {
            Ok(seconds) => Some(seconds),
            Err(_) => {
                eprintln!(
                    "midi: {}.ini: {key} {value:?} is not a number of seconds",
                    stem_of(file)
                );
                None
            }
        }
    }
}

fn non_empty(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_owned())
}

/// Assemble the registry from embedded sources plus custom files.
pub fn build(bundled: &[bundled::BundledBgm], custom: Vec<CustomFile>) -> Registry {
    let mut reg = Registry::default();
    let mut used: HashSet<String> = content::BGMS.iter().map(|b| b.id.to_owned()).collect();
    let mut total_seconds = 0.0f32;

    for source in bundled {
        let file = source.file;
        let sidecar = parse_sidecar(source.ini, file);
        let audio = match source.kind {
            BgmKind::Midi => bundled_midi(source.bytes, file, &sidecar),
            BgmKind::Recorded => bundled_recorded(source.bytes, file, &sidecar),
        };
        let Some(audio) = audio else { continue };
        if total_seconds + audio.seconds > MAX_TOTAL_SECONDS {
            eprintln!("midi: skipping bundled {file}: BGM audio budget is full");
            continue;
        }
        total_seconds += audio.seconds;
        let title = sidecar
            .title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| midi::title_from_filename(stem_of(file)));
        let credit = sidecar
            .credit
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(str::to_owned)
            .or(audio.meta_credit)
            .unwrap_or_else(|| UNKNOWN_ARRANGER.to_owned());
        let id = unique_id(&snake(stem_of(file)), &mut used);
        let mood = sidecar
            .description
            .as_deref()
            .map_or("", |mood| leak(mood.to_owned()));
        let title = leak(title);
        reg.bundled.push(RegisteredTrack {
            def: leak_bgm(id, title, mood, audio.bpm),
            item: leak_item(id, title, source_for(&sidecar, file)),
            origin: TrackOrigin::Bundled,
            credit: leak(credit),
            icon: sidecar.icon.unwrap_or(TrackIcon::MusicNote),
            song: audio.song,
            recorded: audio.recorded,
            sort_name: file.to_ascii_lowercase(),
        });
    }

    let mut custom = custom;
    custom.sort_by_cached_key(|c| c.file_name.to_ascii_lowercase());
    for (index, c) in custom.into_iter().enumerate() {
        if index >= MAX_CUSTOM_FILES {
            reg.broken.push(BrokenMidi {
                file_name: c.file_name,
                message: TOO_MANY_FILES,
            });
            continue;
        }
        match midi::import(&c.bytes, &MidiOptions::default()) {
            Ok(imported) => {
                if total_seconds + imported.loop_seconds > MAX_TOTAL_SECONDS {
                    reg.broken.push(BrokenMidi {
                        file_name: c.file_name,
                        message: midi::MidiError::TooLong.user_message(),
                    });
                    continue;
                }
                total_seconds += imported.loop_seconds;
                let title = resolve_title(c.title.as_deref(), &c.file_name);
                let credit =
                    resolve_credit(c.credit.as_deref(), midi::credit_fallback(&imported.meta));
                let mood = c
                    .description
                    .as_deref()
                    .map_or("", |mood| leak(mood.to_owned()));
                let id = unique_id(
                    &format!("custom_{}", snake(stem_of(&c.file_name))),
                    &mut used,
                );
                let def = leak_bgm(id, title, mood, imported.bpm);
                let item = leak_item(id, title, Source::Default);
                let song = Box::leak(Box::new(imported.song));
                reg.custom.push(RegisteredTrack {
                    def,
                    item,
                    origin: TrackOrigin::Custom,
                    credit,
                    icon: c.icon,
                    song: Some(song),
                    recorded: None,
                    sort_name: c.file_name.to_ascii_lowercase(),
                });
            }
            Err(e) => reg.broken.push(BrokenMidi {
                file_name: c.file_name,
                message: e.user_message(),
            }),
        }
    }

    for list in [&mut reg.bundled, &mut reg.custom] {
        list.sort_by(|a, b| {
            a.sort_name
                .cmp(&b.sort_name)
                .then_with(|| a.def.id.cmp(b.def.id))
        });
    }
    reg
}

/// Decoded audio for one bundled source, before the registry wraps it in a
/// [`BgmDef`]/[`ItemDef`] with the resolved title, credit and source.
struct BundledAudio {
    song: Option<&'static Song>,
    recorded: Option<&'static Recorded>,
    /// Whole-track length in seconds, for [`MAX_TOTAL_SECONDS`].
    seconds: f32,
    /// Equalizer tempo. A recorded track has no notation, so a slow 120 lets
    /// the bars breathe instead of strobing.
    bpm: u32,
    meta_credit: Option<String>,
}

const RECORDED_BPM: u32 = 120;

fn bundled_midi(bytes: &[u8], file: &str, sidecar: &Sidecar) -> Option<BundledAudio> {
    let opts = MidiOptions {
        bpm_scale: sidecar.bpm_scale.unwrap_or(1.0),
        channel_overrides: sidecar.channels.clone(),
        loop_start: sidecar.loop_ticks(sidecar.loop_start.as_deref(), "loop_start", file),
        loop_end: sidecar.loop_ticks(sidecar.loop_end.as_deref(), "loop_end", file),
        start_bar: sidecar.start_bar,
    };
    match midi::import(bytes, &opts) {
        Ok(imported) => Some(BundledAudio {
            song: Some(Box::leak(Box::new(imported.song))),
            recorded: None,
            seconds: imported.loop_seconds,
            bpm: imported.bpm,
            meta_credit: midi::credit_fallback(&imported.meta),
        }),
        Err(e) => {
            eprintln!("midi: skipping bundled {file} ({e:?})");
            None
        }
    }
}

fn bundled_recorded(bytes: &[u8], file: &str, sidecar: &Sidecar) -> Option<BundledAudio> {
    let pcm = match recorded::decode(bytes) {
        Ok(pcm) => pcm,
        Err(e) => {
            eprintln!("midi: skipping bundled {file} ({e:?})");
            return None;
        }
    };
    let track = Recorded::new(
        pcm,
        crate::audio::synth::SAMPLE_RATE,
        sidecar.loop_seconds(sidecar.loop_start.as_deref(), "loop_start", file),
        sidecar.loop_seconds(sidecar.loop_end.as_deref(), "loop_end", file),
        sidecar.volume,
    );
    let seconds = track.seconds();
    Some(BundledAudio {
        song: None,
        recorded: Some(Box::leak(Box::new(track))),
        seconds,
        bpm: RECORDED_BPM,
        meta_credit: None,
    })
}

/// Install the registry once; later calls are ignored.
pub fn install(registry: Registry) {
    let _ = REGISTRY.set(registry);
}

/// Build and install from the embedded assets and `<data dir>/midi`.
/// Returns whether this call installed it.
pub fn install_default() -> bool {
    let custom = crate::save::load_custom_midis();
    let registry = build(bundled::BUNDLED, custom);
    REGISTRY.set(registry).is_ok()
}

/// Icon chosen by the track's sidecar; built-ins and unknown ids get the note.
pub fn icon(id: &str) -> TrackIcon {
    registry()
        .and_then(|r| r.track(id))
        .map_or(TrackIcon::MusicNote, |t| t.icon)
}

pub fn registry() -> Option<&'static Registry> {
    REGISTRY.get()
}

/// Built-ins (static order), then bundled, then custom (alphabetical by title).
pub fn all_bgms() -> Vec<&'static BgmDef> {
    registry().map_or_else(|| content::BGMS.iter().collect(), |r| r.all_bgms())
}

pub fn origin(id: &str) -> TrackOrigin {
    registry()
        .and_then(|r| r.origin(id))
        .unwrap_or(TrackOrigin::BuiltIn)
}

/// Dev/online metadata only (arranger attribution). Never render in-game;
/// player-facing screens only see titles via [`display_title`].
pub fn credit(id: &str) -> &'static str {
    if let Some(c) = registry().and_then(|r| r.credit(id)) {
        return c;
    }
    if content::BGMS.iter().any(|b| b.id == id) {
        BUILTIN_CREDIT
    } else {
        ""
    }
}

/// Displayed title for any BGM id, built-in or registry track.
pub fn display_title(id: &str) -> &'static str {
    if let Some(t) = registry().and_then(|r| r.track(id)) {
        return t.def.title;
    }
    content::BGMS
        .iter()
        .find(|b| b.id == id)
        .map_or("", |b| b.title)
}

/// Registry synth audio; built-in synth songs are looked up separately, and
/// recorded tracks come from [`recorded`].
pub fn song(id: &str) -> Option<&'static Song> {
    registry().and_then(|r| r.song(id))
}

/// Registry recorded audio, if this id is a recorded bundled track.
pub fn recorded(id: &str) -> Option<&'static Recorded> {
    registry().and_then(|r| r.recorded(id))
}

pub fn broken() -> &'static [BrokenMidi] {
    registry().map_or(&[], |r| r.broken())
}

static REGISTRY: OnceLock<Registry> = OnceLock::new();

fn source_for(sidecar: &Sidecar, file: &str) -> Source {
    match sidecar.unlock.as_deref() {
        None | Some("gacha") => Source::Gacha,
        Some("default") => Source::Default,
        Some(rule) if rule.starts_with("own ") => owns_source(rule, file),
        Some(id) => match content::achievement(id) {
            Some(a) => Source::Achievement(a.id),
            None => {
                eprintln!("midi: {file}: unknown achievement {id:?} in unlock; using gacha");
                Source::Gacha
            }
        },
    }
}

/// `unlock = own peli_can chen_ching`: every listed oshi must be owned. Unknown ids
/// warn and are dropped; with none left the track falls back to the gacha.
fn owns_source(rule: &str, file: &str) -> Source {
    let ids: Vec<&'static str> = rule["own ".len()..]
        .split([' ', ','])
        .filter(|id| !id.is_empty())
        .filter_map(|id| match content::character(id) {
            Some(c) => Some(c.id),
            None => {
                eprintln!("midi: {file}: unknown oshi {id:?} in unlock");
                None
            }
        })
        .collect();
    if ids.is_empty() {
        return Source::Gacha;
    }
    Source::Owns(Box::leak(ids.into_boxed_slice()))
}

/// The MIDI's own track name is ignored: exporters fill it with an instrument
/// name ("Elec. Piano (Classic)"), so a missing `title` falls back to the file name.
fn resolve_title(over: Option<&str>, file: &str) -> &'static str {
    match over.map(str::trim).filter(|t| !t.is_empty()) {
        Some(title) => leak(title.to_owned()),
        None => leak(midi::title_from_filename(stem_of(file))),
    }
}

fn resolve_credit(over: Option<&str>, meta: Option<String>) -> &'static str {
    match over.map(str::trim).filter(|c| !c.is_empty()) {
        Some(credit) => leak(credit.to_owned()),
        None => leak(meta.unwrap_or_else(|| UNKNOWN_ARRANGER.to_owned())),
    }
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn leak_bgm(
    id: &'static str,
    title: &'static str,
    mood: &'static str,
    bpm: u32,
) -> &'static BgmDef {
    Box::leak(Box::new(BgmDef {
        id,
        title,
        mood,
        bpm: bpm.max(1),
    }))
}

fn leak_item(id: &'static str, title: &'static str, source: Source) -> &'static ItemDef {
    Box::leak(Box::new(ItemDef {
        id,
        name: title,
        kind: ItemKind::Bgm,
        source,
    }))
}

fn unique_id(base: &str, used: &mut HashSet<String>) -> &'static str {
    let mut candidate = base.to_owned();
    let mut n = 2;
    while used.contains(&candidate) {
        candidate = format!("{base}_{n}");
        n += 1;
    }
    used.insert(candidate.clone());
    leak(candidate)
}

fn snake(stem: &str) -> String {
    let mut out = String::with_capacity(stem.len());
    let mut last_underscore = true;
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_underscore = false;
        } else if !last_underscore {
            out.push('_');
            last_underscore = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        "track".to_owned()
    } else {
        out
    }
}

fn stem_of(file: &str) -> &str {
    let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
    match base.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => base,
    }
}

/// A tiny original MIDI file (four notes, 120 BPM) used by the manual startup
/// check and the fixture-writing test below.
#[cfg(test)]
pub(crate) fn test_midi_bytes() -> Vec<u8> {
    use midly::num::{u4, u7, u15, u24, u28};
    use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};

    let event = |delta: u32, kind: TrackEventKind<'static>| midly::TrackEvent {
        delta: u28::new(delta),
        kind,
    };
    let mut track: Vec<midly::TrackEvent<'static>> = vec![event(
        0,
        TrackEventKind::Meta(MetaMessage::Tempo(u24::new(500_000))),
    )];
    for key in [60u8, 62, 64, 67] {
        track.push(event(
            0,
            TrackEventKind::Midi {
                channel: u4::new(0),
                message: MidiMessage::NoteOn {
                    key: u7::new(key),
                    vel: u7::new(100),
                },
            },
        ));
        track.push(event(
            24,
            TrackEventKind::Midi {
                channel: u4::new(0),
                message: MidiMessage::NoteOff {
                    key: u7::new(key),
                    vel: u7::new(64),
                },
            },
        ));
    }
    track.push(event(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)));
    let smf = Smf {
        header: Header::new(Format::Parallel, Timing::Metrical(u15::new(96))),
        tracks: vec![track],
    };
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes).expect("in-memory write");
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::synth::{Pitch, SAMPLE_RATE};
    use midly::num::{u4, u7, u15, u24, u28};
    use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};

    fn event(delta: u32, kind: TrackEventKind<'static>) -> midly::TrackEvent<'static> {
        midly::TrackEvent {
            delta: u28::new(delta),
            kind,
        }
    }

    fn note_on(channel: u8, key: u8, delta: u32) -> midly::TrackEvent<'static> {
        event(
            delta,
            TrackEventKind::Midi {
                channel: u4::new(channel),
                message: MidiMessage::NoteOn {
                    key: u7::new(key),
                    vel: u7::new(100),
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

    /// Four original sixteenth notes, 120 BPM, optional track name/copyright.
    fn midi(name: Option<&'static str>, copyright: Option<&'static str>) -> Vec<u8> {
        let mut track = Vec::new();
        if let Some(name) = name {
            track.push(meta(0, MetaMessage::TrackName(name.as_bytes())));
        }
        if let Some(c) = copyright {
            track.push(meta(0, MetaMessage::Copyright(c.as_bytes())));
        }
        track.push(meta(0, MetaMessage::Tempo(u24::new(500_000))));
        for key in [60u8, 62, 64, 67] {
            track.push(note_on(0, key, 0));
            track.push(note_off(0, key, 24));
        }
        track.push(meta(0, MetaMessage::EndOfTrack));
        let smf = Smf {
            header: Header::new(Format::Parallel, Timing::Metrical(u15::new(96))),
            tracks: vec![track],
        };
        let mut bytes = Vec::new();
        smf.write_std(&mut bytes).expect("in-memory write");
        bytes
    }

    fn ini(text: &str) -> Option<&'static str> {
        Some(Box::leak(text.to_owned().into_boxed_str()))
    }

    fn custom(file_name: &str, bytes: Vec<u8>) -> CustomFile {
        CustomFile {
            file_name: file_name.to_owned(),
            bytes,
            ..CustomFile::default()
        }
    }

    fn bundled(file: &str, bytes: Vec<u8>, ini: Option<&'static str>) -> bundled::BundledBgm {
        bundled_as(file, BgmKind::Midi, bytes, ini)
    }

    fn bundled_as(
        file: &str,
        kind: BgmKind,
        bytes: Vec<u8>,
        ini: Option<&'static str>,
    ) -> bundled::BundledBgm {
        bundled::BundledBgm {
            file: Box::leak(file.to_owned().into_boxed_str()),
            kind,
            bytes: Box::leak(bytes.into_boxed_slice()),
            ini,
        }
    }

    #[test]
    fn bundled_files_never_replace_built_in_slots() {
        let files = vec![bundled(
            "coffee.mid",
            midi(None, None),
            ini("title = RE Aoharu\ncredits = Owner Arrangement"),
        )];
        let reg = build(&files, Vec::new());
        assert_eq!(reg.bundled.len(), 1, "the file must add a row");
        assert_eq!(reg.bundled[0].def.title, "RE Aoharu");
        assert!(reg.song("schale_coffee_break").is_none());
        assert_eq!(reg.credit("schale_coffee_break"), None);
        assert_eq!(reg.origin("schale_coffee_break"), None);
        assert_eq!(reg.all_bgms().len(), content::BGMS.len() + 1);
        assert!(
            content::BGMS.iter().all(|b| reg.song(b.id).is_none()),
            "no built-in slot may carry bundled audio"
        );
    }

    #[test]
    fn bundled_id_is_always_the_file_name() {
        let files = vec![
            bundled("a_tune.mid", midi(None, None), ini("id = a_song")),
            bundled("b_tune.mid", midi(None, None), None),
        ];
        let reg = build(&files, Vec::new());
        let ids: Vec<_> = reg.bundled.iter().map(|t| t.def.id).collect();
        assert_eq!(ids, ["a_tune", "b_tune"]);
    }

    /// Ids are save keys, so a shipped file must never need a dedup suffix.
    #[test]
    fn shipped_tracks_use_their_file_name_as_id() {
        let reg = build(bundled::BUNDLED, Vec::new());
        for source in bundled::BUNDLED {
            let stem = snake(stem_of(source.file));
            assert!(
                reg.track(&stem).is_some(),
                "{} is not registered as {stem}",
                source.file
            );
        }
    }

    #[test]
    fn bundled_tracks_follow_file_presence() {
        let reg = build(bundled::BUNDLED, Vec::new());
        for (file, id) in [
            ("hologram_tubers.mid", "hologram_tubers"),
            ("ninja.mid", "ninja"),
            ("30k.webm", "30k"),
        ] {
            let present = bundled::BUNDLED
                .iter()
                .any(|source| source.file.eq_ignore_ascii_case(file));
            let track = reg.track(id);
            assert_eq!(track.is_some(), present, "{id}");
            if let Some(track) = track
                && id != "30k"
            {
                assert_eq!(track.item.source, Source::Gacha);
            }
        }
        assert!(reg.broken.is_empty());
        // Bundled files only add tracks; built-in slots keep their synth audio.
        assert!(
            content::BGMS.iter().all(|b| reg.song(b.id).is_none()),
            "no built-in slot may carry bundled audio"
        );
    }

    /// The owner's recorded track appears in the Jukebox list once `build.rs`
    /// bundled it.
    #[test]
    fn recorded_track_is_listed_in_the_jukebox() {
        let reg = build(bundled::BUNDLED, Vec::new());
        let Some(track) = reg.track("30k") else {
            eprintln!("30k.webm was not bundled (no ffmpeg); skipping listing test");
            return;
        };
        assert!(!track.def.title.is_empty());
        assert!(track.item.source == Source::Owns(&["peli_can", "chen_ching"]));
        assert!(track.recorded.is_some() && track.song.is_none());
        let all = reg.all_bgms();
        assert!(all.iter().any(|b| b.id == "30k"));
        assert!(
            reg.credit("30k")
                .is_some_and(|credit| credit.starts_with("Simi and Chapchap"))
        );
    }

    /// Every `assets/chat/bgm/<stem>.md` must name a real BGM id, so a renamed
    /// track cannot orphan its chat lines.
    #[test]
    fn every_bgm_chat_file_names_a_track() {
        let reg = build(bundled::BUNDLED, Vec::new());
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/chat/bgm");
        let mut found = false;
        for entry in std::fs::read_dir(&dir).expect("assets/chat/bgm exists") {
            let path = entry.unwrap().path();
            assert_eq!(path.extension().and_then(|e| e.to_str()), Some("md"));
            let stem = path.file_stem().unwrap().to_string_lossy();
            assert!(
                reg.track(&stem).is_some() || content::BGMS.iter().any(|b| b.id == stem),
                "{stem} is not a BGM id"
            );
            found = true;
        }
        assert!(found, "no bgm chat files");
    }

    #[test]
    fn own_unlock_rule_lists_the_oshis() {
        let sidecar = parse_sidecar(Some("unlock = own peli_can chen_ching"), "30k.webm");
        assert_eq!(
            source_for(&sidecar, "30k.webm"),
            Source::Owns(&["peli_can", "chen_ching"])
        );
        let bad = parse_sidecar(Some("unlock = own nobody"), "x.mid");
        assert_eq!(
            source_for(&bad, "x.mid"),
            Source::Gacha,
            "no valid oshi left"
        );
    }

    #[test]
    fn bundled_ini_fields_are_applied() {
        let Some(source) = bundled::BUNDLED
            .iter()
            .find(|source| source.file.eq_ignore_ascii_case("ninja.mid"))
        else {
            return;
        };
        let sidecar = parse_sidecar(source.ini, "ninja.mid");
        assert_eq!(sidecar.title.as_deref(), Some("Kunai Commute"));
        assert_eq!(sidecar.credit.as_deref(), Some("Naruto"));
        assert_eq!(sidecar.start_bar, Some(16));
        assert_eq!(sidecar.unlock.as_deref(), Some("gacha"));
    }

    #[test]
    fn broken_bundled_track_is_skipped() {
        let files = vec![
            bundled("bad.mid", b"garbage".to_vec(), None),
            bundled("good.mid", midi(None, None), None),
        ];
        let reg = build(&files, Vec::new());
        assert_eq!(reg.bundled.len(), 1);
        assert_eq!(reg.bundled[0].def.id, "good");
        assert!(reg.broken.is_empty());
    }

    #[test]
    fn bundled_track_joins_the_gacha_pool() {
        let files = vec![bundled(
            "bop.mid",
            midi(None, None),
            ini("unlock = gacha\ntitle = Bop"),
        )];
        let reg = build(&files, Vec::new());
        let id = reg.bundled[0].item.id;
        let pool = reg.gacha_items();
        assert!(pool.iter().any(|i| i.id == id));
        assert_eq!(reg.bundled[0].item.source, Source::Gacha);
    }

    #[test]
    fn bundled_default_unlock_is_default_source() {
        let files = vec![bundled(
            "free.mid",
            midi(None, None),
            ini("unlock = default\ntitle = Free"),
        )];
        let reg = build(&files, Vec::new());
        assert_eq!(reg.bundled[0].item.source, Source::Default);
        assert_eq!(reg.gacha_items().len(), 0);
    }

    #[test]
    fn custom_tracks_are_default_and_never_gacha() {
        let reg = build(&[], vec![custom("my_tune.mid", midi(None, None))]);
        assert_eq!(reg.custom.len(), 1);
        let track = &reg.custom[0];
        assert_eq!(track.item.source, Source::Default);
        assert_eq!(track.item.kind, ItemKind::Bgm);
        assert!(track.def.id.starts_with("custom_my_tune"));
        assert!(reg.gacha_items().is_empty());
        assert_eq!(reg.items_of_kind(ItemKind::Bgm)[0].id, track.def.id);
    }

    #[test]
    fn bundled_tracks_sort_by_file_name_after_built_ins() {
        let files = vec![
            bundled("z.mid", midi(None, None), ini("title = Alpha")),
            bundled("a.mid", midi(None, None), ini("title = Zeta\norder = 0")),
        ];
        let reg = build(&files, Vec::new());
        let all = reg.all_bgms();
        assert_eq!(all[0].id, content::BGMS[0].id);
        let tail: Vec<&str> = all[content::BGMS.len()..].iter().map(|b| b.title).collect();
        assert_eq!(tail, vec!["Zeta", "Alpha"]);
    }

    #[test]
    fn description_and_loop_overrides_apply() {
        let files = vec![bundled(
            "x.mid",
            midi(None, None),
            ini(
                "id = x\ntitle = X\ndescription = Sunny lo-fi loop\nloop_start = 48\nloop_end = 96",
            ),
        )];
        let reg = build(&files, Vec::new());
        assert_eq!(reg.track("x").unwrap().def.mood, "Sunny lo-fi loop");
        let song = reg.song("x").unwrap();
        assert_eq!(song.intro_steps(), 2);
        assert_eq!(song.body_steps(), 2);
    }

    #[test]
    fn credits_and_credit_are_both_accepted() {
        let files = vec![
            bundled(
                "x.mid",
                midi(None, None),
                ini("credits = Owner Arrangement"),
            ),
            bundled("y.mid", midi(None, None), ini("credit = Other Arrangement")),
        ];
        let reg = build(&files, Vec::new());
        let credits: Vec<&str> = reg.bundled.iter().map(|t| t.credit).collect();
        assert_eq!(credits, vec!["Owner Arrangement", "Other Arrangement"]);
    }

    #[test]
    fn unknown_sidecar_keys_are_tolerated() {
        let files = vec![bundled(
            "x.mid",
            midi(None, None),
            ini("title = X\nmystery = 1\nchannel.9 = drums"),
        )];
        let reg = build(&files, Vec::new());
        assert_eq!(reg.bundled.len(), 1);
        assert_eq!(reg.bundled[0].def.title, "X");
        assert_eq!(reg.bundled[0].item.source, Source::Gacha);
    }

    #[test]
    fn icon_defaults_and_unknown_names_fall_back_to_the_note() {
        let absent = parse_sidecar(None, "x.mid");
        assert_eq!(absent.icon, None);
        let unknown = parse_sidecar(Some("icon = padlock"), "x.mid");
        assert_eq!(unknown.icon, None);
        let sparkle = parse_sidecar(Some("icon = sparkle"), "x.mid");
        assert_eq!(sparkle.icon, Some(TrackIcon::Sparkle));
        let reg = build(
            &[bundled("x.mid", midi(None, None), ini("icon = heart"))],
            Vec::new(),
        );
        assert_eq!(reg.bundled[0].icon, TrackIcon::Heart);
    }

    /// Every bundled `.mid` in `assets/bgm/` must import cleanly, loop for a
    /// sensible length and carry notes on a lead channel. Guards the shipped
    /// assets against importer regressions without pinning their contents.
    #[test]
    fn every_bundled_midi_imports_with_a_sane_loop() {
        let midis: Vec<_> = bundled::BUNDLED
            .iter()
            .filter(|source| source.kind == BgmKind::Midi)
            .collect();
        assert!(!midis.is_empty(), "assets/bgm has no MIDI files");
        for source in midis {
            let file = source.file;
            let imported = midi::import(source.bytes, &MidiOptions::default())
                .unwrap_or_else(|e| panic!("{file}: {e:?}"));
            assert!(
                (20.0..=midi::MAX_LOOP_SECONDS).contains(&imported.song.body_seconds()),
                "{file}: loop is {:.1} s",
                imported.song.body_seconds()
            );
            let lead = imported.song.channels.iter().any(|c| {
                c.notes
                    .iter()
                    .any(|n| matches!(n.pitch, Pitch::Midi(k) if k >= 60))
            });
            assert!(lead, "{file}: no melodic lead notes");
        }
    }

    /// The owner's recorded track, once `build.rs` transcoded it with ffmpeg.
    /// Without ffmpeg the build skips it (a `cargo:warning`), so the test
    /// returns early instead of failing.
    #[test]
    fn embedded_recorded_track_decodes_to_its_length() {
        let Some(source) = bundled::BUNDLED
            .iter()
            .find(|source| source.file.eq_ignore_ascii_case("30k.webm"))
        else {
            eprintln!("30k.webm was not bundled (no ffmpeg); skipping decode test");
            return;
        };
        assert_eq!(source.kind, BgmKind::Recorded);
        let pcm = recorded::decode(source.bytes).expect("embedded track decodes");
        let seconds = pcm.len() as f32 / SAMPLE_RATE as f32;
        assert!(
            (90.0..=102.0).contains(&seconds),
            "decoded {seconds:.1} s, expected roughly 96"
        );
        assert!(
            pcm.iter().any(|&s| s.abs() > 1000),
            "decoded audio is silent"
        );
    }

    #[test]
    fn recorded_sidecar_keys_are_parsed_and_applied() {
        let sidecar = parse_sidecar(
            Some("loop_start = 12.5\nloop_end = 80\nvolume = 0.6"),
            "30k.webm",
        );
        assert_eq!(sidecar.loop_start.as_deref(), Some("12.5"));
        assert_eq!(sidecar.loop_end.as_deref(), Some("80"));
        assert_eq!(sidecar.volume, Some(0.6));
        assert_eq!(
            sidecar.loop_seconds(sidecar.loop_start.as_deref(), "loop_start", "30k.webm"),
            Some(12.5)
        );

        let sr = SAMPLE_RATE;
        let pcm = vec![0i16; 100 * sr as usize];
        let track = Recorded::new(
            pcm,
            sr,
            sidecar.loop_seconds(sidecar.loop_start.as_deref(), "loop_start", "30k.webm"),
            sidecar.loop_seconds(sidecar.loop_end.as_deref(), "loop_end", "30k.webm"),
            sidecar.volume,
        );
        assert_eq!(
            track.loop_start_samples(),
            12 * sr as usize + sr as usize / 2
        );
        assert_eq!(track.loop_end_samples(), 80 * sr as usize);
    }

    #[test]
    fn recorded_tracks_ignore_midi_only_keys() {
        let Some(ogg) = embedded_recorded_bytes() else {
            return;
        };
        let files = vec![bundled_as(
            "song.webm",
            BgmKind::Recorded,
            ogg,
            ini("title = Song\nbpm_scale = 4\nchannel.9 = drums\nstart_bar = 8\norder = 1"),
        )];
        let reg = build(&files, Vec::new());
        assert_eq!(reg.bundled.len(), 1);
        let track = &reg.bundled[0];
        assert_eq!(track.def.title, "Song");
        assert!(track.song.is_none());
        assert!(track.recorded.is_some());
        assert_eq!(track.def.bpm, RECORDED_BPM);
    }

    #[test]
    fn recorded_loop_keys_are_seconds_and_clamp_to_the_file() {
        let Some(ogg) = embedded_recorded_bytes() else {
            return;
        };
        let total = recorded::decode(&ogg).expect("decodes").len();
        let files = vec![bundled_as(
            "song.webm",
            BgmKind::Recorded,
            ogg,
            ini("title = Song\nloop_start = 10\nloop_end = 99999\nvolume = 2"),
        )];
        let reg = build(&files, Vec::new());
        let recorded = reg.bundled[0].recorded.expect("recorded track");
        let sr = SAMPLE_RATE as usize;
        assert_eq!(recorded.loop_start_samples(), 10 * sr);
        assert_eq!(recorded.loop_end_samples(), total);
        assert!(recorded.has_intro());
        let body = recorded.body().expect("intro then loop body");
        assert_eq!(
            body.len(),
            recorded.loop_end_samples() - recorded.loop_start_samples()
        );
    }

    fn embedded_recorded_bytes() -> Option<Vec<u8>> {
        bundled::BUNDLED
            .iter()
            .find(|source| source.kind == BgmKind::Recorded)
            .map(|source| source.bytes.to_vec())
    }

    #[test]
    fn missing_bundled_files_are_hidden_and_never_break_the_build() {
        // A sidecar whose file is absent must not add a row, a broken row or a
        // shop/gacha item.
        let reg = build(&[], Vec::new());
        assert!(reg.track("ghost").is_none());
        assert!(reg.broken.is_empty());
        assert!(reg.gacha_items().iter().all(|i| i.id != "ghost"));
        let files = vec![bundled(
            "broken.mid",
            b"nope".to_vec(),
            ini("id = bad\nunlock = gacha"),
        )];
        let reg = build(&files, Vec::new());
        assert!(reg.track("bad").is_none());
        assert!(reg.broken.is_empty());
    }

    #[test]
    fn title_and_credit_fallbacks() {
        let files = vec![bundled(
            "my_cool-song_v2.mid",
            midi(Some("Real Name"), Some("Some Arranger")),
            None,
        )];
        let named = build(&files, Vec::new());
        assert_eq!(named.bundled[0].def.title, "My Cool Song V2");
        assert_eq!(named.bundled[0].credit, "Some Arranger");

        let plain = build(
            &[bundled("my_cool-song_v2.mid", midi(None, None), None)],
            Vec::new(),
        );
        assert_eq!(plain.bundled[0].def.title, "My Cool Song V2");
        assert_eq!(plain.bundled[0].credit, UNKNOWN_ARRANGER);

        let title_from_ini = build(&files, Vec::new());
        let overridden = build(
            &[bundled(
                "my_cool-song_v2.mid",
                midi(Some("Real Name"), Some("Some Arranger")),
                ini("title = Override"),
            )],
            Vec::new(),
        );
        assert_eq!(title_from_ini.bundled[0].def.title, "My Cool Song V2");
        assert_eq!(overridden.bundled[0].def.title, "Override");
    }

    #[test]
    fn ids_are_deduped() {
        let files = vec![
            bundled("Song.mid", midi(None, None), None),
            bundled("song.MID", midi(None, None), None),
        ];
        let reg = build(&files, Vec::new());
        assert_eq!(reg.bundled.len(), 2);
        let ids: Vec<&str> = reg.bundled.iter().map(|t| t.def.id).collect();
        assert!(ids.contains(&"song"));
        assert!(ids.contains(&"song_2"));
    }

    #[test]
    fn custom_limits_list_the_extras_as_broken() {
        let files = (0..MAX_CUSTOM_FILES + 1)
            .map(|i| custom(&format!("t{i:02}.mid"), midi(None, None)))
            .collect();
        let reg = build(&[], files);
        assert_eq!(reg.custom.len(), MAX_CUSTOM_FILES);
        assert_eq!(reg.broken.len(), 1);
        assert_eq!(reg.broken[0].message, TOO_MANY_FILES);
    }

    #[test]
    fn oversize_custom_file_is_too_large() {
        let reg = build(
            &[],
            vec![custom("big.mid", vec![0u8; midi::MAX_FILE_BYTES + 1])],
        );
        assert!(reg.custom.is_empty());
        assert_eq!(
            reg.broken[0].message,
            midi::MidiError::TooLarge.user_message()
        );
    }

    #[test]
    fn overlong_custom_file_is_too_long() {
        // One note held for ~1000 bars at 120 BPM -> well past 5 minutes.
        let track = vec![
            meta(0, MetaMessage::Tempo(u24::new(500_000))),
            note_on(0, 60, 0),
            note_off(0, 60, 96 * 4 * 1000),
            meta(0, MetaMessage::EndOfTrack),
        ];
        let smf = Smf {
            header: Header::new(Format::Parallel, Timing::Metrical(u15::new(96))),
            tracks: vec![track],
        };
        let mut bytes = Vec::new();
        smf.write_std(&mut bytes).unwrap();
        let reg = build(&[], vec![custom("long.mid", bytes)]);
        assert!(reg.custom.is_empty());
        assert_eq!(
            reg.broken[0].message,
            midi::MidiError::TooLong.user_message()
        );
    }

    #[test]
    fn unparseable_custom_file_is_listed() {
        let reg = build(&[], vec![custom("junk.mid", b"nope".to_vec())]);
        assert_eq!(reg.broken.len(), 1);
        assert_eq!(reg.broken[0].file_name, "junk.mid");
        assert_eq!(
            reg.broken[0].message,
            midi::MidiError::Parse(String::new()).user_message()
        );
    }

    #[test]
    fn custom_id_dedupes_against_bundled_ids() {
        // "song.mid" bundled -> song; custom "midi_song.mid" -> custom_midi_song.
        let files = vec![bundled("song.mid", midi(None, None), None)];
        let reg = build(&files, vec![custom("midi_song.mid", midi(None, None))]);
        assert_eq!(reg.bundled[0].def.id, "song");
        assert_eq!(reg.custom[0].def.id, "custom_midi_song");
    }

    #[test]
    fn custom_sidecar_fields_win() {
        let mut file = custom("tune.mid", midi(Some("Meta Name"), Some("Meta Credit")));
        file.title = Some("Sidecar Title".to_owned());
        file.description = Some("Sidecar mood".to_owned());
        file.credit = Some("Sidecar Credit".to_owned());
        file.icon = TrackIcon::Sparkle;
        let reg = build(&[], vec![file]);
        assert_eq!(reg.custom[0].def.title, "Sidecar Title");
        assert_eq!(reg.custom[0].def.mood, "Sidecar mood");
        assert_eq!(reg.custom[0].credit, "Sidecar Credit");
        assert_eq!(reg.custom[0].icon, TrackIcon::Sparkle);
    }

    #[test]
    fn broken_custom_rows_keep_the_filename() {
        let reg = build(&[], vec![custom("zzz.mid", Vec::new())]);
        assert_eq!(reg.broken[0].file_name, "zzz.mid");
        assert_eq!(
            reg.broken[0].message,
            midi::MidiError::Parse(String::new()).user_message()
        );
    }

    #[test]
    fn channel_overrides_and_bpm_scale_apply() {
        let files = vec![bundled(
            "x.mid",
            midi(None, None),
            ini("title = X\nbpm_scale = 2.0\nchannel.9 = drums"),
        )];
        let reg = build(&files, Vec::new());
        assert_eq!(reg.bundled[0].def.bpm, 240);
        assert!((reg.song("x").unwrap().bpm - 240.0).abs() < 0.01);
        let sidecar = parse_sidecar(Some("channel.9 = drums\nchannel.3 = triangle"), "x.mid");
        assert_eq!(
            sidecar.channels,
            vec![
                (3, InstrumentPreset::Triangle),
                (9, InstrumentPreset::Drums)
            ]
        );
    }

    /// Writes `OSHI_HOP_MIDI_DIR_FIXTURE` (env) with one original `.mid` and one
    /// garbage `.mid`; used by the manual startup check, not by CI.
    #[test]
    #[ignore = "writes a fixture folder for the manual --screen-shot startup check"]
    fn write_startup_fixture() {
        let dir = std::env::var_os("OSHI_HOP_MIDI_DIR_FIXTURE")
            .expect("set OSHI_HOP_MIDI_DIR_FIXTURE to the target folder");
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("create fixture dir");
        std::fs::write(dir.join("original_scale.mid"), test_midi_bytes()).expect("write midi");
        std::fs::write(dir.join("garbage.mid"), b"this is not a midi file").expect("write junk");
    }

    #[test]
    fn credits_are_metadata_and_never_displayed_in_game() {
        // Credits are dev/online attribution only. The in-game guarantee is
        // structural: screens receive `BgmDef` (id/title/mood/bpm, no credit),
        // and no display field may carry a credit string.
        let reg = build(bundled::BUNDLED, Vec::new());
        for t in reg.tracks() {
            if !t.credit.is_empty() {
                assert!(
                    !t.def.title.contains(t.credit) && !t.def.mood.contains(t.credit),
                    "{}: credit leaked into a display field",
                    t.def.id
                );
            }
            assert_ne!(display_title(t.def.id), t.credit, "{}", t.def.id);
        }
        for b in content::BGMS {
            assert_ne!(display_title(b.id), credit(b.id), "{}", b.id);
        }
    }

    #[test]
    fn broken_sidecar_values_fall_back_to_defaults() {
        let files = vec![bundled(
            "x.mid",
            midi(None, None),
            ini(
                "title = X\nbpm_scale = fast\norder = later\nunlock = no_such_achievement\nicon = padlock",
            ),
        )];
        let reg = build(&files, Vec::new());
        assert_eq!(reg.bundled.len(), 1);
        assert_eq!(reg.bundled[0].def.bpm, 120);
        assert_eq!(reg.bundled[0].item.source, Source::Gacha);
        assert_eq!(reg.bundled[0].icon, TrackIcon::MusicNote);
    }
}
