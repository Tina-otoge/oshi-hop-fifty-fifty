# PLAN — Doodle Jump clone (Rust + macroquad)

## !! OVERRIDE (2026-12-15) — read first; supersedes anything below that mentions SFML
- **Engine switched from SFML to `macroquad = "0.4"`** (user-approved) for ALL targets: Linux, Windows, macOS, Android.
  Ignore the "sfml 0.25.1 API facts" and "Android (decision)" sections below; `vendor/sfml` is abandoned (delete it).
- macroquad entry: binary `src/main.rs` has a plain `fn main()` that handles `--smoke` (headless, no window) and otherwise calls
  `macroquad::Window::from_config(window_conf(), slop_doodlejump::app::run())` (on Android use whatever entry macroquad requires,
  e.g. `#[macroquad::main]` under `cfg(target_os = "android")`). Window 480x800, resizable, high_dpi, title "OSHI HOP: 50/50".
- Rendering: macroquad shapes (`draw_circle`, `draw_rectangle`, `draw_triangle`, `draw_poly`, lines), `Camera2D` for the
  480x800 letterboxed logical space; fonts via `load_ttf_font_from_bytes(include_bytes!(..))`, `draw_text_ex`.
  `render.rs` API keeps the same intent as below but takes no `target` parameter (macroquad draws to the current camera).
  Colors are `macroquad::color::Color`.
- Input: `is_key_down/pressed`, `mouse_position`, `is_mouse_button_pressed`, `touches()` — DESIGN §13 (touch + mouse share tap logic).
- Audio: pure synth renders i16 samples → encode to in-memory WAV (`audio/wav.rs`) → `macroquad::audio::load_sound_from_bytes` (async)
  → `play_sound(&s, PlaySoundParams { looped, volume })`. Pre-render all SFX + BGMs at startup behind a loading screen (fast enough).
- **Music policy**: built-in BGMs are ORIGINAL compositions (DESIGN §4); the agents do not transcribe copyrighted songs themselves.
  Real vtuber/gacha OST arrangements come in as **user-supplied MIDI files** played through the chiptune synth, as first-class content:
  - Bundled: every `assets/midi/*.mid` present at build time is embedded (build.rs generates an include list; folder may be empty,
    keep a `.gitkeep`) with optional `assets/midi/tracks.toml|json` manifest per file: `title`, `artist/source` credit, `rarity` (B/A/S),
    `unlock` (`gacha` | `default` | achievement id), `bpm_scale`, per-channel instrument overrides. Bundled tracks join the gacha pool / jukebox like built-ins.
  - Runtime: any `.mid` in `<data dir>/midi/` (desktop `~/.local/share/oshi-hop/midi/`) is listed in the Jukebox as "Custom MIDI" (unlocked).
  - Parsed with the `midly` crate, rendered through the chiptune synth (melodic channels → square/triangle/saw by role/program,
    ch10 drums → noise kit), loop = whole file (trim leading silence), rendered once and cached. README documents the folder, manifest and crediting.
- Android: **DONE (task 8)** via `cargo-quad-apk` (git d411c8fe, patched for edition 2024) in `Containerfile.android` (Debian trixie, JDK17, SDK 36,
  NDK 27.2). `make android-image && make android ANDROID_ARGS="--crate ."` → `android/dist/oshi-hop.apk`. CI builds that image and runs
  `scripts/build-android.sh` in it. Root crate needs: bin name == package name; `[package.metadata.android]` copied from
  `android/spike/Cargo.toml` (min_sdk 26); on android `fn main` must be `#[macroquad::main(conf)]`; save path = app files dir on Android.
- CI Linux deps: `libx11-dev libxi-dev libgl1-mesa-dev libasound2-dev`. Windows/macOS: none extra (no OpenAL DLL).

## Goal
A Doodle Jump–style vertical jumper in Rust + SFML, themed with 2024–2026 weeb
internet culture, with unlockable characters, BGMs and cosmetics.
Product/taste spec lives in `.agent/DESIGN.md` (source of truth for content,
names, copy, visuals, economy). This file is the engineering plan.

## Hard constraints
- **Nothing gets installed on the host.** All builds run in a container
  (podman, rootless; docker is NOT available). No rustup/cargo/devel packages on the host.
- Host: Fedora 45, glibc 2.44, Wayland + Xwayland (`DISPLAY=:0`), PipeWire,
  SELinux enforcing, NVIDIA GPU. Host has runtime libs (libGL, libopenal,
  libX11, libXrandr, libXcursor, libXi, libfreetype, libvorbis, libFLAC,
  libudev) but no SFML.
- Build image: `fedora:45` → same glibc as host, so the container-built binary
  runs directly on the host. SFML is vendored + statically linked by the crate.

## Stack
- Rust edition 2024, stable ≥ 1.86 (installed via rustup *inside the image*).
- `sfml = "0.25"` (SFML 2.6.2 vendored, X11 backend). Default features
  (`graphics`, `audio`, `build-flac-ogg`). If CMake 4.x breaks the vendored
  SFML build, set `CMAKE_POLICY_VERSION_MINIMUM=3.5` in the image env.
- `serde` + `serde_json` for the save file. `rand` (or a tiny in-house
  xorshift RNG; prefer in-house to keep deps small). `dirs` optional — prefer
  `$XDG_DATA_HOME` / `$HOME/.local/share/<game>` resolved manually.
- API notes for sfml 0.25: `RenderWindow::new_open(mode, title, style, &ContextSettings)`;
  `Font::from_memory_static(&'static [u8])` / `Font::from_file`; `Text::new(s, &font, size)`;
  `SoundBuffer::from_samples(&[i16], channels, sample_rate)`; `Sound<'buf>`
  borrows its buffer (keep buffers alive longer than sounds); `FBox<T>` owns SFML objects.
  For BGM use a `SoundStream` impl or loop a pre-rendered `SoundBuffer`
  with `Sound::set_looping(true)` (pre-rendered buffer is simpler — preferred).

## Containers / commands
- `Containerfile` (project root): `FROM fedora:45`; dnf install
  `gcc gcc-c++ cmake ninja-build make pkgconf-pkg-config git
  libX11-devel libXrandr-devel libXcursor-devel libXi-devel mesa-libGL-devel
  openal-soft-devel freetype-devel flac-devel libvorbis-devel libogg-devel systemd-devel
  alsa-lib-devel`; install rustup stable (minimal profile + clippy, rustfmt) to
  `/usr/local/cargo`; `ENV CMAKE_POLICY_VERSION_MINIMUM=3.5`.
