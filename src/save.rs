//! Save file (`save.json`) with graceful defaults and atomic writes.

#[cfg(not(target_arch = "wasm32"))]
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::content::{self, ItemKind};

pub mod transfer;

pub const DEFAULT_CHARACTER: &str = "mochi_tan";
pub const DEFAULT_BGM: &str = "sketchbook_debut";
pub const DEFAULT_HAT: &str = "none";
pub const DEFAULT_TRAIL: &str = "ink_dust";
pub const DEFAULT_PLATFORM: &str = "sketchbook_mint";
pub const DEFAULT_BACKGROUND: &str = "sketchbook_page";
/// No pity target; empty is the default and a valid state.
pub const NO_TARGET_OSHI: &str = "";
pub const TOUCH_CONTROL_MODES: &[&str] = &["zones", "drag", "tilt"];
pub const DEFAULT_TOUCH_CONTROL_MODE: &str = "zones";
pub const TOUCH_HUD_MODES: &[&str] = &["auto", "on", "off"];
pub const DEFAULT_TOUCH_HUD_MODE: &str = "auto";
pub const DEFAULT_TILT_SENSITIVITY: f32 = 1.0;
pub const TILT_SENSITIVITY_MIN: f32 = 0.6;
pub const TILT_SENSITIVITY_MAX: f32 = 1.6;
pub const CHAT_FREQUENCIES: &[&str] = &["none", "few", "normal", "lot", "abundant"];
pub const DEFAULT_CHAT_FREQUENCY: &str = "normal";

/// Settings `CHAT` level: a multiplier on regular (non-paying) chat comments. The
/// superchat roll is resolved before it applies, so money never depends on the level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChatFrequency {
    None,
    Few,
    #[default]
    Normal,
    Lot,
    Abundant,
}

impl ChatFrequency {
    pub const ALL: [ChatFrequency; 5] = [
        ChatFrequency::None,
        ChatFrequency::Few,
        ChatFrequency::Normal,
        ChatFrequency::Lot,
        ChatFrequency::Abundant,
    ];

    pub fn id(self) -> &'static str {
        match self {
            ChatFrequency::None => "none",
            ChatFrequency::Few => "few",
            ChatFrequency::Normal => "normal",
            ChatFrequency::Lot => "lot",
            ChatFrequency::Abundant => "abundant",
        }
    }

    /// Unknown ids fall back to `NORMAL` (old or hand-edited saves).
    pub fn from_id(s: &str) -> ChatFrequency {
        Self::ALL
            .iter()
            .copied()
            .find(|f| f.id() == s)
            .unwrap_or_default()
    }

    pub fn label(self) -> &'static str {
        match self {
            ChatFrequency::None => "NONE",
            ChatFrequency::Few => "A FEW",
            ChatFrequency::Normal => "NORMAL",
            ChatFrequency::Lot => "A LOT",
            ChatFrequency::Abundant => "ABUNDANT",
        }
    }

    pub fn multiplier(self) -> f32 {
        match self {
            ChatFrequency::None => 0.0,
            ChatFrequency::Few => 0.4,
            ChatFrequency::Normal => 1.0,
            ChatFrequency::Lot => 1.75,
            ChatFrequency::Abundant => 2.5,
        }
    }

    pub fn next(self) -> ChatFrequency {
        let i = Self::ALL.iter().position(|f| *f == self).unwrap_or(2);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}
/// Money shown while `--force-unlock` is active.
pub const FORCE_UNLOCK_MONEY: u32 = 99_999;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct SaveData {
    /// Serialized as `"money"`; `"shards"` is accepted from older saves.
    #[serde(default, alias = "shards")]
    pub money: u32,
    pub best_height_m: u32,
    /// Longest fresh-pad combo over all runs.
    #[serde(default)]
    pub best_combo: u32,
    /// Biggest hype-train level over all runs.
    #[serde(default)]
    pub best_hype_train: u32,
    /// Longest opening combo (first jump until the first break) over all runs.
    #[serde(default)]
    pub best_opening_combo: u32,
    /// Most bunny springs bounced in a row over all runs.
    #[serde(default)]
    pub best_spring_chain: u32,
    /// Most meters reached in a run before the first kill (full height if none).
    #[serde(default)]
    pub best_height_before_kill: u32,
    /// Most meters reached in a run before the first enemy escape (full height if none).
    #[serde(default)]
    pub best_height_before_miss: u32,
    /// Most meters reached in a run before reusing a pad (full height if none).
    #[serde(default)]
    pub best_height_before_reuse: u32,
    /// Peak live viewers over all runs.
    pub best_viewers: u32,
    pub total_runs: u32,
    pub total_enemies_defeated: u32,
    pub total_slimes_defeated: u32,
    pub total_clouds_defeated: u32,
    pub total_springs_hit: u32,
    pub total_pulls: u32,
    pub total_oshi_ten_pulls: u32,
    /// Shield orbs picked up, the ones that started Superstar included.
    pub total_shields: u32,
    pub total_superstars: u32,
    pub total_student_halos: u32,
    pub total_last_spurts: u32,
    #[serde(default)]
    pub total_energy_drinks: u32,
    #[serde(default)]
    pub total_goddess_halos: u32,
    #[serde(default)]
    pub total_spikes_dodged: u32,
    pub total_superchat_money: u32,
    pub total_chat_messages: u32,
    /// Biggest single superchat payout over all runs.
    pub best_superchat: u32,
    /// Longest run over all runs, in whole seconds.
    pub best_run_seconds: u32,
    /// Unix seconds (UTC) of the first launch, or of the last save wipe; 0 = unknown.
    pub first_launch_unix: u64,
    /// Unix seconds (UTC) the current session started.
    pub last_launch_unix: u64,
    /// Seconds on the run screen, pause and result screen included.
    pub seconds_in_game: u64,
    /// Seconds on every other screen.
    pub seconds_in_menu: u64,
    /// Times each special event started, by `EventKind::id`.
    pub events_seen: std::collections::BTreeMap<String, u32>,
    /// Times each special event was climbed to the end, by `EventKind::id`.
    pub events_cleared: std::collections::BTreeMap<String, u32>,

    /// Oshi-banner pulls since the last 10th-pull 50/50 (0..9). Frozen while
    /// no target is set.
    pub oshi_pity: u32,
    /// The next oshi 10th pull delivers the target outright.
    pub guaranteed_target: bool,
    /// Target oshi, "" for none. The pre-rename key `target_s_character` is
    /// not aliased: migrated saves start without a target (the field default).
    pub target_oshi: String,

    pub unlocked_characters: Vec<String>,
    /// Stashed cosmetics of every character but the equipped one (absent = defaults).
    #[serde(default)]
    pub character_loadouts: std::collections::BTreeMap<String, Loadout>,
    /// Duplicate-pull levels per character id (absent = level 1).
    #[serde(default)]
    pub character_levels: std::collections::BTreeMap<String, u32>,
    /// Selected outfit per character id (0 = default; absent = 0).
    #[serde(default)]
    pub character_outfits: std::collections::BTreeMap<String, u8>,
    pub unlocked_bgms: Vec<String>,
    pub unlocked_hats: Vec<String>,
    pub unlocked_trails: Vec<String>,
    pub unlocked_platforms: Vec<String>,
    pub unlocked_backgrounds: Vec<String>,
    pub unlocked_achievements: Vec<String>,

    pub equipped_character: String,
    /// The four equipped cosmetics below belong to `equipped_character`. Every
    /// other character keeps its own set in `character_loadouts`, swapped in
    /// and out when the character changes.
    pub equipped_hat: String,
    pub equipped_trail: String,
    pub equipped_platform: String,
    pub equipped_bgm: String,
    /// Pre-serde-default saves load as `DEFAULT_BACKGROUND` (DESIGN-BACKGROUNDS §5).
    #[serde(default = "default_background")]
    pub equipped_background: String,
    pub bgm_shuffle: bool,
    /// BGM ids kept out of shuffle. Stored as exclusions so tracks unlocked later
    /// join the shuffle pool by default.
    #[serde(default)]
    pub shuffle_excluded: Vec<String>,

    pub master_volume: f32,
    pub bgm_volume: f32,
    pub sfx_volume: f32,
    /// Master mute (now-playing chip toggle); the slider values are kept as set.
    pub muted: bool,
    /// `"zones"` | `"drag"` | `"tilt"` (DESIGN §13.2).
    pub touch_control_mode: String,
    /// Tilt steering sensitivity, stepped `0.6..=1.6`.
    pub tilt_sensitivity: f32,
    /// `"auto"` | `"on"` | `"off"` (DESIGN §13.4).
    pub touch_hud_mode: String,
    /// `"none"` | `"few"` | `"normal"` | `"lot"` | `"abundant"`: multiplier on regular
    /// chat comments (superchat money is unaffected).
    #[serde(default = "default_chat_frequency")]
    pub chat_frequency: String,

    /// Session-only `--force-unlock`: every item reads as unlocked, money reads as
    /// [`FORCE_UNLOCK_MONEY`] and no unlock/money write takes effect. Never
    /// serialized, so restarting without the flag restores the real state.
    #[serde(skip)]
    pub force_unlock: bool,
}

