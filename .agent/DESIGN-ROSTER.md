# OSHI HOP: 50/50 -- Roster Expansion (DESIGN §3.4, part 2)

30 new playable characters, 38 in total. This file extends DESIGN §3.4; the shared chibi base,
the original 8 and their perks are unchanged.

> **Perks are removed from the game pending a rework (owner, 2026-12-16).** Every character
> plays exactly like the starter; the `Perk` blocks and the balance sheet below are design
> history for the rework, not current behavior.

**Direction: "Sticker Zoo".** Every newcomer is one bold idea that you can read from across
the room: one big shape on the head, one shape on the side or back, one prop. Color is second.
If a character reads as "the one with the X" at 36x46, it works. If it needs its colors to be
told apart, redesign it.

Considered and dropped:
- "Agency generations": 5 themed waves (idols, fantasy, ocean, ...). Coherent, but many
  look-alikes inside each wave.
- "Gacha-parody only": every character is a gacha joke (pity, salt, whale, ...). Funny for 5,
  tiring for 30, and it leans on franchise references.

Split: **12 B / 11 A / 7 S**, so the roster totals **13 B-or-starter / 14 A / 11 S**. The owner
asked for 11 S in total. If the architect prefers exactly 6 new S, Hazel-Hex is the one to
demote to A, since her perk fits A as written.

---

## 0. Recipe conventions (read before drawing anything)

Coordinates are local: feet at the origin, y negative is up, degrees for `rot`, `arc_pts`
angles are given in degrees (convert with `to_radians`). Helpers are the ones in
`src/render/characters.rs`: `body`, `head`, `face`, `hair_cap`, `bangs`, `side_locks`, `oval`,
plus `pts`, `mirror`, `arc_pts`, `rounded_rect_pts` and the `Sketch` methods (`sil`,
`sil_front`, `sil_line`, `sil_ellipse`, `sil_circle`, `detail`, `ellipse`, `circle`, `line`,
`ring`, `inked`).

Symbols used in every recipe:
- `f` = `cx.f` (facing, -1 or 1). `b` = `cx.back()` = `-f`.
- `s` = each of `-1, 1` for a mirrored pair. Write the right-hand version and use `mirror`, or
  loop over `s`.
- `H` = the front hand: `(f*10, -10.5)`, or `(f*11, -17)` when `cx.rising` (it matches the
  arm nubs drawn by `body`).
- `SKIN` = `pal::SKIN #FFF1E6`, `INK` = `#24222E`, `EYE` = `#1E1B2E`, unless the recipe says
  otherwise.
- "Opening" = Mochi's hood face opening: `sk.inked(oval((0,-26.5), 11.0, 10.6, 0), SKIN, 1.2)`.

### 0.1 Eye-safe rules (hard requirements, check them in the gallery shots)
1. **Eye zone**: the rectangle `x in [-9, 9]`, `y in [-29.5, -23]`. Nothing drawn after
   `face()` may cover it, except the eyes' own blush, glasses rims (`ring` of width 1.0 or
   less that goes around the eye and never fills it) and the astronaut bubble tint (alpha
   0.18 or less).
2. **Bangs end above y -29.5**: for every `bangs(.., y, tips, depth)`, `y + depth <= -29.5`.
3. **Side locks stay out**: anything hanging beside the face has its inner edge at `|x| >= 9.0`
   for `y` between -30 and -23. The stock `side_locks` helper respects this. Custom locks must
   too.
4. Parts drawn **before** `head()` are always safe inside the head circle, because the head
   paints over them.
5. Masks may cover the mouth only (top edge `y >= -23.2`).
6. No fake eyes near the real ones: no hood eye dots or carved pumpkin faces within 6 px of
   the eye zone. Hood eyes are allowed only on top of the head (Ribbi).

### 0.2 Drawing rules
- Draw order: back layer (tails, wings, capes, back hair, props on the back) -> `body()` ->
  body details -> things that sit beside or above the head (ears, horns, hood shells) ->
  `head()` -> `face()` -> hair -> front accessories (`sil_front`) -> floating extras into
  `extra`.
- `sil` polygons are fan-filled from the **vertex average**, so they must be star-shaped
  around it. Split concave shapes (V-flukes, crescents, curls) into several convex pieces, or
  draw them as a `sil_line`.
- Translucent fills must never be `sil` (the ink silhouette underneath would show through).
  Use `ring` + `detail` for glass and bubbles.
- Bounding box: `x in [-22, 22]`, `y in [-58, 2]`. Cards draw at 1.25x and the stage at 2x.
  The tallest heads (Chef Miso, Kuji-Ra) reach -57/-58.
- Budget: **30 primitives or fewer** per character, arcs of 16 segments or fewer, no new
  per-frame allocations beyond the existing `pts` pattern (Android).
- Animation amplitudes: accessories bob 2 px or less, tails and ears swing 15 deg or less, and
  every period is 0.3 s or longer. No strobing.
- Dark-dominant parts (darker than `#3F3F46`) never cover more than about 40% of the
  silhouette, because the ink outline disappears on the NIGHT/COSMIC backgrounds.
