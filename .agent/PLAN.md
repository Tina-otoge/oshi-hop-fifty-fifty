# PLAN — OSHI HOP: 50/50 (engineering)

Vertical jumper in Rust + macroquad themed on weeb/VTuber/gacha culture, with unlockable
characters, BGMs, cosmetics and backgrounds. Taste, content, names, copy and economy live in
`.agent/DESIGN.md` (+ `DESIGN-BACKGROUNDS.md`, `DESIGN-ROSTER.md`); this file covers how it is built.
Chat triggers and volume: `docs/chat-triggers.md`.

## Hard constraints
- Nothing gets installed on the host. Every build, test, lint and APK runs in podman (rootless; no docker)
  through the Makefile.
- Host: Fedora 45, Wayland + Xwayland (`DISPLAY=:0`), PipeWire, SELinux enforcing, NVIDIA GPU. The build
  image is `fedora:45` (same glibc), so `target/release/slop-doodlejump` runs directly on the host.
- Targets: Linux, Windows, macOS, Android, and a wasm32 port on the `web-port` branch.

## Stack
- Rust edition 2024, stable toolchain inside the image.
- `macroquad 0.4` (with `audio`) for window, drawing, input and sound on every target.
- `midly` for MIDI import, `lewton` to decode the built Vorbis BGM tracks (pure Rust: Android + wasm),
  `serde` + `serde_json` for the save file. In-house xorshift RNG. `ffmpeg` only runs at build time.

## Commands
- `make build` / `make test` / `make lint` (clippy `--all-targets -D warnings` + `fmt --check`) /
  `make fmt` / `make smoke` (headless sim, no window) / `make run VOLUME=0` (host).
- `--volume <0..1>` pins the master volume for one process without touching the save. Agents always
  pass `--volume 0` (see AGENTS.md). Screenshot modes default to 0 when it is omitted.
- Android: `make android-image && make android ANDROID_ARGS="--crate ."` → `android/dist/oshi-hop.apk`.
- Screenshot QA (host binary, after `make build`):
  - `--shot-screen <screen> <png>` with a screen from `app::SHOT_SCREENS`; optional `--skin <id>`,
    `--background <id>`, `--height <m>`.
  - `--gallery-shot <png>` with `--page n`, `--height h`, `--skin n`, `--shatter t`, `--flip`.
  - `--gallery` opens the gallery interactively. `--force-unlock` unlocks everything for the session only.
  - View at most ~10 screenshots per task: agents have died from reading too many images.

## Layout
Module roots use `foo.rs` + `foo/sub.rs`, never `foo/mod.rs`. `src/lib.rs` declares the modules,
`src/main.rs` is a thin binary (arg parsing, window config).

| Module | Contents |
|---|---|
| `app.rs` | Screen state machine, fixed 60 Hz timestep, input mapping, shot mode |
| `content.rs`, `content/` | Static item/achievement tables; `characters.rs` (parses the per-oshi INIs), `copy.rs` (player-facing UI strings; danmaku chat lines live in `assets/chat/`), `tracks.rs` (BGM registry: built-in + bundled MIDI/recorded + custom MIDI), `backgrounds.rs`, `ini.rs` (the shared INI reader) |
| `economy.rs` | Banners, pulls, the oshi 10-pull 50/50 cycle, run payout, achievements (pure) |
| `save.rs` | `SaveData` (serde, `#[serde(default)]`), atomic write, data/MIDI dirs |
| `game.rs`, `game/` | Run simulation: player, platforms + generator, entities, events, danmaku chat, HUD, particles |
| `audio.rs`, `audio/` | Synth, built-in songs, SFX, WAV encoding, MIDI importer, recorded Vorbis decoder |
| `render.rs`, `render/` | Palette, shapes/sketch helpers, characters, hats, cosmetics, backgrounds, platforms, drawn icons, logo, QA gallery |
| `ui.rs`, `ui/` | Screens (title, main menu, char select, gacha, wardrobe, jukebox, achievements, settings, play) and widgets |

