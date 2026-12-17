# OSHI HOP: 50/50 -- Unlockable Backgrounds (design spec, task D2)

Companion to `.agent/DESIGN.md`. Backgrounds are a new cosmetic kind (`ItemKind::Background`),
equipped one at a time, drawn in the same layer slot as today's sketchbook (`src/render/background.rs`):
above nothing, below danmaku chat, platforms, enemies, pickups, player and HUD.

**Direction (chosen):** *Places in the streamer's world, drawn in the sketchbook's ink.* Each background is
a parody location (bedroom stream, shrine stairs, city-pop skyline, manga page, dome concert, gacha server
farm), but drawn with flat fills and soft tinted outlines so it stays part of the same hand-drawn notebook.
Rejected: "paper variants only" (too samey for a gacha reward) and "full painted scenes" (too busy behind
gameplay, too costly on Android).

---

## 1. Global rules (apply to every background)

### 1.1 Height bands
Every background reuses the existing climb bands and the same 100 m lerp as `sky_at` (`step(from) =
clamp((height_m - from) / 100, 0, 1)`): **band 0** at 0 m, **band 1** from 1500 m, **band 2** from 3000 m,
**band 3** from 5000 m. Each background defines 4 stops of `(base, pattern, accent)`; colors lerp between
stops exactly like `sky_at`. Details listed "band N+" fade in with that band's step weight. This keeps the
danmaku milestone lines (`SUNSET ARC!!`, `NIGHT STREAM VIBES`, ...) fitting on every background.

### 1.2 Parallax convention
Same as the existing star code: `screen_y = (seed_y - camera_y * f).rem_euclid(span) - pad`, where `f` is
the parallax factor (`1.0` moves with platforms, `0.0` is screen-fixed). `span = tile height + 2 * pad`.

### 1.3 Readability contract (hard rules, QA checks these)
1. **Two luminance regimes only.** The base fill behind the playfield (y 58..800) must have relative
   luminance **>= 0.70** (light regime, like paper) or **<= 0.03** (dark regime, like Night). Mid-luminance
   bases are banned: they swallow the `#24222E` ink outlines, the steel `endfield_industrial` pad (`#64748B`),
   and the Cloud (`#64748B`). Band transitions may pass through mid-luminance during the 100 m lerp only.
2. **Low-contrast far layers.** Pattern/silhouette shapes differ from the base by at most **0.12**
   luminance (light regime) or **0.03** (dark regime). Large shapes (> 2% of screen) have HSL saturation
   **<= 35%**.
3. **Ink is for gameplay.** No background shape uses `#24222E` at more than 0.25 alpha. Background outlines
   are 1.5 px in the band's `pattern` color darkened 15% (light regime) or lightened 15% (dark regime).
4. **No platform mimicry.** No opaque horizontal bars 40..100 px wide and 6..18 px tall anywhere in
   x 40..440. Horizontal background lines are <= 3 px thick and <= 0.35 alpha.
5. **Reserved hues.** No background detail in red/coral (hue 340..20 deg, saturation > 50%): that is
   Last Spurt boot `#EF4444` and the LIVE dot. No filled discs/orbs or 4-point stars
   > 6 px in pickup colors (`#FACC15`, `#F472B6`, `#22D3EE`) at > 0.5 alpha. No grey 3-circle puffs (Cloud). No blue teardrops (Slime).
6. **Glass decoy safety.** The decoy is a pale icy pad (skin normal lerped 45% toward `#7DD3FC`, 0.72 alpha,
   ink outline, white sheen streaks). Therefore: no background base or large shape in pale cyan/ice
   (hue 180..215 deg with luminance > 0.5), and light-regime bases are warm or neutral (hue 15..60 deg, or
   saturation < 12%), never cool blue.
7. **Chat band (y 68..398).** No animated detail larger than 8 px or above 0.45 alpha inside it, and nothing
   in the band moves horizontally faster than 6 px/s (the chat owns horizontal motion). Large bright shapes
   (sun, moon) sit below y 410.
