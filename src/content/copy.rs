//! All user-facing copy from DESIGN.md section 7. Pure ASCII only.

pub const TITLE: &str = "OSHI HOP: 50/50";
pub const SUBTITLE: &str = "A Pity-Fueled Vertical Ascent";
pub const TITLE_PROMPT: &str = "PRESS ENTER OR SPACE TO GO LIVE";

pub const MENU_ITEMS: &[&str] = &[
    "PLAY",
    "CHARACTERS",
    "GACHA & SHOP",
    "WARDROBE",
    "JUKEBOX",
    "MILESTONES",
    "SETTINGS",
    "QUIT",
];

pub const PAUSE_TITLE: &str = "STREAM PAUSED";
pub const PAUSE_ITEMS: &[&str] = &["RESUME", "RESTART", "SETTINGS", "MAIN MENU"];

// Empty / locked states.
pub const LOCKED_CHARACTER_S: &str = "LOCKED - Pull on Banner or Spark for 150";
pub const LOCKED_CHARACTER_A: &str = "LOCKED - Pull on Banner or Spark for 75";
pub const LOCKED_COSMETIC: &str = "LOCKED - Pull on Banner or Buy in Spark Shop";
pub const LOCKED_MILESTONE: &str = "LOCKED - Complete Milestone";
pub const NOT_ENOUGH_MONEY: &str = "NOT ENOUGH MONEY! CLIMB HIGHER!";
pub const ALL_OWNED: &str = "WHALE STATUS ACHIEVED! EVERYTHING OWNED.";

// Unlockable backgrounds (DESIGN-BACKGROUNDS §6).
pub const BACKGROUND_TAB: &str = "BACKGROUNDS";
pub const STAGE_LOCKED: &str = "LOCKED";
pub const LOCKED_BG_PARTNER: &str = "LOCKED - Milestone: Partner Verified (1,000m)";
pub const LOCKED_BG_RATE_UP: &str = "LOCKED - Milestone: Rate-Up Regular (100 pulls)";
pub const PULL_BACKGROUND: &str = "NEW STREAM SET! Chat says it looks expensive.";
pub const NEW_BG_PARTNER: &str = "NEW BACKGROUND: Just Chatting Corner! Equip it in WARDROBE.";
pub const NEW_BG_RATE_UP: &str = "NEW BACKGROUND: Rate-Up Server Farm! Equip it in WARDROBE.";

/// 16 randomized game-over lines (DESIGN 7.2).
pub const GAME_OVER_QUIPS: &[&str] = &[
    "Lost the 50/50 to gravity.",
    "Skill issue? No, clearly a flat-DEF substat roll.",
    "Chat is clipping that fall in 4K.",
    "One day, after dinner, my jump arc missed.",
    "9 blues and 1 broken platform.",
    "Mods, ban that Salt Cloud immediately.",
    "Scuffed stream, see you next vertical!",
    "Should have built more Guts.",
    // nod: Wuthering Waves
    "Out of stamina and out of luck.",
    "Hard pity could not save that landing.",
    "Certified 0-cycle wipeout.",
    "The Pebble Tax has been collected.",
    "The conveyor belt took my dignity.",
    "Nah, I'd bounce. (Did not bounce.)",
    "Copium Glass never holds for long.",
    "Time to blame the ping and run it back.",
];

// Niconico danmaku chat pools (DESIGN 7.3.3). Every line is ASCII and <= 28 chars.

pub const CHAT_AMBIENT: &[&str] = &[
    "www",
    "kusa",
    "888888",
    "W",
    "lets gooo",
    "hi youtube",
    "oshi diff",
    "comfy stream",
    "first time chatter hi",
    "LMAO",
    "clean jump",
    "no scuff today?!",
    "banger bgm",
    "50/50 lost again",
    "saving for next banner",
    "flat DEF energy",
    "wan wan!",
    "pebble tax paid",
    "build more Guts",
    "copium levels rising",
    "wait this is peak",
    "chat is this real",
    "stream lag or skill?",
    "locked in",
    "blue envelope ptsd",
    "0-cycle climb",
];

