# Roster rework: final spec (11 reworks + 3 new characters)

Owner-approved 2026-12-16. Implementation-ready; nothing here is implemented yet.

**Bar to hit** (same as Gnomie-Roo, Gold-Sprint, Shore-Echo, Racco, Pebbo, Sensei-Chan): a renamed
chibi built from the reference's signature archetype, 1-2 iconic visual cues and a well-known fandom
meme. Fans should get it instantly, but it must not be a lookalike: own name, own colors, own chibi
design, and no franchise name in player-visible text. Mochi-tan stays the original mascot.

**Rules**
- Fictional characters only. No VTubers or real people.
- Cues are an archetype plus 1-2 props or shapes, recolored on purpose. Nothing is a costume copy,
  and every cue respects the eye-safe rules in `.agent/DESIGN-ROSTER.md` §0.1 and the drawing rules
  in §0.2 (30 primitives, bounding box, dark parts under 40%, periods of 0.3 s or longer).
- Redraw size: **S** = recolor plus one swapped part, **M** = 2-3 parts swapped, **L** = most or
  all of the drawing is new.
- Archetype <= 40 chars, blurb <= 80 chars. All lines below are counted.

**Owner decisions recorded**
- **Nods** name the franchise and the character: `// nod: Re:Zero (Rem)` in `src/content.rs` and
  `<!-- nod: Re:Zero (Rem) -->` above the line in `assets/blurbs.md`. Code comment and HTML comment
  only, never player-visible.
- **Reveal lines** are rewritten for every character in this doc, in streaming-culture tone (clips,
  chat, VODs, raids, mods). The drafts below are for owner review before they ship.
- The Star-Bun face-variant question is moot (not picked) and is removed.

---

## twin_wan: Fifty-Fifi [FINAL]

Reference: Rem (Re:Zero), Rem only. Rejected: Waku-Wan (Anya and Bond, Spy x Family). The earlier
Ram-and-Rem split design was also dropped.
- Name: **Fifty-Fifi**
- Archetype: `One-horned best girl, poll champion`
- Blurb: `Won chat's best-girl 50/50 in a landslide. The other half is still salty.`
- Reveal: `Chat voted me best girl again. Mods, pin the poll, please.`
- Cues (M): drop the hound ears, tail, bell and the split color. The hair is one periwinkle
  `#818CF8`, a short bob: `hair_cap`, sides like Honey-Bun's bob (inner edge `|x| >= 9.4`). The
  fringe is short and even and ends above y -29.5. **Rem's eye-covering part is not used.** One
  small white horn nub at the hairline center, `sil [(-1.6,-40),(1.6,-40),(0,-44.5)]` `#FFFFFF`. An
  X-shaped clip on the front side at `(f*7,-35)`: two crossed `line`s, 3 px long, width 1.2,
  `#F8FAFC`. The dress is black `#27272A` with a white collar and a white hem frill line `#F8FAFC`,
  plus a small bow `#6366F1` at the chest. No apron and no maid headdress, since those are
  Gnomie-Roo's cues. Shoes `#27272A`.
- Silhouette key: a single forehead horn.
- Nod: `// nod: Re:Zero (Rem)`

## kuji_ra: Koko-Nocrit [FINAL]

Reference: Sangonomiya Kokomi (Genshin Impact). Rejected: Kuji-Ra as Wailord (Pokemon).
- Name: **Koko-Nocrit**
- Archetype: `Sea priestess with zero crit luck`
- Blurb: `Sea priestess with -100% crit luck. Whales every banner anyway.`
- Reveal: `Don't clip my crit rate, chat. Clip the heals.`
- Cues (M): the narwhal hood becomes a low-profile hooded capelet with a fish-fin hair ornament and
  a pearl on the front side. The tusk is replaced by a small floating jellyfish companion (a round
  bell plus 3 short wavy tentacles, bobbing 2 px) beside the head. Keep the periwinkle/cream
  palette and add peach hair. Drop the fluke.
