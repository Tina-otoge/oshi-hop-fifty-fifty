# HANDOFF — OSHI HOP: 50/50 (master architect, session 3 → successor)

Read `.agent/PLAN.md` (engineering plan; "Session 3 notes", "MIDI pipeline", "UI requests" sections and the M/G/C task table)
and `.agent/DESIGN.md` (taste; §14 = MIDI tracks UX) first. This file is NOT committed.

## 1. Current state (2026-12-15)
- Branch `master`, last pushed commit **9b8d5d3** "Uncover Mochi-tan's eye and document the MIDI pipeline plan".
  Session commits, in order: 23790f1 (Android root-crate APK setup), ace1d36 (danmaku chat + cracked one-time platforms),
  a6aac3a (build-android.sh picks `<bin>.apk` newer than a marker), 672c4e9 (MIDI importer), f0f6d79 (locked chars at full look in
  char select + `char_select_locked` shot), e038353 (MIDI registry/manifest/slot overrides/loading), a62b949 (MIDI role reduction
  lead/bass/harmony/drums), 9b8d5d3 (Mochi-tan eye fix, .gitignore `/.claude/` `/.android/`, PLAN).
- Committed tree verified in an isolated worktree: `make build` ok, `make test` **174 passed / 0 failed / 1 ignored**, `make lint` clean.
- Uncommitted in the main checkout (all from the unfinished glass task G1; its agent died mid-task):
  - `src/render/platforms.rs` — in-progress glass redraw of `PlatformLook::CopiumGlass` + translucent triangle shards. Fails clippy:
    dead code `design_local` (~:371) and `too_many_arguments` on `shard` (~:217). Compiles.
  - `src/render/gallery.rs` — gallery QA additions for glass (intact / mid-shatter).
  - `src/main.rs` — `--shatter <t>` flag for `--gallery-shot` to freeze a mid-shatter frame.
- Untracked owner-supplied MIDI files (owner authorized committing them; not committed yet because their manifest entries/ids aren't
  done): `assets/midi/schale_coffee_break.mid`, `turf_final_spurt.mid`, `hologram_tubers.mid`, `ninja.mid`. NOTE: build.rs embeds every
  `.mid` in the folder, so local builds already include them (hologram/ninja appear as auto ids `midi_<stem>`, B gacha) — give them
  explicit ids before committing them. `unpaid_overtime.mid` is still being produced by a separate conversion agent; do not touch it
  or its source audio.
- Known MIDI issue: at e038353 both slot overrides (RE Aoharu, Umapyoi) are rejected as `TooLong` (MAX_LOOP_SECONDS = 240 in
  src/audio/midi.rs) and fall back to the original synth songs. Unclear whether the songs really exceed 4 min or tempo/length
  parsing is off — render them and check (length, loop point, lead present, no silent stretches, no clipping); never edit the files.
- Android: root game APK builds in the container (`make android-image && make android ANDROID_ARGS="--crate ."` → `android/dist/oshi-hop.apk`,
  3.7 MiB, arm64/armv7/x86_64, package `dev.tinaotoge.oshihop`, minSdk 26/target 36). Save path = `Context.getFilesDir()` via JNI
  (src/save.rs `android_files_dir`) → `/data/user/0/dev.tinaotoge.oshihop/files/save.json`; custom MIDI dir `.../files/midi/`.
  **Device/emulator runtime unverified**: a stale emulator container `jovial_davinci` holds the AVD lock in volume
  `slopdj-android-emu`; stopping it was denied by the permission system — ask the owner to run `podman rm -f -t 1 jovial_davinci`,
  then `.android-scratch/emu-test.sh` (as root in the android image, `--device /dev/kvm`, `-v $PWD:/work:z -v slopdj-android-emu:/emu:z`).
- GitHub "Build" workflow has NOT been run this session (last green run was for 0243671). Owner notification NOT sent.

