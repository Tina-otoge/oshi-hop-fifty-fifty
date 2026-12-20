//! Static content tables from DESIGN.md (characters, BGMs, cosmetics,
//! milestones) plus all player-facing copy in `copy`.

pub mod backgrounds;
pub mod characters;
pub mod copy;
pub mod ini;
pub mod milestones;
pub mod tracks;

pub use milestones::AchievementDef;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Character,
    Bgm,
    Hat,
    Trail,
    PlatformSkin,
    Background,
}

/// Whether an item is entirely original, references an existing work, or is
/// unlocked by collecting one oshi's copies. Display only: it never changes
/// odds, pools or prices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Original,
    Parody,
    Signature,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Default,
    /// Pullable on a banner; all banner items share equal odds.
    Gacha,
    /// Achievement-exclusive unlock; holds the achievement id.
    Achievement(&'static str),
    /// Unlocked by owning [`SIGNATURE_COPIES`] copies of an oshi; holds its id.
    Signature(&'static str),
    /// Unlocked once every listed oshi is owned (bundled tracks, `unlock = own a b`).
    Owns(&'static [&'static str]),
}

#[derive(Debug, Clone, Copy)]
pub struct ItemDef {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ItemKind,
    pub source: Source,
}

/// Flavor line for an item: characters read their `blurb` key from
/// `assets/characters/<id>.ini`; everything else reads `assets/blurbs.md`
/// (`item_id: blurb` per line). "" when the item has none (registry MIDI tracks
/// use their mood line instead).
pub fn blurb(id: &str) -> &'static str {
    static BLURBS: std::sync::OnceLock<std::collections::HashMap<&'static str, &'static str>> =
        std::sync::OnceLock::new();
    if let Some(c) = characters::get(id) {
        return c.blurb;
    }
    BLURBS
        .get_or_init(|| {
            copy::text_lines(include_str!("../assets/blurbs.md"))
                .filter_map(|l| l.split_once(':'))
                .map(|(id, text)| (id.trim(), text.trim()))
                .collect()
        })
        .get(id)
        .copied()
        .unwrap_or("")
}

/// Player-visible name of an item: character names live in their INI, every other
/// kind keeps the name in its `ItemDef` row.
pub fn item_name(def: &ItemDef) -> &'static str {
    if def.kind == ItemKind::Character {
        characters::get(def.id).map_or(def.name, |c| c.name)
    } else {
        def.name
    }
}

/// Character level (DESIGN §3.3): every owned character starts at level 1 and
/// each duplicate pull raises it by one, up to `MAX_CHARACTER_LEVEL`. At the cap
/// the character cannot level up and leaves the oshi banner pool
/// (`economy::Banner::pool`, `SaveData::is_max_level`).
pub const MAX_CHARACTER_LEVEL: u32 = 10;
/// Level that unlocks the first alternative outfit.
pub const OUTFIT_LEVEL: u32 = 2;
/// Level that unlocks the second alternative outfit.
pub const OUTFIT2_LEVEL: u32 = 5;
/// Copies of one oshi that unlock its signature item. The level equals the
/// number of copies owned (the first copy is level 1), so this is level 5.
pub const SIGNATURE_COPIES: u32 = 5;

/// Signature item each oshi unlocks at [`SIGNATURE_COPIES`] copies. This table
/// is the only hat -> oshi mapping; each hat's `Source::Signature` repeats it
/// and a test keeps the two in sync.
pub static SIGNATURE_ITEMS: &[(&str, &str)] = &[
    ("x_hair_clip", "twin_wan"),
    ("shark_tail", "gnomie_roo"),
    ("victory_ribbon", "gold_sprint"),
    ("echo_butterflies", "shore_echo"),
    ("pet_jellyfish", "kuji_ra"),
    ("boom_staff", "hazel_hex"),
    ("lucky_gems", "pebbo"),
    ("student_halo", "sensei_chan"),
    ("stage_lamp", "beep_ko"),
    ("travel_box", "oni_giri"),
    ("pastel_mic", "lotl_lulu"),
    ("bass_guitar", "shroomi"),
    ("pocket_bat", "vamp_pip"),
    ("trashcan_lid_hat", "racco"),
];

/// The signature item hat worn by `oshi_id`, if that oshi has one.
pub fn signature_item(oshi_id: &str) -> Option<&'static ItemDef> {
    let hat = SIGNATURE_ITEMS.iter().find(|(_, oshi)| *oshi == oshi_id)?.0;
    item(hat)
}

/// Signature unlock for the owner of `copies` copies of `oshi_id`: the hat id
/// once the copy count reaches [`SIGNATURE_COPIES`].
pub fn signature_unlocked_at(oshi_id: &str, copies: u32) -> Option<&'static str> {
    if copies < SIGNATURE_COPIES {
        return None;
    }
    signature_item(oshi_id).map(|d| d.id)
}

