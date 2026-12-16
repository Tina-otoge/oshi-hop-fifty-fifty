# Roster rework: references for the 11 unclear characters

Owner review doc (2026-12-16). Nothing here is implemented yet.

**Bar to hit** (same as Gnomie-Roo, Gold-Sprint, Shore-Echo, Racco, Pebbo, Sensei-Chan): a renamed
chibi built from the reference's signature archetype, 1-2 iconic visual cues and a well-known fandom
meme. Fans should get it instantly, but it must not be a lookalike: it gets its own name, its own
colors and its own chibi design, and no franchise name appears in player-visible text. The nod lives
only in `// nod: X` (src/content.rs) and `<!-- nod: X -->` (assets/blurbs.md), franchise only, like
the existing ones. Mochi-tan stays the original mascot.

**Rules applied**
- Fictional characters only. No VTubers or real people. Note that today's Twin-Wan (pink/blue
  twin hounds) and Kuji-Ra (sea-creature hood) sit close to real VTuber designs, which is one more
  reason to rework them.
- No franchise already used by the good six (ZZZ, Umamusume, Wuthering Waves, HSR, Blue Archive).
  No character appears twice in this doc.
- Cues are an archetype plus 1-2 props or shapes, and colors are recolored on purpose. Nothing is a
  costume copy, and every cue respects the eye-safe rules in `.agent/DESIGN-ROSTER.md` §0.1.
- Redraw size: **S** = recolor plus one swapped part, **M** = 2-3 parts swapped, **L** = most of the
  drawing is new.

---

## twin_wan: Twin-Wan

**A. Ram and Rem (Re:Zero)** [pick]
- Name: **Fifty-Fifi**
- Archetype: `Split-color twin sisters in one chibi`
- Blurb: `Pink half or blue half? Chat has been 50/50 on best girl for years.`
- Cues (S): keep the split pink/blue hair, which is already the signature. Drop the hound ears,
  tail and bell. Add one small white horn at the hairline center, an X-shaped clip on the blue side
  and a flower clip on the pink side. The jacket becomes a black-and-white dress with no maid
  headdress, since that is Gnomie-Roo's cue. Recolor: rose `#FB7185` / periwinkle `#818CF8`
  instead of the current pink/ice blue.
- Nod: `// nod: Re:Zero`. Bonus: the "best girl" war matches the game's 50/50 theme.

**B. Anya Forger and Bond (Spy x Family)**
- Name: **Waku-Wan**
- Archetype: `Mind-reading kid with a big fluffy dog`
- Blurb: `Reads chat's mind before they type. Waku waku! Will work for peanuts.`
- Cues (M): hair becomes one color (soft coral), with two small black cone clips on top. Keep
  floppy ears and the wag tail, made white and fluffy for the dog. Peanut prop in the front hand.
- Nod: `// nod: Spy x Family`

## kuji_ra: Kuji-Ra

**A. Wailord (Pokemon)**
- Name: **Kuji-Ra** (kept, kujira = whale)
- Archetype: `Biggest whale in the sea and the banner`
- Blurb: `The biggest whale in every pack opening. Spouts gold on a god pack.`
- Cues (S): drop the tusk. The hood is two-tone, periwinkle on top with a cream lower jaw band
  across the sides and a row of small dots along the seam. A water spout of 3 white droplets rises
  from the hood top (1.0 s loop). Keep the fluke and the coin.
- Nod: `// nod: Pokemon`

**B. Sangonomiya Kokomi (Genshin Impact)** [pick]
- Name: **Koko-Nocrit**
- Archetype: `Sea priestess with zero crit luck`
- Blurb: `Sea priestess with -100% crit luck. Whales every banner anyway.`
- Cues (M): the narwhal hood becomes a low-profile hooded capelet with a fish-fin hair ornament and
  a pearl on the front side. The tusk is replaced by a small floating jellyfish companion (round
  bell plus 3 short wavy tentacles, bobbing 2 px) beside the head. Keep the periwinkle/cream
  palette, add peach hair. Drop the fluke.
- Nod: `// nod: Genshin Impact`. The crit meme is pure gacha-player humor, a better fit than a
  generic whale.

## hazel_hex: Hazel-Hex