pub const CHAT_250M: &[&str] = &[
    "250m!!",
    "wait theyre cooking?!",
    "warm up complete",
    "8888",
    "no scuff yet www",
    "debut numbers!",
    "smooth hops",
    "actually playable",
    "keep climbing!",
    "kusa already 250m",
];

pub const CHAT_500M: &[&str] = &[
    "500m!! 888888",
    "drop a hop-boo in chat",
    "halfway to 1k!",
    "W streamer",
    "viewers going up!",
    "my oshi is cracked",
    "no way 500m",
    "clean bounce www",
    "cooking rn",
    "clip that",
];

pub const CHAT_1000M: &[&str] = &[
    "1000M VERIFIED!!",
    "CLIP IT CLIP IT",
    "88888888",
    "PARTNER STREAMER",
    "1K CLUB!!",
    "actual pro gamer?!",
    "WWW",
    "hard pity dodged",
    "chat going crazy",
    "massive W",
];

pub const CHAT_1500M: &[&str] = &[
    "SUNSET ARC!!",
    "pretty sky www",
    "1500m locked in",
    "golden hour buff",
    "anime opening vibes",
    "stay focused!!",
    "888888",
    "no choke pls",
    "peak cinema",
    "my oshi cant miss",
];

pub const CHAT_2500M: &[&str] = &[
    "2500M?! HELLO?!",
    "3am gamer arc",
    "front page trending!",
    "hands shaking rn",
    "88888888",
    // nod: Wuthering Waves
    "infinite stamina arc",
    "unreal movement",
    "CLIP EVERYTHING",
    "s-rank producer skill",
    "WWWWWW",
];

pub const CHAT_3000M: &[&str] = &[
    "NIGHT STREAM VIBES",
    "3000M!! INSANE",
    "dont look down www",
    "starry sky buff",
    "late night zatsudan",
    "88888888",
    "who needs sleep",
    "dark mode unlocked",
    "built different",
    "my heart cant take it",
];

pub const CHAT_5000M: &[&str] = &[
    "5000M WHALE ASCENT!!",
    "ABSOLUTE CINEMA",
    "8888888888",
    "GOLD METEOR ENERGY",
    "HALL OF FAME RUN",
    "I WAS HERE!!",
    "oshi of the year",
    "E6S5 MOVEMENT",
    "WWWWWWWW",
    "actual legend",
];

pub const CHAT_7500M: &[&str] = &[
    "7500M?! NO WAY",
    "WORLD RECORD PACE",
    "is this even legal",
    "8888888888",
    "beyond hard pity",
    "I WAS HERE LIVE",
    "touch grass later",
    "god gamer confirmed",
    "clip the whole VOD",
    "KUSA UNSTOPPABLE",
];

pub const CHAT_NEW_PB: &[&str] = &[
    "NEW PB!! 888888",
    "PERSONAL BEST!!",
    "CLIP IT NOW!!",
    "I WAS HERE",
    "PB DIFF!!",
    "WWWWWW",
    "history made live",
    "beat the record!!",
    "50/50 WON IRL",
    "GOATED RUN",
];

pub const CHAT_SPRING_STREAK: &[&str] = &[
    "BOING BOING www",
    "to the moon!!",
    "hop-boo carried",
    "zipline express!",
    "NYOOM",
    "free elevator kusa",
    "W physics",
    "speedrun strat?!",
    "wheeeee",
];

pub const CHAT_GLASS_BREAK: &[&str] = &[
    "there it goes",
    "glass again?",
    "not the glass",
    "o7 pad",
    "it broke",
    "shattered",
    "another one bites",
    "rip that pad",
    "glass pad down",
    "saw that coming",
];