/// Highest outfit index a character of this level may wear (0 = default look).
pub fn max_outfit(level: u32) -> u8 {
    if level >= OUTFIT2_LEVEL {
        2
    } else if level >= OUTFIT_LEVEL {
        1
    } else {
        0
    }
}

/// Character level that unlocks outfit `outfit` (0 = default look).
pub fn outfit_unlock_level(outfit: u8) -> u32 {
    match outfit {
        0 => 1,
        1 => OUTFIT_LEVEL,
        _ => OUTFIT2_LEVEL,
    }
}

/// What reaching `level` unlocks for a character ("" = nothing new).
pub fn unlock_at(level: u32) -> &'static str {
    match level {
        OUTFIT_LEVEL => "ALT OUTFIT",
        OUTFIT2_LEVEL => "ALT OUTFIT 2",
        _ => "",
    }
}

pub use characters::CharacterDef;

#[derive(Debug, Clone, Copy)]
pub struct BgmDef {
    pub id: &'static str,
    pub title: &'static str,
    pub mood: &'static str,
    pub bpm: u32,
}

/// Roster in release order (the starter first), parsed from
/// `assets/characters/<id>.ini` and ordered by `characters::ORDER`.
pub fn characters() -> &'static [CharacterDef] {
    characters::all()
}

pub static BGMS: &[BgmDef] = &[
    BgmDef {
        id: "sketchbook_debut",
        title: "Sketchbook Debut",
        mood: "Bubbly VTuber \"Just Chatting\" ukulele-chiptune",
        bpm: 132,
    },
    BgmDef {
        id: "heartbreak_5050",
        title: "50/50 Heartbreak",
        mood: "Dramatic upbeat anime-gacha pull anthem",
        bpm: 142,
    },
    BgmDef {
        id: "schale_coffee_break",
        // nod: Blue Archive
        title: "Club Room Coffee Break",
        mood: "Breezy sunny club-room future-chiptune",
        bpm: 126,
    },
    BgmDef {
        id: "hollow_cassette",
        // nod: Zenless Zone Zero
        title: "Hollow Cassette",
        mood: "Funky late-night CRT city groove",
        bpm: 118,
    },
    BgmDef {
        id: "turf_final_spurt",
        // nod: Umamusume
        title: "Turf Final Spurt",
        mood: "High-energy gallop race fanfare",
        bpm: 164,
    },
    BgmDef {
        id: "endfield_conveyor",
        // nod: Arknights: Endfield
        title: "Outpost Conveyor",
        mood: "Punchy frontier-factory synth arpeggio",
        bpm: 136,
    },
    BgmDef {
        id: "pulling_at_3am",
        title: "Pulling At 3AM",
        mood: "Dreamy late-night lo-fi chiptune stream vibe",
        bpm: 106,
    },
];