**A. Megumin (KonoSuba)** [pick]
- Name: **Kaboom-Hex**
- Archetype: `One-spell explosion archwizard`
- Blurb: `One spell per stream. It is always EXPLOSION. Then she lies down.`
- Cues (S): keep the witch hat, but wider (brim 38 px) and with a red band instead of gold. Swap
  the broom for a tall staff with a big red orb on top. Dark short cape with red lining. Keep the
  copper hair. **No eyepatch**: it would break the eye zone.
- Nod: `// nod: KonoSuba`

**B. Mona (Genshin Impact)**
- Name: **Astro-Hex**
- Archetype: `Broke astrologer witch`
- Blurb: `Astrologer who calls every 50/50 in advance. Still can't pay rent.`
- Cues (M): very wide hat with a thin gold star-ring orbiting the cone. Two long low twin tails
  (copper, kept). The broom is replaced by a small floating star orb. Robe plum to deep navy with
  gold star dots.
- Nod: `// nod: Genshin Impact`

## beep_ko: Beep-Ko

**A. Mettaton (Undertale)** [pick]
- Name: **Glam-Bot**
- Archetype: `Ratings-obsessed TV robot`
- Blurb: `Box-shaped TV star. Lives and dies by the ratings. OHHH YES!`
- Cues (S): keep the box head and screen face, which is already the right shape. The antenna ball
  becomes a red ON AIR lamp (no letters, a lamp shape). Two small dials under the screen. A
  handheld mic in the front hand. Small pink heart on the chest panel. Recolor orange panels to
  magenta `#DB2777`, chassis stays light grey.
- Nod: `// nod: Undertale`. A robot whose whole life is ratings is the streaming joke for free.

**B. Rotom (Pokemon)**
- Name: **Bzzt-Ko**
- Archetype: `Prankster ghost living in a phone`
- Blurb: `Possessed your phone. Now it only takes selfies of her. Bzzt!`
- Cues (M): the box head becomes a tall rounded phone (taller than wide) with the face on the
  screen. Two orange zigzag plasma bolts stick out from the sides as "ears". The antenna becomes a
  lightning tuft. Screen tint pale blue.
- Nod: `// nod: Pokemon`

## oni_giri: Oni-Giri

**A. Nezuko Kamado (Demon Slayer)** [pick]
- Name: **Oni-Giri** (kept, the pun still works)
- Archetype: `Box-commuting oni little sister`
- Blurb: `Gentle oni with a bamboo bit. Only says 'mm!' Commutes in a box.`
- Cues (M): a short bamboo bit across the mouth (a mask that only covers the mouth, top edge
  y >= -23.2). A small wooden box with straps on the back. Drop the horns. The haori stays coral
  red, with thin white hemp-leaf star lines as the pattern. Cobalt hair gets peach tips. The rice
  ball stays in hand, and the joke is that she can't eat it.
- Nod: `// nod: Demon Slayer`

**B. Lum (Urusei Yatsura)**
- Name: **Dacha-Oni**
- Archetype: `Flying space oni in tiger stripes`
- Blurb: `Calls one viewer 'darling'. Zaps everyone else in chat.`
- Cues (S): keep the stubby horns. The outfit becomes an amber tiger-stripe tunic. Long hair
  flowing back (keep cobalt). Two tiny yellow spark zigzags flicker near the hands (period 0.4 s or
  longer, no strobe). The rice ball is dropped.
- Nod: `// nod: Urusei Yatsura`

## lotl_lulu: Lotl-Lulu

**A. Jigglypuff (Pokemon)** [pick]
- Name: **Lulla-Puff**
- Archetype: `Lullaby puffball singer`
- Blurb: `Her karaoke stream put chat to sleep again. She drew on all of them.`
- Cues (M): the gill fronds are replaced by a round pink puff hood with two small triangle ears and
  a big curled forelock tuft on top (curl stays above y -29.5). A marker-pen mic in the front hand.
  Sleep bubbles (rings, no letters) drift up in `extra`. Recolor: rose pink `#F9A8D4` hood,
  mint-aqua dress kept.
- Nod: `// nod: Pokemon`

**B. Kirby (Kirby)**
- Name: **Poyo-Lulu**
- Archetype: `Pink puffball with a bottomless appetite`
- Blurb: `Inhales the whole snack table on stream. Copies whatever she eats.`
- Cues (M): the gills are dropped. Round pink hood with no ears, two oval blush marks on the hood
  sides (outside the eye zone), big red shoes. A small yellow five-point star prop. Remove the
  tail.
