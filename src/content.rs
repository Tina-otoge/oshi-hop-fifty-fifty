//! Static content tables from DESIGN.md (characters, BGMs, cosmetics,
//! achievements) plus all player-facing copy in `copy`.

pub mod backgrounds;
pub mod copy;
pub mod tracks;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Character,
    Bgm,
    Hat,
    Trail,
    PlatformSkin,
    Background,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rarity {
    B,
    A,
    S,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Default,
    Gacha(Rarity),
    /// Achievement-exclusive unlock; holds the achievement id.
    Achievement(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub struct ItemDef {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ItemKind,
    pub source: Source,
    pub blurb: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Perk {
    ComfyVibes,
    TrashcanDiver,
    PebbleTax,
    BlueEnvelopeDodge,
    DoubleBark,
    FlashFreezeDash,
    FinalSpurt,
    EchoResonance,
}

#[derive(Debug, Clone, Copy)]
pub struct CharacterDef {
    pub id: &'static str,
    pub name: &'static str,
    pub archetype: &'static str,
    pub perk: Perk,
    pub perk_name: &'static str,
    pub perk_desc: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct BgmDef {
    pub id: &'static str,
    pub title: &'static str,
    pub mood: &'static str,
    pub bpm: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct AchievementDef {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub reward_shards: u32,
    pub reward_item: Option<&'static str>,
}

pub static CHARACTERS: &[CharacterDef] = &[
    CharacterDef {
        id: "mochi_tan",
        name: "Mochi-tan",
        archetype: "Indie PNGtuber cat-hoodie",
        perk: Perk::ComfyVibes,
        perk_name: "Comfy Vibes",
        perk_desc: "+5% bonus Shards from run height.",
    },
    CharacterDef {
        id: "racco",
        name: "Racco",
        archetype: "Galactic trashcan trailblazer (HSR)",
        perk: Perk::TrashcanDiver,
        perk_name: "Trashcan Diver",
        perk_desc: "Shard crystal pickups give +4 Shards instead of +3.",
    },
    CharacterDef {
        id: "pebbo",
        name: "Pebbo",
        archetype: "Crystal rock gremlin VTuber",
        perk: Perk::PebbleTax,
        perk_name: "Pebble Tax",
        perk_desc: "Defeating enemies awards +50% extra Shards (rounded up).",
    },
    CharacterDef {
        id: "sensei_chan",
        name: "Sensei-Chan",
        archetype: "Halo academy student (Blue Archive)",
        perk: Perk::BlueEnvelopeDodge,
        perk_name: "Blue Envelope Dodge",
        perk_desc: "Starts every run with a free Whale Shield.",
    },
    CharacterDef {
        id: "twin_wan",
        name: "Twin-Wan",
        archetype: "Chaotic twin-hound VTuber",
        perk: Perk::DoubleBark,
        perk_name: "Double Bark",
        perk_desc: "Springs & Ziplines launch +12% higher; Pellet cooldown -25% (0.21 s).",
    },
    CharacterDef {
        id: "gnomie_roo",
        name: "Gnomie-Roo",
        archetype: "Shark-maid hollow agent (ZZZ)",
        perk: Perk::FlashFreezeDash,
        perk_name: "Flash Freeze Dash",
        perk_desc: "+12% max horizontal speed (425 px/s) and +15% air acceleration.",
    },
    CharacterDef {
        id: "gold_sprint",
        name: "Gold-Sprint",
        archetype: "Chaotic turf horse-girl (Umamusume)",
        perk: Perk::FinalSpurt,
        perk_name: "Final Spurt",
        perk_desc: "Final Spurt Shoes & Echo Halo last +25% longer (3.25 s / 2.0 s).",
    },
    CharacterDef {
        id: "shore_echo",
        name: "Shore-Echo",
        archetype: "Ethereal wave-resonator (WuWa)",
        perk: Perk::EchoResonance,
        perk_name: "Echo Resonance",
        perk_desc: "Normal jump +6% higher and Ghost Ping pads survive 2 bounces.",
    },
];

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
        title: "Schale Coffee Break",
        mood: "Breezy sunny lobby future-chiptune (Blue Archive nod)",
        bpm: 126,
    },
    BgmDef {
        id: "hollow_cassette",
        title: "Hollow Cassette",
        mood: "Funky urban CRT groove (Zenless Zone Zero nod)",
        bpm: 118,
    },
    BgmDef {
        id: "turf_final_spurt",
        title: "Turf Final Spurt",
        mood: "High-energy gallop race fanfare (Umamusume nod)",
        bpm: 164,
    },
    BgmDef {
        id: "endfield_conveyor",
        title: "Endfield Conveyor",
        mood: "Punchy industrial synth-arpeggio (Arknights: Endfield nod)",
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
        name: "Mochi-tan",
        kind: ItemKind::Character,
        source: Source::Default,
        blurb: "Pastel cat-hoodie PNGtuber. Here for chat and snacks.",
    },
    ItemDef {
        id: "sketchbook_debut",
        name: "Sketchbook Debut",
        kind: ItemKind::Bgm,
        source: Source::Default,
        blurb: "Bubbly just-chatting ukulele chiptune.",
    },
    ItemDef {
        id: "none",
        name: "None",
        kind: ItemKind::Hat,
        source: Source::Default,
        blurb: "Nothing on your head. Bold choice.",
    },
    ItemDef {
        id: "ink_dust",
        name: "Ink Dust",
        kind: ItemKind::Trail,
        source: Source::Default,
        blurb: "Soft graphite puffs left behind every bounce.",
    },
    ItemDef {
        id: "sketchbook_mint",
        name: "Sketchbook Mint",
        kind: ItemKind::PlatformSkin,
        source: Source::Default,
        blurb: "Mint and sky-blue sketch pad platforms.",
    },
    ItemDef {
        id: "sketchbook_page",
        name: "Sketchbook Page",
        kind: ItemKind::Background,
        source: Source::Default,
        blurb: "Where every debut starts: graph paper and big dreams.",
    },
    // S-Rank (4 characters).
    ItemDef {
        id: "twin_wan",
        name: "Twin-Wan",
        kind: ItemKind::Character,
        source: Source::Gacha(Rarity::S),
        blurb: "Split-color twin hound. Barks twice, lands once.",
    },
    ItemDef {
        id: "gnomie_roo",
        name: "Gnomie-Roo",
        kind: ItemKind::Character,
        source: Source::Gacha(Rarity::S),
        blurb: "Shark-maid hollow agent with a very chunky tail.",
    },
    ItemDef {
        id: "gold_sprint",
        name: "Gold-Sprint",
        kind: ItemKind::Character,
        source: Source::Gacha(Rarity::S),
        blurb: "Turf horse-girl. Cannot stop sprinting, will not stop.",
    },
    ItemDef {
        id: "shore_echo",
        name: "Shore-Echo",
        kind: ItemKind::Character,
        source: Source::Gacha(Rarity::S),
        blurb: "Wave resonator with butterflies in her hair.",
    },
    // A-Rank (10).
    ItemDef {
        id: "racco",
        name: "Racco",
        kind: ItemKind::Character,
        source: Source::Gacha(Rarity::A),
        blurb: "Galactic trashcan trailblazer. Finds treasure in bins.",
    },
    ItemDef {
        id: "pebbo",
        name: "Pebbo",
        kind: ItemKind::Character,
        source: Source::Gacha(Rarity::A),
        blurb: "Crystal rock gremlin. Collects pebble tax.",
    },
    ItemDef {
        id: "sensei_chan",
        name: "Sensei-Chan",
        kind: ItemKind::Character,
        source: Source::Gacha(Rarity::A),
        blurb: "Halo academy student with immaculate bangs.",
    },
    ItemDef {
        id: "heartbreak_5050",
        name: "50/50 Heartbreak",
        kind: ItemKind::Bgm,
        source: Source::Gacha(Rarity::A),
        blurb: "Upbeat pull anthem for losing the coin flip.",
    },
    ItemDef {
        id: "schale_coffee_break",
        name: "Schale Coffee Break",
        kind: ItemKind::Bgm,
        source: Source::Gacha(Rarity::A),
        blurb: "Sunny lobby chiptune for a quick coffee run.",
    },
    ItemDef {
        id: "hollow_cassette",
        name: "Hollow Cassette",
        kind: ItemKind::Bgm,
        source: Source::Gacha(Rarity::A),
        blurb: "Funky CRT groove from a worn-out tape.",
    },
    ItemDef {
        id: "red_superchat_badge",
        name: "Red Superchat Badge",
        kind: ItemKind::Hat,
        source: Source::Gacha(Rarity::A),
        blurb: "A crimson $50 pill orbiting your head. Classy.",
    },
    ItemDef {
        id: "gacha_gold_sparks",
        name: "Gacha Gold Sparks",
        kind: ItemKind::Trail,
        source: Source::Gacha(Rarity::A),
        blurb: "Four-point gold stars that spin as you rise.",
    },
    ItemDef {
        id: "rgb_gamer_trail",
        name: "RGB Gamer Trail",
        kind: ItemKind::Trail,
        source: Source::Gacha(Rarity::A),
        blurb: "Crisp squares cycling the full gamer rainbow.",
    },
    ItemDef {
        id: "hollow_crt_neon",
        name: "Hollow CRT Neon",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha(Rarity::A),
        blurb: "Charcoal platforms with thick glowing neon trim.",
    },
    ItemDef {
        id: "manga_final_chapter",
        name: "Final Chapter Panel",
        kind: ItemKind::Background,
        source: Source::Gacha(Rarity::A),
        blurb: "Drawn in screentone and pure dramatic tension.",
    },
    ItemDef {
        id: "dome_tour_finale",
        name: "Dome Tour Finale",
        kind: ItemKind::Background,
        source: Source::Gacha(Rarity::A),
        blurb: "Ten thousand penlights, one oshi, zero chill.",
    },
    // B-Rank (9).
    ItemDef {
        id: "turf_final_spurt",
        name: "Turf Final Spurt",
        kind: ItemKind::Bgm,
        source: Source::Gacha(Rarity::B),
        blurb: "Galloping race fanfare. For maximum sprint energy.",
    },
    ItemDef {
        id: "endfield_conveyor",
        name: "Endfield Conveyor",
        kind: ItemKind::Bgm,
        source: Source::Gacha(Rarity::B),
        blurb: "Industrial synth arpeggios that never stop moving.",
    },
    ItemDef {
        id: "cardboard_crown",
        name: "Cardboard Crown",
        kind: ItemKind::Hat,
        source: Source::Gacha(Rarity::B),
        blurb: "A kraft-brown three-point crown. Royalty on a budget.",
    },
    ItemDef {
        id: "stream_headphones",
        name: "Stream Headphones",
        kind: ItemKind::Hat,
        source: Source::Gacha(Rarity::B),
        blurb: "Neon-pink band with cyan earcups. Ready to go live.",
    },
    ItemDef {
        id: "copium_tank",
        name: "Copium Tank",
        kind: ItemKind::Hat,
        source: Source::Gacha(Rarity::B),
        blurb: "Emerald canister strapped to your back. Huff responsibly.",
    },
    ItemDef {
        id: "sakura_petals",
        name: "Sakura Petals",
        kind: ItemKind::Trail,
        source: Source::Gacha(Rarity::B),
        blurb: "Pastel pink diamonds drifting softly behind you.",
    },
    ItemDef {
        id: "blue_envelope_tears",
        name: "Blue Envelope Tears",
        kind: ItemKind::Trail,
        source: Source::Gacha(Rarity::B),
        blurb: "Fluttering blue envelopes. You know exactly why.",
    },
    ItemDef {
        id: "endfield_industrial",
        name: "Endfield Industrial",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha(Rarity::B),
        blurb: "Steel-grey platforms with yellow corner brackets.",
    },
    ItemDef {
        id: "idol_stage_pastel",
        name: "Idol Stage Pastel",
        kind: ItemKind::PlatformSkin,
        source: Source::Gacha(Rarity::B),
        blurb: "Strawberry and sky pastel platforms with a gold star.",
    },
    ItemDef {
        id: "shrine_stairs",
        name: "Thousand-Step Shrine",
        kind: ItemKind::Background,
        source: Source::Gacha(Rarity::B),
        blurb: "Every step up is a prayer for a rate-up.",
    },
    ItemDef {
        id: "city_pop_rooftop",
        name: "City Pop Rooftop",
        kind: ItemKind::Background,
        source: Source::Gacha(Rarity::B),
        blurb: "Lo-fi skyline, synths on, homework off.",
    },
    // Achievement-exclusive items.
    ItemDef {
        id: "pulling_at_3am",
        name: "Pulling At 3AM",
        kind: ItemKind::Bgm,
        source: Source::Achievement("front_page_trending"),
        blurb: "Dreamy late-night lo-fi for the 3AM stream.",
    },
    ItemDef {
        id: "trashcan_lid_hat",
        name: "Trashcan Lid Hat",
        kind: ItemKind::Hat,
        source: Source::Achievement("zero_cycle"),
        blurb: "A tilted silver lid with a little arch handle.",
    },
    ItemDef {
        id: "golden_whale_crown",
        name: "Golden Whale Crown",
        kind: ItemKind::Hat,
        source: Source::Achievement("whale_ascent_5000"),
        blurb: "Gleaming gold crown with a crimson center diamond.",
    },
    ItemDef {
        id: "blue_envelope_stack",
        name: "Blue Envelope Stack",
        kind: ItemKind::PlatformSkin,
        source: Source::Achievement("gacha_addict"),
        blurb: "Crisp white envelopes with blue flap lines and wax seals.",
    },
    ItemDef {
        id: "streamer_bedroom",
        name: "Just Chatting Corner",
        kind: ItemKind::Background,
        source: Source::Achievement("partner_verified"),
        blurb: "A comfy room stream that becomes a 4 AM endurance stream.",
    },
    ItemDef {
        id: "server_farm",
        name: "Rate-Up Server Farm",
        kind: ItemKind::Background,
        source: Source::Achievement("rate_up_regular"),
        blurb: "Where your pulls are decided. The fans hum in 50/50 time.",
    },
];

pub static ACHIEVEMENTS: &[AchievementDef] = &[
    AchievementDef {
        id: "debut_stream",
        name: "Debut Stream",
        desc: "Reach 250m in a single run.",
        reward_shards: 100,
        reward_item: None,
    },
    AchievementDef {
        id: "partner_verified",
        name: "Partner Verified",
        desc: "Reach 1,000m in a single run.",
        reward_shards: 200,
        reward_item: Some("streamer_bedroom"),
    },
    AchievementDef {
        id: "front_page_trending",
        name: "Front Page Trending",
        desc: "Reach 2,500m in a single run.",
        reward_shards: 350,
        reward_item: Some("pulling_at_3am"),
    },
    AchievementDef {
        id: "whale_ascent_5000",
        name: "5000m Whale Ascent",
        desc: "Reach 5,000m in a single run.",
        reward_shards: 600,
        reward_item: Some("golden_whale_crown"),
    },
    AchievementDef {
        id: "first_blood",
        name: "First Blood",
        desc: "Defeat 10 enemies total.",
        reward_shards: 120,
        reward_item: None,
    },
    AchievementDef {
        id: "bouncy_castle",
        name: "Bouncy Castle",
        desc: "Bounce on 25 Hop-Boo Springs total.",
        reward_shards: 150,
        reward_item: None,
    },
    AchievementDef {
        id: "zero_cycle",
        name: "Zero Cycle",
        desc: "Reach 1,000m in a run without firing a single Pellet.",
        reward_shards: 250,
        reward_item: Some("trashcan_lid_hat"),
    },
    AchievementDef {
        id: "gacha_addict",
        name: "Gacha Addict",
        desc: "Perform 30 total pulls on the Banner.",
        reward_shards: 200,
        reward_item: Some("blue_envelope_stack"),
    },
    AchievementDef {
        id: "rate_up_regular",
        name: "Rate-Up Regular",
        desc: "Perform 100 total pulls on the Banner.",
        reward_shards: 300,
        reward_item: Some("server_farm"),
    },
];

pub fn item(id: &str) -> Option<&'static ItemDef> {
    ITEMS
        .iter()
        .find(|i| i.id == id)
        .or_else(|| tracks::registry().and_then(|r| r.item(id)))
}

pub fn character(id: &str) -> Option<&'static CharacterDef> {
    CHARACTERS.iter().find(|c| c.id == id)
}

pub fn bgm(id: &str) -> Option<&'static BgmDef> {
    BGMS.iter()
        .find(|b| b.id == id)
        .or_else(|| tracks::registry().and_then(|r| r.bgm(id)))
}