/// Glass reactions once the chat has had enough (DESIGN 7.3.6).
pub const CHAT_GLASS_BREAK_HOT: &[&str] = &[
    "THE GLASS AGAIN",
    "stop breaking them!!",
    "why is it always glass",
    "glass magnet oshi",
    "ITS ALWAYS GLASS",
    "she hates glass pads",
    "glass collector",
    "all those pads gone??",
    "THE SHATTERING",
    "glass on glass crime",
];

pub const CHAT_GLASS_BREAK_FRENZY: &[&str] = &[
    "GLASS GLASS GLASS",
    "SHE KEEPS DOING IT",
    "GLASS KILLER",
    "MONEY EVERYWHERE",
    "CHAT IS SHAKING",
    "NOT AGAIN NOT AGAIN",
    "GLASS GENOCIDE",
    "THE GLASS CURSE",
    "SCREEN FULL OF MONEY",
    "MY HEART EVERY TIME",
];

/// Special-event announcements and the completion superchat surge (DESIGN §2.7).
pub const CHAT_EVENT: &[&str] = &[
    "EVENT INCOMING",
    "special event!!",
    "what is happening",
    "chat lock in",
    "this is not a drill",
    "event arc",
    "rare event spotted",
    "stream going crazy",
    "everyone focus",
    "clip it clip it",
];

/// Combo 67 surge (docs/chat-triggers.md): the chat celebrates the meme number.
/// Duplicate strings are deliberate: the surge should show SIX SEVEEEEN more than once.
pub const CHAT_COMBO_67: &[&str] = &[
    "SIX SEVEEEEN",
    "6 7",
    "SIX SEVEEEEN",
    "67 67 67",
    "SIX SEVEEEEN",
    "SIX SEVEN",
    "6 7 6 7 6 7",
    "SIX SEVEEEEN",
];

pub const CHAT_POWER_UP: &[&str] = &[
    "FINAL SPURT!!",
    "free height www",
    "PAY TO WIN kusa",
    "whale diff",
    "NYOOOOM",
    "echo buff active",
    "gold luck!!",
    "zoomies activated",
    "skipping floors!!",
    "W item",
];

pub const CHAT_ENEMY_POP: &[&str] = &[
    "BONK",
    "kusa get popped",
    "banned by mods",
    "clean stomp",
    "flat DEF deleted",
    "no salt allowed",
    "clean bonk",
    "skill check passed",
    "rip bozo www",
];

/// Two extra ambient lines per equipped background (DESIGN-BACKGROUNDS §6, optional).
pub const BG_CHAT_SHRINE: &[&str] = &["how many stairs is this", "rate-up prayer sent"];
pub const BG_CHAT_CITY: &[&str] = &["city pop on loop", "skyline is so lofi"];
pub const BG_CHAT_MANGA: &[&str] = &["this is the final chapter", "screentone budget huge"];
pub const BG_CHAT_DOME: &[&str] = &["penlights UP", "encore encore encore"];
pub const BG_CHAT_BEDROOM: &[&str] = &["room tour when", "cute plushies www"];
pub const BG_CHAT_FARM: &[&str] = &["the RNG is listening", "hi server-chan"];

pub const CHAT_NEAR_DEATH: &[&str] = &[
    "WHOA!!",
    "HEART ATTACK www",
    "CLUTCH SAVE!!",
    "monkaS",
    "not even close kusa",
    "MY HEART STOPPED",
    "calculated (copium)",
    "shield diff!!",
    "50/50 SURVIVED",
    "almost clipped!!",
];

/// Shield lost to an enemy hit (docs/chat-triggers.md "Shield lost").
pub const CHAT_SHIELD_LOST: &[&str] = &[
    "shield down!!",
    "the shield broke",
    "o7 shield",
    "rip the shield",
    "shield gone www",
    "that shield had one job",
    "shield diff failed",
    "no more safety net",
    "shield shattered",
    "whale shield popped",
];