- Nod: `// nod: Kirby`

## momo_lop: Momo-Lop

**A. Amiya (Arknights)** [pick]
- Name: **CEO-Pyon**
- Archetype: `Rabbit CEO of a pharma startup`
- Blurb: `Rabbit CEO who calls chat 'Doctor'. The ears are NOT donkey ears.`
- Cues (S): both ears tall and upright (drop the lop; the slight bend near the tips stays). The
  overalls become a dark hooded jacket with cornflower trim. A small silver ring glint on the front
  hand. Keep the milk-tea hair so the colors stay her own.
- Nod: `// nod: Arknights`

**B. Mai Sakurajima (Rascal Does Not Dream of Bunny Girl Senpai)**
- Name: **Hush-Bun**
- Archetype: `Invisible bunny-ear senpai`
- Blurb: `Wears bunny ears in the library so someone, anyone, notices her.`
- Cues (M): a black bunny-ear headband (two stiff upright ears on a band) instead of real ears.
  Long cocoa hair, cream cardigan, a book prop. Wholesome: no bunny suit. Cotton tail dropped.
- Nod: `// nod: Bunny Girl Senpai`

## shroomi: Shroomi

**A. Hitori "Bocchi" Gotoh (Bocchi the Rock!)** [pick]
- Name: **Gloomi**
- Archetype: `Closet guitarist growing mushrooms`
- Blurb: `Shreds like a pro alone in her closet. Says hi to chat, melts.`
- Cues (M): this plays on the manga trope of mushrooms growing on a gloomy person in a corner.
  Keep the dome cap, recolored dusty rose `#F9A8D4` with pale dots. Long pink hair with side locks.
  Two cube hair clips, one yellow and one blue (the key cue). A guitar headstock sticks up behind
  the back. The vest becomes a pink track jacket.
- Nod: `// nod: Bocchi the Rock!`. The 4 AM, thrives-in-the-dark theme already fits her.

**B. Foongus (Pokemon)**
- Name: **Decoy-Shroom**
- Archetype: `Mushroom posing as a free item`
- Blurb: `Looks exactly like a free item drop. Clickers get a face of spores.`
- Cues (S): the dome cap becomes a red top half with a thick white band across the bottom and a
  round button in the center, a capture-ball look. Drop the dots. Two small spore puffs drift up
  from the cap.
- Nod: `// nod: Pokemon`

## pump_kin: Pump-Kin

**A. Hu Tao (Genshin Impact)**
- Name: **Boo-Kin**
- Archetype: `Ghost-loving funeral parlor host`
- Blurb: `Funeral parlor host. Drops coffin coupons in chat: buy one, get one.`
- Cues (M): the pumpkin hat becomes a flat-crown porkpie hat with a red plum flower on the side and
  a paper charm hanging at the back (never in front of the face). A tiny round ghost with a smirk
  floats beside her (bob 2 px). Long low twin tails. Keep the plum dress with orange hem.
- Nod: `// nod: Genshin Impact`

**B. Elizabeth Bathory, Halloween version (Fate/Grand Order)** [pick]
- Name: **Pump-Kin** (kept)
- Archetype: `Tone-deaf Halloween dragon idol`
- Blurb: `Halloween is her event. Every single year. Sings it off-key, proudly.`
- Cues (S): keep the pumpkin hat, a little smaller and tilted. Two short curved dragon horns poke
  sideways out from under the brim. A slim dragon tail with a spade tip, and a mic in the front
  hand. The hair goes strawberry-blonde (not her pink).
- Nod: `// nod: Fate/Grand Order`. It continues the current "every month is October" joke, and FGO
  is the whale game. Pick A instead if instant recognition matters more than spread: Hu Tao is the
  better-known name, but it would be the third Genshin pick.

## honey_bun: Honey-Bun

**A. Hornet (Hollow Knight: Silksong)** [pick]
- Name: **Silk-Bee**
- Archetype: `Needle-wielding bug princess`
- Blurb: `Teased her debut in 2019. Finally live. Her whole greeting: SHAW!`
- Cues (M): the antennae become a white hood shell with two tall horns curving outward (the face
  stays the normal chibi face). The striped dress becomes a honey-amber cloak, not her red. A thin
  silver needle with a thread loop in the front hand. Drop the wings and stripes.