- Nod: `// nod: Genshin Impact (Sangonomiya Kokomi)`

## hazel_hex: Kaboomin [FINAL]

Reference: Megumin (KonoSuba). Rejected: Astro-Hex (Mona, Genshin Impact).
- Name: **Kaboomin** (ka-BOOM plus the -min of her name). Runner-ups: **Kaboomi** (the owner's
  suggestion, but it rhymes with Gloomi, which ships in the same batch) and **Boom-Boom**.
- Archetype: `One-spell explosion archwizard`
- Blurb: `One spell per stream. It is always EXPLOSION. Then she lies down.`
- Reveal: `Today's VOD is one spell long. EXPLOSION! ...Someone carry me off.`
- Cues (S): keep the witch hat, but wider (38 px brim) and with a red band instead of gold. Swap
  the broom for a tall staff with a big red orb on top. A dark short cape with red lining. Keep the
  copper hair. **No eyepatch**: it would break the eye zone.
- Nod: `// nod: KonoSuba (Megumin)`

## beep_ko: Glam-Bot [FINAL]

Reference: Mettaton (Undertale). Rejected: Bzzt-Ko (Rotom, Pokemon).
- Name: **Glam-Bot**
- Archetype: `Ratings-obsessed TV robot`
- Blurb: `Box-shaped TV star. Lives and dies by the ratings. OHHH YES!`
- Reveal: `Ratings are UP, darlings! Clip that. Clip ALL of that!`
- Cues (S): keep the box head and screen face. The antenna ball becomes a red ON AIR lamp (a lamp
  shape, no letters). Two small dials under the screen. A handheld mic in the front hand. A small
  pink heart on the chest panel. Orange panels become magenta `#DB2777`, the chassis stays light
  grey.
- Nod: `// nod: Undertale (Mettaton)`

## oni_giri: Oni-Giri [FINAL]

Reference: Nezuko Kamado (Demon Slayer). Rejected: Dacha-Oni (Lum, Urusei Yatsura).
- Name: **Oni-Giri** (kept, the pun still works)
- Archetype: `Box-commuting oni little sister`
- Blurb: `Gentle oni with a bamboo bit. Only says 'mm!' Commutes in a box.`
- Reveal: `Mm! Mmm-mm! ...Mods say that means 'thanks for the raid.'`
- Cues (M): a short bamboo bit across the mouth (a mouth-only mask, top edge y >= -23.2). A small
  wooden box with straps on the back. Drop the horns. The haori stays coral red, patterned with thin
  white hemp-leaf star lines. Cobalt hair gets peach tips. The rice ball stays in hand, and the joke
  is that she can't eat it.
- Nod: `// nod: Demon Slayer (Nezuko Kamado)`

## lotl_lulu: Lulla-Puff [FINAL]

Reference: Jigglypuff (Pokemon). Rejected: Poyo-Lulu (Kirby).
- Name: **Lulla-Puff**
- Archetype: `Lullaby puffball singer`
- Blurb: `Her karaoke stream put chat to sleep again. She drew on all of them.`
- Reveal: `One lullaby and chat's out cold. Check the VOD for my doodles.`
- Cues (M): the gill fronds become a round pink puff hood with two small triangle ears and a big
  curled forelock tuft on top (the curl stays above y -29.5). A marker-pen mic in the front hand.
  Sleep bubbles (rings, no letters) drift up in `extra`. Recolor: rose pink `#F9A8D4` hood, keep the
  mint-aqua dress.
- Nod: `// nod: Pokemon (Jigglypuff)`

## momo_lop: CEO-Pyon [FINAL]

Reference: Amiya (Arknights). Rejected: Hush-Bun (Mai Sakurajima, Bunny Girl Senpai).
- Name: **CEO-Pyon**
- Archetype: `Rabbit CEO of a pharma startup`
- Blurb: `Rabbit CEO who calls chat 'Doctor'. The ears are NOT donkey ears.`
- Reveal: `Doctor, you're late. I already briefed chat without you.`
- Cues (S): both ears tall and upright (drop the lop, keep the slight bend near the tips). The
  overalls become a dark hooded jacket with cornflower trim. A small silver ring glint on the front
  hand. Keep the milk-tea hair so the colors stay her own.