pub static ITEMS: &[ItemDef] = &[
    // Defaults (always unlocked).
    ItemDef {
        id: "mochi_tan",
        name: "",
        kind: ItemKind::Character,
        source: Source::Default,
    },
    ItemDef {
        id: "sketchbook_debut",
        name: "Sketchbook Debut",
        kind: ItemKind::Bgm,
        source: Source::Default,
    },
    ItemDef {
        id: "none",
        name: "None",
        kind: ItemKind::Hat,
        source: Source::Default,
    },
    ItemDef {
        id: "ink_dust",
        name: "Ink Dust",
        kind: ItemKind::Trail,
        source: Source::Default,
    },
    ItemDef {
        id: "sketchbook_mint",
        name: "Sketchbook Mint",
        kind: ItemKind::PlatformSkin,
        source: Source::Default,
    },
    ItemDef {
        id: "sketchbook_page",
        name: "Sketchbook Page",
        kind: ItemKind::Background,
        source: Source::Default,
    },
    // First gacha character batch.
    ItemDef {
        id: "twin_wan",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "gnomie_roo",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "gold_sprint",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "shore_echo",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "kuji_ra",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "hazel_hex",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    // Second character batch and the first cosmetics/BGMs.
    ItemDef {
        id: "racco",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "pebbo",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "sensei_chan",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "beep_ko",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "oni_giri",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "lotl_lulu",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "heartbreak_5050",
        name: "50/50 Heartbreak",
        kind: ItemKind::Bgm,
        source: Source::Default,
    },
    ItemDef {
        id: "schale_coffee_break",
        // nod: Blue Archive
        name: "Club Room Coffee Break",
        kind: ItemKind::Bgm,
        source: Source::Default,
    },
    ItemDef {
        id: "hollow_cassette",
        name: "Hollow Cassette",
        kind: ItemKind::Bgm,
        source: Source::Gacha,
    },
    ItemDef {
        id: "red_superchat_badge",
        name: "Red Superchat Badge",
        kind: ItemKind::Hat,
        source: Source::Gacha,
    },
    ItemDef {
        id: "gacha_gold_sparks",
        name: "Gacha Gold Sparks",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "rgb_gamer_trail",
        name: "RGB Gamer Trail",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "hollow_crt_neon",
        name: "Hollow CRT Neon",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha,
    },
    ItemDef {
        id: "manga_final_chapter",
        name: "Final Chapter Panel",
        kind: ItemKind::Background,
        source: Source::Gacha,
    },
    ItemDef {
        id: "dome_tour_finale",
        name: "Dome Tour Finale",
        kind: ItemKind::Background,
        source: Source::Gacha,
    },
    // Third character batch and the remaining cosmetics.
    ItemDef {
        id: "momo_lop",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "shroomi",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "overtime_oto",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    // Fourth character batch: the roster rework's three new oshis.
    ItemDef {
        id: "vamp_pip",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "peli_can",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "chen_ching",
        name: "",
        kind: ItemKind::Character,
        source: Source::Gacha,
    },
    ItemDef {
        id: "turf_final_spurt",
        name: "Turf Final Spurt",
        kind: ItemKind::Bgm,
        source: Source::Gacha,
    },
    ItemDef {
        id: "endfield_conveyor",
        // nod: Arknights: Endfield
        name: "Outpost Conveyor",
        kind: ItemKind::Bgm,
        source: Source::Gacha,
    },
    ItemDef {
        id: "cardboard_crown",
        name: "Cardboard Crown",
        kind: ItemKind::Hat,
        source: Source::Gacha,
    },
    ItemDef {
        id: "stream_headphones",
        name: "Stream Headphones",
        kind: ItemKind::Hat,
        source: Source::Gacha,
    },
    ItemDef {
        id: "copium_tank",
        name: "Copium Tank",
        kind: ItemKind::Hat,
        source: Source::Gacha,
    },
    // Signature accessory hats, once drawn as part of their oshi's sprite. Not
    // pullable: each unlocks at `SIGNATURE_COPIES` copies of its oshi
    // (`SIGNATURE_ITEMS`), racco's trashcan lid included.
    ItemDef {
        id: "x_hair_clip",
        // nod: Re:Zero (Rem)
        name: "X Clip",
        kind: ItemKind::Hat,
        source: Source::Signature("twin_wan"),
    },
    ItemDef {
        id: "shark_tail",
        // nod: Zenless Zone Zero (Ellen Joe)
        name: "Shark Tail",
        kind: ItemKind::Hat,
        source: Source::Signature("gnomie_roo"),
    },
    ItemDef {
        id: "victory_ribbon",
        // nod: Umamusume (Gold Ship)
        name: "Victory Ribbon",
        kind: ItemKind::Hat,
        source: Source::Signature("gold_sprint"),
    },
    ItemDef {
        id: "echo_butterflies",
        // nod: Wuthering Waves (The Shorekeeper)
        name: "Echo Butterflies",
        kind: ItemKind::Hat,
        source: Source::Signature("shore_echo"),
    },
    ItemDef {
        id: "pet_jellyfish",
        // nod: Genshin Impact (Sangonomiya Kokomi)
        name: "Pet Jellyfish",
        kind: ItemKind::Hat,
        source: Source::Signature("kuji_ra"),
    },
    ItemDef {
        id: "boom_staff",
        // nod: KonoSuba (Megumin)
        name: "Boom Staff",
        kind: ItemKind::Hat,
        source: Source::Signature("hazel_hex"),
    },
    ItemDef {
        id: "lucky_gems",
        name: "Lucky Gems",
        kind: ItemKind::Hat,
        source: Source::Signature("pebbo"),
    },
    ItemDef {
        id: "student_halo",
        // nod: Blue Archive (Sensei)
        name: "Student Halo",
        kind: ItemKind::Hat,
        source: Source::Signature("sensei_chan"),
    },
    ItemDef {
        id: "stage_lamp",
        // nod: Undertale (Mettaton)
        name: "Stage Lamp",
        kind: ItemKind::Hat,
        source: Source::Signature("beep_ko"),
    },
    ItemDef {
        id: "travel_box",
        // nod: Demon Slayer (Nezuko Kamado)
        name: "Travel Box",
        kind: ItemKind::Hat,
        source: Source::Signature("oni_giri"),
    },
    ItemDef {
        id: "pastel_mic",
        // nod: Pokemon (Jigglypuff)
        name: "Pastel Mic",
        kind: ItemKind::Hat,
        source: Source::Signature("lotl_lulu"),
    },
    ItemDef {
        id: "bass_guitar",
        // nod: Bocchi the Rock! (Hitori Gotoh)
        name: "Bass Guitar",
        kind: ItemKind::Hat,
        source: Source::Signature("shroomi"),
    },
    ItemDef {
        id: "pocket_bat",
        // nod: Shadowverse (Vampy)
        name: "Pocket Bat",
        kind: ItemKind::Hat,
        source: Source::Signature("vamp_pip"),
    },
    ItemDef {
        id: "sakura_petals",
        name: "Sakura Petals",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "blue_envelope_tears",
        name: "Blue Envelope Tears",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "endfield_industrial",
        // nod: Arknights: Endfield
        name: "Outpost Industrial",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha,
    },
    ItemDef {
        id: "idol_stage_pastel",
        name: "Idol Stage Pastel",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha,
    },
    ItemDef {
        id: "shrine_stairs",
        name: "Thousand-Step Shrine",
        kind: ItemKind::Background,
        source: Source::Gacha,
    },
    ItemDef {
        id: "city_pop_rooftop",
        name: "City Pop Rooftop",
        kind: ItemKind::Background,
        source: Source::Gacha,
    },
    // Second trail and platform batch.
    // nod: Rainbow Road 64 (the banded rainbow pattern) for both rainbow items.
    ItemDef {
        id: "rainbow_trail",
        name: "Rainbow",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "ember_flicks",
        name: "Ember Flicks",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "frost_flakes",
        name: "Frost Flakes",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "bubble_pop",
        name: "Bubble Pop",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "pixel_confetti",
        name: "Pixel Confetti",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "crescent_moons",
        name: "Crescent Moons",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "leaf_drift",
        name: "Leaf Drift",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "static_bolts",
        name: "Static Bolts",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "paw_prints",
        name: "Paw Prints",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "scribble_hearts",
        name: "Scribble Hearts",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    // Third trail batch: path trails and longer-lived particles (`render::trail_spec`).
    ItemDef {
        id: "line",
        name: "Line",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "comet_tail",
        name: "Comet Tail",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "oscilloscope",
        name: "Oscilloscope",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "constellation",
        name: "Constellation",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "double_helix",
        name: "Double Helix",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "calligraphy",
        name: "Calligraphy",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "slime_trail",
        name: "Slime Trail",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "measuring_tape",
        name: "Measuring Tape",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "neon_tube",
        name: "Neon Tube",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "phone_cord",
        name: "Phone Cord",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    // nod: Hansel and Gretel
    ItemDef {
        id: "breadcrumbs",
        name: "Breadcrumbs",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "fireworks",
        name: "Fireworks",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "sheet_music",
        name: "Sheet Music",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "glitch_blocks",
        name: "Glitch",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "contrail",
        name: "Contrail",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "capsule_rain",
        name: "Capsule Rain",
        kind: ItemKind::Trail,
        source: Source::Gacha,
    },
    ItemDef {
        id: "rainbow_platform",
        name: "Rainbow",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha,
    },
    ItemDef {
        id: "cardboard_box",
        name: "Cardboard Box",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha,
    },
    ItemDef {
        id: "candy_swirl",
        name: "Candy Swirl",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha,
    },
    ItemDef {
        id: "frozen_pond",
        name: "Frozen Pond",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha,
    },
    ItemDef {
        id: "mossy_stone",
        name: "Mossy Stone",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha,
    },
    ItemDef {
        id: "circuit_board",
        name: "Circuit Board",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha,
    },
    ItemDef {
        id: "lava_crust",
        name: "Lava Crust",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha,
    },
    ItemDef {
        id: "wooden_plank",
        name: "Wooden Plank",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha,
    },
    ItemDef {
        id: "cloud_puff",
        name: "Cloud Puff",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha,
    },
    ItemDef {
        id: "vaporwave_grid",
        name: "Vaporwave Grid",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha,
    },
    // Achievement-exclusive items.
    ItemDef {
        id: "visor_rin",
        name: "",
        kind: ItemKind::Character,
        source: Source::Achievement("combo_full_573"),
    },
    ItemDef {
        id: "mili_mu",
        name: "",
        kind: ItemKind::Character,
        source: Source::Achievement("slimes_100"),
    },
    ItemDef {
        id: "usa_peko",
        name: "",
        kind: ItemKind::Character,
        source: Source::Achievement("springs_500"),
    },
    ItemDef {
        id: "pulling_at_3am",
        name: "Pulling At 3AM",
        kind: ItemKind::Bgm,
        source: Source::Achievement("viewers_10000"),
    },
    ItemDef {
        id: "trashcan_lid_hat",
        name: "Trashcan Lid Hat",
        kind: ItemKind::Hat,
        source: Source::Signature("racco"),
    },
    ItemDef {
        id: "golden_whale_crown",
        name: "Golden Whale Crown",
        kind: ItemKind::Hat,
        source: Source::Achievement("pulls_100"),
    },
    // nod: Undertale (Sans) for the skull mask.
    ItemDef {
        id: "grinning_skull_mask",
        name: "Grinning Skull Mask",
        kind: ItemKind::Hat,
        source: Source::Achievement("pacifist_run"),
    },
    // nod: Undertale (Chara) for the striped sweater.
    ItemDef {
        id: "green_striped_sweater",
        name: "Green Striped Sweater",
        kind: ItemKind::Hat,
        source: Source::Achievement("genocide_run"),
    },
    ItemDef {
        id: "tower_shield",
        name: "Tower Shield",
        kind: ItemKind::Hat,
        source: Source::Achievement("shields_100"),
    },
    ItemDef {
        id: "blue_envelope_stack",
        name: "Blue Envelope Stack",
        kind: ItemKind::PlatformSkin,
        source: Source::Achievement("sensei_level_9"),
    },
    ItemDef {
        id: "streamer_bedroom",
        name: "Just Chatting Corner",
        kind: ItemKind::Background,
        source: Source::Achievement("viewers_2000"),
    },
    ItemDef {
        id: "server_farm",
        name: "Rate-Up Server Farm",
        kind: ItemKind::Background,
        source: Source::Achievement("pulls_50"),
    },
    ItemDef {
        id: "hall_of_legends",
        name: "Hall of Legends",
        kind: ItemKind::Background,
        source: Source::Achievement("all_milestones"),
    },
    ItemDef {
        id: "legend_trophy",
        name: "Legend Trophy",
        kind: ItemKind::Hat,
        source: Source::Achievement("all_milestones"),
    },
];

pub fn item(id: &str) -> Option<&'static ItemDef> {
    ITEMS
        .iter()
        .find(|i| i.id == id)
        .or_else(|| tracks::registry().and_then(|r| r.item(id)))
}

pub fn character(id: &str) -> Option<&'static CharacterDef> {
    characters::get(id)
}

pub fn bgm(id: &str) -> Option<&'static BgmDef> {
    BGMS.iter()
        .find(|b| b.id == id)
        .or_else(|| tracks::registry().and_then(|r| r.bgm(id)))
}

/// Milestones from `assets/milestones.ini`, in display order.
pub fn achievements() -> &'static [AchievementDef] {
    milestones::all()
}

