# OSHI HOP: 50/50 -- Game Design Specification

> **Chosen Direction**: **Sketchbook Stream Ascent** -- combining the crisp, immediately readable warm graph-paper DNA of classic Doodle Jump with 2024-2026 VTuber stream chrome and full-drama gacha pull animations.
> **Why**: Warm notebook contrast makes procedural SFML vector chibis, pastel accessories, and neon rarity effects pop cleanly with zero external art assets, while giving every jump, milestone, and 10-pull instant meme charm.

---

## 1. Concept, Title & Tone

- **Title**: `OSHI HOP: 50/50`
- **Subtitle**: `A Pity-Fueled Vertical Ascent`
- **Genre**: Endless vertical arcade jumper (Doodle Jump clone) with gacha collection & cosmetics.
- **Target Platform**: Desktop (Linux/Windows/macOS) & Android (portrait phone, touch-first), Rust + SFML (`rust-sfml`), `480 x 800` logical portrait resolution rendered through a resizable aspect-locked letterboxed SFML `View`.
- **Tone**: Playful, affectionate, self-aware 2024-2026 internet weeb/gacha/VTuber humor -- lively late-night Discord call energy, never mean-spirited and never wall-of-text cringe. All user-facing copy is **pure ASCII/Latin** (rendered with the embedded **Liberation Sans Regular/Bold** TTF font; no Japanese glyphs, no emoji).
- **One-Paragraph Pitch**: Climb an endless sketchbook stream-tower as chibi parody-archetype VTubers and gacha protagonists, bouncing off Echo Pads, Endfield Zipline Pylons, and Hop-Boo Springs while dodging Salt Clouds and Flat-DEF Slimes. Every meter climbed grows your live stream viewer count and earns **Pity Shards** to pull on the **Standard Oshi Banner** -- complete with glowing meteor reveals, 50/50 drama, soft/hard pity, and duplicate **Spark Tokens** for the direct Exchange Shop -- unlocking 8 characters with gameplay perks, 7 original chiptune BGMs, and 14 procedural cosmetics.

---

## 2. Core Gameplay & Physics Feel

### 2.1 Controls
Desktop supports full keyboard AND mouse click navigation (mouse clicks share the unified touch tap layer defined in Section 13). Android is touch-first with an optional accelerometer tilt mode (full touch spec in Section 13).

| Action | Keyboard Primary | Keyboard Alt | Touch / Mouse | Notes |
|---|---|---|---|---|
| Move Left | `Left Arrow` | `A` | Hold left half (`ZONES`) / drag left / tilt | Smooth air accel, screen wrap-around |
| Move Right | `Right Arrow` | `D` | Hold right half (`ZONES`) / drag right / tilt | Smooth air accel, screen wrap-around |
| Shoot Superchat Pellet | `Space` | `Up Arrow` / `W` | Tap `SHOOT` button or quick-tap upper playfield | Optional offense; fires straight up |
| Pause / Back | `Escape` | `P` (gameplay only) | Tap top-right `[||]` / top-left `[< BACK]` / Android Back | Opens Pause overlay or returns |
| Quick Restart (Game Over) | `R` | `Space` / `Enter` | Tap `RUN IT BACK` | Instant new run |
| Menu Navigate | `Arrow Keys` | `W / A / S / D` | Tap any button/card; drag vertically to scroll lists | Keyboard + pointer always stay in sync |
| Menu Confirm | `Enter` | `Space` | Tap target (`>= 48x48 px`) | Equips, pulls, confirms |
| Switch Tabs | `Q / E` | `Tab` | Tap tab pill | Used in Gacha/Shop & Wardrobe |

### 2.2 Physics Feel Targets (60 Hz Fixed Timestep)
- **Logical Playfield**: `480 x 800 px`.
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
- **Superchat Pellet (Shooting)**:
  - Speed: `vx = 0, vy = -900 px/s`, size `10 x 14 px` glowing diamond (`#F43F5E` fill, `#FFF1F2` core, 2px `#24222E` outline).
  - Cooldown: `0.28 s`, max `3` active pellets on screen.
  - Despawns when leaving top of camera.
  - Playing purely without shooting is 100% viable (all enemies except Lag Spikes can be stomped; Lag Spikes can be dodged).
- **Camera**:
  - Upward-only tracking: `camera_top = min(camera_top, player_y - 340.0)`. Never scrolls downward.
- **Scoring & Height**:
  - `height_m = floor(max_climb_px / 10.0)` (10 px = 1 meter).
  - Flavor HUD **Live Viewers**: `12 + floor(height_m * 1.7) + enemies_defeated * 15`.
- **Run-End Conditions**:
  - **Fall**: Player top drops below `camera_top + 830.0`. Immediately transitions to Game Over.
  - **Enemy Hit** (when not invulnerable and not stomping from above):
    - If **Whale Shield** is active: shield shatters (`shield_break` SFX, screen shake `4 px` for `0.15 s`), enemy is knocked away (`+15 Shards`), player gains `0.8 s` invulnerability flashing.
    - Otherwise: player enters a `0.45 s` tumble-out state (`vy = -260 px/s`, rotates `540 deg/s`, collisions disabled) until falling below bottom -> Game Over.

### 2.3 Platform Types
All platforms are `72 x 14 px` (unless noted) with a `2 px` `#24222E` ink outline and subtle `3 px` bottom highlight/shadow lip.

| Platform | Theme Nod | Visual Recipe (Default Skin) | Behavior |
|---|---|---|---|
| **Sketch Pad** | Classic notebook | `#6EE7B7` body, `#34D399` 4px bottom lip | Solid unlimited bounces (`vy = -730`). |
| **Conveyor Slider** | Arknights: Endfield | `#38BDF8` body, `#0284C7` lip, 3 tiny white `>` chevrons | Moves horizontally between `x = 16` and `x = 464 - 72` at `75..155 px/s`. |
| **Copium Glass** | 50/50 copium | `#F59E0B` body, `#B45309` lip, 2 dark diagonal crack lines | **Does not bounce.** Shatters into 4 falling rect shards on touch (`break_pad` SFX). Spawned ONLY as extra decoys, never replacing the sole reachable path. |
| **Ghost Ping** | Stream delay | `#C084FC` body, `#9333EA` lip, lighter dashed inner line | Gives 1 normal bounce (`2` bounces for Shore-Echo), then flashes white and vanishes in `0.20 s` (`ghost_pad` SFX). |
| **Zipline Pylon** | Arknights: Endfield | `72 x 16 px`, `#FACC15` body with 3 diagonal `#1E1B2E` hazard stripes, tiny cyan anchor light on center | Mega-bounce: `vy = -1050 px/s` (~`315 px` climb) + player does a quick `360 deg` front flip over `0.35 s`. |
| **Hop-Boo Spring** *(attachment)* | Zenless Zone Zero | `20 x 14 px` rounded charcoal pod (`#2D2A3E`) with 2 tall bunny-ear polygons and 2 glowing `#A3E635` dot eyes, perched on top of a Sketch Pad or Conveyor Slider | Super-bounce: `vy = -1260 px/s` (~`453 px` climb), Hop-Boo stretches vertically then rebounds, spawns 8 lime star particles (`spring` SFX). |

### 2.4 Power-Ups & Pickups
Spawn floating `18 px` above normal Sketch Pads, gently bobbing `+/- 4 px` at `2.5 Hz`. Hitbox `28 x 28 px`.

| Item | Theme Nod | Visual Recipe | Effect |
|---|---|---|---|
| **Final Spurt Shoes** | Umamusume | Crimson boot silhouette (`#EF4444`) with gold wing triangle (`#FACC15`) & white sole | **`2.6 s`** jetpack flight at `vy = -1020 px/s` (~`265 m` climb). Invulnerable to enemies, spawns golden speed-lines & sparks, magnetizes Shards within `90 px`. Exit velocity smoothly clamps to `-520 px/s`. |
| **Echo Halo** | Blue Archive / WuWa | Double concentric cyan rings (`#22D3EE` outer `24 px`, `#CFFAFE` inner `14 px`) spinning above head | **`1.6 s`** steady ascent at `vy = -760 px/s` (~`121 m` climb). Invulnerable while rising, emits expanding cyan ring particles every `0.15 s`. |
| **Whale Shield** | Gacha whales | Gold orb (`#FACC15` rim, `#FEF08A` 40% fill) with tiny `$` mark inside | Grants a persistent glowing aura ring (`48 px` dia) around player that absorbs 1 enemy collision. Picking up a second while already shielded immediately grants `+15 Shards`. |
| **Pity Shard** | Primogem / Astrite / Polychrome | `16 x 16 px` rotated diamond (`#F472B6` outer, `#FDE047` inner facet, white glint dot) | Grants `+3 Shards` (`+4` for Racco). Spawns in arcs of `1-3` above platforms. |