8. **Neon guard.** Small glowing dots (LEDs, penlights) stay <= 2.5 px wide so they never read as the
   `hollow_crt_neon` glowing pad edges.

### 1.4 Performance budget (Android)
- **C = cached** static layer: built once per background (and per band if needed) and drawn as a few
  textured quads, recolored by a per-frame tint if possible. See open question 1.
- **D = dynamic**: built every frame into the existing reused `Mesh`. Budget **<= 160 primitives** per
  frame (rect, disc, tri, short stroke each count 1), of which animated details **<= 48**. Today's
  sketchbook is ~100. No `Vec` allocation per frame beyond the shared mesh; positions come from
  `hash(i)` like the existing stars.

### 1.5 Platform skins checked (all 5)
| Skin id | Normal / Moving / Ghost / Breakable | Edge | Light regime | Dark regime |
|---|---|---|---|---|
| `sketchbook_mint` | `#6EE7B7` / `#38BDF8` / `#C084FC` / `#F59E0B` | ink | ok (ink outline) | ok (bright fills) |
| `endfield_industrial` | `#64748B` / `#334155` / `#818CF8` / `#B45309` | ink, `#FACC15` brackets, `#38BDF8` LED | ok | **watch**: moving `#334155` (lum .05) vs base <= .03, carried by the LED bar; same as Night today |
| `idol_stage_pastel` | `#FBCFE8` / `#BAE6FD` / `#FDE68A` / `#D6B4A1` | ink | **watch**: pastel lum ~.7-.8 near base, carried by ink outline (as on paper today) | ok |
| `hollow_crt_neon` | `#1E293B` bodies | neon `#A3E635` / `#22D3EE` / `#EC4899` / `#FB923C` + glow | ok (dark body pops) | **watch**: body vanishes, neon edge carries it; rule 8 protects it |
| `blue_envelope_stack` | `#FFFFFF` / `#0284C7` / `#A855F7` / `#CBD5E1` | ink | **watch**: white pad on cream, carried by ink outline (as on paper today) | ok |

Every "watch" cell already exists on the shipped Sketchbook (paper or Night band), so a background that
obeys 1.3 is no worse than today. If QA finds a failure, see open question 4 (rim light).

---

## 2. Catalogue

| # | id | Display name | Mood (also the gacha flavor line) | Regime by band (0/1/2/3) | Unlock |
|---|---|---|---|---|---|
| 0 | `sketchbook_page` | Sketchbook Page | `Where every debut starts: graph paper and big dreams.` | L / L / D / D | Default (free) |
| 1 | `shrine_stairs` | Thousand-Step Shrine | `Every step up is a prayer for a rate-up.` | L / L / D / D | Gacha (Merch Banner) |
| 2 | `city_pop_rooftop` | City Pop Rooftop | `Lo-fi skyline, synths on, homework off.` | L / L / D / D | Gacha (Merch Banner) |
| 3 | `manga_final_chapter` | Final Chapter Panel | `Drawn in screentone and pure dramatic tension.` | L / L / D / D | Gacha (Merch Banner) |
| 4 | `dome_tour_finale` | Dome Tour Finale | `Ten thousand penlights, one oshi, zero chill.` | D / D / D / D | Gacha (Merch Banner) |
| 5 | `streamer_bedroom` | Just Chatting Corner | `A comfy room stream that becomes a 4 AM endurance stream.` | L / L / D / D | Milestone **Partner Verified** (2,000 live viewers) |
| 6 | `server_farm` | Rate-Up Server Farm | `Where your pulls are decided. The fans hum in 50/50 time.` | D / D / D / D | Milestone **Gacha Addict** (50 total pulls) |
| 7 | `hall_of_legends` | Hall of Legends | `You cleared everything. The sky threw you a coronation.` | L / L / D / D | Milestone **Certified Legend** (every other milestone) |

