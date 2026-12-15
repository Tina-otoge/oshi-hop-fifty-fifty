# OWNER QUEUE — branch `owner-queue`

Worktree: `/home/tina/Projects/slop-doodlejump/.claude/worktrees/agent-a02b882f569ad7305`
Branch: `owner-queue` (cut from master a62b949). The owner-queue architect owns master: merge owner-queue into master
(normal merge) at green checkpoints and push both. Never force-push.
Engineering conventions: `.agent/PLAN.md`. Design/taste: `.agent/DESIGN.md`
(+ `.agent/DESIGN-BACKGROUNDS.md`, `.agent/DESIGN-ROSTER.md` for the new content).

## Standing rules (apply to EVERY task)
1. **No text-glyph icons.** Never use `[!]`, `<`, `>`, `-`, `+`, `?`, `*`, `[S]`, `[||]`,
   stars, check marks or similar characters as icons/markers. Draw them with
   `src/render/icons.rs`. Real words (`LOCKED`, `BACK`, `USE`) are fine.
2. **No franchise names in player-visible text.** Keep the nod as a `// nod: X` code
   comment instead. Internal ids never change. Real-song credits in
   `assets/midi/tracks.json` are attribution, not nods — leave them.
3. All content original: broad archetypes, no lookalikes of specific characters, no real people.
4. Builds/tests/screenshots in containers only, via the Makefile (podman). Nothing on the host.
5. Every commit: `make test` + `make lint` green. Subject = short imperative. Last line:
   `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`
6. Never `git add -A` / `git add .`. Stage explicit paths. Never commit
   `scripts/discord.json`, `target/`, `dist/`, `.local/`, `android/dist`,
   `.android-scratch/`, `.audio-check/`, `assets/midi/schale_coffee_break.mid`,
   `assets/midi/turf_final_spurt.mid`.
7. Comments only where they carry context the code can't. Never restate the next line.
8. Android perf: no per-frame allocation-heavy drawing.

9. Owner-request specs: `/home/tina/Projects/slop-doodlejump/.agent/HANDOFF.md` §3 (uncommitted,
   main checkout) and `/tmp/claude-1000/s/203199252321/scratchpad/owner_request_briefs.txt`.
10. Screenshot QA: host binary `target/release/slop-doodlejump --shot-screen <screen> <png>` /
    `--gallery-shot <png>` (DISPLAY=:0, built by `make build`). View at most ~10 images per task.