### 2.5 Enemies & Hazards
First appears above `350 m`. Spawn rules: max `1` enemy per `420 px` vertical band; never spawns within `30 px` of a single mandatory platform's center.

| Enemy | Theme Nod | Visual Recipe | Behavior & Defeat |
|---|---|---|---|
| **Flat-DEF Slime** | Artifact / Echo RNG | `38 x 28 px` blobby dome (`#7C3AED` fill, `#A78BFA` highlight, angry `>_<` dark eyes, tiny white `DEF` text across belly) | Bobs vertically `+/- 8 px` in place. **Stomp** from above (`vy > 0`, player feet above enemy center) -> bounces player `vy = -820 px/s`, enemy squashes & pops (`+5 Shards`). Or **1 Pellet** to pop. |
| **Salt Cloud** | Gacha salt | `48 x 30 px` 3-circle puffy cloud (`#64748B`, dark brow `#1E293B`, 2 light-blue `#38BDF8` tear drops below) | Patrols horizontally across `x = 40..440` at `95 px/s`. Stompable (`vy = -820 px/s`) or **1 Pellet** (`+8 Shards`). |
| **Lag Spike** *(1200m+)* | VTuber scuff | `34 x 34 px` broken red buffering ring (3 thick `#F43F5E` arc wedges rotating at `240 deg/s`, dark center dot) | Static hazard. **NOT stompable** (hurts from any angle unless invincible). Destroyed by **2 Pellets** (flashes white on hit 1) for `+12 Shards`, or dodged/bypassed with flight power-ups. |

### 2.6 Difficulty Ramp & Guaranteed-Solvable Generator
The generator maintains `highest_plat_y` and generates upward in steps until `highest_plat_y < camera_top - 250`.
Every step spawns **1 guaranteed-reachable platform** at `y = prev_y - rand(min_gap..max_gap)`. Because `max_gap` never exceeds `136 px` (comfortably below the `152.3 px` normal jump apex) and horizontal wrap-around allows reaching any `x` across `480 px` within `0.63 s` (jump duration `0.83 s`), every sequence is guaranteed solvable. Optional Breakable decoys, Power-Ups, Shards, and Enemies are layered on top.

| Height Band | Gap (px) | Normal | Moving (Speed) | Ghost | Zipline | Breakable Decoy % | Spring % | Power-Up % | Enemy % (per 420px) |
|---|---|---|---|---|---|---|---|---|---|
| `0 - 300m` | `46 - 84` | 90% | 10% (`75 px/s`) | 0% | 0% | 0% | 14% | 3% | 0% |
| `300 - 800m` | `58 - 104` | 60% | 22% (`95 px/s`) | 12% | 6% | 10% | 11% | 4% | 28% (Slime) |
| `800 - 1800m` | `72 - 120` | 38% | 32% (`120 px/s`) | 20% | 10% | 16% | 9% | 4% | 42% (Slime/Cloud/Lag@1200m) |
| `1800 - 3500m` | `84 - 130` | 24% | 38% (`140 px/s`) | 28% | 10% | 20% | 8% | 3.5% | 55% (All) |
| `3500m+` | `92 - 136` | 18% | 44% (`155 px/s`) | 30% | 8% | 22% | 7% | 3.5% | 65% (All) |

*Note*: Starting floor at `y = 740` always has 5 evenly spaced Sketch Pads across the screen plus 1 guaranteed pad at `y = 660` directly above player spawn (`x = 240, y = 700`) so runs never start unfairly.

---

## 3. Currency, Gacha & Unlock Economy

### 3.1 Currencies
1. **Pity Shards** (`SHARDS`): Earned every run.
   - Height payout: `floor(height_m / 12)` (min `5` shards if `height_m >= 20`).
   - In-run pickups (`+3` / `+4` per Shard crystal) + enemy defeats (`+5` / `+8` / `+12`).
   - Achievement one-time payouts (see Section 3.6).
   - Target pacing: average 2-minute run yields `80 - 170 Shards` (1-2 single pulls per run, 10-pull every ~3 runs).
2. **Spark Tokens** (`SPARKS`): Earned from duplicate gacha pulls.
   - Duplicate **B-Rank**: `+10 Sparks` (`+15` if all B-Rank items already owned).
   - Duplicate **A-Rank**: `+25 Sparks`.
   - Duplicate **S-Rank**: `+60 Sparks`.

### 3.2 Gacha Banner ("STANDARD OSHI BANNER")
- **Prices**: `1x PULL = 50 Shards` | `10x PULL = 450 Shards` (10% discount).
- **Rarity Rates & Pool Counts**:
  - **S-Rank (5-Star, Gold `#FACC15`, 4 items)**: Base **`4%`**.
    - **Soft Pity**: Starting at `pity_s >= 15`, add `+8%` per pull (`15->12%`, `16->20%`, ...).
    - **Hard Pity**: Guaranteed S-Rank at pull **`25`** (`pity_s` resets to `0` on any S-Rank).
    - **50/50 Target Rule**: Player selects 1 of the 4 S-Rank characters as **Target Oshi** on the Banner screen (changeable anytime without losing pity!). When rolling an S-Rank:
      - If `guaranteed_target == true`: award Target Oshi, set `guaranteed_target = false`.
      - Else: 50% chance Target Oshi (`WON 50/50!`), 50% chance random other S-Rank (`LOST 50/50!`, sets `guaranteed_target = true`).
  - **A-Rank (4-Star, Purple `#A855F7`, 10 items)**: Base **`22%`**. Guaranteed at least 1 A-Rank (or S-Rank) every **`10`** pulls (`pity_a` resets on A-Rank or S-Rank).
  - **B-Rank (3-Star, Cyan `#38BDF8`, 9 items)**: Remaining **`74%`**.
- **Pool Distribution Within Tier**: Uniform random among all gacha-eligible items of that tier (Characters + BGMs + Cosmetics). Achievement-exclusive items are never in the gacha pool.

### 3.3 Spark Exchange Shop (Direct Buy -- Zero RNG)
| Tier | Spark Price | Direct Shard Price | Notes |
|---|---|---|---|
| **B-Rank** (Cosmetic / BGM) | `30 Sparks` | `120 Shards` | Buy with either currency |
| **A-Rank** (Character / BGM / Cosmetic) | `75 Sparks` | `320 Shards` | Buy with either currency |
| **S-Rank** (Character) | `150 Sparks` | *(Spark or Gacha only)* | True "sparking your oshi" |

### 3.4 Playable Characters (8 Total)
Shared base chibi geometry (`36 x 46 px`, `2 px` `#24222E` outline):
- **Head**: `24 px` dia circle (`#FFF1E6` skin) centered at `(0, -28)` from feet.
- **Eyes**: Two `4 x 5 px` dark ovals (`#1E1B2E`) with `1.5 px` white specular dot, shifted `+/- 2 px` in movement direction.
- **Body**: `20 x 16 px` rounded-look trapezoid/rect from `y = -18` to `y = -2`, two tiny `5 x 4 px` feet at bottom.
- **Squash & Stretch**: On bounce, set `scale = (1.22, 0.78)` lerping back to `(1.0, 1.0)` over `0.10 s`. While `vy < -500`, gently stretch to `(0.90, 1.12)`.