Gacha: backgrounds join the Merch Banner's uniform pool (§3.2 of DESIGN). A duplicate background is just a duplicate. Wardrobe list order = the table order.

Milestone rewards (2026-12-17 rework, see `assets/milestones.ini`): **Partner Verified** (2,000 live viewers)
grants Just Chatting Corner, **Gacha Addict** (50 pulls) grants Rate-Up Server Farm, **Certified Legend**
(`milestones_percent >= 100`, the last block of the file) pays no money and grants Hall of Legends
plus the Legend Trophy prop (a gold cup held in the front hand, raised while rising). Saves that already
completed a milestone receive its item on load (no money re-paid).

---

## 3. Recipes

Columns per band: `base` / `pattern` / `accent`. Layer tag: `C` cached, `D` dynamic.
Band names appear on the Wardrobe preview pill (section 4).

### 0. `sketchbook_page` -- Sketchbook Page (default)
Unchanged current rendering (`background.rs`): paper `#FAF7F0` + grid `#E2ECF5` 24 px + margin `#F9C6D0`;
sunset `#FFF1E0`/`#F2DEC9`; night `#1A1D2E`/`#2A2F4A` + 24 twinkling dots (f 0.15); cosmic `#120F24`/`#271F47`
+ 18 gold/pink 4-point stars (f 0.08). Band names: `PAPER`, `SUNSET`, `NIGHT STREAM`, `COSMIC WHALE`.
It is the reference every other background must not be less readable than.

### 1. `shrine_stairs` -- Thousand-Step Shrine
| Band | Name | base | pattern | accent |
|---|---|---|---|---|
| 0 | `MORNING MIST` | `#F7F1EC` | `#ECE3DC` | `#D9B8AE` (banners) |
| 1 | `EVENING BELL` | `#FCE5D3` | `#F3D2BA` | `#D9A38C` |
| 2 | `LANTERN NIGHT` | `#1C1A2C` | `#27243B` | `#FCD9A8` (lantern glow) |
| 3 | `FOX-FIRE REALM` | `#0F1F24` | `#173037` | `#A7F3D0` / `#FDE68A` (wisps) |

Layers:
- **L1 mist (C, f 0.08)**: 3 soft bands per 900 px tile, rounded rects 560x44 px, `pattern` at 0.6 alpha,
  drift horizontally +-4 px over 10 s (sine, 0.1 Hz).
- **L2 shrine edges (C, f 0.30)**, gutters only (x 0..56 and 424..480), tile 720 px: vertical nobori banners
  (12x72 rect on a 3 px pole, `accent` at 0.55 alpha, 2 per side per tile) and 1 stone lantern per side
  per tile (stacked rects 22x10 / 14x16 / 26x6 in `pattern` darkened 15%). All shapes vertical; no
  crossbeams (rule 4).
- **L3 sakura branches (C, f 0.55)**, tile 900 px: 2 branch polylines (3 px, pattern darkened 25%) entering
  from opposite edges, reaching at most 70 px in; 5-disc blossom clusters r 4..6 `#F6D5DC` at 0.6 alpha.
  Band 2+: blossoms `#4A3B4E` at 0.6.
- **Animated (D)**: 14 falling petals, 4x3 px diamonds `#FBE3EA` at 0.5 alpha (band 2+: `#E9D5DA` at 0.3),
  fall 22..34 px/s, sway +-10 px at 0.4 Hz, f 0.5 wrap. Band 2+: the 4 lantern windows (8x8) flicker
  alpha 0.75..1.0 using `0.85 + 0.15 * sin(t*7 + i) * sin(t*3.1 + i)`, `accent` color. Band 3: 6 fox-fire
  wisps (disc r 4 + 3 trailing discs r 3/2/1.5 at 0.45/0.3/0.15), rising 18 px/s with +-8 px wobble at
  0.7 Hz, alternating `#A7F3D0`/`#FDE68A`, max alpha 0.45. Total D <= 60.