- Nod: `// nod: Arknights (Amiya)`

## shroomi: Gloomi [FINAL]

Reference: Hitori "Bocchi" Gotoh (Bocchi the Rock!). Rejected: Decoy-Shroom (Foongus, Pokemon).
- Name: **Gloomi**
- Archetype: `Closet guitarist growing mushrooms`
- Blurb: `Shreds like a pro alone in her closet. Says hi to chat, melts.`
- Reveal: `H-hi chat... is it okay if I do the outro from the closet?`
- Cues (M): plays on the manga trope of mushrooms growing on a gloomy person in a corner. Keep the
  dome cap, recolored dusty rose `#F9A8D4` with pale dots. Long pink hair with side locks. Two cube
  hair clips, one yellow and one blue (the key cue). A guitar headstock sticks up behind the back.
  The vest becomes a pink track jacket.
- Nod: `// nod: Bocchi the Rock! (Hitori Gotoh)`

## pump_kin: Pump-Kin [FINAL]

Reference: Elizabeth Bathory, Halloween version (Fate/Grand Order). Rejected: Boo-Kin (Hu Tao,
Genshin Impact), which would have been a third Genshin pick.
- Name: **Pump-Kin** (kept)
- Archetype: `Tone-deaf Halloween dragon idol`
- Blurb: `Halloween is her event. Every single year. Sings it off-key, proudly.`
- Reveal: `My Halloween concert is LIVE! Mods, why is clipping disabled?`
- Cues (S): keep the pumpkin hat, a little smaller and tilted. Two short curved dragon horns poke
  sideways out from under the brim. A slim dragon tail with a small **pumpkin-leaf tip** (a pointed
  leaf silhouette, not a spade, so it never reads as Vela-Vex's tail), and a mic in the front
  hand. Strawberry-blonde hair (not her pink).
- Nod: `// nod: Fate/Grand Order (Elizabeth Bathory, Halloween)`

## honey_bun: Silk-Bee [FINAL]

Reference: Hornet (Hollow Knight: Silksong). Rejected: Star-Bun (Ai Hoshino, Oshi no Ko).
- Name: **Silk-Bee**
- Archetype: `Needle-wielding bug princess`
- Blurb: `Teased her debut in 2019. Finally live. Her whole greeting: SHAW!`
- Reveal: `Years of 'coming soon' and I'm finally live. SHAW!`
- Cues (M): the antennae become a white hood shell with two tall horns curving outward (the face
  stays the normal chibi face). The striped dress becomes a honey-amber cloak, not her red. A thin
  silver needle with a thread loop in the front hand. Drop the wings and stripes.
- Nod: `// nod: Hollow Knight: Silksong (Hornet)`

## overtime_oto: Coco-Goat [FINAL]

Reference: Ganyu (Genshin Impact). Rejected: Boss-Woof (Makima, Chainsaw Man).
- Name: **Coco-Goat**
- Archetype: `Half-goat secretary on endless overtime`
- Blurb: `Secretary on her 3000th year of overtime. Snacks on flowers.`
- Reveal: `Overtime stream, hour 3000. Could a mod clock me out?`
- Cues (S): the cowlick becomes two dark-coffee horns swept back over the head, with a curl at the
  tip (taller and further back than Pump-Kin's side stubs). A small gold bell at the collar. Keep the
  suit, mug, eye bags and tie. Slate lavender hair.
- Nod: `// nod: Genshin Impact (Ganyu)`

---

## New characters

All gacha characters share equal odds (no rarity), so the three new characters simply join the oshi pool once drawn. The 30K joke stays: the one asking for 30K is the expensive pull.

## vamp_pip: Vamp-Pip [FINAL, new]

Reference: Vampy (Shadowverse, originally from Rage of Bahamut), the little vampire princess who
calls everyone her "bloodkin" (kenzoku), wants to be queen and hates being ignored.
- Name: **Vamp-Pip** (Vampy plus pip/pipistrelle, a tiny bat)
- Archetype: `Tiny vampire princess, queen-to-be`
- Blurb: `Calls her whole chat 'bloodkin'. Leave her on read and she bites.`
- Reveal: `You pulled me? Then you're my bloodkin now. No unfollowing!`
- Redraw: **L** (fresh drawing). About 28 primitives.
- Palette: hair champagne gold `#F6D27A` / skin SKIN / blouse `#FFFFFF`, layered skirt mulberry
  `#6D1F4F`, skirt frill `#FBCFE8`, shoes `#F5F5F4` / head wings cherry `#F43F5E` with bones
  `#9F1239`, neck bow `#F43F5E`, rose `#E11D48` + `#9F1239`, leaves `#16A34A` / bat body `#6D1F4F`
  / eye EYE (red `#B91C1C` via `face_with` if the architect adds it).
- Silhouette: small and round, long straight hair falling behind the body, two red bat wings
  rising up-and-out from the sides of the head like big ears, a tiny bat over the back shoulder.
  Unique key: **red bat wings on the head**.
- Recipe, in draw order:
  1. Back hair: `sil_ellipse((b*2,-22), 11.5, 12.5, 0, #F6D27A)`, hanging to about y -10.
  2. Bat companion in `extra`, at `(b*16, -45 + sin(t*4)*2)`: body `sil_circle` r 2.6 `#6D1F4F`,
     two wing triangles `#F43F5E` whose tips move ±1.5 px in y (period 0.4 s), two eye dots r 0.5
     `#FFFFFF`. It is 14 px above the eye zone, so rule 0.1.6 holds.
  3. `body(sk, cx, #FFFFFF, #FFFFFF, #F5F5F4)`. Two-tier skirt: `detail` bands y -9..-5.5 and
     -5.5..-2.5, `#6D1F4F`, the lower one 1 px wider each side. Frill: `line` along y -2.5, width
     1.0, `#FBCFE8`. Neck bow, with `sil_front`: two triangles meeting at (0,-17.5) plus a center
     `circle` r 1.0, `#F43F5E`.
  4. Pointy ears: `sil [(s*11,-29),(s*16,-31.5),(s*11.5,-25)]` SKIN (inner edge 11).
  5. Head wings, two convex triangles per side so the notch between them reads as a scallop:
     `sil [(s*9.5,-35.5),(s*18.5,-49),(s*20.5,-42)]` and `sil [(s*9.5,-35.5),(s*20.5,-42),(s*14.5,
     -38.5)]` `#F43F5E`. Bone: `line` from the root to (s*18.5,-49), width 1.0, `#9F1239`. Both
     rotate about the root by `sin(t*8)*10` deg (period about 0.8 s). When rising, they fold up by
     -10 deg.
  6. `head(12)`. `face(Normal)`, or `face(Smug)` when rising for her toothy grin. Fang as for
     Nocti-Fang.
  7. `hair_cap(#F6D27A, 13)`, `bangs(#F6D27A, -11, 11, -32.5, 5, 2.6)`, `side_locks(#F6D27A,
     9.0)`.
  8. Rose, with `sil_front`, at `(f*8.5,-37.5)`: `sil_circle` r 2.4 `#E11D48`, inner `ring` r 1.2
     width 0.8 `#9F1239`, two leaf ellipses 1.8 x 0.9 `#16A34A` below it. Bottom edge -35.1.
- Hat anchor: `(0, -41)`. The wings stay visible beside a hat.
- Distinct from: **Nocti-Fang** (platinum drills, a black dress, a crimson parasol and no wings),
  **Pump-Kin** (pumpkin hat, side horn stubs, pumpkin-leaf tail tip, plum and orange), **Vela-Vex** (curled
  ram horns, black cape), **Jade-Hime** (wings on the body, not the head) and **Peli-Can** (pale
  feather tufts lying flat backward). No tail, no horns and no hat, so she is the only character in
  the roster whose head carries wings.
- Nod: `// nod: Shadowverse (Vampy)`

## peli_can and chen_ching: the 30K pair [FINAL, new]

Source of the meme: in January 2026 a GIF of Perlica captioned "Paypal me $30000" spread. Then the
"Can You Send Me 30K?" dance animation by Simi and Chapchap had **Perlica ask Chen Qianyu for 30K
and Chen answer that she doesn't have it**. The official account later used it as an ad. That
settles who gets which line. Their idle animations match the meme: Peli-Can sways in the dance,
and Chen-Ching does her sideways fist shake.

### peli_can: Peli-Can

Reference: Perlica (Arknights: Endfield), the company supervisor, a Liberi with feather ear tufts,
an "extreme food taster" and the game's poster girl.
- Name: **Peli-Can** (pelican, since her arts unit looks like a beak, plus "Can I have")
- Archetype: `Feather-eared boss with a snack habit`
- Blurb: `Runs the whole company. Still does the dance for chat: Can I have 30K?`
- Reveal: `Welcome back! The company ran fine while you were AFK. Snack?`
- Redraw: **L** (fresh drawing). About 26 primitives.
- Palette: hair pearl `#F1F5F9` with wheat tips `#E9C98B` / skin SKIN / jacket ivory `#F8FAFC`,
  trim electric yellow `#FACC15`, inner dress and high collar slate `#334155`, shoes `#334155` /
  feathers `#F8FAFC` with yellow tips `#FACC15` / wand shaft `#94A3B8`, beak head `#FACC15`, spark
  `#FDE047` / eye EYE (blue `#2563EB` via `face_with` if added).
- Silhouette: long pale hair, two slim feather tufts per side lying almost flat and pointing
  backward, a loose white jacket, a short wand. Unique key: **flat white feather tufts**.
- Recipe, in draw order:
  1. Back hair: `sil_ellipse((b*2,-21), 11.5, 13, 0, #F1F5F9)` and a wheat tip band `detail`
     across its lowest 3 px, `#E9C98B`.
  2. `body(sk, cx, #334155, #F8FAFC, #334155)`. Jacket panels: `detail` over each side, like
     Shroomi's vest, `#F8FAFC`, with a `line` edge width 1.0 `#FACC15`. High collar: `detail`
     rounded rect (-4.5,-20, 9, 2.5) `#334155`.
  3. Feather tufts, 2 per side: `sil_ellipse((s*14,-34), 6.0, 1.8, s*-12, #F8FAFC)` and
     `sil_ellipse((s*13.5,-31.5), 5.0, 1.5, s*-4, #F8FAFC)`, each with a tip `circle` r 1.0
     `#FACC15` at its outer end. Inner edge `|x| >= 10`, all of it at y <= -30. They lift by 6 deg
     on a 1.2 s loop.
  4. `head(12)`, `face(Normal)`.
  5. `hair_cap(#F1F5F9, 13)`, `bangs(#F1F5F9, -11, 11, -32.5, 4, 2.8)`, `side_locks(#F1F5F9,
     8.0)`.
  6. Wand at `H`: shaft `sil_line H -> H + (f*1.5,-11)` width 1.2 `#94A3B8`. Beak head
     `sil [H+(f*0.5,-11),H+(f*5.5,-12.5),H+(f*2,-13.5)]` `#FACC15`. Spark in `extra`: a 3-point
     zigzag `line` width 0.9 `#FDE047` beside the beak, alpha pulsing 0.4 to 1.0 over 0.5 s (a
     pulse, never on/off).
  7. Idle (not rising): the "30K dance", the whole sprite sways x by `sin(t*3.9)*1.0` (period
     1.6 s).
- Hat anchor: `(0, -41)`.
- Nod: `// nod: Arknights: Endfield (Perlica)`

### chen_ching: Chen-Ching

Reference: Chen Qianyu (Arknights: Endfield), a cheerful, always-smiling Lung dragon swordswoman.
- Name: **Chen-Ching** (cha-ching, the one with no money)
- Archetype: `Broke but cheerful dragon swordgirl`
- Blurb: `Dragon swordgirl, all smiles, dancing along: But I don't have 30K!`
- Reveal: `Raid incoming! One sword, one smile, zero dollars. Hi chat!`
- Redraw: **L** (fresh drawing). About 27 primitives.
- Palette: hair midnight indigo `#312E81` / skin SKIN / dress `#F8FAFC`, cropped jacket and arms
  royal blue `#2563EB`, boots `#1F2937` / horns slate `#475569` with tips `#EF4444` / tail sky
  `#38BDF8` with a tuft `#EF4444` / sword sheath `#1F2937`, guard `#FACC15` / eye EYE.
- Silhouette: long low twin tails, small upright branched horns, a long dragon tail ending in a red
  tuft, a sword at the hip pointing backward. Unique key: **branched antler horns plus a tufted
  tail**.
- Recipe, in draw order:
  1. Tail: `sil_line [(b*7,-6),(b*13,-3),(b*17,-7),(b*19,-12)]` width 3.0 `#38BDF8`, tuft
     `sil_ellipse((b*19.5,-14.5), 2.0, 3.2, b*-15, #EF4444)`. It swishes `sin(t*3)*1.5` in y.
  2. Sword at the back hip: `sil_line (b*3,-9)->(b*19,-12)` width 2.0 `#1F2937`, guard `detail`
     rect 1.2 x 3 at (b*3,-9) `#FACC15`, short hilt toward the front.
  3. Twin tails: `sil_ellipse((s*13,-22), 3.0, 8.5, s*-6 + sin(t*2.6)*8, #312E81)`, hanging from
     the ties at (s*11.5,-31) (inner edge >= 10 at y -30..-23). Ties `circle` r 1.3 `#EF4444`.
  4. `body(sk, cx, #F8FAFC, #2563EB, #1F2937)`. Cropped jacket: `detail` panels from y -18.5 to
     -12 on each side, `#2563EB`.
  5. Horns, upright and branched: main prong `sil [(s*4,-38.5),(s*7.5,-39),(s*6.5,-49)]`, side
     tine `sil [(s*6.5,-43),(s*7.2,-44.5),(s*10.5,-46)]`, both `#475569`. Tips `circle` r 0.9
     `#EF4444` at (s*6.5,-49) and (s*10.5,-46).
  6. `head(12)`, `face(Normal)`, or `face(Smug)` when rising (she is always grinning).
  7. `hair_cap(#312E81, 13)`, `bangs(#312E81, -11, 11, -32.5, 4, 2.8)`.
  8. Idle (not rising): the fist shake, the front arm nub moves x by `sin(t*16)*1.5` (period
     0.4 s).
- Dark parts (hair, boots, sheath) are about 30% of the silhouette, under the 40% rule.
- Hat anchor: `(0, -41)`. The horns stay visible beside a hat.
- Nod: `// nod: Arknights: Endfield (Chen Qianyu)`

**Pair and roster distinctness**: Peli-Can is pale (white, slate, yellow) with feathers and no
horns. Chen-Ching is saturated (indigo, royal blue, red) with horns and a tail. Neither shares a
shape with **CEO-Pyon** (tall rabbit ears, a dark hooded jacket with cornflower trim, milk-tea
hair). Chen-Ching's horns are upright and branched with red tips, unlike Coco-Goat's swept-back
coffee curls, Jade-Hime's cream horns leaning back and Pump-Kin's side stubs. Her tufted tail differs
from Pump-Kin's pumpkin-leaf tip, Vela-Vex's spade and Jade-Hime's fin.

---

## Summary

| id | old name | new name | reference | redraw | nod |
|---|---|---|---|---|---|
| twin_wan | Twin-Wan | Fifty-Fifi | Rem | M | `Re:Zero (Rem)` |
| kuji_ra | Kuji-Ra | Koko-Nocrit | Sangonomiya Kokomi | M | `Genshin Impact (Sangonomiya Kokomi)` |
| hazel_hex | Hazel-Hex | Kaboomin | Megumin | S | `KonoSuba (Megumin)` |
| beep_ko | Beep-Ko | Glam-Bot | Mettaton | S | `Undertale (Mettaton)` |
| oni_giri | Oni-Giri | Oni-Giri | Nezuko Kamado | M | `Demon Slayer (Nezuko Kamado)` |
| lotl_lulu | Lotl-Lulu | Lulla-Puff | Jigglypuff | M | `Pokemon (Jigglypuff)` |
| momo_lop | Momo-Lop | CEO-Pyon | Amiya | S | `Arknights (Amiya)` |
| shroomi | Shroomi | Gloomi | Hitori Gotoh | M | `Bocchi the Rock! (Hitori Gotoh)` |
| pump_kin | Pump-Kin | Pump-Kin | Elizabeth Bathory (Halloween) | S | `Fate/Grand Order (Elizabeth Bathory, Halloween)` |
| honey_bun | Honey-Bun | Silk-Bee | Hornet | M | `Hollow Knight: Silksong (Hornet)` |
| overtime_oto | Overtime-Oto | Coco-Goat | Ganyu | S | `Genshin Impact (Ganyu)` |
| vamp_pip | new | Vamp-Pip | Vampy | L | `Shadowverse (Vampy)` |
| peli_can | new | Peli-Can | Perlica | L | `Arknights: Endfield (Perlica)` |
| chen_ching | new | Chen-Ching | Chen Qianyu | L | `Arknights: Endfield (Chen Qianyu)` |

**Franchise spread**: 14 characters from 12 franchises. There are two pairs: Genshin Impact
(Koko-Nocrit, Coco-Goat) and Arknights: Endfield (Peli-Can, Chen-Ching, a deliberate duo). The
other ten are Re:Zero, KonoSuba, Undertale, Demon Slayer, Pokemon, Arknights, Bocchi the Rock!,
Fate/Grand Order, Hollow Knight: Silksong and Shadowverse. Arknights and Arknights: Endfield are
different games in one shared universe, so 3 of the 14 come from that universe. Endfield is already
nodded in BGMs and platform skins, but no character used it before.

**Shape check**: horns are a center nub (Fifty-Fifi), side stubs (Pump-Kin), swept-back curls
(Coco-Goat), tall outward hood horns (Silk-Bee) and upright branched antlers (Chen-Ching). Head
wings and ears are red bat wings rising up and out (Vamp-Pip), flat white feather tufts (Peli-Can),
tall rabbit ears (CEO-Pyon) and small triangle hood ears (Lulla-Puff). Floating companions are a
jellyfish (Koko-Nocrit) and a bat (Vamp-Pip). Tails never repeat: Pump-Kin ends in a pumpkin-leaf
tip, Chen-Ching in a red tuft, Jade-Hime in a fin, and Vela-Vex keeps the only spade.

## Open questions

1. Pump-Kin's tail tip is settled: a pumpkin-leaf silhouette, per the owner's no-duplicates rule
   (the old spade duplicated Vela-Vex and is gone).
2. Eye tints (Vamp-Pip red, Peli-Can blue) need the proposed `face_with` helper (DESIGN-ROSTER
   §0.2). Without it, use `pal::EYE`; the designs survive.
3. Peli-Can's idle sway moves the whole sprite. Architect: confirm that a per-character idle offset
   is cheap, or limit the sway to the body and head.
4. The 3 new characters join the oshi banner pool once drawn (equal odds, no rarity).