| # | Name | Tier & Source | Archetype Nod | Procedural Look Recipe | Gameplay Perk |
|---|---|---|---|---|---|
| 1 | **Mochi-tan** | Starter (Free) | Indie PNGtuber cat-hoodie | Pastel pink bob hair (`#F9A8D4` arc + side bangs); white cat-ear hoodie (`#FFFFFF` body/ears, `#F472B6` inner ear triangles); mint scarf (`#6EE7B7`); tiny charcoal clip mic dot on chest. | **Comfy Vibes**: `+5%` bonus Shards from run height. |
| 2 | **Racco** | A-Rank (Gacha/Shop) | Galactic trashcan trailblazer (HSR) | Spiky silver-grey hair (`#CBD5E1`, 4 jagged top triangles) + 1 gold lock (`#FACC15`); dark charcoal coat (`#334155`) with gold trim line; grey-striped raccoon tail (`#94A3B8` + `#1E293B` stripes) sticking out back. | **Trashcan Diver**: Shard crystal pickups give `+4` Shards instead of `+3`. |
| 3 | **Pebbo** | A-Rank (Gacha/Shop) | Crystal rock gremlin VTuber | Lavender hair (`#DDD6FE`) with 2 round side buns; 3 tiny floating purple crystal diamonds (`#9333EA`) hovering `6 px` above head; dark violet capelet (`#4C1D95`); smug `>_<` eyes when rising. | **Pebble Tax**: Defeating enemies awards `+50%` extra Shards (rounded up). |
| 4 | **Sensei-Chan** | A-Rank (Gacha/Shop) | Halo academy student (Blue Archive) | Straight sky-blue hair (`#7DD3FC`) with neat flat bangs; crisp white-and-navy sailor outfit (`#FFFFFF` top, `#1E3A8A` skirt, `#EF4444` red tie triangle); glowing cyan double-ring **Halo** (`#22D3EE`, `22 x 6 px` ellipse) floating `7 px` above head. | **Blue Envelope Dodge**: Starts every run with a free **Whale Shield**. |
| 5 | **Twin-Wan** | S-Rank (Gacha/Spark) | Chaotic twin-hound VTuber | Split-color hair: left half pink (`#F472B6`), right half ice-blue (`#60A5FA`); two floppy hound-ear polygons (left pink, right blue); white jacket with gold collar bell (`#FACC15`); fluffy wagging tail. | **Double Bark**: Hop-Boo Springs & Ziplines launch `+12%` higher; Pellet cooldown `-25%` (`0.21 s`). |
| 6 | **Gnomie-Roo** | S-Rank (Gacha/Spark) | Shark-maid hollow agent (ZZZ) | Jet-black hair (`#1E1B2E`) with crimson tips (`#E11D48`); white frilly maid headband (3 small `#FFFFFF` circles across crown); black-and-white apron dress; chunky dark-navy shark tail (`#1E293B` + `#E11D48` fin stripe) behind. | **Flash Freeze Dash**: `+12%` max horizontal speed (`425 px/s`) and `+15%` air acceleration. |
| 7 | **Gold-Sprint** | S-Rank (Gacha/Spark) | Chaotic turf horse-girl (Umamusume) | Flowing silver-white hair (`#F1F5F9`); 2 tall pointed white horse ears (`#E2E8F0` outer, `#FCA5A5` inner); bright red racing ribbon (`#DC2626`) tied on right ear; crimson-and-gold jockey jacket (`#B91C1C` + `#FACC15` sash). | **Final Spurt**: **Final Spurt Shoes** & **Echo Halo** power-ups last `+25%` longer (`3.25 s` / `2.0 s`). |
| 8 | **Shore-Echo** | S-Rank (Gacha/Spark) | Ethereal wave-resonator (WuWa) | Long icy-teal hair (`#99F6E4`) trailing behind; 2 small golden-teal butterfly wing pins (`#FACC15` + `#2DD4BF`); white-and-teal dress (`#ECFEFF` + `#14B8A6`) with glowing cyan diamond mark on chest. | **Echo Resonance**: Normal jump `+6%` higher (`vy = -752 px/s`, ~`161 px` apex) and Ghost Ping pads survive `2` bounces. |

### 3.5 Unlockable Cosmetics (14 Unlockable + 3 Defaults)
Player equips 1 **Hat/Accessory** + 1 **Jump Trail** + 1 **Platform Skin** simultaneously in Wardrobe.

#### Hats / Accessories (6 Unlockable + Default `None`)
Anchor point: top of character head `(0, -40)` (or back `(-12, -16)` for Copium Tank).
1. **Cardboard Crown** *(B-Rank -- Gacha/Shop)*: `20 x 11 px` 3-point zigzag polygon in kraft brown (`#D97706`) with a tiny pale tape strip (`#FEF3C7`).
2. **Stream Headphones** *(B-Rank -- Gacha/Shop)*: `28 px` arched neon-pink band (`#EC4899`) with two `6 x 10 px` cyan earcups (`#22D3EE`) on head sides.
3. **Copium Tank** *(B-Rank -- Gacha/Shop)*: `9 x 16 px` emerald canister (`#10B981`) strapped to back with white middle stripe and periodic tiny pale-green puff circles.
4. **Red Superchat Badge** *(A-Rank -- Gacha/Shop)*: Small `22 x 12 px` crimson pill (`#E11D48`) with white `$50` label orbiting gently `18 px` to the right of head.
5. **Trashcan Lid Hat** *(Achievement: Zero Cycle)*: Tilted `24 x 6 px` silver disc (`#94A3B8`) with a small arch handle (`#475569`) on top.
6. **Golden Whale Crown** *(Achievement: 5000m Whale Ascent)*: Gleaming `22 x 12 px` gold crown (`#FACC15`) with crimson center diamond (`#EF4444`) and twinkling sparkle dot every `0.6 s`.

#### Jump Trails (4 Unlockable + Default `Ink Dust`)
Spawns 1 particle every `0.045 s` while `vy < -150`, fading out over `0.40 s`.
- *(Default)* **Ink Dust**: `4 px` soft graphite circles (`#94A3B8`, alpha `0.6`).
1. **Sakura Petals** *(B-Rank -- Gacha/Shop)*: `6 x 4 px` pastel pink rotated diamonds (`#F9A8D4`) drifting sideways with gentle sine sway.
2. **Blue Envelope Tears** *(B-Rank -- Gacha/Shop)*: `9 x 6 px` white rectangles with `#38BDF8` top flap triangle fluttering downward.
3. **Gacha Gold Sparks** *(A-Rank -- Gacha/Shop)*: `8 px` 4-point star polygons alternating `#FACC15` and `#FEF08A` with spin.
4. **RGB Gamer Trail** *(A-Rank -- Gacha/Shop)*: `6 x 6 px` crisp squares cycling `#EF4444 -> #F59E0B -> #22C55E -> #38BDF8 -> #A855F7`.

#### Platform Skins (4 Unlockable + Default `Sketchbook Mint`)
Re-skins Sketch Pad / Conveyor Slider / Ghost Ping / Copium Glass colors & trim while keeping shapes and silhouettes 100% distinct.
- *(Default)* **Sketchbook Mint**: `#6EE7B7` / `#38BDF8` / `#C084FC` / `#F59E0B`.
1. **Endfield Industrial** *(B-Rank -- Gacha/Shop)*: Steel grey `#64748B` normal with `#FACC15` corner brackets; dark steel `#334155` moving with `#38BDF8` LED bar; holographic `#818CF8` ghost; rusted `#B45309` breakable.
2. **Idol Stage Pastel** *(B-Rank -- Gacha/Shop)*: Strawberry `#FBCFE8` normal with gold center star; sky `#BAE6FD` moving; buttercream `#FDE68A` ghost; cocoa `#D6B4A1` breakable.
3. **Hollow CRT Neon** *(A-Rank -- Gacha/Shop)*: Charcoal `#1E293B` bodies with thick glowing borders: `#A3E635` lime normal, `#22D3EE` cyan moving, `#EC4899` hot-pink ghost, `#FB923C` orange cracked breakable.
4. **Blue Envelope Stack** *(Achievement: Gacha Addict -- 30 Pulls)*: Crisp `#FFFFFF` envelopes with `#38BDF8` flap lines (normal), `#0284C7` moving, `#A855F7` purple A-rank flap (ghost), torn `#CBD5E1` breakable, plus tiny wax-seal center dot.

### 3.6 Milestones (Achievements)
Tracked cumulatively in `save.json`. Unlocking triggers a celebratory toast banner + immediate reward.

| Name | Condition | Reward |
|---|---|---|
| **Debut Stream** | Reach `250m` in a single run | `+100 Shards` |
| **Partner Verified** | Reach `1,000m` in a single run | `+200 Shards` |
| **Front Page Trending** | Reach `2,500m` in a single run | `+350 Shards` + BGM **Pulling At 3AM** |
| **5000m Whale Ascent** | Reach `5,000m` in a single run | `+600 Shards` + Hat **Golden Whale Crown** |
| **First Blood** | Defeat `10` enemies total | `+120 Shards` |
| **Bouncy Castle** | Bounce on `25` Hop-Boo Springs total | `+150 Shards` |
| **Zero Cycle** | Reach `1,000m` in a run without firing a single Pellet | `+250 Shards` + Hat **Trashcan Lid Hat** |
| **Gacha Addict** | Perform `30` total pulls on the Banner | `+200 Shards` + Platform Skin **Blue Envelope Stack** |