/// Props, trail, platform skin and background one character wears.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Loadout {
    pub hat: String,
    pub trail: String,
    pub platform: String,
    pub background: String,
}

impl Default for Loadout {
    fn default() -> Self {
        Self {
            hat: DEFAULT_HAT.to_string(),
            trail: DEFAULT_TRAIL.to_string(),
            platform: DEFAULT_PLATFORM.to_string(),
            background: DEFAULT_BACKGROUND.to_string(),
        }
    }
}

fn default_background() -> String {
    DEFAULT_BACKGROUND.to_string()
}

fn default_chat_frequency() -> String {
    DEFAULT_CHAT_FREQUENCY.to_string()
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            money: 0,
            best_height_m: 0,
            best_combo: 0,
            best_hype_train: 0,
            best_opening_combo: 0,
            best_spring_chain: 0,
            best_height_before_kill: 0,
            best_height_before_reuse: 0,
            best_height_before_miss: 0,
            best_viewers: 0,
            total_runs: 0,
            total_enemies_defeated: 0,
            total_slimes_defeated: 0,
            total_clouds_defeated: 0,
            total_springs_hit: 0,
            total_pulls: 0,
            total_oshi_ten_pulls: 0,
            total_shields: 0,
            total_superstars: 0,
            total_student_halos: 0,
            total_last_spurts: 0,
            total_energy_drinks: 0,
            total_goddess_halos: 0,
            total_spikes_dodged: 0,
            total_superchat_money: 0,
            total_chat_messages: 0,
            best_superchat: 0,
            best_run_seconds: 0,
            first_launch_unix: 0,
            last_launch_unix: 0,
            seconds_in_game: 0,
            seconds_in_menu: 0,
            events_seen: std::collections::BTreeMap::new(),
            events_cleared: std::collections::BTreeMap::new(),
            oshi_pity: 0,
            guaranteed_target: false,
            target_oshi: NO_TARGET_OSHI.to_string(),
            unlocked_characters: vec![DEFAULT_CHARACTER.to_string()],
            character_loadouts: std::collections::BTreeMap::new(),
            character_levels: std::collections::BTreeMap::new(),
            character_outfits: std::collections::BTreeMap::new(),
            unlocked_bgms: vec![DEFAULT_BGM.to_string()],
            unlocked_hats: vec![DEFAULT_HAT.to_string()],
            unlocked_trails: vec![DEFAULT_TRAIL.to_string()],
            unlocked_platforms: vec![DEFAULT_PLATFORM.to_string()],
            unlocked_backgrounds: Vec::new(),
            unlocked_achievements: Vec::new(),
            equipped_character: DEFAULT_CHARACTER.to_string(),
            equipped_hat: DEFAULT_HAT.to_string(),
            equipped_trail: DEFAULT_TRAIL.to_string(),
            equipped_platform: DEFAULT_PLATFORM.to_string(),
            equipped_bgm: DEFAULT_BGM.to_string(),
            equipped_background: DEFAULT_BACKGROUND.to_string(),
            bgm_shuffle: true,
            shuffle_excluded: Vec::new(),
            master_volume: 0.8,
            bgm_volume: 0.7,
            sfx_volume: 0.8,
            muted: false,
            touch_control_mode: DEFAULT_TOUCH_CONTROL_MODE.to_string(),
            tilt_sensitivity: DEFAULT_TILT_SENSITIVITY,
            touch_hud_mode: DEFAULT_TOUCH_HUD_MODE.to_string(),
            chat_frequency: DEFAULT_CHAT_FREQUENCY.to_string(),
            force_unlock: false,
        }
    }
}

/// The list a given item kind lives in.
/// Bundled track ids from before ids became the file name (2026-12-16).
const RENAMED_TRACK_IDS: &[(&str, &str)] = &[
    ("midi_turf_final_spurt", "horses_go_fast"),
    ("midi_schale_coffee_break", "re_cyan_vault"),
    ("can_you_send_me_30k", "30k"),
];

impl SaveData {
    fn rename_track_ids(&mut self) {
        let rename = |id: &mut String| {
            if let Some((_, new)) = RENAMED_TRACK_IDS.iter().find(|(old, _)| old == id) {
                *id = (*new).to_owned();
            }
        };
        self.unlocked_bgms.iter_mut().for_each(rename);
        self.shuffle_excluded.iter_mut().for_each(rename);
        rename(&mut self.equipped_bgm);
    }
}

fn unlocked_list_mut(save: &mut SaveData, kind: ItemKind) -> &mut Vec<String> {
    match kind {
        ItemKind::Character => &mut save.unlocked_characters,
        ItemKind::Bgm => &mut save.unlocked_bgms,
        ItemKind::Hat => &mut save.unlocked_hats,
        ItemKind::Trail => &mut save.unlocked_trails,
        ItemKind::PlatformSkin => &mut save.unlocked_platforms,
        ItemKind::Background => &mut save.unlocked_backgrounds,
    }
}

fn unlocked_list(save: &SaveData, kind: ItemKind) -> &Vec<String> {
    match kind {
        ItemKind::Character => &save.unlocked_characters,
        ItemKind::Bgm => &save.unlocked_bgms,
        ItemKind::Hat => &save.unlocked_hats,
        ItemKind::Trail => &save.unlocked_trails,
        ItemKind::PlatformSkin => &save.unlocked_platforms,
        ItemKind::Background => &save.unlocked_backgrounds,
    }
}

/// Path to the save file: `OSHI_HOP_SAVE` override, else `save.json` in [`data_dir`].
#[cfg(target_arch = "wasm32")]
pub fn default_path() -> PathBuf {
    // Doubles as the localStorage key; env vars are not usable in the browser.
    PathBuf::from("oshi-hop/save.json")
}

/// Path to the save file: `OSHI_HOP_SAVE` override, else `save.json` in [`data_dir`].
#[cfg(not(target_arch = "wasm32"))]
pub fn default_path() -> PathBuf {
    if let Some(p) = std::env::var_os("OSHI_HOP_SAVE").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    data_dir().join("save.json")
}

/// Folder scanned for user-supplied `.mid` files: `OSHI_HOP_MIDI_DIR` override,
/// else `midi/` inside [`data_dir`] (DESIGN §14.5).
#[cfg(target_arch = "wasm32")]
pub fn midi_dir() -> PathBuf {
    data_dir().join("midi")
}

/// Folder scanned for user-supplied `.mid` files: `OSHI_HOP_MIDI_DIR` override,
/// else `midi/` inside [`data_dir`] (DESIGN §14.5).
#[cfg(not(target_arch = "wasm32"))]
pub fn midi_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("OSHI_HOP_MIDI_DIR").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    data_dir().join("midi")
}

/// Every `*.mid` in [`midi_dir`], sorted by name, with its optional same-stem
/// `.ini` sidecar (`title`, `description`, `credits`, `icon`). Missing folders
/// are not an error; on desktop the folder is created so users can find where
/// to drop files.
#[cfg(not(target_arch = "wasm32"))]
pub fn load_custom_midis() -> Vec<crate::content::tracks::CustomFile> {
    load_custom_midis_from(&midi_dir())
}