Contrast note: warm-neutral light bases keep the icy glass pad cool against them; petals are paler and
smaller than the Sakura Petals trail (`#F9A8D4`) so the trail still reads on top; banners are dusty rose,
never red (rule 5). Wisps are <= 8 px and 0.45 alpha in the chat band.
`// nod: generic mountain shrine stairs, no specific place`

### 2. `city_pop_rooftop` -- City Pop Rooftop
| Band | Name | base | pattern | accent |
|---|---|---|---|---|
| 0 | `AFTER SCHOOL` | `#F3EFEA` | `#E4DDD6` (towers) | `#CFC6BE` (windows) |
| 1 | `CITY POP SUNSET` | `#FDE6D8` | `#F0CBB8` | `#FDD9BF` (sun) |
| 2 | `NEON NIGHT` | `#1B1830` | `#241F3D` | `#FDE68A` / `#F9A8D4` (lit windows) |
| 3 | `ABOVE THE CLOUDS` | `#0E1226` | `#1A2140` | `#EDE9F6` (moon, stars) |

Layers:
- **L1 sky disc (D, f 0.0, screen-fixed)**: band 1: sun disc r 90 at (300, 560), `accent`, cut by 4
  horizontal base-color stripes (3, 4, 5, 6 px tall at y +20/+38/+54/+68). Band 2+: moon disc r 34 at
  (380, 470) `#EDE9F6` at 0.8 alpha. Both stay below y 410 (rule 7).
- **L2 start skyline (C, anchored, f 0.12)**: one non-repeating skyline of 9 rect buildings (40..90 wide,
  120..420 tall) bottom-anchored at screen y 800 when the run starts; it slides down as you climb and is
  gone after ~6700 px of camera travel, revealing open sky: a felt sense of altitude.
- **L3 tower faces (C, f 0.30)**, gutters only: left tower x 0..54, right tower x 430..480, repeating tile
  54x256 of window rects 6x8 every 16 px, `accent` at 0.35 alpha. Band 2+: a fixed 30% of windows (by
  hash) drawn lit in `#FDE68A`/`#F9A8D4` at 0.5. Band 3: towers fade out (alpha * (1 - band3 weight)).
- **Animated (D)**: band 2: 3 windows toggle lit/unlit every 2.0 s (hash-picked); 2 tower-top beacons r 2.5
  `#FDBA74` blinking 0.5 Hz (amber, never red). Band 3: reuse the 24 twinkling night dots (f 0.15) and a
  flat cloud-sea band at y 700..800 (3 rounded rects `pattern` at 0.5, f 0.05, no puffs). Total D <= 50.

Contrast note: buildings are low-contrast rects (rule 2) and the only detail near the center is the start
skyline, which leaves early. The sun is a pale peach under the landing zone, not gold, so it never reads
as a pickup; the moon is below the chat band. The cloud sea is flat and dark-blue, not a Cloud.
`// nod: 80s city pop album-cover sunsets`

### 3. `manga_final_chapter` -- Final Chapter Panel (A)
| Band | Name | base | pattern | accent |
|---|---|---|---|---|
| 0 | `CHAPTER ONE` | `#F8F7F2` | `#E2E1DA` (tone dots) | `#C9C7BE` (panel borders) |
| 1 | `FLASHBACK` | `#F3E9D8` | `#E3D3BA` | `#C9B497` |
| 2 | `DRAMATIC SPREAD` | `#17161C` | `#24232B` | `#FFFFFF` at 0.10 (focus lines) |
| 3 | `COLOR COVER` | `#1C1710` | `#2B2317` | `#E8C66A` (foil) |

Layers:
- **L1 panels (C, f 0.10)**, tile 800 px: vertical panel borders at x 8 and x 472 (3 px, `accent`), plus
  2 diagonal panel cuts per tile spanning the width at 12..18 deg (3 px, 0.35 alpha). Diagonals only; no
  horizontal panel gutters (rule 4).