---

## 4. Original Chiptune BGMs (7 Tracks)

All tracks are **100% original compositions** synthesized in code via a 3-channel chiptune engine and **pre-rendered into looping `sf::SoundBuffer`s** at `44100 Hz` mono (each 4-bar loop is ~6-9 seconds, ~550-800 KB, glitch-free across desktop and Android):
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

### Track 2: `50/50 Heartbreak` *(B-Rank -- Gacha/Shop)*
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

### Track 3: `Schale Coffee Break` *(B-Rank -- Gacha/Shop)*
- **Mood / Parody Nod**: Breezy sunny lobby future-chiptune (Blue Archive nod).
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

### Track 4: `Hollow Cassette` *(A-Rank -- Gacha/Shop)*
- **Mood / Parody Nod**: Funky urban CRT groove (Zenless Zone Zero nod).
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

### Track 5: `Turf Final Spurt` *(A-Rank -- Gacha/Shop)*
- **Mood / Parody Nod**: High-energy gallop race fanfare (Umamusume nod).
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

### Track 6: `Endfield Conveyor` *(A-Rank -- Gacha/Shop)*
- **Mood / Parody Nod**: Punchy industrial synth-arpeggio (Arknights: Endfield nod).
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

---

## 5. Screens, UX Flows & Text Layouts

All screens share the `480 x 800` vertical canvas.

### 5.1 Screen Flow Map
```
TITLE SCREEN --(Tap / Any Key)--> MAIN MENU
                              |-- PLAY ----------> GAMEPLAY <--> PAUSE
                              |                      |--(Fall/Hit)--> GAME OVER --(Run It Back)--> GAMEPLAY
                              |                                                 --(Pull Gacha)--> GACHA & SHOP
                              |-- CHARACTERS ----> CHARACTER SELECT
                              |-- GACHA & SHOP --> BANNER TAB <-> SPARK SHOP TAB
                              |                      `--(Pull)--> PULL ANIMATION OVERLAY
                              |-- WARDROBE ------> COSMETICS (Hats / Trails / Platforms)
                              |-- JUKEBOX -------> BGM SELECTOR & PREVIEW
                              |-- MILESTONES ----> ACHIEVEMENTS LIST
                              |-- SETTINGS ------> VOLUME / CONTROLS / TOGGLES / RESET SAVE
                              `-- QUIT
```

### 5.2 Layout Sketches (480 x 800)
Every interactive button, tab, row, and arrow control uses a logical tap target of **at least `48 x 48 px`** (see Section 13 for exact touch rules).

#### Main Menu
```
+------------------------------------------+
|  SHARDS: 480              SPARKS: 35     |  (Top bar, 36px)
|                                          |
|           OSHI HOP: 50/50                |  (Bold 34px + 2px shadow)
|      A Pity-Fueled Vertical Ascent       |  (13px muted slate)
|                                          |
|             [ Bouncing Chibi ]           |  (Live preview of equipped
|              ================            |   character + hat + pad!)
|                                          |
|     > [         PLAY         ] <         |  (Primary mint CTA, 360x58)
|                                          |
|  [ CHARACTERS 3/8 ]  [ GACHA & SHOP [!] ]|  (2x3 grid, each 212x56,
|  [    WARDROBE    ]  [     JUKEBOX     ] |   12px col gap, 10px row gap)
|  [   MILESTONES   ]  [    SETTINGS     ] |
|                                          |
|             [     QUIT     ]             |  (212x48)
|                                          |
|  BEST: 1,420m      [TAP OR ARROWS+ENTER] |  (Footer hint, y=768)
+------------------------------------------+
```

#### Gameplay HUD
```
+------------------------------------------+
| 1,240m    * LIVE 2,120   <>+42 [S]  [||] |  (58px translucent bar; [||]=52x48 Pause)
| BEST 2,100m                              |
+------------------------------------------+
|              888888  <---                |  (Niconico Danmaku Chat band: y=68..398,
|     <---  wait theyre cooking?!          |   scrolls R->L in 11 non-overlapping lanes,
|                     kusa  <---           |   rendered BELOW platforms/player/enemies)
|                (Playfield)               |
|                                   ( * )  |  (Touch HUD: 64x64 SHOOT @ y=668..732)
|  [ < ]                            [ > ]  |  (Faint 3s start hint in ZONES mode)
+------------------------------------------+  (Bottom 24px kept clear for gesture bar)
```

#### Game Over Overlay
```
+------------------------------------------+
|      +----------------------------+      |
|      |       STREAM ENDED!        |      |  (Or gold "NEW PERSONAL BEST!")
|      |                            |      |
|      |          1,240 m           |      |  (36px bold)
|      |      Peak Viewers: 2,120   |      |
|      |                            |      |
|      |  Height Shards:      +103  |      |
|      |  Pickups & Pops:      +42  |      |
|      |  ------------------------  |      |
|      |  TOTAL EARNED:       +145  |      |  (Pink-gold highlight)
|      |                            |      |
|      |  "One day, after dinner,   |      |  (Wrapped 13px muted
|      |   my jump arc missed."     |      |   meme quip)
|      |                            |      |
|      |   > [ RUN IT BACK (R) ]    |      |
|      |     [ PULL GACHA (480) ]   |      |  (Gold border if >= 50 Shards)
|      |     [    MAIN MENU     ]   |      |
|      +----------------------------+      |
+------------------------------------------+
```

#### Gacha & Spark Shop Screen
```
+------------------------------------------+
| [< BACK]   SHARDS: 520   SPARKS: 35      |  ([< BACK] = 98x48 tap target)
| [ STANDARD BANNER ]  |  [ SPARK SHOP ]   |  (Two 226x48 tabs; Q/E or tap)
+------------------------------------------+
|  +------------------------------------+  |
|  |       STANDARD OSHI BANNER         |  |
|  |                                    |  |
|  |  [<]  [ 2x Target S-Rank Chibi ][>]|  |  ([<]/[>] = 52x52; switches Target)
|  |       TARGET: TWIN-WAN [S]         |  |
|  |   "Double Bark: +12% Spring Boost" |  |
|  |                                    |  |
|  |  S-PITY: 14/25  |  NEXT S: 50/50   |  |  (Gold "GUARANTEED!" if active)
|  |  A-PITY:  4/10                     |  |
|  +------------------------------------+  |
|                                          |
|  [ 1x PULL: 50 ]     [ 10x PULL: 450 ]   |  (Two 212x58 buttons; gold trim)
|                                          |
|  Rates: S 4% (Soft@15, Hard@25) | A 22%  |
+------------------------------------------+
```

#### Character Select / Wardrobe / Jukebox / Settings
All sub-screens place a consistent **`[< BACK]`** button (`98 x 48 px`) at top-left `(10, 8)`.
- **Character Select**: Top `240 px` live preview stage (`2x` bouncing chibi + name + rarity pill + perk text) over bottom `2 x 4` grid of `104 x 104 px` tap cards (locked cards show dark `#334155` silhouette + `?`). Tapping an unlocked card immediately equips & previews it.
- **Wardrobe**: Top `220 px` live preview stage (`2x` chibi jumping on sample platform wearing highlighted Hat + Trail + Platform Skin). Middle tab row `[ HATS ] [ TRAILS ] [ PLATFORMS ]` (`148 x 48 px` each, `Q/E` or tap). Bottom drag-scrollable list of `444 x 56 px` rows (`[EQUIPPED]`, `[OWNED]`, or `[LOCKED - GACHA / MILESTONE]`).
- **Jukebox**: Top `176 px` retro cassette deck card with 12 vertical equalizer bars animating to current track BPM + track title, mood tag, and `[ SHUFFLE: ON/OFF ]` pill (`156 x 48 px`). Bottom drag-scrollable list of 7 tracks (`444 x 56 px` rows; tap row to preview, tap right-side `[ USE ]` `92 x 48 px` pill to set active Gameplay BGM; keyboard `[SPACE]`/`[ENTER]`/`[S]` unchanged).
- **Settings**: 3 volume controls (`MASTER`, `BGM`, `SFX`, `0%..100%` in `10%` steps), each with `[ - ]` (`48 x 48 px`), tappable/draggable bar (`220 x 48 px`), and `[ + ]` (`48 x 48 px`); full-width `444 x 52 px` toggle rows for `CHAT COMMENTS: ON/OFF`, `TOUCH STEERING: ZONES / DRAG / TILT`, `TILT SENSITIVITY` (shown when `TILT` selected), and `TOUCH HUD: AUTO / ON / OFF`; `RESET SAVE DATA` (`260 x 50 px`) opens 2-step confirmation modal `WIPE ALL PROGRESS? [CANCEL] / [WIPE SAVE]` (`140 x 52 px` each).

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
| Shard Accent (Pink-Gold) | `#F472B6` | Currency highlights, badges |
| Rarity B-Rank (3-Star) | `#38BDF8` | Cyan border & meteor |
| Rarity A-Rank (4-Star) | `#A855F7` | Purple border & meteor |
| Rarity S-Rank (5-Star) | `#FACC15` | Gold border, meteor & flash |
| Danger / Live Dot | `#F43F5E` | Live indicator, Lag Spike, errors |