- `.devcontainer/devcontainer.json` referencing the same Containerfile (for IDE users).
- `Makefile` (or `scripts/*.sh`) wrappers, all using podman:
  - `make image` → `podman build -t slop-doodlejump-dev -f Containerfile .`
  - `make build` → release build in container, project mounted at `/work`
    (`-v $PWD:/work:z`), cargo registry cached in a named volume
    (`-v slopdj-cargo:/usr/local/cargo/registry`), `--userns=keep-id` so files
    on the host are owned by the user. Output: `target/release/slop-doodlejump`.
  - `make test` → `cargo test` in container. `make lint` → `cargo clippy -- -D warnings` + `cargo fmt --check`.
  - `make run` → runs the built binary **on the host** (`./target/release/slop-doodlejump`).
  - `make run-container` (fallback) → run inside container with
    `--security-opt label=disable`, `-e DISPLAY`, `-v /tmp/.X11-unix:/tmp/.X11-unix`,
    `-v $XAUTHORITY:/tmp/.Xauthority:ro -e XAUTHORITY=/tmp/.Xauthority`,
    `-v $XDG_RUNTIME_DIR/pulse/native:/tmp/pulse-native -e PULSE_SERVER=unix:/tmp/pulse-native`,
    `--device /dev/dri`, optionally `--device nvidia.com/gpu=all`.
- Headless smoke test: binary supports `--smoke` flag → runs N simulated frames of
  game logic + audio synthesis without opening a window and exits 0. Run in container.
- Screenshot QA: `--shot-screen <screen> <file.png>` opens the real window, jumps to one
  `app::SHOT_SCREENS` entry (`title`, `main_menu`, `char_select`, `gacha`, `gacha_results`,
  `wardrobe`, `jukebox`, `achievements`, `settings`, `play`, `game_over`) with a deterministic
  RNG + throwaway save, waits a few frames for layout/animations to settle, writes the PNG and
  exits 0. `--gallery-shot <file.png>` does the same for the render gallery. Both run on the
  host (or a container with `DISPLAY`) and are how menu/gameplay visuals are eyeballed.

## Assets
- Font: `assets/fonts/LiberationSans-Regular.ttf` (+ `assets/fonts/LICENSE-OFL.txt`),
  copied from the host's `/usr/share/fonts/liberation-sans-fonts/` (SIL OFL), embedded with
  `include_bytes!`. No other asset files: art is procedural SFML shapes, audio is synthesized.

## Architecture (file layout)
```
Cargo.toml  Containerfile  Makefile  .devcontainer/devcontainer.json  README.md
assets/fonts/LiberationSans-Regular.ttf
src/
  main.rs        // arg parsing (--smoke), window creation, main loop, fixed timestep (60 Hz logic)
  app.rs         // App state machine: Screen enum, transitions, shared resources (font, audio, save)
  content.rs     // static data tables from DESIGN.md: characters, BGMs, cosmetics, achievements, copy strings
  save.rs        // SaveData (serde), load/save JSON, atomic write (tmp + rename)
  economy.rs     // currency, gacha pull logic + pity, shop purchase, unlock checks (pure, unit-tested)
  rng.rs         // xorshift RNG
  game/
    mod.rs       // GameState: run update/draw, camera, scoring, game over
    player.rs    // physics, input, wrap-around, perks
    platforms.rs // platform types + procedural generator (difficulty ramp)
    entities.rs  // power-ups, enemies, projectiles
    particles.rs
  audio/
    mod.rs       // AudioSystem: holds SoundBuffers, plays SFX, BGM loop switching, volumes
    synth.rs     // oscillators, envelopes, note → freq, render a Song to i16 samples (pure, unit-tested)
    songs.rs     // BGM note data per DESIGN.md
    sfx.rs       // SFX recipes
  render/
    mod.rs       // drawing helpers (rounded rect, text with outline, colors/palette)
    characters.rs// procedural character + cosmetic drawing
    background.rs
  ui/
    mod.rs       // menu widgets (list, button, panel), keyboard nav helpers
    screens/*.rs // title, main_menu, char_select, gacha, jukebox, wardrobe, settings, game_over, achievements
```

## Conventions
- Logical resolution 480x800; window scaled with a `View` (letterboxed when resized).
- Errors: `anyhow`-free; `main` returns `Result<(), Box<dyn std::error::Error>>`.
  Save-file corruption → back it up to `save.json.bak` and start fresh (never crash).
- Pure logic (physics, generator, economy, synth) is unit-tested and has no SFML types,
  so tests run without a display.
- IDs in content tables are `&'static str` snake_case; save file stores IDs, not indices.
- `cargo clippy -- -D warnings` and `cargo fmt --check` must pass.

## Decisions on DESIGN.md §12 open questions
1. Window: **resizable**, logical 480x800 `View`, letterboxed to keep aspect (recompute viewport on `Event::Resized`). Default window size 480x800.
2. Font: **embedded** Liberation Sans Regular + Bold (`assets/fonts/`), via `include_bytes!` +
   `Font::from_memory_static`. Wherever DESIGN says DejaVu Sans / DejaVu Sans Bold, use Liberation Sans / Liberation Sans Bold. No runtime font search.
3. Audio: **pre-rendered** 44.1 kHz mono i16 `SoundBuffer`s, BGM looped with `Sound::set_looping(true)`. No custom SoundStream.
4. Logic timestep: fixed **60 Hz** (DESIGN §2.2), rendering every frame with vsync.

## sfml 0.25.1 API facts (verified)
- `RenderWindow::new(mode, title, style, &ContextSettings) -> SfResult<FBox<RenderWindow>>` (NOT `new_open`). `sfml::cpp::FBox`.
- `Sound<'buf>` borrows its `SoundBuffer`. To avoid self-referential structs, **leak** buffers to `&'static SoundBuffer`
  (`Box::leak`/`FBox` leak) — they live for the whole program anyway.