pub fn achievement(id: &str) -> Option<&'static AchievementDef> {
    ACHIEVEMENTS.iter().find(|a| a.id == id)
}

pub fn items_of_kind(kind: ItemKind) -> impl Iterator<Item = &'static ItemDef> {
    let midi = tracks::registry()
        .map(|reg| reg.items_of_kind(kind))
        .unwrap_or_default();
    ITEMS.iter().filter(move |i| i.kind == kind).chain(midi)
}

/// Gacha-eligible items of a rarity (achievement/default items excluded).
pub fn gacha_pool(r: Rarity) -> Vec<&'static ItemDef> {
    let midi = tracks::registry()
        .map(|reg| reg.gacha_items(r))
        .unwrap_or_default();
    ITEMS
        .iter()
        .filter(|i| i.source == Source::Gacha(r))
        .chain(midi)
        .collect()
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

    fn all_strings() -> Vec<&'static str> {
        let mut out = Vec::new();
        for i in ITEMS {
            out.extend([i.id, i.name, i.blurb]);
        }
        for c in CHARACTERS {
            out.extend([c.id, c.name, c.archetype, c.perk_name, c.perk_desc]);
        }
        for b in BGMS {
            out.extend([b.id, b.title, b.mood]);
        }
        for a in ACHIEVEMENTS {
            out.extend([a.id, a.name, a.desc]);
        }
        out.extend_from_slice(&[
            copy::TITLE,
            copy::SUBTITLE,
            copy::TITLE_PROMPT,
            copy::PAUSE_TITLE,
            copy::LOCKED_CHARACTER_S,
            copy::LOCKED_CHARACTER_A,
            copy::LOCKED_COSMETIC,
            copy::LOCKED_MILESTONE,
            copy::NOT_ENOUGH_SHARDS,
            copy::ALL_OWNED,
        ]);
        out
    }

    #[test]
    fn all_content_strings_ascii() {
        for s in all_strings() {
            assert!(s.is_ascii(), "non-ASCII content: {s}");
        }
    }

    #[test]
    fn pool_counts() {
        assert_eq!(gacha_pool(Rarity::S).len(), 4);
        assert_eq!(gacha_pool(Rarity::A).len(), 12);
        assert_eq!(gacha_pool(Rarity::B).len(), 11);
    }

    #[test]
    fn six_unlockable_backgrounds_plus_default() {
        let all: Vec<&'static ItemDef> = items_of_kind(ItemKind::Background).collect();
        assert_eq!(all.len(), 7);
        assert_eq!(all[0].id, "sketchbook_page");
        assert_eq!(all[0].source, Source::Default);
        let unlocked = all.iter().filter(|i| i.source != Source::Default).count();
        assert_eq!(unlocked, 6);
        let by_source = |s: Source| all.iter().filter(|i| i.source == s).count();
        assert_eq!(by_source(Source::Gacha(Rarity::B)), 2);
        assert_eq!(by_source(Source::Gacha(Rarity::A)), 2);
        assert_eq!(by_source(Source::Achievement("partner_verified")), 1);
        assert_eq!(by_source(Source::Achievement("rate_up_regular")), 1);
        for id in [
            "shrine_stairs",
            "city_pop_rooftop",
            "manga_final_chapter",
            "dome_tour_finale",
            "streamer_bedroom",
            "server_farm",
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
        for id in [
            "debut_stream",
            "partner_verified",
            "front_page_trending",
            "whale_ascent_5000",
            "first_blood",
            "bouncy_castle",
            "zero_cycle",
            "gacha_addict",
            "rate_up_regular",
        ] {
            assert!(achievement(id).is_some(), "missing achievement {id}");
        }
    }

    #[test]
    fn achievement_items_resolve() {
        for a in ACHIEVEMENTS {
            if let Some(id) = a.reward_item {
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
                    achievement(aid).is_some(),
                    "item {} -> missing achievement {aid}",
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
    fn eight_characters_with_perks() {
        assert_eq!(CHARACTERS.len(), 8);
        let mut perks: Vec<Perk> = CHARACTERS.iter().map(|c| c.perk).collect();
        perks.sort_by_key(|p| *p as u8);
        perks.dedup();
        assert_eq!(perks.len(), 8);
    }

    #[test]
    fn bgm_tempos_and_counts() {
        assert_eq!(BGMS.len(), 7);
        let bpms: Vec<u32> = BGMS.iter().map(|b| b.bpm).collect();
        assert_eq!(bpms, vec![132, 142, 126, 118, 164, 136, 106]);
    }

    #[test]
    fn defaults_are_defaults() {
        let defaults: Vec<&str> = default_items().map(|i| i.id).collect();
        assert!(defaults.contains(&"mochi_tan"));
        assert!(defaults.contains(&"sketchbook_debut"));
        assert!(defaults.contains(&"none"));
        assert!(defaults.contains(&"ink_dust"));
        assert!(defaults.contains(&"sketchbook_mint"));
        assert!(defaults.contains(&"sketchbook_page"));
        assert_eq!(defaults.len(), 6);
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
        assert_eq!(items_of_kind(ItemKind::Hat).count(), 7);
        assert_eq!(items_of_kind(ItemKind::Trail).count(), 5);
        assert_eq!(items_of_kind(ItemKind::PlatformSkin).count(), 5);
        assert_eq!(items_of_kind(ItemKind::Bgm).count(), 7);
        assert_eq!(items_of_kind(ItemKind::Character).count(), 8);
        assert_eq!(items_of_kind(ItemKind::Background).count(), 7);
    }
}