pub fn achievement(id: &str) -> Option<&'static AchievementDef> {
    achievements().iter().find(|a| a.id == id)
}

pub fn items_of_kind(kind: ItemKind) -> impl Iterator<Item = &'static ItemDef> {
    let midi = tracks::registry()
        .map(|reg| reg.items_of_kind(kind))
        .unwrap_or_default();
    ITEMS.iter().filter(move |i| i.kind == kind).chain(midi)
}

/// Every pullable item, built-in and registry alike (achievement and default
/// items excluded). Banners filter this list by item kind.
pub fn gacha_pool() -> Vec<&'static ItemDef> {
    let midi = tracks::registry()
        .map(|reg| reg.gacha_items())
        .unwrap_or_default();
    ITEMS
        .iter()
        .filter(|i| i.source == Source::Gacha)
        .chain(midi)
        .collect()
}

/// Non-BGM, non-character items that reference an existing work. Signature
/// items are classified separately in [`origin`] (`Origin::Signature`).
// nod: Blue Archive (the blue envelope pull reveal) for both envelope items.
pub static PARODY_ITEMS: &[&str] = &[
    "endfield_industrial",
    "blue_envelope_tears",
    "blue_envelope_stack",
    "grinning_skull_mask",
    "green_striped_sweater",
];