- Proposed small helper changes (architect's call): `face_with(sk, cx, eyes, eye_color)` for
  eye tints, and `head_with(sk, r, skin)` for Nocti-Fang's pale skin. Without them, use
  `pal::EYE`/`pal::SKIN`; the design survives.

---

## 1. Silhouette map (proves variety)

Each row has a **unique key** that no other character (old or new) has.

| Character | Rank | Head top | Sides of head | Back / tail | Body / prop | Unique key | Dominant colors |
|---|---|---|---|---|---|---|---|
| *Mochi-tan* | St | cat-ear hood | - | - | scarf | cat-ear hood | white, pink |
| *Racco* | A | 4 spikes | - | striped raccoon tail | coat | raccoon tail | silver, charcoal |
| *Pebbo* | A | 3 floating crystals | round buns | - | capelet | floating crystals | lavender, violet |
| *Sensei-Chan* | A | halo | box locks | - | sailor | halo | sky, navy |
| *Twin-Wan* | S | split hair | floppy ears | wag tail | bell | split-color hair | pink/blue |
| *Gnomie-Roo* | S | maid dots | - | shark tail + fin | apron | shark fin | black, crimson |
| *Gold-Sprint* | S | tall narrow ears + ribbon | - | long hair | sash | upright horse ears | silver, red |
| *Shore-Echo* | S | butterfly pins | long locks | trailing hair | gem | butterflies | icy teal |
| Momo-Lop | B | one upright ear | one lop ear | cotton tail | overalls | asymmetric ears | milk tea, cornflower |
| Nemu-Wool | B | floppy nightcap | wool puffs + side ears | - | pillow | wool cloud + nightcap | pale lilac, butter |
| Shroomi | B | 38 px dome cap | - | - | moss vest | widest dome hat | red + white dots |
| Ribbi | B | two bulb eyes | - | - | belly | bulb eyes on hood | green, yellow |
| Waddle-Wu | B | beak brim | - | - | egg body, flippers, no legs | egg body | slate, white, orange |
| Honey-Bun | B | antennae | bob | wings both sides | striped dress | antennae | yellow/black, amber |
| Doodle-Dee | B | tilted beret | - | giant pencil | paint smock | giant pencil | salmon, royal blue |
| Chef Miso | B | tall puffy toque | - | - | ladle | toque | white, brown, red |
| Overtime-Oto | B | huge cowlick | - | - | coffee mug, tie | cowlick + mug | slate suit, blue tie |
| Pump-Kin | B | pumpkin + stem | long locks | - | - | pumpkin hat | orange, purple |
| Chiko-Ham | B | round ears | puffed cheeks | - | seed | cheek pouches | ginger, white |
| Speedrun-Sumi | B | backwards cap | headset cups | brim pointing back | boom mic | backwards brim | rose hoodie, sky cap |
| Sir Flan | A | round helmet | - | plume | shield | knight helmet + shield | steel, custard, red |
| Beep-Ko | A | antenna | bolts | - | square head | square head | light grey, orange |
| Nocti-Fang | A | parasol canopy | ringlet drills | collar flares | - | parasol | crimson, platinum, black |
| Wisp-Boo | A | floppy hood tip | - | wisp | sheet body, no feet | wavy hem | white, lilac |
| Kunai-Kiko | A | ponytail | headband tails | scarf streamers | mask | streamers | teal, red, black |
| Coralie | A | starfish | wavy hair curtain | fish fin | fishtail, no feet | fishtail | coral, cyan |
| Oni-Giri | A | two stubby horns | - | - | giant rice ball | rice ball | cobalt, red |
| Dr. Fizz | A | wild spikes + goggles | - | flared coat | flask | flask + goggles | lime, white |
| Riff-Rin | A | punk spikes | - | guitar headstock | guitar body at hip | guitar | cyan, zinc, red |
| Lotl-Lulu | A | - | 3 gill fronds each side | tail | - | gill fronds | pale pink, hot pink, aqua |
| Professor Hoo | A | mortarboard + ear tufts | - | wing cape | book | mortarboard | tawny, black, cream |
| Yuzu-Tail | S | splayed fox ears | long locks | 3-tail fan | wide sleeves | three tails | lemon, white, vermilion |
| Jade-Hime | S | swept-back horns | - | wings both sides + tail | - | dragon wings | jade, cream, gold |
| Cosmo-Pon | S | antenna | bubble helmet | jetpack + flame | - | bubble helmet | white, aqua |
| Vela-Vex | S | - | curled ram horns | cape + spade tail | collar spikes | curled horns | indigo, bone, crimson |
| Stella-Pop | S | bow | - | giant side ponytail | mic | side ponytail + mic | fuchsia, white |
| Kuji-Ra | S | narwhal tusk | hood fins | fluke tail | - | tusk | periwinkle, gold |
| Hazel-Hex | S | bent witch hat, 34 px brim | long hair | broom | - | witch hat | plum, copper |

Family check: hoods (Mochi, Ribbi, Waddle-Wu, Chiko-Ham, Wisp-Boo, Kuji-Ra) each have a
different top shape (cat triangles, bulbs, beak, round ears, floppy tip, tusk). Horns (Oni-Giri
stubby pair, Jade-Hime swept back, Vela-Vex curled, Kuji-Ra single tusk) never share a shape.
Big hats (Shroomi dome, Chef toque, Pump-Kin, Hazel cone, Professor board, Sumi cap, Doodle
beret) differ in outline at a glance.

---

## 2. Characters

Fields per character:
- **id**: snake_case, never changes.
- **Name**: player-visible.
- **Archetype**: the `CharacterDef.archetype` string, UI-safe.
- **nod**: code-comment only. All 30 are broad archetypes with no franchise nod, so it is
  "none" everywhere. Do not invent one.
- **Palette**: hair / skin / outfit / accent / eye.
- **Recipe**: in draw order.
- **Hat anchor**: for `hat_anchor()`.
- **Perk**: UI name, UI description (ASCII), exact numbers, and the hook into existing systems.
- **Blurb**: the `ItemDef.blurb`.
- **Reveal**: the line shown under the name on the gacha reveal card.

### B-RANK (12)

#### B1. Momo-Lop -- `momo_lop`
- **Archetype**: `Milk-tea lop bunny`. nod: none.
- **Palette**: hair/ears `#D4A373` / skin SKIN / overalls `#60A5FA`, shirt `#FEF3C7`, shoes
  `#F8FAFC` / accents: inner ear `#FBCFE8`, carrot `#F97316` + `#22C55E` / eye EYE.
- **Recipe**:
  1. Cotton tail: `sil_circle((b*10.5, -6.5), 3.2, #FFFFFF)`.
  2. `body(sk, cx, #FEF3C7, #FEF3C7, #F8FAFC)`. Overall legs: `detail` over
     `[(-9.4,-12),(9.4,-12),(10,-5),(8.5,-2.5),(-8.5,-2.5),(-10,-5)]` `#60A5FA`. Bib:
     `detail` rect `(-5,-17)..(5,-12)` `#60A5FA`. Straps: `line` `(-5,-17)->(-6.5,-18.5)` and
     its mirror, width 1.2, `#60A5FA`. Carrot clip: `detail` triangle
     `[(f*2.2,-16.5),(f*4.2,-16.5),(f*3.2,-13)]` `#F97316`, leaf `line`
     `(f*3.2,-16.5)->(f*3.2,-18)` width 1.0 `#22C55E`.
  3. Upright ear (front side): `sil_ellipse((f*5.5,-46.5), 3.4, 9.0, f*-10, #D4A373)`, inner
     `ellipse((f*5.5,-46), 1.6, 6.5, f*-10, #FBCFE8)`.
  4. Lop ear (back side): `sil_ellipse((b*13.5,-34), 3.4, 8.5, b*-55 + sin(t*3)*6, #D4A373)`,
     inner `ellipse` with the same center, `1.6, 6.0`, `#FBCFE8`. Its inner edge stays at
     `|x| >= 10` below y -31.
  5. `head(sk, 12)`, `face(Normal)`.
  6. `hair_cap(#D4A373, 13)`, `bangs(#D4A373, -11, 11, -32.5, 4, 2.5)`. Cheek tufts:
     `ellipse((s*11.2,-27), 1.8, 3.6, s*-8, #D4A373)`.
- **Hat anchor**: `(0, -41)`.
- **Perk: Binky** (cosmetic). UI: `Cosmetic: every 5th Sketch Pad bounce in a row is a happy
  spin with hearts.` Every 5th consecutive Sketch Pad bounce plays the existing Zipline
  360-degree flip (0.35 s) and bursts 6 drawn hearts. Each heart is two `#FB7185` circles of
  r 1.6 plus a triangle, fading over 0.5 s. Any other pad type resets the count. No gameplay
  effect. Hook: flip animation and the particle system.
- **Blurb**: `Milk-tea bunny. One ear listens to chat, the other is on break.`
- **Reveal**: `Hi hi! I'll hop wherever you point. Mostly up.`

#### B2. Nemu-Wool -- `nemu_wool`
- **Archetype**: `Sleepy sheep ASMR streamer`. nod: none. No horns and no cream-plus-horns
  combination, so she stays a generic sheep.
- **Palette**: wool `#EDE9FE` / skin SKIN / pajamas `#C7D2FE`, shoes `#A5B4FC` / nightcap
  `#FDE68A` with pompom `#FFFFFF`, ears `#FBCFE8`, pillow `#FFFFFF` + `#A5B4FC` / eye EYE.
- **Recipe**:
  1. `body(sk, cx, #C7D2FE, #C7D2FE, #A5B4FC)`. Pajama dots: `circle` r 0.9 `#FFFFFF` at
     (-4,-13), (3,-9), (5,-15).
  2. Wool cloud, `sil_circle` in `#EDE9FE`: (s*13.8,-24.5) r 4.2, (s*13.6,-32) r 4.8,
     (s*8.5,-38.5) r 5.0, (0,-41.5) r 5.2. That is 7 circles; the lowest ones keep their
     inner edge at `|x| = 9.6`.
  3. Floppy sheep ears: `sil_ellipse((s*15,-33), 4.2, 2.0, s*20, #EDE9FE)`, inner
     `ellipse` with the same center, `2.6, 1.0`, `#FBCFE8`.
  4. `head(12)`, `face(Normal)`.
  5. Wool fringe instead of `bangs`: `circle` r 3.0 `#EDE9FE` at y -33.0 and x = -7.5, -2.5,
     2.5, 7.5 (bottom edge -30.0).
  6. Nightcap drooping to the back, written for `b = 1` (multiply x by `b`):
     `sil [(-8.5,-39.5),(8.5,-39.5),(13.5,-44.5),(5,-48.5)]` `#FDE68A`, band `line`
     `(-8.5,-40)->(8.5,-40)` width 1.6 `#FFFFFF`, pompom `sil_circle((b*14.5,-45), 2.4,
     #FFFFFF)`.
  7. Pillow at `H + (f*1.5, -1)`: `sil` rounded rect 10 x 7, r 2.5, `#FFFFFF`; a `line`
     across its middle, width 1.0, `#A5B4FC`.
  8. `extra`: two sleep bubbles (no letters). `ring(oval(c, 2.2, 2.2, 0), 1.0, #A5B4FC)` and
     a smaller r 1.4 one. They rise from `(f*14,-44)` by 6 px over a 1.2 s loop, alpha 1 to 0.
- **Hat anchor**: `(0, -43.5)`.
- **Perk: Dream Drift**. UI: `Final Spurt Shoes and Echo Halo end in a gentle drift: exit speed
  650 px/s (was 520).` `POWER_EXIT_VY` becomes `-650` for her, which is about +43 px of free
  climb after each flight power-up. Hook: `Tuning` (new field `power_exit_vy`).
- **Blurb**: `Sleepy sheep ASMR streamer. Counts herself to sleep on stream.`
- **Reveal**: `Mm... is it morning? ...Five more pulls.`

#### B3. Shroomi -- `shroomi`
- **Archetype**: `Forest mushroom night owl`. nod: none.
- **Palette**: hair `#FEF3C7` / skin SKIN / dress `#F5F5F4`, vest `#16A34A`, shoes `#92400E`
  / cap `#DC2626`, spots `#FFFFFF`, gills `#FDE68A` / eye EYE.
- **Recipe**:
  1. `body(sk, cx, #F5F5F4, #F5F5F4, #92400E)`. Vest panels: `detail
     [(-7,-18.5),(-2.5,-18.5),(-3.5,-6),(-9.6,-6),(-9.2,-15)]` and its mirror, `#16A34A`.
  2. `head(12)`, `face(Normal)`.
  3. `hair_cap(#FEF3C7, 13)`, `side_locks(#FEF3C7, 7.0)`.
  4. Mushroom cap with `sil_front`: the top half of an ellipse, `arc_pts((0,-34.5), 19, 13,
     180, 360, 16)`, closed along y -33.0. It spans x -19..19, y -47.5..-33, `#DC2626`.
  5. Gills: `detail [(-17,-34.5),(17,-34.5),(15,-32.8),(-15,-32.8)]` `#FDE68A`.
  6. Spots, `circle` `#FFFFFF`: (-9,-40) r 2.6, (2,-44) r 2.2, (10.5,-39) r 2.0, (-15,-36.5)
     r 1.4, (15.5,-36) r 1.2.
- **Hat anchor**: `(0, -47.5)`.
- **Perk: Compost Credit**. UI: `Shattering a Copium Glass pad gives +2 money.` Shows the
  existing Money pickup popup at the pad. Hook: the glass shatter event (`break_pad`).
- **Blurb**: `Forest mushroom with a cozy cap. Thrives in the dark, streams at 4 AM.`
- **Reveal**: `I grew here overnight! Please don't put me in soup.`

#### B4. Ribbi -- `ribbi`
- **Archetype**: `Frog-hood chatterbox`. nod: none.
- **Palette**: hair `#15803D` / skin SKIN / onesie `#22C55E`, belly `#FDE047`, shoes `#15803D`
  / bulb eyes `#FFFFFF` + `#1E1B2E` pupils, tongue `#FB7185` / eye EYE.
- **Recipe**:
  1. `body(sk, cx, #22C55E, #22C55E, #15803D)`. Belly: `ellipse((0,-9.5), 5.5, 5.5, 0,
     #FDE047)`.
  2. Hood bulbs: `sil_circle((s*7.5,-41.5), 4.6, #22C55E)`.
  3. Hood shell: `sil_circle((0,-28.5), 14.2, #22C55E)`.
  4. Bulb eyes: `circle((s*7.5,-42), 3.2, #FFFFFF)` with pupils `circle((s*7.5 + f*0.8, -42),
     1.6, #1E1B2E)`.
  5. Opening, then `face(Normal)`.
  6. Hair: an `arc_pts((0,-27), 11, 10.6, 200, 340, 14)` `detail` in `#15803D`, then
     `bangs(#15803D, -10.4, 10.4, -31.0, 4, 1.4)`.
- **Hat anchor**: `(0, -46)`.
- **Perk: Tongue Snack**. UI: `Superchats get licked up for +2 bonus money.` When a Superchat
  spawns, a `#FB7185` tongue `line` (width 1.6) flicks from the mouth toward the comment over
  0.12 s and its `+N` payout gains `+2`. Hook: the superchat spawn event.
- **Blurb**: `Frog-hood chatter. Catches snacks, compliments and flies.`
- **Reveal**: `Ribbit! Wait, that's not my line. ...It is, actually.`

#### B5. Waddle-Wu -- `waddle_wu`
- **Archetype**: `Baby penguin in a big hood`. nod: none.
- **Palette**: hair/hood `#334155` / skin SKIN / belly `#FFFFFF` / beak and feet `#F97316`,
  cheek patches `#FDE047` / eye EYE.
- **Recipe** (no `body()`):
  1. Feet: `sil_ellipse((s*5,-1.5), 4.2, 2.2, 0, #F97316)`.
  2. Egg body: `sil_ellipse((0,-11), 12.5, 10.5, 0, #334155)`, belly `ellipse((0,-10), 8.5,
     8.0, 0, #FFFFFF)`.
  3. Flippers: `sil_ellipse((s*12.5,-11), 2.6, 6.5, s*25, #334155)`. When rising, use
     y -15, `rot s*70 + sin(t*18)*15`.
  4. Hood: `sil_circle((0,-28.5), 14.0, #334155)`. Cheek patches: `ellipse((s*12.6,-24), 1.6,
     3.2, 0, #FDE047)`.
  5. Opening (rx 10.8, ry 10.2), then `face(Normal)`.
  6. `bangs(#334155, -10.4, 10.4, -31.0, 3, 1.4)`.
  7. Beak brim, with `sil_front`: `[(f*1.5,-42.2),(f*7.5,-39.5),(f*2.5,-37.8)]` `#F97316`.
- **Hat anchor**: `(0, -42.5)`.
- **Perk: Belly Slide**. UI: `Slippery! You keep sliding when you let go (deceleration -40%).`
  `DECEL` goes from 1800 to `1080` px/s^2. A sidegrade: you keep momentum but stop less
  precisely. Hook: `Tuning` (new field `decel`).
- **Blurb**: `Baby penguin in a hand-me-down hood. Waddles fast, stops slowly.`
- **Reveal**: `Waddle waddle... I made it! Do I get a fish?`

#### B6. Honey-Bun -- `honey_bun`
- **Archetype**: `Busy bee idol`. nod: none.
- **Palette**: hair `#F59E0B` / skin SKIN / dress `#FACC15` with stripes `#1C1917`, shoes
  `#1C1917` / wings `#E0F2FE`, antenna tips `#FACC15` / eye EYE.
- **Recipe**:
  1. Wings: `sil_ellipse((s*11.5,-20), 3.8 * (1 + sin(t*30)*0.12), 7.0, s*-35, #E0F2FE)`.
  2. `body(sk, cx, #FACC15, #FACC15, #1C1917)`. Stripes: `detail` bands across the body at
     y -14.5..-12 and y -8..-5.5 (match the body edges, x about ±9.6), `#1C1917`. Stinger:
     `sil [(b*9,-5),(b*13,-3.5),(b*9,-2)]` `#1C1917`.
  3. Antennae: `sil_line [(s*3,-39),(s*6,-46),(s*8,-48)]` width 1.4 `#1C1917`, tips
     `sil_circle((s*8,-48.5), 2.0, #FACC15)`.
  4. `head(12)`, `face(Normal)`.
  5. `hair_cap(#F59E0B, 13)`, `bangs(#F59E0B, -11, 11, -32.5, 5, 2.5)`. Bob sides:
     `sil [(12.6,-32),(9.4,-31.8),(9.8,-22),(13.6,-21.5)]` and its mirror, `#F59E0B`.
- **Hat anchor**: `(0, -41)`.
- **Perk: Busy Bee**. UI: `Superchats come in pairs: +50% superchat chance.` Multiplies the
  viewer-scaled superchat roll by `1.5`. Hook: the superchat chance roll in danmaku.
- **Blurb**: `Busy bee idol. Pollinates the chat with good vibes.`
- **Reveal**: `Bzz bzz! I brought honey. And chaos. Mostly honey.`

#### B7. Doodle-Dee -- `doodle_dee`
- **Archetype**: `Sketchbook artist`. nod: none.
- **Palette**: hair `#FCA5A5` / skin SKIN / smock `#F8FAFC`, shoes `#64748B` / beret
  `#1D4ED8`, pencil `#FACC15` + eraser `#FBCFE8` + wood `#FDE68A` + lead `#24222E`, paint dots
  `#F43F5E #22C55E #FACC15 #38BDF8` / eye EYE.
- **Recipe**:
  1. Giant pencil across the back, written for `b = 1` (multiply x by `b`): body
     `sil [(9.5,-3),(14.5,-3.8),(8.5,-38.8),(3.5,-38)]` `#FACC15`, eraser
     `sil [(3.5,-38),(8.5,-38.8),(8,-42),(3,-41.2)]` `#FBCFE8`, tip
     `sil [(9.5,-3),(14.5,-3.8),(12.6,1.2)]` `#FDE68A`, lead `detail` triangle in the last
     1.5 px of the tip, `#24222E`.
  2. `body(sk, cx, #F8FAFC, #F8FAFC, #64748B)`. Paint dots, `circle` r 1.2: (-5,-14)
     `#F43F5E`, (3,-11) `#22C55E`, (6,-16) `#FACC15`, (-2,-7) `#38BDF8`.
  3. `head(12)`, `face(Normal)`.
  4. `hair_cap(#FCA5A5, 13)`, `bangs(#FCA5A5, -11, 11, -32.5, 3, 3.0)`,
     `side_locks(#FCA5A5, 5.0)`.
  5. Beret, with `sil_front`: `oval((f*-3,-40), 11, 4.2, f*-12)` `#1D4ED8`, stem
     `sil_circle((f*-4,-44.5), 1.4, #1D4ED8)`.
- **Hat anchor**: `(0, -44)`.
- **Perk: Doodle Mark** (cosmetic). UI: `Cosmetic: Sketch Pads you bounce on keep a little
  doodle star.` On her first bounce on a Sketch Pad, the pad gets a hand-drawn 5-point star
  outline: a `line` polygon 6 px wide, width 1.2, `#1D4ED8`, at a random x offset of ±18 px.
  Hook: a per-platform flag plus the platform renderer.
- **Blurb**: `Sketchbook artist. Every platform is a canvas, every fall is a draft.`
- **Reveal**: `Wait, hold still! I'm drawing you. ...Okay, you can move.`

#### B8. Chef Miso -- `chef_miso`
- **Archetype**: `Pocket-sized chef`. nod: none.
- **Palette**: hair `#78350F` / skin SKIN / jacket `#FFFFFF`, shoes `#24222E` / neckerchief
  `#DC2626`, ladle `#94A3B8`, toque `#FFFFFF`, pleats `#CBD5E1` / eye EYE.
- **Recipe**:
  1. `body(sk, cx, #FFFFFF, #FFFFFF, #24222E)`. Buttons: `circle` r 0.9 `#94A3B8` at
     (s*2.5,-14) and (s*2.5,-9). Neckerchief, with `sil_front`:
     `[(-6,-18.5),(6,-18.5),(f*1,-13.5)]` `#DC2626`.
  2. Ladle: `sil_line H -> H + (f*2, -13.5)`, width 1.6, `#94A3B8`. Bowl:
     `sil_ellipse(H + (f*0.5, 2), 3.0, 2.0, 0, #94A3B8)`.
  3. `head(12)`, `face(Normal)`.
  4. `hair_cap(#78350F, 13)`, `bangs(#78350F, -11, 11, -32.5, 4, 2.8)`,
     `side_locks(#78350F, 4.0)`.
  5. Toque: band `sil rounded_rect(-10,-41, 20, 6, r 1.5)` `#FFFFFF`; puffs `sil_circle`
     `#FFFFFF` at (-6,-46) r 6, (6,-46) r 6, (0,-50) r 7; pleats: `line` x = -5, 0, 5 from
     y -40 to -36, width 0.8, `#CBD5E1`.
- **Hat anchor**: `(0, -56)`.
- **Perk: Gather Round**. UI: `While flying, Superchats pay double.` Doubles the `+N` payout of
  any Superchat that spawns while a flight power-up is active. Hook: the flight-active flag on
  the superchat payout.
- **Blurb**: `Pocket-sized chef. Cooks with feeling, measures with vibes.`
- **Reveal**: `Order up! One fresh chef, hot off the banner!`

#### B9. Overtime-Oto -- `overtime_oto`
- **Archetype**: `Corporate streamer on coffee four`. nod: none.
- **Palette**: hair `#1E293B` / skin SKIN / suit `#475569`, shirt `#FFFFFF`, shoes `#1F2937`
  / tie `#2563EB`, lanyard `#EF4444`, mug `#F8FAFC`, steam `#CBD5E1`, eye bags `#A5B4FC` /
  eye EYE.
- **Recipe**:
  1. `body(sk, cx, #475569, #475569, #1F2937)`. Shirt: `detail [(-4,-18.5),(4,-18.5),(0,-11)]`
     `#FFFFFF`. Tie: `detail [(-1.2,-17.5),(1.2,-17.5),(1.8,-9),(0,-7.5),(-1.8,-9)]`
     `#2563EB`. Lanyard: `line (-4.5,-18)->(-5,-10.5)` width 0.8 `#EF4444`. ID card:
     `detail` rounded rect (-7,-10.5, 4, 5) `#FFFFFF`.
  2. Mug at `H + (f*1.5, -1.5)`: `sil` rounded rect 5.5 x 6, r 1, `#F8FAFC`; handle `ring`
     r 1.6 on the outer side. `extra` steam: `line` with 3 points, wavy, rising 4 px, alpha
     0.7, `#CBD5E1`.
  3. `head(12)`, `face(Normal)`. Eye bags: `line` at y -23.4 under each eye, spanning eye x
     ±1.6, width 0.8, `#A5B4FC` at alpha 0.7. They sit below the eye zone.
  4. `hair_cap(#1E293B, 13)`, `bangs(#1E293B, -11, 11, -32.5, 5, 2.6)`. Messy tufts:
     `sil [(s*11.5,-35),(s*15,-36),(s*12.5,-32)]`.
  5. Cowlick: `sil_line [(1,-40),(3,-47),(7,-49.5),(6,-46)]` width 1.8 `#1E293B`; the tip
     wobbles by `sin(t*6)*1`.
- **Hat anchor**: `(0, -41)`.
- **Perk: Clocked In**. UI: `Paid overtime: +1 Money for every 10 s a run lasts past 2:00.`
  `floor(max(0, run_seconds - 120) / 10)`, added to the run payout. Hook: `run_payout` (needs
  the run duration in `RunStats`).
- **Blurb**: `Corporate streamer on her fourth coffee. The stream is technically a meeting.`
- **Reveal**: `Sorry, I was in a meeting. ...I am always in a meeting.`

#### B10. Pump-Kin -- `pump_kin`
- **Archetype**: `Spooky-season streamer`. nod: none.
- **Palette**: hair `#FEF08A` / skin SKIN / dress `#3B0764`, hem and shoes `#F97316` /
  pumpkin `#F97316`, ribs `#C2410C`, stem `#15803D`, leaf `#22C55E` / eye EYE.
- **Recipe**:
  1. `body(sk, cx, #3B0764, #3B0764, #F97316)`. Hem trim: `detail` band y -5..-2.5 across
     the body, `#F97316`.
  2. `head(12)`, `face(Normal)`.
  3. `hair_cap(#FEF08A, 13)`, `bangs(#FEF08A, -11, 11, -32.5, 4, 2.8)`,
     `side_locks(#FEF08A, 8.0)`.
  4. Pumpkin, with `sil_front`: `oval((0,-40), 12.5, 7.0, 0)` `#F97316` (bottom -33). Ribs:
     `line [(x*0.8,-46.5),(x,-40),(x*0.8,-33.8)]` for x = -6, 0, 6, width 1.1, `#C2410C`.
     No carved face (rule 0.1.6).
  5. Stem: `sil [(-1.5,-46),(1.5,-46),(2.5,-50.5),(-0.5,-50.5)]` `#15803D`. Leaf:
     `sil_ellipse((f*3.5,-49), 3.0, 1.5, f*-25, #22C55E)`. Vine curl:
     `line [(-1,-49),(-4,-51),(-5,-48.5)]` width 0.9 `#15803D`.
- **Hat anchor**: `(0, -50)`.
- **Perk: Costume Party** (cosmetic). UI: `Cosmetic: enemies wear tiny pumpkin hats and pop
  into candy confetti.` Each enemy gets a 10 x 6 px pumpkin `oval` plus a stem drawn on its
  top. On defeat, 8 confetti rects of 3 x 2 px in `#F97316 #FEF08A #A855F7 #FFFFFF`. Hook:
  enemy render plus pop particles.
- **Blurb**: `Spooky-season streamer. Every month is October if you believe.`
- **Reveal**: `Trick or treat! I'm the treat. You're welcome.`

#### B11. Chiko-Ham -- `chiko_ham`
- **Archetype**: `Hamster hoarder`. nod: none.
- **Palette**: hood/fur `#FDBA74` / skin SKIN / outfit `#FEF3C7`, paws/shoes `#FDBA74` /
  cheeks and belly `#FFFFFF`, inner ear `#FBCFE8`, seed `#1C1917` + `#F5F5F4` / eye EYE.
- **Recipe**:
  1. `body(sk, cx, #FEF3C7, #FDBA74, #FDBA74)`. Belly: `ellipse((0,-9), 5, 5, 0, #FFFFFF)`.
  2. Ears: `sil_circle((s*9.5,-39), 4.2, #FDBA74)`, inner `circle` r 2.4 `#FBCFE8`.
  3. Hood shell: `sil_circle((0,-28.5), 14.0, #FDBA74)`.
  4. Cheek pouches: `sil_circle((s*12.8,-21.5), 4.6, #FFFFFF)`. Draw them after the hood
     shell and before the opening, so they bulge out at the jaw to `|x| = 17.4` and never
     reach the eye zone.
  5. Opening, then `face(Normal)`. Forehead stripe: `ellipse((0,-38), 1.6, 3.0, 0,
     #FFFFFF)`.
  6. Fur fringe: `bangs(#FDBA74, -10.4, 10.4, -31.0, 5, 1.4)`.
  7. Seed: `sil_ellipse((f*6,-13), 2.2, 3.4, f*20, #1C1917)` with a center `line` stripe
     `#F5F5F4`.
- **Hat anchor**: `(0, -43)`.
- **Perk: Stuffed Cheeks**. UI: `Run Money payout rounds up to the next multiple of 5.` Worth
  +0 to +4 per run. Hook: `finish_run`.
- **Blurb**: `Hamster streamer. Every snack is stored for later. Later never comes.`
- **Reveal**: `Squeak! I stuffed my cheeks with pity. It tastes like copium.`

#### B12. Speedrun-Sumi -- `speedrun_sumi`
- **Archetype**: `Any% speedrunner`. nod: none.
- **Palette**: hair `#374151` with `#22D3EE` tips / skin SKIN / hoodie `#F43F5E`, pocket
  `#E11D48`, shoes `#F8FAFC` / cap `#0EA5E9`, brim `#0284C7`, headset `#1F2937` + light
  `#22D3EE` / eye EYE.
- **Recipe**:
  1. `body(sk, cx, #F43F5E, #F43F5E, #F8FAFC)`. Pocket: `detail` rounded rect (-5,-9, 10, 4)
     `#E11D48`. Drawstrings: `line (s*2,-18)->(s*2.5,-14)` width 0.8 `#FFFFFF`.
  2. `head(12)`, `face(Normal)`.
  3. `hair_cap(#374151, 13)`, `bangs(#374151, -11, 11, -32.5, 4, 3.0)`, then dyed tips:
     `bangs(#22D3EE, -11, 11, -30.7, 4, 1.2)`. `side_locks(#374151, 5.0)`.
  4. Backwards cap, with `sil_front`: dome `arc_pts((0,-35), 12.5, 7.5, 180, 360, 12)` closed
     at y -35, `#0EA5E9`. Brim pointing back:
     `sil [(b*9,-36.5),(b*19,-37.5),(b*19,-35.5),(b*9,-34.5)]` `#0284C7`. Button: `circle((0,
     -42.5), 1.2, #0284C7)`.
  5. Headset band: `line` arc from (-13,-30) over (0,-44) to (13,-30), width 1.6, `#1F2937`.
     Cups: `sil_ellipse((s*12.8,-28), 2.6, 4.0, 0, #1F2937)` (inner edge 10.2), lights
     `circle` r 1.0 `#22D3EE`. Boom mic: `line (f*12.8,-26)->(f*7,-20.5)` width 1.0
     `#1F2937`, tip `circle((f*7,-20.5), 1.2, #1F2937)`.
- **Hat anchor**: `(0, -43)`.
- **Perk: Wrap Tech**. UI: `Crossing the screen edge gives +15% max speed for 0.5 s.` Max
  speed becomes 437 px/s for 0.5 s after each wrap. Hook: the wrap-around branch in player
  physics.
- **Blurb**: `Any% speedrunner. Has never once played a game normally.`
- **Reveal**: `Pull-skip glitch found. Frame-perfect. You're welcome, chat.`

### A-RANK (11)

#### A1. Sir Flan -- `sir_flan`
- **Archetype**: `Knight of the Custard Order`. nod: none.
- **Palette**: hair `#FEF3C7` / skin SKIN / mail `#94A3B8`, tabard `#FDE68A`, band
  `#92400E`, shoes `#64748B` / helmet `#CBD5E1`, visor `#94A3B8`, plume `#EF4444` / eye EYE.
- **Recipe**:
  1. Plume (back): `sil_ellipse((b*7.5,-46.5), 8.5, 3.6, b*15 + sin(t*3)*4, #EF4444)` and
     `sil_ellipse((b*13.5,-42.5), 4.0, 2.6, b*50, #EF4444)`.
  2. `body(sk, cx, #94A3B8, #CBD5E1, #64748B)`. Tabard:
     `detail [(-6.5,-18.5),(6.5,-18.5),(7.5,-3),(-7.5,-3)]` `#FDE68A`. Caramel band:
     `detail [(-7,-8),(7,-8),(7.4,-5),(-7.4,-5)]` `#92400E`.
  3. Helmet: `sil_circle((0,-29), 14.0, #CBD5E1)`. Crest: `line (0,-43)->(0,-37)` width 1.4
     `#94A3B8`.
  4. Face opening: `inked rounded_rect(-10,-33, 20, 13.5, r 5)` SKIN, width 1.2.
  5. `face(Normal)`. Fringe: `bangs(#FEF3C7, -9.5, 9.5, -33.0, 4, 2.2)` (ends at -30.8).
  6. Raised visor, with `sil_front`: `[(-13,-36.5),(13,-36.5),(12,-33.5),(-12,-33.5)]`
     `#94A3B8`.
  7. Shield, with `sil_front`:
     `[(f*8,-15),(f*15,-15),(f*15,-8.5),(f*11.5,-4.5),(f*8,-8.5)]` `#FDE68A`, shifted
     (0,-5) when rising. Flan emblem: `detail` trapezoid `[(f*10,-13),(f*13,-13),(f*13.6,
     -10),(f*9.4,-10)]` `#92400E`.
- **Hat anchor**: `(0, -43)`.
- **Perk: Bulwark**. UI: `When a Whale Shield breaks you stay safe for 1.6 s (was 0.8), and a
  spare shield pays +25 money (was +15).` Hook: the shield break invulnerability and the
  second-pickup bonus.
- **Blurb**: `Knight of the Custard Order. Wobbly, but never yields.`
- **Reveal**: `Sir Flan, at your service! The jiggle is part of the armor.`

#### A2. Beep-Ko -- `beep_ko`
- **Archetype**: `Hobby robot streamer`. nod: none.
- **Palette**: hair: none (visor `#F97316`) / face screen `#CFFAFE` / chassis `#E5E7EB`,
  panels `#F97316`, joints and shoes `#64748B` / lights `#FDE047 #22D3EE #A3E635` / eye EYE.
- **Recipe**:
  1. `body(sk, cx, #E5E7EB, #F97316, #64748B)`. Chest panel: `detail` rounded rect (-5,-16,
     10, 7, r 1.5) `#F97316`. Lights: `circle` r 0.9 at (-2.5,-12.5) `#FDE047`, (0,-12.5)
     `#22D3EE`, (2.5,-12.5) `#A3E635`.
  2. Antenna: `sil_line (0,-41)->(f*-2,-47)` width 1.4 `#64748B`; ball
     `sil_circle((f*-2,-48.5), 2.2, #F97316)`, which switches to `#FDE047` while
     `t % 1.0 < 0.15`.
  3. Box head (instead of `head`): `sil rounded_rect(-13,-41, 26, 24, r 5)` `#E5E7EB`. Ear
     bolts: `sil_circle((s*13.5,-29), 2.6, #F97316)`.
  4. Screen: `inked rounded_rect(-10,-35, 20, 15, r 3)` `#CFFAFE`, width 1.0.
  5. `face(Normal)`, drawn on the screen.
  6. Visor band: `detail rounded_rect(-12,-40, 24, 4, r 2)` `#F97316`.
- **Hat anchor**: `(0, -41.5)`.
- **Perk: Safe Mode**. UI: `Once per run, your first fall off the bottom reboots you with a
  spring bounce.` The first fall that would end the run relaunches the player from the bottom
  edge at spring `vy`, with ~1 s of invulnerability and a particle burst. Hook: the fall-death
  check. (Replaces the pellet perk Overclock: shooting was removed.)
- **Blurb**: `Hobby robot who learned to stream from tutorials. Beeps when happy.`
- **Reveal**: `BOOT COMPLETE. OSHI MODE: ON. Hello, operator!`

#### A3. Nocti-Fang -- `nocti_fang`
- **Archetype**: `Night-owl vampire noble`. nod: none.
- **Palette**: hair `#FAFAF9` with ring lines `#E7E5E4` / skin `#FDF2F8` / dress `#292524`,
  lace `#FFE4E6`, collar lining `#7F1D1D` / parasol `#BE123C`, ribs `#9F1239`, shaft
  `#1C1917`, bow `#BE123C` / eye `#7F1D1D`.
- **Recipe**:
  1. Collar flares (behind the head): `sil [(s*7,-19),(s*15,-31),(s*12,-18)]` `#292524`,
     inner `detail [(s*8,-19),(s*13.5,-28),(s*11.5,-18.5)]` `#7F1D1D`.
  2. `body(sk, cx, #292524, #292524, #292524)`. Hem lace: `line` along y -3 across the
     body, width 1.2, `#FFE4E6`. Bow, with `sil_front`: two triangles meeting at (0,-16) plus
     a center `circle` r 1.1, `#BE123C`.
  3. Head: `sil_circle((0,-28), 12, #FDF2F8)`. `face(Normal)`. Fang: `detail` triangle
     `[(f*0.8,-21.2),(f*1.8,-21.2),(f*1.3,-19.9)]` `#FFFFFF`.
  4. `hair_cap(#FAFAF9, 13)`, `bangs(#FAFAF9, -11, 11, -32.5, 5, 2.6)`.
  5. Ringlet drills, with `sil_front`: `oval((s*13.5,-22), 3.2, 6.5, 0)` `#FAFAF9` (inner
     edge 10.3) with 2 `line` rings across each, width 0.8, `#E7E5E4`.
  6. `extra`, the parasol. Shaft: `sil_line (f*11,-46)->(f*11,-14)` width 1.2 `#1C1917`
     (vertical at `|x| = 11`, so it never crosses the face). Canopy: `sil` top half of
     `arc_pts((f*8,-47), 15, 7, 180, 360, 14)`, closed at y -47, `#BE123C`. Ribs: `line` from
     (f*8,-54) to (f*8 ± 7.5, -47), width 0.9, `#9F1239`. Lace: zigzag `line` along the
     bottom edge, width 1.2, `#FFE4E6`. Finial: `sil_circle((f*8,-55), 1.2, #1C1917)`.
- **Hat anchor**: `(0, -41.5)`. A cosmetic hat sits under the canopy. That is fine and funny.
- **Perk: Parasol Drift**. UI: `The parasol slows every drop: max fall speed 720 px/s (was
  950).` Hook: `TERMINAL_VY` (new `Tuning.terminal_vy`).
- **Blurb**: `Vampire noble who streams only at night. The parasol is for the studio lights.`
- **Reveal**: `Ara, a summons in broad daylight? How bold. I approve.`

#### A4. Wisp-Boo -- `wisp_boo`
- **Archetype**: `Shy sheet ghost`. nod: none.
- **Palette**: hair `#C4B5FD` / skin SKIN / sheet `#F8FAFC`, hem shade `#E0E7FF` / bow
  `#F472B6` / eye EYE.
- **Recipe** (no `body()`, no feet). Offset every y by `-1.5 + sin(t*3)*1.0` so she floats.
  1. Wisp: `sil_ellipse((b*11, -8 + sin(t*4)), 5.5, 3.2, b*-25, #F8FAFC)`.
  2. Sheet:
     `sil [(-10,-19),(10,-19),(12.5,-11),(13,-3),(9.5,-5),(6.5,-1),(3,-4.5),(0,-0.5),(-3,-4.5),(-6.5,-1),(-9.5,-5),(-13,-3),(-12.5,-11)]`
     `#F8FAFC`. Add `sin(t*5 + x*0.4)*0.8` to the y of each hem point. Hem shade: a `line`
     following the hem 1 px higher, width 1.2, `#E0E7FF`.
  3. Sleeve nubs: `sil_ellipse((s*12,-13), 2.5, 3.5, s*30, #F8FAFC)`. When rising, use
     y -17 and `rot s*60`.
  4. Hood: `sil_circle((0,-29), 14.2, #F8FAFC)`. Floppy tip:
     `sil [(-3,-42),(3,-42.5),(b*6,-48)]` `#F8FAFC`.
  5. Opening, then `face(Normal)`.
  6. Hair: an `arc_pts((0,-27), 11, 10.6, 200, 340, 14)` `detail` in `#C4B5FD`, then
     `bangs(#C4B5FD, -10.4, 10.4, -31.0, 4, 1.4)`.
  7. Bow, with `sil_front`: two triangles around (f*-9,-38) plus a center `circle` r 1.0,
     `#F472B6`.
- **Hat anchor**: `(0, -43)`.
- **Perk: Boo-Through**. UI: `Salt Clouds can't hurt you. You drift right through them
  (stomps still work).` Side and bottom contact with a Salt Cloud is ignored; stomping from
  above still pops it. Hook: the enemy collision filter by kind.
- **Blurb**: `Shy ghost who haunts the chat. Says boo, means hi.`
- **Reveal**: `B-boo! ...Did I scare you? Please say yes.`

#### A5. Kunai-Kiko -- `kunai_kiko`
- **Archetype**: `Lurker ninja`. nod: none. No forehead plate (too close to a famous one).
- **Palette**: hair `#1F2937` / skin SKIN / outfit `#0F766E`, belt `#134E4A`, shoes `#1F2937`
  / scarf and headband `#EF4444` / eye EYE.
- **Recipe**:
  1. Scarf streamers (back), with `w1 = sin(t*9)*2` and `w2 = sin(t*9 + 1.3)*2` (add +6 to y
     when rising): `sil [(b*6,-19),(b*20,-22+w1),(b*22,-18.5+w1),(b*7,-16)]` and
     `sil [(b*6,-17),(b*17,-13+w2),(b*18.5,-10+w2),(b*6.5,-14.5)]`, both `#EF4444`.
  2. Ponytail: `sil_ellipse((b*8,-45), 3.2, 6.5, b*35, #1F2937)`, tie
     `circle((b*5,-41), 1.5, #EF4444)`.
  3. `body(sk, cx, #0F766E, #0F766E, #1F2937)`. Belt:
     `detail [(-9.6,-9),(9.6,-9),(9.8,-6.5),(-9.8,-6.5)]` `#134E4A`. Neck wrap, with
     `sil_front`: rounded rect (-9,-20, 18, 4.5, r 2) `#EF4444`.
  4. `head(12)`, `face(Normal)`. Mask (after `face`): `detail
     [(-10.5,-23.2),(10.5,-23.2),(9,-18.5),(-9,-18.5)]` `#0F766E`.
  5. `hair_cap(#1F2937, 13)`. Headband: `detail
     [(-12.6,-35),(12.6,-35),(12.9,-32.8),(-12.9,-32.8)]` `#EF4444`. Knot tails:
     `sil [(b*12,-35),(b*17,-38),(b*16.5,-34)]` and `sil [(b*12,-34),(b*17,-31),(b*15,-30)]`
     `#EF4444`. Then `bangs(#1F2937, -11, 11, -32.5, 3, 3.0)`.
- **Hat anchor**: `(0, -41)`.
- **Perk: Substitution**. UI: `25% chance to dodge an enemy hit: poof, a log takes it. 0.6 s
  of safety.` Rolled before the Whale Shield is consumed. On success: a `#92400E` log
  `sil_ellipse` of 8 x 4 falls from the hit spot, 8 white puff circles appear, and the player
  gets 0.6 s of invulnerability. Use the game's seeded RNG. Hook: the enemy-hit handler.
- **Blurb**: `Part-time ninja, full-time lurker. Was in your chat the whole time.`
- **Reveal**: `You saw nothing. ...Okay, you saw me. Hi.`

#### A6. Coralie -- `coralie`
- **Archetype**: `Mermaid who took a wrong waterfall`. nod: none.
- **Palette**: hair `#FB7185` / skin SKIN / top `#FDE68A`, tail `#06B6D4`, scales `#0E7490`,
  fin `#67E8F9` / starfish `#F59E0B`, pearls `#FFFFFF` / eye `#0E7490`.
- **Recipe** (no `body()`):
  1. Hair curtain (behind): `sil_circle` `#FB7185` at (s*13,-30) r 5, (s*14,-23) r 4.5,
     (s*13,-16.5) r 4.
  2. Fin with `flip = sin(t*6)*1.5`: `sil [(b*8,-2),(b*16,-6+flip),(b*14,0)]` and
     `sil [(b*8,-2),(b*15,2+flip),(b*10.5,2.5)]`, both `#67E8F9`.
  3. Tail: `sil_ellipse((b*2,-6), 9.0, 6.5, b*-20, #06B6D4)`. Scales: 3 short `line` arcs,
     width 0.9, `#0E7490`.
  4. Top: `sil [(-7,-18.5),(7,-18.5),(9,-11),(-9,-11)]` `#FDE68A`. Arms: the same ellipses as
     `body()` uses (same rising positions), `#FDE68A`. Pearls: `circle` r 0.9 `#FFFFFF` at
     (-3,-18), (0,-17.3), (3,-18).
  5. `head(12)`, `face(Normal)`.
  6. `hair_cap(#FB7185, 13)`, `bangs(#FB7185, -11, 11, -32.5, 4, 3.0)`.
  7. Starfish, with `sil_front`: a 5-point star polygon centered at (f*-8,-37), outer r 3.2,
     inner r 1.4, `#F59E0B`.
- **Hat anchor**: `(0, -41)`.
- **Perk: Riptide**. UI: `Bounces off Conveyor Sliders go 15% higher.` Moving-pad bounce
  `vy = -782.8` (normal pads stay at -730). Hook: the per-platform-kind bounce velocity.
- **Blurb**: `Mermaid streamer who swam up the wrong waterfall. Staying anyway.`
- **Reveal**: `Splash! Sorry, I'm still a little wet. Is that okay on stream?`

#### A7. Oni-Giri -- `oni_giri`
- **Archetype**: `Gentle oni with a rice ball`. nod: none.
- **Palette**: hair `#1D4ED8` / skin SKIN / haori `#DC2626`, collar `#FEF3C7`, obi `#1C1917`,
  shoes `#92400E` / horns `#FEF3C7` with `#FCD34D` base, rice ball `#FFFFFF`, nori `#1C1917`
  / eye EYE.
- **Recipe**:
  1. `body(sk, cx, #DC2626, #DC2626, #92400E)`. Collar: `line
     [(-5,-18.5),(0,-12),(5,-18.5)]` width 2.0 `#FEF3C7`. Obi: `detail` band y -10..-7.5
     `#1C1917`.
  2. Rice ball at `H + (f*2, 0)` = `(hx, hy)`: `sil [(hx,hy-6),(hx+5,hy+3),(hx-5,hy+3)]`
     `#FFFFFF`. Nori: `detail [(hx-3.2,hy+0.5),(hx+3.2,hy+0.5),(hx+3.6,hy+3),(hx-3.6,hy+3)]`
     `#1C1917`.
  3. Messy tufts (back): `sil [(b*8,-38),(b*14,-41),(b*11.5,-35)]` and
     `sil [(b*11,-34),(b*16,-33),(b*12.5,-30.5)]` `#1D4ED8`.
  4. `head(12)`, `face(Normal)`, plus the same fang as Nocti-Fang.
  5. `hair_cap(#1D4ED8, 13)`, `bangs(#1D4ED8, -11, 11, -32.5, 4, 3.0)`.
  6. Stubby horns, with `sil_front`: `[(s*3,-39),(s*7.5,-39.5),(s*5.5,-46)]` `#FEF3C7`, base
     `line` width 1.0 `#FCD34D`.
- **Hat anchor**: `(0, -41.5)`.
- **Perk: Big Stomp**. UI: `Stomping an enemy bounces you 25% higher.` `STOMP_VY` goes from
  -820 to `-916.8`. Hook: `Tuning.stomp_vy`.
- **Blurb**: `Gentle oni who traded her club for a rice ball. Still hits hard.`
- **Reveal**: `Oni-Giri, reporting! Want half? ...No take-backs.`

#### A8. Dr. Fizz -- `dr_fizz`
- **Archetype**: `Patch-notes mad scientist`. nod: none.
- **Palette**: hair `#A3E635` / skin SKIN / coat `#F8FAFC`, shirt `#6366F1`, shoes `#1F2937`
  / goggles `#F59E0B` + glare `#FDE68A` + strap `#78350F`, flask `#CFFAFE`, liquid `#A3E635`
  / eye EYE.
- **Recipe**:
  1. Coat tails (back): `sil [(-10,-12),(10,-12),(13.5,-1),(-13.5,-1)]` `#F8FAFC`.
  2. `body(sk, cx, #6366F1, #F8FAFC, #1F2937)`. Coat fronts:
     `detail [(-7,-18.5),(-2,-18.5),(-3,-2.5),(-8.5,-2.5),(-10,-5),(-9,-15)]` and its mirror,
     `#F8FAFC`. Pen: `line (-6,-14)->(-6,-11)` width 1.0 `#EF4444`.
  3. Flask at `H = (hx, hy)`:
     `sil [(hx-1.5,hy-7),(hx+1.5,hy-7),(hx+1.5,hy-4),(hx+4.5,hy+1.5),(hx-4.5,hy+1.5),(hx-1.5,hy-4)]`
     `#CFFAFE`. Liquid: `detail` lower band `#A3E635`. `extra` bubbles: 3 `ring`s, r 1.0 to
     1.6, rising 8 px from the flask mouth over a 0.9 s loop, `#A3E635`.
  4. Wild spikes (before `head`), `sil` `#A3E635`: `[(-13,-30),(-17,-36),(-11,-37)]`,
     `[(-9,-39),(-10,-46),(-4,-41)]`, `[(-2,-41),(2,-48),(4,-41)]`,
     `[(5,-40),(11,-46),(10,-38)]`, `[(11,-36),(17,-37),(13,-30)]`.
  5. `head(12)`, `face(Normal)`.
  6. `hair_cap(#A3E635, 13)`, `bangs(#A3E635, -11, 11, -32.5, 5, 2.6)`.
  7. Goggles: strap `line (-12.5,-35)->(12.5,-35)` width 1.6 `#78350F`; lenses, with
     `sil_front`, `oval((s*4.5,-35.5), 3.0, 3.0, 0)` `#F59E0B` (bottom -32.5); glare
     `circle((s*4.5 - 0.8, -36.3), 1.2, #FDE68A)`.
- **Hat anchor**: `(0, -44)`.
- **Perk: Hotfix**. UI: `Lag Spikes spin 40% slower and their hitbox is 25% smaller.`
  Hook: Lag Spike spin rate and hit rect. (Lag Spikes are dodge-only since shooting was removed.)
- **Blurb**: `Mad scientist of the patch notes. Every bug is a feature until she fixes it.`
- **Reveal**: `Eureka! The experiment worked! ...Which experiment? Yes.`

#### A9. Riff-Rin -- `riff_rin`
- **Archetype**: `One-song punk guitarist`. nod: none.
- **Palette**: hair `#06B6D4` / skin SKIN / jacket `#3F3F46`, studs `#E5E7EB`, plaid
  `#7C3AED` + `#C4B5FD`, shoes `#1C1917` / guitar `#EF4444`, pickguard `#FFFFFF`, neck
  `#78350F`, headstock `#1C1917` / eye EYE.
- **Recipe**:
  1. Guitar (behind everything): neck `sil_line (f*10,-9)->(b*15,-45)` width 2.4 `#78350F`;
     headstock `sil [(b*13.5,-44),(b*17,-48.5),(b*19,-47),(b*16.5,-43)]` `#1C1917`; body
     `sil_circle((f*11,-6.5), 5.0, #EF4444)` and `sil_circle((f*12.5,-11.5), 3.8, #EF4444)`;
     pickguard `circle((f*12.5,-6), 1.8, #FFFFFF)`.
  2. `body(sk, cx, #3F3F46, #3F3F46, #1C1917)`. Studs: `circle` r 0.8 `#E5E7EB` at (s*6,-17)
     and (s*3,-16.5). Plaid skirt:
     `detail [(-9.4,-8),(9.4,-8),(10,-5),(8.5,-2.5),(-8.5,-2.5),(-10,-5)]` `#7C3AED`, plus
     one `line` across and one down, width 0.8, `#C4B5FD`.
  3. Spikes (before `head`), `sil` `#06B6D4`: `[(-6,-39),(-3,-46),(0,-40)]`,
     `[(0,-40),(3.5,-47),(6,-39.5)]`, `[(6,-39),(11,-43),(10.5,-36)]`.
  4. `head(12)`. `face(Smug)` when rising, else `face(Normal)`.
  5. `hair_cap(#06B6D4, 13)`. Side swoop, with `sil_front`:
     `[(f*-11,-33),(f*12.5,-35),(f*13.5,-30),(f*9.5,-30.5)]` `#06B6D4` (lowest point -30).
- **Hat anchor**: `(0, -44)`.
- **Perk: Crowd Surf**. UI: `Hop-Boo Springs launch you 15% higher.` Spring `vy = -1351.2`
  (Zipline unchanged). Hook: `Tuning.spring_vy`.
- **Blurb**: `Garage-band guitarist with exactly one song. It slaps every time.`
- **Reveal**: `One, two, one two three four! ...That's the whole song. Thank you!`

#### A10. Lotl-Lulu -- `lotl_lulu`
- **Archetype**: `Always-smiling axolotl`. nod: none.
- **Palette**: hair `#FBCFE8` / skin SKIN / dress `#A5F3FC`, shoes `#F9A8D4` / gills `#EC4899`
  + inner `#F9A8D4`, tail `#FBCFE8` / eye EYE.
- **Recipe**:
  1. Tail: `sil_ellipse((b*12,-7), 7.5, 3.5, b*-15 + sin(t*4)*8, #FBCFE8)`, ridge `line` along
     its top, width 1.0, `#F9A8D4`.
  2. `body(sk, cx, #A5F3FC, #A5F3FC, #F9A8D4)`. Bubbles: `circle` r 1.0 `#FFFFFF` at (-4,-12)
     and (4,-7).
  3. Gill fronds (before `head`), 3 per side: `sil_line` width 2.6 `#EC4899` from
     (s*11,-31) to (s*18,-37), from (s*12,-28) to (s*19.5,-28.5), and from (s*11,-25) to
     (s*18,-20); end bulbs `sil_circle(tip, 1.8, #EC4899)`; inner `line` width 1.0
     `#F9A8D4`. Tips wiggle by `sin(t*5 + i)*0.8` in y.
  4. `head(12)`, `face(Normal)`.
  5. `hair_cap(#FBCFE8, 13)`, `bangs(#FBCFE8, -11, 11, -32.5, 3, 3.0)`,
     `side_locks(#FBCFE8, 6.0)`.
- **Hat anchor**: `(0, -41)`.
- **Perk: Regenerate**. UI: `Once per run, a broken Whale Shield grows back after 20 s.` The
  aura fades back in over 0.5 s with a pink shimmer. Hook: shield state plus a run timer.
- **Blurb**: `Axolotl streamer who smiles through everything. Literally can't stop.`
- **Reveal**: `Blub blub! I'm here! I'm small! I regenerate! Hi!`

#### A11. Professor Hoo -- `professor_hoo`
- **Archetype**: `Night-shift owl professor`. nod: none.
- **Palette**: hair `#FEF3C7` / skin SKIN / shirt `#F5F5F4`, wing cape `#B45309` with tips
  `#FDE68A`, bow tie `#7C2D12`, shoes `#78350F` / board `#1C1917`, tassel `#FACC15`, book
  `#1E3A8A` + pages `#FEF3C7`, glasses `#78350F` / eye `#92400E`.
- **Recipe**:
  1. Wing cape: `sil [(-11,-19.5),(11,-19.5),(14.5,-5),(10,-2),(0,-4),(-10,-2),(-14.5,-5)]`
     `#B45309`, plus 3 `detail` feather-tip triangles along the bottom, `#FDE68A`.
  2. `body(sk, cx, #F5F5F4, #B45309, #78350F)`. Bow tie: two `detail` triangles meeting at
     (0,-17), `#7C2D12`.
  3. Book at `H`: `sil` rounded rect 7 x 5.5, r 1, `#1E3A8A`; page edge `detail` strip
     `#FEF3C7`.
  4. Ear tufts: `sil [(s*7,-39),(s*13.5,-46),(s*12.5,-36)]` `#B45309`.
  5. `head(12)`, `face(Normal)`. Glasses: `ring(oval((ex,-26.5), 3.0, 3.2, 0), 0.9,
     #78350F)` around each eye, where `ex` is the eye's x including the facing shift; bridge
     `line` between them at y -27, width 0.9.
  6. `hair_cap(#FEF3C7, 13)`, `bangs(#FEF3C7, -11, 11, -32.5, 4, 2.6)`,
     `side_locks(#FEF3C7, 4.0)`.
  7. Mortarboard, with `sil_front`: skull cap `[(-8,-40),(8,-40),(8,-36),(-8,-36)]` and board
     `[(-14,-41),(0,-44.5),(14,-41),(0,-38)]`, both `#1C1917`. Tassel: `line
     [(0,-41.5),(f*-10,-41),(f*-11,-35 + sin(t*4))]` width 1.0 `#FACC15`, end
     `sil_circle(r 1.1)`.
- **Hat anchor**: `(0, -45)`.
- **Perk: Early Bird**. UI: `Every run starts with a free 0.8 s Echo Halo lift.` A Halo power
  with `total = 0.8` starts on spawn (about 57 to 60 m). Hook: the existing Halo flight.
- **Blurb**: `Owl professor. Lectures at 3 AM, calls it an early start.`
- **Reveal**: `Class is in session! Today's topic: you, pulling me. Excellent work.`

### S-RANK (7)

S perks are flavorful sidegrades: none is required to climb, and each is comparable to
Twin-Wan's or Shore-Echo's.

#### S1. Yuzu-Tail -- `yuzu_tail`
- **Archetype**: `Three-tailed shrine fox`. nod: none (folklore, not a franchise). Never
  use the onomatopoeia "kon" in copy; it is one streamer's catchphrase.
- **Palette**: hair, ears and tails `#FCD34D`, tail tips and inner ears `#FFFBEB`, ear tips
  `#EA580C` / skin SKIN / top `#FFFFFF`, hakama `#EA580C`, cords `#EF4444`, shoes `#78350F` /
  foxfire `#A5F3FC` / eye EYE.
- **Recipe**:
  1. Three tails: for `i, a in [(0,-75), (1,-40), (2,-5)]`, set
     `a' = a + sin(t*3 + i)*5`, `dir = (cos a', sin a')` with x multiplied by `b`, and
     `c = (b*6, -6) + dir*7`. Draw `sil_ellipse(c, 9.0, 4.2, angle of dir, #FCD34D)` and the
     tip `ellipse(c + dir*6.5, 3.0, 3.0, 0, #FFFBEB)`. The outermost reach is `|x| = 22`.
  2. `body(sk, cx, #FFFFFF, #FFFFFF, #78350F)`. Hakama:
     `detail [(-9.4,-10.5),(9.4,-10.5),(10,-5),(8.5,-2.5),(-8.5,-2.5),(-10,-5)]` `#EA580C`.
     Collar: `line [(-4,-18.5),(0,-14),(4,-18.5)]` width 1.4 `#EF4444`. Wide sleeves over the
     arm nubs: `sil_ellipse((s*11,-12), 3.6, 4.6, 0, #FFFFFF)` (at (s*12,-17) when rising),
     cuff `line` width 1.0 `#EF4444`.
  3. Splayed ears: `sil [(s*4,-37.5),(s*15,-50),(s*13.5,-33)]` `#FCD34D`, inner
     `detail [(s*6.5,-37.5),(s*13.5,-46.5),(s*12,-36)]` `#FFFBEB`, tip
     `detail [(s*12.8,-47.6),(s*15,-50),(s*14.6,-46.5)]` `#EA580C`. They splay outward, unlike
     Gold-Sprint's upright ears.
  4. `head(12)`, `face(Normal)`.
  5. `hair_cap(#FCD34D, 13)`, `bangs(#FCD34D, -11, 11, -32.5, 5, 2.8)`,
     `side_locks(#FCD34D, 10.0)` with ribbon ties `detail` rect 2 x 1.6 at (s*11,-18)
     `#EF4444`.
  6. `extra` foxfire: two wisps, `sil_ellipse(r 2.0 x 3.0)` `#A5F3FC` with an inner
     `#FFFFFF` dot, at (b*17,-40) and (f*16,-46), bobbing ±1.5 with offset phases.
- **Hat anchor**: `(0, -41)`.
- **Perk: Foxfire**. UI: `Your foxfire pops a Slime or Salt Cloud you pass within 40 px,
  once every 8 s.` Counts as a stomp pop (same money and chat event, no bounce). The two
  `extra` wisps dim while recharging. Hook: enemy update + a perk timer.
- **Blurb**: `Shrine fox who answers every prayer with a stream schedule.`
- **Reveal**: `Your offering was accepted! ...Next time, bring fried tofu.`

#### S2. Jade-Hime -- `jade_hime`
- **Archetype**: `Hoarding dragon princess`. nod: none.
- **Palette**: hair `#059669` / skin SKIN / dress `#FEF3C7`, trim `#059669`, buttons `#FACC15`
  / horns `#FDE68A` + ridge `#D97706`, wings `#10B981` + bones `#064E3B`, tail `#059669` with
  fin `#FDE68A` / eye `#064E3B`.
- **Recipe**:
  1. Wings, rotated about `(s*7,-20)` by `sin(t*3)*4`, or -12 deg when rising:
     `sil [(s*7,-20),(s*18,-30),(s*21,-22),(s*17,-14)]` `#10B981`. Bones: `line` from
     (s*7,-20) to each of the other 3 corners, widths 1.4 / 1.0 / 1.0, `#064E3B`.
  2. Tail: `sil [(b*6,-6),(b*8,-10),(b*17,-6),(b*21,-1),(b*15,-2.5)]` `#059669`, fin
     `sil [(b*18,-4),(b*23,-5.5),(b*21,0)]` `#FDE68A` (clamp `|x|` to 22 if needed).
  3. Back hair: `sil_ellipse((b*6,-20), 8, 12, b*12, #059669)`.
  4. `body(sk, cx, #FEF3C7, #FEF3C7, #059669)`. Trim: `line (0,-18)->(0,-3)` width 1.4
     `#059669`; collar `detail` rounded rect (-5,-19, 10, 2.5) `#059669`; buttons `circle` r
     0.9 `#FACC15` at (1.8,-14) and (1.8,-9).
  5. Horns leaning to the back, `sil` `[(s*3.5,-38.5),(s*8.5,-39),(s*8 + b*4,-51)]`
     `#FDE68A`, ridge `line` width 0.8 `#D97706`.
  6. `head(12)`, `face(Normal)`.
  7. `hair_cap(#059669, 13)`, `bangs(#059669, -11, 11, -32.5, 4, 3.0)`,
     `side_locks(#059669, 10.0)`.
  8. Hairpin, with `sil_front`: diamond `[(f*-9,-39.5),(f*-7.5,-37),(f*-9,-34.5),(f*-10.5,
     -37)]` `#FACC15` with a center `circle` r 0.8 `#10B981`.
- **Hat anchor**: `(0, -41)`.
- **Perk: Hoard Sense**. UI: `Power-ups spawn 25% more often.` The per-band power-up chance
  is multiplied by 1.25 (3% becomes 3.75%, 4% becomes 5%). Hook: the generator's power-up
  roll.
- **Blurb**: `Dragon princess who hoards gacha pulls instead of gold. Same thing.`
- **Reveal**: `Kneel, mortal! ...Okay, you can get up. Did you bring snacks?`

#### S3. Cosmo-Pon -- `cosmo_pon`
- **Archetype**: `Astronaut streaming from orbit`. nod: none.
- **Palette**: hair `#5EEAD4` / skin SKIN / suit `#F8FAFC`, stripe `#3B82F6`, patch `#F97316`,
  boots `#94A3B8`, neck ring `#CBD5E1` / bubble `#E0F2FE` rim + `#BAE6FD` at alpha 0.16,
  jetpack `#94A3B8` + `#64748B`, flame `#FDE047` + `#F97316`, beacon `#F43F5E` / eye EYE.
- **Recipe**:
  1. Jetpack: `sil rounded_rect` 7 x 12 centered at (b*10.5,-16), r 2, `#94A3B8`; nozzle
     `sil [(b*9,-10),(b*12,-10),(b*12.5,-8),(b*8.5,-8)]` `#64748B`. When rising, flame
     `sil [(b*9,-8),(b*12,-8),(b*10.5, -1.5 + sin(t*40)*1)]` `#FDE047` with an inner
     `detail` `#F97316`.
  2. `body(sk, cx, #F8FAFC, #F8FAFC, #94A3B8)`. Stripe: `detail` band y -15..-13 `#3B82F6`.
     Patch: `circle((f*-4,-9.5), 2.0, #F97316)` with a `circle` r 0.6 `#FFFFFF`.
  3. Neck ring: `sil rounded_rect(-11,-19.5, 22, 3.5, r 1.5)` `#CBD5E1`.
  4. `head(12)`, `face(Normal)`.
  5. `hair_cap(#5EEAD4, 13)`, `bangs(#5EEAD4, -11, 11, -32.5, 4, 2.6)`,
     `side_locks(#5EEAD4, 4.0)`.
  6. `extra` bubble (never `sil`): `ring(oval((0,-28.5), 16.5, 16.0, 0), 3.2, INK)`, then
     `ring(same, 1.6, #E0F2FE)`, then `detail(same, alpha(#BAE6FD, 0.16))`. Glare:
     `line(arc_pts((0,-28.5), 13, 12.5, 200, 250, 6), 1.6, alpha(#FFFFFF, 0.8))`, which stays
     above y -32.
  7. `extra` antenna: `line (f*-9,-42)->(f*-11,-49)` width 1.2 `#64748B`; beacon
     `circle((f*-11,-50), 1.6, #F43F5E)`, alpha `0.5 + 0.5*sin(t*4)`.
- **Hat anchor**: `(0, -45.5)`.
- **Perk: Moonwalk**. UI: `Low gravity: every jump, spring and stomp floats about 5% higher.`
  Gravity goes from 1750 to `1662.5` (normal apex 160 px, still above the 136 px max gap).
  Hook: `Tuning.gravity` (new field).
- **Blurb**: `Astronaut who livestreams from orbit. The ping is astronomical.`
- **Reveal**: `Mission control, we have an oshi! Touchdown confirmed!`

#### S4. Vela-Vex -- `vela_vex`
- **Archetype**: `Overlord of a very small realm`. nod: none. Indigo hair and bone horns on
  purpose, so no pink-haired small demon look.
- **Palette**: hair `#4338CA` / skin SKIN / outfit and cape `#27272A`, lining and belt
  `#DC2626`, buckle `#FACC15`, shoes `#18181B` / horns `#E7E5E4` + ridges `#A8A29E`, spade
  `#DC2626` / eye `#7F1D1D`.
- **Recipe**:
  1. Cape: `sil [(-9,-19),(9,-19),(16,-2),(0,-4),(-16,-2)]` `#27272A`; lining
     `detail [(-7,-17),(7,-17),(13,-4),(0,-5.5),(-13,-4)]` `#DC2626`.
  2. Spade tail: `sil_line [(b*8,-5),(b*14,-3),(b*17,-8),(b*16,-13)]` width 1.6 `#27272A`;
     spade `sil [(b*16,-17.5),(b*18.5,-13.5),(b*16,-11.5),(b*13.5,-13.5)]` `#DC2626`. The
     whole tail swishes by `sin(t*3)*1.5` in y.
  3. Collar spikes: `sil [(s*6,-19),(s*14,-30),(s*11,-17)]` `#27272A`, inner
     `detail [(s*7.5,-19),(s*12.5,-27),(s*10.5,-18)]` `#DC2626`.
  4. `body(sk, cx, #27272A, #27272A, #18181B)`. Belt: `detail` band y -10..-8 `#DC2626`,
     buckle `detail` rect 2.4 x 2.4 `#FACC15`.
  5. Ram horns: `sil_line [(s*6,-38),(s*11,-42),(s*15.5,-39.5),(s*16,-34.5),(s*13,-32.5),(s*12,-35)]`
     width 3.4 `#E7E5E4`, ridges: 2 short `line`s across the horn, width 0.8, `#A8A29E`.
  6. `head(12)`. `face(Smug)` when rising, else `face(Normal)`. Fang as for Nocti-Fang.
  7. `hair_cap(#4338CA, 13)`, `bangs(#4338CA, -11, 11, -32.5, 3, 3.0)`,
     `side_locks(#4338CA, 9.0)`.
- **Hat anchor**: `(0, -41)`.
- **Perk: Bow Before Me**. UI: `Lag Spikes bow to you: stomp them from above (+12 money).
  Stomps bounce 10% higher.` A Lag Spike counts as stompable when the player lands on it from
  above; side contact still hurts. Stomp `vy = -860`. Hook: the stompable flag per enemy kind
  and `Tuning.stomp_vy`.
- **Blurb**: `Overlord of a very small realm (her chat). Rules with an iron fist and a soft mod list.`
- **Reveal**: `At last, a worthy summoner! Kneel. ...Kneeling is optional.`

#### S5. Stella-Pop -- `stella_pop`
- **Archetype**: `Center-stage idol`. nod: none. One side ponytail, warm fuchsia, so no
  teal twin-tails.
- **Palette**: hair `#E879F9` / skin SKIN / dress `#FFFFFF`, skirt `#F0ABFC`, scallops
  `#F5D0FE`, shoes `#E879F9` / star clip `#FACC15`, bow `#FFFFFF` + knot `#E879F9`, mic
  `#1F2937` + head `#CBD5E1` + grille `#94A3B8`, sparkles `#FEF08A` / eye `#701A75`.
- **Recipe**:
  1. Side ponytail (back side): `sil_ellipse((b*13,-30), 6.5, 12, b*-18 + sin(t*3)*5,
     #E879F9)` and the curl `sil_ellipse((b*16,-18), 4.5, 6.5, b*-35, #E879F9)`.
  2. `body(sk, cx, #FFFFFF, #FFFFFF, #E879F9)`. Skirt:
     `detail [(-9.4,-9),(9.4,-9),(11.5,-3),(-11.5,-3)]` `#F0ABFC`; scallops `circle` r 1.6
     `#F5D0FE` at x -7.5, -2.5, 2.5, 7.5, y -3.5. Chest bow: two `detail` triangles at (0,-16),
     `#E879F9`.
  3. Mic: `sil_line H -> H + (f*-2,-6.5)` width 1.6 `#1F2937`; head `sil_circle(top, 2.4,
     #CBD5E1)` with a grille `ring` r 1.6, width 0.7, `#94A3B8`. When rising, the mic head sits
     at (f*11.5,-24), which keeps `|x| >= 9`.
  4. `head(12)`, `face(Normal)`.
  5. `hair_cap(#E879F9, 13)`, `bangs(#E879F9, -11, 11, -32.5, 5, 2.6)`,
     `side_locks(#E879F9, 6.0)`.
  6. Star clip on the ponytail root, with `sil_front`: 5-point star centered at (b*10,-38),
     outer r 4.0, inner r 1.8, `#FACC15`.
  7. Top bow, with `sil_front`: loops `[(0,-41),(-7,-45.5),(-6.5,-37.5)]` and its mirror,
     `#FFFFFF`; knot `sil_circle((0,-41), 1.6, #E879F9)`.
  8. `extra` sparkles: two drawn 4-point stars (8 vertices, outer r 2.4, inner r 0.8) at
     (f*15,-44) and (b*18,-48), alpha `0.4 + 0.6*abs(sin(t*3 + k))`, `#FEF08A`.
- **Hat anchor**: `(0, -45)`.
- **Perk: Encore**. UI: `Every 500 m, fans superchat +10 money. Your Live Viewers count
  doubles.` +10 money at 500, 1000, 1500, ... m, added to the run payout and announced with
  one danmaku superchat line: `ENCORE! ENCORE!`. The viewer HUD shows x2 (cosmetic). Hook:
  the milestone events, `run_payout` and danmaku.
- **Blurb**: `Top-of-the-chart idol. Her mic is real, her stage fright is not.`
- **Reveal**: `Stella-Pop, debuting at center! Lights, please! ...Brighter!`

#### S6. Kuji-Ra -- `kuji_ra`
- **Archetype**: `Narwhal-hood gacha whale`. nod: none. Periwinkle narwhal plus a tusk, on
  purpose, so no blue-and-white sea-predator hoodie look.
- **Palette**: fringe `#FDE68A` / skin SKIN / hood and onesie `#A5B4FC`, spots `#818CF8`,
  belly `#EEF2FF`, pleats `#C7D2FE`, fins and shoes `#818CF8` / tusk `#FEF3C7` + spiral
  `#D6B48A`, coin `#FACC15` + rim `#D97706` / eye `#1E3A8A`.
- **Recipe**:
  1. Fluke: stalk `sil_ellipse((b*11,-9), 5, 3, b*-30, #A5B4FC)`; fluke halves
     `sil [(b*14,-12),(b*21,-17),(b*18.5,-11.5)]` and `sil [(b*14,-12),(b*21,-7.5),(b*17,-7)]`
     `#A5B4FC`. Sway by `sin(t*3)*1.2` in y.
  2. `body(sk, cx, #A5B4FC, #A5B4FC, #818CF8)`. Belly: `ellipse((0,-9.5), 6.5, 6.0, 0,
     #EEF2FF)` with 3 horizontal `line`s, width 0.7, `#C7D2FE`. Coin necklace:
     `circle((0,-16.8), 1.8, #FACC15)` and `ring` r 1.8, width 0.6, `#D97706`.
  3. Tusk (before the hood, so the hood covers its base):
     `sil [(f*-2,-40),(f*2.2,-40.5),(f*8,-57.5)]` `#FEF3C7`; spiral: 3 short diagonal `line`s,
     width 0.8, `#D6B48A`.
  4. Hood: `sil_ellipse((0,-29.5), 15, 14.5, 0, #A5B4FC)`. Fins:
     `sil_ellipse((s*15.5,-24), 2.4, 4.6, s*35, #818CF8)`. Spots: `circle` r 1.3 `#818CF8` at
     (s*9,-39) and (-12.5,-35).
  5. Opening at center (0,-26), rx 11, ry 10.4. Then `face(Normal)`.
  6. Fringe: an `arc_pts((0,-27), 11, 10.4, 200, 340, 14)` `detail` `#FDE68A`, then
     `bangs(#FDE68A, -10.4, 10.4, -31.0, 4, 1.4)`.
- **Hat anchor**: `(0, -44)` (the tusk pokes through the hat, which is intended).
- **Perk: Deep Pockets**. UI: `Whale Shields absorb 2 hits (the aura cracks after the
  first).` Picking up a Whale Shield while cracked refills it to 2; picking one up at 2 hits
  pays the normal +15 money. The cracked aura shows 3 short dark crack `line`s on the ring.
  Hook: a shield hit counter.
- **Blurb**: `A true whale. Has never seen pity because she never stops pulling.`
- **Reveal**: `Did someone say ten-pull? I brought my whole wallet!`

#### S7. Hazel-Hex -- `hazel_hex`
- **Archetype**: `Copium-brewing hedge witch`. nod: none.
- **Palette**: hair `#C2410C` / skin SKIN / robe `#7E22CE`, capelet `#581C87`, trim and clasp
  `#FACC15`, shoes `#3B0764` / hat `#581C87`, band `#FACC15`, moon `#FEF08A`, broom handle
  `#92400E`, bristles `#FCD34D`, binding `#B45309` / eye `#14532D`.
- **Recipe**:
  1. Broom (behind): handle `sil_line (f*10,-26)->(b*12,-3)` width 2.0 `#92400E`; bristles
     `sil [(b*10,-5),(b*14,-6),(b*19,1),(b*12,2)]` `#FCD34D`; binding `line` across the top
     of the bristles, width 1.4, `#B45309`.
  2. Back hair: `sil_ellipse((0,-22), 13.5, 11, 0, #C2410C)`.
  3. `body(sk, cx, #7E22CE, #7E22CE, #3B0764)`. Capelet:
     `sil [(-9,-19.5),(9,-19.5),(12,-12),(-12,-12)]` `#581C87`, trim `line` at y -12, width
     1.2, `#FACC15`; clasp `circle((0,-18), 1.4, #FACC15)`.
  4. `head(12)`, `face(Normal)`.
  5. `hair_cap(#C2410C, 13)`, `bangs(#C2410C, -11, 11, -32.5, 4, 3.0)`,
     `side_locks(#C2410C, 11.0)`.
  6. Hat, all with `sil_front`: brim `oval((0,-35.5), 17, 3.6, f*-6)` `#581C87`; cone
     `[(-8.5,-37),(8.5,-37),(4.5,-48),(-3.5,-48)]`; bent tip
     `[(-3.5,-48.5),(4.5,-48.5),(b*10,-55)]` `#581C87`. Band:
     `detail [(-8.2,-38.8),(8.2,-38.8),(7.6,-41),(-7.6,-41)]` `#FACC15`. Moon:
     `circle((f*-3,-44), 1.8, #FEF08A)`, then `circle((f*-2.2,-44.6), 1.5, #581C87)` on top
     to cut a crescent.
- **Hat anchor**: `(0, -50)`.
- **Perk: Glass Charm**. UI: `Copium Glass gives you one soft bounce (about 90 px) before it
  shatters.` On landing on Copium Glass: `vy = -560`, then the pad shatters as usual. Hook:
  the glass landing branch.
- **Blurb**: `Hedge witch who brews copium for a living. Business is booming.`
- **Reveal**: `Hex-cellent timing! Your luck has been... adjusted. Slightly.`

---

## 3. Perk balance sheet

> Perks are removed from the game pending a rework (owner, 2026-12-16); this sheet is kept
> as design history for the rework.

| Perk | Rank | Axis | Hook (existing system) | Why it is not dominated / dominating |
|---|---|---|---|---|
| Binky | B | cosmetic | Zipline flip anim, particles | no gameplay |
| Dream Drift | B | power-up exit | `POWER_EXIT_VY` | Gold-Sprint extends duration, this extends the exit |
| Compost Credit | B | economy (glass) | glass shatter event | the only glass-income perk |
| Tongue Snack | B | economy (superchat bonus) | superchat spawn event | flat +2 per superchat, no roll |
| Belly Slide | B | movement sidegrade | `DECEL` | a tradeoff, not a buff |
| Busy Bee | B | economy (superchat chance) | superchat chance roll | +50% chance, stacks with viewer count |
| Doodle Mark | B | cosmetic | platform render flag | no gameplay |
| Gather Round | B | economy (flight) | flight-active flag + superchat payout | only during flight, doubles payout |
| Clocked In | B | economy (long runs) | `run_payout` + duration | zero on short runs; Comfy pays on all runs |
| Costume Party | B | cosmetic | enemy render, pop particles | no gameplay |
| Stuffed Cheeks | B | economy (flat) | `finish_run` | +0 to 4 flat |
| Wrap Tech | B | movement (situational) | wrap branch | only after wraps; Gnomie is always on |
| Bulwark | A | defense (after shield) | shield break, second pickup | needs a shield first |
| Safe Mode | A | defense (one fall) | fall-death check | once per run, early falls only matter once |
| Parasol Drift | A | movement (falling) | `TERMINAL_VY` | only on drops |
| Boo-Through | A | defense (one enemy kind) | enemy collision filter | Salt Clouds only |
| Substitution | A | defense (chance) | enemy-hit handler | random vs Sensei's guaranteed shield |
| Riptide | A | movement (one pad kind) | per-pad bounce vy | Conveyor Sliders only |
| Big Stomp | A | movement (stomps) | `STOMP_VY` | Vela trades stomp height for Lag stomps |
| Hotfix | A | defense (Lag Spikes) | Lag Spike spin + hit rect | Lag Spikes only; Vela can stomp them instead |
| Crowd Surf | A | movement (springs) | `spring_vy` | Twin-Wan adds Ziplines and cooldown |
| Regenerate | A | defense (late) | shield state + timer | needs a shield; once per run |
| Early Bird | A | movement (start) | Halo flight | about 60 m once |
| Foxfire | S | offense (auto pop) | enemy update + timer | 8 s recharge, Slimes/Clouds only |
| Hoard Sense | S | power-up frequency | generator power-up roll | random, can't be planned around |
| Moonwalk | S | movement (global) | gravity | about +5% everywhere vs Shore's +6% jump plus Ghost |
| Bow Before Me | S | hazard / stomp | stompable flag, `stomp_vy` | Oni stomps higher |
| Encore | S | economy (milestones) | milestones, payout, danmaku | +20 at 1000 m, on par with A economy perks |
| Deep Pockets | S | defense (shield) | shield hit counter | Sensei starts shielded; Kuji needs a pickup |
| Glass Charm | S | movement (decoys) | glass landing | decoys only |

Economy sanity check: a typical 2-minute, 1000 m run pays 80 to 170 money. No new perk adds
more than about 25 to that run (Encore +20, Clocked In +0 at 2:00, Busy Bee about +6, Tongue
Snack about +5, Stuffed Cheeks +2 on average).

---

## 4. Gacha, pity and shop re-check

### 4.1 Pool sizes after the expansion
- **S**: 4 + 7 = **11** characters (S rolls are always characters, see `s_targets`).
- **A**: today 3 characters + 3 BGM + 1 hat + 2 trails + 1 skin + 2 MIDI A tracks (`hologram_tubers`,
  `ninja`) = 12. Adding 11 characters gives **23**.
- **B**: today 2 BGM + 3 hats + 2 trails + 2 skins = 9. Adding 12 characters gives **21**.
- Any unlockable backgrounds from DESIGN-BACKGROUNDS that join the gacha add to A/B. The
  numbers below still hold within ±10%.

### 4.2 S-rank: keep the rates, change who you get when you lose
Current: base 4%, soft pity from `pity_s >= 15` (+8% per pull), hard pity at 25, and a 50/50
with a guarantee.
- Expected pulls per S is about **13.5** (computed from the curve above).
- Because a loss guarantees the next S, a **specific target** always costs 1.5 S on average,
  about **20 pulls (900 to 1000 money)**, and at most 50 pulls. That does not depend on the
  pool size, so going from 4 to 11 S-ranks changes nothing for "I want *her*".
- What changes: on a loss, each specific other S is 1/10 instead of 1/3, so finishing the S
  collection goes from about 5 S drops to about 15. That is the part to fix.

**Proposal**:
1. **Keep** `S_RATE 4%`, `SOFT_PITY_START 15`, `SOFT_PITY_STEP 8%`, `HARD_PITY 25`.
2. **New: "lost 50/50 favors new faces."** On a loss, pick uniformly among the non-target S
   characters the player does not own. If they own all of them, pick among all non-target S
   (as today). Same banner copy (`LOST THE 50/50...`). Result: every S drop is a new
   character until the S collection is complete, so the full 11 cost about 11 S drops, about
   150 pulls or 6,700 money, instead of about 200 pulls. The drama is unchanged.
3. **Default target**: on a fresh save and whenever the current target becomes owned, the
   target switches to the first unowned S in roster order (§5). The player can still pick any
   S. Toast when it auto-switches: `Target Oshi moved to <Name> (you already have <Old>).`
4. **Target picker**: with 11 S, the Banner's target row becomes a horizontal strip of 4
   visible portrait chips, 64 x 72 each with a 10 px gap, scrolled by drag or by left/right
   arrow buttons drawn with `icons.rs` chevrons (no text glyphs). Owned chips show a small
   mint `OWNED` tag. The selected chip gets the gold focus ring.

### 4.3 A and B rates
- Proposal: **A 22% to 24%, B 74% to 72%.** The A pool doubles (12 to 23), and the A rank is
  where most character perks live.
- With A-pity 10, the effective A rate goes from about 24% to about 25.6%. A specific A item
  per pull goes from about 2.0% (12 items) to about 1.1% (23 items). The Exchange Shop is the
  intended route to a specific A: 320 money is about 6.4 pulls.
- A specific B item per pull goes from about 8.2% to about 3.4%. That is fine: B is the
  filler tier, and B dupes keep paying Sparks.
- Pull prices, A-pity 10, and dupe Sparks (B 10 / 15, A 25, S 60) are unchanged.

### 4.4 Exchange Shop (characters use their rank's price)
| Tier | Sparks | money | Notes |
|---|---|---|---|
| B character / item | 30 | 120 | unchanged |
| A character / item | 75 | 320 | unchanged |
| S character | 150 | not for money | unchanged; still the "spark your oshi" moment |

Order inside each shop tab: characters first, then the rest, then by roster order.

### 4.5 Optional milestones (cheap, they make the roster feel like a goal)
| Name | Condition | Reward |
|---|---|---|
| **Ensemble Cast** | Own 12 characters | `+250 money` |
| **Full Roster** | Own all 38 characters | `+1000 money` |

---

## 5. Roster order and character select

**Roster order** (`CHARACTERS` order, char select, target picker): Starter, then S, then A,
then B; within a rank, the original characters first, then batch order below.

**Character select with 38 cards** (UX for task 8):
- The stage preview stays at the top, unchanged (`12, 64, 456 x 180`). The rarity tag,
  archetype line and lock text stay in place (no perk text; perks removed pending a rework).
- Above the grid, at y 252, a row of filter chips: `ALL`, `OWNED`, `S`, `A`, `B` (words and
  letters, not icons). Each is 56 x 28 with an 8 px gap, the active one filled mint. A counter
  on the right shows `OWNED 12/38`.
- Grid: 4 columns of 104 x 104 cards at the current x positions and a 12 px gap, in a
  scrollable viewport from y 288 down to the top of the back button.
  - Drag scrolls with inertia (friction 6/s), rubber-bands 40 px at the ends, and a drag of
    8 px or more cancels the tap.
  - Keyboard and gamepad focus moves with `grid_nav`. The view scrolls over 0.15 s so the
    focused row is fully visible with 12 px of margin.
  - A 3 x 40+ px rounded scrollbar on the right edge, `#CBD5E1` at alpha 0.8, only while
    scrolling or when focus moves, then fades over 0.6 s.
- The LOCKED badge sits in the card's top-right corner. The tallest characters (Chef Miso,
  Kuji-Ra, Hazel-Hex) reach about 10 px from the card top at 1.25x, and the badge may overlap
  the tip of a hat. That is acceptable, and the badge draws on top.
