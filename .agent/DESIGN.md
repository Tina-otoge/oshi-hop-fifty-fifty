# OSHI HOP: 50/50 -- Game Design Specification

> **Chosen Direction**: **Sketchbook Stream Ascent** -- combining the crisp, immediately readable warm graph-paper DNA of classic Doodle Jump with 2024-2026 VTuber stream chrome and full-drama gacha pull animations.
> **Why**: Warm notebook contrast makes procedural SFML vector chibis, pastel accessories, and bold accent effects pop cleanly with zero external art assets, while giving every jump, milestone, and 10-pull instant meme charm.

> **Project-wide rules (every task, every screen; full text in §10 items 9-11)**:
> 1. **No text characters as icons or markers** (`[!]`, `<`, `>`, `-`/`+` buttons, `?`, `[S]`, `[||]`, `x2`, `*`, stars, check marks). Use the drawn icon set in §15. Real words (`LOCKED`, `BACK`, `USE`) are fine.
> 2. **No franchise name in the name or description of the item that parodies it.** That nod lives only as a `// nod: X` code comment. Franchise names elsewhere (chat, quips, comments) are fine. Owner-supplied MIDI attribution credits are attribution, not nods, and stay.
> 3. **All content original**: broad archetypes, no lookalikes of specific characters, no real people.
>
> In this document, ASCII layout sketches use `[ ... ]` only to outline a button. Anything written as `(icon: name)` is a drawn icon from §15, never text. Columns titled "Nod" are design notes for `// nod:` comments, never UI copy.

---

## 1. Concept, Title & Tone

- **Title**: `OSHI HOP: 50/50`
- **Subtitle**: `A Pity-Fueled Vertical Ascent`
- **Genre**: Endless vertical arcade jumper (Doodle Jump clone) with gacha collection & cosmetics.
- **Target Platform**: Desktop (Linux/Windows/macOS) & Android (portrait phone, touch-first), Rust + SFML (`rust-sfml`), `480 x 800` logical portrait resolution rendered through a resizable aspect-locked letterboxed SFML `View`.
- **Tone**: Playful, affectionate, self-aware 2024-2026 internet weeb/gacha/VTuber humor -- lively late-night Discord call energy, never mean-spirited and never wall-of-text cringe. All user-facing copy outside danmaku chat is **pure ASCII/Latin** (rendered with the embedded **Liberation Sans Regular/Bold** TTF font; no Japanese glyphs, no emoji). Chat lines may use kaomoji from the embedded **Noto Sans JP** subset (`assets/fonts/kaomoji-glyphs.txt`; see §7.3).
- **One-Paragraph Pitch**: Climb an endless sketchbook stream-tower as chibi parody-archetype VTubers and gacha protagonists, bouncing off Regular pads, Bumpers, and Bunny springs while dodging Clouds and Slimes. Every meter climbed grows your live stream viewer count -- and the bigger the audience, the more **Superchats** land in chat, each paying out **Moneys** to pull on the **Standard Oshi Banner** -- complete with glowing meteor reveals, 50/50 drama, and hard pity on your chosen target -- unlocking the oshi roster (`.agent/DESIGN-ROSTER.md`), BGMs (7 original chiptune tracks plus the owner-supplied MIDI and recorded tracks in `assets/bgm/`), 27 procedural cosmetics, and unlockable backgrounds (`.agent/DESIGN-BACKGROUNDS.md`).

---

## 2. Core Gameplay & Physics Feel

### 2.1 Controls
Desktop supports full keyboard AND mouse click navigation (mouse clicks share the unified touch tap layer defined in Section 13). Android is touch-first with an optional accelerometer tilt mode (full touch spec in Section 13).

| Action | Keyboard Primary | Keyboard Alt | Touch / Mouse | Notes |
|---|---|---|---|---|
| Move Left | `Left Arrow` | `A` | Hold left half (`ZONES`) / drag left / tilt | Smooth air accel, screen wrap-around |
| Move Right | `Right Arrow` | `D` | Hold right half (`ZONES`) / drag right / tilt | Smooth air accel, screen wrap-around |
| Pause / Back | `Escape` | `P` (gameplay only) | Tap top-right pause button (icon: pause) / top-left BACK button (icon: back arrow + word `BACK`) / right click / Android Back | Opens Pause overlay or returns. Right click never quits: it does nothing on the main menu and acts as a tap on the title |
| Quick Restart (Game Over) | `R` | `Space` / `Enter` | Tap `RUN IT BACK` | Instant new run |
| Menu Navigate | `Arrow Keys` | `W / A / S / D` | Tap any button/card; drag vertically to scroll lists | Keyboard + pointer always stay in sync |
| Menu Confirm | `Enter` | `Space` | Tap target (`>= 48x48 px`) | Equips, pulls, confirms |
| Switch Tabs | `Q / E` | `Tab` | Tap tab pill | Used in Gacha/Shop & Wardrobe |

### 2.2 Physics Feel Targets (60 Hz Fixed Timestep)
- **Logical Playfield**: `480 x 960 px` (was `480 x 800`; layout sketches below still use the 800 coordinates, see PLAN "Conventions" for how screens spread into the extra 160 px).
- **Player Hitbox**: `30 x 40 px` (visual chibi ~`36 x 46 px`, feet aligned to bottom of hitbox).
- **Gravity**: `1750 px/s^2` (terminal downward speed clamped at `950 px/s`).
- **Auto-Jump on Landing**: Swept downward collision check (`vy > 0`, player feet cross platform top surface from `prev_bottom <= plat_top + 4` to `curr_bottom >= plat_top`).
- **Normal Jump Impulse**: `vy = -730 px/s`
  - Peak jump height: `v^2 / (2g) = 152.3 px`
  - Time to apex: `0.417 s` (full hop ~`0.83 s`).
- **Horizontal Movement**:
  - Acceleration: `2600 px/s^2`
  - Max Speed: `380 px/s`
  - Deceleration (no horizontal input): `1800 px/s^2` (snappy, non-slippery).
- **Horizontal Wrap-Around**:
  - If `player.center_x < -16.0`, wrap to `496.0`; if `player.center_x > 496.0`, wrap to `-16.0`.
  - When `center_x < 24.0` or `center_x > 456.0`, render a wrap ghost copy shifted by `+480` or `-480` px for seamless crossing.
- **No shooting** (owner decision, 2026-12-15): the player has no attack. Enemies are stomped from above or dodged. Space / Up / W do nothing in play.
- **Camera**:
  - Upward-only tracking: `camera_top = min(camera_top, player_y - 340.0)`. Never scrolls downward.
- **Scoring & Height**:
  - `height_m = floor(max_climb_px / 10.0)` (10 px = 1 meter).
  - Flavor HUD **Live Viewers**: the displayed count rubber-bands (per-step spring `0.08` plus a smoothed random wobble of `±5%` of target) around the target `(max(50, exp(0.268 * sqrt(height_m) - 2.08)) + enemies_defeated * 15) * (1 + hype)` — anchors: ~50 below 500 m, ~600 at 1,000 m, ~20,000 at 2,000 m. Game-over shows the run's peak.
  - **Combo hype** (owner request, 2026-12-16): a hidden run-scoped multiplier on that target, `target * (1 + hype)`, never shown in the UI.
    - `hype` starts at `0` each run. Every fresh-pad combo step (including spring bounces that extend the combo) adds `0.005` while the combo is at most `100`; steps past 100 add nothing (the combo keeps counting, but stops feeding viewers). So one clean 100 combo is worth `+50%` viewers.
    - Breaking a combo (the streak resets to 0) **halves** `hype`, it never zeroes it. A crack that holds the streak changes nothing.
    - A jump that wrapped through a screen border and lands on a pad or bunny spring adds `0.02` hype (four combo steps), whatever the combo; a `WRAP!` popup marks it.
    - `hype` is capped at `1.0` (`x2` viewers), so several long combos stack up to the cap.
    - The displayed count keeps rubber-banding (spring `0.08`), so hype gains and losses ease in and out instead of jumping. Since the superchat roll scales with Live Viewers (§7.3.1), long combos also pay a little more.
- **Run-End Conditions**:
  - **Fall**: Player top drops below `camera_top + 830.0`. Immediately transitions to Game Over.
  - **Enemy Hit** (when not invulnerable and not stomping from above):
    - If **Shield** is active: shield shatters (`shield_break` SFX, screen shake `4 px` for `0.15 s`), enemy is knocked away, player gains `0.8 s` invulnerability flashing.
    - Otherwise: player enters a `0.45 s` tumble-out state (`vy = -260 px/s`, rotates `540 deg/s`, collisions disabled) until falling below bottom -> Game Over.

### 2.3 Platform Types
All platforms are `72 x 14 px` (unless noted) with a `2 px` `#24222E` ink outline and subtle `3 px` bottom highlight/shadow lip.

| Platform | Nod (code comment only) | Visual Recipe (Default Skin) | Behavior |
|---|---|---|---|
| **Regular pad** | Classic notebook | `#6EE7B7` body, `#34D399` 4px bottom lip | Solid unlimited bounces (`vy = -730`). |
| **Moving platform** | Arknights: Endfield | `#38BDF8` body, `#0284C7` lip, 3 tiny white drawn chevron strokes (not text) | Moves horizontally between `x = 16` and `x = 464 - 72` at `75..155 px/s`. |
| **Glass bait** | 50/50 copium | `#F59E0B` body, `#B45309` lip, 2 dark diagonal crack lines | **Does not bounce.** Shatters into 4 falling rect shards on touch (`break_pad` SFX). Spawned ONLY as extra decoys, never replacing the sole reachable path. |
| **Break after use** | Stream delay | `#C084FC` body, `#9333EA` lip, lighter dashed inner line | Gives 1-2 normal bounces (50/50 spawn roll, `BREAK_PAD_MAX_HITS`), then flashes white and vanishes in `0.20 s` (`ghost_pad` SFX). |
| **Bumper** | Arknights: Endfield | `72 x 16 px`, `#FACC15` body with 3 diagonal `#1E1B2E` hazard stripes, tiny cyan anchor light on center | Mega-bounce: `vy = -1050 px/s` (~`315 px` climb) + player does a quick `360 deg` front flip over `0.35 s`. |
| **Bunny spring** *(attachment)* | Zenless Zone Zero | `20 x 14 px` rounded charcoal pod (`#2D2A3E`) with 2 tall bunny-ear polygons and 2 glowing `#A3E635` dot eyes, perched on top of a Regular pad or Moving platform | Super-bounce: `vy = -1260 px/s` (~`453 px` climb), Bunny spring stretches vertically then rebounds, spawns 8 lime star particles (`spring` SFX). |

### 2.4 Power-Ups
Spawn floating `18 px` above normal Regular pads, gently bobbing `+/- 4 px` at `2.5 Hz`. Hitbox `28 x 28 px`. (There are no collectible sparkles/shards in the playfield anymore -- in-run money comes from Superchats in chat, §7.3.1.)

| Item | Nod (code comment only) | Visual Recipe | Effect |
|---|---|---|---|
| **Last Spurt boot** | Umamusume | Crimson boot silhouette (`#EF4444`) with gold wing triangle (`#FACC15`) & white sole | **`2.6 s`** jetpack flight at `vy = -1020 px/s` (~`265 m` climb). Invulnerable to enemies, spawns golden speed-lines & sparks. Brakes hard over the last `1.2 s` to `-400 px/s` while the camera runs ahead of the player (see Jetpack camera and braking, below). |
| **Student Halo** | Blue Archive / WuWa | Double concentric cyan rings (`#22D3EE` outer `24 px`, `#CFFAFE` inner `14 px`) spinning above head | **`1.6 s`** steady ascent at `vy = -760 px/s` (~`121 m` climb). Invulnerable while rising, emits expanding cyan ring particles every `0.15 s`. Brakes to `-300 px/s` over the last `0.9 s` with the camera running ahead (see Jetpack camera and braking, below). |
| **Shield** | Gacha whales | Silver medieval heater shield (`icons::shield`, `26 px`, `#D7DEE8`) over a soft `#F5F8FB` 50% glow, no mark inside | Grants a persistent glowing aura ring (`48 px` dia) around player that absorbs 1 enemy collision. Picking up a second while already shielded starts **Superstar**, below. |

#### Jetpack camera and braking (owner request, 2026-12-17)
"Jetpack" is shorthand for both flight power-ups, **Last Spurt boot** and **Student Halo**. So
the player can see oncoming enemies before the flight hands control back:

- **Camera runs ahead**: during either flight the camera lead grows from `340 px` to `560 px`
  (`JETPACK_CAMERA_EXTRA = 220`), ramping in at `500 px/s`, so the character sits lower on
  screen with more of the sky above visible. After the flight the extra lead settles back at
  `120 px/s`; the camera still only moves up, never down.
- **Heavy braking**: the end of the flight smoothstep-blends the speed down instead of a short
  clamp. Last Spurt: last `1.2 s` from `-1020` to `-400 px/s` (`SPURT_EXIT_*`). Student Halo:
  last `0.9 s` from `-760` to `-300 px/s` (`HALO_EXIT_*`).

#### Superstar (owner request, 2026-12-16)
Picking up a Shield while one is already active consumes the extra shield and turns the
character into a star for **`10 s`** (`SUPERSTAR_S`). Another shield during Superstar refreshes
the timer to full; it never stacks. Superstar and the Shield coexist and the shield stays
intact for the whole effect.

- **Shine**: a pulsing golden halo behind the sprite (soft `#FACC15` / `#FEF08A` glow layers, a
  bright double ring at `27-33 px` around the body) plus a soft gold tint on the torso only.
  The tint stays below the eye zone (`DESIGN-ROSTER` §0.1) so the face reads. Small gold /
  white 4-point star particles drift outward every `0.1 s`.
- **Timer**: the flight power bar above the head filled gold, with the remaining seconds; the
  last `2 s` (`SUPERSTAR_WARN_S`) flicker as a warning.
- **Jumps**: every bounce (normal, moving, ghost, spring) uses the stronger of
  the pad's own launch and the Bumper launch (`vy = -1050 px/s`), and sets the `0.35 s`
  salto (`FLIP_TIME`). Bounces still count for the fresh-pad combo, and glass decoys still
  shatter instead of giving a free landing.
- **Enemies**: touching any enemy from any direction pops it (`defeat`: stats, `EnemyPop` chat,
  particles) without hurting the player or spending the shield.
- **Rules**: not doomed while active (like a flight power-up), ends on death or a new run, never
  saved.
- **Feedback**: `SUPERSTAR!` popup, the `superstar` SFX (quick rising star chime, `~0.7 s`), and a
  3-line burst from `assets/chat/superstar.md`.
- **Labels**: `SUPERSTAR` (gold, `16 px`) in the bottom event label slot, one line above it when an
  event label or `UNRECOVERABLE` is showing; `invincible` and `super jump` on two lines under the
  feet (ink on a white outline). Both flicker with the timer over the warning seconds.
- **Music**: an original 4-bar star loop (`songs::superstar`, A major, `176 BPM`) replaces the run
  BGM, which keeps playing muted and comes back where it would be. Over the warning seconds it
  switches to the same loop at `1.35x` tempo; a refresh drops it back to normal tempo. Both
  variants are pre-rendered at load (`audio::Jingle`) since macroquad has no playback rate.

### 2.5 Enemies & Hazards
First appears above `350 m`. Spawn rules: max `1` enemy per `420 px` vertical band; never spawns within `30 px` of a single mandatory platform's center.

| Enemy | Nod (code comment only) | Visual Recipe | Behavior & Defeat |
|---|---|---|---|
| **Slime** | Artifact / Echo RNG | `38 x 28 px` red teardrop slime (`#F87171` fill, `#DC2626` base shade, white gloss, slanted angry eyes under heavy brows) | Bobs vertically `+/- 8 px` in place. **Stomp** from above (`vy > 0`, player feet above enemy center) -> bounces player `vy = -820 px/s`, enemy squashes & pops. |
| **Cloud** | Gacha salt | `48 x 30 px` 3-circle puffy cloud (`#64748B`, dark brow `#1E293B`, 2 light-blue `#38BDF8` tear drops below) | Patrols horizontally across `x = 40..440` at `95 px/s`. Stompable (`vy = -820 px/s`). |

### 2.6 Difficulty Ramp & Guaranteed-Solvable Generator
The generator maintains `highest_plat_y` and generates upward in steps until `highest_plat_y < camera_top - 250`.
Every step spawns **1 guaranteed-reachable platform** at `y = prev_y - rand(min_gap..max_gap)`. Because `max_gap` never exceeds `136 px` (comfortably below the `152.3 px` normal jump apex) and horizontal wrap-around allows reaching any `x` across `480 px` within `0.63 s` (jump duration `0.83 s`), every sequence is guaranteed solvable. Optional bait decoys, Power-Ups, and Enemies are layered on top.

| Height Band | Gap (px) | Regular | Moving (Speed) | Break after use | Bumper | Bait decoy % | Bunny spring % | Power-Up % | Enemy % (per 420px) |
|---|---|---|---|---|---|---|---|---|---|
| `0 - 300m` | `46 - 84` | 90% | 10% (`75 px/s`) | 0% | 0% | 0% | 14% | 3% | 0% |
| `300 - 800m` | `58 - 104` | 60% | 22% (`95 px/s`) | 12% | 6% | 10% | 11% | 4% | 28% (Slime) |
| `800 - 1800m` | `72 - 120` | 38% | 32% (`120 px/s`) | 20% | 10% | 16% | 9% | 4% | 42% (Slime/Cloud) |
| `1800 - 3500m` | `84 - 130` | 24% | 38% (`140 px/s`) | 28% | 10% | 20% | 8% | 3.5% | 55% (All) |
| `3500m+` | `92 - 136` | 18% | 44% (`155 px/s`) | 30% | 8% | 22% | 7% | 3.5% | 65% (All) |