*Readability rule*: When background transitions to dark Night/Cosmic above `3000 m`, HUD top bar stays light translucent `#FAF7F0` (88% alpha) so HUD text remains high-contrast, and character/platform bright fills keep instant figure-ground contrast against `#1A1D2E`.

### 6.2 Typography
- **Font**: Embedded TTF **`LiberationSans-Bold.ttf`** (headers/buttons/numbers) and **`LiberationSans-Regular.ttf`** (body/quips) bundled directly in the binary/APK -- zero external system font dependency across Desktop and Android.
- **Sizes**:
  - Logo / Game Over Distance: `34 px` Bold
  - Screen Headers / HUD Distance: `22 px` Bold
  - Menu Buttons / Item Names: `16 px` Bold
  - Danmaku Chat Comments: `15 px` / `17 px` / `20 px` Bold with `1.8 px` dark outline (see §7.3)
  - Body / Perks / Quips: `13 px` Regular
  - Badges / Pity Counters / Key Hints: `11 px` Bold

### 6.3 Particles & Juice
- **Cap**: `180` active simple shapes (squares, diamonds, circles).
- **Danmaku Chat Overlay**: Up to `14` simultaneous right-to-left Niconico-style comments scrolling in `y = 68..398` behind gameplay entities (full spec & pools in §7.3).
- **Jump Dust**: 5 tiny `4 px` particles burst horizontally from feet on every bounce.
- **Screen Shake**:
  - Hop-Boo Spring / Zipline: `3 px`, `0.10 s`
  - Enemy Stomp / Whale Shield Break: `4 px`, `0.14 s`
  - S-Rank Gacha Reveal: `6 px`, `0.22 s`
- **Floating Score/Combat Popups**: `12 px` Bold text drifting up `24 px` over `0.55 s` (`+3`, `+8`, `BOING!`, `SHIELD!`, `50/50 WON!`).
- **Gacha Pull Animation**:
  1. Dark indigo sky (`#0F1020`) fades in (`0.18 s`).
  2. Meteor streaks from `(40, 80)` to `(240, 380)` over `0.65 s` leaving a 20-particle colored tail matching the **highest rarity** in the pull (Cyan / Purple / Gold).
  3. Fullscreen white/rarity flash (`0.12 s`) + reveal chord SFX.
  4. Single pull displays 1 large centered card (`260 x 320 px`); 10-pull displays a `2 x 5` grid of `84 x 116 px` cards flipping open with `0.07 s` stagger. `Space/Enter` or tapping anywhere skips the meteor or closes results.

---

## 7. Copy (All User-Facing Strings -- Pure ASCII)

### 7.1 Title & Menu Labels
- Title: `OSHI HOP: 50/50`
- Subtitle: `A Pity-Fueled Vertical Ascent`
- Title Prompt: `TAP OR PRESS START TO GO LIVE`
- Menu Items: `PLAY`, `CHARACTERS`, `GACHA & SHOP`, `WARDROBE`, `JUKEBOX`, `MILESTONES`, `SETTINGS`, `QUIT`
- Pause Menu: `STREAM PAUSED` / `RESUME`, `RESTART`, `SETTINGS`, `MAIN MENU`
- Empty/Locked States:
  - Locked Character: `LOCKED - Pull on Banner or Spark for 150` (or `75` for A-Rank)
  - Locked Cosmetic/BGM: `LOCKED - Pull on Banner or Buy in Spark Shop` / `LOCKED - Complete Milestone`
  - Not Enough Shards: `NOT ENOUGH SHARDS! CLIMB HIGHER!`
  - All Owned in Spark Shop: `WHALE STATUS ACHIEVED! EVERYTHING OWNED.`

### 7.2 Game Over Quips (16 Randomized Lines)
1. `"Lost the 50/50 to gravity."`
2. `"Skill issue? No, clearly a flat-DEF substat roll."`
3. `"Chat is clipping that fall in 4K."`
4. `"One day, after dinner, my jump arc missed."`
5. `"9 blues and 1 broken platform."`
6. `"Mods, ban that Salt Cloud immediately."`
7. `"Scuffed stream, see you next vertical!"`
8. `"Should have built more Guts."`
9. `"Out of Waveplates and out of luck."`
10. `"Hard pity could not save that landing."`
11. `"Certified 0-cycle wipeout."`
12. `"The Pebble Tax has been collected."`
13. `"Endfield conveyor belt took my dignity."`
14. `"Nah, I'd bounce. (Did not bounce.)"`
15. `"Copium Glass never holds for long."`
16. `"Time to blame the ping and run it back."`

### 7.3 Niconico Danmaku Chat (Scrolling Stream Comments)
Replaces static chat pop-ins with Niconico-style (`danmaku`) scrolling stream comments across the upper playfield. Controlled by the existing `show_chat_toasts` boolean in `save.json` (displayed in Settings as **`CHAT COMMENTS: ON/OFF`**, default `ON`).

#### 7.3.1 Visual, Layering & Motion Spec
- **Scroll Band**: `y = 68..398` logical px (starts `10 px` below the `58 px` top HUD bar, ends at vertical mid-screen so the lower landing & thumb zones stay 100% clear).
- **Render Layer (Z-Order)**: Drawn **above** the background paper/grid/stars and **below** platforms, power-ups, enemies, pellets, particles, player chibi, and top HUD bar. This keeps comments clearly readable while guaranteeing zero gameplay occlusion.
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
  - **Regular comments (`82%`)**: `#FFFFFF` fill at **`62%` alpha** (`alpha = 158`, outline at `72%` alpha).
  - **Colored "Premium / Supa" comments (`18%`, raised to `35%` on major milestones and `50%` on New PB)**: **`74%` alpha** (`alpha = 190`, outline at `82%` alpha), chosen randomly from: Gold `#FACC15`, Cyan `#38BDF8`, Pink `#F472B6`, Lime `#A3E635`, Coral-Red `#FB7185`.

#### 7.3.2 Bursts, Ambient Trickle & Anti-Repetition
- **Recently-Used Anti-Repetition Rule**:
  - Each comment pool maintains a session FIFO ring-buffer of recently displayed indices with capacity `floor(pool.len() / 2)` (e.g., last `5` of a 10-line pool, last `13` of the 26-line ambient pool).
  - Drawing `N` comments for a burst selects `N` **distinct** lines not currently in that pool's ring-buffer, then appends them (evicting oldest entries once full). This ensures reaching `500m` or `1000m` on consecutive runs never replays the same chat lines.
- **Burst Staggering**: Each burst queues `N` comments spaced randomly `0.14..0.32 s` apart (total cascade `~1.0..1.8 s`), mimicking real viewers reacting in waves.
- **Trigger Table**:
  | Trigger | Burst Size `N` | Cooldown / Limit | Notes |
  |---|---|---|---|
  | Height `250m` | `4` | Once per run | Pool: `250m` |
  | Height `500m` | `5` | Once per run | Pool: `500m` |
  | Height `1000m` | `6` | Once per run | Pool: `1000m` (`35%` colored) |
  | Height `1500m` (Sunset) | `5` | Once per run | Pool: `1500m` |
  | Height `2500m` | `6` | Once per run | Pool: `2500m` (`35%` colored) |
  | Height `3000m` (Night) | `6` | Once per run | Pool: `3000m` (`35%` colored) |
  | Height `5000m` (Cosmic) | `8` | Once per run | Pool: `5000m` (`35%` colored) |
  | Height `7500m` | `8` | Once per run | Pool: `7500m` (`35%` colored) |
  | **New Personal Best** | `6` | Once per run (if prior best `>= 100m`) | Pool: `New PB` (`50%` Gold/colored) |
  | **Spring/Zipline Streak** | `3` | `8.0 s` cooldown (2+ hits within `4.0 s`) | Pool: `Spring Streak` |
  | **Power-Up Pickup** | `4` | `6.0 s` cooldown | Pool: `Power-Up` |
  | **Enemy Stomp / Pop** | `2` | `5.0 s` cooldown (`100%` first pop, `50%` after) | Pool: `Enemy Pop` |
  | **Near-Death Save** | `4` | `8.0 s` cooldown (pad catch at `y > cam_top + 700` OR Whale Shield absorb) | Pool: `Near-Death` |
