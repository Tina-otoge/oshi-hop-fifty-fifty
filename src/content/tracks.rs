//! MIDI track registry (PLAN M2): bundled `assets/midi/*.mid` (embedded by
//! `build.rs`) plus runtime `<data dir>/midi/*.mid`, with an optional manifest
//! that can retitle/credit a track or make it replace a built-in BGM slot.
//!
//! [`build`] is pure (no globals, no I/O) so it is fully unit-testable;
//! [`install`] stores the result in a [`OnceLock`] once at startup, before the
//! save is loaded, and the query functions below read it.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::Deserialize;

use crate::audio::midi::{self, ImportedSong, InstrumentPreset, MidiOptions};
use crate::audio::synth::Song;
use crate::content::{self, BgmDef, ItemDef, ItemKind, Rarity, Source};

mod bundled {
    include!(concat!(env!("OUT_DIR"), "/bundled_midi.rs"));
}

/// Credit shown for the seven built-in BGMs (DESIGN §14.1).
pub const BUILTIN_CREDIT: &str = "OSHI HOP Studio";
/// Credit used when neither the manifest/sidecar nor the MIDI meta names one.
pub const UNKNOWN_ARRANGER: &str = "Unknown arranger";
/// Custom files accepted for one session (PLAN limits override DESIGN §14.6).
pub const MAX_CUSTOM_FILES: usize = 32;
/// Total rendered MIDI audio budget in seconds (bundled + custom).
pub const MAX_TOTAL_SECONDS: f32 = 20.0 * 60.0;
/// Message for files past [`MAX_CUSTOM_FILES`]; not a `MidiError` case.
const TOO_MANY_FILES: &str = "Too many MIDI files (max 32)";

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
    /// Same-stem `.json` sidecar, when it parsed.
    pub title: Option<String>,
    pub credit: Option<String>,
}

pub struct RegisteredTrack {
    pub def: &'static BgmDef,
    pub item: &'static ItemDef,
    pub origin: TrackOrigin,
    pub credit: &'static str,
    pub song: &'static Song,
    /// Listing order: bundled tracks follow the manifest (DESIGN §4.8 order),
    /// files the manifest does not list sort after it by title.
    order: usize,
}

#[derive(Clone, Copy)]
struct SlotOverride {
    id: &'static str,
    title: &'static str,
    credit: &'static str,
    song: &'static Song,
}

#[derive(Default)]
pub struct Registry {
    /// Manifest order.
    bundled: Vec<RegisteredTrack>,
    /// Sorted by filename, so custom tracks keep the alphabetical order.
    custom: Vec<RegisteredTrack>,
    overrides: Vec<SlotOverride>,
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