- **L2 screentone (C, f 0.10, same tile)**: dots r 1.2 on a 45 deg grid every 7 px, `pattern`, filling the
  two side panels created by the diagonals, density fading to zero 120 px from the center line. Must be
  cached (thousands of dots).
- **L3 focus lines (D, f 0.0)**: 28 thin triangles from the screen border pointing at (240, 400), base
  3 px, length 70..150 px, confined to the outer 90 px ring. Light bands: `#3A3946` at 0.12. Band 2+:
  `#FFFFFF` at 0.10. Every 0.18 s re-roll the lengths of a third of them (hand-drawn "boil").
- **Animated (D)**: bands 0-1: 6 sparkle crosses (two 1 px lines, 10 px long, rotated 45 deg) in the
  gutters, alpha pulsing 0.15..0.4 at 1 Hz. Band 3: 12 foil glints, same crosses in `#E8C66A` at <= 0.45
  plus a 2 px diagonal shimmer line sweeping across the screen every 4 s (0.6 s pass, 0.12 alpha).
  Total D <= 50.

Contrast note: the center column stays plain page; tone and focus lines live in the outer 90..120 px.
The flashback sepia and the color-cover gold stay low-saturation in large areas. No lettering or sound
effects drawn as text.
`// nod: generic shoujo/shonen manga page conventions`

### 4. `dome_tour_finale` -- Dome Tour Finale (A)
| Band | Name | base | pattern | accent (penlights) |
|---|---|---|---|---|
| 0 | `OPENING NUMBER` | `#17132B` | `#221C3A` | `#F9A8D4` |
| 1 | `CALL AND RESPONSE` | `#1D1430` | `#2A1D40` | `#FDBA74` |
| 2 | `BALLAD CORNER` | `#121029` | `#1D1A3A` | `#C4B5FD` |
| 3 | `ENCORE` | `#0D0B1F` | `#1A1530` | `#FDE68A` |

Layers:
- **L1 arena tiers (C, f 0.08)**: shallow 1 px arcs every 90 px across the width (sagitta 30 px), `pattern`.
- **L2 penlight sea (C + D, f 0.25)**: on each arc, static penlights (2x5 px rounded rects, `accent` at
  0.35) every 14 px are cached; 48 of them (hash-picked across the visible arcs) are dynamic and sway
  +-20 deg at 1.1 Hz with phase `x / 60`, giving a wave that rolls across the crowd. Penlights recolor
  per band (the crowd switches colors at each "song").
- **L3 spotlights (D, f 0.0)**: 2 thin triangles from (-20, 58) and (500, 58), 900 px long, 40 px wide at
  the far end, `#FFFFFF` at 0.06, sweeping +-18 deg at 0.15 Hz in opposite phase.
- **Animated (D)**: band 3: 20 confetti rects 3x5 px in `#FDE68A`/`#F9A8D4`/`#FFFFFF` at 0.45, falling
  40 px/s, spinning 180 deg/s, f 0.6 wrap. Total D <= 90.

Contrast note: dark regime from 0 m, so the run starts in "Night" conditions that every skin already
handles. Penlights are 2 px wide (rule 8) so they never read as CRT neon pad edges; confetti is rects, not
orbs, so it never reads as a Shield or Money. Spotlights are 0.06 alpha so white chat text keeps its
outline contrast. QA: `endfield_industrial` moving pad and `hollow_crt_neon` at 0 m.
`// nod: generic idol dome concerts and penlight seas`

### 5. `streamer_bedroom` -- Just Chatting Corner (Milestone: Partner Verified)
| Band | Name | base | pattern | accent |
|---|---|---|---|---|
| 0 | `AFTERNOON` | `#F6EFE6` | `#EADFD2` | `#F9A8D4` (fairy bulbs) |
| 1 | `GOLDEN HOUR` | `#FBE6CF` | `#EFD3B6` | `#FDBA74` |
| 2 | `LIGHTS OFF` | `#221C33` | `#2E2645` | `#C084FC` |
| 3 | `4 AM` | `#17132A` | `#241D3D` | `#D9F99D` (glow stickers) |