- **Ambient Trickle**:
  - While actively climbing (`height_m >= 15`), spawns `1` comment from the **Ambient Pool** on a viewer-scaled timer:
    - `< 500m` (`< 850` viewers): every `5.5 .. 8.5 s`
    - `500m - 2000m`: every `4.0 .. 6.5 s`
    - `2000m+`: every `3.0 .. 5.2 s`
  - Whenever a milestone/event burst fires, push the ambient timer out to at least `3.0 s` after the burst ends.

#### 7.3.3 Comment Pools (Pure ASCII, All <= 28 Chars)

**Ambient Pool (26 lines)**:
`www` | `kusa` | `888888` | `W` | `lets gooo` | `hi youtube` | `oshi diff` | `comfy stream` | `first time chatter hi` | `LMAO` | `clean jump` | `no scuff today?!` | `banger bgm` | `50/50 lost again` | `saving for next banner` | `flat DEF energy` | `wan wan!` | `pebble tax paid` | `build more Guts` | `copium levels rising` | `wait this is peak` | `chat is this real` | `stream lag or skill?` | `locked in` | `blue envelope ptsd` | `0-cycle climb`

**Milestone `250m` (10 lines)**:
`250m!!` | `wait theyre cooking?!` | `warm up complete` | `8888` | `no scuff yet www` | `debut numbers!` | `smooth hops` | `actually playable` | `keep climbing!` | `kusa already 250m`

**Milestone `500m` (10 lines)**:
`500m!! 888888` | `drop a hop-boo in chat` | `halfway to 1k!` | `W streamer` | `viewers going up!` | `my oshi is cracked` | `no way 500m` | `clean bounce www` | `cooking rn` | `clip that`

**Milestone `1000m` (10 lines)**:
`1000M VERIFIED!!` | `CLIP IT CLIP IT` | `88888888` | `PARTNER STREAMER` | `1K CLUB!!` | `actual pro gamer?!` | `WWW` | `hard pity dodged` | `chat going crazy` | `massive W`

**Milestone `1500m` -- Sunset Arc (10 lines)**:
`SUNSET ARC!!` | `pretty sky www` | `1500m locked in` | `golden hour buff` | `anime opening vibes` | `stay focused!!` | `888888` | `no choke pls` | `peak cinema` | `my oshi cant miss`

**Milestone `2500m` (10 lines)**:
`2500M?! HELLO?!` | `3am gamer arc` | `front page trending!` | `hands shaking rn` | `88888888` | `zero waveplates energy` | `unreal movement` | `CLIP EVERYTHING` | `s-rank producer skill` | `WWWWWW`

**Milestone `3000m` -- Night Stream (10 lines)**:
`NIGHT STREAM VIBES` | `3000M!! INSANE` | `dont look down www` | `starry sky buff` | `late night zatsudan` | `88888888` | `who needs sleep` | `dark mode unlocked` | `built different` | `my heart cant take it`

**Milestone `5000m` -- Cosmic Whale (10 lines)**:
`5000M WHALE ASCENT!!` | `ABSOLUTE CINEMA` | `8888888888` | `GOLD METEOR ENERGY` | `HALL OF FAME RUN` | `I WAS HERE!!` | `oshi of the year` | `E6S5 MOVEMENT` | `WWWWWWWW` | `actual legend`

**Milestone `7500m` (10 lines)**:
`7500M?! NO WAY` | `WORLD RECORD PACE` | `is this even legal` | `8888888888` | `beyond hard pity` | `I WAS HERE LIVE` | `touch grass later` | `god gamer confirmed` | `clip the whole VOD` | `KUSA UNSTOPPABLE`

**Event -- New Personal Best (10 lines)**:
`NEW PB!! 888888` | `PERSONAL BEST!!` | `CLIP IT NOW!!` | `I WAS HERE` | `PB DIFF!!` | `WWWWWW` | `history made live` | `beat the record!!` | `50/50 WON IRL` | `GOATED RUN`

**Event -- Spring / Zipline Streak (9 lines)**:
`BOING BOING www` | `to the moon!!` | `hop-boo carried` | `endfield express!` | `NYOOM` | `free elevator kusa` | `W physics` | `speedrun strat?!` | `wheeeee`

**Event -- Power-Up Pickup (10 lines)**:
`FINAL SPURT!!` | `free height www` | `PAY TO WIN kusa` | `whale diff` | `NYOOOOM` | `echo buff active` | `gold luck!!` | `zoomies activated` | `skipping floors!!` | `W item`

**Event -- Enemy Stomp / Pop (9 lines)**:
`BONK` | `kusa get popped` | `banned by mods` | `clean stomp` | `flat DEF deleted` | `no salt allowed` | `nice shot!` | `skill check passed` | `rip bozo www`

**Event -- Near-Death Save / Shield Clutch (10 lines)**:
`WHOA!!` | `HEART ATTACK www` | `CLUTCH SAVE!!` | `monkaS` | `not even close kusa` | `MY HEART STOPPED` | `calculated (copium)` | `shield diff!!` | `50/50 SURVIVED` | `almost clipped!!`

### 7.4 Gacha Pull Result Lines
- **S-Rank Won 50/50**: `"50/50 WON!! GOLD METEOR CAME HOME!"`
- **S-Rank Guaranteed**: `"GUARANTEED PITY PAID OFF! WELCOME HOME!"`
- **S-Rank Lost 50/50**: `"LOST THE 50/50... NEXT S-RANK IS GUARANTEED!"`
- **A-Rank Best**: `"PURPLE GLOW! SOLID PULL!"`
- **B-Rank Only (1-Pull)**: `"Blue envelope pain. Stay strong, Sensei."`
- **Duplicate Converted**: `"Duplicate! Converted into Spark Tokens."`

---

## 8. Synthesized SFX List (18 Effects)

All SFX generated procedurally at `44100 Hz` mono into `sf::SoundBuffer`s at startup.

| ID | Trigger | Synth Recipe |
|---|---|---|
| `jump` | Normal bounce | Square 25%, pitch sweep `260 Hz -> 520 Hz`, `85 ms`, fast exponential decay. |
| `spring` | Hop-Boo Spring | Square 50%, rapid boing sweep `220 Hz -> 920 Hz` with 25 Hz vibrato, `210 ms`. |
| `zipline` | Zipline Pylon | Sawtooth + Triangle, zip sweep `350 Hz -> 1180 Hz`, `180 ms`. |
| `break_pad` | Copium Glass | Band-limited white noise burst + low triangle thud (`140 -> 60 Hz`), `110 ms`. |
| `ghost_pad` | Ghost Ping fade | Soft triangle downward shimmer `660 Hz -> 330 Hz`, `140 ms`. |
| `shoot` | Superchat Pellet | Square 12.5%, sharp laser blip `980 Hz -> 420 Hz`, `65 ms`. |
| `enemy_pop` | Enemy stomped/shot | Noise pop (`40 ms`) + happy square chirp `440 Hz -> 880 Hz` (`90 ms`). |
| `shield_break` | Whale Shield hit | Glassy descending arpeggio `C6 -> G5 -> E5 -> C5` + short noise crash, `240 ms`. |
| `powerup_start` | Spurt / Echo Halo | Ascending 4-note square fanfare `C5 E5 G5 C6` (`45 ms` each, `200 ms` total). |
| `shard_pickup` | Pity Shard | Bright dual-tone square chime `E6` (`35 ms`) -> `B6` (`75 ms`). |
| `game_over` | Run ended | Descending sad square notes `E4 -> Eb4 -> D4 -> C4` with slow slide, `520 ms`. |
| `ui_move` | Menu cursor move | Tiny crisp square tick `720 Hz`, `22 ms`, low volume (`0.4`). |
| `ui_confirm` | Menu select/equip | Clean two-step blip `520 Hz -> 780 Hz`, `70 ms`. |
| `ui_denied` | Locked/insufficient | Low square buzz `160 Hz -> 120 Hz`, `110 ms`. |
| `gacha_meteor` | Pull streak | Filtered noise whoosh + rising triangle sine `220 Hz -> 880 Hz`, `600 ms`. |
| `gacha_b` | B-Rank reveal | Single clean cyan ping `E5 + B5`, `180 ms`. |
| `gacha_a` | A-Rank reveal | Sparkling purple triad `F5 -> A5 -> C6`, `320 ms`. |
| `gacha_s` | S-Rank reveal | Triumphant gold arpeggio + sustained chord `C5 -> E5 -> G5 -> B5 -> C6 -> E6`, `650 ms`. |