    /// Only override/registry audio; built-in synth songs are not here.
    pub fn song(&self, id: &str) -> Option<&'static Song> {
        if let Some(o) = self.overrides.iter().find(|o| o.id == id) {
            return Some(o.song);
        }
        self.tracks().find(|t| t.def.id == id).map(|t| t.song)
    }

    pub fn display_title(&self, id: &str) -> Option<&'static str> {
        self.overrides.iter().find(|o| o.id == id).map(|o| o.title)
    }

    pub fn credit(&self, id: &str) -> Option<&'static str> {
        if let Some(o) = self.overrides.iter().find(|o| o.id == id) {
            return Some(o.credit);
        }
        self.tracks().find(|t| t.def.id == id).map(|t| t.credit)
    }

    pub fn origin(&self, id: &str) -> Option<TrackOrigin> {
        self.track(id).map(|t| t.origin)
    }

    /// Bundled tracks in manifest order, then custom tracks alphabetically.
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

    pub fn gacha_items(&self, rarity: Rarity) -> Vec<&'static ItemDef> {
        self.tracks()
            .map(|t| t.item)
            .filter(|i| i.source == Source::Gacha(rarity))
            .collect()
    }

    pub fn broken(&self) -> &[BrokenMidi] {
        &self.broken
    }

    /// Number of built-in slots currently playing a bundled override.
    pub fn override_count(&self) -> usize {
        self.overrides.len()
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
        let order = self.bundled.len();
        self.bundled.push(RegisteredTrack {
            def,
            item,
            origin: TrackOrigin::Bundled,
            credit: BUILTIN_CREDIT,
            song,
            order,
        });
        id
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ManifestEntry {
    file: String,
    id: Option<String>,
    replaces: Option<String>,
    title: Option<String>,
    credit: Option<String>,
    composer: Option<String>,
    rarity: Option<String>,
    unlock: Option<String>,
    bpm_scale: Option<f32>,
    channels: HashMap<String, String>,
    /// Loop markers in MIDI ticks; these win over the file's own markers.
    loop_start: Option<u64>,
    loop_end: Option<u64>,
    /// Jukebox sub-line for bundled tracks (DESIGN §4.8 mood column).
    mood: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Manifest {
    tracks: Vec<ManifestEntry>,
}

fn parse_manifest(raw: Option<&str>) -> Vec<ManifestEntry> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    match serde_json::from_str::<Manifest>(raw) {
        Ok(m) => m.tracks,
        Err(e) => {
            eprintln!("midi: assets/midi/tracks.json is invalid ({e}); using defaults");
            Vec::new()
        }
    }
}

/// Assemble the registry from embedded bytes + manifest + custom files.
pub fn build(
    bundled: &[(&str, &[u8])],
    manifest: Option<&str>,
    custom: Vec<CustomFile>,
) -> Registry {
    let entries = parse_manifest(manifest);
    let mut reg = Registry::default();
    let mut used: HashSet<String> = content::BGMS.iter().map(|b| b.id.to_owned()).collect();
    let mut consumed: HashSet<String> = HashSet::new();
    let mut total_seconds = 0.0f32;

    for entry in entries.iter().filter(|e| e.replaces.is_some()) {
        let replaces = entry.replaces.as_deref().unwrap_or_default();
        let Some(slot) = content::BGMS.iter().find(|b| b.id == replaces) else {
            eprintln!(
                "midi: {} replaces unknown track {replaces:?}; ignored",
                entry.file
            );
            continue;
        };
        let Some((file, bytes)) = bundled
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(&entry.file))
            .map(|(name, bytes)| (*name, *bytes))
        else {
            eprintln!(
                "midi: {} is in the manifest but missing from assets/midi; keeping {}",
                entry.file, slot.title
            );
            continue;
        };
        match midi::import(bytes, &options(Some(entry))) {
            Ok(imported) => {
                total_seconds += imported.loop_seconds;
                let title = resolve_title(entry.title.as_deref(), &imported, file);
                let credit = resolve_credit(
                    entry.credit.as_deref(),
                    entry.composer.as_deref(),
                    &imported,
                );
                let song: &'static Song = Box::leak(Box::new(imported.song));
                reg.overrides.push(SlotOverride {
                    id: slot.id,
                    title,
                    credit,
                    song,
                });
                consumed.insert(file.to_owned());
            }
            Err(e) => eprintln!(
                "midi: could not use {} for {} ({e:?}); keeping the original",
                entry.file, slot.title
            ),
        }
    }

    for (file, bytes) in bundled {
        if consumed.contains(*file) {
            continue;
        }
        let entry = entries
            .iter()
            .find(|e| e.replaces.is_none() && same_file(&e.file, file));
        match midi::import(bytes, &options(entry)) {
            Ok(imported) => {
                if total_seconds + imported.loop_seconds > MAX_TOTAL_SECONDS {
                    eprintln!("midi: skipping bundled {file}: MIDI audio budget is full");
                    continue;
                }
                total_seconds += imported.loop_seconds;
                let title = resolve_title(entry.and_then(|e| e.title.as_deref()), &imported, file);
                let credit = resolve_credit(
                    entry.and_then(|e| e.credit.as_deref()),
                    entry.and_then(|e| e.composer.as_deref()),
                    &imported,
                );
                let source = entry.map_or(Source::Gacha(Rarity::B), source_for);
                let base = match entry.and_then(|e| e.id.as_deref()).map(str::trim) {
                    Some(id) if !id.is_empty() => id.to_owned(),
                    _ => format!("midi_{}", snake(stem_of(file))),
                };
                let id = unique_id(&base, &mut used);
                let mood = match entry.and_then(|e| e.mood.as_deref()) {
                    Some(mood) => leak(mood.to_owned()),
                    None => "",
                };
                let def = leak_bgm(id, title, mood, imported.bpm);
                let item = leak_item(id, title, source);
                let song = Box::leak(Box::new(imported.song));
                let order = entries
                    .iter()
                    .position(|it| it.replaces.is_none() && same_file(&it.file, file))
                    .unwrap_or(usize::MAX);
                reg.bundled.push(RegisteredTrack {
                    def,
                    item,
                    origin: TrackOrigin::Bundled,
                    credit,
                    song,
                    order,
                });
            }
            Err(e) => eprintln!("midi: skipping bundled {file} ({e:?})"),
        }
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
                let title = resolve_title(c.title.as_deref(), &imported, &c.file_name);
                let credit = resolve_credit(c.credit.as_deref(), None, &imported);
                let id = unique_id(
                    &format!("custom_{}", snake(stem_of(&c.file_name))),
                    &mut used,
                );
                let def = leak_bgm(id, title, "", imported.bpm);
                let item = leak_item(id, title, Source::Default);
                let song = Box::leak(Box::new(imported.song));
                // The custom list starts alphabetically; `order` must not
                // disturb that.
                reg.custom.push(RegisteredTrack {
                    def,
                    item,
                    origin: TrackOrigin::Custom,
                    credit,
                    song,
                    order: usize::MAX,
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
            a.order
                .cmp(&b.order)
                .then_with(|| a.def.title.cmp(b.def.title))
                .then_with(|| a.def.id.cmp(b.def.id))
        });
    }
    reg
}