/// Shield lost less than 10 s after equipping it (docs/chat-triggers.md "Shield quick loss").
pub const CHAT_SHIELD_QUICK_LOSS: &[&str] = &[
    "10 SECONDS?!",
    "instant shield break",
    "that was fast www",
    "shield speedrun",
    "equip and break??",
    "under 10s shield",
    "new shield who dis",
    "shield lasted 0s",
    "worst shield ever",
    "shield any% lost",
];

// After-death chat pools (DESIGN 7.3.5).

pub const CHAT_LAMENT: &[&str] = &[
    "NOOO",
    "NOOOOOO",
    "pain",
    "chat we lost our oshi",
    "F",
    "F in chat",
    "its so over",
    "rip the run",
    "not like this",
    "gravity diff",
    "so close tho",
    "noooo the pb pace",
    "50/50 lost to the floor",
    "that hurt to watch",
    "sadge",
    "my heart...",
];

pub const CHAT_ENCOURAGE: &[&str] = &[
    "you got this",
    "one more run!!",
    "oshi pls rest",
    "clipping it for highlights",
    "we believe",
    "run it back!!",
    "still my number one oshi",
    "hydrate then retry",
    "next one is the one",
    "chat stays til the end",
    "dont tilt",
    "warm up run, right?",
    "lock in for the next one",
    "proud of you oshi",
    "that was a good run tho",
    "pity builds character",
];

pub const CHAT_PB_DEATH: &[&str] = &[
    "NEW PB THO!!",
    "PB!! even in death",
    "died a legend",
    "new record, rip",
    "888888 PB run",
    "best run ever!!",
    "history was made",
    "we take those",
    "PB diff 888",
    "clip the PB!!",
    "the floor cant take the PB",
    "W run, L landing",
    "record broken, oshi too",
    "taking the PB home",
];

pub const CHAT_SHORT_RUN: &[&str] = &[
    "already??",
    "speedrun to the floor",
    "warm up doesnt count",
    "blink and i missed it",
    "that was the tutorial",
    "lag? sure, lag",
    "was that a stream or a short",
    "early dinner break?",
    "first pad is safe btw",
    "short and sweet www",
    "we saw nothing",
    "0 to 0 real quick",
    "pre-stream check done",
    "intro was cute tho",
];

pub const CHAT_HIGH_RUN: &[&str] = &[
    "respect",
    "that was insane",
    "GG",
    "gg wp",
    "what a climb",
    "legendary stream",
    "standing ovation 8888",
    "top tier run",
    "vod watchers are blessed",
    "sky was the limit",
    "that height tho",
    "i stayed up for this",
    "chat is in awe",
    "clip the whole thing",
];

pub const CHAT_CAUSE_FELL: &[&str] = &[
    "missed the pad",
    "the floor wins again",
    "gravity check failed",
    "where was the platform",
    "just one more pixel",
    "jumped into the void",
    "pad was RIGHT there",
    "wrap-around betrayal",
    "the abyss says hi",
    "down we go",
    "landing not found",
    "thats a long way down",
    "air control diff",
    "wanted to see the bottom",
];

pub const CHAT_CAUSE_ENEMY: &[&str] = &[
    "the slime got you",
    "salt cloud diff",
    "BONKED",
    "lag spike strikes again",
    "ban that enemy",
    "mods do something",
    "ambushed",
    "shouldve stomped it",
    "hitbox was huge",
    "flat DEF? no, flat HP",
    "stomp from ABOVE oshi",
    "the cloud is laughing",
    "enemy diff",
    "rude",
];

pub const CHAT_CAUSE_GLASS: &[&str] = &[
    "the glass pad got you again",
    "it was BAIT",
    "copium glass strikes",
    "trust issues unlocked",
    "glass pad 1 oshi 0",
    "that pad was a lie",
    "never trust shiny pads",
    "it looked so solid",
    "glass cannon pad",
    "cracked under pressure",
    "it said copium on it",
    "we all fell for it",
    "bait spotted too late",
    "shattered like my 50/50",
];