## Crate layout: lib + bin
Module roots use the `foo.rs` + `foo/sub.rs` style (NOT `foo/mod.rs`): `src/audio.rs`, `src/render.rs`, `src/game.rs`, `src/ui.rs`.
Wherever this plan says `audio/mod.rs` / `render/mod.rs` / `game/mod.rs` / `ui/mod.rs`, read `src/audio.rs` etc.
`src/lib.rs` declares all modules (`pub mod ...`); `src/main.rs` is a thin binary using `slop_doodlejump::*`.
Tests live in `#[cfg(test)] mod tests` inside each pure module (no SFML types in pure modules).

## Content IDs (shared across all modules — use these exact strings)
- Characters: `mochi_tan` (starter), `racco`, `pebbo`, `sensei_chan` (A), `twin_wan`, `gnomie_roo`, `gold_sprint`, `shore_echo` (S).
- BGMs (DESIGN §4 track order 1..7): `sketchbook_debut` (starter), `heartbreak_5050`, `schale_coffee_break` (B),
  `hollow_cassette`, `turf_final_spurt`, `endfield_conveyor` (A), `pulling_at_3am` (achievement).
- Hats: `none` (default), `cardboard_crown`, `stream_headphones`, `copium_tank` (B), `red_superchat_badge` (A),
  `trashcan_lid_hat`, `golden_whale_crown` (achievement).
- Trails: `ink_dust` (default), `sakura_petals`, `blue_envelope_tears` (B), `gacha_gold_sparks`, `rgb_gamer_trail` (A).
- Platform skins: `sketchbook_mint` (default), `endfield_industrial`, `idol_stage_pastel` (B), `hollow_crt_neon` (A), `blue_envelope_stack` (achievement).
- Gacha pools: S = 4 S characters; A = 10 (3 A chars + 3 A BGMs + `red_superchat_badge`, `gacha_gold_sparks`, `rgb_gamer_trail`, `hollow_crt_neon`);
  B = 9 (2 B BGMs + 3 B hats + 2 B trails + 2 B skins).
- Achievements: `debut_stream`, `partner_verified`, `front_page_trending`, `whale_ascent_5000`, `first_blood`, `bouncy_castle`, `zero_cycle`, `gacha_addict`.

## Module interfaces (contracts between tasks)
`rng.rs`: `pub struct Rng` (xorshift64*); `new(seed: u64)`, `from_time()`, `next_u32()`, `next_f32() -> [0,1)`,
`range_f32(lo, hi)`, `range_i32(lo, hi_inclusive)`, `chance(p: f32) -> bool`, `pick<'a, T>(&mut self, &'a [T]) -> &'a T`.

`content.rs` (pure static data, all strings from DESIGN §3/§4/§7, ASCII only):
```rust
pub enum ItemKind { Character, Bgm, Hat, Trail, PlatformSkin }
pub enum Rarity { B, A, S }
pub enum Source { Default, Gacha(Rarity), Achievement(&'static str /*achievement id*/) }
pub struct ItemDef { pub id: &'static str, pub name: &'static str, pub kind: ItemKind, pub source: Source, pub blurb: &'static str }
pub enum Perk { ComfyVibes, TrashcanDiver, PebbleTax, BlueEnvelopeDodge, DoubleBark, FlashFreezeDash, FinalSpurt, EchoResonance }
pub struct CharacterDef { pub id, pub name, pub archetype, pub perk: Perk, pub perk_name, pub perk_desc: &'static str }
pub struct BgmDef { pub id, pub title, pub mood: &'static str, pub bpm: u32 }
pub struct AchievementDef { pub id, pub name, pub desc: &'static str, pub reward_shards: u32, pub reward_item: Option<&'static str> }
pub static ITEMS: &[ItemDef]; pub static CHARACTERS: &[CharacterDef]; pub static BGMS: &[BgmDef]; pub static ACHIEVEMENTS: &[AchievementDef];
pub fn item(id: &str) -> Option<&'static ItemDef>; pub fn character(id) -> Option<&'static CharacterDef>; pub fn bgm(id) -> Option<&'static BgmDef>;
pub fn items_of_kind(kind) -> impl Iterator<Item=&'static ItemDef>; pub fn gacha_pool(r: Rarity) -> Vec<&'static ItemDef>;
pub mod copy { pub const GAME_OVER_QUIPS: &[&str]; pub const CHAT_TOASTS: ...; pub const PULL_LINES...; menu labels ... } // all of DESIGN §7
```
Derive `Debug, Clone, Copy, PartialEq, Eq` on the enums.

`save.rs`: `#[derive(Serialize, Deserialize, Clone, Debug)] #[serde(default)] pub struct SaveData` with exactly the DESIGN §9 fields
(unlocked_* as `Vec<String>`, volumes `f32` 0..=1, `target_s_character: String`, `equipped_*: String`). `Default` = starter state.
`pub fn default_path() -> PathBuf` (`$XDG_DATA_HOME/oshi-hop/save.json` or `~/.local/share/oshi-hop/save.json`; env `OSHI_HOP_SAVE` overrides),
`SaveData::load(path) -> SaveData` (missing → default; corrupt → rename to `.bak`, default), `save(&self, path) -> io::Result<()>` (tmp + rename, create dirs),
`is_unlocked(&self, id: &str) -> bool` (looks up kind via content), `unlock(&mut self, id) -> bool /*newly*/`, `equip(&mut self, id) -> bool` (only if unlocked).

`economy.rs` (pure):
```rust
pub struct RunStats { pub height_m: u32, pub pickup_shards: u32, pub enemy_shards: u32, pub enemies_defeated: u32, pub springs_hit: u32, pub pellets_fired: u32 }
pub struct PullResult { pub item_id: &'static str, pub rarity: Rarity, pub is_new: bool, pub sparks_gained: u32, pub fifty_fifty: Option<bool /*won*/> }
pub enum Currency { Shards, Sparks }
pub enum ShopError { AlreadyOwned, NotForSale, CantAfford, WrongCurrency }
pub fn pull(save: &mut SaveData, rng: &mut Rng, count: u32) -> Result<Vec<PullResult>, ShopError>  // count 1 or 10; charges, pity, 50/50, sparks, total_pulls
pub fn price(item_id, Currency) -> Option<u32>; pub fn buy(save, item_id, Currency) -> Result<(), ShopError>
pub fn run_payout(stats: &RunStats, perk: Perk) -> u32   // DESIGN §3.1 incl. Comfy Vibes (pickup/enemy perk bonuses are applied in-game when collected)
pub fn finish_run(save: &mut SaveData, stats: &RunStats, perk: Perk) -> RunReward   // payout + totals + best + achievements
pub struct RunReward { pub shards: u32, pub new_best: bool, pub achievements: Vec<&'static AchievementDef> }
pub fn check_achievements(save: &mut SaveData, stats: Option<&RunStats>) -> Vec<&'static AchievementDef>  // grants rewards once; also called after pulls
```