- Locked cards stay at full art (today's rule).

---

## 6. Implementation batches (simplest to draw first, mixed ranks)

| Batch | B | A | S |
|---|---|---|---|
| **1** | `momo_lop` Momo-Lop, `shroomi` Shroomi, `pump_kin` Pump-Kin, `honey_bun` Honey-Bun, `overtime_oto` Overtime-Oto | `beep_ko` Beep-Ko, `oni_giri` Oni-Giri, `lotl_lulu` Lotl-Lulu | `kuji_ra` Kuji-Ra, `hazel_hex` Hazel-Hex |
| **2** | `ribbi` Ribbi, `chiko_ham` Chiko-Ham, `chef_miso` Chef Miso, `speedrun_sumi` Speedrun-Sumi | `sir_flan` Sir Flan, `kunai_kiko` Kunai-Kiko, `dr_fizz` Dr. Fizz, `professor_hoo` Professor Hoo | `cosmo_pon` Cosmo-Pon, `stella_pop` Stella-Pop |
| **3** | `waddle_wu` Waddle-Wu, `nemu_wool` Nemu-Wool, `doodle_dee` Doodle-Dee | `nocti_fang` Nocti-Fang, `wisp_boo` Wisp-Boo, `coralie` Coralie, `riff_rin` Riff-Rin | `yuzu_tail` Yuzu-Tail, `jade_hime` Jade-Hime, `vela_vex` Vela-Vex |

Batch 3 holds the custom bodies (no `body()`: Waddle-Wu, Wisp-Boo, Coralie), the `extra`
parasol and the multi-part S silhouettes (tails, wings, cape). Gallery QA after each batch:
check both facings, rising and idle, and look specifically at the eye zone (§0.1) and at
contrast on the NIGHT background.

---

## 7. Do not

- Do not cover the eyes: no bangs below y -29.5, nothing inside `|x| < 9` between y -29.5 and
  -23 after `face()`, and no fake eyes near the real ones.
- Do not recolor an existing character to make a "new" one. If two characters only differ in
  color, one of them is wrong.
- Do not put franchise names, catchphrases of real streamers, or real people in names, blurbs,
  reveal lines or archetype strings. The nod field stays "none".
- Do not use text glyphs as icons: no `Zzz`, stars, hearts, `+` or `?` as symbols. Sleep
  bubbles, sparkles, hearts and doodle stars are drawn polygons.
- Do not let a perk change gacha odds, pull prices, Spark payouts or pity. Perks act inside
  runs only (and on that run's payout).
- Do not make any part of a character translucent with `sil`; use `ring` + `detail`.
- Do not exceed the bounding box (`|x| <= 22`, `y >= -58`) or 30 primitives per character.
- Do not add idle animation faster than a 0.3 s period or with more than 2 px of bob on
  accessories.

---

## 8. Open questions for the architect

1. **S count**: the owner's "6+5=11" assumes 5 existing S; there are 4. I designed 7 new S to
   reach 11. For exactly 6 new S, demote Hazel-Hex to A, which makes the split 12 B / 12 A /
   6 S.
2. **Small helper changes**: `face()` with an eye color and `head()` with a skin color
   (Nocti-Fang). Both are optional; drop the tints if you prefer.
3. **Custom bodies** (Waddle-Wu, Wisp-Boo, Coralie) skip `body()`. Does any squash, landing
   or wrap-ghost code assume the stock feet or arm positions?
4. **New state for perks**: run duration in `RunStats` (Clocked In), a milestone count
   (Encore), a shield hit counter (Deep Pockets) and regrow timer (Regenerate), a dodge roll
   on the seeded RNG (Substitution), and a per-pad doodle flag (Doodle Mark). Tell me if any
   of them is costly and I will swap the perk.
5. **Cosmetic hats on big headwear**: the anchors are given, and hats sit on top of the
   toque, pumpkin and witch hat on purpose (it looks silly in a fun way). If that reads badly
   in the gallery, the alternative is to hide the cosmetic hat for the characters whose own
   headwear reaches y -47 or higher: Shroomi, Chef Miso, Pump-Kin, Hazel-Hex, Kuji-Ra.
6. **Backgrounds**: if DESIGN-BACKGROUNDS puts backgrounds in the gacha, recount the A/B pools
   (§4.1). The rate proposal does not need to change.