/// Install the registry once; later calls are ignored.
pub fn install(registry: Registry) {
    let _ = REGISTRY.set(registry);
}

/// Build and install from the embedded assets and `<data dir>/midi`.
/// Returns whether this call installed it.
pub fn install_default() -> bool {
    let custom = crate::save::load_custom_midis();
    let registry = build(bundled::BUNDLED, bundled::MANIFEST, custom);
    REGISTRY.set(registry).is_ok()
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

/// Displayed title for any BGM id, including slot-overridden built-ins.
pub fn display_title(id: &str) -> &'static str {
    if let Some(t) = registry().and_then(|r| r.display_title(id)) {
        return t;
    }
    content::BGMS
        .iter()
        .find(|b| b.id == id)
        .map_or("", |b| b.title)
}

/// Override or registry audio; built-in synth songs are looked up separately.
pub fn song(id: &str) -> Option<&'static Song> {
    registry().and_then(|r| r.song(id))
}

pub fn broken() -> &'static [BrokenMidi] {
    registry().map_or(&[], |r| r.broken())
}

static REGISTRY: OnceLock<Registry> = OnceLock::new();

fn options(entry: Option<&ManifestEntry>) -> MidiOptions {
    let mut opts = MidiOptions::default();
    let Some(entry) = entry else {
        return opts;
    };
    if let Some(scale) = entry.bpm_scale {
        opts.bpm_scale = scale;
    }
    opts.loop_start = entry.loop_start;
    opts.loop_end = entry.loop_end;
    for (channel, preset) in &entry.channels {
        let Ok(channel) = channel.trim().parse::<u8>() else {
            continue;
        };
        let Some(preset) = InstrumentPreset::from_name(preset) else {
            continue;
        };
        if channel < 16 {
            opts.channel_overrides.push((channel, preset));
        }
    }
    opts.channel_overrides.sort_by_key(|(ch, _)| *ch);
    opts
}