Layers:
- **L1 wallpaper (C, f 0.10)**: polka dots r 2 every 40 px, staggered rows, `pattern`.
- **L2 shelves (C, f 0.35)**, gutters only (x 0..58 left, 422..480 right), one shelf every 260 px
  alternating sides: plank 58x6 (`#D6C3AE`; band 2+ `#3A3152`), on it 1-2 plush blobs (disc r 9..12 + 2
  ear triangles, `#E9C9D3` / `#C9DCE9`, band 2+ at 35% brightness) and a 12x18 figure box. The plank is
  58 px but sits in the gutter, mostly offscreen-cut, and is lower contrast than any pad (rule 2).
- **L3 fairy lights (D, f 0.60)**, one string every 600 px: 1 px wire catenary between the two gutters
  (sag 40 px) at 0.35 alpha, 9 bulbs r 2.5 on it.
- **Animated (D)**: bulbs twinkle `alpha = a0 * (0.6 + 0.4 * sin(t * (1.2 + 0.8 * hash(i)) + i))`,
  `a0` 0.35 (bands 0-1) / 0.7 (band 2+). Band 1: 2 window light shafts (parallelograms 90x500, `#FFFFFF`
  at 0.10) drifting +-6 px at 0.1 Hz. Band 2: monitor glow, rounded rect 120x80 in the bottom-left corner,
  `#C084FC`, alpha 0.10..0.18 at 0.25 Hz. Band 3: 14 glow-in-the-dark star stickers (5-point, r 3..5,
  `#D9F99D` at 0.5, f 0.15). Total D <= 50.

Contrast note: the fairy-light wire is 1 px and the bulbs are <= 5 px, so nothing near the center reads as
a pad or pickup. Window shafts are white at 0.10 and tilted, never horizontal. Stickers are 5-point and
lime, distinct from the cosmic 4-point gold stars and from money.
`// nod: generic indie streamer bedroom setup`

### 6. `server_farm` -- Rate-Up Server Farm (Milestone: Gacha Addict)
| Band | Name | base | pattern (racks) | accent (LEDs) |
|---|---|---|---|---|
| 0 | `IDLE HUM` | `#10161D` | `#18212B` | `#86EFAC` / `#FCD34D` |
| 1 | `MAINTENANCE WINDOW` | `#16130F` | `#221C15` | `#FDBA74` |
| 2 | `RATE-UP LIVE` | `#120F22` | `#1D1834` | `#C4B5FD` |
| 3 | `THE RNG CORE` | `#0C0A16` | `#17132A` | `#FDE68A` |

Layers:
- **L1 racks (C, f 0.10)**: 3 rack columns (x 0..70, 205..275, 410..480), tile 320 px: frame rects in
  `pattern`, 1 px slot lines every 10 px lightened 15% at 0.5 alpha.
- **L2 cables (C, f 0.30)**: 3 drooping 2 px polylines per 700 px tile in the gutters, `pattern` lightened 10%.
- **Animated (D)**: 36 LEDs r 1.5 on the side racks (x 0..70, 410..480 only), each on/off by
  `hash(i + floor(t / 0.25)) < 0.3`, `accent` at 0.6. Band 3: the RNG core, two arcs (200 deg and 120 deg)
  r 120 at (240, 560), 3 px `#FDE68A` at 0.18, rotating 12 deg/s in opposite directions, 8 tick marks.
  Total D <= 60.

Contrast note: dark regime from 0 m like the dome. LEDs stay in the side racks and are <= 3 px (rule 8).
The RNG core ring is gold, 0.18 alpha, r 120 and under the chat band. The center rack is pure low-contrast fill.
`// nod: gacha RNG and server-side pity jokes, no specific game`