*Note*: Starting floor at `y = 740` always has 5 evenly spaced Regular pads across the screen plus 1 guaranteed pad at `y = 660` directly above player spawn (`x = 240, y = 700`) so runs never start unfairly. The first screen also always has two teaching pads beside the path (off the guaranteed chain, `190 px` to the side of a path pad at the same height): one Break-after-use pad (`y <= 590`, 1 or 2 hits like every break pad) and one Glass bait decoy (`y <= 470`), so players can safely learn what both do off the guaranteed chain before they matter on the real path (owner request).

### 2.7 Special Events (rare, 1,000 m+ only)
Above **1,000 m** only, the game rolls once per screen (80 m) with a **4%** chance to start a special event; after one ends there is a **5-screen (400 m)** quiet stretch before another can roll, so events stay rare (about one per ~2,000 m climbed). The event zone starts at the generation frontier (about a screen above the roll, where the event-themed content spawns), so the ruler draws a **dashed line in the event color with the event name** there and a **black-and-white checkered finish line** at the zone's end (the generator only themes pads below it, so the event content stops at the line instead of running on for its lookahead); the alert (chat burst, label popup, sfx) and the screen glow (pulsing wash + border, bottom progress bar, event label) fire only once the player reaches that start line (the same height crossing the milestone confetti uses). When the climb passes the finish line, a **surge of 8 superchats** pays out at once (`Event` chat pool lines, all forced superchats).

| Event | Duration | Effect on the generator |
|---|---|---|
| **Break Platforms Gauntlet** | 3-5 screens | Only break-after-use pads on the guaranteed path, each with the same 50/50 1-or-2 hit spawn roll as everywhere else (no all-one-hit ladder); glass decoys are suppressed while the event runs |
| **Moving Platforms Madness** | 3-5 screens | Only Moving platforms on the guaranteed path |
| **Wrap Loop** | 2-3 screens | Only jumps that require the screen wrap: path pads are static with gap `124..136 px` and `|dx| > 256 px`, so the wrap distance is the only reachable one |
| **Money Rush** | `10 s`, time-bound | No layout change; a forced superchat pair every `0.5 s` while active. **Not height-bound**: triggers at random times (its own per-second roll above 1,000 m, `1/90` per roll, 60 s quiet after) and lasts a fixed 10 s regardless of height, so standing still never farms it; it has no start/finish lines on the ruler and alerts immediately |
| **Enemy Swarm** | 3-5 screens | `4` enemies per 420 px band instead of 1 (fairness rules unchanged) |
| **Power Shower** | 3-5 screens | A power-up on every plain pad plus one extra floating nearby |

Event reveal (start line reached; immediately for Money Rush) also fires a 3-line `Event` chat burst and a floating label popup at the player. The five height-bound kinds roll uniformly on the per-screen roll; Money Rush rolls on its own random timer instead. Code: `src/game/events.rs`, generator override in `src/game/platforms.rs`, lifecycle in `src/game.rs` (`update_event`).

### 2.8 Stages (owner request)
The climb is split into **Stage 1** (floor to 2,500 m), **Stage 2** (2,500 m) and **WORLD'S END** (5,000 m, subtitle
"infinite", no end). Each stage line is a big checkered finish line on the ruler (3 rows of 16 px cells, gold posts at
both edges, the stage name on a rainbow ribbon) that replaces the milestone rainbow line at that height.

**Transition** (`src/game/stages.rs` timeline, 3.4 s, world frozen, chat keeps running): a negative-color bubble grows
out of the player and shrinks back into it (0.9 s, a white mesh drawn with a `1 - destination` blend, no read-back),
the stage title pops in mid-screen, every pad, pickup and enemy poofs away from the bottom of the screen to the top,
the background crossfades to the stage's look, then the new layout is revealed from the top down. Control comes back
on a plain safe pad 70 px under the player: no full-width floor; nothing on it; no pad, pickup or horizontal mover in
the 230 px above it; no up/down mover's sweep in its column; no enemy band within 600 px. Bouncing on it forever is
safe. Any running special event stops at the line, and any flight power-up ends at it, so the player drops onto the
safe pad. Chat: 6-line `New Stage` burst. Sound: the BGM stops for the whole transition and starts over from its top
when control returns; `stage_boom` plays with the bubble, `brick_break` as pads are cleared, `pad_click` as new ones
are revealed.

**Background looks follow the stage**, not the height: look 1 for all of Stage 1, look 2 for Stage 2, look 3 for
World's End, look 4 from 7,500 m (`stages::background_height`).