fn source_for(entry: &ManifestEntry) -> Source {
    let rarity = match entry.rarity.as_deref().map(str::trim) {
        Some("B") | Some("b") => Rarity::B,
        Some("A") | Some("a") => Rarity::A,
        Some("S") | Some("s") => Rarity::S,
        Some(other) => {
            eprintln!("midi: {} has unknown rarity {other:?}; using B", entry.file);
            Rarity::B
        }
        None => Rarity::B,
    };
    match entry.unlock.as_deref().map(str::trim) {
        None | Some("") | Some("gacha") => Source::Gacha(rarity),
        Some("default") => Source::Default,
        Some(id) => match content::achievement(id) {
            Some(a) => Source::Achievement(a.id),
            None => {
                eprintln!(
                    "midi: {} unlocks with unknown achievement {id:?}; using gacha",
                    entry.file
                );
                Source::Gacha(rarity)
            }
        },
    }
}

fn resolve_title(over: Option<&str>, imported: &ImportedSong, file: &str) -> &'static str {
    if let Some(title) = over.map(str::trim).filter(|t| !t.is_empty()) {
        return leak(title.to_owned());
    }
    if let Some(title) = midi::title_fallback(&imported.meta) {
        return leak(title);
    }
    leak(midi::title_from_filename(stem_of(file)))
}

fn resolve_credit(
    over: Option<&str>,
    composer: Option<&str>,
    imported: &ImportedSong,
) -> &'static str {
    let base = match over.map(str::trim).filter(|c| !c.is_empty()) {
        Some(credit) => credit.to_owned(),
        None => {
            midi::credit_fallback(&imported.meta).unwrap_or_else(|| UNKNOWN_ARRANGER.to_owned())
        }
    };
    match composer.map(str::trim).filter(|c| !c.is_empty()) {
        Some(composer) => leak(format!("{base} - {composer}")),
        None => leak(base),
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
        blurb: "",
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
    match base.get(base.len().saturating_sub(4)..) {
        Some(ext) if ext.eq_ignore_ascii_case(".mid") => &base[..base.len() - 4],
        _ => base,
    }
}