### 7. `hall_of_legends` -- Hall of Legends (Milestone: Certified Legend, the capstone)
| Band | Name | base | pattern | accent |
|---|---|---|---|---|
| 0 | `GOLDEN GATES` | `#FBF4E4` | `#F2E6CB` | `#C9A04A` (antique gold) |
| 1 | `ASCENSION` | `#FDEBD8` | `#F5DCC0` | `#D08E45` |
| 2 | `CONSTELLATION THRONE` | `#141029` | `#1D1836` | `#FDE68A` |
| 3 | `100% COMPLETE` | `#0B0816` | `#161127` | `#FFE9A8` |

The trophy room at the end of everything: it escalates with every band so a long run feels like a coronation.
- **L1 arched windows (C, f 0.06)**, tile 560 px: 3 tall arches (84x320 + r 42 top) in `pattern`, 1.5 px
  outline and mullion at 0.5 / 0.35.
- **L2 colonnade (C, f 0.22)**, gutters only (x 6..38, 442..474): fluted pillars in `pattern`, a 38x8
  capital per 640 px tile (under 40 px wide, rule 4).
- **L3 trophy niches (C, f 0.45)**, tile 760 px: a 22 px cup with laurel sprays, alternating gutters,
  `accent` at 0.55 (light) / 0.4 (dark).
- **L4 constellations (C, f 0.12, band 2+)**, tile 900 px: 3 figures of 6 small 4-point stars linked by
  1 px lines at 0.16, faded in with the band-2 weight.
- **Animated (D)**: 16 god-ray wedges from below the screen, turning 0.25 deg/s (white 0.32 light /
  accent 0.05 dark, breathing). The coronation sigil, screen-fixed at (240, 640) under the chat band: ring
  r 150 + 12 orbiting diamonds (all bands), 4 counter-rotating arcs r 122 (band 1+), an 8-point star
  outline (band 2+), and in band 3 a crown outline, 6 orbiting twinkle stars and a 3-disc halo glow at
  <= 0.06. 18 rising motes (3 px diamonds, 3 px sway). Band 2+: 12 twinkle stars (f 0.15). Band 3: 2
  shooting stars, spawned below y 430 only (they move fast). Dynamic shapes are bare segments/tris, no
  per-frame `Vec`s. Total D ~130.

Unlock: the `milestones_percent` stat counts the share of milestones whose condition does not use it, so
adding milestones later keeps the capstone honest; `check_achievements` re-scans until stable, so the run
that clears the last regular milestone also grants Certified Legend.
`// nod: generic hall-of-fame / platinum-trophy completionism, no specific game`

---

## 4. Wardrobe: 4th tab "Backgrounds"

- **Tab row** (y 232, 48 px tall): 4 tabs `HATS`, `TRAILS`, `PLATFORMS`, `BACKGROUNDS` in 16 px Bold. Tab
  width = measured label width + 24 px, gap 6 px, the row centered on x 240 (about 68 / 82 / 124 / 152 px,
  total ~444 px). `Q/E`, left/right and tap cycle all 4 tabs (wrap).
- **List rows** (444x56, existing style): a 40x40 swatch at row x+8 (four 10 px horizontal stripes of the
  band 0..3 `base` colors, 2 px ink outline, 6 px corner radius), name text shifted right by 48 px, and the
  row border in the item's origin accent as for other items (no origin text). Locked rows: same swatch in full color plus a 16 px padlock icon from
  `icons.rs` at the swatch's bottom-right corner.
- **Preview stage** (top 220 px): the focused background drawn clipped to the stage, with the chibi
  bouncing on 3 sample pads using the **equipped** platform skin: one normal, one moving, one intact glass
  decoy, so the player sees readability for themselves. The stage cycles the 4 bands: hold 2.4 s, lerp
  0.6 s, loop, with a slow upward scroll of 40 px/s so parallax is visible. Bottom-left pill (11 px Bold,
  white card, ink border): the band name from the recipe tables, e.g. `GOLDEN HOUR`.