## Conventions
- Logical resolution 480x800, letterboxed through `Camera2D` on resize.
- Pure logic (physics, generator, economy, synth, MIDI, content) has no macroquad types and is unit-tested
  in `#[cfg(test)] mod tests` inside the module, so tests run without a display.
- Content ids are snake_case `&'static str`. The save stores ids, never indices, and ids never change once
  shipped, even when the display name does. Old saves must keep loading.
- Corrupt save → renamed to `save.json.bak` and the game starts fresh; never crash.
- Platform-specific code (filesystem, JNI, `Instant`, threads, audio buffer creation) stays behind small
  functions so the `web-port` branch can merge master with `cfg(wasm32)` seams.
- No per-frame allocation-heavy drawing (Android). Static background layers are cached as prebuilt `Mesh`
  vertex lists; no render targets.
- Icons are drawn (`render/icons.rs`: `fn name(c: Vec2, size: f32, color: Color)`, 2 px ink outline) and
  used through `widgets::icon_button`. Real-word labels (`OWNED`, `TARGET`, `AI GENERATED`) and `+N`
  number gains are fine. ORIGINAL / PARODY exist only as border/accent colors, never as text.

## Chat lines (`assets/chat/`)
Every danmaku pool is one editable Markdown file, `assets/chat/<event>.md` (`background/<bg_id>.md`
for the per-background ambient lines), embedded with `include_str!` and loaded once by `copy.rs`
through `text_lines`: one message per line, `#` headings and `<!-- ... -->` comments are skipped.
Attribute markers (`{count: N}`, `{superchat: true|false}`, the `{k}` milestone placeholder) stay
inline on the line, as they did in the old Rust arrays; docs/chat-triggers.md says which trigger draws
from which file. Adding a pool means a file plus one `chat_pools!` row in
`src/content/copy.rs`; a test fails on an orphan file or a file no pool reads.

## Character text (`assets/characters/`)
Every oshi has one editable file, `assets/characters/<id>.ini`, embedded by `build.rs` (the file stem
is the stable id). `src/content/characters.rs` parses them once at startup in `characters::ORDER` (the
roster/char-select order). Edit the INI to change a character's copy, no code change needed.
- Keys (all required): `name`, `archetype`, `blurb`, `reveal`. Extra reveal lines are `reveal2`,
  `reveal3`, ... Each is a main-menu/gacha line; the menu bubble picks one at random, never repeating
  the previous line back to back.
- `#` lines are comments. The franchise nod goes in one: `credits = Re:Zero (Rem)` (franchise + character).
  Comments are never shown.
- Values are ASCII only. Character names and blurbs do **not** live in `src/content.rs` or
  `assets/blurbs.md`; the `ItemDef` rows for characters carry `name: ""` and read the INI through
  `content::item_name`. Non-character blurbs stay in `assets/blurbs.md`; generic gacha lines stay in
  `assets/gacha_lines.md`.