pub const CHAT_WAITING: &[&str] = &[
    "retry button is right there",
    "still here lurking",
    "chat waits patiently",
    "stream tax: 1 more run",
    "is the stream frozen",
    "brb getting snacks",
    "hello? oshi?",
    "run it back pls",
    "lurker checking in",
    "ad break??",
    "we wait",
    "ill wait 8888",
];

/// The lines a quiet stream's one `hello` roll may pick (DESIGN 7.3.3).
pub const CHAT_OPENERS: &[&str] = &["hi youtube", "first time chatter hi", "comfy stream", "W"];

/// Every danmaku pool, for copy checks.
pub const CHAT_POOLS: &[&[&str]] = &[
    CHAT_AMBIENT,
    CHAT_250M,
    CHAT_500M,
    CHAT_1000M,
    CHAT_1500M,
    CHAT_2500M,
    CHAT_3000M,
    CHAT_5000M,
    CHAT_7500M,
    CHAT_NEW_PB,
    CHAT_SPRING_STREAK,
    CHAT_POWER_UP,
    CHAT_ENEMY_POP,
    CHAT_NEAR_DEATH,
    CHAT_LAMENT,
    CHAT_ENCOURAGE,
    CHAT_PB_DEATH,
    CHAT_SHORT_RUN,
    CHAT_HIGH_RUN,
    CHAT_CAUSE_FELL,
    CHAT_CAUSE_ENEMY,
    CHAT_CAUSE_GLASS,
    CHAT_WAITING,
    CHAT_GLASS_BREAK,
    CHAT_GLASS_BREAK_HOT,
    CHAT_GLASS_BREAK_FRENZY,
    CHAT_EVENT,
    CHAT_COMBO_67,
    CHAT_SHIELD_LOST,
    CHAT_SHIELD_QUICK_LOSS,
    BG_CHAT_SHRINE,
    BG_CHAT_CITY,
    BG_CHAT_MANGA,
    BG_CHAT_DOME,
    BG_CHAT_BEDROOM,
    BG_CHAT_FARM,
];

/// Ambient lines added while a specific background is equipped.
pub fn background_chat(bg_id: &str) -> &'static [&'static str] {
    match bg_id {
        "shrine_stairs" => BG_CHAT_SHRINE,
        "city_pop_rooftop" => BG_CHAT_CITY,
        "manga_final_chapter" => BG_CHAT_MANGA,
        "dome_tour_finale" => BG_CHAT_DOME,
        "streamer_bedroom" => BG_CHAT_BEDROOM,
        "server_farm" => BG_CHAT_FARM,
        _ => &[],
    }
}

// Gacha pull result lines (DESIGN 7.4).
pub const PULL_S_WON: &str = "50/50 WON!! GOLD METEOR CAME HOME!";
pub const PULL_S_GUARANTEED: &str = "GUARANTEED PITY PAID OFF! WELCOME HOME!";
pub const PULL_S_LOST: &str = "LOST THE 50/50... NEXT S-RANK IS GUARANTEED!";
pub const PULL_A_BEST: &str = "PURPLE GLOW! SOLID PULL!";
pub const PULL_B_ONLY: &str = "Blue envelope pain. Stay strong, Sensei.";
pub const PULL_DUPLICATE: &str = "Duplicate! Converted into Spark Tokens.";
pub const PULL_DUPLICATE_LEVEL: &str = "Duplicate character! Powered up a level.";

/// The six pull-result lines in DESIGN 7.4 order.
pub const PULL_LINES: &[&str] = &[
    PULL_S_WON,
    PULL_S_GUARANTEED,
    PULL_S_LOST,
    PULL_A_BEST,
    PULL_B_ONLY,
    PULL_DUPLICATE,
];