- **Locked focus**: shown in full (no darkening). Top-right of the stage: white pill with ink border,
  padlock icon (14 px) then `LOCKED` (16 px Bold, `#24222E`). Equip attempts are refused with the existing
  denied SFX; the equipped background does not change.
- **Equip**: tapping an owned row (or SPACE/ENTER) equips it, as on the other tabs.
- No text-glyph icons anywhere (padlock, notification dots, arrows all come from `icons.rs`).
- Menus and the title screen keep the Sketchbook Page; the equipped background is used in runs, the pause
  overlay and the game-over screen.

## 5. Save
- New field `equipped_background: String`, serde default `"sketchbook_page"`. Old saves load with the
  default. An unknown or unowned id at load falls back to `"sketchbook_page"`.
- Owned backgrounds live in the existing owned-items set. `sketchbook_page` is always owned.

## 6. Copy (ASCII)
- Tab label: `BACKGROUNDS`
- Row lock text (gacha items): `LOCKED - Pull on the MERCH BANNER` (BGMs: `LOCKED - Pull on the BGM BANNER`)
- Row lock text (milestones): `LOCKED - Milestone: <milestone title>`, read from `assets/milestones.ini`
- Stage lock pill: `LOCKED`
- Gacha card kind tag: `BACKGROUND`; card line under the name: `NEW STREAM SET! Chat says it looks expensive.`
  (duplicates keep the existing `Duplicate. Already in the collection.`)
- Milestone toast (pushed right after the existing `MILESTONE: ... +N MONEY` toast, mint color):
  `NEW BACKGROUND: <name>! Equip it in WARDROBE.` (any milestone reward item gets a matching line)
- Milestones screen reward text: `+$200 + Background: Just Chatting Corner`
- Counts: wherever cosmetics are counted, add `7 unlockable backgrounds` (8 including the default).
- Optional (cut first if short on time): 2 extra ambient danmaku lines per equipped background, added to
  the ambient pool only while it is equipped:
  - `shrine_stairs`: `how many stairs is this` | `rate-up prayer sent`
  - `city_pop_rooftop`: `city pop on loop` | `skyline is so lofi`
  - `manga_final_chapter`: `this is the final chapter` | `screentone budget huge`
  - `dome_tour_finale`: `penlights UP` | `encore encore encore`
  - `streamer_bedroom`: `room tour when` | `cute plushies www`
  - `server_farm`: `the RNG is listening` | `hi server-chan`

## 7. Do not
- Do not darken or desaturate gameplay entities to fit a background; the background yields, never the pads.
- Do not put mid-luminance bases behind the playfield, even for a "moody" band.
- Do not draw full-width opaque bars, puffy grey clouds, red anything, or rotating small rings.
- Do not animate more than ~48 primitives or move anything sideways fast inside the chat band.
- Do not draw text, kana or symbols as background decoration (no sound-effect lettering, no `$`, no `?`).
- Do not name the franchise a background parodies in its name or description, nor real places, venues or
  people in any player-visible string.

## 8. Open questions for the architect
1. Caching: can static layers (screentone, racks, wallpaper, skyline) be baked once into a render target
   per background and drawn as tinted textured quads on Android GLES? If not, drop the screentone to the
   two side panels at 14 px spacing (~300 dots) and keep every cached layer under ~150 primitives.
2. Wardrobe and shop previews need the background drawn clipped to a 480x220 stage with a fake
   `camera_y`/`height_m`; does the draw function take a viewport rect, or is a scissor plus y offset easier?
3. Partner Verified now grants an item: old saves need a one-time "grant missing reward items of completed
   achievements" pass at load.
4. If QA shows the `endfield_industrial` moving pad or `hollow_crt_neon` bodies too weak on the dark-regime
   backgrounds, the fix I prefer is a global rim light (1 px `#E2E8F0` at 0.30 on each pad's top edge when
   the background base luminance is <= 0.03). It would also apply to the Night band, so it is your call.
5. `city_pop_rooftop`'s start skyline is anchored to the run start; does the background know the camera
   at run start (or is it always 0)?