---

## 9. Persistence (`save.json`)
Saved automatically on: run end, gacha pull, shop purchase, equipment change, achievement unlock, and settings change.
Data persisted:
- `shards`, `sparks`, `best_height_m`, `total_enemies_defeated`, `total_springs_hit`, `total_pulls`
- `pity_s`, `pity_a`, `guaranteed_target`, `target_s_character`
- `unlocked_characters`, `unlocked_bgms`, `unlocked_hats`, `unlocked_trails`, `unlocked_platforms`, `unlocked_achievements`
- `equipped_character`, `equipped_hat`, `equipped_trail`, `equipped_platform`, `equipped_bgm`, `bgm_shuffle`
- `master_volume`, `bgm_volume`, `sfx_volume`, `show_chat_toasts` (controls Niconico `CHAT COMMENTS: ON/OFF`), `touch_control_mode` (`"zones"` | `"drag"` | `"tilt"`), `tilt_sensitivity` (`1.0`), `touch_hud_mode` (`"auto"` | `"on"` | `"off"`)

Corrupted/missing `save.json` gracefully initializes defaults (Mochi-tan, Sketchbook Debut, defaults, `0` Shards) without crashing.

---

## 10. "Do Not" List (Feel Protectors)
1. **Do NOT use non-ASCII glyphs or emoji** in any rendered string (keep every label clean in Liberation Sans).
2. **Do NOT allow impossible platform gaps** -- never spawn a step where the vertical gap to the next non-breakable pad exceeds `138 px`.
3. **Do NOT let breakable Copium Glass replace a guaranteed-path platform** -- breakables are strictly optional decoys.
4. **Do NOT freeze or lock input during menus** -- menu transitions must be snappy (`<= 0.15 s` or instant) and gacha pull animations must always be skippable with `Space/Enter` or a tap anywhere.
5. **Do NOT reproduce melodies from real copyrighted songs** -- stick strictly to the original chiptune note tables in Section 4.
6. **Do NOT clutter the playfield** -- keep Niconico danmaku chat strictly in the `y = 68..398` upper band, rendered **below** platforms/enemies/player at translucent alpha (`62%-74%`), capped at `14` simultaneous non-overlapping comments, and toggleable via `CHAT COMMENTS` in Settings.
7. **Do NOT forget wrap-around ghost rendering** -- popping from `x = 0` to `x = 480` without a visible edge copy feels jarring.
8. **Do NOT make interactive tap/click targets smaller than `48 x 48` logical px** -- undersized buttons ruin portrait phone ergonomics.

---

## 11. Scope Boundaries (MVP vs. Stretch)
- **MVP (~3.5-5k lines Rust)**: Everything in Sections 1-10 and Section 13 (including full Android touch controls and shared desktop mouse click support).
- **Stretch (only if time & clean budget allow)**:
  - Local Top-5 Run History board on Game Over / Main Menu.
  - "Daily Free Single Pull" cooldown based on system date in `save.json`.
  - Combo bounce counter (`x2`, `x3` viewers on consecutive Springs/Stomps).

---

## 12. Resolved Architect Decisions & Open Questions
### Resolved
1. **Window Scaling**: Resizable aspect-locked letterboxed `480 x 800` SFML `View` (all rendering and pointer coordinates map cleanly into `0..480 x 0..800`).
2. **Typography**: Embedded **Liberation Sans Regular & Bold** TTFs (no OS font search paths required).
3. **BGM Audio**: Pre-rendered looping `sf::SoundBuffer`s at `44100 Hz` mono for all 7 chiptune tracks.

### Open Questions
1. **Android Accelerometer Sensor**: Confirm whether `sf::Sensor::is_available(Accelerometer)` works reliably on the target Android build/NDK setup. The design treats touch (`ZONES` / `DRAG`) as primary and hides/greys out `TILT` automatically if the sensor reports unavailable.
2. **Android Storage Path**: Confirm the writable app-internal directory for `save.json` on Android so persistence survives app restarts cleanly.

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
   - Playfield below the top HUD (`y > 58`, excluding the `SHOOT` button hitbox) is split down the middle at `x = 240`.
   - Holding a finger in `x < 240` applies full Left acceleration (`2600 px/s^2`, max `380 px/s`); holding in `x >= 240` applies full Right acceleration.
   - **Multi-touch thumb roll**: Track active steering finger IDs in press order; if both left and right halves are held simultaneously (e.g., rolling thumbs quickly), the **most recently pressed** steering finger wins! Releasing it seamlessly falls back to any other still-held steering finger.
   - **Onboarding Cue**: At the start of each run (when Touch HUD is visible), display two faint translucent pills (`[ < ]` at `x = 18..74, y = 730..770` and `[ > ]` at `x = 406..462, y = 730..770`, `#24222E` at `16%` alpha) that fade smoothly to `0%` after `3.0 s` or on first steering hold.
2. **`DRAG` (Direct Finger Follow)**:
   - Holding and dragging horizontally anywhere below the top HUD (`y > 58`, outside `SHOOT`) steers the chibi toward the finger's logical `x`:
     - Deadzone: `|finger_x - player_center_x| < 12 px` -> apply deceleration (`0` steering input).
     - Outside deadzone: steer smoothly at `clamp((finger_x - player_center_x) / 60.0, -1.0, 1.0) * max_speed` using normal horizontal acceleration (`2600 px/s^2`) so physics remain fair and non-teleporting.
3. **`TILT` (Optional Accelerometer Toggle)**:
   - Only selectable when SFML reports `Sensor::is_available(Accelerometer) == true`; otherwise displayed as `TILT (UNAVAILABLE)` and skipped.
   - Maps portrait lateral tilt (`accel_x`, clamped to `[-1, 1]`) with a `0.06 g` deadzone and full max horizontal speed at `0.32 g / tilt_sensitivity` (`tilt_sensitivity` stepped `0.6..1.6`, default `1.0`).

### 13.3 Shooting Superchat Pellets on Touch
- **Dedicated `SHOOT` Button**: Positioned in the natural right-thumb arc above the Android gesture bar: circle/rounded pill `64 x 64 px` at `x = 404..468, y = 668..732` (center `(436, 700)`).
  - Visual: `#F43F5E` fill at `72%` alpha (`95%` while pressed, scale `0.92`), `2 px` `#24222E` outline, white `14 x 18 px` Superchat diamond icon inside, tiny cooldown radial/bar dim while on `0.28 s` cooldown.
  - Multi-touch independent: pressing/holding `SHOOT` fires pellets on cooldown **without** hijacking or canceling steering fingers.
- **Playfield Quick-Tap Fire** (classic mobile Doodle Jump feel):
  - In `ZONES` mode, a **quick tap** (`duration < 160 ms`, movement `< 18 px`) in the upper playfield (`y = 60..540`) also fires a Pellet on release.
  - In `TILT` mode, tapping anywhere below the HUD (`y > 58`) fires a Pellet immediately on `TouchBegan`.
- **Touch HUD Visibility (`TOUCH HUD: AUTO / ON / OFF`)**:
  - Default `AUTO`: `SHOOT` button and 3-second zone hints are shown on Android builds OR after any touch event; hidden on Desktop when playing purely with keyboard (Pause `[||]` button stays visible in the top HUD on all platforms for mouse/touch access).

### 13.4 Gameplay HUD & Safe Thumb Zones
- **Top HUD Bar**: `58 px` tall (`y = 0..58`), translucent `#FAF7F0` (`88%` alpha), bottom `2 px` `#CBD5E1` border:
  - `x = 12..155`: Distance `1,240m` (`22 px` Bold) + `BEST 2,100m` (`11 px` Bold).
  - `x = 160..300`: Red dot + `LIVE 2,120` (`12 px` Bold).
  - `x = 305..416`: Pink Shard prism + `+42` (`14 px` Bold) + `[S]` gold Shield icon when active.
  - `x = 424..476, y = 5..53`: **`[ || ]` Pause Button** (`52 x 48 px` tap target, `#FFFFFF` fill, `2 px` `#24222E` border, two vertical `#24222E` bars).