/// All copy strings, for checks that every user-facing default is ASCII.
pub fn all() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = vec![
        TITLE,
        SUBTITLE,
        TITLE_PROMPT,
        PAUSE_TITLE,
        LOCKED_CHARACTER_S,
        LOCKED_CHARACTER_A,
        LOCKED_COSMETIC,
        LOCKED_MILESTONE,
        NOT_ENOUGH_MONEY,
        ALL_OWNED,
        PULL_S_WON,
        PULL_S_GUARANTEED,
        PULL_S_LOST,
        PULL_A_BEST,
        PULL_B_ONLY,
        PULL_DUPLICATE,
        BACKGROUND_TAB,
        STAGE_LOCKED,
        LOCKED_BG_PARTNER,
        LOCKED_BG_RATE_UP,
        PULL_BACKGROUND,
        NEW_BG_PARTNER,
        NEW_BG_RATE_UP,
    ];
    out.extend_from_slice(MENU_ITEMS);
    out.extend_from_slice(PAUSE_ITEMS);
    out.extend_from_slice(GAME_OVER_QUIPS);
    out.extend_from_slice(PULL_LINES);
    for pool in CHAT_POOLS {
        out.extend_from_slice(pool);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_copy_is_ascii() {
        for s in all() {
            assert!(s.is_ascii(), "non-ASCII copy: {s}");
        }
    }

    #[test]
    fn quip_and_chat_counts() {
        assert_eq!(GAME_OVER_QUIPS.len(), 16);
        assert_eq!(CHAT_AMBIENT.len(), 26);
        assert_eq!(CHAT_SPRING_STREAK.len(), 9);
        assert_eq!(CHAT_ENEMY_POP.len(), 9);
        assert!(!TITLE.is_empty());
    }

    #[test]
    fn chat_lines_are_short_and_unique_per_pool() {
        for pool in CHAT_POOLS {
            // CHAT_COMBO_67 repeats its lines on purpose (combo 67 surge).
            let unique = !std::ptr::eq(*pool, CHAT_COMBO_67);
            for (i, line) in pool.iter().enumerate() {
                assert!(line.len() <= 28, "too long: {line}");
                assert!(line.is_ascii(), "non-ASCII chat: {line}");
                if unique {
                    assert!(!pool[..i].contains(line), "duplicate: {line}");
                }
            }
        }
        for line in CHAT_OPENERS {
            assert!(line.is_ascii() && line.len() <= 28, "{line}");
            assert!(
                CHAT_AMBIENT.contains(line),
                "opener not in the ambient pool"
            );
        }
    }

    #[test]
    fn after_death_pool_sizes() {
        assert_eq!(CHAT_LAMENT.len(), 16);
        assert_eq!(CHAT_ENCOURAGE.len(), 16);
        assert_eq!(CHAT_PB_DEATH.len(), 14);
        assert_eq!(CHAT_SHORT_RUN.len(), 14);
        assert_eq!(CHAT_HIGH_RUN.len(), 14);
        assert_eq!(CHAT_CAUSE_FELL.len(), 14);
        assert_eq!(CHAT_CAUSE_ENEMY.len(), 14);
        assert_eq!(CHAT_CAUSE_GLASS.len(), 14);
        assert_eq!(CHAT_WAITING.len(), 12);
    }

    #[test]
    fn glass_break_pools_grow_with_intensity() {
        assert_eq!(CHAT_GLASS_BREAK.len(), 10);
        assert_eq!(CHAT_GLASS_BREAK_HOT.len(), 10);
        assert_eq!(CHAT_GLASS_BREAK_FRENZY.len(), 10);
    }

    #[test]
    fn shield_loss_pools_have_ten_lines_each() {
        assert_eq!(CHAT_SHIELD_LOST.len(), 10);
        assert_eq!(CHAT_SHIELD_QUICK_LOSS.len(), 10);
    }

    #[test]
    fn each_unlockable_background_has_two_chat_lines() {
        use crate::content::backgrounds;
        for def in backgrounds::BACKGROUNDS {
            let lines = background_chat(def.id);
            if def.id == backgrounds::DEFAULT_ID {
                assert!(lines.is_empty(), "the default has no extra lines");
            } else {
                assert_eq!(lines.len(), 2, "{}", def.id);
            }
        }
    }
}