## 2. What remains with the master architect (you)
1. **Glass decoy visibility (G1, in progress, uncommitted)** — owner feedback supersedes the first spec: at a glance it must read as a
   solid, landable platform (it's bait), glass second. Same footprint, thickness and dark ink outline weight as normal pads; body alpha
   ~0.65-0.8, pale icy tint close to the skin's normal pad color; subtle tells: one or two diagonal white sheen streaks, a small glint,
   a thin light hairline crack (not a deep fissure). Distinct from Ghost Ping pads (those are the see-through ones), readable on every
   background and skin (incl. the new backgrounds once they land). The shatter into translucent angular triangle shards that catch
   light is fine as is. Keep the existing `crack_of` tests passing. QA: screenshots in play next to normal pads on 2-3 skins and
   backgrounds at actual in-game scale (not zoomed) + gallery intact/mid-shatter; check them yourself. Fix the 2 clippy errors.
   Commit "Draw the decoy pad and its shards as glass" with platforms.rs, gallery.rs, main.rs.
   (Lesson: the G1 implementer died on "more than 20 images" — tell implementers to view at most ~10 screenshots per task.)
2. **Racco / Sensei-Chan hair (owner-approved, not started)** in `src/render/characters/roster_a.rs`. Do NOT change the mochi_tan numbers.
   - Racco (`racco`), too spiky: replace the 4 needle spikes with chunky blunted tufts, tips at y ≈ -44/-45.5/-44 (head top ≈ -40):
     `[(-12.5,-34.0),(-15.5,-40.0),(-12.0,-44.0),(-6.0,-38.5)]`, `[(-7.5,-38.5),(-6.0,-45.5),(-2.5,-44.5),(0.0,-40.5)]`,
     `[(-0.5,-40.5),(2.5,-45.5),(6.0,-44.0),(7.5,-38.5)]`, plus a low right tuft `[(6.5,-38.5),(11.5,-42.5),(13.5,-39.5),(12.5,-33.0)]`.
     Bangs depth 4.0 → 2.4 (apex ≈ -30.1, clearing eye tops at -29). Gold lock line (-3,-39.5)→(-5.5,-49) becomes (-3,-38.5)→(-5,-44.5).
     Gold triangle (2.5,-33),(6,-33),(3,-27.5) becomes (2.5,-33),(5.5,-33),(3.8,-30.2).
   - Sensei-Chan (`sensei_chan`), hair too long: back hair `Rect::new(-13.5,-38.0,27.0,25.0)` height 25.0 → 17.5 (ends y -20.5,
     shoulder bob); side locks bottom -18.5 → -21.5 (lock polygon and its mirror).
   - Numbers are a starting point. Check: tidy silhouette, no gaps around the head outline, both eyes fully visible incl. specular dot
     in both facings, halo and uniform unchanged. Before/after gallery crops, checked yourself.
3. **Unpaid Overtime intro + loop markers** (MIDI pipeline, src/audio/midi.rs + synth/audio as needed): read `loopStart`/`loopEnd`
   marker meta events (and optional manifest `loop_start`/`loop_end` in ticks); play the intro once, then loop [loopStart, loopEnd)
   seamlessly with no click at the join; files without markers keep looping at the song end. Test with a generated original MIDI with
   markers. Track entry: id `unpaid_overtime`, title "Unpaid Overtime", credit "Arrangement supplied by owner", A-rank gacha by default
   (rank on one easy-to-change manifest line), 9th BGM; if the file is absent the entry must fall back gracefully (skip/hide + warning,
   never fail the build). Note: the "new BGM entries" (counts/copy for 8th-10th tracks) are on the owner-queue branch — coordinate so
   the entry isn't added twice; the loop-marker mechanism is yours. The conversion agent's report (BPM, loop points, quality notes)
   will be forwarded by the coordinator.
4. Finishing duties (owner's original steps): run the GitHub Build workflow (all targets incl. Android) on the final pushed master
   commit, confirm it passes (fix + rerun if not); then notify the owner with `scripts/send_to_owner.sh` (read it first for usage) with a
   short summary incl. what's unverified (device runtime).

Unassigned / confirm with the coordinator before starting: M3 (MIDI credits in Jukebox rows/deck card, BUNDLED/CUSTOM pills, empty
state, broken rows, in-run NOW PLAYING toast, gacha reveal credit, README section — DESIGN §14) overlaps the owner-queue branch's
Jukebox preview work; verifying the RE Aoharu / Umapyoi renders (TooLong fallback above).

## 3. Owner request queue — taken by the owner-queue branch (DO NOT START)
Another session works these on its own branch in `.claude/worktrees/agent-a02b882f569ad7305` (from a62b949). Listed with specifics
for reference / review when it merges:
1. **No text-glyph icons** (project-wide rule): procedural icon set (e.g. src/render/icons.rs; center/size/color; 2 px ink outline,
   palette colors; no font glyphs/emoji/bitmaps). Known spots: main_menu.rs:148 "[!]" → notification dot/badge; widgets.rs:93
   "< BACK" → arrow icon + "BACK"; game/hud.rs:156 "<"/">" touch arrows → chevrons (tap zones unchanged); gacha.rs:306/309 "<"/">"
   → `icon_button` chevrons; gacha.rs:273 "TARGET: NAME [S]" → rarity rank badge; jukebox.rs:150 "> title" → equalizer/note icon;
   settings.rs:286/289 "-"/"+" → icons; gacha/pull.rs:158 "?" → sparkle/sealed-card icon; padlock icon for all LOCKED states. Keep real
   words ("LOCKED", "BACK").
2. **Franchise names out of the UI**: drop parentheticals in content.rs archetypes ("(HSR)", "(Blue Archive)", "(ZZZ)", "(Umamusume)",
   "(WuWa)") and BGM moods ("(… nod)"), keep as `// nod: X` comments. Rename (designer picks original names; keep internal ids):
   "Endfield Conveyor" BGM, "Endfield Industrial" skin, "Endfield Zipline Pylons", "Schale Coffee Break" BGM (it's the RE Aoharu MIDI
   slot; only the fallback display title changes), "endfield"/"Endfield" in chat/quips (copy.rs:43, :201). Keep real-song credits in
   assets/midi/tracks.json as attribution. Rule goes in DESIGN.md.
3. **Chat after death**: danmaku keeps scrolling on game over (over dimmed playfield, behind panel/buttons; respect CHAT COMMENTS);
   new pools in copy.rs (lament, encouragement/oshi support, PB-in-death, short run, high run, cause-specific: fell / enemy / glass
   decoy — expose cause from Game, waiting/lurker pool); burst at death then trickle every 0.7-1.5 s tapering but never stopping;
   session chat memory, no back-to-back repeats; retry resets, menu drops chat. Tests + game-over shots (normal and PB).
4. **Chat activity curve**: one `activity(height_m)` curve drives ambient rate, burst sizes, event chances. 0-999 m run ≈ 0-3 comments
   total; ramps roughly ∝ score from 1,000 m, capped; M250/M500 ≤ 1 line, M1000 first real burst; events < 1,000 m ~10-15 % single line;
   new-PB bursts 1-2 lines below 1,000 m; after-death chat follows the final score. Keep shot_chat. Tests: 0→900 m ≤ 3 comments,
   monotonic over 500/1,000/2,500/5,000 m, under lane cap. Curve in DESIGN.md.
5. **Jukebox locked previews**: preview any track; USE disabled and try_equip refuses locked; "PREVIEW - not owned" on deck card;
   leaving the Jukebox restores the equipped BGM; shuffle/run BGM only owned; same for bundled MIDI; custom MIDI always owned. Tests + shot.
6. **Shop previews** (src/ui/gacha/shop.rs): row body tap = focus + preview, pill tap = buy, Space previews, drags do nothing; stage
   panel above the list (character animated + perk; hat/trail/skin via `wardrobe::preview`; background; BGM plays with equalizer icon,
   "PREVIEW", title, mood, MIDI credit; tap again stops; leaving/switching tabs/banners restores BGM; buying while previewing keeps it).
   Reuse jukebox/wardrobe code; featured TARGET on the banner tappable to preview. Tests + 4 shots.
7. **Controls hint**: first 10 s of run time (pause freezes), fade in, ~0.5 s fade out; desktop keycap icons (left/right "move",
   up or SPACE "shoot"; bindings Left/A, Right/D, Space/Up/W in ui/play.rs ~191-205); touch variant matching hud.rs zones + SHOOT button;
   switch on last input type; lower third, not covering spawn/danmaku/HUD; copy in copy.rs (designer); Settings toggle only if trivial.
8. **Unlockable backgrounds**: ~6 + sketchbook default (designer: name, mood, procedural recipe, unlock mix of B/A gacha + milestones),
   contrast with every skin/glass pad/chat; Wardrobe 4th tab "Backgrounds" (locked shown in full + LOCKED, not equippable); content,
   gacha, shop, milestones, save `equipped_background` (old saves load), counts/copy; Android-smooth (cache static layers). Tests + shots.
9. **New BGM entries**: `hologram_tubers` (8th, "Hologram Tubers", credit "MIDI arrangement supplied by owner", A gacha, format 0 →
   split voices by channel), `ninja` (10th; designer picks an original ninja-themed parody-nod title; credit "MIDI arrangement supplied by
   owner"; A gacha), Unpaid Overtime entry (9th) — counts/copy ("7 original chiptune BGMs") updated, old saves load, render checks.
   RE Aoharu credit "Blue Archive OST (Mitsukiyo) - MIDI arrangement supplied by owner"; Umapyoi credit "Umamusume: Pretty Derby - MIDI
   arrangement supplied by owner" with composer left blank. Never transcribe/download songs.
10. **30 more characters** (38 total; ~12 B / 12 A / 6 S; designer writes DESIGN §3.4 recipes + perks; distinct silhouettes at 36x46;
    original; batches of ~10 with gallery QA, eyes not hidden by hair); scrolling char select; re-check rates/pity with 11 S-ranks;
    Exchange Shop, milestones, counts, save compat; tests; Android build.

## 4. Standing rules
- Builds/tests/lint/Android only in podman containers via the Makefile (`make build|test|lint|smoke|android-image|android`); never
  install toolchains on the host. Host binary `target/release/slop-doodlejump` runs on the host (DISPLAY=:0) for
  `--shot-screen <screen> <png>` / `--gallery-shot <png> [--height h] [--skin n] [--flip]` QA.
- No text characters as icons/markers ("[!]", "<", ">", "?" etc.): use drawn icons. Tell every implementer.
- No franchise names in anything the player sees (nods only as code comments); attribution credits for owner MIDI are allowed.
- Comments only for non-obvious context (why, upstream bugs, external constraints); never restate code.
- Original content only; agents never transcribe, compose from memory, download or bundle copyrighted songs — owner supplies MIDI.
- Commit trailer: blank line + `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Focused commits; stage by explicit path,
  never `git add -A`/`.` without checking the list. Pushing to origin master and running workflows is authorized.
- Never commit: scripts/discord.json, .local/, dist/, target/, android/dist, .android/, .android-scratch/, .audio-check/, .claude/,
  this HANDOFF.md, any .mid the owner did not supply.
- Platform-specific code (filesystem, JNI, Instant, threads) stays behind small functions; note in PLAN.md if save.rs, audio setup or
  the MIDI runtime scan is restructured (the web port merges master).
- At the end: run the Build workflow on the final commit, then `scripts/send_to_owner.sh` (read it first).

## 5. Coordination
- Web (wasm32) port: separate architect on branch `web-port` in `.claude/worktrees/`, merges master regularly, adds cfg(wasm32) seams
  for save storage, data dir, runtime MIDI scan, audio buffer creation; will PR to master.
- Owner-queue branch: `.claude/worktrees/agent-a02b882f569ad7305` (items in §3).
- Unpaid Overtime: a separate agent converts the owner's audio to `assets/midi/unpaid_overtime.mid` with loopStart/loopEnd markers.
- Subagent quirks seen: default model once failed auth (fixed); an implementer died after reading > 20 images.