- Adding an oshi: drop `assets/characters/<id>.ini`, add the id to `characters::ORDER` and a
  `Source::Gacha` row in `content::ITEMS`, then give it a sprite in `src/render/characters/` (until
  then it falls back to Mochi-tan's drawing and a default hat anchor).

## Save and data paths
- Save: env `OSHI_HOP_SAVE`, else `data_dir()/save.json`. Desktop `data_dir()` =
  `$XDG_DATA_HOME/oshi-hop` or `~/.local/share/oshi-hop`. Android = `Context.getFilesDir()` via JNI
  (fallback `/data/data/dev.tinaotoge.oshihop/files`).
- Custom MIDI: env `OSHI_HOP_MIDI_DIR`, else `data_dir()/midi/`.

## BGM pipeline
UX in DESIGN §14.
- All bundled BGM sources live in `assets/bgm/`: `*.mid` plus recorded `*.webm`, `*.mp3`, `*.opus`,
  `*.ogg`, each with an optional same-stem `<stem>.ini` sidecar. `build.rs` embeds them into
  `$OUT_DIR/bundled_bgm.rs` as `BundledBgm { file, kind, bytes, ini }`.
  - MIDI files are embedded as-is and imported at startup by `audio::midi`.
  - Recorded files are transcoded at build time with `ffmpeg` to mono 44.1 kHz Ogg Vorbis
    (`-c:a libvorbis -q:a 3`, ~96 kbps) in OUT_DIR, then embedded. Pure-Rust Opus decoding is not
    dependable, so the build pays the decode once; `lewton` (pure Rust, so Android and wasm too) reads
    the Vorbis at runtime in `audio::recorded`.
  - `ffmpeg` is in both containerfiles (`ffmpeg-free` on fedora:45, `ffmpeg` on the android image). When
    it is missing or a file fails, `build.rs` prints a `cargo:warning`, skips that track, and the build
    still succeeds. `cargo:rerun-if-changed` is emitted for every source and sidecar.
- A bundled track's id is always its file name without extension (`30k.webm` -> `30k`). There is no
  `id` or `order` key: renaming a file changes its save key (add the old id to `RENAMED_TRACK_IDS` in
  `src/save.rs`), and bundled tracks are listed by file name.
- Sidecar keys (all optional, `src/content/ini.rs` parses them): `title` (default: the file name with
  `_` as spaces, title-cased), `description` (Jukebox mood line), `credits`, `icon`
  (`music_note|heart|shield|sparkle|check|coin`), `unlock` (`gacha|default|<achievement id>`).
  - MIDI-only: `bpm_scale`, `channel.<0-15> = <preset>`, `start_bar`, and `loop_start`/`loop_end` (MIDI
    ticks).
  - Audio-only: `loop_start`/`loop_end` in **seconds** (default: the whole file loops), `volume`
    (gain `0..=2`, default `1`); the loop points clamp to the track length.
  - Unknown keys warn and are ignored. Bundled tracks only add rows; they never replace a built-in BGM
    slot. A file that is missing or fails to parse/transcode is hidden from Jukebox and gacha.
- Runtime custom files in `<data dir>/midi/` stay MIDI-only and are always owned, never in gacha.
  Optional same-name `.ini` sidecar (`title`, `description`, `credits`, `icon`; other keys ignored).
  Tracks load once at startup, with no rescan.
- Limits: MIDI file ≤ 1 MiB, loop body ≤ 300 s (`midi::MAX_LOOP_SECONDS`), ≤ 32 custom files, 40 min
  total rendered audio (`tracks::MAX_TOTAL_SECONDS`; a recorded track counts its whole decoded length).
  Files over a limit show as broken rows.
- Import: ticks quantized to 16th steps, first tempo only, reduced to NES-style roles (skyline lead, bass,
  one ≤ 2-note harmony, ch 10 drums → noise kit). Sidecar `channel.N` overrides win.
- Loop markers: `loopStart`/`loopEnd` marker or cue events (or sidecar ticks/seconds) play the intro once,
  then loop the body. Playback uses two sounds (intro one-shot, looped body) switched from
  `audio::update()`; recorded tracks use the same two-buffer split.
- Music policy: built-in BGMs are original. Third-party arrangements only come in as MIDI files the owner
  supplies. Agents never transcribe, compose from memory or download songs. Tests use generated MIDI only.

## Android
`cargo-quad-apk` (patched for edition 2024) in `Containerfile.android` (JDK 17, SDK 36, NDK 27.2). Package
`dev.tinaotoge.oshihop`, minSdk 26, arm64/armv7/x86_64, portrait. Config lives in `[package.metadata.android]`
in `Cargo.toml`; `scripts/build-android.sh` is shared with CI. Device runtime has not been verified on an
emulator yet.

## Git and CI
- Repo `github.com/Tina-otoge/oshi-hop-fifty-fifty` (private), branch `master`. The owner authorized pushing
  and running workflows. Never force-push.
- CI: manual `.github/workflows/build.yml` (`workflow_dispatch` with a commit and per-target toggles: Linux,
  Windows, macOS arm64/x64, Android). Build logic lives in `scripts/build-desktop.sh` and
  `scripts/build-android.sh` so the workflow stays thin.
- Owner notification: `scripts/send_to_owner.sh "<message>"` (Discord; credentials in the git-ignored
  `scripts/discord.json`).