11. Commit trailer is the Claude one above (PLAN.md's Copilot trailer is obsolete).
12. Platform-specific code (fs, Instant, threads, JNI) stays behind small functions (web-port merges master).

## Ownership
This branch's architect now owns master too (no parallel master session). At each green
checkpoint owner-queue is merged into master (normal merge) and both are pushed. Never force-push.

## Task list
| # | Task | Status | Commit |
|---|------|--------|--------|
| 0 | Bootstrap: branch rename, bundled MIDI assets, .gitignore | done | 3942a40 |
| 0b | Merge origin/master (1560555) | done (176 tests, lint clean at 1cdc223) | fe26cf0 |
| V | Verify partial state: uncommitted --skin glass-row shot code, design docs, review 1cdc223 (make test/lint, render the 2 slot overrides) | in progress | |
| G | Glass decoy check/retune vs owner brief 13:37:42 (in play, 2-3 skins; recheck on new backgrounds in task 7) | pending | |
| R | Racco/Sensei hair (done on master 1560555): verify Racco with and without hat | pending | |
| D1 | Designer: franchise renames, after-death chat pools, controls-hint copy, ninja title ("Kunai Commute"), DESIGN rules, icon set §15 | done (uncommitted DESIGN.md) | |
| D2 | Designer: 7 unlockable backgrounds → `.agent/DESIGN-BACKGROUNDS.md` | done (uncommitted) | |
| D3 | Designer: 30 new characters → `.agent/DESIGN-ROSTER.md` (12 B / 11 A / 7 S, 3 batches) | done (uncommitted) | |
| 1a | `src/render/icons.rs` procedural icon set + `widgets::icon_button` | pending | |
| 1b | Replace every text-glyph icon at its call site | pending | |
| 2 | Franchise-name sweep + item renames (ids unchanged) | pending | |
| 3a | Chat volume = one `activity(height_m)` curve; very rare below 1000 m | pending | |
| 3b | Danmaku keeps scrolling after death + new reaction pools | pending | |
| 4 | 10 s controls hint with drawn keycaps (desktop + touch variants) | pending | |
| 5a | Jukebox: preview locked tracks, MIDI rows/credits/toast (PLAN M3) | pending | |
| 5b | Spark Exchange Shop: preview before buying | pending | |
| 6a | MIDI: explicit ids + A rank for `hologram_tubers` and `ninja`; fix the TooLong rejection of the two slot overrides | pending | |
| 6b | MIDI: loopStart/loopEnd intro+loop support, `unpaid_overtime` entry | pending | |
| 7 | Unlockable backgrounds as a cosmetic category | pending | |
| 8 | 30 new characters (batches of ~10) + char-select scrolling | pending | |

| NP | Now-playing chip (owner): drawn above all elements (result screen incl.) on main menu + all play states, tap toggles master mute (`save.muted`, sliders preserved, struck-note icon) | done | b672e67 |
| S | Remove shooting (owner 2026-12-15): pellets, SHOOT button, quick-tap fire, Shoot sfx, shoot input; Lag Spikes dodge-only + generator keeps 56 px clear of the reachable chain; Zero Cycle = no stomps; Twin-Wan +15% springs only; roster perks Overclock->Safe Mode, Hotfix, Foxfire rewritten (DESIGN-ROSTER) | pending (after wave 1 merges) | |
| 11 | Item icons: hats/accessories on a neutral silhouette, not Mochi-tan | done | f6894e2 |
| C2 | Data-driven chat: one Markdown file per trigger in assets/comments/ (YAML frontmatter: cooldown, chance, burst min/max/scale/steps, loud, colored share, window/threshold; body = one comment per line, no list markers), embedded via build.rs, validated by tests; move all pools out of copy.rs; then the planned triggers in docs/chat-triggers.md (fresh-pad streak + frenzy, money/whale rush, loop, combo, clutch, wrap); maintenance comment in danmaku.rs; flip doc rows to live | pending (after oq/chat merges) | |
| Y | Character data as YAML (owner): one assets/characters/<id>.yml per character replacing the CHARACTERS/character ITEMS data in content.rs (name, rank, source/price, archetype, perk key, perk name/desc, blurb, reveal, roster order); top-of-file YAML comment `# Reference: ...` naming what it directly references (or `none (original design)`); embedded via build.rs, validated by tests (unknown keys, perk keys, unique ids/order, franchise names only allowed in comments). Drawing recipes stay in Rust. Skills too (owner): one assets/skills/<id>.yml per perk (name, description shown in UI, and every tuning number the perk code uses: percents, cooldowns, radii, counts) with the same `# Reference: ...` comment; character files reference a skill by id; perk code reads its numbers from the skill file (behavior unchanged). Batch 3 characters and skills are written straight to YAML. | pending (after oq/roster2 + oq/chatdata merge) | |
| SC | Superchat economy (owner): drop Money crystals from generator/HUD/perks; danmaku superchat roll scales with Live Viewers (low-alpha colored pill, `superchat` SFX, `+N` money payout + HUD toast) per DESIGN §2.4/§3.1/§7.3.1 and docs/chat-triggers.md | pending | |
| 9 | README (PLAN task 7): MIDI folder/manifest/credits, new content | pending | |
| E | Special events (owner): rare (4%/screen, 400 m cooldown) after 1,000 m — glass/moving/wrap-loop gauntlets, money rush, enemy swarm, power shower; screen glow during, 8-superchat surge on completion (DESIGN §2.7) | done | see commit |
| 10 | Final: merge to master, push, Build workflow green on all targets, notify owner | pending | |

Notes: 1cdc223 (6a) raised MAX_LOOP_SECONDS 240 -> 300 and added explicit ids; tests pass but the
renders of the two slot overrides (length, loop, lead present) are still unverified. `ninja` title in
tracks.json is `PLACEHOLDER_NINJA_TITLE` until D1 lands.