- Nod: `// nod: Hollow Knight`. The years-long wait for the game is the streaming joke.

**B. Ai Hoshino (Oshi no Ko)**
- Name: **Star-Bun**
- Archetype: `The perfect, ultimate idol`
- Blurb: `Tells chat she loves them every stream. For an idol, lies are love.`
- Cues (M): star-shaped glints in the eyes instead of the round highlight (see open question 1).
  Long violet-rose hair, a star hair clip, a frilly idol skirt. Drop the bee parts.
- Nod: `// nod: Oshi no Ko`

## overtime_oto: Overtime-Oto

**A. Ganyu (Genshin Impact)** [pick]
- Name: **Coco-Goat**
- Archetype: `Half-goat secretary on endless overtime`
- Blurb: `Secretary on her 3000th year of overtime. Snacks on flowers.`
- Cues (S): the cowlick becomes two dark-coffee horns swept back over the head, with a curl at the
  tip (taller and further back than Pump-Kin's side stubs). A small gold bell at the collar. Keep
  the suit, mug, eye bags and tie. Hair becomes slate lavender.
- Nod: `// nod: Genshin Impact`. "Cocogoat" plus overtime is the exact meme, and the current design
  already has the workaholic half.

**B. Makima (Chainsaw Man)**
- Name: **Boss-Woof**
- Archetype: `Calm devil-hunter section boss`
- Blurb: `Kind, calm boss. Says 'say woof' and the whole chat says woof.`
- Cues (S): the cowlick goes. A long low braid hangs behind one shoulder (outside the side-lock
  zone). White shirt with a black tie instead of the blue one, dark coat over it. Rose-copper hair.
  The mug stays.
- Nod: `// nod: Chainsaw Man`

---

## Summary

| id | current | A | B | pick |
|---|---|---|---|---|
| twin_wan | Twin-Wan | Fifty-Fifi (Re:Zero) | Waku-Wan (Spy x Family) | **A** |
| kuji_ra | Kuji-Ra | Kuji-Ra (Pokemon) | Koko-Nocrit (Genshin) | **B** |
| hazel_hex | Hazel-Hex | Kaboom-Hex (KonoSuba) | Astro-Hex (Genshin) | **A** |
| beep_ko | Beep-Ko | Glam-Bot (Undertale) | Bzzt-Ko (Pokemon) | **A** |
| oni_giri | Oni-Giri | Oni-Giri (Demon Slayer) | Dacha-Oni (Urusei Yatsura) | **A** |
| lotl_lulu | Lotl-Lulu | Lulla-Puff (Pokemon) | Poyo-Lulu (Kirby) | **A** |
| momo_lop | Momo-Lop | CEO-Pyon (Arknights) | Hush-Bun (Bunny Girl Senpai) | **A** |
| shroomi | Shroomi | Gloomi (Bocchi the Rock!) | Decoy-Shroom (Pokemon) | **A** |
| pump_kin | Pump-Kin | Boo-Kin (Genshin) | Pump-Kin (FGO) | **B** |
| honey_bun | Honey-Bun | Silk-Bee (Hollow Knight) | Star-Bun (Oshi no Ko) | **A** |
| overtime_oto | Overtime-Oto | Coco-Goat (Genshin) | Boss-Woof (Chainsaw Man) | **A** |

The picks cover 10 franchises across 11 characters: Genshin x2 plus Re:Zero, KonoSuba, Undertale,
Demon Slayer, Pokemon, Arknights, Bocchi the Rock!, FGO and Hollow Knight. Horn shapes stay
distinct: Fifty-Fifi has one center nub, Pump-Kin has side stubs, Coco-Goat has tall swept-back
curls and Silk-Bee has tall outward hood horns.

## Open questions

1. Star-Bun's star eye glints need a face variant (the `face_with` helper proposed in
   DESIGN-ROSTER §0.2). Only relevant if B is picked for honey_bun.
2. Reveal lines exist for 10 of these 11 (all except Twin-Wan) and will read wrong after the
   rename. Should they be rewritten in the same pass, or cleared to `""` like the good six?
3. The `<!-- nod -->` lines in blurbs.md and the `// nod:` comments carry the franchise only, as
   the existing ones do. Do you also want the character named there for future reference?