`audio/` (SFML allowed in `audio/mod.rs` only; `synth.rs`, `songs.rs`, `sfx.rs` pure):
- `synth.rs`: oscillators (square w/ duty, triangle, saw, noise), ADSR, `note_freq(midi)`, `pub struct Song` (bpm, channels of note events), `render_song(&Song, sr) -> Vec<i16>` (exact loop length, no click at loop point).
- `songs.rs`: `pub fn song(bgm_id: &str) -> Option<Song>` for all 7 BGMs from DESIGN §4.
- `sfx.rs`: `#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub enum Sfx { ... }` one variant per DESIGN §8 entry; `render_sfx(Sfx, sr) -> Vec<i16>`.
- `mod.rs`: `pub struct AudioSystem` — `new() -> Self` (pre-renders all SFX), `play_sfx(Sfx)` (voice pool ~16), `play_bgm(id)` (lazy render+cache, loops; no-op if same track playing),
  `stop_bgm()`, `set_volumes(master, bgm, sfx)`, `update()`. Must not panic if no audio device.

`render/` (SFML):
- `mod.rs`: `pub mod palette` (all DESIGN §6.1 colors as `Color` consts), `pub struct Fonts { pub regular: &'static Font, pub bold: &'static Font }` + `Fonts::load()`,
  `draw_text(target, font, s, size, pos, color, Align, outline: Option<(Color, f32)>)`, `enum Align { Left, Center, Right }`, `rounded_rect(...)` / `fill_rounded_rect`,
  `panel(...)` (UI card), `letterbox_view(window_size) -> FBox<View>` / viewport calc, `LOGICAL_W=480.0, LOGICAL_H=800.0`.
- `characters.rs`: `pub struct Pose { pub feet: Vector2f, pub scale: Vector2f, pub facing: f32 /*-1|1*/, pub time: f32, pub rising: bool, pub alpha: u8 }`;
  `pub fn draw_character(target: &mut dyn RenderTarget, char_id: &str, hat_id: &str, pose: &Pose)` (DESIGN §3.4, hats §3.5).
- `cosmetics.rs`: `pub fn draw_trail_particle(target, trail_id, pos, age01: f32, seed: u32)`; `pub struct SkinColors { normal, moving, ghost, breakable, trim... }`; `pub fn skin_colors(skin_id) -> SkinColors`.
- `background.rs`: `draw_background(target, camera_y: f32, height_m: f32, time: f32)` graph paper + height-based sky shift (DESIGN §6).

`game/` (T5) — `GameState::new(loadout: Loadout, seed: u64)`, `update(&mut self, input: &GameInput) -> Vec<GameEvent>` (one fixed 1/60 s step),
`draw(&self, target, fonts)`, `is_over()`, `stats() -> RunStats`. `Loadout { character, hat, trail, skin: &'static str }`. `GameEvent` carries `Sfx` to play + toasts.
`ui/` + `app.rs` (T6) — screens per DESIGN §5, app state machine, wires save/economy/audio/game.

## Concurrency rule
Parallel implementers own disjoint files. If `cargo build` fails **only** in files you don't own, another implementer is mid-edit:
wait ~60 s and retry (up to 5 times); never edit those files. `src/lib.rs` is owned by the architect (already declares every module).

## Android (decision)
- Upstream `sfml` 0.25.1 cannot target Android (build.rs panics on target_os=android; no NDK cmake config; crate excludes
  `SFML/extlibs/libs-android`). SFML 2.6.2 itself supports Android (GLES1/EGL, OpenAL, `sfml-main` defines
  `ANativeActivity_onCreate` and calls `extern int main(int, char**)` on a thread with argc=0).
- **Primary path:** vendor the `sfml` 0.25.1 crate source to `vendor/sfml/` (zlib license, keep LICENSE) and patch its
  `build.rs` for `target_os = "android"`: cmake defines `CMAKE_TOOLCHAIN_FILE=$NDK/build/cmake/android.toolchain.cmake`,
  `ANDROID_ABI`, `ANDROID_PLATFORM=android-24`, `ANDROID_STL=c++_shared`, `CMAKE_ANDROID_NDK`; build `sfml-main` too;
  use SFML's prebuilt Android extlibs (fetched from the SFML 2.6.2 git tag: `extlibs/libs-android/<abi>`);
  link `android log EGL GLESv1_CM OpenSLES openal c++_shared`. Root `Cargo.toml` uses `[patch.crates-io] sfml = { path = "vendor/sfml" }`;
  desktop behaviour of the patched crate must be byte-for-byte unchanged.
- Game crate: `crate-type = ["rlib", "cdylib"]` for the lib; on Android the cdylib exports
  `#[unsafe(no_mangle)] pub extern "C" fn main(_argc: i32, _argv: *const *const c_char) -> i32` calling the same `run()` as desktop.
  Link args to keep the entry: `-Wl,--undefined=ANativeActivity_onCreate` + `-Wl,--export-dynamic-symbol=ANativeActivity_onCreate`
  (or `-Wl,--whole-archive` for sfml-main).
- APK: `android/` Gradle project, `android.app.NativeActivity`, `android.app.lib_name` = our lib, `hasCode=false`,
  portrait, jniLibs gets our `.so` + `libopenal.so` + `libc++_shared.so`. ABIs: arm64-v8a (required), armeabi-v7a + x86_64 if cheap.
  minSdk 24, target/compile 36, build-tools 36.0.0, NDK 27.2.12479018, debug-signed APK. Package id `dev.tinaotoge.oshihop`.
- Android build runs in its own container image `Containerfile.android` (JDK 17, Android cmdline-tools/SDK/NDK, rustup + android targets, cargo-ndk);
  same script `scripts/build-android.sh` is used by CI.