- **Bottom Safe Margin**: Keep `y = 776..800` (`24 px`) free of interactive controls so Android bottom swipe-up gesture navigation never clashes with taps.

### 13.5 Menu Tap Navigation Rules (All Screens)
- **Minimum Target Size**: Every tappable button, tab, arrow, slider step, and list row is **`>= 48 x 48` logical px**, with at least `8 px` spacing between adjacent destructive/currency buttons.
- **Press Feedback**: Tapped controls briefly shift fill lightness / offset `+2 px` vertically while finger is held, and trigger on release (`TouchEnded` inside the control's bounds) unless noted as immediate (like `SHOOT` or steering).
- **Vertical Drag-to-Scroll**: Scrollable lists (Spark Shop, Wardrobe, Jukebox, Milestones) scroll smoothly when dragging vertically (`> 12 px` drag threshold cancels the row tap so scrolling never accidentally buys or equips an item!). Desktop mouse wheel also scrolls these lists.
- **Universal Back Button**: Every sub-screen places **`[< BACK]`** (`98 x 48 px`) at top-left `x = 10..108, y = 8..56`.
- **Screen-by-Screen Tap Behavior**:
  - **Title Screen**: Tap anywhere to go live -> Main Menu.
  - **Main Menu**: Single tap on `PLAY` (`360 x 58`), any of the `2 x 3` grid tiles (`212 x 56`), or `QUIT` (`212 x 48`) opens that screen directly.
  - **Character Select**: Tap any `104 x 104` portrait card. Unlocked = immediately equips & previews with `ui_confirm` chime; Locked = previews silhouette + perk, plays `ui_denied`, shows lock source.
  - **Gacha Banner**: Tap `[STANDARD BANNER]` / `[SPARK SHOP]` tabs (`226 x 48`); tap `[<]` / `[>]` (`52 x 52`) to cycle Target S-Rank Oshi; tap `1x PULL: 50` or `10x PULL: 450` (`212 x 58`).
  - **Gacha Pull Animation Overlay**: Tap **anywhere** during meteor streak to skip directly to the flash/reveal; once cards finish flipping, tap **anywhere** (or the bottom `CONTINUE` `220 x 50` button) to close.
  - **Spark Shop**: Drag to scroll `444 x 60` rows. Unowned rows display explicit right-side currency pills (`[ 30 SPK ]` and, for B/A-Rank, `[ 120 SHD ]` / `[ 320 SHD ]`, each `84 x 48 px`) so tapping directly buys with that currency -- zero extra confirmation popup needed (insufficient funds flashes red + plays `ui_denied`).
  - **Wardrobe**: Tap `[HATS]` / `[TRAILS]` / `[PLATFORMS]` tabs (`148 x 48`). Tap any unlocked `444 x 56` row to equip immediately; tap a locked row to preview it live on the top chibi without equipping.
  - **Jukebox**: Tap `[SHUFFLE: ON/OFF]` (`156 x 48`) on the cassette deck; tap the left body of any unlocked `444 x 56` track row to preview live, and tap its right-side `[ USE ]` pill (`92 x 48`) to set it as active Gameplay BGM.
  - **Milestones**: Drag-scrollable `444 x 72` progress cards (read-only).
  - **Settings**: Tap `[ - ]` / `[ + ]` (`48 x 48`) or tap/drag directly along the `220 x 48` volume bars; tap any `444 x 52` toggle row to cycle its value; tap `RESET SAVE DATA` (`260 x 50`) -> confirm modal (`[CANCEL]` / `[WIPE SAVE]`, `140 x 52` each).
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

## 14. MIDI Tracks (Bundled + Custom) -- Taste/UX Only

Principle: the 7 built-in BGMs stay the heart of the game; MIDI tracks are a quiet bonus shelf. Custom MIDI is never advertised in menus except in the Jukebox. The game ships no songs; credit always goes to the arranger/composer the file or sidecar names.

### 14.1 Credit Text (all sources)
- Built-in 7 BGMs: credit line is `OSHI HOP Studio` (shown identically on deck card, toast and rows below; no special-casing needed).
- Credit resolution order: manifest/sidecar `credit` -> MIDI file's first text/copyright meta event (trimmed to 40 chars) -> `Unknown arranger`.
- Title resolution order: manifest/sidecar `title` -> MIDI track-name meta event (if non-empty and not "Track 1"/"Untitled") -> filename without `.mid`, with `_` and `-` replaced by spaces, each word capitalized, trimmed to 28 chars with trailing `...` if longer. Example: `my_cool-song_v2.mid` -> `My Cool Song V2`.
- Credit display format everywhere: `by <credit>` (e.g. `by Unknown arranger`). Truncate with `...` to fit; never wrap.
- Sidecar proposal (custom tracks): same-name `.json`, e.g. `my_song.json` with `{"title": "...", "credit": "..."}`; extra keys ignored, bad JSON ignored silently (fallbacks apply).

### 14.2 Jukebox
- **Ordering**: built-in 7 (existing order) -> BUNDLED tracks (alphabetical by title) -> CUSTOM tracks (alphabetical by title). Locked bundled tracks sort among bundled, shown as locked rows.
- **Source tag**: a small pill at the row's left of the sub-line: built-in = no pill; bundled = `BUNDLED` (`#64748B` text on `#E2E8F0`, 10 px Bold); custom = `CUSTOM` (`#0F766E` text on `#CCFBF1`, 10 px Bold). Bundled B/A/S tracks also show the normal rarity border/pip like built-ins.
- **Row sub-line** (11 px Regular, `#64748B`): built-in = existing mood text; bundled/custom = `[TAG] by <credit>  |  <bpm> BPM`. Locked bundled: `LOCKED - GACHA` or `LOCKED - <achievement name>` (same style as other locked rows), credit hidden as `by ???` until unlocked.
- **Section dividers**: thin non-tappable `24 px` header rows `-- BUNDLED --` and `-- YOUR MIDI FILES --` (10 px Bold, `#64748B`, centered) only when that group has at least one track.
- **Deck card**: title (existing), then second line mood for built-ins or `by <credit>` for MIDI tracks (same slot, 12 px). Equalizer bars use the track's bpm after `bpm_scale`.
- Custom tracks are always unlocked, never cost anything, never appear in Spark Shop or gacha, and can be set with `[ USE ]` like any other. Shuffle includes them (only unlocked tracks).

### 14.3 In-Run "Now Playing" Toast
- Shown only for MIDI tracks (bundled or custom), not built-ins. On run start, a pill under the HUD at `y = 66`, centered, `300 x 30`, `#FFFFFF` at 90% alpha, `2 px` `#24222E` border, text 12 px Bold: `NOW PLAYING: <title> - <credit>` (truncate with `...`). Slides in from above `0.2 s`, holds `2.5 s`, fades out `0.3 s`. Never blocks input. Not repeated on loop; shown again only if shuffle switches track.

### 14.4 Gacha / Pity
- Bundled tracks with unlock `gacha` join the pool exactly like built-in BGMs of the same tier: uniform within the tier, counted in pool totals, covered by pity and duplicate Spark payouts. Rates text on the banner is unchanged; no special banner for MIDI.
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
- Do NOT put any song titles, example artists or copyrighted names in copy, manifests or the empty state.
- Do NOT add MIDI entries to the Main Menu, Gacha banner art or Title; the Jukebox is the only home.
- Do NOT hide credits for MIDI tracks; if unknown, show `by Unknown arranger`.
- Do NOT block gameplay start on MIDI loading beyond the existing loading screen.

### 14.8 Questions for Engineering
1. Can the Jukebox support a rescan on entry (cheap re-render of only new/changed files), so `Restart the game after adding files.` can become automatic? If not, keep the restart line.
2. Are the limits (1 MB file, 5 min, 64 custom files) acceptable for memory, given rendered mono 44.1 kHz buffers (~5 min = ~26 MB each)? Adjust the numbers in 14.6 as needed; tell design the final values.
3. Can the MIDI text/copyright/track-name meta events be read cheaply for the fallbacks in 14.1?
4. Is a section-divider row type easy in the Jukebox list, or should the source pill alone carry the grouping?
