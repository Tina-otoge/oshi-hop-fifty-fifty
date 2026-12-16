# AGENTS.md — rules for coding agents in this repo

## Workflow
- **Always build and commit before ending your task.** Run `make build` until it is green (plus `make test`
  and `make lint` when you touched code), then commit. Never end a task with a broken build or
  uncommitted work.
- All builds, tests, lint and APKs run in podman through the Makefile (`make build`, `make test`,
  `make lint`, `make smoke`, `make android`). Never install toolchains on the host.
- Stage explicit paths only. Never `git add -A` or `git add .`.
- **Never make sound. Every time you launch the game binary, pass `--volume 0`.** This covers
  `make run VOLUME=0`, `./target/release/slop-doodlejump --volume 0`, interactive runs and
  test runs alike. The owner works next to the speakers. Screenshot modes (`--screen-shot`,
  `--gallery-shot`, `--gallery`) are silent by default, but pass `--volume 0` to them anyway.
- Commit subjects are short and imperative. Keep commits focused.

## Content rules
- **No text-glyph icons.** Never use `[!]`, `<`, `>`, `-`, `+`, `?`, `*`, `[S]`, `[||]`, stars, check marks
  or similar characters as icons or markers. Draw them with `src/render/icons.rs`. Real words (`LOCKED`,
  `BACK`, `USE`) are fine.
- **No franchise names in player-visible text.** Keep the nod as a `// nod: X` code comment. Internal ids
  never change. Credits for owner-supplied MIDI in the `assets/bgm/*.ini` sidecars are attribution, not nods.
- All content is original: broad archetypes, no lookalikes of specific characters, no real people.
  Agents never transcribe, compose from memory or download copyrighted songs.

## Code rules
- Comments only where they carry context the code can't. Never restate the next line.
- Android perf: no per-frame allocation-heavy drawing.
- Platform-specific code (fs, `Instant`, threads, JNI) stays behind small functions; the `web-port`
  branch merges master.

## Docs
- Engineering: `.agent/PLAN.md` (stack, commands, screenshot QA, layout, conventions, MIDI pipeline,
  Android, CI).
- Design and taste: `.agent/DESIGN.md`, plus `.agent/DESIGN-BACKGROUNDS.md` and `.agent/DESIGN-ROSTER.md`.
- Chat triggers: `docs/chat-triggers.md`.
- Unless explicitly asked to, do not update `README.md`. When making changes
  that drifts off what the README currently describes, notify the user about it
  in your turn, catching their attention "This probably needs an update in the
  README, xxx changed to yyy" (example).