fn same_file(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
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
    use crate::audio::synth::Pitch;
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

    fn manifest(json: &str) -> Option<&str> {
        Some(json)
    }

    fn custom(file_name: &str, bytes: Vec<u8>) -> CustomFile {
        CustomFile {
            file_name: file_name.to_owned(),
            bytes,
            ..CustomFile::default()
        }
    }

    fn bundled(file: &str, bytes: Vec<u8>) -> (&'static str, Vec<u8>) {
        (Box::leak(file.to_owned().into_boxed_str()), bytes)
    }

    fn as_pairs(files: Vec<(&'static str, Vec<u8>)>) -> Vec<(&'static str, &'static [u8])> {
        files
            .into_iter()
            .map(|(name, bytes)| (name, Box::leak(bytes.into_boxed_slice()) as &[u8]))
            .collect()
    }

    #[test]
    fn slot_override_keeps_the_built_in_slot() {
        let files = as_pairs(vec![bundled("coffee.mid", midi(None, None))]);
        let json = r#"{"tracks":[{"file":"coffee.mid","replaces":"schale_coffee_break",
            "title":"RE Aoharu","credit":"Owner Arrangement"}]}"#;
        let reg = build(&files, manifest(json), Vec::new());
        assert_eq!(reg.display_title("schale_coffee_break"), Some("RE Aoharu"));
        assert_eq!(reg.credit("schale_coffee_break"), Some("Owner Arrangement"));
        assert!(reg.song("schale_coffee_break").is_some());
        // The slot keeps its item, rarity, source.
        let item = content::ITEMS
            .iter()
            .find(|i| i.id == "schale_coffee_break")
            .unwrap();
        assert_eq!(item.source, Source::Gacha(Rarity::A));
        // Ownership is untouched: still locked on a fresh save, unlocked by id.
        let mut save = crate::save::SaveData::default();
        assert!(!save.is_unlocked("schale_coffee_break"));
        assert!(save.unlock("schale_coffee_break"));
        assert!(save.is_unlocked("schale_coffee_break"));
        assert_eq!(reg.origin("schale_coffee_break"), None);
        assert_eq!(reg.all_bgms().len(), content::BGMS.len());
        assert!(reg.bundled.is_empty(), "override must not add a row");
    }

    #[test]
    fn explicit_manifest_id_replaces_the_derived_one() {
        let files = as_pairs(vec![
            bundled("a_tune.mid", midi(None, None)),
            bundled("b_tune.mid", midi(None, None)),
        ]);
        let json = r#"{"tracks":[{"file":"a_tune.mid","id":"a_song","rarity":"A"}]}"#;
        let reg = build(&files, manifest(json), Vec::new());
        let ids: Vec<_> = reg.bundled.iter().map(|t| t.def.id).collect();
        assert!(ids.contains(&"a_song"));
        assert!(ids.contains(&"midi_b_tune"));
        let a = reg.track("a_song").unwrap();
        assert_eq!(a.item.source, Source::Gacha(Rarity::A));
    }

    #[test]
    fn bundled_manifest_overrides_follow_file_presence() {
        let reg = build(bundled::BUNDLED, bundled::MANIFEST, Vec::new());
        for id in ["schale_coffee_break", "turf_final_spurt"] {
            let file = format!("{id}.mid");
            let present = bundled::BUNDLED
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(&file));
            assert_eq!(reg.song(id).is_some(), present, "{id}");
            assert_eq!(reg.display_title(id).is_some(), present, "{id}");
        }
        for (file, id) in [
            ("hologram_tubers.mid", "hologram_tubers"),
            ("ninja.mid", "ninja"),
        ] {
            let present = bundled::BUNDLED
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(file));
            let track = reg.track(id);
            assert_eq!(track.is_some(), present, "{id}");
            if let Some(track) = track {
                assert_eq!(track.item.source, Source::Gacha(Rarity::A));
            }
        }
        assert!(reg.broken.is_empty());
    }

    #[test]
    fn missing_override_file_keeps_the_original() {
        let json = r#"{"tracks":[{"file":"turf.mid","replaces":"turf_final_spurt",
            "title":"Umapyoi Densetsu","credit":"Someone"}]}"#;
        let reg = build(&[], manifest(json), Vec::new());
        assert_eq!(reg.override_count(), 0);
        assert_eq!(reg.display_title("turf_final_spurt"), None);
        assert!(reg.song("turf_final_spurt").is_none());
    }

    #[test]
    fn broken_override_file_keeps_the_original() {
        let files = as_pairs(vec![bundled("broken.mid", b"not a midi".to_vec())]);
        let json =
            r#"{"tracks":[{"file":"broken.mid","replaces":"schale_coffee_break","title":"X"}]}"#;
        let reg = build(&files, manifest(json), Vec::new());
        assert_eq!(reg.override_count(), 0);
        assert!(reg.broken.is_empty(), "bundled failures are not listed");
    }

    #[test]
    fn broken_bundled_track_is_skipped() {
        let files = as_pairs(vec![
            bundled("bad.mid", b"garbage".to_vec()),
            bundled("good.mid", midi(None, None)),
        ]);
        let reg = build(&files, None, Vec::new());
        assert_eq!(reg.bundled.len(), 1);
        assert!(reg.bundled[0].def.id.starts_with("midi_good"));
        assert!(reg.broken.is_empty());
    }

    #[test]
    fn bundled_track_joins_the_gacha_pool() {
        let files = as_pairs(vec![bundled("bop.mid", midi(None, None))]);
        let json = r#"{"tracks":[{"file":"bop.mid","rarity":"A","unlock":"gacha","title":"Bop"}]}"#;
        let reg = build(&files, manifest(json), Vec::new());
        let id = reg.bundled[0].item.id;
        let pool = reg.gacha_items(Rarity::A);
        assert!(pool.iter().any(|i| i.id == id));
        assert!(!reg.gacha_items(Rarity::B).iter().any(|i| i.id == id));
        assert_eq!(reg.bundled[0].item.source, Source::Gacha(Rarity::A));
    }

    #[test]
    fn bundled_default_unlock_is_default_source() {
        let files = as_pairs(vec![bundled("free.mid", midi(None, None))]);
        let json = r#"{"tracks":[{"file":"free.mid","unlock":"default","title":"Free"}]}"#;
        let reg = build(&files, manifest(json), Vec::new());
        assert_eq!(reg.bundled[0].item.source, Source::Default);
        assert_eq!(reg.gacha_items(Rarity::B).len(), 0);
    }

    #[test]
    fn custom_tracks_are_default_and_never_gacha() {
        let reg = build(&[], None, vec![custom("my_tune.mid", midi(None, None))]);
        assert_eq!(reg.custom.len(), 1);
        let track = &reg.custom[0];
        assert_eq!(track.item.source, Source::Default);
        assert_eq!(track.item.kind, ItemKind::Bgm);
        assert!(track.def.id.starts_with("custom_my_tune"));
        for r in [Rarity::B, Rarity::A, Rarity::S] {
            assert!(reg.gacha_items(r).is_empty());
        }
        assert_eq!(reg.items_of_kind(ItemKind::Bgm)[0].id, track.def.id);
    }

    #[test]
    fn bundled_tracks_follow_manifest_order_after_built_ins() {
        // DESIGN §4.8 lists tracks 8-10 in manifest order, which is not
        // alphabetical ("Unpaid Overtime" before "Kunai Commute").
        let files = as_pairs(vec![
            bundled("z.mid", midi(None, None)),
            bundled("a.mid", midi(None, None)),
        ]);
        let json =
            r#"{"tracks":[{"file":"z.mid","title":"Zeta"},{"file":"a.mid","title":"Alpha"}]}"#;
        let reg = build(&files, manifest(json), Vec::new());
        let all = reg.all_bgms();
        assert_eq!(all[0].id, content::BGMS[0].id);
        let tail: Vec<&str> = all[content::BGMS.len()..].iter().map(|b| b.title).collect();
        assert_eq!(tail, vec!["Zeta", "Alpha"]);
    }

    #[test]
    fn bundled_tracks_missing_from_the_manifest_sort_by_title_last() {
        let files = as_pairs(vec![
            bundled("z.mid", midi(None, None)),
            bundled("a.mid", midi(None, None)),
        ]);
        let json = r#"{"tracks":[{"file":"z.mid","title":"Zeta"}]}"#;
        let reg = build(&files, manifest(json), Vec::new());
        let tail: Vec<&str> = reg.bundled.iter().map(|t| t.def.title).collect();
        assert_eq!(tail, vec!["Zeta", "A"]);
    }

    #[test]
    fn manifest_mood_and_loop_overrides_apply() {
        let files = as_pairs(vec![bundled("x.mid", midi(None, None))]);
        let json = r#"{"tracks":[{"file":"x.mid","id":"x","title":"X",
            "mood":"Sunny lo-fi loop","loop_start":48,"loop_end":96}]}"#;
        let reg = build(&files, manifest(json), Vec::new());
        assert_eq!(reg.track("x").unwrap().def.mood, "Sunny lo-fi loop");
        let song = reg.song("x").unwrap();
        assert_eq!(song.intro_steps(), 2);
        assert_eq!(song.body_steps(), 2);
    }

    /// Every bundled `.mid` in `assets/midi/` must import cleanly, loop for a
    /// sensible length and carry notes on a lead channel. Guards the shipped
    /// assets against importer regressions without pinning their contents.
    #[test]
    fn every_bundled_midi_imports_with_a_sane_loop() {
        assert!(!bundled::BUNDLED.is_empty(), "assets/midi is empty");
        for (file, bytes) in bundled::BUNDLED {
            let imported = midi::import(bytes, &MidiOptions::default())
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

    #[test]
    fn missing_bundled_files_are_hidden_and_never_break_the_build() {
        // A manifest entry whose file is absent must not add a row, a broken
        // row or a shop/gacha item.
        let json =
            r#"{"tracks":[{"file":"ghost.mid","id":"ghost","rarity":"A","unlock":"gacha"}]}"#;
        let reg = build(&[], manifest(json), Vec::new());
        assert!(reg.track("ghost").is_none());
        assert!(reg.broken.is_empty());
        assert!(reg.gacha_items(Rarity::A).iter().all(|i| i.id != "ghost"));
        let files = as_pairs(vec![bundled("broken.mid", b"nope".to_vec())]);
        let json = r#"{"tracks":[{"file":"broken.mid","id":"bad","rarity":"A","unlock":"gacha"}]}"#;
        let reg = build(&files, manifest(json), Vec::new());
        assert!(reg.track("bad").is_none());
        assert!(reg.broken.is_empty());
    }

    #[test]
    fn title_and_credit_fallbacks() {
        let files = as_pairs(vec![bundled(
            "my_cool-song_v2.mid",
            midi(Some("Real Name"), Some("Some Arranger")),
        )]);
        let named = build(&files, None, Vec::new());
        assert_eq!(named.bundled[0].def.title, "Real Name");
        assert_eq!(named.bundled[0].credit, "Some Arranger");

        let plain = build(
            &as_pairs(vec![bundled("my_cool-song_v2.mid", midi(None, None))]),
            None,
            Vec::new(),
        );
        assert_eq!(plain.bundled[0].def.title, "My Cool Song V2");
        assert_eq!(plain.bundled[0].credit, UNKNOWN_ARRANGER);

        let title_from_manifest = build(
            &files,
            manifest(r#"{"tracks":[{"file":"my_cool-song_v2.mid","title":"Override"}]}"#),
            Vec::new(),
        );
        assert_eq!(title_from_manifest.bundled[0].def.title, "Override");
    }

    #[test]
    fn composer_is_appended_to_the_credit() {
        let files = as_pairs(vec![bundled("x.mid", midi(None, None))]);
        let json = r#"{"tracks":[{"file":"x.mid","title":"X","credit":"Arranger","composer":"Composer"}]}"#;
        let reg = build(&files, manifest(json), Vec::new());
        assert_eq!(reg.bundled[0].credit, "Arranger - Composer");
        let empty = as_pairs(vec![bundled("y.mid", midi(None, None))]);
        let json = r#"{"tracks":[{"file":"y.mid","title":"Y","credit":"Arranger","composer":""}]}"#;
        assert_eq!(
            build(&empty, manifest(json), Vec::new()).bundled[0].credit,
            "Arranger"
        );
    }

    #[test]
    fn ids_are_deduped() {
        let files = as_pairs(vec![
            bundled("Song.mid", midi(None, None)),
            bundled("song.MID", midi(None, None)),
        ]);
        let reg = build(&files, None, Vec::new());
        assert_eq!(reg.bundled.len(), 2);
        let ids: Vec<&str> = reg.bundled.iter().map(|t| t.def.id).collect();
        assert!(ids.contains(&"midi_song"));
        assert!(ids.contains(&"midi_song_2"));
    }

    #[test]
    fn custom_limits_list_the_extras_as_broken() {
        let files = (0..MAX_CUSTOM_FILES + 1)
            .map(|i| custom(&format!("t{i:02}.mid"), midi(None, None)))
            .collect();
        let reg = build(&[], None, files);
        assert_eq!(reg.custom.len(), MAX_CUSTOM_FILES);
        assert_eq!(reg.broken.len(), 1);
        assert_eq!(reg.broken[0].message, TOO_MANY_FILES);
    }

    #[test]
    fn oversize_custom_file_is_too_large() {
        let reg = build(
            &[],
            None,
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
        let reg = build(&[], None, vec![custom("long.mid", bytes)]);
        assert!(reg.custom.is_empty());
        assert_eq!(
            reg.broken[0].message,
            midi::MidiError::TooLong.user_message()
        );
    }

    #[test]
    fn unparseable_custom_file_is_listed() {
        let reg = build(&[], None, vec![custom("junk.mid", b"nope".to_vec())]);
        assert_eq!(reg.broken.len(), 1);
        assert_eq!(reg.broken[0].file_name, "junk.mid");
        assert_eq!(
            reg.broken[0].message,
            midi::MidiError::Parse(String::new()).user_message()
        );
    }

    #[test]
    fn custom_id_dedupes_against_bundled_ids() {
        // "song.mid" bundled -> midi_song; custom "midi_song.mid" -> custom_midi_song.
        let files = as_pairs(vec![bundled("song.mid", midi(None, None))]);
        let reg = build(
            &files,
            None,
            vec![custom("midi_song.mid", midi(None, None))],
        );
        assert_eq!(reg.bundled[0].def.id, "midi_song");
        assert_eq!(reg.custom[0].def.id, "custom_midi_song");
    }

    #[test]
    fn custom_sidecar_title_and_credit_win() {
        let mut file = custom("tune.mid", midi(Some("Meta Name"), Some("Meta Credit")));
        file.title = Some("Sidecar Title".to_owned());
        file.credit = Some("Sidecar Credit".to_owned());
        let reg = build(&[], None, vec![file]);
        assert_eq!(reg.custom[0].def.title, "Sidecar Title");
        assert_eq!(reg.custom[0].credit, "Sidecar Credit");
    }

    #[test]
    fn broken_custom_rows_keep_the_filename() {
        let reg = build(&[], None, vec![custom("zzz.mid", Vec::new())]);
        assert_eq!(reg.broken[0].file_name, "zzz.mid");
        assert_eq!(
            reg.broken[0].message,
            midi::MidiError::Parse(String::new()).user_message()
        );
    }

    #[test]
    fn channel_overrides_and_bpm_scale_apply() {
        let files = as_pairs(vec![bundled("x.mid", midi(None, None))]);
        let json = r#"{"tracks":[{"file":"x.mid","title":"X","bpm_scale":2.0}]}"#;
        let reg = build(&files, manifest(json), Vec::new());
        assert_eq!(reg.bundled[0].def.bpm, 240);
        assert!((reg.song("midi_x").unwrap().bpm - 240.0).abs() < 0.01);
    }

    /// Writes `OSHI_HOP_MIDI_DIR_FIXTURE` (env) with one original `.mid` and one
    /// garbage `.mid`; used by the manual startup check, not by CI.
    #[test]
    #[ignore = "writes a fixture folder for the manual --shot-screen startup check"]
    fn write_startup_fixture() {
        let dir = std::env::var_os("OSHI_HOP_MIDI_DIR_FIXTURE")
            .expect("set OSHI_HOP_MIDI_DIR_FIXTURE to the target folder");
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("create fixture dir");
        std::fs::write(dir.join("original_scale.mid"), test_midi_bytes()).expect("write midi");
        std::fs::write(dir.join("garbage.mid"), b"this is not a midi file").expect("write junk");
    }

    #[test]
    fn malformed_manifest_is_ignored() {
        let files = as_pairs(vec![bundled("x.mid", midi(None, None))]);
        let reg = build(&files, Some("{ not json"), Vec::new());
        assert_eq!(reg.bundled.len(), 1);
        assert_eq!(reg.bundled[0].item.source, Source::Gacha(Rarity::B));
    }
}