/// Display-only origin classification (DESIGN §3, shown as border/accent color
/// only): every character except the starter is a parody, as are bundled
/// tracks and the listed items. Signature items (one per oshi, unlocked by
/// copies) get their own accent. Everything else is original, player-supplied
/// custom MIDI included.
pub fn origin(def: &ItemDef) -> Origin {
    if matches!(def.source, Source::Signature(_)) {
        return Origin::Signature;
    }
    let parody = match def.kind {
        ItemKind::Character => def.id != "mochi_tan",
        // The built-in tracks are AI-composed originals, even where the mood echoes
        // a game; only bundled owner-supplied arrangements are parodies.
        ItemKind::Bgm => tracks::origin(def.id) == tracks::TrackOrigin::Bundled,
        _ => PARODY_ITEMS.contains(&def.id),
    };
    if parody {
        Origin::Parody
    } else {
        Origin::Original
    }
}

/// Starter items that are always unlocked on a fresh save. Registry tracks
/// with `Source::Default` (bundled defaults, every custom file) count as
/// unlocked without being stored in the save, so they are not listed here.
pub fn default_items() -> impl Iterator<Item = &'static ItemDef> {
    ITEMS.iter().filter(|i| i.source == Source::Default)
}

/// Whether an item is a playable character.
pub fn is_character(id: &str) -> bool {
    item(id).is_some_and(|i| i.kind == ItemKind::Character)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blurbs_file_matches_the_item_table() {
        for i in ITEMS {
            assert!(
                !blurb(i.id).is_empty(),
                "{} has no blurb (characters: assets/characters/<id>.ini)",
                i.id
            );
        }
        for line in copy::text_lines(include_str!("../assets/blurbs.md")) {
            let (id, text) = line.split_once(':').expect("`item_id: blurb`");
            assert!(
                ITEMS.iter().any(|i| i.id == id.trim()),
                "unknown item id {id:?}"
            );
            assert!(
                !characters::get(id.trim()).is_some(),
                "character {id} keeps its blurb in assets/characters/"
            );
            assert!(text.trim().is_ascii(), "{id}");
        }
    }

    fn all_strings() -> Vec<&'static str> {
        let mut out = Vec::new();
        for i in ITEMS {
            out.extend([i.id, item_name(i), blurb(i.id)]);
        }
        for c in characters() {
            out.extend([c.id, c.name, c.archetype, c.blurb]);
            out.extend(c.reveals.iter().copied());
        }
        for b in BGMS {
            out.extend([b.id, b.title, b.mood]);
        }
        for a in achievements() {
            out.extend([a.id, a.title, a.description]);
        }
        out.extend(copy::subtitles());
        out.extend_from_slice(&[
            copy::TITLE,
            copy::TITLE_PROMPT,
            copy::TITLE_PROMPT_TOUCH,
            copy::PAUSE_TITLE,
            copy::LOCKED_MILESTONE,
        ]);
        out
    }

    #[test]
    fn all_content_strings_ascii() {
        for s in all_strings() {
            assert!(s.is_ascii(), "non-ASCII content: {s}");
        }
    }

    /// Every UI string reachable from the static tables and copy pools. Ids and
    /// MIDI credits are excluded: ids are stable internal keys and owner-supplied
    /// attribution is not a nod.
    fn player_visible_strings() -> Vec<&'static str> {
        let mut out = Vec::new();
        for i in ITEMS {
            out.extend([item_name(i), blurb(i.id)]);
        }
        for c in characters() {
            out.extend([c.name, c.archetype, c.blurb]);
            out.extend(c.reveals.iter().copied());
        }
        for b in BGMS {
            out.extend([b.title, b.mood]);
        }
        for a in achievements() {
            out.extend([a.title, a.description]);
        }
        out.extend(copy::all());
        out
    }

    /// Case-insensitive substring search for a banned name. Short acronyms (`zzz`)
    /// only count when spelled in one case, so the sleeping kaomoji `zzZ` is not read
    /// as the franchise.
    fn spells_banned(s: &str, name: &str) -> bool {
        let hay = s.as_bytes();
        let needle = name.as_bytes();
        let acronym = needle.len() <= 4 && needle.iter().all(u8::is_ascii_alphabetic);
        needle.len() <= hay.len()
            && (0..=hay.len() - needle.len()).any(|i| {
                let span = &hay[i..i + needle.len()];
                span.eq_ignore_ascii_case(needle)
                    && (!acronym
                        || span.iter().all(u8::is_ascii_lowercase)
                        || span.iter().all(u8::is_ascii_uppercase))
            })
    }

    #[test]
    fn no_franchise_names_in_player_visible_text() {
        const BANNED: &[&str] = &[
            "endfield",
            "arknights",
            "blue archive",
            "schale",
            "zenless",
            "zzz",
            "hsr",
            "honkai",
            "star rail",
            "umamusume",
            "wuwa",
            "wuthering",
            "waveplate",
            "genshin",
            "hololive",
        ];
        for s in player_visible_strings() {
            for word in BANNED {
                assert!(
                    !spells_banned(s, word),
                    "franchise name {word:?} in player-visible text: {s}"
                );
            }
        }
    }

    #[test]
    fn pool_counts() {
        let pool = gacha_pool();
        assert_eq!(
            pool.iter()
                .filter(|i| i.kind == ItemKind::Character)
                .count(),
            18
        );
        assert_eq!(pool.iter().filter(|i| i.kind == ItemKind::Bgm).count(), 3);
        assert_eq!(
            pool.iter()
                .filter(|i| i.kind == ItemKind::Background)
                .count(),
            4
        );
        // Signature items are never pullable.
        for (hat, _) in SIGNATURE_ITEMS {
            assert!(
                pool.iter().all(|i| i.id != *hat),
                "{hat} must not be in the gacha pool"
            );
        }
    }

    #[test]
    fn seven_unlockable_backgrounds_plus_default() {
        let all: Vec<&'static ItemDef> = items_of_kind(ItemKind::Background).collect();
        assert_eq!(all.len(), 8);
        assert_eq!(all[0].id, "sketchbook_page");
        assert_eq!(all[0].source, Source::Default);
        let unlocked = all.iter().filter(|i| i.source != Source::Default).count();
        assert_eq!(unlocked, 7);
        let by_source = |s: Source| all.iter().filter(|i| i.source == s).count();
        assert_eq!(by_source(Source::Gacha), 4);
        assert_eq!(by_source(Source::Achievement("viewers_2000")), 1);
        assert_eq!(by_source(Source::Achievement("pulls_50")), 1);
        assert_eq!(by_source(Source::Achievement("all_milestones")), 1);
        for id in [
            "shrine_stairs",
            "city_pop_rooftop",
            "manga_final_chapter",
            "dome_tour_finale",
            "streamer_bedroom",
            "server_farm",
            "hall_of_legends",
        ] {
            assert_eq!(item(id).map(|i| i.kind), Some(ItemKind::Background));
            assert!(backgrounds::def(id).is_some(), "missing bands for {id}");
        }
    }

    #[test]
    fn all_plan_ids_present() {
        for id in [
            "mochi_tan",
            "racco",
            "pebbo",
            "sensei_chan",
            "twin_wan",
            "gnomie_roo",
            "gold_sprint",
            "shore_echo",
            "momo_lop",
            "shroomi",
            "overtime_oto",
            "beep_ko",
            "oni_giri",
            "lotl_lulu",
            "kuji_ra",
            "hazel_hex",
            "vamp_pip",
            "peli_can",
            "chen_ching",
            "visor_rin",
            "mili_mu",
            "usa_peko",
        ] {
            assert!(character(id).is_some(), "missing character {id}");
        }
        for id in [
            "sketchbook_debut",
            "heartbreak_5050",
            "schale_coffee_break",
            "hollow_cassette",
            "turf_final_spurt",
            "endfield_conveyor",
            "pulling_at_3am",
        ] {
            assert!(bgm(id).is_some(), "missing bgm {id}");
        }
        for id in [
            "none",
            "cardboard_crown",
            "stream_headphones",
            "copium_tank",
            "red_superchat_badge",
            "trashcan_lid_hat",
            "golden_whale_crown",
            "grinning_skull_mask",
            "green_striped_sweater",
            "x_hair_clip",
            "shark_tail",
            "victory_ribbon",
            "echo_butterflies",
            "pet_jellyfish",
            "boom_staff",
            "lucky_gems",
            "student_halo",
            "stage_lamp",
            "travel_box",
            "pastel_mic",
            "bass_guitar",
            "pocket_bat",
            "tower_shield",
            "ink_dust",
            "sakura_petals",
            "blue_envelope_tears",
            "gacha_gold_sparks",
            "rgb_gamer_trail",
            "sketchbook_mint",
            "endfield_industrial",
            "idol_stage_pastel",
            "hollow_crt_neon",
            "blue_envelope_stack",
        ] {
            assert!(item(id).is_some(), "missing item {id}");
        }
    }

    #[test]
    fn achievement_items_resolve() {
        for a in achievements() {
            for id in a.reward_items {
                assert!(
                    item(id).is_some(),
                    "achievement {} -> missing item {id}",
                    a.id
                );
            }
        }
        for i in ITEMS {
            if let Source::Achievement(aid) = i.source {
                assert!(
                    achievement(aid).is_some_and(|a| a.reward_items.contains(&i.id)),
                    "item {} -> milestone {aid} must exist and grant it",
                    i.id
                );
            }
        }
    }

    #[test]
    fn ids_unique() {
        let mut ids: Vec<&str> = ITEMS.iter().map(|i| i.id).collect();
        ids.sort_unstable();
        let len = ids.len();
        ids.dedup();
        assert_eq!(len, ids.len());
    }

    #[test]
    fn roster_order_starter_then_the_rest() {
        assert_eq!(characters()[0].id, "mochi_tan");
        for c in characters() {
            assert!(is_character(c.id), "character item missing: {}", c.id);
            assert!(c.name.is_ascii() && c.archetype.is_ascii());
        }
        // Every character item has an INI (and item_name never falls back to "").
        for def in ITEMS.iter().filter(|i| i.kind == ItemKind::Character) {
            assert!(
                characters::get(def.id).is_some(),
                "{} has an item row but no assets/characters/{}.ini",
                def.id,
                def.id
            );
            assert!(!item_name(def).is_empty(), "{} has no name", def.id);
        }
        assert_eq!(
            items_of_kind(ItemKind::Character).count(),
            characters().len()
        );
        assert_eq!(item("mochi_tan").map(|i| i.source), Some(Source::Default));
        for c in &characters()[1..] {
            let expected = match c.id {
                "visor_rin" => Source::Achievement("combo_full_573"),
                "mili_mu" => Source::Achievement("slimes_100"),
                "usa_peko" => Source::Achievement("springs_500"),
                _ => Source::Gacha,
            };
            assert_eq!(item(c.id).map(|i| i.source), Some(expected), "{}", c.id);
        }
    }

    #[test]
    fn origin_classification_is_pinned() {
        // Every character except the starter.
        for c in &characters()[1..] {
            let def = item(c.id).unwrap();
            assert_eq!(origin(def), Origin::Parody, "{}", c.id);
        }
        // The exact non-character parodies: two platform skins and a trail.
        let mut parody: Vec<&str> = ITEMS
            .iter()
            .filter(|i| i.kind != ItemKind::Character && origin(i) == Origin::Parody)
            .map(|i| i.id)
            .collect();
        parody.sort_unstable();
        let mut expected = vec![
            "blue_envelope_stack",
            "blue_envelope_tears",
            "endfield_industrial",
            "green_striped_sweater",
            "grinning_skull_mask",
        ];
        expected.sort_unstable();
        assert_eq!(parody, expected);
        // Every signature item, all 14, carries the signature accent.
        let signature: Vec<&str> = ITEMS
            .iter()
            .filter(|i| origin(i) == Origin::Signature)
            .map(|i| i.id)
            .collect();
        assert_eq!(signature.len(), 14);
        for (hat, _) in SIGNATURE_ITEMS {
            assert!(signature.contains(hat), "{hat} is not a signature item");
        }
        assert_eq!(origin(item("mochi_tan").unwrap()), Origin::Original);
        assert_eq!(origin(item("sakura_petals").unwrap()), Origin::Original);
        assert_eq!(origin(item("pulling_at_3am").unwrap()), Origin::Original);
        assert_eq!(origin(item("sketchbook_debut").unwrap()), Origin::Original);
    }

    #[test]
    fn signature_table_matches_the_hats() {
        // The hat -> oshi table covers exactly the 14 signature items.
        let from_items: Vec<(&str, &str)> = ITEMS
            .iter()
            .filter_map(|i| match i.source {
                Source::Signature(oshi) => Some((i.id, oshi)),
                _ => None,
            })
            .collect();
        assert_eq!(from_items.len(), SIGNATURE_ITEMS.len());
        for (hat, oshi) in &from_items {
            assert_eq!(
                SIGNATURE_ITEMS.iter().find(|(h, _)| h == hat),
                Some(&(*hat, *oshi)),
                "{hat} disagrees with SIGNATURE_ITEMS"
            );
            assert!(character(oshi).is_some(), "{oshi} is not an oshi");
            assert_eq!(signature_item(oshi).map(|d| d.id), Some(*hat));
        }
        for (_, oshi) in SIGNATURE_ITEMS {
            assert_eq!(signature_unlocked_at(oshi, SIGNATURE_COPIES - 1), None);
            assert!(signature_unlocked_at(oshi, SIGNATURE_COPIES).is_some());
        }
        // Oshis without a signature item.
        for oshi in [
            "mochi_tan",
            "momo_lop",
            "overtime_oto",
            "peli_can",
            "chen_ching",
        ] {
            assert!(signature_item(oshi).is_none(), "{oshi}");
        }
    }

    #[test]
    fn bgm_tempos_and_counts() {
        // Seven built-in chiptune tracks; bundled MIDI adds the other three of
        // the ten in DESIGN §4 ("7 original chiptune + 3 owner MIDI").
        assert_eq!(BGMS.len(), 7);
        let bpms: Vec<u32> = BGMS.iter().map(|b| b.bpm).collect();
        assert_eq!(bpms, vec![132, 142, 126, 118, 164, 136, 106]);
    }

    #[test]
    fn defaults_are_defaults() {
        let defaults: Vec<&str> = default_items().map(|i| i.id).collect();
        assert!(defaults.contains(&"mochi_tan"));
        assert!(defaults.contains(&"sketchbook_debut"));
        assert!(defaults.contains(&"heartbreak_5050"));
        assert!(defaults.contains(&"schale_coffee_break"));
        assert!(defaults.contains(&"none"));
        assert!(defaults.contains(&"ink_dust"));
        assert!(defaults.contains(&"sketchbook_mint"));
        assert!(defaults.contains(&"sketchbook_page"));
        assert_eq!(defaults.len(), 8);
    }

    #[test]
    fn kinds_and_lookup() {
        assert_eq!(item("twin_wan").map(|i| i.kind), Some(ItemKind::Character));
        assert_eq!(
            item("rgb_gamer_trail").map(|i| i.kind),
            Some(ItemKind::Trail)
        );
        assert!(item("nope").is_none());
        assert!(is_character("mochi_tan"));
        assert!(!is_character("ink_dust"));
        assert_eq!(items_of_kind(ItemKind::Hat).count(), 24);
        assert_eq!(items_of_kind(ItemKind::Trail).count(), 31);
        assert_eq!(items_of_kind(ItemKind::PlatformSkin).count(), 15);
        assert_eq!(items_of_kind(ItemKind::Bgm).count(), 7);
        assert_eq!(items_of_kind(ItemKind::Character).count(), 22);
        assert_eq!(items_of_kind(ItemKind::Background).count(), 8);
    }

    #[test]
    fn level_unlock_table() {
        assert_eq!(max_outfit(1), 0);
        assert_eq!(max_outfit(OUTFIT_LEVEL), 1);
        assert_eq!(max_outfit(3), 1);
        assert_eq!(max_outfit(OUTFIT2_LEVEL), 2);
        assert_eq!(max_outfit(MAX_CHARACTER_LEVEL), 2);
        assert_eq!(unlock_at(1), "");
        assert_eq!(unlock_at(OUTFIT_LEVEL), "ALT OUTFIT");
        assert_eq!(unlock_at(3), "");
        assert_eq!(unlock_at(4), "");
        assert_eq!(unlock_at(OUTFIT2_LEVEL), "ALT OUTFIT 2");
        // Levels above the last outfit unlock nothing new.
        assert_eq!(unlock_at(MAX_CHARACTER_LEVEL), "");
        assert_eq!(max_outfit(6), 2);
        const { assert!(OUTFIT2_LEVEL < MAX_CHARACTER_LEVEL) };
        const { assert!(OUTFIT_LEVEL < OUTFIT2_LEVEL) };
    }
}