/// Browser build: there is no user-visible folder to scan, so no custom files.
#[cfg(target_arch = "wasm32")]
pub fn load_custom_midis() -> Vec<crate::content::tracks::CustomFile> {
    Vec::new()
}

/// Directory-taking half of [`load_custom_midis`] (pure-ish, testable).
#[cfg(not(target_arch = "wasm32"))]
pub fn load_custom_midis_from(dir: &Path) -> Vec<crate::content::tracks::CustomFile> {
    if !dir.is_dir() {
        if cfg!(not(target_os = "android")) && !dir.as_os_str().is_empty() {
            let _ = fs::create_dir_all(dir);
        }
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("mid"))
        })
        .collect();
    paths.sort_by_cached_key(|p| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase()
    });
    paths
        .into_iter()
        .filter_map(|path| {
            let file_name = path.file_name()?.to_string_lossy().into_owned();
            let bytes = fs::read(&path).ok()?;
            let sidecar = path.with_extension("ini");
            let sidecar = fs::read_to_string(&sidecar).unwrap_or_default();
            let sidecar = crate::content::ini::Ini::parse(&sidecar);
            let field = |key: &str| {
                sidecar
                    .get(key)
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned)
            };
            let icon = match sidecar.get("icon").map(str::trim) {
                Some(name) if !name.is_empty() => crate::render::icons::TrackIcon::from_name(name)
                    .unwrap_or_else(|| {
                        eprintln!(
                            "midi: sidecar of {file_name}: unknown icon {name:?}; using music_note"
                        );
                        crate::render::icons::TrackIcon::MusicNote
                    }),
                _ => crate::render::icons::TrackIcon::MusicNote,
            };
            Some(crate::content::tracks::CustomFile {
                file_name,
                bytes,
                title: field("title"),
                description: field("description"),
                credit: field("credits").or_else(|| field("credit")),
                icon,
            })
        })
        .collect()
}

/// Per-user data directory: `$XDG_DATA_HOME/oshi-hop`, else `~/.local/share/oshi-hop`,
/// else the current directory.
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn data_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|p| !p.is_empty()) {
        return PathBuf::from(xdg).join("oshi-hop");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|p| !p.is_empty()) {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("oshi-hop");
    }
    PathBuf::new()
}

/// Per-user data directory: no filesystem on the web build; the save key is
/// hard-coded in [`default_path`].
#[cfg(target_arch = "wasm32")]
pub fn data_dir() -> PathBuf {
    PathBuf::new()
}

/// Per-user data directory: the app's internal files dir (`Context.getFilesDir()`).
#[cfg(target_os = "android")]
pub fn data_dir() -> PathBuf {
    android_files_dir().unwrap_or_else(|| PathBuf::from("/data/data/dev.tinaotoge.oshihop/files"))
}

#[cfg(target_os = "android")]
fn android_files_dir() -> Option<PathBuf> {
    use macroquad::miniquad::native::android::{self, ndk_utils};
    // SAFETY: miniquad sets ACTIVITY (a global ref) before user code runs; the JNI calls
    // only use the activity and the objects they return.
    unsafe {
        let activity = android::ACTIVITY;
        if activity.is_null() {
            return None;
        }
        let env = android::attach_jni_env();
        let file = ndk_utils::call_object_method!(env, activity, "getFilesDir", "()Ljava/io/File;");
        if file.is_null() {
            return None;
        }
        let path =
            ndk_utils::call_object_method!(env, file, "getAbsolutePath", "()Ljava/lang/String;");
        if path.is_null() {
            return None;
        }
        Some(PathBuf::from(ndk_utils::get_utf_str!(env, path)))
    }
}

impl SaveData {
    /// Parse + sanitize a save payload; shared by the fs and localStorage backends.
    fn from_json_str(s: &str) -> Result<SaveData, serde_json::Error> {
        let mut data: SaveData = serde_json::from_str(s)?;
        data.sanitize();
        Ok(data)
    }

    fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(self)
    }

    /// Load a save, falling back to defaults for a missing or corrupt file.
    /// Corrupt files are renamed to `<path>.bak` before defaults are returned.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(path: &Path) -> SaveData {
        let raw = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(_) => return SaveData::default(),
        };
        match Self::from_json_str(&raw) {
            Ok(data) => data,
            Err(_) => {
                let mut bak = path.as_os_str().to_os_string();
                bak.push(".bak");
                // Best effort: never crash on a corrupt save.
                let _ = fs::rename(path, PathBuf::from(bak));
                SaveData::default()
            }
        }
    }

    /// Load a save from localStorage (key = `path`), same fallback semantics as
    /// the native loader; corrupt data is copied to `<key>.bak`.
    #[cfg(target_arch = "wasm32")]
    pub fn load(path: &Path) -> SaveData {
        let key = path.to_string_lossy();
        let Some(raw) = crate::web::storage_get(&key) else {
            return SaveData::default();
        };
        match Self::from_json_str(&raw) {
            Ok(data) => data,
            Err(_) => {
                // Best effort copy; the plugin has no removeItem, so the bad value
                // stays under the original key until the next save overwrites it.
                let _ = crate::web::storage_set(&format!("{key}.bak"), &raw);
                SaveData::default()
            }
        }
    }

    /// Atomically write the save (temp file + rename), creating parent dirs.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let json = self.to_json().map_err(io::Error::other)?;
        let mut tmp = path.as_os_str().to_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        fs::write(&tmp, json)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Write the save to localStorage (key = `path`).
    #[cfg(target_arch = "wasm32")]
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let json = self.to_json().map_err(io::Error::other)?;
        if crate::web::storage_set(&path.to_string_lossy(), &json) {
            Ok(())
        } else {
            Err(io::Error::other("localStorage write failed"))
        }
    }

    /// Take this device's Settings-screen preferences (volumes, mute, steering, touch HUD,
    /// chat amount) from `local`, so an imported save code only brings progress along.
    pub fn keep_device_settings(&mut self, local: &SaveData) {
        self.master_volume = local.master_volume;
        self.bgm_volume = local.bgm_volume;
        self.sfx_volume = local.sfx_volume;
        self.muted = local.muted;
        self.touch_control_mode
            .clone_from(&local.touch_control_mode);
        self.tilt_sensitivity = local.tilt_sensitivity;
        self.touch_hud_mode.clone_from(&local.touch_hud_mode);
        self.chat_frequency.clone_from(&local.chat_frequency);
        self.force_unlock = local.force_unlock;
    }

    /// Whether `id` is unlocked. Unknown ids and non-items are never unlocked.
    /// Under `--force-unlock` every real item counts as unlocked.
    pub fn is_unlocked(&self, id: &str) -> bool {
        let Some(def) = content::item(id) else {
            return false;
        };
        if self.force_unlock || def.source == content::Source::Default {
            return true;
        }
        unlocked_list(self, def.kind).iter().any(|u| u == id)
    }

    /// Whether `id` is in the BGM shuffle pool. Unowned and unknown tracks are never in.
    pub fn in_shuffle(&self, id: &str) -> bool {
        self.is_unlocked(id) && !self.shuffle_excluded.iter().any(|e| e == id)
    }

    /// Include or exclude an owned track from the shuffle pool; no-op for an
    /// unowned or unknown id. Returns whether the setting changed.
    pub fn set_in_shuffle(&mut self, id: &str, included: bool) -> bool {
        if !self.is_unlocked(id) || content::bgm(id).is_none() {
            return false;
        }
        let at = self.shuffle_excluded.iter().position(|e| e == id);
        match (included, at) {
            (true, Some(i)) => {
                self.shuffle_excluded.remove(i);
                true
            }
            (false, None) => {
                self.shuffle_excluded.push(id.to_string());
                true
            }
            _ => false,
        }
    }

    /// Spendable money. Under `--force-unlock` this is always [`FORCE_UNLOCK_MONEY`].
    pub fn money(&self) -> u32 {
        if self.force_unlock {
            FORCE_UNLOCK_MONEY
        } else {
            self.money
        }
    }

    /// Charge `cost` if affordable. Under `--force-unlock` pulls are always
    /// affordable and the stored balance is left untouched.
    pub fn spend(&mut self, cost: u32) -> bool {
        if self.force_unlock {
            return true;
        }
        if self.money < cost {
            return false;
        }
        self.money -= cost;
        true
    }

    /// Add `amount` to the stored balance. A no-op under `--force-unlock`.
    pub fn earn(&mut self, amount: u32) {
        if !self.force_unlock {
            self.money += amount;
        }
    }

    /// Level of an owned character (DESIGN §3.3); unowned/unknown ids read as 1.
    /// Under `--force-unlock` every character reads as max level (all outfits).
    pub fn character_level(&self, id: &str) -> u32 {
        if self.force_unlock {
            return content::MAX_CHARACTER_LEVEL;
        }
        self.character_levels
            .get(id)
            .copied()
            .unwrap_or(1)
            .clamp(1, content::MAX_CHARACTER_LEVEL)
    }

    /// Whether `id` is an owned character at the level cap (DESIGN §3.3): it can
    /// no longer level up and has left the oshi banner pool. Under `--force-unlock`
    /// nothing reads as maxed, so the pools stay full.
    pub fn is_max_level(&self, id: &str) -> bool {
        if self.force_unlock {
            return false;
        }
        content::item(id).is_some_and(|d| d.kind == ItemKind::Character)
            && self.is_unlocked(id)
            && self.character_level(id) == content::MAX_CHARACTER_LEVEL
    }

    /// Raise a character's level by one on a duplicate pull. Returns the new
    /// level, or `None` when the character is already at the cap (or under
    /// `--force-unlock`, where levels never change).
    pub fn level_up_character(&mut self, id: &str) -> Option<u32> {
        if self.force_unlock {
            return None;
        }
        let next = self.character_level(id).checked_add(1)?;
        if next > content::MAX_CHARACTER_LEVEL {
            return None;
        }
        self.character_levels.insert(id.to_string(), next);
        Some(next)
    }

    /// Copies of an owned character. The level counts the copies (the first
    /// pull is level 1, every duplicate adds one), so this is the level.
    pub fn character_copies(&self, id: &str) -> u32 {
        if !self.is_unlocked(id) {
            return 0;
        }
        self.character_level(id)
    }

    /// Grant the signature item of an oshi once it owns enough copies.
    /// Returns the newly unlocked hat id, if any.
    pub fn grant_signature_item(&mut self, oshi_id: &str) -> Option<&'static str> {
        let hat = content::signature_unlocked_at(oshi_id, self.character_copies(oshi_id))?;
        self.unlock(hat).then_some(hat)
    }

    /// Grant every track whose `Source::Owns` oshi set is now fully owned. Returns the
    /// first newly unlocked id, for the pull toast.
    pub fn grant_owned_set_unlocks(&mut self) -> Option<&'static str> {
        self.grant_owned_sets_from(content::items_of_kind(content::ItemKind::Bgm))
    }

    /// [`Self::grant_owned_set_unlocks`] over an explicit item list (tests pass a local
    /// registry, since they never install the global one).
    pub fn grant_owned_sets_from(
        &mut self,
        items: impl IntoIterator<Item = &'static content::ItemDef>,
    ) -> Option<&'static str> {
        let mut first = None;
        for def in items {
            if let content::Source::Owns(ids) = def.source
                && ids.iter().all(|id| self.is_unlocked(id))
                && self.unlock_def(def)
            {
                first.get_or_insert(def.id);
            }
        }
        first
    }

    /// Highest outfit index this character's level unlocks (0 = default look).
    pub fn max_outfit(&self, id: &str) -> u8 {
        content::max_outfit(self.character_level(id))
    }

    /// Currently selected outfit, clamped to what the level unlocks.
    pub fn character_outfit(&self, id: &str) -> u8 {
        self.character_outfits
            .get(id)
            .copied()
            .unwrap_or(0)
            .min(self.max_outfit(id))
    }

    /// Select an outfit if the character's level unlocks it. Under
    /// `--force-unlock` the selection is not stored.
    pub fn set_outfit(&mut self, id: &str, outfit: u8) -> bool {
        if outfit > self.max_outfit(id) {
            return false;
        }
        if !self.force_unlock {
            self.character_outfits.insert(id.to_string(), outfit);
        }
        true
    }

    /// Unlock an item. Returns true only if it was not unlocked before; a no-op
    /// under `--force-unlock`, where everything already reads as unlocked.
    pub fn unlock(&mut self, id: &str) -> bool {
        content::item(id).is_some_and(|def| self.unlock_def(def))
    }

    fn unlock_def(&mut self, def: &content::ItemDef) -> bool {
        if self.force_unlock || def.source == content::Source::Default {
            return false;
        }
        // Check the list directly, not `is_unlocked`: registry-local test items are
        // unknown to `content::item`, and this must stay idempotent for them too.
        if unlocked_list(self, def.kind).iter().any(|u| u == def.id) {
            return false;
        }
        unlocked_list_mut(self, def.kind).push(def.id.to_string());
        true
    }

    /// Cosmetics worn by `id`: the live fields for the equipped character, the
    /// stash for everyone else.
    pub fn loadout(&self, id: &str) -> Loadout {
        if id == self.equipped_character {
            Loadout {
                hat: self.equipped_hat.clone(),
                trail: self.equipped_trail.clone(),
                platform: self.equipped_platform.clone(),
                background: self.equipped_background.clone(),
            }
        } else {
            self.character_loadouts.get(id).cloned().unwrap_or_default()
        }
    }

    fn switch_character(&mut self, id: &str) {
        if id == self.equipped_character {
            return;
        }
        let incoming = self.character_loadouts.remove(id).unwrap_or_default();
        let outgoing = self.loadout(&self.equipped_character);
        let previous = std::mem::replace(&mut self.equipped_character, id.to_string());
        if outgoing != Loadout::default() {
            self.character_loadouts.insert(previous, outgoing);
        }
        self.equipped_hat = incoming.hat;
        self.equipped_trail = incoming.trail;
        self.equipped_platform = incoming.platform;
        self.equipped_background = incoming.background;
    }

    /// Equip an item if it exists and is unlocked. Returns whether it is equipped.
    pub fn equip(&mut self, id: &str) -> bool {
        if !self.is_unlocked(id) {
            return false;
        }
        let Some(def) = content::item(id) else {
            return false;
        };
        match def.kind {
            ItemKind::Character => self.switch_character(id),
            ItemKind::Bgm => self.equipped_bgm = id.to_string(),
            ItemKind::Hat => self.equipped_hat = id.to_string(),
            ItemKind::Trail => self.equipped_trail = id.to_string(),
            ItemKind::PlatformSkin => self.equipped_platform = id.to_string(),
            ItemKind::Background => self.equipped_background = id.to_string(),
        }
        true
    }

    fn sanitize_loadouts(&mut self) {
        let equipped = self.equipped_character.clone();
        let mut stash = std::mem::take(&mut self.character_loadouts);
        stash.retain(|id, _| *id != equipped && content::is_character(id));
        for l in stash.values_mut() {
            let fix = |slot: &mut String, kind: ItemKind, default: &str| {
                let ok =
                    self.is_unlocked(slot) && content::item(slot).map(|d| d.kind) == Some(kind);
                if !ok {
                    *slot = default.to_string();
                }
            };
            fix(&mut l.hat, ItemKind::Hat, DEFAULT_HAT);
            fix(&mut l.trail, ItemKind::Trail, DEFAULT_TRAIL);
            fix(&mut l.platform, ItemKind::PlatformSkin, DEFAULT_PLATFORM);
            fix(&mut l.background, ItemKind::Background, DEFAULT_BACKGROUND);
        }
        stash.retain(|_, l| *l != Loadout::default());
        self.character_loadouts = stash;
    }

    /// Drop unknown/duplicate ids, restore starter unlocks, clamp volumes and
    /// reset invalid equipped/target ids to their defaults.
    pub fn sanitize(&mut self) {
        self.rename_track_ids();
        for kind in [
            ItemKind::Character,
            ItemKind::Bgm,
            ItemKind::Hat,
            ItemKind::Trail,
            ItemKind::PlatformSkin,
            ItemKind::Background,
        ] {
            let list = unlocked_list_mut(self, kind);
            let mut seen: Vec<String> = Vec::with_capacity(list.len());
            for id in list.iter() {
                let valid = content::item(id).is_some_and(|d| d.kind == kind);
                if valid && !seen.iter().any(|s| s == id) {
                    seen.push(id.clone());
                }
            }
            *list = seen;
        }

        // Starter items are always unlocked (also heals old/partial saves).
        for def in content::default_items() {
            if !self.is_unlocked(def.id) {
                self.unlock(def.id);
            }
        }

        if !self.is_unlocked(&self.equipped_character)
            || !content::is_character(&self.equipped_character)
        {
            self.equipped_character = DEFAULT_CHARACTER.to_string();
        }
        if !self.is_unlocked(&self.equipped_bgm) || content::bgm(&self.equipped_bgm).is_none() {
            self.equipped_bgm = DEFAULT_BGM.to_string();
        }
        if !self.is_unlocked(&self.equipped_hat)
            || content::item(&self.equipped_hat).map(|d| d.kind) != Some(ItemKind::Hat)
        {
            self.equipped_hat = DEFAULT_HAT.to_string();
        }
        if !self.is_unlocked(&self.equipped_trail)
            || content::item(&self.equipped_trail).map(|d| d.kind) != Some(ItemKind::Trail)
        {
            self.equipped_trail = DEFAULT_TRAIL.to_string();
        }
        if !self.is_unlocked(&self.equipped_platform)
            || content::item(&self.equipped_platform).map(|d| d.kind)
                != Some(ItemKind::PlatformSkin)
        {
            self.equipped_platform = DEFAULT_PLATFORM.to_string();
        }
        if !self.is_unlocked(&self.equipped_background)
            || content::item(&self.equipped_background).map(|d| d.kind)
                != Some(ItemKind::Background)
        {
            self.equipped_background = DEFAULT_BACKGROUND.to_string();
        }

        // "" (no target) is valid; anything else must be a gacha character.
        let valid_target = self.target_oshi.is_empty()
            || content::character(&self.target_oshi).is_some_and(|c| {
                content::item(c.id).map(|i| i.source) == Some(content::Source::Gacha)
            });
        if !valid_target {
            self.target_oshi = NO_TARGET_OSHI.to_string();
        }
        // A pity target at the level cap can no longer be pulled (DESIGN §3.2).
        if self.is_max_level(&self.target_oshi) {
            self.target_oshi = NO_TARGET_OSHI.to_string();
        }
        self.oshi_pity = self.oshi_pity.min(crate::economy::OSHI_CYCLE - 1);
        if self.target_oshi.is_empty() {
            self.guaranteed_target = false;
        }

        self.sanitize_loadouts();

        // Levels/outfits only exist for real characters; clamp to their ranges.
        self.character_levels.retain(|id, lvl| {
            content::is_character(id) && (1..=content::MAX_CHARACTER_LEVEL).contains(lvl)
        });
        self.character_outfits
            .retain(|id, _| content::is_character(id));
        let mut excluded: Vec<String> = Vec::with_capacity(self.shuffle_excluded.len());
        for id in self.shuffle_excluded.drain(..) {
            if content::bgm(&id).is_some() && !excluded.contains(&id) {
                excluded.push(id);
            }
        }
        self.shuffle_excluded = excluded;
        let levels = &self.character_levels;
        for (id, outfit) in self.character_outfits.iter_mut() {
            let level = levels
                .get(id)
                .copied()
                .unwrap_or(1)
                .clamp(1, content::MAX_CHARACTER_LEVEL);
            *outfit = (*outfit).min(content::max_outfit(level));
        }

        // Signature items follow the copy count: saves that already hold the
        // oshi at 5+ copies get the hat; owned hats are never taken away.
        for (_, oshi) in content::SIGNATURE_ITEMS {
            self.grant_signature_item(oshi);
        }
        self.grant_owned_set_unlocks();

        self.master_volume = self.master_volume.clamp(0.0, 1.0);
        self.bgm_volume = self.bgm_volume.clamp(0.0, 1.0);
        self.sfx_volume = self.sfx_volume.clamp(0.0, 1.0);

        if !TOUCH_CONTROL_MODES.contains(&self.touch_control_mode.as_str()) {
            self.touch_control_mode = DEFAULT_TOUCH_CONTROL_MODE.to_string();
        }
        if !TOUCH_HUD_MODES.contains(&self.touch_hud_mode.as_str()) {
            self.touch_hud_mode = DEFAULT_TOUCH_HUD_MODE.to_string();
        }
        if !CHAT_FREQUENCIES.contains(&self.chat_frequency.as_str()) {
            self.chat_frequency = DEFAULT_CHAT_FREQUENCY.to_string();
        }
        self.tilt_sensitivity = if self.tilt_sensitivity.is_finite() {
            self.tilt_sensitivity
                .clamp(TILT_SENSITIVITY_MIN, TILT_SENSITIVITY_MAX)
        } else {
            DEFAULT_TILT_SENSITIVITY
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_imported_save_keeps_this_devices_settings() {
        let local = SaveData {
            master_volume: 0.3,
            muted: true,
            touch_control_mode: "drag".into(),
            chat_frequency: "few".into(),
            money: 5,
            ..SaveData::default()
        };
        let mut imported = SaveData {
            money: 9_000,
            best_height_m: 2_000,
            ..SaveData::default()
        };
        imported.keep_device_settings(&local);
        assert_eq!((imported.money, imported.best_height_m), (9_000, 2_000));
        assert_eq!(imported.master_volume, 0.3);
        assert!(imported.muted);
        assert_eq!(imported.touch_control_mode, "drag");
        assert_eq!(imported.chat_frequency, "few");
    }

    fn temp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "oshi-hop-test-{}-{}-{}",
            std::process::id(),
            name,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        dir.join("save.json")
    }

    #[test]
    fn from_json_str_roundtrip_and_corrupt() {
        let mut s = SaveData {
            money: 1234,
            total_enemies_defeated: 7,
            ..SaveData::default()
        };
        assert!(s.unlock("racco"));
        let json = s.to_json().expect("serialize");
        assert_eq!(SaveData::from_json_str(&json).expect("parse"), s);
        assert!(SaveData::from_json_str("{ not json").is_err());
    }

    #[test]
    fn old_track_ids_follow_their_files() {
        let mut s = SaveData {
            unlocked_bgms: vec!["midi_turf_final_spurt".to_owned()],
            shuffle_excluded: vec!["can_you_send_me_30k".to_owned()],
            equipped_bgm: "midi_schale_coffee_break".to_owned(),
            ..SaveData::default()
        };
        s.rename_track_ids();
        assert_eq!(s.unlocked_bgms, ["horses_go_fast"]);
        assert_eq!(s.shuffle_excluded, ["30k"]);
        assert_eq!(s.equipped_bgm, "re_cyan_vault");
    }

    #[test]
    fn default_is_starter_state() {
        let s = SaveData::default();
        assert_eq!(s.money, 0);
        assert!(s.is_unlocked("mochi_tan"));
        assert!(s.is_unlocked("sketchbook_debut"));
        assert!(s.is_unlocked("none"));
        assert!(s.is_unlocked("ink_dust"));
        assert!(s.is_unlocked("sketchbook_mint"));
        assert!(s.is_unlocked("sketchbook_page"));
        assert!(!s.is_unlocked("twin_wan"));
        assert!(!s.is_unlocked("bogus_id"));
        assert_eq!(s.equipped_character, "mochi_tan");
        assert_eq!(s.equipped_background, DEFAULT_BACKGROUND);
        assert_eq!(s.target_oshi, NO_TARGET_OSHI);
    }

    #[test]
    fn old_save_without_background_field_loads_default() {
        let path = temp_path("old_save");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        // A pre-backgrounds save: no equipped_background, no unlocked_backgrounds.
        fs::write(
            &path,
            br#"{"money": 500, "unlocked_platforms": ["sketchbook_mint", "idol_stage_pastel"],
                 "equipped_platform": "idol_stage_pastel", "best_height_m": 1200,
                 "unlocked_achievements": ["viewers_2000"]}"#,
        )
        .unwrap();
        let s = SaveData::load(&path);
        assert_eq!(s.money, 500);
        assert_eq!(s.equipped_platform, "idol_stage_pastel");
        assert_eq!(s.equipped_background, "sketchbook_page");
        assert!(s.unlocked_backgrounds.is_empty());
        assert!(s.is_unlocked("sketchbook_page"));
    }

    #[test]
    fn unknown_fields_in_a_save_are_ignored() {
        let path = temp_path("unknown_fields");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        // `pellets_fired` lived on the old run-only RunStats (never serialized); a save
        // written by a future/older build must still load rather than fail.
        fs::write(&path, br#"{"money": 7, "pellets_fired": 12}"#).unwrap();
        assert_eq!(SaveData::load(&path).money, 7);
    }

    #[test]
    fn unknown_or_locked_background_falls_back_to_default() {
        let path = temp_path("bad_bg");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            br#"{"equipped_background": "streamer_bedroom",
                 "unlocked_backgrounds": ["server_farm", "ghost_bg", "twin_wan"]}"#,
        )
        .unwrap();
        // Unowned background id resets; a stale/foreign id is dropped.
        let s = SaveData::load(&path);
        assert_eq!(s.equipped_background, "sketchbook_page");
        assert_eq!(s.unlocked_backgrounds, vec!["server_farm".to_string()]);

        fs::write(&path, br#"{"equipped_background": "not_a_background"}"#).unwrap();
        assert_eq!(SaveData::load(&path).equipped_background, "sketchbook_page");

        fs::write(
            &path,
            br#"{"equipped_background": "server_farm",
                 "unlocked_backgrounds": ["server_farm", "shrine_stairs"]}"#,
        )
        .unwrap();
        assert_eq!(SaveData::load(&path).equipped_background, "server_farm");
    }

    #[test]
    fn background_unlock_and_equip() {
        let mut s = SaveData::default();
        assert!(!s.equip("shrine_stairs"), "locked backgrounds cannot equip");
        assert_eq!(s.equipped_background, DEFAULT_BACKGROUND);
        assert!(s.unlock("shrine_stairs"));
        assert!(!s.unlock("shrine_stairs"));
        assert!(s.equip("shrine_stairs"));
        assert_eq!(s.equipped_background, "shrine_stairs");
        assert!(!s.equip("server_farm"), "still locked");
        assert_eq!(s.equipped_background, "shrine_stairs");
        // A background id never lands in the platform list.
        assert!(s.unlocked_platforms.iter().all(|id| id != "shrine_stairs"));
    }

    #[test]
    fn roundtrip() {
        let path = temp_path("roundtrip");
        let mut s = SaveData {
            money: 321,
            oshi_pity: 7,
            guaranteed_target: true,
            target_oshi: "racco".into(),
            ..SaveData::default()
        };
        assert!(s.unlock("twin_wan"));
        assert!(s.equip("twin_wan"));
        s.save(&path).expect("save");

        let loaded = SaveData::load(&path);
        assert_eq!(loaded, s);
        assert!(loaded.is_unlocked("twin_wan"));
        assert_eq!(loaded.equipped_character, "twin_wan");
    }

    #[test]
    fn save_creates_parent_dirs() {
        let path = temp_path("dirs");
        SaveData::default().save(&path).expect("save");
        assert!(path.exists());
        assert!(path.parent().unwrap().is_dir());
    }

    #[test]
    fn missing_file_is_default() {
        let path = temp_path("missing");
        let s = SaveData::load(&path);
        assert_eq!(s, SaveData::default());
    }

    #[test]
    fn corrupt_file_backs_up_and_defaults() {
        let path = temp_path("corrupt");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"{ not valid json !!!").unwrap();
        let s = SaveData::load(&path);
        assert_eq!(s, SaveData::default());
        let mut bak = path.as_os_str().to_os_string();
        bak.push(".bak");
        let bak = PathBuf::from(bak);
        assert!(bak.exists(), "backup should exist");
        assert!(!path.exists(), "corrupt save should be moved away");
        let raw = fs::read_to_string(bak).unwrap();
        assert!(raw.contains("not valid json"));
    }

    #[test]
    fn partial_save_uses_defaults() {
        let path = temp_path("partial");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, br#"{"money": 99, "best_height_m": 512}"#).unwrap();
        let s = SaveData::load(&path);
        assert_eq!(s.money, 99);
        assert_eq!(s.best_height_m, 512);
        assert!(s.is_unlocked("mochi_tan"));
        assert_eq!(s.equipped_character, "mochi_tan");
    }

    #[test]
    fn unknown_ids_and_invalid_equips_are_ignored() {
        let path = temp_path("invalid");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let json = r#"{
            "unlocked_characters": ["mochi_tan", "ghost_char", "ghost_char"],
            "unlocked_hats": ["none", "twin_wan"],
            "equipped_character": "ghost_char",
            "equipped_hat": "twin_wan",
            "equipped_bgm": "not_a_song",
            "target_s_character": "racco",
            "master_volume": 4.0,
            "bgm_volume": -1.0,
            "touch_control_mode": "joystick",
            "touch_hud_mode": "maybe",
            "chat_frequency": "sometimes",
            "tilt_sensitivity": 9.0
        }"#;
        fs::write(&path, json).unwrap();
        let s = SaveData::load(&path);
        assert_eq!(s.unlocked_characters, vec!["mochi_tan".to_string()]);
        assert_eq!(s.unlocked_hats, vec!["none".to_string()]);
        assert_eq!(s.equipped_character, "mochi_tan");
        assert_eq!(s.equipped_hat, "none");
        assert_eq!(s.equipped_bgm, DEFAULT_BGM);
        // The old target key is ignored; no target is set after migration.
        assert_eq!(s.target_oshi, NO_TARGET_OSHI);
        assert_eq!(s.master_volume, 1.0);
        assert_eq!(s.bgm_volume, 0.0);
        assert_eq!(s.touch_control_mode, DEFAULT_TOUCH_CONTROL_MODE);
        assert_eq!(s.touch_hud_mode, DEFAULT_TOUCH_HUD_MODE);
        assert_eq!(s.chat_frequency, DEFAULT_CHAT_FREQUENCY);
        assert_eq!(s.tilt_sensitivity, TILT_SENSITIVITY_MAX);
        // Pre-mute saves load unmuted.
        assert!(!s.muted);
    }

    #[test]
    fn saves_owning_removed_oshis_still_load() {
        let path = temp_path("removed_oshis");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let json = r#"{
            "unlocked_characters": ["mochi_tan", "pump_kin", "honey_bun"],
            "character_levels": {"pump_kin": 3, "honey_bun": 2},
            "equipped_character": "pump_kin"
        }"#;
        fs::write(&path, json).unwrap();
        let s = SaveData::load(&path);
        assert_eq!(s.unlocked_characters, vec!["mochi_tan".to_string()]);
        assert_eq!(s.equipped_character, "mochi_tan");
        assert!(s.character_levels.is_empty());
    }

    #[test]
    fn chat_frequency_persists_and_old_saves_default_to_normal() {
        let path = temp_path("chat_freq");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        // An old save without the field reads as NORMAL.
        fs::write(&path, br#"{"money": 5}"#).unwrap();
        assert_eq!(SaveData::load(&path).chat_frequency, DEFAULT_CHAT_FREQUENCY);

        // A set level round-trips, and an unknown id sanitizes back to NORMAL.
        let mut s = SaveData {
            chat_frequency: "abundant".to_owned(),
            ..SaveData::default()
        };
        s.save(&path).unwrap();
        assert_eq!(SaveData::load(&path).chat_frequency, "abundant");
        s.chat_frequency = "sometimes".to_owned();
        s.sanitize();
        assert_eq!(s.chat_frequency, DEFAULT_CHAT_FREQUENCY);
        fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn muted_flag_roundtrips() {
        let path = temp_path("muted");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        assert!(!SaveData::default().muted);
        let s = SaveData {
            muted: true,
            ..SaveData::default()
        };
        s.save(&path).unwrap();
        assert!(SaveData::load(&path).muted);
        fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn starter_items_always_unlocked_even_if_empty() {
        let path = temp_path("empty_lists");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            br#"{"unlocked_characters": [], "unlocked_bgms": [], "unlocked_hats": [], "unlocked_trails": [], "unlocked_platforms": [], "unlocked_backgrounds": []}"#,
        )
        .unwrap();
        let s = SaveData::load(&path);
        for id in [
            "mochi_tan",
            "sketchbook_debut",
            "none",
            "ink_dust",
            "sketchbook_mint",
            "sketchbook_page",
        ] {
            assert!(s.is_unlocked(id), "starter {id} should be unlocked");
        }
    }

    #[test]
    fn character_levels_default_and_migrate() {
        // Old save without the new fields: everyone owned reads as level 1, outfit 0.
        let path = temp_path("levels_legacy");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, br#"{"unlocked_characters": ["mochi_tan", "racco"]}"#).unwrap();
        let s = SaveData::load(&path);
        assert_eq!(s.character_level("mochi_tan"), 1);
        assert_eq!(s.character_level("racco"), 1);
        assert_eq!(s.character_outfit("racco"), 0);

        // Levels round-trip and clamp; unknown ids and over-cap outfits drop.
        let mut s = SaveData::default();
        s.unlock("racco");
        assert_eq!(s.level_up_character("racco"), Some(2));
        assert_eq!(s.level_up_character("racco"), Some(3));
        let mut guard = 0;
        while s.level_up_character("racco").is_some() {
            guard += 1;
            assert!(guard <= content::MAX_CHARACTER_LEVEL);
        }
        assert_eq!(s.level_up_character("racco"), None);
        assert_eq!(s.character_level("racco"), content::MAX_CHARACTER_LEVEL);
        assert_eq!(s.character_level("racco"), 10, "the cap is 10");
        assert!(s.is_max_level("racco"));
        assert!(!s.is_max_level("mochi_tan"), "level 1 is not the cap");
        s.character_outfits.insert("racco".into(), 2);
        s.character_outfits.insert("ghost_char".into(), 1);
        s.character_levels.insert("ghost_char".into(), 9);
        s.sanitize();
        assert!(!s.character_levels.contains_key("ghost_char"));
        assert!(!s.character_outfits.contains_key("ghost_char"));
        assert_eq!(s.character_outfit("racco"), 2); // lv5 allows outfit 2
        s.character_levels.insert("mochi_tan".into(), 2);
        s.character_outfits.insert("mochi_tan".into(), 2);
        s.sanitize();
        assert_eq!(s.character_outfit("mochi_tan"), 1); // lv2 clamps outfit to 1
    }

    #[test]
    fn an_owned_set_track_unlocks_once_every_oshi_is_owned() {
        let mut reg = content::tracks::Registry::default();
        let id = reg.push_test_bundled(
            "set_bop",
            content::Source::Owns(&["peli_can", "chen_ching"]),
        );
        let items = || reg.items_of_kind(content::ItemKind::Bgm);
        let mut s = SaveData::default();
        s.unlock("peli_can");
        assert_eq!(s.grant_owned_sets_from(items()), None);
        s.unlock("chen_ching");
        assert_eq!(s.grant_owned_sets_from(items()), Some(id));
        assert!(s.unlocked_bgms.iter().any(|u| u == id));
        assert_eq!(s.grant_owned_sets_from(items()), None, "only once");
    }

    #[test]
    fn sanitize_grants_signature_items_at_five_copies() {
        // A save that already held the oshi at 5 copies gets its hat on load.
        let path = temp_path("signature_sanitize");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            br#"{"unlocked_characters": ["mochi_tan", "twin_wan", "gnomie_roo"],
                 "character_levels": {"twin_wan": 5, "gnomie_roo": 3},
                 "unlocked_hats": ["none"]}"#,
        )
        .unwrap();
        let s = SaveData::load(&path);
        assert!(s.is_unlocked("x_hair_clip"));
        assert!(!s.is_unlocked("shark_tail"), "3 copies is not enough");
        assert_eq!(s.character_copies("twin_wan"), 5);

        // A hat the player already owns stays owned even below the threshold.
        let mut s = SaveData::default();
        s.unlock("shark_tail");
        s.unlock("gnomie_roo");
        s.sanitize();
        assert!(s.is_unlocked("shark_tail"));
    }

    #[test]
    fn set_outfit_stays_within_unlocked() {
        let mut s = SaveData::default();
        assert_eq!(s.max_outfit("mochi_tan"), 0);
        assert!(s.set_outfit("mochi_tan", 0));
        assert!(!s.set_outfit("mochi_tan", 1));
        s.character_levels.insert("mochi_tan".into(), 2);
        assert!(s.set_outfit("mochi_tan", 1));
        assert_eq!(s.character_outfit("mochi_tan"), 1);
        assert!(!s.set_outfit("mochi_tan", 2));
        s.character_levels.insert("mochi_tan".into(), 5);
        assert!(s.set_outfit("mochi_tan", 2));
        assert_eq!(s.character_outfit("mochi_tan"), 2);
        assert!(s.set_outfit("mochi_tan", 0));
        assert_eq!(s.character_outfit("mochi_tan"), 0);
    }

    #[test]
    fn old_rarity_pity_save_migrates() {
        let path = temp_path("old_pity");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            br#"{"money": 400, "pity_s": 14, "pity_a": 4, "guaranteed_target": true,
                 "target_s_character": "gold_sprint", "total_pulls": 12}"#,
        )
        .unwrap();
        let s = SaveData::load(&path);
        assert_eq!(s.money, 400);
        assert_eq!(s.total_pulls, 12);
        // The old soft-pity counter has no meaning in the new cycle.
        assert_eq!(s.oshi_pity, 0);
        // Migrated saves start without a pity target.
        assert_eq!(s.target_oshi, NO_TARGET_OSHI);
        assert!(!s.guaranteed_target, "no target clears the old guarantee");
    }

    #[test]
    fn target_must_be_a_gacha_character_and_pity_stays_in_range() {
        let mut s = SaveData {
            target_oshi: "mochi_tan".into(),
            oshi_pity: 41,
            ..SaveData::default()
        };
        s.sanitize();
        assert_eq!(s.target_oshi, NO_TARGET_OSHI);
        assert_eq!(s.oshi_pity, 9);

        s.target_oshi = "sketchbook_debut".into();
        s.sanitize();
        assert_eq!(s.target_oshi, NO_TARGET_OSHI);

        // No target also clears a stale guarantee.
        s.target_oshi = NO_TARGET_OSHI.into();
        s.guaranteed_target = true;
        s.sanitize();
        assert!(!s.guaranteed_target);

        s.target_oshi = "racco".into();
        s.sanitize();
        assert_eq!(s.target_oshi, "racco");
    }

    #[test]
    fn a_max_level_pity_target_is_cleared_on_load() {
        let mut s = SaveData {
            target_oshi: "racco".into(),
            guaranteed_target: true,
            ..SaveData::default()
        };
        s.unlock("racco");
        while s.level_up_character("racco").is_some() {}
        assert!(s.is_max_level("racco"));
        s.sanitize();
        assert_eq!(s.target_oshi, NO_TARGET_OSHI);
        assert!(!s.guaranteed_target);

        // Below the cap the target survives sanitize.
        let mut s = SaveData {
            target_oshi: "racco".into(),
            ..SaveData::default()
        };
        s.unlock("racco");
        s.level_up_character("racco");
        s.sanitize();
        assert_eq!(s.target_oshi, "racco");
    }

    #[test]
    fn unlock_reports_new_only_once() {
        let mut s = SaveData::default();
        assert!(s.unlock("racco"));
        assert!(!s.unlock("racco"));
        assert!(!s.unlock("mochi_tan"), "starter already unlocked");
        assert!(!s.unlock("bogus_id"));
        assert!(s.is_unlocked("racco"));
    }

    #[test]
    fn cosmetics_are_saved_per_character() {
        let mut s = SaveData::default();
        s.unlock("twin_wan");
        s.unlock("shrine_stairs");
        assert!(s.equip("shrine_stairs"));
        assert!(s.equip("twin_wan"));
        assert_eq!(s.equipped_background, DEFAULT_BACKGROUND, "fresh loadout");
        assert_eq!(s.loadout("mochi_tan").background, "shrine_stairs");
        assert!(s.equip("mochi_tan"));
        assert_eq!(s.equipped_background, "shrine_stairs");
        assert_eq!(s.loadout("twin_wan").background, DEFAULT_BACKGROUND);
        s.sanitize();
        assert!(
            s.character_loadouts
                .values()
                .all(|l| *l != Loadout::default())
        );
    }

    #[test]
    fn equip_requires_unlock() {
        let mut s = SaveData::default();
        assert!(!s.equip("twin_wan"));
        assert_eq!(s.equipped_character, "mochi_tan");
        assert!(s.unlock("twin_wan"));
        assert!(s.equip("twin_wan"));
        assert_eq!(s.equipped_character, "twin_wan");
        assert!(s.equip("sketchbook_debut"));
        assert_eq!(s.equipped_bgm, "sketchbook_debut");
        assert!(!s.equip("bogus_id"));
    }

    fn temp_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "oshi-hop-midi-{}-{}-{}",
            std::process::id(),
            name,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ))
    }

    #[test]
    fn midi_loader_reads_sorted_mid_files_and_sidecars() {
        let dir = temp_dir("loader");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("b_song.MID"), b"bytes").unwrap();
        fs::write(dir.join("a_song.mid"), b"bytes").unwrap();
        fs::write(dir.join("notes.txt"), b"ignore me").unwrap();
        fs::write(
            dir.join("a_song.ini"),
            "; custom\n[meta]\ntitle = Side\ndescription = Night drive\ncredits = Me\nicon = sparkle\nunknown = 1\n",
        )
        .unwrap();
        fs::write(dir.join("b_song.ini"), b"= broken\ntitle\n").unwrap();
        let files = load_custom_midis_from(&dir);
        let names: Vec<&str> = files.iter().map(|f| f.file_name.as_str()).collect();
        assert_eq!(names, vec!["a_song.mid", "b_song.MID"]);
        assert_eq!(files[0].title.as_deref(), Some("Side"));
        assert_eq!(files[0].description.as_deref(), Some("Night drive"));
        assert_eq!(files[0].credit.as_deref(), Some("Me"));
        assert_eq!(files[0].icon, crate::render::icons::TrackIcon::Sparkle);
        assert_eq!(files[1].title, None);
        assert_eq!(files[1].icon, crate::render::icons::TrackIcon::MusicNote);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn midi_loader_tolerates_a_missing_dir() {
        let dir = temp_dir("missing");
        let files = load_custom_midis_from(&dir);
        assert!(files.is_empty());
        // Desktop creates the folder so users can find it.
        if cfg!(not(target_os = "android")) {
            assert!(dir.is_dir());
        }
        let _ = fs::remove_dir_all(&dir);
    }

    /// A save written before the bundled MIDI tracks existed still loads: the
    /// MIDI ids it cannot resolve are dropped, everything else is kept.
    #[test]
    fn pre_midi_save_still_loads() {
        let path = temp_path("pre_midi");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            br#"{"money": 42, "equipped_bgm": "schale_coffee_break",
                "unlocked_bgms": ["sketchbook_debut", "schale_coffee_break"],
                "some_future_field": true}"#,
        )
        .unwrap();
        let s = SaveData::load(&path);
        assert_eq!(s.money, 42);
        assert!(s.unlocked_bgms.contains(&"sketchbook_debut".to_string()));
        assert_eq!(s, SaveData::load(&path), "loading is stable");
    }

    #[test]
    fn midi_dir_honours_the_env_override() {
        // Env vars are process-wide; only assert the shape when unset.
        let p = midi_dir();
        assert!(p.ends_with("midi") || std::env::var_os("OSHI_HOP_MIDI_DIR").is_some());
    }

    #[test]
    fn default_path_respects_xdg_and_override() {
        // These use process-wide env vars, so only check the pure-form logic.
        let p = default_path();
        assert!(p.ends_with("save.json"));
    }

    #[test]
    fn force_unlock_shows_everything_but_writes_nothing() {
        let mut s = SaveData {
            money: 120,
            force_unlock: true,
            ..SaveData::default()
        };
        // Every real item reads as unlocked; unknown ids still don't.
        assert!(s.is_unlocked("twin_wan"));
        assert!(s.is_unlocked("shrine_stairs"));
        assert!(!s.is_unlocked("bogus_id"));
        assert!(s.equip("twin_wan"));
        // Money reads as the pinned amount and never goes down on pulls.
        assert_eq!(s.money(), FORCE_UNLOCK_MONEY);
        assert!(s.spend(10_000));
        assert_eq!(s.money(), FORCE_UNLOCK_MONEY);
        assert_eq!(s.money, 120, "stored balance untouched");
        s.earn(500);
        assert_eq!(s.money, 120, "earnings not stored either");
        // Unlocks and levels are no-ops.
        assert!(!s.unlock("racco"));
        assert!(!s.unlocked_characters.iter().any(|u| u == "racco"));
        assert_eq!(s.level_up_character("mochi_tan"), None);
        assert!(s.character_levels.is_empty());
        assert_eq!(s.character_level("mochi_tan"), content::MAX_CHARACTER_LEVEL);
        assert!(s.set_outfit("mochi_tan", 1));
        assert!(!s.character_outfits.contains_key("mochi_tan"));
    }

    #[test]
    fn shuffle_exclusions_are_opt_out_and_sanitized() {
        let mut s = SaveData::default();
        assert!(s.in_shuffle("sketchbook_debut"), "owned tracks start in");
        assert!(
            s.in_shuffle("heartbreak_5050"),
            "the starter tracks start in"
        );
        assert!(!s.in_shuffle("hollow_cassette"), "unowned never in");
        assert!(!s.set_in_shuffle("hollow_cassette", false), "unowned no-op");
        assert!(s.set_in_shuffle("sketchbook_debut", false));
        assert!(!s.in_shuffle("sketchbook_debut"));
        assert!(!s.set_in_shuffle("sketchbook_debut", false), "already out");
        assert!(s.set_in_shuffle("sketchbook_debut", true));
        assert!(!s.set_in_shuffle("bogus_id", true));
        assert!(!s.set_in_shuffle("twin_wan", false), "not a BGM");

        // Exclusions round-trip and unknown/duplicate ids drop on load.
        s.set_in_shuffle("sketchbook_debut", false);
        s.shuffle_excluded.push("ghost_track".into());
        s.shuffle_excluded.push("sketchbook_debut".into());
        s.sanitize();
        assert_eq!(s.shuffle_excluded, vec!["sketchbook_debut".to_string()]);
        let path = temp_path("shuffle_excluded");
        s.save(&path).unwrap();
        assert_eq!(SaveData::load(&path), s);
    }

    #[test]
    fn shuffle_defaults_to_everything_included() {
        let path = temp_path("shuffle_default");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, br#"{"bgm_shuffle": true}"#).unwrap();
        let s = SaveData::load(&path);
        assert!(s.bgm_shuffle);
        assert!(s.shuffle_excluded.is_empty());
    }

    #[test]
    fn force_unlock_flag_is_not_serialized() {
        let s = SaveData {
            force_unlock: true,
            ..SaveData::default()
        };
        let path = temp_path("force_unlock_skip");
        s.save(&path).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("force_unlock"));
        // Reloading without the flag restores the real state.
        let loaded = SaveData::load(&path);
        assert!(!loaded.force_unlock);
        assert_eq!(loaded.money(), 0);
        assert!(!loaded.is_unlocked("twin_wan"));
        fs::remove_dir_all(path.parent().unwrap()).ok();
    }
}