- Save path on Android: `/data/data/dev.tinaotoge.oshihop/files/save.json` (overridable by `OSHI_HOP_SAVE`).
- Accelerometer: `sfml::window::sensor` (check availability at runtime; tilt is optional per DESIGN §13).
- **Fallback** if the spike fails after 2 attempts: Android-only backend on miniquad/macroquad behind a thin platform trait (re-plan then).

## Game ↔ App contract (tasks 5 & 6, macroquad) — exact
```rust
// src/game.rs (task 5)
pub struct Loadout { pub character: &'static str, pub hat: &'static str, pub trail: &'static str, pub skin: &'static str }
#[derive(Default, Clone)] pub struct GameInput {
    pub steer: f32,          // -1..1 (keyboard: left/right; touch zones/drag/tilt resolved by app per DESIGN §13)
    pub drag_target_x: Option<f32>, // logical x when DRAG steering is active (game eases toward it)
    pub shoot: bool,         // edge-triggered this step (Space/Up/W, SHOOT button, upper-playfield tap)
    pub shoot_target: Option<macroquad::math::Vec2>, // logical tap position if aimed, else straight up
}
pub enum GameEvent { Sfx(crate::audio::sfx::Sfx), ShardsGained(u32), Shake(f32, f32), Died /* chat is now in-game danmaku: set_chat/take_chat_memory */ }
impl GameState {
    pub fn new(loadout: Loadout, seed: u64) -> Self;
    pub fn update(&mut self, input: &GameInput) -> Vec<GameEvent>; // exactly one fixed 1/60 s step
    pub fn draw(&self, fonts: &crate::render::Fonts, show_touch_hud: bool); // playfield + in-game HUD (height, shards, viewers, power-up timer); NOT pause/game-over overlays
    pub fn is_over(&self) -> bool;            // true once death animation finished
    pub fn stats(&self) -> crate::economy::RunStats;
    pub fn height_m(&self) -> u32;
}
```
The app (task 6) owns: fixed-timestep accumulator, input mapping (keyboard/mouse/touch/tilt → GameInput), pause overlay & pause button hit-test
(HUD layout coordinates from DESIGN §13), game-over screen, calling `economy::finish_run`, playing `GameEvent::Sfx` via AudioSystem, chat toasts display
(respecting `show_chat_toasts`), screen shake (render::Shake).

