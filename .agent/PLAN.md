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
| 12 | Checkpoint: danmaku chat + cracked one-time platforms verified (build/test/lint/screenshots), wardrobe.rs:39 clippy fix, .gitignore (dist/, .android-scratch/, .audio-check/), delete abandoned vendor/ + android Gradle leftovers, commit+push | src/ui/wardrobe.rs, .gitignore | in progress |
| 13 | Real game APK: `make android` on root crate in container, fix compile issues (JNI save path in src/save.rs, entry in src/main.rs) | Cargo.toml, src/main.rs, src/save.rs, scripts/build-android.sh, Containerfile.android | pending (after 12) |
| 14 | MIDI pipeline = task 3c; UX per DESIGN (MIDI section, pending designer) | see 3c | pending |
| 15 | CI run on pushed commit (all targets), notify owner | - | pending |

## Session 3 notes (2026-12-15)
- Commit trailer is now `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` (replaces the Copilot trailer below).
- Never commit: scripts/discord.json, .local/, dist/, target/, android/dist, .android-scratch/, .audio-check/.
- Android save data: `Context.getFilesDir()` via JNI (src/save.rs `android_files_dir`) → `/data/user/0/dev.tinaotoge.oshihop/files/save.json`; fallback hardcoded `/data/data/dev.tinaotoge.oshihop/files`. Custom MIDI folder = `data_dir()/midi/`.
- Lint baseline: `make lint` = clippy `--all-targets -D warnings` + `cargo fmt --check`. Tests: 131 passing before task 12.

## Web port (branch `web-port`)
Status: research done, no code yet. Target wasm32-unknown-unknown, macroquad 0.4.16 / miniquad 0.4.11 / quad-snd 0.2.8.
- Link: Rust >= 1.96 no longer passes `--allow-undefined` on wasm and quad-snd 0.2.8 lacks `#[link(wasm_import_module = "env")]`,
  so build with `RUSTFLAGS="-C link-arg=--allow-undefined"` (verified, ~1.9 MB wasm before wasm-opt).
- Loader: `mq_js_bundle.js` from the locked macroquad-0.4.16 crate source (sha256 4bf663a4...b5ea0), not the github.io copy.
- Must gate: `Rng::from_time()` (SystemTime + process::id panic on wasm) -> `miniquad::date::now()`; save fs -> custom localStorage miniquad plugin
  with the same JSON + sanitize + `.bak` semantics; any runtime Custom MIDI folder scan -> hidden on web.
- Audio: WAV-in-memory works via decodeAudioData; audio.js resumes the AudioContext on first gesture. Render only SFX + menu BGM at startup on web, other BGMs lazily.
- Planned files: `Containerfile.web`, `scripts/build-web.sh`, `web/index.html`, `web/oshi_storage.js`, `make web` / `make web-serve`, CI `web` job, Playwright smoke test.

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