**Stage 2 mechanics** (stay in World's End):
- **Spikes**: a 16 px wide row of three spikes on a pad top, on 5% of path pads without a bunny or pickup and 15% of glass decoys.
  Only *landing* on the spikes kills (jumping up through is safe; the rest of the pad is a normal landing). Death plays
  the enemy animation (gray, tip over, drop), cause `spike`, but it is not an enemy: no kill or miss is counted. With
  a Shield the spikes and the whole shield are spent (any hits left included) and the bounce goes on; with Superstar
  the spikes break. Stat **spikes dodged**: each spiked pad counts once when the player lands on any pad above it.
- **Energy Drink** (pickup, ~22% of power-up rolls): 10 s of the Superstar jump boost (bumper launch on every bounce),
  no salto and no invincibility. Lime timer bar.
- **Up/down movers**: 35% of moving pads (outside events) travel 400 px vertically instead of sideways (speed 0.8x the
  band's), riding a dashed rail. The path position (the jump-gap check against the pads below and above) is the middle
  of the sweep, 200 px each way. The sweep keeps a pad width + 30 px clear of the pads below it (and their bounce space:
  its lowest point stays 200 px above any pad in its column, so it never scoops a bouncing player); later pads are
  nudged sideways out of it. A mover stays in the world until the top of its sweep scrolls away.

**World's End mechanics**:
- **Winged slime** (35% of enemies): a violet slime with wings flying 90 px up and down around its spawn point. Counts
  as a slime in the stats.
- **Ghost pads** (22% of pads): fade to invisible over 3 s once they are a third of the way down the screen, still solid; a bounce flashes them back and
  they fade again over 0.5 s.
- **Goddess Halo** (flight power-up, ~20% of power-up rolls): gold halo and white wings, flies up at 1,300 px/s for
  10 s.

`--height <m>` boots a debug run (force-unlocked, never saved) on a safe pad at that height, already in its stage
(no transition plays).

---

## 3. Currency, Gacha & Unlock Economy

### 3.1 Currencies
1. **Moneys** (`MONEY`): in a run, **Superchats are the only way to gain money** (owner rule) — from the chat stream (§7.3.1: spawn chance scales with Live Viewers, amount with height). No height, enemy or time payout. Achievement one-time payouts (Section 3.6) still pay.
   - Target pacing: average 2-minute run yields `200 - 450 money` via superchats (the superchat roll roughly doubled on top of the higher chat volume; 1-2 single pulls per run, 10-pull every ~2 runs).

### 3.2 Gacha Banners
- **Prices** (owner, 2026-12-16): the **Oshi Banner** offers `1x PULL = 100` and a discounted `10x PULL = 900`. The **Merch** and **BGM** banners offer `1x = 1,000`, `5x = 5,000` and `10x = 10,000`: a flat 1K per pull, no discount (`economy::pull_counts` / `pull_price`).
- **No rarity.** Every banner item has equal odds and there are no tiers, rates or rarity colors. On the Oshi Banner owned characters stay in the pool on purpose, so a full collection takes longer, and duplicates level them up (§3.3).
  - **No duplicates on Merch and BGM** (owner, 2026-12-17): owned items leave those banners' pull pool (`Banner::pullable`), so every pull there is new. The grid still shows owned cards with their `OWNED` sticker. A pull size bigger than what is left to win is greyed out and refused (`too_few_left` toast); once everything is owned every pull button is greyed out and tapping one shows `all_owned`. Under `--force-unlock` the full pool stays pullable.
  - Exception (owner, 2026-12-16): a character at the level cap (§3.3) **leaves the Oshi Banner pool entirely** — it can no longer be pulled from any banner, single or 10-pull, 50/50 included. If the maxed character was the pity target, the target is cleared (and any pending guarantee dropped). When the pool is empty the banner shows the `all_owned` line and pulls are refused.
- **Banners**:
  - **Oshi Banner** (characters only): the player picks any gacha oshi as the **pity target**. A counter advances on every oshi-banner pull, single or 10-pull. Pulls 1-9 of a cycle are uniform random over every gacha oshi, target included. The **10th pull of a cycle is a 50/50**: win -> the target; lose -> a uniform random other oshi, and the next cycle's 10th pull is guaranteed to be the target (hard pity). The counter resets after every 10th pull. With **no target set** every pull is plain random and the counter is frozen (it neither advances nor resets).
    - Counter rules: setting, switching or clearing the target never resets the count; clearing freezes it and it resumes from the same value when a target is set again. Clearing also drops any pending guarantee.
    - Default after a save migration: no target.
  - **Merch Banner** (platform skins, backgrounds, props, trails) and **BGM Banner** (gacha BGMs): uniform random over the banner's items, no pity. The 14 signature hats (§3.5) are on no banner: they unlock at 5 copies of their oshi. The recorded track `30k` is on no banner either: it unlocks by owning both Peli-Can and Chen-Ching (§4.9).
  - Naming (owner, 2026-12-16): the item kind the code calls `Hat` is shown to players as **PROP** (wardrobe tab `PROPS`, card label `PROP`, unlock toast `NEW PROP: ...`), since it covers tails, instruments, halos and companions too. Internal ids and `ItemKind::Hat` are unchanged.
- **Banner screen**: each banner shows its pool as a paged `3 x 4` grid (12 cards per page) with PREV / NEXT chevrons and a `n / m` page counter. Unowned items sort first, owned items last (stable order inside each group); owned cards are greyed and carry an `OWNED` sticker. Tapping any card (or Enter on the focused card) opens the **item preview overlay** below. The header shows the target and `50/50 IN n PULLS`, or `GUARANTEED IN n PULLS` while the guarantee is up. No target -> `NO PITY TARGET - PULLS ARE RANDOM`. The target's card carries a `TARGET` sticker.
- **Preview overlay** (any banner, any item kind, owned or not): a `424 x 592` card centered at `(28, 104)` over a `55%` dim, with the item's origin accent as a 3 px inner border plus the panel border. It shows a large preview (`384 x 228`), the name (`22 px` Bold), the blurb cached when it opens (`13 px`, `content::blurb`, registry tracks fall back to their mood line), and the hint `TAP OUTSIDE, BACK OR ESC TO CLOSE`. Per kind: characters bounce (idle, `2x`); hats are worn by the equipped oshi with its trail and platform; trails show on the equipped oshi; platform skins draw SketchPad / Conveyor / Copium Glass samples; backgrounds show the framed stage background cycling its bands; BGMs play the track (reusing the Jukebox preview) with the 12-bar equalizer and resume the previously playing BGM on close. The oshi banner adds the `MARK AS PITY TARGET` / `REMOVE PITY TARGET` toggle with the same behavior as before (the grid no longer has a separate target button). Tapping an oshi that has a signature item shows left/right chevron arrows flanking the art with a `LV.1` subtitle (the oshi with no hat); the right arrow switches to the oshi WEARING her signature item with `LV.5`. Left goes back; an arrow is drawn only when it leads somewhere, and keyboard Left/Right do the same. Oshis without a signature item show the plain preview, no arrows and no copy subtitle. BACK, right click, Escape or a tap outside the panel closes it.
- **Origin accent (display only, never odds, never text)**: every item is classified in `content::origin`. **Parody** = the item references an existing work: every character except the starter oshi, every bundled track in `assets/bgm` (MIDI or recorded), the platform skins `endfield_industrial` and `blue_envelope_stack`, and the trail `blue_envelope_tears`. **Signature** = the 14 character accessories unlocked by owning 5 copies of their oshi (§3.5); they are never in a gacha pool. Everything else is **Original**, including the 7 built-in AI-composed BGMs (their moods may echo games, but they are not remixes) and player-supplied custom MIDI. Cards, rows, stage pills and the overlay use `ORIGIN_ORIGINAL` (mint `#0F9F6E`), `ORIGIN_PARODY` (violet `#A855F7`) or `ORIGIN_SIGNATURE` (orange `#EA580C`) in place of the old rarity colors. The words ORIGINAL / PARODY / SIGNATURE never appear in the UI.
- **Signature unlock line**: the pull that raises an oshi to 5 copies shows a `NEW HAT: <NAME>` toast and a `NEW HAT: <NAME>` line on the results summary; its card carries a `LV.5` sticker. The wardrobe's locked hint for these items reads `LOCKED - LV.5 <OSHI NAME>` (from `content::item_name`).
- **Banner grid thumbnails**: oshi cards on the banner grid draw the oshi wearing her signature item, so the grid already shows the 5-copies look before the preview is opened.

### 3.3 Playable Characters
> **Perks are removed from the game pending a rework (owner, 2026-12-16).** Every character
> now plays exactly like the starter (Mochi-tan); characters are cosmetic collectibles only.
> The perk text below is kept as design history for the rework, not as current behavior.

The "Archetype" column is UI copy (shown in char select) and contains no franchise names; the franchise each one nods to lives only in a `// nod: X` comment (see §7.5 for the old -> new strings).
Shared base chibi geometry (`36 x 46 px`, `2 px` `#24222E` outline):
- **Head**: `24 px` dia circle (`#FFF1E6` skin) centered at `(0, -28)` from feet.
- **Eyes**: Two `4 x 5 px` dark ovals (`#1E1B2E`) with `1.5 px` white specular dot, shifted `+/- 2 px` in movement direction.
- **Body**: `20 x 16 px` rounded-look trapezoid/rect from `y = -18` to `y = -2`, two tiny `5 x 4 px` feet at bottom.
- **Squash & Stretch**: On bounce, set `scale = (1.22, 0.78)` lerping back to `(1.0, 1.0)` over `0.10 s`. While `vy < -500`, gently stretch to `(0.90, 1.12)`.

**Character levels (owner, 2026-12-15; cap raised owner, 2026-12-16)**: every owned character starts at level 1; a duplicate pull of a character raises its level by 1 (cap **10**). Level 2 unlocks alt outfit 1 and level 5 unlocks alt outfit 2 (perks removed, owner 2026-12-16: no level-3 skill); levels 6-10 unlock nothing new, they only count copies. At level 10 the character **cannot level up and can no longer be pulled from the Oshi Banner** (§3.2: it leaves the pool, and a pity target at the cap is cleared). Outfits are hue-shifted costume variants (skin/blush/eyes/neutrals kept) selectable per character on the Character Select stage. Char select shows level pips (10), the next unlock, and an OUTFIT button; gacha dupe cards show `LV n`.

> Since 2026-12-16, 14 signature accessories that used to be part of a sprite (Racco's trashcan lid
> included) are signature hats unlocked by owning 5 copies of their oshi, never by gacha
> (X Clip, Shark Tail, Victory Ribbon, Echo Butterflies, Pet Jellyfish, Boom Staff, Lucky Gems,
> Student Halo, Stage Lamp, Travel Box, Pastel Mic, Bass Guitar, Pocket Bat, Trashcan Lid; §3.5).
> The rows below still mention them as part of the original look.

| # | Name | Source | Archetype Nod | Procedural Look Recipe | Gameplay Perk |
|---|---|---|---|---|---|
| 1 | **Mochi-tan** | Starter (Free) | Indie PNGtuber cat-hoodie | Pastel pink bob hair (`#F9A8D4` arc + side bangs); white cat-ear hoodie (`#FFFFFF` body/ears, `#F472B6` inner ear triangles); mint scarf (`#6EE7B7`); tiny charcoal clip mic dot on chest. | **Comfy Vibes**: cozy vibes, no money effect. |
| 2 | **Racco** | Gacha | Space-faring trashcan diver | Spiky silver-grey hair (`#CBD5E1`, 4 jagged top triangles) + 1 gold lock (`#FACC15`); dark charcoal coat (`#334155`) with gold trim line; grey-striped raccoon tail (`#94A3B8` + `#1E293B` stripes) sticking out back. | **Trashcan Diver**: Superchats pay `+2` bonus money on top of their amount. |
| 3 | **Pebbo** | Gacha | Crystal rock gremlin VTuber | Lavender hair (`#DDD6FE`) with 2 round side buns; 3 tiny floating purple crystal diamonds (`#9333EA`) hovering `6 px` above head; dark violet capelet (`#4C1D95`); smug `>_<` eyes when rising. | **Pebble Tax**: no money effect (enemies pay nothing). |
| 4 | **Sensei-Chan** | Gacha | Halo-wearing academy student | Straight sky-blue hair (`#7DD3FC`) with neat flat bangs; crisp white-and-navy sailor outfit (`#FFFFFF` top, `#1E3A8A` skirt, `#EF4444` red tie triangle); glowing cyan double-ring **Halo** (`#22D3EE`, `22 x 6 px` ellipse) floating `7 px` above head. | **Blue Envelope Dodge**: Starts every run with a free **Shield**. |
| 5 | **Twin-Wan** | Gacha | Chaotic twin-hound VTuber | Split-color hair: left half pink (`#F472B6`), right half ice-blue (`#60A5FA`); two floppy hound-ear polygons (left pink, right blue); white jacket with gold collar bell (`#FACC15`); fluffy wagging tail. | **Double Bark**: Bunny springs & Bumpers launch `+15%` higher. |
| 6 | **Gnomie-Roo** | Gacha | Shark-tailed maid agent | Jet-black hair (`#1E1B2E`) with crimson tips (`#E11D48`); white frilly maid headband (3 small `#FFFFFF` circles across crown); black-and-white apron dress; chunky dark-navy shark tail (`#1E293B` + `#E11D48` fin stripe) behind. | **Flash Freeze Dash**: `+12%` max horizontal speed (`425 px/s`) and `+15%` air acceleration. |
| 7 | **Gold-Sprint** | Gacha | Chaotic turf-racing horse-girl | Flowing silver-white hair (`#F1F5F9`); 2 tall pointed white horse ears (`#E2E8F0` outer, `#FCA5A5` inner); bright red racing ribbon (`#DC2626`) tied on right ear; crimson-and-gold jockey jacket (`#B91C1C` + `#FACC15` sash). | **Last Spurt**: **Last Spurt boot** & **Student Halo** power-ups last `+25%` longer (`3.25 s` / `2.0 s`). |
| 8 | **Shore-Echo** | Gacha | Ethereal tide-singer | Long icy-teal hair (`#99F6E4`) trailing behind; 2 small golden-teal butterfly wing pins (`#FACC15` + `#2DD4BF`); white-and-teal dress (`#ECFEFF` + `#14B8A6`) with glowing cyan diamond mark on chest. | **Echo Resonance**: Normal jump `+6%` higher (`vy = -752 px/s`, ~`161 px` apex) and Break after use pads survive `2` bounces. |

### 3.5 Unlockable Cosmetics (27 Unlockable + 3 Defaults)
Player equips 1 **Hat/Accessory** + 1 **Jump Trail** + 1 **Platform Skin** simultaneously in Wardrobe.

#### Hats / Accessories (19 Unlockable + Default `None`)
Anchor point: top of character head `(0, -40)` (or back `(-12, -16)` for Copium Tank).
1. **Cardboard Crown**: `20 x 11 px` 3-point zigzag polygon in kraft brown (`#D97706`) with a tiny pale tape strip (`#FEF3C7`).
2. **Stream Headphones**: `28 px` arched neon-pink band (`#EC4899`) with two `6 x 10 px` cyan earcups (`#22D3EE`) on head sides.
3. **Copium Tank**: `9 x 16 px` emerald canister (`#10B981`) strapped to back with white middle stripe and periodic tiny pale-green puff circles.
4. **Red Superchat Badge**: Small `22 x 12 px` crimson pill (`#E11D48`) with white `$50` label orbiting gently `18 px` to the right of head.
5. **Trashcan Lid Hat** *(Signature: Racco)*: Tilted `24 x 6 px` silver disc (`#94A3B8`) with a small arch handle (`#475569`) on top.
6. **Golden Whale Crown** *(Achievement: 5000m Whale Ascent)*: Gleaming `22 x 12 px` gold crown (`#FACC15`) with crimson center diamond (`#EF4444`) and twinkling sparkle dot every `0.6 s`.
   - **Grinning Skull Mask** *(Achievement: Pacifist Run)*: white skull face mask over the head with dark sockets, a wide stitched grin and one pulsing cyan eye. // nod: Undertale (Sans)
   - **Green Striped Sweater** *(Achievement: Genocide Run)*: green torso sticker (`#4D9A3E`) with one yellow stripe (`#FACC15`) and a darker collar. // nod: Undertale (Chara)

Signature accessories, moved off their oshi's sprite into their own unlock on 2026-12-16 (owner).
Each draws exactly as the sprite used to, so its original oshi looks unchanged wearing it. They are
**not** in any gacha pool: each is `Source::Signature(<oshi id>)` and unlocks when the player owns
**5 copies** of its oshi (§3.3 levels: the level counts the copies, so 5 copies == level 5). The
unlock fires the moment the fifth copy lands (single or 10-pull), shows a toast and a results line,
and save sanitize grants it to any save already holding the oshi at 5+ copies. Saves that already
own the hat keep it. They classify as **Signature** and use `ORIGIN_SIGNATURE` (orange `#EA580C`).
The hat -> oshi table is `content::SIGNATURE_ITEMS` and also covers Racco's trashcan lid:

7. **X Clip** (`x_hair_clip`, nod Re:Zero): two crossed white `#F8FAFC` lines, `3 px`, width `1.2`, on the front-side hair (`f*7, -35`).

7. **X Clip** (`x_hair_clip`, nod Re:Zero): two crossed white `#F8FAFC` lines, `3 px`, width `1.2`, on the front-side hair (`f*7, -35`).
8. **Shark Tail** (`shark_tail`, nod Zenless Zone Zero): navy `#1E293B` tail ellipse plus fin behind the body, crimson stripe, swaying.
9. **Victory Ribbon** (`victory_ribbon`, nod Umamusume): red `#DC2626` bow plus hanging tie at the front ear (`f*10.2, -43`).
10. **Echo Butterflies** (`echo_butterflies`, nod Wuthering Waves): two gold `#FACC15` / teal `#2DD4BF` wing pins beside the head, fluttering.
11. **Pet Jellyfish** (`pet_jellyfish`, nod Genshin Impact): cream bell plus 3 wavy tentacles, bobbing 2 px behind the head.
12. **Boom Staff** (`boom_staff`, nod KonoSuba): dark wood `#5B3A29` staff with a red `#B91C1C` orb, behind the shoulder.
13. **Lucky Gems** (`lucky_gems`): three purple `#9333EA` crystal diamonds floating above the head.
14. **Student Halo** (`student_halo`, nod Blue Archive): double cyan ring, bobbing, above the head.
15. **Stage Lamp** (`stage_lamp`, nod Undertale): red ON AIR lamp on a pole, tilted away from facing.
16. **Travel Box** (`travel_box`, nod Demon Slayer): wooden box behind the back.
17. **Pastel Mic** (`pastel_mic`, nod Pokemon): marker-pen mic in the front hand, angled on rise.
18. **Bass Guitar** (`bass_guitar`, nod Bocchi the Rock!): bass neck and headstock over the back shoulder.
19. **Pocket Bat** (`pocket_bat`, nod Shadowverse): tiny bat with flapping red wings beside the head.

#### Jump Trails (4 Unlockable + Default `Ink Dust`)
Each trail has its own lifetime and spawn interval (`render::trail_spec`); the default is 1 particle every
`0.045 s` while `vy < -150`, fading out over `0.40 s`. Two styles:
- **Particle trails** draw each point on its own. Lifetimes range from `0.2 s` (Glitch) to `20 s` (Breadcrumbs,
  which also records while falling).
- **Path trails** (`render/trail_paths.rs`) record the player's route while rising and falling and draw one ribbon
  through it, broken at screen wraps: Line (`1.5 px` hairline cycling red/green/blue, `10 s`), Comet Tail, Oscilloscope,
  Constellation (`8 s`), Double Helix, Calligraphy, Slime Trail, Measuring Tape (ticks at fixed path distances),
  Neon Tube, Phone Cord. Previews fake a short history with `trail_paths::draw_demo`.
- Trail points have their own cap (`TRAIL_CAP`, 400) and their own seed counter, so the equipped trail never
  changes the level layout.
- *(Default)* **Ink Dust**: `4 px` soft graphite circles (`#94A3B8`, alpha `0.6`).
1. **Sakura Petals**: `6 x 4 px` pastel pink rotated diamonds (`#F9A8D4`) drifting sideways with gentle sine sway.
2. **Blue Envelope Tears**: `9 x 6 px` white rectangles with `#38BDF8` top flap triangle fluttering downward.
3. **Gacha Gold Sparks**: `8 px` 4-point star polygons alternating `#FACC15` and `#FEF08A` with spin.
4. **RGB Gamer Trail**: `6 x 6 px` crisp squares cycling `#EF4444 -> #F59E0B -> #22C55E -> #38BDF8 -> #A855F7`.

#### Platform Skins (4 Unlockable + Default `Sketchbook Mint`)
Re-skins Regular pad / Moving platform / Break after use / Glass bait colors & trim while keeping shapes and silhouettes 100% distinct.
- *(Default)* **Sketchbook Mint**: `#6EE7B7` / `#38BDF8` / `#C084FC` / `#F59E0B`.
1. **Outpost Industrial** *(id `endfield_industrial`, `// nod: Arknights: Endfield`)*: Steel grey `#64748B` normal with `#FACC15` corner brackets; dark steel `#334155` moving with `#38BDF8` LED bar; holographic `#818CF8` ghost; rusted `#B45309` breakable.
2. **Idol Stage Pastel**: Strawberry `#FBCFE8` normal with gold center star; sky `#BAE6FD` moving; buttercream `#FDE68A` ghost; cocoa `#D6B4A1` breakable.
3. **Hollow CRT Neon**: Charcoal `#1E293B` bodies with thick glowing borders: `#A3E635` lime normal, `#22D3EE` cyan moving, `#EC4899` hot-pink ghost, `#FB923C` orange cracked breakable.
4. **Blue Envelope Stack** *(Milestone: Economy Basics -- buy an oshi 10x pull)*: Crisp `#FFFFFF` envelopes with `#38BDF8` flap lines (normal), `#0284C7` moving, `#A855F7` purple A-rank flap (ghost), torn `#CBD5E1` breakable, plus tiny wax-seal center dot.

### 3.6 Milestones (Achievements)
Tracked in `save.json` (cumulative `total_*` counters, `best_*` records, event tallies); unknown
milestone ids in a save are ignored. Every milestone, its condition and its reward lives in
`assets/milestones.ini`; the file header lists the stats a condition can use. Rewards are money plus an optional item. The game over panel lists what a run
unlocked; milestones unlocked outside a run (gacha) show a toast, plus one for the reward item.

---

## 4. BGMs (11 Tracks: 7 Original Chiptune + 3 Owner-Supplied MIDI + 1 Recorded)

Tracks 1-7 below are synthesized from the note tables. Tracks 3 and 5 are also slots that owner-supplied MIDI arrangements replace when present (§14); their fallback titles and moods below show only when the MIDI file is missing. Tracks 8-10 are bundled owner MIDI files (§4.8). In the "Mood" lines, the text before any parenthesis is UI copy; franchise nods are `// nod: X` code comments only.

Tracks 1-7 are **100% original compositions** synthesized in code via a 3-channel chiptune engine and **pre-rendered into looping `sf::SoundBuffer`s** at `44100 Hz` mono (each 4-bar loop is ~6-9 seconds, ~550-800 KB, glitch-free across desktop and Android):
- **Ch 1 (Lead)**: Square wave (25% or 50% duty), crisp envelope (`attack 5ms, decay to 70% sustain`).
- **Ch 2 (Bass)**: Triangle wave (clean punchy low end, volume `0.75`).
- **Ch 3 (Perc)**: Short noise/pitch-drop bursts (`K` = kick `60ms`, `S` = crisp snare `55ms`, `H` = hi-hat `20ms`, `-` = rest).
- **Notation**: `NOTE:steps` where `1 step = 1 sixteenth-note` (16 steps = 1 bar of 4/4). `-:N` is a rest of `N` steps. All loops are 4 bars (64 steps) and repeat seamlessly.

### Track 1: `Sketchbook Debut` *(Starter -- Unlocked)*
- **Mood / Parody Nod**: Bubbly VTuber "Just Chatting" ukulele-chiptune.
- **Tempo / Key**: `132 BPM`, C Major, 4-bar loop.
- **Lead (Square 25%)**:
  - Bar 1: `E5:2 G5:2 A5:2 G5:2 E5:4 C5:2 D5:2`
  - Bar 2: `E5:2 G5:2 C6:2 B5:2 A5:4 -:4`
  - Bar 3: `F5:2 A5:2 C6:2 A5:2 G5:2 E5:2 D5:2 C5:2`
  - Bar 4: `D5:2 E5:2 G5:2 E5:2 D5:4 -:4`
- **Bass (Triangle)**:
  - Bar 1: `C3:4 G3:4 C3:4 G3:4`
  - Bar 2: `A2:4 E3:4 A2:4 E3:4`
  - Bar 3: `F2:4 C3:4 G2:4 D3:4`
  - Bar 4: `G2:4 D3:4 G2:2 A2:2 B2:4`
- **Perc (per bar)**: `K - H - S - H - K - H K S - H -`

### Track 2: `50/50 Heartbreak`
- **Mood / Parody Nod**: Dramatic upbeat anime-gacha pull anthem.
- **Tempo / Key**: `142 BPM`, A Minor, 4-bar loop.
- **Lead (Square 50%)**:
  - Bar 1: `A4:2 C5:2 E5:4 D5:2 C5:2 B4:4`
  - Bar 2: `C5:2 E5:2 G5:4 F5:2 E5:2 D5:4`
  - Bar 3: `E5:2 A5:2 G5:2 E5:2 F5:2 E5:2 D5:2 C5:2`
  - Bar 4: `B4:4 E5:4 A4:4 -:4`
- **Bass (Triangle)**:
  - Bar 1: `A2:2 A2:2 E3:2 A2:2 G2:2 G2:2 D3:2 G2:2`
  - Bar 2: `F2:2 F2:2 C3:2 F2:2 G2:2 G2:2 D3:2 G2:2`
  - Bar 3: `A2:2 A2:2 E3:2 A2:2 D2:2 D2:2 A2:2 D2:2`
  - Bar 4: `E2:4 E3:4 A2:4 E2:4`
- **Perc (per bar)**: `K H H - S H K - K H H K S - H S`

### Track 3: `Club Room Coffee Break` *(id `schale_coffee_break`, `// nod: Blue Archive`)*
- Fallback title only: with the owner's MIDI present, the slot displays the sidecar title (`RE Aoharu`) and its attribution credit.
- **Mood**: Breezy sunny club-room future-chiptune.
- **Tempo / Key**: `126 BPM`, F Major, 4-bar loop.
- **Lead (Square 25%)**:
  - Bar 1: `A5:3 G5:3 F5:2 -:2 C5:2 D5:2 F5:2`
  - Bar 2: `G5:3 A5:3 Bb5:2 -:2 A5:2 G5:2 F5:2`
  - Bar 3: `D5:2 F5:2 A5:2 C6:2 Bb5:3 A5:3 G5:2`
  - Bar 4: `A5:2 G5:2 F5:2 D5:2 C5:4 -:4`
- **Bass (Triangle)**:
  - Bar 1: `F2:4 -:2 F2:2 C3:4 F2:4`
  - Bar 2: `Bb2:4 -:2 Bb2:2 F3:4 Bb2:4`
  - Bar 3: `D2:4 A2:4 G2:4 D3:4`
  - Bar 4: `C2:4 G2:4 C3:2 Bb2:2 A2:2 G2:2`
- **Perc (per bar)**: `K - - H S - H - - H K - S - H -`

### Track 4: `Hollow Cassette`
- **Mood**: Funky late-night CRT city groove. (`// nod: Zenless Zone Zero`)
- **Tempo / Key**: `118 BPM`, D Dorian, 4-bar loop.
- **Lead (Square 50%, staccato)**:
  - Bar 1: `D5:2 -:2 F5:2 A5:2 -:2 G5:2 F5:2 D5:2`
  - Bar 2: `C5:2 D5:2 -:2 F5:2 E5:2 D5:2 C5:4`
  - Bar 3: `D5:2 -:2 A5:2 B5:2 C6:2 B5:2 A5:2 F5:2`
  - Bar 4: `G5:2 F5:2 E5:2 D5:2 C5:2 A4:2 D5:4`
- **Bass (Triangle, funky octave slap)**:
  - Bar 1: `D2:2 D3:2 -:2 D2:2 F2:2 G2:2 A2:2 -:2`
  - Bar 2: `C2:2 C3:2 -:2 C2:2 E2:2 G2:2 A2:2 G2:2`
  - Bar 3: `D2:2 D3:2 -:2 D2:2 F2:2 G2:2 B2:2 A2:2`
  - Bar 4: `G2:2 G2:2 A2:2 C3:2 D3:2 C3:2 A2:2 G2:2`
- **Perc (per bar)**: `K - H K S - H - K H - K S - H H`

### Track 5: `Turf Final Spurt`
- **Mood**: High-energy gallop race fanfare. (`// nod: Umamusume`; slot for the owner's Umapyoi Densetsu MIDI, §14)
- **Tempo / Key**: `164 BPM`, G Major, 4-bar loop.
- **Lead (Square 25%)**:
  - Bar 1: `G5:2 G5:1 A5:1 B5:2 D6:2 B5:2 G5:2 A5:4`
  - Bar 2: `A5:2 A5:1 B5:1 C6:2 E6:2 D6:2 C6:2 B5:4`
  - Bar 3: `E6:2 D6:2 C6:2 B5:2 A5:2 B5:2 C6:2 D6:2`
  - Bar 4: `B5:2 G5:2 A5:2 F#5:2 G5:4 -:4`
- **Bass (Triangle, horse-gallop rhythm)**:
  - Bar 1: `G2:2 G2:1 G2:1 D3:2 G2:2 G2:2 G2:1 G2:1 D3:2 G2:2`
  - Bar 2: `C3:2 C3:1 C3:1 G3:2 C3:2 D3:2 D3:1 D3:1 A3:2 D3:2`
  - Bar 3: `E2:2 E2:1 E2:1 B2:2 E2:2 C3:2 C3:1 C3:1 G3:2 C3:2`
  - Bar 4: `D3:2 D3:1 D3:1 A3:2 D3:2 G2:4 D2:4`
- **Perc (per bar)**: `K H K K S H K K K H K K S H S H`

### Track 6: `Outpost Conveyor` *(id `endfield_conveyor`, `// nod: Arknights: Endfield`)*
- **Mood**: Punchy frontier-factory synth arpeggio.
- **Tempo / Key**: `136 BPM`, E Minor, 4-bar loop.
- **Lead (Square 50% driving 8ths)**:
  - Bar 1: `E5:2 B4:2 G5:2 B4:2 F#5:2 B4:2 E5:2 D5:2`
  - Bar 2: `C5:2 G4:2 E5:2 G4:2 D5:2 A4:2 F#5:2 D5:2`
  - Bar 3: `E5:2 G5:2 B5:2 G5:2 A5:2 G5:2 F#5:2 E5:2`
  - Bar 4: `D5:2 F#5:2 A5:2 F#5:2 B5:4 -:4`
- **Bass (Sawtooth/Square low 8th pulse)**:
  - Bar 1: `E2:2 E2:2 E3:2 E2:2 E2:2 E2:2 E3:2 D2:2`
  - Bar 2: `C2:2 C2:2 C3:2 C2:2 D2:2 D2:2 D3:2 D2:2`
  - Bar 3: `E2:2 E2:2 E3:2 E2:2 C2:2 C2:2 C3:2 C2:2`
  - Bar 4: `D2:2 D2:2 D3:2 D2:2 B1:4 B2:4`
- **Perc (per bar)**: `K - H - S - H - K - H - S H K -`

### Track 7: `Pulling At 3AM` *(Achievement Unlock: 2,500m)*
- **Mood / Parody Nod**: Dreamy late-night lo-fi chiptune stream vibe.
- **Tempo / Key**: `106 BPM`, C Minor / Eb Major, 4-bar loop.
- **Lead (Soft Triangle/Pulse 12.5% mellow)**:
  - Bar 1: `G5:4 F5:2 Eb5:2 D5:4 C5:4`
  - Bar 2: `Eb5:4 G5:2 Bb5:2 Ab5:4 G5:4`
  - Bar 3: `F5:4 Eb5:2 D5:2 C5:4 Bb4:4`
  - Bar 4: `D5:4 Eb5:2 D5:2 C5:6 -:2`
- **Bass (Triangle warm sustained)**:
  - Bar 1: `C2:8 G2:8`
  - Bar 2: `Ab2:8 Eb3:8`
  - Bar 3: `F2:8 Bb2:8`
  - Bar 4: `G2:8 C2:8`
- **Perc (gentle lo-fi per bar)**: `K - - - S - - H - - K - S - H -`

### 4.8 Tracks 8-10: Owner-Supplied MIDI (Bundled)
Played through the MIDI -> chiptune pipeline (§14). No note tables: the owner supplies the files, agents never transcribe or compose them. All three: **gacha BGM banner**, Jukebox group `BUNDLED`, credit shown as `by <credit>`. They are classified PARODY (display only, §3.2).

| # | id | Title (UI) | Mood (UI, 1 line) | Credit (sidecar, verbatim) | Loop |
|---|---|---|---|---|---|
| 8 | `hologram_tubers` | `Hologram Tubers` | `Glittery idol-stage synthpop for a hologram debut` | `MIDI arrangement supplied by owner` | Whole song loops |
| 9 | `unpaid_overtime` | `Unpaid Overtime` | `Tired-but-wired late-shift groove that never clocks out` | `Arrangement supplied by owner` | Intro plays once, then `[loopStart, loopEnd)` repeats |
| 10 | `ninja` | `Kunai Commute` | `Rooftop-dash ninja chase, late for the morning train` | `MIDI arrangement supplied by owner` | Whole song loops |

- `Kunai Commute` is an original title (same "place/thing + mundane activity" pattern as `Turf Final Spurt`); the id stays `ninja` and the file stays `ninja.mid`.
- If a file is missing or broken, its entry is hidden from the Jukebox, gacha and shop (logged), never shown as a broken row (§14.6).

### 4.9 Track 11: Owner-Supplied Recorded (`30k`)
A recorded song, not a MIDI arrangement: the owner supplies the audio file and `build.rs` transcodes it to Ogg Vorbis (§14.1). No note tables.

| # | id | File | Title (UI) | Mood (UI, 1 line) | Credit (sidecar, verbatim) | Loop |
|---|---|---|---|---|---|---|
| 11 | `30k` | `assets/bgm/30k.webm` | `30K` | `Chat begging loop for the 30K gacha bit: can I have 30K?` | `Simi and Chapchap (Remixed by Efra_EMX) - Can You Send Me 30K? https://www.youtube.com/watch?v=SLCK4tWldNw` | Whole song loops (`loop_start`/`loop_end` in seconds when set) |

- Icon `coin`; unlock `own peli_can chen_ching` (sidecar), so the track is off the BGM banner and unlocks the moment the player owns both Peli-Can and Chen-Ching (`Source::Owns`; jukebox hint `LOCKED - OWN PELI-CAN & CHEN-CHING`). The title is the song's own name and the credit is attribution, not a nod.
- The file's `2` stereo channels are downmixed to mono at build time, like every synth-rendered BGM.

---

## 5. Screens, UX Flows & Text Layouts

All screens share the `480 x 960` vertical canvas (sketches below drawn for the original `480 x 800`).

### 5.1 Screen Flow Map
```
TITLE SCREEN --(Tap / Any Key)--> MAIN MENU
                              |-- PLAY ----------> GAMEPLAY <--> PAUSE
                              |                      |--(Fall/Hit)--> GAME OVER --(Run It Back)--> GAMEPLAY
                              |                                                 --(Pull Gacha)--> GACHA & SHOP
                              |-- CHARACTERS ----> CHARACTER SELECT
                              |-- GACHA --> BANNER TABS (OSHI / STAGE / BGM)
                              |                      `--(Pull)--> PULL ANIMATION OVERLAY
                              |-- WARDROBE ------> COSMETICS (Hats / Trails / Platforms / Backgrounds)
                              |-- JUKEBOX -------> BGM SELECTOR & PREVIEW
                              |-- MILESTONES ----> ACHIEVEMENTS LIST
                              |-- SETTINGS ------> VOLUME / CONTROLS / TOGGLES / RESET SAVE
                              |-- STATS ---------> LIFETIME RECORDS & TOTALS
                              `-- QUIT
```

### 5.2 Layout Sketches (480 x 800)
Every interactive button, tab, row, and arrow control uses a logical tap target of **at least `48 x 48 px`** (see Section 13 for exact touch rules).

#### Main Menu
```
+------------------------------------------+
|  MONEY: 480              SPARKS: 35     |  (Top bar, 36px)
|                                          |
|           OSHI HOP: 50/50                |  (Bold 34px + 2px shadow)
|      A Pity-Fueled Vertical Ascent       |  (13px muted slate)
|                                          |
|             [ Bouncing Chibi ]           |  (Live preview of equipped
|              ================            |   character + hat + pad!)
|                                          |
|     > [         PLAY         ] <         |  (Primary mint CTA, 360x58)
|                                          |
|  [ CHARACTERS 3/38 ] [ GACHA & SHOP   o ]|  (2x4 grid, each 212x56,
|  [    WARDROBE    ]  [     JUKEBOX     ] |   12px col gap, 10px row gap)
|  [   MILESTONES   ]  [    SETTINGS     ] |
|  [      STATS     ]  [      QUIT       ] |
|                                          |
|  BEST: 1,420m        TAP, OR ARROWS AND ENTER  |  (Footer hint, y=768, 11px muted)
+------------------------------------------+
```
- `o` on GACHA & SHOP = (icon: notification dot), drawn at the button's top-right corner (center `button.right - 10, button.top + 10`), shown when a 1x pull is affordable. Never append text to the label.

#### Gameplay HUD
```
+------------------------------------------+
| 1,240m    o LIVE 2,120   <>+42 (S) (||)  |  (58px bar; o = drawn red live dot, <> = drawn $ money icon
|                                          |   prism Superchat payout toast, (S) = icon: shield, (||) = icon: pause, 52x48)
| BEST 2,100m                              |
+------------------------------------------+
|              888888  <---                |  (Niconico Danmaku Chat band: y=68..398,
|     <---  wait theyre cooking?!          |   scrolls R->L in 11 non-overlapping lanes,
|                     kusa  <---           |   rendered BELOW platforms/player/enemies)
|                (Playfield)               |
|             [====      ] 4.0s            |  (Flight power-up timer: 48x9 px bar with a
|   ( HOW TO HOP: controls hint pill )     |   10 px seconds label, 80 px above the
|  ( chevron L )               ( chevron R)|   character's feet, centered on it)
| (note) Sketchbook Debut                  |  (OST badge, bottom-left corner, always
+------------------------------------------+  on; bottom 24px kept clear of controls)
```

#### Game Over Overlay
```
+------------------------------------------+
|      +----------------------------+      |
|      |       STREAM ENDED!        |      |  (Or gold "NEW PERSONAL BEST!")
|      |                            |      |
|      |          1,240 m           |      |  (36px bold top height)
|      |                            |      |
|      |  MONEY GAINED:       +42   |      |  (Pink-gold; superchats only)
|      |  TOP VIEWERS:      2,120   |      |
|      |  TOP SUPERCHAT:      +12   |      |
|      |  SUPERCHATS:            5   |      |
|      |  CHAT MESSAGES:         38   |      |  (superchats included)
|      |  MAX COMBO:              12   |      |
|      |  MAX HYPE TRAIN:          4   |      |  (" (PB!)" appended on a run best)
|      |  ------------------------  |      |
|      |                            |      |
|      |  "One day, after dinner,   |      |  (Wrapped 13px muted
|      |   my jump arc missed."     |      |   meme quip)
|      |                            |      |
|      |   > [ RUN IT BACK  [R] ]   |      |  ([R] = drawn keycap, hidden on touch)
|      |     [ PULL GACHA (480) ]   |      |  (Gold border if >= 50 money)
|      |     [    MAIN MENU     ]   |      |
|      +----------------------------+      |
+------------------------------------------+
```

#### Gacha Banner Screen
```
+------------------------------------------+
| [(<-) BACK]               MONEY: 520    |  (BACK = back arrow + word, 98x48)
| [OSHI BANNER][MERCH BANNER][BGM BANNER] |  (three 148x48 tabs; Q/E or tap)
|         STANDARD OSHI BANNER            |
|   TARGET: TWIN-WAN - 3 / 17 OWNED       |  (or UNIFORM ODDS - n / m OWNED)
|  +--------+  +--------+  +--------+     |
|  | card   |  | card   |  | card   |     |  (3 x 4 grid, 140x74 cards, 10/8 px gaps)
|  |        |  |        |  | OWNED  |     |  (origin accent border, greyed when owned)
|  +--------+  +--------+  +--------+     |
|  ... two more rows ...                  |
|        [(ch L)]   2 / 2   [(ch R)]      |  (page arrows 52x36; hidden effect at ends)
|        50/50 IN 4 PULLS                 |  (or GUARANTEED IN n PULLS / no target)
|  [ MARK AS PITY TARGET ]                |  (oshi banner only, inside the card preview overlay)
|  [ 1x PULL: 100 ]   [ 10x PULL: 900 ]   |  (Oshi: two 212x58 buttons; Merch/BGM: three
|  [ 1x: 100 ] [ 5x: 500 ] [ 10x: 1,000 ]   |   137x58 buttons; gold trim)
|  Duplicates: characters level up...     |
+------------------------------------------+
```

#### Character Select / Wardrobe / Jukebox / Settings
All sub-screens place a consistent **BACK** button (`98 x 48 px`, icon: back arrow `18 px` at left + word `BACK` 16 px Bold) at top-left `(10, 8)`.
- **Character Select**: Top `240 px` live preview stage (`2x` bouncing chibi + name + rank badge icon + archetype line) over a drag-scrollable grid of `104 x 104 px` tap cards (19 characters; scrolling spec in `.agent/DESIGN-ROSTER.md`). Locked cards draw the real character at full opacity and animated on the dark `#334155` LOCKED card fill, with (icon: padlock, 16 px) in the card's top-right corner (the spot of the `ON` tag); the stage shows the word `LOCKED` next to the lock source text. Tapping an unlocked card immediately equips & previews it; tapping a locked one previews it and buzzes (`ui_denied`), never equips.
- **Wardrobe**: Top `220 px` live preview stage (`2x` chibi jumping on sample platform wearing highlighted Hat + Trail + Platform Skin, over the highlighted Background). Middle tab row of 4 tabs `HATS` / `TRAILS` / `PLATFORMS` / `BACKGROUNDS` (`105 x 48 px` each, `8 px` gaps, labels 13 px Bold, `Q/E` or tap; details in `.agent/DESIGN-BACKGROUNDS.md`). Bottom drag-scrollable list of `444 x 56 px` rows whose right side shows a word tag in a drawn rounded pill: `EQUIPPED` (mint `#34D399` pill, icon: check 12 px before the word), `OWNED` (white pill), or (icon: padlock 12 px) + `LOCKED - GACHA` / `LOCKED - MILESTONE` (slate `#E2E8F0` pill). No bracket characters.
- **Starter BGMs** (owner, 2026-12-16): `Sketchbook Debut`, `50/50 Heartbreak` and `Club Room Coffee Break` are owned from the start (`Source::Default`, so existing saves get them on load). New saves start with shuffle ON and every owned track checked for shuffle.
- **Jukebox**: Top `176 px` retro cassette deck card with (icon: equalizer, 12 bars) animating to current track BPM + track title, mood tag (or `by <credit>` for MIDI tracks), and `SHUFFLE: ON/OFF` pill (`156 x 48 px`). Bottom drag-scrollable list of all 11 tracks plus any custom MIDI (`444 x 56 px` rows). Tapping a row body previews it, owned or not (§7.7); the now-playing row shows (icon: equalizer, 4 bars, 16 px) at its left instead of any text marker. Tap the right-side `USE` pill (`92 x 48 px`) to set the active Gameplay BGM; on locked rows `USE` is greyed (`#CBD5E1` fill, `#94A3B8` text) and refuses. Keyboard Space / Enter / S unchanged.
- **Settings**: 3 volume controls (`MASTER`, `BGM`, `SFX`, `0%..100%` in `10%` steps), each with a (icon: minus) button (`48 x 48 px`), tappable/draggable bar (`220 x 48 px`), and a (icon: plus) button (`48 x 48 px`); full-width `444 x 52 px` toggle rows for `TOUCH STEERING: ZONES / DRAG / TILT`, `TILT SENSITIVITY` (shown when `TILT` selected), `TOUCH HUD: AUTO / ON / OFF`, and `CHAT: NONE / A FEW / NORMAL / A LOT / ABUNDANT` (multiplier on regular chat comments: `0`, `0.4`, `1`, `1.75`, `2.5`; default `NORMAL`; superchat frequency and money are unaffected at every level); `EXPORT SAVE` / `IMPORT SAVE` (`214 x 52 px` each, one row; export copies a save code to the clipboard, import reads one from it and asks `REPLACE THIS SAVE?` with the code's best height and money, `CANCEL` / `IMPORT`; both hidden from the pause menu like reset); `RESET SAVE DATA` (`260 x 50 px`) opens 2-step confirmation modal `WIPE ALL PROGRESS?` with buttons `CANCEL` / `WIPE SAVE` (`140 x 52 px` each).

---

## 6. Visual Style, Palette & Juice

### 6.1 Color Palette (Exact Hex)
| Role | Hex | Usage |
|---|---|---|
| Paper BG (0-1500m) | `#FAF7F0` | Warm notebook canvas |
| Paper Grid (0-1500m) | `#E2ECF5` | 1px lines every `24 px` |
| Notebook Margin | `#F9C6D0` | 1px vertical line at `x = 34` |
| Sunset BG (1500-3000m) | `#FFF1E0` | Grid `#F2DEC9` (smooth 100m lerp) |
| Night Stream BG (3000-5000m) | `#1A1D2E` | Grid `#2A2F4A` + 24 twinkling white dots |
| Cosmic Whale BG (5000m+) | `#120F24` | Grid `#271F47` + gold/pink star dots |
| Ink Outline / Primary Text | `#24222E` | 2px shape outlines, light-bg text |
| Muted Text | `#64748B` | Subtitles, hints, captions |
| UI Card BG | `#FFFFFF` | Panel fill (`2 px` `#24222E` border + `4 px` `#CBD5E1` drop shadow offset) |
| Primary Accent (Mint) | `#34D399` | Play button, focus highlight (`#6EE7B7` hover/selected) |
| Money Accent (Pink-Gold) | `#F472B6` | Currency highlights, badges |
| Origin Original | `#0F9F6E` | Border/accent for original items (no text) |
| Origin Parody | `#A855F7` | Border/accent for parody items (no text) |
| Origin Signature | `#EA580C` | Border/accent for the 14 signature items, and their unlock lines (no origin text) |
| 50/50 Gold | `#FACC15` | Won/guaranteed 50/50 meteor, card & flash |
| Danger / Live Dot | `#F43F5E` | Live indicator, errors |

*Readability rule*: When background transitions to dark Night/Cosmic above `3000 m`, HUD top bar stays light translucent `#FAF7F0` (88% alpha) so HUD text remains high-contrast, and character/platform bright fills keep instant figure-ground contrast against `#1A1D2E`.

### 6.2 Typography
- **Font**: Embedded TTF **`LiberationSans-Bold.ttf`** (headers/buttons/numbers) and **`LiberationSans-Regular.ttf`** (body/quips) bundled directly in the binary/APK -- zero external system font dependency across Desktop and Android.
- **Sizes**:
  - Screen Headers / HUD Distance: `22 px` Bold
  - Menu Buttons / Item Names: `16 px` Bold
  - Danmaku Chat Comments: `15 px` / `17 px` / `20 px` Bold with `1.8 px` dark outline (see §7.3)
  - Body / Blurbs / Quips: `13 px` Regular
  - Badges / Pity Countdown / Key Hints: `11 px` Bold
- **Logo (Vket/VTuber sticker wordmark, owner request 2026-12-15)**: drawn in `src/render/logo.rs`,
  used on the Title screen (`46 px` letters, scale 1.0) and Main Menu (scale 0.78). Per-letter
  tilt/bob of `OSHI HOP` (mint first word, pink second) with a thick white sticker outline +
  ink rim; a rotated gold `50/50` plate overlapping the bottom-right; a bunny-ear chibi head
  with halo peeking at the left; a drawn LIVE pill chip (red live dot + `LIVE` word) top-right;
  two sparkles. `copy::TITLE` remains the plain-text copy for tests/window title.

### 6.3 Particles & Juice
- **Cap**: `180` active simple shapes (squares, diamonds, circles).
- **Danmaku Chat Overlay**: Up to `14` simultaneous right-to-left Niconico-style comments scrolling in `y = 68..398` behind gameplay entities (full spec & pools in §7.3).
- **Jump Dust**: 5 tiny `4 px` particles burst horizontally from feet on every bounce.
- **Screen Shake**:
  - Bunny spring / Bumper: `3 px`, `0.10 s`
  - Enemy Stomp / Shield Break: `4 px`, `0.14 s`
  - 50/50 Gacha Reveal (the oshi banner's 10th pull): `6 px`, `0.22 s`
- **Floating Score/Combat Popups**: `12 px` Bold text drifting up `24 px` over `0.55 s` (`+3`, `+8`, `BUNNY SPRING!`, `SHIELD!`, `50/50 WON!`).
- **Gacha Pull Animation**:
  1. Dark indigo sky (`#0F1020`) fades in (`0.18 s`).
  2. **The 50/50 gets the drama**: when the pull batch contains the oshi banner's 10th-pull 50/50, a gold meteor streaks from `(40, 80)` to `(240, 380)` over `0.65 s` with a 20-particle gold tail and a gold flash; a lost 50/50 uses a deflated violet variant. Every other card uses the normal short meteor (no rarity tint, ink/neutral). A guaranteed 50/50 is always gold.
  3. Fullscreen flash (`0.12 s`) + reveal chord SFX.
  4. Single pull displays 1 large centered card (`260 x 320 px`); 10-pull displays a `2 x 5` grid of `84 x 116 px` cards flipping open with `0.07 s` stagger. The card's border uses its origin accent and the big card names its kind; the words ORIGINAL / PARODY never appear. Cards not yet flipped show (icon: sealed card) centered at `0.55x` the card height; never a `?` character. `Space/Enter` or tapping anywhere skips the meteor or closes results.

---

## 7. Copy (All User-Facing Strings -- Pure ASCII, Kaomoji Allowed in Chat)

### 7.1 Title & Menu Labels
- Title: `OSHI HOP: 50/50`
- Subtitle: `A Pity-Fueled Vertical Ascent` (a 50/50-pity nod; there is no rarity pity anymore)
- Title Prompt: `TAP OR PRESS START TO GO LIVE`
- Menu Items: `PLAY`, `CHARACTERS`, `GACHA & SHOP`, `WARDROBE`, `JUKEBOX`, `MILESTONES`, `SETTINGS`, `STATS`, `QUIT`
- Pause Menu: `STREAM PAUSED` / `RESUME`, `RESTART`, `SETTINGS`, `MAIN MENU`
- Empty/Locked States:
  - Locked Character: `LOCKED - Pull on the Oshi Banner`
  - Locked Cosmetic/BGM: `LOCKED - Pull on the Stage or BGM Banner` / `LOCKED - Complete Milestone`
  - Not Enough money: `NOT ENOUGH MONEY! CLIMB HIGHER!`
  - All owned on a banner: `WHALE STATUS ACHIEVED! EVERYTHING OWNED.`

### 7.2 Game Over Quips (16 Randomized Lines)
1. `"Lost the 50/50 to gravity."`
2. `"Skill issue? No, clearly a flat-DEF substat roll."`
3. `"Chat is clipping that fall in 4K."`
4. `"One day, after dinner, my jump arc missed."`
5. `"9 blues and 1 broken platform."`
6. `"Mods, ban that Cloud immediately."`
7. `"Scuffed stream, see you next vertical!"`
8. `"Should have built more Guts."`
9. `"Out of stamina and out of luck."`
10. `"Hard pity could not save that landing."`
11. `"Certified 0-cycle wipeout."`
12. `"The Pebble Tax has been collected."`
13. `"The conveyor belt took my dignity."`
14. `"Nah, I'd bounce. (Did not bounce.)"`
15. `"Glass bait never holds for long."`
16. `"Time to blame the ping and run it back."`

### 7.3 Niconico Danmaku Chat (Scrolling Stream Comments)
Replaces static chat pop-ins with Niconico-style (`danmaku`) scrolling stream comments across the upper playfield. Always on; there is no setting to disable it.

#### 7.3.1 Visual, Layering & Motion Spec
- **Scroll Band**: `y = 68..398` logical px (starts `10 px` below the `58 px` top HUD bar, ends at vertical mid-screen so the lower landing & thumb zones stay 100% clear).
- **Render Layer (Z-Order)**: Drawn **above** the background paper/grid/stars and **below** platforms, power-ups, enemies, particles, player chibi, and top HUD bar. This keeps comments clearly readable while guaranteeing zero gameplay occlusion.
- **Direction & Niconico Speed Rule**:
  - Comments enter off the right edge (`x = 486.0`) and travel straight left until fully offscreen (`x + text_width < -12.0`).
  - **Constant-Duration Crossing**: Each comment picks a crossing duration `dur = rand(3.55 .. 4.45)` seconds, giving `speed = (498.0 + text_width) / dur` (`~125..225 px/s`). Just like real Niconico, longer comments scroll slightly faster than short ones like `www`.
- **Lane Allocation (Anti-Overlap)**:
  - Divide `y = 68..398` into **`11` horizontal lanes**, each **`30 px`** tall (`y = 68 + lane * 30 + rand(-3..3)`).
  - On spawn, iterate lanes in a **random shuffled order** and pick the first lane where every active comment `c` in that lane satisfies both:
    1. **Right-edge clearance**: `c.x + c.width + 24.0 < 486.0` (`24 px` horizontal gap).
    2. **No catch-up collision**: if `new_speed > c.speed`, the new comment cannot overtake `c` before `c` exits left: `(c.x + c.width) / c.speed <= (486.0 - (c.x + c.width) - 24.0) / (new_speed - c.speed)`.
  - If all `11` lanes are busy: ambient comments are skipped; burst comments defer by `0.25 s` (max `2` retries, then skipped).
- **Max Simultaneous Comments**: **`14`** active on screen (hard cap).
- **Typography, Color & Alpha**:
  - Font: Embedded `LiberationSans-Bold.ttf`.
  - Size distribution: `17 px` (`75%`), `15 px` (`15%`), `20 px` (`10%` -- hype/emphasis).
  - Outline: `1.8 px` `#181622` dark ink outline on every comment so text stays crisp on both cream paper (`#FAF7F0`) and dark Night/Cosmic skies (`#1A1D2E` / `#120F24`).
  - **Regular comments**: `#FFFFFF` fill at **`62%` alpha** (`alpha = 158`, outline at `72%` alpha).
  - **Superchats** (the in-run money; replaces collectible money): only spawn while the run is
    climbing — `height_m` must have gone up within the last `1 s` (owner rule: no superchat while
    staying in place, height not going up; forced event surges are suppressed too). On every in-run
    comment spawn, roll
    `p = clamp(0.06 + viewers * 0.00002, 0.06, 0.40) + combo * 0.004` where `viewers` is the Live
    Viewers HUD value
    (rubber-banded around `max(50, exp(0.268 * sqrt(height_m) - 2.08)) + enemies_defeated * 15`,
    §2.2) and `combo` the fresh-pad streak -- the more viewers and the hotter the combo, the more
    regular comments turn into superchats. Milestone bursts roll at `2 x p`, New PB bursts at `3 x p`
    (cap `0.70`). Two guarantees on top of the roll (owner rules): the **500 m and 1,000 m milestone
    bursts always pay at least one superchat**, whatever the combo, and with a **combo above 40 a
    superchat is forced at least every 3 s** while climbing. A superchat renders as a rounded-rect pill behind the text in one of Gold
    `#FACC15`, Cyan `#38BDF8`, Pink `#F472B6`, Lime `#A3E635`, Coral-Red `#FB7185` at **low
    opacity (`30%` alpha background, `90%` alpha text, outline at `82%` alpha)**, with its money
    amount appended as `+N` (e.g. `+12`). On spawn it plays the `superchat` fanfare SFX, the `+N`
    flies into the HUD money counter (`x = 305..416`, §13.4), and it pins a chip on the
    **superchat ticker** (below). The amount is
    `N = rand(4..10) + floor(height_m / 500)` money. After death (§7.3.4) colored comments stay
    cosmetic: no roll, no sound, no payout.
  - **Hype-train payout multiplier** (owner request, 2026-12-16): a superchat actually pays
    `round(N * (1 + 0.03 * (level - 1)))` where `level` is the hype-train level *before* this
    payout is counted (so the first chip pays base, and the train tops out at about `+24%` at
    `HYPE x9`; levels 0 and 1 pay base). The multiplied amount is what pays into `MONEY`, what
    the `+N` pill and ticker chip show, what the amount tier (chip colour/duration, coin show,
    SFX tier) is read from, and what `TOP SUPERCHAT` tracks. The game applies it in
    `game.rs` *after* `danmaku` has settled the base amount, so superchat money stays
    independent of the CHAT frequency setting (docs/chat-triggers.md).
  - **Coin throw** (owner request, 2026-12-16): every payout throws coins toward the HUD money
    counter (`x 366, y 22`), launched from the screen sides and arcing under gravity
    (`1100 px/s^2`) for `~0.53..0.70 s`, then fading over `0.20 s` at the counter. Each coin is
    a 16-gon disc drawn with the ink outline and a squashing spin (`sqrt(sin)` across the face).
    The show sizes with the same amount tiers as the SFX: `small` (below 10) 4 coins from the
    left, `medium` (10..=15) 8 coins from both sides, `big` (16+) 14 coins from both sides in
    gold/mint with a gold sparkle once past mid-flight. Up to `32` coins live (`COIN_CAP`,
    a fixed array; past it the oldest slot is recycled), so the effect never allocates.
  - **RGB hype treatment** (owner request, 2026-12-16): the hype train tints the screen frame,
    starting subtly at level 2 and reaching full at 9. `intensity(level)` is exactly `0` for
    levels 0-1 and `0.15 + 0.85 * (level - 2) / 7` after that. It draws only: a rainbow-cycling
    border band (`1.5 + 4 * intensity` px, `0.22 + 0.5 * intensity` alpha, hue wheeling once
    per `~6.7 s`), plus a red ghost down the left edge and a blue ghost down the right edge
    (`3 + 7 * intensity` px wide, `0.10 + 0.22 * intensity`). Nothing crosses the central
    playfield lanes, so pads, the player and the combo keep their contrast. It never draws in
    screenshot captures, the banner or the gallery, and the `play_superchat` capture switches
    it on explicitly at level 9.
  - **Superchat ticker** (owner request, 2026-12-16; replaces the single pinned banner): a
    horizontal row of chips pinned at `y = 62`, one chip per superchat, newest on the left and
    older chips pushed right. Each chip is `24 px` tall with a `5 px` gap, `7 px` corner radius,
    a `1.2 px` ink outline and the tier color as fill; it carries the money icon plus its cached
    `+N` label in white `13 px` Bold with an ink outline. Colours tier by amount (YouTube-like,
    smallest to biggest): Blue `#3B82F6` (tiers below), Cyan `#06B6D4` (`>=8`), Green `#22C55E`
    (`>=10`), Yellow `#FACC15` (`>=12`), Orange `#F97316` (`>=14`), Magenta `#D946EF` (`>=16`),
    Red `#EF4444` (`>=18`). Each chip has its **own** countdown, drawn as an ink `30%` overlay
    draining from the right edge (the fill shrinks left to right as time runs out, like
    YouTube's ticker) and fades out over its last `0.3 s`. Duration grows with the tier:
    `6 / 8.5 / 11 / 13.5 / 16 / 18 / 20 s` (smallest to biggest). A chip disappears when its
    timer runs out; up to `6` chips coexist, and a seventh payout drops the oldest. New chips
    slide in from `14 px` left over `0.22 s`. Chips are laid out left to right and clip at the
    right screen edge; widths are measured per frame and every label is formatted once when the
    chip is created (no per-frame heap allocation).
  - **Hype train**: consecutive superchats still share a run-level train (`HYPE xN`, capped
    `x9`); the train resets when the ticker empties. While two or more chips are on screen a
    small gold pill (`11 px` Bold ink text) `HYPE xN` sits at the left of the row, before the
    chips. The run records the biggest level as `MAX HYPE TRAIN` on the result screen (§5.2 game
    over), with a `(PB!)` when it beats `save.best_hype_train`.

#### 7.3.2 Bursts, Ambient Trickle & Anti-Repetition
- **Recently-Used Anti-Repetition Rule**:
  - Each comment pool maintains a session FIFO ring-buffer of recently displayed indices with capacity `floor(pool.len() / 2)` (e.g., last `5` of a 10-line pool, last `13` of the 26-line ambient pool).
  - Drawing `N` comments for a burst selects `N` **distinct** lines not currently in that pool's ring-buffer, then appends them (evicting oldest entries once full). This ensures reaching `500m` or `1000m` on consecutive runs never replays the same chat lines.
- **Burst Staggering**: Each burst queues `N` comments spaced randomly `0.14..0.32 s` apart (total cascade `~1.0..1.8 s`), mimicking real viewers reacting in waves.
- **Volume**: how much chat appears is set entirely by the activity curve in §7.3.3 (replaces the old fixed burst sizes and viewer-scaled ambient timers). Chat is a reward for climbing: a sparse stream at 400 m that builds on the way to 1,000 m, a roaring one at 5,000 m.
- **Event triggers and cooldowns** (sizes and chances come from §7.3.3):
  | Trigger | Max Burst | Cooldown / Limit | Pool |
  |---|---|---|---|
  | Height milestones `250/500/1000/1500/2500/3000/5000/7500m` | see §7.3.3 table | Once per run each; the 1,000 m one is a 3-line celebration | matching milestone pool (superchat chance x2 from `1000m`) |
  | **New Personal Best** | see §7.3.3 | Once per run (if prior best `>= 100m`) | `New PB` (superchat chance x3, gold-heavy) |
  | **Bunny spring/Bumper Streak** | `3` | `8.0 s` cooldown (2+ hits within `4.0 s`) | `Spring Streak` |
  | **Power-Up Pickup** | `4` | `6.0 s` cooldown | `Power-Up` |
  | **Enemy Stomp / Pop** | `2` | `1.5 s` cooldown, 85% chance, outside the quiet budget | `Enemy Pop` |
  | **Near-Death Save** | `4` | `8.0 s` cooldown (pad catch at `y > cam_top + 700` OR Shield absorb) | `Near-Death` |
- Whenever a milestone/event burst fires, push the ambient timer out to at least `2.0 s` after the burst ends.

#### 7.3.3 Activity Curve (one function drives all chat volume)
```
activity(h) = 0.0                              if h < 15
            = max(0.20 * (h / 1000)^2, 0.012)  if 15 <= h < 1000   (accelerating; ~0.05 at 500 m, 0.20 at 1,000 m)
            = min(h / 5000.0, 1.0)             if h >= 1000         (0.20 at 1,000 m ... 1.0 at 5,000 m+)
```
Below 1,000 m the curve accelerates quadratically so chat builds up on the way to 1,000 m instead
of switching on there; the `0.012` floor keeps the first hundred metres sparse rather than dead.
Chat volume uses the combo-aware curve: `min(activity(h) + min(combo * 0.01, 0.25), 1.0)`, where
`combo` is the fresh-pad streak (§7.6) -- a hot combo makes the stream louder even at low height.
Derived values (jitter every interval by a uniform `x0.75 .. x1.25`):
- **Ambient interval** `= max(1.6, 1.8 / activity) s`, at every height above `15 m` (`150 s` at the
  floor, `9 s` at 1,000 m -> `1.8 s` at 5,000 m).
- **Event chance** `= 0.30 + 0.70 * activity` (rolled once per trigger, after its cooldown).
- **Event burst** `= min(trigger max, max(1, round(1 + 4 * activity)))`.
- **Lane guard**: skip an ambient comment if `>= 8` comments are on screen; the hard cap stays `14` and the lane logic still defers/drops bursts. Activity never goes above `1.0`, so chat stops growing after 5,000 m.

**Quiet-stream budget (`h < 1000`)**: the run has a **budget of 5 non-ambient comments total** below
1,000 m, shared by events, the 250/500 milestones and the PB (ambient chat does not spend it). When it
is spent, those triggers stop spawning until 1,000 m.
- Ambient: the run's first roll is one `hello` chance. On reaching `30 m`, roll `80%`; if it hits, spawn
  1 greeting line from `assets/chat/opener.md` (`hi youtube`, `first`, `omg my oshi is LIVE`, ...)
  after `rand(6..14) s`. After that, ambient follows the activity interval at every height.
- Events (streak, power-up, pop, near-death): `25%` chance, `1` line.
- `250m`: `50%` chance of `1` line. `500m`: `65%` chance of `1` line.
- New PB: `1` line (`2` if the new best is `>= 500 m`), only while budget remains. Reserve: once 3 of the 5 are spent, only a PB may use the rest.

**Table (engineers implement the formulas; the table is the acceptance target)**:
| Height | `activity` | Ambient interval | Event chance | Event burst | Milestone burst at this height | New-PB burst |
|---|---|---|---|---|---|---|
| `0-14 m` | `0` | none | `0%` | `0` | -- | -- |
| `15-244 m` | `0.012` | `150 s` | `25%` | `1` | -- | `1` (budget) |
| `500 m` | `0.05` | `36 s` | `25%` | `1` | `250m`: 50% x 1, `500m`: 65% x 1 | `1-2` (budget) |
| `750 m` | `0.1125` | `16 s` | `25%` | `1` | -- | `1-2` (budget) |
| `950 m` | `0.18` | `10 s` | `25%` | `1` | -- | `1-2` (budget) |
| `1,000 m` | `0.20` | `9.0 s` | `44%` | `2` | `1000m`: `3` | `3` |
| `1,500 m` | `0.30` | `6.0 s` | `51%` | `2` | `1500m`: `4` | `3` |
| `2,500 m` | `0.50` | `3.6 s` | `65%` | `3` | `2500m`: `5` | `4` |
| `3,000 m` | `0.60` | `3.0 s` | `72%` | `3` | `3000m`: `6` | `4` |
| `4,000 m` | `0.80` | `2.25 s` | `86%` | `4` | -- | `5` |
| `5,000 m+` | `1.00` | `1.8 s` | `100%` | `4` (burst `5`, capped by trigger max) | `5000m`: `8`, `7500m`: `9` | `6` |
- New-PB burst for `h >= 1000` = `clamp(round(6 * activity), 3, 6)`.
- **Nearing a big milestone** (1,000 / 2,500 / 5,000 / 7,500 m): the last 15% of the way to it, at most
  200 m (starts at 850 / 2,275 / 4,625 / 7,300 m), chat anticipates. Entering the window queues 2 lines
  from `Near Milestone` (ignores the quiet budget); inside it every ambient line is drawn from that pool
  at `60%`, or `40%` when a hot combo also splits the ambient share. See docs/chat-triggers.md.
- **Combo hot**: from a 30 fresh-pad combo, each ambient line is drawn from `Combo Hot` at
  `0.45 + 0.4 * (combo - 30) / 70`; the combo crossing 30, then every +10, queues a 2-line (3 from 50)
  step burst. See docs/chat-triggers.md.
- Acceptance: a simulated `0 -> 900 m` climb with a typical event rate spends at most the 5-comment
  trigger budget; ambient volume per minute rises monotonically across `200 / 500 / 750 / 950 m` and
  `950 m` vs `1,050 m` differs by under 35% (no cliff); on-screen count never exceeds `14`. The
  `shot_chat` debug fill for screenshots is unaffected.

#### 7.3.4 After-Death Chat (Game Over)
Chat keeps scrolling on the Game Over screen: drawn over the dimmed playfield, in its normal band `y = 68..398`, **over** the Game Over panel and buttons (owner request; chat takes no input, so the buttons stay tappable). Uses the same lane, size, color and anti-repetition rules. `RUN IT BACK` clears it instantly; `MAIN MENU` drops it.

**Context of the death** (computed once at game over; several can apply):
- `PB`: new personal best this run and prior best `>= 100 m`.
- `Short`: final height `< 150 m`.
- `High`: final height `>= 2,500 m` and not `PB`.
- Cause (exactly one): `Enemy` if the run ended by enemy hit (tumble-out); else `Glass` if the last pad touched before the fall was a Glass bait decoy that shattered; else `Fell`.

**Pacing by final score** (`a = activity(final_h)`; interpolate linearly between rows by height):
| Final height | Trickle interval at start | Taper (interval x per line) | Interval ceiling |
|---|---|---|---|
| `< 250 m` | `7.0 .. 11.0 s` | none | `11 s` |
| `250-999 m` | `5.0 .. 8.0 s` | none | `8 s` |
| `1,000 m` | `2.0 .. 3.0 s` | `x1.06` | `6.0 s` |
| `2,500 m` | `1.2 .. 2.0 s` | `x1.05` | `4.5 s` |
| `5,000 m+` | `0.7 .. 1.5 s` | `x1.04` | `3.5 s` |
- **Death burst size** (owner request, 2026-12-16): by the run's peak Live Viewers, not height. Interpolated on `log10(viewers + 1)`: `5` lines at 0 viewers (the minimum at every height), `~20` at 100, `~50` at 1,000, `~70` at 10,000, capped at `80`.
- The trickle never stops while the screen is up; it only slows to its ceiling. Below 1,000 m it is "lurkers": waiting and encouragement lines only.
- **Burst order**: half the lines (rounded up) come from the cause, interleaved one-for-one with the rest: `PB` lines (2 if `PB`), then `Short` or `High` (1 line), then `Lament` / `Encouragement` alternating. A `PB` leads with a PB line, otherwise the cause goes first. Breaking glass never triggers chat by itself; only a `Glass` death does, with `Glass` cause lines.
- **Trickle mix**: waiting/lurker lines never appear in the first `10 s` on the screen (chat only asks "is the stream frozen" once the player has actually sat there). First `10 s`: `62.5%` Encouragement, the rest split evenly between Lament and the cause pool (the `20%` Waiting share is dropped and the rest renormalized); below `1,000 m` it is Encouragement only. After `10 s`: `55%` Waiting, `45%` Encouragement. With `PB`, swap half of the Encouragement draws for `PB` lines during the first `10 s`.
- Colored-comment share (cosmetic only after death -- no superchat roll, no sound, no payout): `18%` normally, `50%` for `PB` lines (gold-heavy), `35%` for `High`.

#### 7.3.5 After-Death Pools (ASCII or Kaomoji, All <= 28 Chars)

**Lament (15)**:
`NOOO` | `NOOOOOO` | `pain` | `chat we lost our oshi` | `F` | `F in chat` | `its so over` | `rip the run` | `not like this` | `gravity diff` | `so close tho` | `noooo the pb pace` | `that hurt to watch` | `sadge` | `my heart...`

**Encouragement / Oshi Support (16)**:
`you got this` | `one more run!!` | `oshi pls rest` | `clipping it for highlights` | `we believe` | `run it back!!` | `still my number one oshi` | `hydrate then retry` | `next one is the one` | `chat stays til the end` | `dont tilt` | `warm up run, right?` | `lock in for the next one` | `proud of you oshi` | `that was a good run tho` | `pity builds character`

**PB In Death (14)**:
`NEW PB THO!!` | `PB!! even in death` | `died a legend` | `new record, rip` | `888888 PB run` | `best run ever!!` | `history was made` | `we take those` | `PB diff 888` | `clip the PB!!` | `the floor cant take the PB` | `W run, L landing` | `record broken, oshi too` | `taking the PB home`

**Short Run, gentle tease (14)**:
`already??` | `speedrun to the floor` | `warm up doesnt count` | `blink and i missed it` | `that was the tutorial` | `lag? sure, lag` | `was that a stream or a short` | `early dinner break?` | `first pad is safe btw` | `short and sweet www` | `we saw nothing` | `0 to 0 real quick` | `pre-stream check done` | `intro was cute tho`

**High Run, respect (14)**:
`respect` | `that was insane` | `GG` | `gg wp` | `what a climb` | `legendary stream` | `standing ovation 8888` | `top tier run` | `vod watchers are blessed` | `sky was the limit` | `that height tho` | `i stayed up for this` | `chat is in awe` | `clip the whole thing`

**Cause: Fell (14)**:
`missed the pad` | `the floor wins again` | `gravity check failed` | `where was the platform` | `just one more pixel` | `jumped into the void` | `pad was RIGHT there` | `wrap-around betrayal` | `the abyss says hi` | `down we go` | `landing not found` | `thats a long way down` | `air control diff` | `wanted to see the bottom`

**Cause: Enemy Hit (14)**:
`the slime got you` | `cloud skill issue` | `BONKED` | `ban that enemy` | `mods do something` | `ambushed` | `shouldve shot it` | `hitbox was huge` | `flat DEF? no, flat HP` | `stomp from ABOVE oshi` | `the cloud is laughing` | `enemy diff` | `rude`

**Cause: Glass Decoy Pad (14)**:
`the glass pad got you again` | `it was BAIT` | `glass bait strikes` | `trust issues unlocked` | `glass pad 1 oshi 0` | `that pad was a lie` | `never trust shiny pads` | `it looked so solid` | `glass cannon pad` | `cracked under pressure` | `it said copium on it` | `we all fell for it` | `bait spotted too late` | `shattered like my 50/50`

**Waiting / Lurker (12)**:
`retry button is right there` | `still here lurking` | `chat waits patiently` | `stream tax: 1 more run` | `is the stream frozen` | `brb getting snacks` | `hello? oshi?` | `run it back pls` | `lurker checking in` | `ad break??` | `we wait` | `ill wait 8888`

#### 7.3.6 In-Run Comment Pools (ASCII or Kaomoji, All <= 28 Chars)

**Ambient Pool (21 lines)**:
`www` | `kusa` | `888888` | `W` | `lets gooo` | `hi youtube` | `oshi diff` | `comfy stream` | `first time chatter hi` | `LMAO` | `clean jump` | `no scuff today?!` | `banger bgm` | `saving for next banner` | `wan wan!` | `pebble tax paid` | `copium levels rising` | `wait this is peak` | `chat is this real` | `stream lag or skill?` | `locked in`

**Milestone `250m` (10 lines)**:
`250m!!` | `wait theyre cooking?!` | `warm up complete` | `8888` | `no scuff yet www` | `debut numbers!` | `smooth hops` | `actually playable` | `keep climbing!` | `kusa already 250m`

**Milestone `500m` (10 lines)**:
`500m!! 888888` | `drop a bunny spring in chat` | `halfway to 1k!` | `W streamer` | `viewers going up!` | `my oshi is cracked` | `no way 500m` | `clean bounce www` | `cooking rn` | `clip that`

**Milestone `1000m` (10 lines)**:
`1000M VERIFIED!!` | `CLIP IT CLIP IT` | `88888888` | `PARTNER STREAMER` | `1K CLUB!!` | `actual pro gamer?!` | `WWW` | `hard pity dodged` | `chat going crazy` | `massive W`

**Milestone `1500m` -- Sunset Arc (10 lines)**:
`SUNSET ARC!!` | `pretty sky www` | `1500m locked in` | `golden hour buff` | `anime opening vibes` | `stay focused!!` | `888888` | `no choke pls` | `peak cinema` | `my oshi cant miss`

**Milestone `2500m` (10 lines)**:
`2500M?! HELLO?!` | `3am gamer arc` | `front page trending!` | `hands shaking rn` | `88888888` | `infinite stamina arc` | `unreal movement` | `CLIP EVERYTHING` | `s-rank producer skill` | `WWWWWW`

**Milestone `3000m` -- Night Stream (10 lines)**:
`NIGHT STREAM VIBES` | `3000M!! INSANE` | `dont look down www` | `starry sky buff` | `late night zatsudan` | `88888888` | `who needs sleep` | `dark mode unlocked` | `built different` | `my heart cant take it`

**Milestone `5000m` -- Cosmic Whale (10 lines)**:
`5000M WHALE ASCENT!!` | `ABSOLUTE CINEMA` | `8888888888` | `GOLD METEOR ENERGY` | `HALL OF FAME RUN` | `I WAS HERE!!` | `oshi of the year` | `E6S5 MOVEMENT` | `WWWWWWWW` | `actual legend`

**Milestone `7500m` (10 lines)**:
`7500M?! NO WAY` | `WORLD RECORD PACE` | `is this even legal` | `8888888888` | `beyond hard pity` | `I WAS HERE LIVE` | `touch grass later` | `god gamer confirmed` | `clip the whole VOD` | `KUSA UNSTOPPABLE`

**Event -- New Personal Best (10 lines)**:
`NEW PB!! 888888` | `PERSONAL BEST!!` | `CLIP IT NOW!!` | `I WAS HERE` | `PB DIFF!!` | `WWWWWW` | `history made live` | `beat the record!!` | `50/50 WON IRL` | `GOATED RUN`

**Event -- Spring / Bumper Streak (9 lines)**:
`BOING BOING www` | `to the moon!!` | `bunny spring carried` | `bumper express!` | `NYOOM` | `free elevator kusa` | `W physics` | `speedrun strat?!` | `wheeeee`

**Event -- Power-Up Pickup (8 lines)**:
`free height www` | `PAY TO WIN kusa` | `whale diff` | `NYOOOOM` | `echo buff active` | `gold luck!!` | `skipping floors!!` | `W item`

**Event -- Enemy Stomp / Pop (6 lines)**:
`BONK` | `kusa get popped` | `clean stomp` | `nice shot!` | `skill check passed` | `rip bozo www`

**Event -- Near-Death Save / Shield Clutch (10 lines)**:
`WHOA!!` | `HEART ATTACK www` | `CLUTCH SAVE!!` | `monkaS` | `not even close kusa` | `MY HEART STOPPED` | `calculated (copium)` | `shield diff!!` | `50/50 SURVIVED` | `almost clipped!!`

### 7.4 Gacha Pull Result Lines
The pull result and toast lines live in `assets/gacha_lines.md` (one `key: text` per line, loaded once; keys checked by a test against the code). Copy is owner tone, pure ASCII:
- `won_5050`: `50/50 WON! Chat is spamming the clip button.`
- `lost_5050`: `Lost the 50/50. Chat saw it. Next one is guaranteed.`
- `guaranteed`: `Pity paid out. Your oshi is live!`
- `result_new`: `New unlocks! Chat says it was rigged.`
- `result_dupes_only`: `All dupes. Chat is typing F.`
- `duplicate`: `Duplicate. Already in the collection.` / `duplicate_level`: `Duplicate oshi! Level up.`
- `new_background`: `NEW STREAM SET! Chat says it looks expensive.`
- `not_enough_money`: `NOT ENOUGH MONEY! STREAM LONGER!` / `all_owned`: `WHALE STATUS ACHIEVED! EVERYTHING OWNED.`
- `locked_oshi`: `LOCKED - Pull on the Oshi Banner` / `locked_cosmetic`: `LOCKED - Pull on the Stage or BGM Banner`

### 7.5 Franchise-Name Renames (UI strings only; ids never change)
Put the nod as a `// nod: X` comment on the entry. Owner-supplied MIDI attribution credits in `assets/bgm/*.ini` stay verbatim.

| Where | id / location | Old (UI) | New (UI) | `// nod:` comment |
|---|---|---|---|---|
| BGM title | `endfield_conveyor` | `Endfield Conveyor` | `Outpost Conveyor` | `Arknights: Endfield` |
| BGM mood | `endfield_conveyor` | `Punchy industrial synth-arpeggio (Arknights: Endfield nod)` | `Punchy frontier-factory synth arpeggio` | `Arknights: Endfield` |
| Platform skin | `endfield_industrial` | `Endfield Industrial` | `Outpost Industrial` | `Arknights: Endfield` |
| BGM fallback title | `schale_coffee_break` | `Schale Coffee Break` | `Club Room Coffee Break` (shown only when the owner's `RE Aoharu` MIDI is absent) | `Blue Archive` |
| BGM mood | `schale_coffee_break` | `Breezy sunny lobby future-chiptune (Blue Archive nod)` | `Breezy sunny club-room future-chiptune` | `Blue Archive` |
| BGM mood | `hollow_cassette` | `Funky urban CRT groove (Zenless Zone Zero nod)` | `Funky late-night CRT city groove` | `Zenless Zone Zero` |
| BGM mood | `turf_final_spurt` | `High-energy gallop race fanfare (Umamusume nod)` | `High-energy gallop race fanfare` | `Umamusume` |
| Archetype | `racco` | `Galactic trashcan trailblazer (HSR)` | `Space-faring trashcan diver` | `Honkai: Star Rail` |
| Archetype | `sensei_chan` | `Halo academy student (Blue Archive)` | `Halo-wearing academy student` | `Blue Archive` |
| Archetype | `gnomie_roo` | `Shark-maid hollow agent (ZZZ)` | `Shark-tailed maid agent` | `Zenless Zone Zero` |
| Blurb | `gnomie_roo` (content.rs ~:241) | `Shark-maid hollow agent with a very chunky tail.` | `Shark-tailed maid agent with a very chunky tail.` | `Zenless Zone Zero` |
| Archetype | `gold_sprint` | `Chaotic turf horse-girl (Umamusume)` | `Chaotic turf-racing horse-girl` | `Umamusume` |
| Archetype | `shore_echo` | `Ethereal wave-resonator (WuWa)` | `Ethereal tide-singer` | `Wuthering Waves` |
| Gameplay copy | pitch / any power-up or pad copy | `Endfield Bumpers` | `Bumpers` | `Arknights: Endfield` |
| Game-over quip | copy.rs ~:43 | `Endfield conveyor belt took my dignity.` | `The conveyor belt took my dignity.` | -- |
| Game-over quip | copy.rs ~:39 | `Out of Waveplates and out of luck.` | `Out of stamina and out of luck.` | `Wuthering Waves` |
| Chat (2500m) | copy.rs ~:138 | `zero waveplates energy` | `infinite stamina arc` | `Wuthering Waves` |
| Chat (streak) | copy.rs ~:201 | `endfield express!` | `bumper express!` | -- |

Ids above match `src/content.rs`. Generic words that are not proper nouns (`Hollow`, `Guts`, `Sensei`, `Last Spurt`, `Echo`, `E6S5`) stay.

### 7.6 Controls Hint (first 10 s of every run)
Clear first, tone second. Copy lives in `copy.rs`; icons from §15.

**Layout**: one pill, centered `x = 240`, `y = 592..648` (`56 px` tall, width = content + `2 x 16 px` padding, max `440 px`), radius `16 px`, fill `#FFFFFF` at `90%` alpha, `2 px` `#24222E` border, `3 px` `#CBD5E1` drop shadow. It sits above the touch zone cues and the spawn chibi (head at `y ~ 654`), below the chat band.
- Small tab on the pill's top-left edge (overlapping the border by `8 px`): `HOW TO HOP` (10 px Bold, `#FFFFFF` on `#F472B6`, `6 px` horizontal padding, radius `6 px`).
- Main row (vertically centered, `8 px` gaps between icon and word, one group only (move); no shoot group): words 14 px Bold `#24222E`.
- Optional secondary line under the main row: 10 px Regular `#64748B`.
- If the player's hitbox overlaps the pill, draw the pill at `35%` alpha (the player is never hidden).

**Desktop / keyboard variant** (keycaps `30 x 30`, SPACE keycap `72 x 30`):
- Main row: `(keycap left)(keycap right) move`
- Secondary: `WASD works too`

**Touch variant** (follows the steering mode in Settings):
- `ZONES`: `(icon: tap zone left)(icon: tap zone right) hold a side to move`
- `DRAG`: `(icon: tap ripple) drag to steer`
- `TILT`: `tilt to steer`
- Secondary (all touch modes): `steering mode is in Settings`

**Behavior**: picks the variant by the last input type used (touch vs keyboard/mouse) and switches live. Timeline uses run time (pause freezes it): fade in `0.0 .. 0.25 s`, hold, fade out `9.5 .. 10.0 s`. Never blocks input. Settings toggle `CONTROLS HINT: ON/OFF` (default `ON`) only if trivial.

### 7.7 Preview Copy (Jukebox)
**Jukebox, locked track previewing** (§5.2):
- Deck card, under the title: a pill `(icon: padlock 10 px) PREVIEW - not owned` (10 px Bold, `#64748B` text on `#E2E8F0`, radius `8 px`). Owned tracks show nothing extra.
- Locked row sub-line stays `LOCKED - GACHA` / `LOCKED - <milestone name>`; the title is normal ink. MIDI credits are shown on locked rows too (`by <credit>`).
- Tapping `USE` on a locked row: `ui_denied` + toast `Not owned yet. Pull for it on the BGM Banner.`

### 7.8 Unlockable Backgrounds and the 30 New Characters (pointer)
- Unlockable backgrounds (names, recipes, unlocks, contrast rules): `.agent/DESIGN-BACKGROUNDS.md`. The Wardrobe gets a 4th tab `BACKGROUNDS` (§5.2); locked backgrounds show in full in the stage with `LOCKED` and can't be equipped.
- The 30 new characters (38 total) with recipes and perks: `.agent/DESIGN-ROSTER.md` (extends §3.3).
- Both files follow the project-wide rules at the top of this document.

---

## 8. Synthesized SFX List (21 Effects)

All SFX generated procedurally at `44100 Hz` mono into `sf::SoundBuffer`s at startup.

| ID | Trigger | Synth Recipe |
|---|---|---|
| `jump` | Normal bounce | Square 25%, pitch sweep `260 Hz -> 520 Hz`, `85 ms`, fast exponential decay. |
| `spring` | Bunny spring | Square 50%, rapid boing sweep `220 Hz -> 920 Hz` with 25 Hz vibrato, `210 ms`. |
| `zipline` | Bumper | Sawtooth + Triangle, zip sweep `350 Hz -> 1180 Hz`, `180 ms`. |
| `break_pad` | Glass bait | Band-limited white noise burst + low triangle thud (`140 -> 60 Hz`), `110 ms`. |
| `ghost_pad` | Break after use fade | Soft triangle downward shimmer `660 Hz -> 330 Hz`, `140 ms`. |
| `enemy_pop` | Enemy stomped/shot | Noise pop (`40 ms`) + happy square chirp `440 Hz -> 880 Hz` (`90 ms`). |
| `shield_break` | Shield hit | Glassy descending arpeggio `C6 -> G5 -> E5 -> C5` + short noise crash, `240 ms`. |
| `powerup_start` | Last Spurt / Student Halo | Ascending 4-note square fanfare `C5 E5 G5 C6` (`45 ms` each, `200 ms` total). |
| `superchat` | Superchat lands in chat | Bright rising arpeggio + coin ka-ching shimmer + noise sparkle, in 3 tiers by paid amount (`small <10`, `medium 10..=15`, `big >=16`): small = `E6 G6 B6` then one triangle ping (`~0.33 s`), medium = 5 notes `E6..G7` then two pings (`~0.46 s`), big = 7 notes `C6..G7` then a `C7 E7 G7` square chord plus a `C8` ping (`~0.85 s`). Every tier transposes up `1.5` semitones per two hype-train levels (`0..4` steps); `big` stays under `1.2 s`. Peak-normalized like every other SFX. |
| `game_over` | Run ended | Descending sad square notes `E4 -> Eb4 -> D4 -> C4` with slow slide, `520 ms`. |
| `ui_move` | Menu cursor move | Tiny crisp square tick `720 Hz`, `22 ms`, low volume (`0.4`). |
| `ui_confirm` | Menu select/equip | Clean two-step blip `520 Hz -> 780 Hz`, `70 ms`. |
| `ui_denied` | Locked/insufficient | Low square buzz `160 Hz -> 120 Hz`, `110 ms`. |
| `gacha_meteor` | Pull streak | Filtered noise whoosh + rising triangle sine `220 Hz -> 880 Hz`, `600 ms`. |
| `gacha_b` | Normal card reveal | Single clean cyan ping `E5 + B5`, `180 ms`. |
| `gacha_a` | Lost 50/50 reveal | Sparkling purple triad `F5 -> A5 -> C6`, `320 ms`. |
| `gacha_s` | Won/guaranteed 50/50 reveal | Triumphant gold arpeggio + sustained chord `C5 -> E5 -> G5 -> B5 -> C6 -> E6`, `650 ms`. |
| `stage_boom` | Stage transition bubble | A slowed-down explosion: swelling low-passed noise roar (`380 Hz`), sub sine drop `95 -> 28 Hz` with tape wobble, muffled crack, triangle rumble tail, `~1.45 s`. |
| `brick_break` | A pad removed by the stage clear (once per frame that removes any) | Gritty noise crack + three high noise chips + square thud `110 -> 55 Hz`, `~110 ms`. |
| `pad_click` | New pads uncovered by the stage reveal (once per frame that shows any) | Dry `1900 Hz` square tick + small triangle knock, `~30 ms`. |

---

## 9. Persistence (`save.json`)
Saved automatically on: run end, gacha pull, equipment change, achievement unlock, and settings change.
Data persisted:
- `money`, `best_height_m`, `total_enemies_defeated`, `total_springs_hit`, `total_pulls`
- `oshi_pity` (`0..=9`, the oshi banner's 50/50 cycle counter), `guaranteed_target`, `target_oshi` ("" = no target)
- `unlocked_characters`, `character_levels` (id -> level 1..=10), `character_outfits` (id -> selected outfit), `unlocked_bgms`, `unlocked_hats`, `unlocked_trails`, `unlocked_platforms`, `unlocked_achievements`
- `equipped_character`, `equipped_hat`, `equipped_trail`, `equipped_platform`, `equipped_bgm`, `bgm_shuffle`
- `master_volume`, `bgm_volume`, `sfx_volume`, `touch_control_mode` (`"zones"` | `"drag"` | `"tilt"`), `tilt_sensitivity` (`1.0`), `touch_hud_mode` (`"auto"` | `"on"` | `"off"`)

- Backgrounds (unlocked + `equipped_background`) per `.agent/DESIGN-BACKGROUNDS.md`; new characters reuse `unlocked_characters`. Old saves must load unchanged.

Corrupted/missing `save.json` gracefully initializes defaults (Mochi-tan, Sketchbook Debut, defaults, `0` money) without crashing.

---

## 10. "Do Not" List (Feel Protectors)
1. **Do NOT use non-ASCII glyphs or emoji** in any rendered string (keep every label clean in Liberation Sans). The only exception is danmaku chat lines, whose non-ASCII chars must be Latin-1 or in `assets/fonts/kaomoji-glyphs.txt`; those lines draw with the embedded Noto Sans JP subset (DESIGN §7.3).
2. **Do NOT allow impossible platform gaps** -- never spawn a step where the vertical gap to the next non-breakable pad exceeds `138 px`.
3. **Do NOT let breakable Glass bait replace a guaranteed-path platform** -- breakables are strictly optional decoys.
4. **Do NOT freeze or lock input during menus** -- menu transitions must be snappy (`<= 0.15 s` or instant) and gacha pull animations must always be skippable with `Space/Enter` or a tap anywhere.
5. **Do NOT reproduce melodies from real copyrighted songs** -- agents stick strictly to the original chiptune note tables in Section 4 and never transcribe, compose from memory or download songs. The only exception is MIDI files the owner supplies (§4.8, §14), credited as the owner specifies.
6. **Do NOT clutter the playfield** -- keep Niconico danmaku chat strictly in the `y = 68..398` upper band, rendered **below** platforms/enemies/player at translucent alpha (`62%` regular text, low-opacity superchat pills), capped at `14` simultaneous non-overlapping comments.
7. **Do NOT forget wrap-around ghost rendering** -- popping from `x = 0` to `x = 480` without a visible edge copy feels jarring.
8. **Do NOT make interactive tap/click targets smaller than `48 x 48` logical px** -- undersized buttons ruin portrait phone ergonomics.
9. **Do NOT use text characters as icons or markers** -- no `[!]`, `<`, `>`, `<-`, `->`, `-`/`+` buttons, `?` for unknown/locked, `[S]`, `[||]`, `*`, `x2`-style multipliers, stars or check marks typed as text, and no bracketed tags like `[EQUIPPED]`. Draw them with the icon set in §15 (`src/render/icons.rs`). Real words (`LOCKED`, `BACK`, `USE`, `OWNED`) and numbers (`+3`, `50/50`) are fine. Chat comments are prose and exempt (`www`, `888888`).
10. **Do NOT name the franchise an item parodies in that item's player-visible name or description** -- character names, archetypes, blurbs, perks, track titles and moods, background names, power-up names. Keep that nod as a `// nod: X` code comment; internal ids never change. Franchise names anywhere else (chat, quips, toasts, comments, docs) are fair game. Owner-supplied MIDI attribution credits (`Blue Archive OST (Mitsukiyo) - MIDI arrangement supplied by owner`, `Umamusume: Pretty Derby - MIDI arrangement supplied by owner`) are attribution and stay verbatim.
11. **Do NOT copy specific characters or real people** -- broad archetypes only; no character whose name, hair, colors and outfit combine into a lookalike of an existing one; no real streamers, VTubers or people in names, chat or quips.
12. **Do NOT let chat flood a short run** -- below 1,000 m the run gets at most 5 non-ambient comments; ambient chat stays sparse and only accelerates toward 1,000 m (§7.3.3).

---

## 11. Scope Boundaries (MVP vs. Stretch)
- **MVP (~3.5-5k lines Rust)**: Everything in Sections 1-10 and Section 13 (including full Android touch controls and shared desktop mouse click support).
- **Stretch (only if time & clean budget allow)**:
  - Local Top-5 Run History board on Game Over / Main Menu.
  - "Daily Free Single Pull" cooldown based on system date in `save.json`.
  - Combo bounce counter (`COMBO 2`, `COMBO 3` with drawn pips, viewers on consecutive Springs/Stomps).

---

## 12. Resolved Architect Decisions & Open Questions
### Resolved
1. **Window Scaling**: Resizable aspect-locked letterboxed `480 x 800` SFML `View` (all rendering and pointer coordinates map cleanly into `0..480 x 0..800`).
2. **Typography**: Embedded **Liberation Sans Regular & Bold** TTFs (no OS font search paths required).
3. **BGM Audio**: Pre-rendered looping buffers at `44100 Hz` mono for all 11 tracks (7 chiptune note tables + 3 owner MIDI via the MIDI pipeline + 1 owner-supplied recording; tracks with loop markers play their intro once, then loop).

### Open Questions
1. **Android Accelerometer Sensor**: Confirm whether `sf::Sensor::is_available(Accelerometer)` works reliably on the target Android build/NDK setup. The design treats touch (`ZONES` / `DRAG`) as primary and hides/greys out `TILT` automatically if the sensor reports unavailable.
2. **Android Storage Path**: Confirm the writable app-internal directory for `save.json` on Android so persistence survives app restarts cleanly.
3. **Glass death cause (§7.3.4)**: is "last platform touched was a Glass bait decoy within 3.0 s before the fall" cheap to expose from `Game`? If not, treat it as `Fell`.
5. **Missing owner MIDI (§4.8)**: design hides the track everywhere if its file is absent. Confirm that hiding does not drop it from a save that already owns it (it should reappear when the file returns).

---

## 13. Android / Touch Controls (and Unified Mouse Pointer)

Android is a **portrait, touch-only** experience with zero keyboard assumption. Desktop keyboard flow stays 100% intact, and **desktop mouse clicks reuse the exact same tap/drag hit-testing layer** (making mouse support part of MVP).

### 13.1 Unified Pointer Mapping
- Every touch event (`TouchBegan`, `TouchMoved`, `TouchEnded`) and desktop left-mouse event (`MouseButtonPressed`, `MouseMoved`, `MouseButtonReleased`) is converted through `window.map_pixel_to_coords(pixel, game_view)` into `480 x 800` logical space.
- Taps falling inside the black letterbox bars outside `(0..480, 0..800)` are ignored (except during Title Screen / Gacha Pull skip, where tapping anywhere in the window may still advance if desired).
- **Keyboard/Pointer Sync**: Tapping or clicking any menu item updates the keyboard focus index to that item so switching seamlessly between keyboard and mouse never feels desynced.

### 13.2 In-Game Steering (Touch-First + Optional Tilt)
Players can switch steering mode anytime in **Settings** (including from the Pause menu mid-run):

1. **`ZONES` (Default -- Left/Right Hold)**:
   - Playfield below the top HUD (`y > 58`) is split down the middle at `x = 240`.
   - Holding a finger in `x < 240` applies full Left acceleration (`2600 px/s^2`, max `380 px/s`); holding in `x >= 240` applies full Right acceleration.
   - **Multi-touch thumb roll**: Track active steering finger IDs in press order; if both left and right halves are held simultaneously (e.g., rolling thumbs quickly), the **most recently pressed** steering finger wins! Releasing it seamlessly falls back to any other still-held steering finger.
   - **Onboarding Cue**: At the start of each run (when Touch HUD is visible), display two faint translucent pills (`x = 18..74, y = 730..770` with (icon: chevron left, 22 px) and `x = 406..462, y = 730..770` with (icon: chevron right, 22 px), pill and icon `#24222E` at `16%` alpha) that fade smoothly to `0%` after `3.0 s` or on first steering hold.
2. **`DRAG` (Direct Finger Follow)**:
   - Holding and dragging horizontally anywhere below the top HUD (`y > 58`) steers the chibi toward the finger's logical `x`:
     - Deadzone: `|finger_x - player_center_x| < 12 px` -> apply deceleration (`0` steering input).
     - Outside deadzone: steer smoothly at `clamp((finger_x - player_center_x) / 60.0, -1.0, 1.0) * max_speed` using normal horizontal acceleration (`2600 px/s^2`) so physics remain fair and non-teleporting.
3. **`TILT` (Optional Accelerometer Toggle)**:
   - Only selectable when SFML reports `Sensor::is_available(Accelerometer) == true`; otherwise displayed as `TILT (UNAVAILABLE)` and skipped.
   - Maps portrait lateral tilt (`accel_x`, clamped to `[-1, 1]`) with a `0.06 g` deadzone and full max horizontal speed at `0.32 g / tilt_sensitivity` (`tilt_sensitivity` stepped `0.6..1.6`, default `1.0`).

### 13.3 Touch HUD (no shooting)
- **Touch HUD Visibility (`TOUCH HUD: AUTO / ON / OFF`)**:
  - Default `AUTO`: 3-second zone hints are shown on Android builds OR after any touch event; hidden on Desktop when playing purely with keyboard (the pause button, icon: pause, stays visible in the top HUD on all platforms for mouse/touch access).

### 13.4 Gameplay HUD & Safe Thumb Zones
- **Top HUD Bar**: `58 px` tall (`y = 0..58`), translucent `#FAF7F0` (`88%` alpha), bottom `2 px` `#CBD5E1` border:
  - `x = 12..155`: Distance `1,240m` (`22 px` Bold) + `BEST 2,100m` (`11 px` Bold).
  - `x = 160..300`: Drawn red live dot + `LIVE 2,120` (`12 px` Bold).
  - `x = 305..416`: Pink Money prism + `+N` (`14 px` Bold) Superchat payout toast, flashing briefly when a Superchat lands + (icon: shield, 18 px, silver) when Shield is active.
  - `x = 424..476, y = 5..53`: **Pause Button** (`52 x 48 px` tap target, `#FFFFFF` fill, `2 px` `#24222E` border, icon: pause 22 px).
  - **Bottom-left now-playing chip** (owner request): a pill at `x = 12, y = 772, h = 26 px` with (icon: music note, `14 px`) + the playing track's display title (`11 px` Bold, `...`-truncated to fit, pill right edge `<= 396`). `#FAF7F0` at `85%` alpha fill, `1.5 px` `#24222E` outline. Drawn by the app above every other element (result screen and pause overlay included) on the main menu and at all times during a run (running, paused, game over), for every track (built-in, bundled, custom; slot-override titles included); source is `audio.current_bgm()` with the equipped BGM as fallback. Tapping the chip toggles the master mute (save flag `muted`; the icon switches to a struck-through note and the MASTER/BGM/SFX slider values are preserved, not zeroed).
- **Bottom Safe Margin**: Keep `y = 776..800` (`24 px`) free of interactive controls so Android bottom swipe-up gesture navigation never clashes with taps.

### 13.5 Menu Tap Navigation Rules (All Screens)
- **Minimum Target Size**: Every tappable button, tab, arrow, slider step, and list row is **`>= 48 x 48` logical px**, with at least `8 px` spacing between adjacent destructive/currency buttons.
- **Press Feedback**: Tapped controls briefly shift fill lightness / offset `+2 px` vertically while finger is held, and trigger on release (`TouchEnded` inside the control's bounds) unless noted as immediate (like steering).
- **Vertical Drag-to-Scroll**: Scrollable lists (Wardrobe, Jukebox, Milestones, Stats) scroll smoothly when dragging vertically (`> 12 px` drag threshold cancels the row tap so scrolling never accidentally buys or equips an item!). Desktop mouse wheel also scrolls these lists.
- **Universal Back Button**: Every sub-screen places a **BACK** button (icon: back arrow + word `BACK`, `98 x 48 px`) at top-left `x = 10..108, y = 8..56`.
- **Screen-by-Screen Tap Behavior**:
  - **Title Screen**: Tap anywhere to go live -> Main Menu.
  - **Main Menu**: Single tap on `PLAY` (`360 x 58`), or any of the `2 x 4` grid tiles (`212 x 56`, `STATS` and `QUIT` on the last row) opens that screen directly.
  - **Character Select**: Tap any `104 x 104` portrait card. Unlocked = immediately equips & previews with `ui_confirm` chime; Locked = previews the full character, plays `ui_denied`, shows `LOCKED` + lock source.
  - **Gacha Banner**: Tap the `OSHI BANNER` / `MERCH BANNER` / `BGM BANNER` tabs (`148 x 48`); tap a grid card to open its preview overlay (oshi banner: the overlay carries the `MARK AS PITY TARGET` / `REMOVE PITY TARGET` toggle), and the chevron buttons (`52 x 36`) to change grid pages; tap a pull button (oshi: `1x PULL: 100` / `10x PULL: 900`, `212 x 58`; merch and BGM: `1x` / `5x` / `10x`, `137 x 58`). In the overlay, BACK / right click / Escape / a tap outside the panel closes it.
  - **Gacha Pull Animation Overlay**: Tap **anywhere** during meteor streak to skip directly to the flash/reveal; once cards finish flipping, tap **anywhere** (or the bottom `CONTINUE` `220 x 50` button) to close.
  - **Wardrobe**: Tap `HATS` / `TRAILS` / `PLATFORMS` / `BACKGROUNDS` tabs (`105 x 48`). Tap any unlocked `444 x 56` row to equip immediately; tap a locked row to preview it live on the stage without equipping.
  - **Jukebox**: Tap `SHUFFLE: ON/OFF` (`156 x 48`) on the cassette deck; tap the left body of any `444 x 56` track row (owned or locked) to preview it live, and tap its right-side `USE` pill (`92 x 48`, greyed and refusing on locked rows) to set it as active Gameplay BGM. Leaving the Jukebox while a locked track previews switches back to the equipped/menu BGM.
  - **Milestones**: Drag-scrollable `444 x 72` progress cards (read-only).
  - **Settings**: Tap the minus / plus icon buttons (`48 x 48`) or tap/drag directly along the `220 x 48` volume bars; tap any `444 x 52` toggle row to cycle its value; tap `RESET SAVE DATA` (`260 x 50`) -> confirm modal (`CANCEL` / `WIPE SAVE`, `140 x 52` each).
  - **Pause & Game Over Overlays**: Stacked `260 x 52` buttons (`12 px` gap).

### 13.6 Android Back Button & App Lifecycle
- **Android Back Button** (mapped identically to `Escape`):
  - **Gameplay** -> opens **Pause** overlay (never exits mid-run).
  - **Pause Overlay** -> resumes **Gameplay**.
  - **Gacha Pull Animation** -> skips meteor if mid-flight, or closes results if finished.
  - **Reset Save Modal** -> cancels modal back to Settings.
  - **Any Sub-Screen / Game Over** -> returns to **Main Menu**.
  - **Main Menu** -> shows a subtle `2.0 s` bottom toast `"Tap Back again to exit"` (second Back within `2.0 s` exits cleanly, preventing accidental Android edge-swipe quits).
  - **Title Screen** -> exits cleanly.
- **Auto-Pause on Focus Loss**: Receiving `LostFocus` / Android `onPause` during active Gameplay automatically enters the **Pause** overlay and pauses BGM playback; returning (`GainedFocus`) keeps the Pause overlay open until the player taps `RESUME`.

---

## 14. BGM Tracks (Bundled + Custom) -- Taste/UX Only

Principle: the 7 built-in BGMs stay the heart of the game; bundled tracks are a quiet bonus shelf. Custom MIDI is never advertised in menus except in the Jukebox. The game bundles only sources the owner supplied: two slot overrides (`schale_coffee_break` -> `RE Aoharu`, `turf_final_spurt` -> `Umapyoi Densetsu`), three new MIDI tracks (§4.8: `Hologram Tubers`, `Unpaid Overtime`, `Kunai Commute`) and one recorded track (§4.9: `Can You Send Me 30K?`), 11 BGMs total. Credit always goes to the arranger/composer the `.ini` sidecar or file names.

### 14.1 Credit Text (all sources)
- Built-in 7 BGMs: credit line is `OSHI HOP Studio` (shown identically on deck card, toast and rows below; no special-casing needed).
- Credit resolution order: sidecar `credits` -> MIDI file's first text/copyright meta event (trimmed to 40 chars) -> `Unknown arranger`.
- Title resolution order: sidecar `title` -> MIDI track-name meta event (if non-empty and not "Track 1"/"Untitled") -> filename without its extension, with `_` and `-` replaced by spaces, each word capitalized, trimmed to 28 chars with trailing `...` if longer. Example: `my_cool-song_v2.mid` -> `My Cool Song V2`.
- Credit display format everywhere: `by <credit>` (e.g. `by Unknown arranger`). Truncate with `...` to fit; never wrap.
- Sidecar: same-name `<stem>.ini` next to the source (bundled and custom). Keys `title`, `description` (Jukebox mood line), `credits`, `icon`; bundled tracks also read `unlock`; the id is always the file name and there is no `order` key. MIDI-only keys: `bpm_scale`, `channel.<n>`, `start_bar`, `loop_start`/`loop_end` in MIDI ticks. Audio-only keys on recorded sources: `loop_start`/`loop_end` in seconds (default: the whole file loops) and `volume` (gain `0..=2`, default `1`). Extra keys are ignored (dev warning only); bad values fall back to the file/name defaults.
- Recorded sources (`*.webm`, `*.mp3`, `*.opus`, `*.ogg`) are transcoded to mono 44.1 kHz Ogg Vorbis at build time, so playback, looping, the visualizers and the Jukebox treat them exactly like MIDI tracks.
- Icon: `icon = music_note|heart|shield|sparkle|check` (drawn from `src/render/icons.rs`). Absent or unknown -> `music_note`; built-in BGMs always show `music_note`.

### 14.2 Jukebox
- **Ordering**: built-in 7 (existing order) -> BUNDLED tracks (by file name) -> CUSTOM tracks (alphabetical by title). Locked bundled tracks sort among bundled, shown as locked rows.
- **Source tag**: a small pill at the row's left of the sub-line: built-in = no pill; bundled = `BUNDLED` (`#64748B` text on `#E2E8F0`, 10 px Bold); custom = `CUSTOM` (`#0F766E` text on `#CCFBF1`, 10 px Bold). Every row (built-in, bundled, custom) carries the border of its origin accent, with no origin text; built-in rows also carry the `AI GENERATED` badge.
- **Row sub-line** (11 px Regular, `#64748B`): built-in = existing mood text; bundled/custom = source pill, then `by <credit>  |  <bpm> BPM`. Locked bundled: (icon: padlock 10 px) `LOCKED - GACHA` or `LOCKED - <achievement name>` (same style as other locked rows), followed by `by <credit>`; the credit is attribution and is never hidden.
- **Section dividers**: thin non-tappable `24 px` header rows with the words `BUNDLED` and `YOUR MIDI FILES` (10 px Bold, `#64748B`, centered) between two drawn `1 px` `#CBD5E1` lines (`40 px` long, `8 px` from the word), only when that group has at least one track. No dash characters.
- **Deck card**: title (existing), then second line mood for built-ins or `by <credit>` for MIDI tracks (same slot, 12 px). Equalizer bars use the track's bpm after `bpm_scale`.
- Custom tracks are always unlocked, never cost anything, never appear in gacha, and can be set with `[ USE ]` like any other. Shuffle includes them (only unlocked tracks).

### 14.3 In-Run OST Name
- The playing track's name is always displayed in the bottom-left now-playing chip (spec in §13.4): every track (built-in, bundled, custom), during the whole run and on the main menu; the chip doubles as the mute toggle. This replaces the earlier temporary `NOW PLAYING:` toast; the `by <credit>` attribution stays in the Jukebox rows and deck card only.

### 14.4 Gacha
- Bundled tracks with unlock `gacha` join the BGM banner pool exactly like built-in BGMs: uniform odds, counted in pool totals, covered by the oshi banner's 50/50 only via its own banner (bundled tracks never appear on the oshi banner). No special banner for MIDI.
- Reveal card for a bundled track: normal BGM card plus a third line `by <credit>` (10 px Regular). New-unlock tag text is the normal `NEW!`.
- Unlock `default` = owned from the start (listed as unlocked, not in gacha). Unlock = achievement id: not in gacha, shown as locked with that achievement's name until earned, then toast as usual.
- Pool counts in Section 3.2 grow only when bundled files exist; with the empty repo nothing changes.

### 14.5 Empty State and Info
- When there are zero custom tracks, the Jukebox list ends with a non-tappable `444 x 96` info card (dashed `#CBD5E1` border, 12 px Regular `#64748B`, centered, 3 lines, ASCII):
  - Desktop: `Want your own music?` / `Drop .mid files into:` / `<data dir>/midi/` (full path, shrinks to fit; row is selectable-to-copy not required).
  - Android: `Custom MIDI needs file access.` / `Copy .mid files to the app's files/midi/` / `folder (via adb). Bundled songs work out of the box.`
- Second info line under it (desktop only, 10 px): `Restart the game after adding files.` (swap for `Rescan` if engineering supports a rescan; see questions).
- When there are custom tracks, the card is replaced by a one-line footer `<N> custom track(s) loaded - <data dir>/midi/` (10 px).

### 14.6 Loading and Broken Files
- Rendering happens during the existing loading screen; status line: `Rendering MIDI tracks... <n>/<total>` (only shown if total > 0).
- A broken, empty, or unparseable file never crashes or blocks startup. It appears as a non-playable row in the Jukebox with `#F43F5E` sub-line: `Could not read this file` (generic) and title from filename. Tapping it plays `ui_denied` and shows the toast `That MIDI file is broken. Try re-exporting it.`
- Specific sub-lines when known: `File too large (max 1 MB)`, `Too long (max 5 min)`, `No notes found`.
- Broken bundled files (should not happen) are silently skipped and logged; they never show in the Jukebox.
- Max 64 custom tracks listed; extras ignored with footer `Showing first 64 files`.

### 14.7 Do Not (MIDI)
- Do NOT put any song titles, example artists or copyrighted names in copy or the empty state. The only exception is the owner's own sidecar entries (titles and attribution credits for the MIDI files the owner supplied), copied verbatim.
- Do NOT add MIDI entries to the Main Menu, Gacha banner art or Title; the Jukebox is the only home.
- Do NOT hide credits for MIDI tracks; if unknown, show `by Unknown arranger`.
- Do NOT block gameplay start on MIDI loading beyond the existing loading screen.

### 14.8 Questions for Engineering
1. Can the Jukebox support a rescan on entry (cheap re-render of only new/changed files), so `Restart the game after adding files.` can become automatic? If not, keep the restart line.
2. Are the limits (1 MB file, 5 min, 64 custom files) acceptable for memory, given rendered mono 44.1 kHz buffers (~5 min = ~26 MB each)? Adjust the numbers in 14.6 as needed; tell design the final values.
3. Can the MIDI text/copyright/track-name meta events be read cheaply for the fallbacks in 14.1?
4. Is a section-divider row type easy in the Jukebox list, or should the source pill alone carry the grouping?

---

## 15. Procedural Icon Set (`src/render/icons.rs`)

Every symbol that is not a real word is drawn from this set (rule §10.9). Each icon takes **center, size `s` (edge of its bounding square, px) and color**. Geometry below is in units of `s`, relative to the center (`x` right, `y` down), so it stays crisp at any scale. Style: same hand-drawn look as the rest, **`2 px` `#24222E` ink outline** (`1.5 px` when `s < 14`; outline width does not scale). "Color" = the main fill; where a default is given, callers normally pass it. No font glyphs, emoji or bitmaps, except the SPACE word (a real word).

| Icon | Default color | Recipe | Used for (replaces) |
|---|---|---|---|
| `padlock` | `#94A3B8` | Body rounded rect `x -0.36..0.36, y -0.04..0.46`, radius `0.08`. Shackle: top half-ring centered `(0, -0.04)`, outer radius `0.26`, thickness `0.10`, fill `#CBD5E1`, legs down to `y -0.04`. Keyhole: ink dot r `0.06` at `(0, 0.16)` + ink triangle `(-0.04,0.18) (0.04,0.18) (0,0.32)`. | Every LOCKED state: char-select cards (16 px), Wardrobe/Jukebox rows (10-12 px), preview pills |
| `back_arrow` | `#24222E` | Head triangle `(-0.45,0) (-0.05,-0.36) (-0.05,0.36)` + shaft rect `x -0.08..0.45, y -0.13..0.13`, one merged shape. Ink color needs no extra outline. | BACK button, 18 px, left of the word (`< BACK`) |
| `chevron_left` / `chevron_right` | `#24222E` | Polyline `(0.18,-0.36) -> (-0.18,0) -> (0.18,0.36)` (mirrored for right), stroke `0.16 s`, round joins and caps. If color is not ink, draw an ink stroke `4 px` wider underneath. | Banner target buttons (24 px in 52x52), touch zone cue (22 px), char-select/scroll arrows (`<`, `>`) |
| `notification_dot` | `#F43F5E` | Circle r `0.5`, `2 px` `#FFFFFF` ring inside the ink outline. Pulse: scale `1.0 -> 1.15 -> 1.0` over `1.2 s`. Badge variant with a count: pill height `s`, width `max(s, text + 8)`, number 10 px Bold white. Default `s = 12`. | Main menu GACHA corner (`[!]`) |
| `equalizer(n, bpm, playing)` | cycles `#34D399`, `#F472B6`, `#38BDF8` | `n` bars side by side across width `s`, bar width `s / (1.5 n)`, bottom-aligned at `y = 0.5`. Height `= (0.2 + 0.8 * abs(sin(t * bpm / 360 * PI * (1 + 0.37 i) + 1.3 i))) * s` (slowed 6x vs the raw beat rate so it pulses instead of strobing). Ink outline 1.5 px. Not playing: all bars `0.2 s`, static. | Jukebox deck (12 bars), now-playing row (4 bars, 16 px, replaces `> title`) |
| `music_note` | `#24222E` | Head ellipse `0.34 x 0.26` rotated `-20 deg` at `(-0.14, 0.28)`; stem rect `x 0.02..0.12, y -0.42..0.28`; flag polygon `(0.12,-0.42) (0.40,-0.20) (0.30,-0.08) (0.12,-0.22)`. | BGM rows/cards where no equalizer fits (gacha BGM reveal card, shop BGM rows) |
| `minus` | `#24222E` | Rounded rect `x -0.32..0.32, y -0.09..0.09`, radius `0.09`. | Settings volume down (`-`), 22 px in 48x48 |
| `plus` | `#24222E` | `minus` + vertical rounded rect `x -0.09..0.09, y -0.32..0.32`. | Settings volume up (`+`) |
| `sparkle` | `#FACC15` | 4-point star polygon `(0,-0.5) (0.12,-0.12) (0.5,0) (0.12,0.12) (0,0.5) (-0.12,0.12) (-0.5,0) (-0.12,-0.12)` + a second one at scale `0.35` centered `(0.34,-0.34)`. Twinkle: scale `0.85..1.0` at `1.5 Hz`. | Gacha flourishes (text `*` / stars), logo |
| `sealed_card` | origin/50-50 accent of the pull | Card rounded rect `0.62 x 0.88`, radius `0.07`, fill `#2A2F4A`, ink outline; inner border inset `0.05` in the accent color, 2 px. Wax seal: circle r `0.16` at center, accent fill, ink outline, with a white `sparkle` of `0.22 s` inside. Gentle glow: seal alpha `0.8..1.0` at `1 Hz`. | Unrevealed gacha card (`?` in gacha/pull.rs) |
| `keycap(Left/Right/Up/Down)` | face `#FFFFFF` | Lip: rounded rect `30 x 30` (scaled by `s/30`), radius `6`, fill `#CBD5E1`, offset `+3 px` down, drawn first. Face: same rect, ink outline. Arrow inside: ink triangle head + shaft, total length `0.5 s`, pointing the key's direction. | Controls hint (§7.6) |
| `keycap(Space)` | face `#FFFFFF` | Same as `keycap` but `72 x 30` (width `2.4 s`); word `SPACE` 11 px Bold ink centered instead of an arrow. | Controls hint |
| `tap_ripple` | `#24222E` | Dot r `0.14`; ring r `0.30` (2 px, 60% alpha); ring r `0.46` (2 px, 30% alpha). Rings expand by `+0.08` and fade over a `1.2 s` loop. | Touch hint (DRAG / TILT) |
| `tap_zone(Left/Right)` | `#F472B6` | Phone outline: rounded rect `0.7 x 1.0`, radius `0.1`, ink 2 px, white fill; its left (or right) half filled with the color at 35% alpha; a `tap_ripple` at `0.4 s` centered in that half. | Touch hint (ZONES) |
| `pause` | `#24222E` | Two rounded rects `x -0.26..-0.08` and `x 0.08..0.26`, `y -0.30..0.30`, radius `0.05`. | HUD pause button 22 px (`[||]`) |
| `check` | `#34D399` | Polyline `(-0.32,0.02) -> (-0.08,0.28) -> (0.34,-0.26)`, stroke `0.16 s`, round caps, on an ink stroke `3 px` wider. | `EQUIPPED` / `OWNED` pills (12 px, before the word) |
| `shield` | `#D7DEE8` | Medieval heater shield: flat top at `y -0.44`, half-width `0.42`, straight sides down to `y 0.14`, then an arc (center `y 0.05`, r `0.43`) curving to a point at `y 0.48`. Fill white at 60% alpha, `2 px` ring in the color, ink outline; white glint arc on the top-left (`200..245 deg`, radius `0.28`, 2 px). | HUD Shield indicator (`[S]`) |
| `live_dot` | `#F43F5E` | Circle r `0.5`, no outline; alpha pulse `0.6..1.0` at `1 Hz`. | HUD `LIVE` (`*`) |

Buttons with an icon (`icon_button`): icon centered, or icon + word with `8 px` between them; the icon follows the button's text color (ink on white, white on filled buttons); press feedback as in §13.5.