## Task list
| # | Task | Owns | Status |
|---|------|------|--------|
| 1 | Containerfile, devcontainer, Makefile, Cargo skeleton, embedded font, `--smoke` | infra, src/main.rs | done |
| 2 | Core logic: rng, content tables, save, economy + unit tests | src/rng.rs, src/content.rs, src/save.rs, src/economy.rs | done |
| 3 | Audio: synth, 7 songs, 18 SFX, AudioSystem + unit tests | src/audio/* | done |
| 3c | MIDI chiptune pipeline: `midly` parse → synth render, bundled `assets/midi/` + manifest (build.rs embed), runtime `<data>/midi/` scan, content/gacha integration | src/audio/midi.rs, build.rs, assets/midi/ | pending (after 2, 3) |
| 4 | Render: palette, fonts, text/panel helpers, letterbox, 8 characters, 6 hats, trails, skins, background, `--gallery` preview | src/render/*, assets/fonts/LiberationSans-Bold.ttf | done |
| 5 | Game: player physics, wrap+ghost, platforms+generator, power-ups, enemies, pellets, particles, HUD, toasts | src/game/* | done |
| 6 | App + UI: state machine, all screens (DESIGN §5), save/economy/audio wiring, main loop, `--smoke` full sim, `--shot-screen` QA | src/app.rs, src/ui/*, src/main.rs | done |
| 7 | README + final verification | README.md | pending |
| 8 | Android spike: vendored patched sfml, Containerfile.android, android/ Gradle NativeActivity, spike crate proves window+text+sound APK builds | vendor/sfml, android/, Containerfile.android, scripts/build-android.sh | in progress |
| 9 | Android integration of the real game (cdylib main, touch per DESIGN §13, save path) | Cargo.toml, src/main.rs/src/lib.rs entry | pending (after 6, 8) |
| 10 | CI workflow `.github/workflows/build.yml` + `scripts/build-desktop.sh` (Linux/Windows/macOS) | .github/, scripts/build-desktop.sh | pending |
| 11 | Run Android pipeline once, notify owner via `scripts/send_to_owner.sh` | - | pending |
| 12 | Checkpoint: danmaku chat + cracked one-time platforms verified (build/test/lint/screenshots), wardrobe.rs:39 clippy fix, .gitignore, delete abandoned vendor/ + android Gradle leftovers | src/ui/wardrobe.rs, .gitignore | done (23790f1, ace1d36) |
| 13 | Real game APK in container | scripts/build-android.sh | done (a6aac3a); device runtime unverified |
| 14 | MIDI pipeline = task 3c; UX per DESIGN §14 | see M-rows below | M1/M1b/M2 done, M3/M4 pending |
| 15 | CI run on pushed commit (all targets), notify owner | - | pending |

## Session 3 notes (2026-12-15)
- Commit trailer is now `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` (replaces the Copilot trailer below).
- Never commit: scripts/discord.json, .local/, dist/, target/, android/dist, .android-scratch/, .audio-check/.
- Android save data: `Context.getFilesDir()` via JNI (src/save.rs `android_files_dir`) → `/data/user/0/dev.tinaotoge.oshihop/files/save.json`; fallback hardcoded `/data/data/dev.tinaotoge.oshihop/files`. Custom MIDI folder = `data_dir()/midi/`.
- Lint baseline: `make lint` = clippy `--all-targets -D warnings` + `cargo fmt --check`. Tests: 131 passing before task 12.
- Task 12 done: commits 23790f1, ace1d36 (pushed). Task 13 done: a6aac3a (root APK builds for arm64/armv7/x86_64, 3.7 MiB,
  `android/dist/oshi-hop.apk`; script picks `<bin>.apk` newer than a marker). Device/emulator runtime NOT verified
  (a stale emulator container `jovial_davinci` holds the AVD lock; stopping it was denied — owner must clean it up).
- Ignore `/.android/` (adb/emulator state that appears in the repo root).

## MIDI pipeline (tasks 3c/14) — engineering decisions
UX/taste: DESIGN §14 (MIDI Tracks). Answers to DESIGN §14.8:
1. No rescan while running: tracks are loaded once at startup. Keep the line "Restart the game after adding files."
2. Limits (these override the numbers in §14.6): file ≤ 1 MiB, loop ≤ 4 min, ≤ 32 custom files, and a total budget of
   20 min of rendered custom+bundled audio (≈106 MB i16); files beyond a limit are listed as broken with the matching message.
3. Yes: title/credit fallbacks read midly meta events (TrackName of first track, Copyright, first Text).
4. No divider rows: grouping by order + BUNDLED/CUSTOM pill only.

Sub-tasks (sequential): **M1** parser (`src/audio/midi.rs`), **M2** registry + loading + unlock/gacha/save/audio wiring + build.rs,
**M3** UI (jukebox rows/pills/credit/empty state/broken rows, deck credit, in-run NOW PLAYING toast, gacha reveal credit) + README.

M1 contract (pure, no macroquad; `midly` crate):
```rust
pub const MAX_FILE_BYTES: usize = 1 << 20;
pub const MAX_LOOP_SECONDS: f32 = 240.0;
pub enum MidiError { TooLarge, TooLong, NoNotes, Parse(String) }   // Debug, Clone, PartialEq
impl MidiError { pub fn user_message(&self) -> &'static str }        // copy from DESIGN §14.6
pub enum InstrumentPreset { Square12, Square25, Square50, Triangle, Saw, Sine, Drums, Mute } // Copy; from_name("square12"|"square25"|"square50"|"triangle"|"saw"|"sine"|"drums"|"mute")
pub struct MidiOptions { pub bpm_scale: f32 /*Default 1.0*/, pub channel_overrides: Vec<(u8 /*0-based MIDI ch*/, InstrumentPreset)> }
pub struct MidiMeta { pub track_name: Option<String>, pub copyright: Option<String>, pub text: Option<String> }
pub struct ImportedSong { pub song: crate::audio::synth::Song, pub meta: MidiMeta, pub bpm: u32, pub loop_seconds: f32 }
pub fn import(bytes: &[u8], opts: &MidiOptions) -> Result<ImportedSong, MidiError>;
pub fn title_from_filename(stem: &str) -> String;   // DESIGN §14.1 ("my_cool-song_v2" -> "My Cool Song V2")
pub fn credit_fallback(meta: &MidiMeta) -> Option<String>; pub fn title_fallback(meta: &MidiMeta) -> Option<String>;
```
Quantize ticks → 16th steps (ticks_per_beat/4), first tempo only (later tempo changes ignored), steps_per_bar from first time
signature (default 16), trim leading silence, round length up to a whole bar. Polyphonic MIDI channels are split into several
monophonic synth channels if the synth is monophonic per channel; cap total synth channels at 12 (drop quietest/least-used voices).
GM program → preset: 0-7 Square25, 8-15 Square12, 16-23 Square50, 24-31 Square25, 32-39 Triangle (bass), 40-55 Saw (low-pass),
56-63 Saw, 64-79 Triangle, 80-87 Square50, 88-95 Saw (low-pass), else Square25. MIDI ch 10 (index 9) → Drums:
35/36 kick, 38/40/39 snare, 42/44/46/49/51/57 hat, toms 41/43/45 kick, 47/48/50 snare, others hat. SMPTE timing → Parse error.

M2 contract: new `src/content/tracks.rs` registry (OnceLock, filled once at startup BEFORE `SaveData::load`):
```rust
pub enum TrackOrigin { BuiltIn, Bundled, Custom }
pub struct BrokenMidi { pub file_name: String, pub message: &'static str }
pub fn install(tracks: Vec<RegisteredTrack>, broken: Vec<BrokenMidi>);  // leaked &'static BgmDef/ItemDef; ignored if called twice
pub fn all_bgms() -> Vec<&'static BgmDef>;     // built-ins (static order), then bundled, then custom (each alphabetical by title)
pub fn origin(id: &str) -> TrackOrigin; pub fn credit(id: &str) -> &'static str;  // built-ins: "OSHI HOP Studio"
pub fn song(id: &str) -> Option<&'static Song>; pub fn broken() -> &'static [BrokenMidi];
```
IDs: bundled `midi_<snake stem>`, custom `custom_<snake stem>` (dedupe with `_2`…). `content::item/bgm/gacha_pool/items_of_kind`
also consult the registry. Bundled `unlock`: `gacha` → `Source::Gacha(rarity)`, `default` → `Source::Default`, achievement id →
`Source::Achievement(id)` (granted when that achievement is granted, and on load if already earned). Custom → `Source::Default`, never
in gacha/shop. `economy::pick_s_target` must only pick characters. Bundled assets: `build.rs` embeds `assets/midi/*.mid` +
optional `assets/midi/tracks.json` into `$OUT_DIR/bundled_midi.rs` (folder ships empty with `.gitkeep`). Manifest:
`{ "<file>.mid": { "title", "credit", "rarity": "B|A|S", "unlock": "gacha|default|<achievement id>", "bpm_scale", "channels": { "<0-15>": "<preset>" } } }`.
Custom folder: `save::midi_dir()` = env `OSHI_HOP_MIDI_DIR` or `data_dir()/midi`; optional same-name `.json` sidecar `{ "title", "credit" }`.
Audio: `AudioSystem` renders registry songs at the loading screen with progress text (DESIGN §14.6); smoke mode renders them too.

**Manifest format (final, supersedes the object form above):** `assets/midi/tracks.json`
`{ "tracks": [ { "file": "x.mid", "replaces"?: "<built-in bgm id>", "title"?, "credit"?, "composer"?, "rarity"?: "B|A|S",
"unlock"?: "gacha|default|<achievement id>", "bpm_scale"?, "channels"?: { "<0-15>": "<preset>" } } ] }`.
- **Slot override** (`replaces`): the BGM slot keeps its id, rarity, unlock source, ownership and save data; only the audio and the
  displayed title + credit change (`tracks::display_title(id)`, `tracks::credit(id)`, `tracks::song(id)`). If the file is missing from
  the build or fails to parse → log a warning (eprintln/`macroquad::logging::warn`) and keep the original synth song. build.rs only
  embeds files that exist; a missing file never fails the build. `composer` (optional) is appended to the credit as " - <composer>" if non-empty.
- Registry construction is a pure, testable fn (no OnceLock): `tracks::build(bundled: &[(&str, &[u8])], manifest: Option<&str>,
  custom: Vec<CustomFile>) -> Registry`; `install(Registry)` stores it.
- **Owner-supplied third-party arrangements:** `assets/midi/schale_coffee_break.mid` (replaces `schale_coffee_break`, "RE Aoharu",
  Blue Archive OST) and `assets/midi/turf_final_spurt.mid` (replaces `turf_final_spurt`, "Umapyoi Densetsu", Umamusume) are MIDI
  arrangements the OWNER supplies; the repo is private. Agents never transcribe, compose from memory, download or commit these songs;
  only the manifest entries are committed. Until the files are dropped in, the original synth songs play.

**M1b — chiptune reduction (user request):** fan arrangements have many channels; by default reduce to NES-style roles:
lead (channel with the highest velocity-weighted activity in the upper register; keep only its top voice per instant = skyline),
bass (lowest mean pitch channel; bottom voice per instant), one harmony/arp channel (next most active melodic channel, ≤ 2 simultaneous
notes), and drums (MIDI ch 10 → noise kit). Explicit `channels` overrides in the manifest win over auto roles. Loop = whole song, clean
at the end (release tails folded, no click). Tests use generated original MIDI only.

## UI requests (session 3, from the owner)
- **Glass decoy pad** (`PlatformLook::CopiumGlass` / `PlatformKind::Breakable`, src/render/platforms.rs): translucent pale cyan-blue
  body (low-alpha fill, background shows through), thin bright rim, one or two diagonal white specular streaks, a small glint; keep
  the deep crack as a thin white fracture line. Shatter = translucent angular triangle shards catching light (not solid chunks).
  Must stay distinct from Ghost Ping pads, readable on every background/skin; glass treatment drawn on top of any skin tint.
- **Char select locked characters**: full-opacity animated art in grid + preview stage; "not owned" shown via LOCKED card fill + corner
  padlock/"LOCKED" tag (spot of the "ON" tag) + "LOCKED" label next to lock_text on stage; selecting still buzzes and never equips.
  Wardrobe preview must not hide/fade anything either.
- **Jukebox locked previews** (folded into M3): preview plays every track, owned or not; USE stays disabled and `try_equip` refuses;
  deck card shows "PREVIEW - not owned" for a locked track; leaving the Jukebox while a locked track plays → back to the equipped BGM;
  shuffle / run BGM only pick owned tracks. Same for bundled MIDI tracks; custom MIDI always owned.

| # | Task | Owns | Status |
|---|------|------|--------|
| M1 | MIDI parser | src/audio/midi.rs | done (672c4e9, 145 tests) |
| M1b | Role reduction (lead/bass/harmony/drums) | src/audio/midi.rs | done (a62b949; GM program mapping now only via manual overrides) |
| M2 | Registry, build.rs, manifest, slot override, loading, unlock/gacha/save/audio wiring | build.rs, assets/midi/, src/content.rs, src/content/tracks.rs, src/save.rs, src/economy.rs, src/audio.rs, src/app.rs (loading) | done (e038353; API pasted in HANDOFF.md) |
| M3 | Jukebox/deck/toast/gacha-reveal UI for MIDI + locked previews, README | src/ui/jukebox.rs, src/ui/play.rs, src/ui/gacha*.rs, README.md | pending |
| G1 | Glass decoy pad + shard particles + gallery QA | src/render/platforms.rs, shatter particle code, src/render/gallery.rs, `--shatter` flag in src/main.rs | in progress, UNCOMMITTED (agent died mid-task; 2 clippy errors in platforms.rs; must also be retuned per owner feedback in HANDOFF.md) |
| C1 | Char select locked art + wardrobe check + QA shot `char_select_locked` | src/ui/char_select.rs, src/app.rs shot bits | done (f0f6d79) |
| M4 | Owner MIDI files: verify RE Aoharu / Umapyoi render (currently rejected as TooLong > 240 s → fallback), add hologram_tubers (8th), unpaid_overtime (9th, loop markers), ninja (10th) with explicit ids | assets/midi/tracks.json, src/content/tracks.rs, src/audio/midi.rs | pending (see HANDOFF.md) |

Full queue of owner requests and their specifics: `.agent/HANDOFF.md` (not committed).

## Web port (branch `web-port`)
Status: builds and boots in headless Chromium; see the task list below. Target wasm32-unknown-unknown, macroquad 0.4.16 / miniquad 0.4.11 / quad-snd 0.2.8.
- Link: Rust >= 1.96 no longer passes `--allow-undefined` on wasm and quad-snd 0.2.8 lacks `#[link(wasm_import_module = "env")]`,
  so build with `RUSTFLAGS="-C link-arg=--allow-undefined"` (verified, ~1.9 MB wasm before wasm-opt).
- Loader: `mq_js_bundle.js` from the locked macroquad-0.4.16 crate source (sha256 4bf663a4...b5ea0), not the github.io copy.
- Must gate: `Rng::from_time()` (SystemTime + process::id panic on wasm) -> `miniquad::date::now()`; save fs -> custom localStorage miniquad plugin
  with the same JSON + sanitize + `.bak` semantics; any runtime Custom MIDI folder scan -> hidden on web.
- Audio: WAV-in-memory works via decodeAudioData; audio.js resumes the AudioContext on first gesture. Render only SFX + menu BGM at startup on web, other BGMs lazily.
- Planned files: `Containerfile.web`, `scripts/build-web.sh`, `web/index.html`, `web/oshi_storage.js`, `make web` / `make web-serve`, CI `web` job, Playwright smoke test.

### Web port: layout and conventions
- Worktree `/home/tina/Projects/slop-doodlejump/.claude/worktrees/agent-af3dfb95df5a551a3`, branch `web-port`. Never touch the main checkout.
- All wasm-only Rust code is behind `#[cfg(target_arch = "wasm32")]`; native behavior must not change. Shared-file edits are small seams only
  (`src/rng.rs`, `src/save.rs`, `src/audio.rs`, one hook line in `src/app.rs` if needed). New wasm code lives in `src/web.rs` (declared in `src/lib.rs` under the cfg).
- `web/` (repo): `index.html`, `oshi_storage.js` (miniquad plugin). `dist/web/` (git-ignored output): `index.html`, `oshi-hop.wasm`, `mq_js_bundle.js`
  (copied from the locked macroquad-0.4.16 registry source, sha256 checked), `oshi_storage.js`.
- `Containerfile.web`: fedora:45, rustup stable minimal + clippy/rustfmt + target `wasm32-unknown-unknown`, `binaryen` (wasm-opt), python3.
- `scripts/build-web.sh`: `RUSTFLAGS="-C link-arg=--allow-undefined" cargo build --release --locked --target wasm32-unknown-unknown`,
  `wasm-opt -Oz` when available, assemble dist/web, print sizes (raw and optimized). Runs both in the container and in CI.
- Makefile: `web-image`, `web` (build in web image, same volume/userns flags as PODMAN_RUN), `web-serve` (container serving dist/web on
  http://localhost:8080 with `python3 -m http.server`), `web-smoke` (Playwright container, see below).
- Smoke test: `scripts/web-smoke.mjs` run in `mcr.microsoft.com/playwright:v1.66.0-noble` with `--network host` against `make web-serve`-equivalent
  server started by the script itself; fails on console errors / "panicked"; writes screenshots to `.local/web-smoke/` (git-ignored).
- Save on web: localStorage key `oshi-hop/save.json`, corrupt data copied to `oshi-hop/save.json.bak`, then defaults. Same JSON as native.

### Web port: task list
- W1 build infra (Containerfile.web, build-web.sh, web/index.html, Makefile targets, .gitignore buildtest/) — done 7dd47c1 (wasm 2.14 MB raw, 1.83 MB -Oz)
- W2 platform seams (rng, save via localStorage plugin + web/oshi_storage.js, gate custom MIDI dir scan / data dir) — done 7210333
- W3 audio: on wasm `load_with` renders SFX + DEFAULT_BGM only; other BGMs rendered one at a time in a macroquad coroutine driven by
  the existing per-frame `AudioSystem::update()` (app.rs), requested-but-missing BGM starts when ready — done e8e28ac
- W4 input + page: `src/ui/play.rs` finger_events is the only `Touch::position` read; on wasm divide by `screen_dpi_scale()` (touches are
  physical px, mouse/screen_width are CSS px). index.html: `var register_plugin;` before the bundle (upstream quad_net block assigns an
  undeclared global under "use strict" -> page error). — done abece76
- W5 Playwright smoke test (`make web-smoke`, `scripts/web-smoke.mjs`) + screenshots. Any pageerror is a failure (W4 declares
  `register_plugin`); `web-lint` runs clippy for the wasm target in the web image. The old "page closed" was a run against the pre-W4 page,
  not reproducible on the current build (20+ runs, incl. capped memory / 16 MB /dev/shm); crash/close/disconnect events now name the phase.
  Save checks: settings change writes `oshi-hop/save.json`; a field edited from the page survives a reload and the next save, no `.bak`;
  corrupt `not json{` -> `.bak` copy + defaults with no errors. Pointer gestures are held ~120 ms because a Playwright `click()`/`tap()`
  can start and end between two 60 Hz polls and be invisible to the game. Desktop and mobile after-tap screenshots are compared by palette share. — done
- W6 CI `web` input + job in build.yml (build Containerfile.web image with docker, run build-web.sh, upload `oshi-hop-web`, then run the
  smoke test in the Playwright image and upload screenshots `if: always()`), run it on web-port — todo
- W7 README section, PLAN status, PR — todo

### Web port: shared-code seams (keep this list current for the master architect)
- `src/rng.rs`: `Rng::from_time()` seeds from `miniquad::date::now()` on wasm.
- `src/save.rs`: load/save split into JSON string helpers; wasm reads/writes localStorage through `src/web.rs` (plugin `web/oshi_storage.js`).
- Custom MIDI dir scan / data dir: `cfg(not(target_arch = "wasm32"))`.
- `src/audio.rs`: wasm-only `web_bgm` module + `web` field; `play_bgm` now goes through `start_current_bgm()` (same native behavior);
  `update()` drives lazy BGM rendering on wasm only. Adapt to master's intro+loop playback when it lands.
- `src/ui/play.rs`: touch positions divided by the DPI scale on wasm (W4).

## Git & CI
- Repo: `github.com/Tina-otoge/oshi-hop-fifty-fifty` (private), branch `master`. **User explicitly authorized pushing to GitHub and
  triggering workflow runs** ("pushing to github and running workflows is part of your task. You have my authorization"). Commit after every completed task
  (only the files that task owns + `.agent/`). Message style: short imperative subject, then
  `Co-authored-by: Copilot <223556219+Copilot@users.noreply.github.com>` trailer. Never commit `scripts/discord.json`.
- Notification: `scripts/send_to_owner.sh "<message>"` (Discord; creds in git-ignored `scripts/discord.json`).
- CI: single manual workflow `.github/workflows/build.yml` modelled on `../artisanat@tina/.github/workflows/{desktop,android-apk}.yml`:
  ```yaml
  on:
    workflow_dispatch:
      inputs:
        commit:  { description: Commit hash to build (empty builds master), type: string, required: false, default: '' }
        linux:   { description: Build for Linux (tar.gz), type: choice, options: ['true', 'false'], default: 'true' }
        windows: { description: Build for Windows (zip), type: choice, options: ['true', 'false'], default: 'true' }
        macos:   { description: Build for macOS (Apple Silicon and Intel), type: choice, options: ['true', 'false'], default: 'true' }
        android: { description: Build for Android (APK), type: choice, options: ['true', 'false'], default: 'true' }
  ```
  `plan` job computes a JSON matrix from the inputs (linux: ubuntu-latest, windows: windows-latest, macos-arm64: macos-latest,
  macos-x64: macos-26-intel); separate `android` job. Checkout with `ref: ${{ inputs.commit || 'master' }}`.
  Action versions: `actions/checkout@v7`, `actions/upload-artifact@v7` (`if-no-files-found: error`), `actions/setup-java@v6` (temurin 17),
  `android-actions/setup-android@v4` (platform-tools, platforms;android-36, build-tools;36.0.0, ndk;27.2.12479018), `dtolnay/rust-toolchain@stable`.
  Build logic lives in scripts (`scripts/build-desktop.sh`, `scripts/build-android.sh`) so the workflow stays thin and scripts can run in the container.
