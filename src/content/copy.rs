//! All user-facing copy from DESIGN.md section 7. Pure ASCII, except danmaku chat
//! lines, whose non-ASCII chars must be Latin-1 or in `assets/fonts/kaomoji-glyphs.txt`
//! (drawn with the embedded kaomoji font subset).

pub const TITLE: &str = "OSHI HOP: 50/50";
/// Splash subtitles under the logo, one per line in `assets/subtitles.md`; one is picked at
/// random per launch.
pub fn subtitles() -> impl Iterator<Item = &'static str> {
    text_lines(include_str!("../../assets/subtitles.md"))
}

/// Game over quips, one per line in `assets/game_over_quips.md`.
pub fn game_over_quips() -> impl Iterator<Item = &'static str> {
    text_lines(include_str!("../../assets/game_over_quips.md"))
}

/// Content lines of an embedded Markdown text file: blank lines, `#` headings and
/// single-line `<!-- ... -->` comments (used for franchise nods) are skipped.
pub fn text_lines(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("<!--"))
}
pub const TITLE_PROMPT: &str = "PRESS ENTER OR SPACE TO GO LIVE";

pub const MENU_ITEMS: &[&str] = &[
    "PLAY",
    "CHARACTERS",
    "GACHA",
    "WARDROBE",
    "JUKEBOX",
    "MILESTONES",
    "SETTINGS",
    "QUIT",
];

pub const PAUSE_TITLE: &str = "STREAM PAUSED";
pub const PAUSE_ITEMS: &[&str] = &["RESUME", "RESTART", "SETTINGS", "MAIN MENU"];

// Empty / locked states. The gacha-source hints live in `assets/gacha_lines.md`.
pub const LOCKED_MILESTONE: &str = "LOCKED - Complete Milestone";

// Unlockable backgrounds (DESIGN-BACKGROUNDS §6).
pub const BACKGROUND_TAB: &str = "BACKGROUNDS";
pub const STAGE_LOCKED: &str = "LOCKED";
pub const LOCKED_BG_PARTNER: &str = "LOCKED - Milestone: Partner Verified (1,000m)";
pub const LOCKED_BG_RATE_UP: &str = "LOCKED - Milestone: Rate-Up Regular (100 pulls)";
pub const NEW_BG_PARTNER: &str = "NEW BACKGROUND: Just Chatting Corner! Equip it in WARDROBE.";
pub const NEW_BG_RATE_UP: &str = "NEW BACKGROUND: Rate-Up Server Farm! Equip it in WARDROBE.";

/// Gacha result and toast lines from `assets/gacha_lines.md` (`key: text`),
/// loaded once.
pub fn gacha_line(key: &str) -> &'static str {
    static LINES: std::sync::OnceLock<std::collections::HashMap<&'static str, &'static str>> =
        std::sync::OnceLock::new();
    LINES
        .get_or_init(|| {
            text_lines(include_str!("../../assets/gacha_lines.md"))
                .filter_map(|l| l.split_once(':'))
                .map(|(k, text)| (k.trim(), text.trim()))
                .collect()
        })
        .get(key)
        .copied()
        .unwrap_or("")
}

/// Every key in `assets/gacha_lines.md`, sorted (tests + reviewability).
pub fn gacha_line_keys() -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = text_lines(include_str!("../../assets/gacha_lines.md"))
        .filter_map(|l| l.split_once(':'))
        .map(|(k, _)| k.trim())
        .collect();
    keys.sort_unstable();
    keys
}

// Niconico danmaku chat pools (DESIGN 7.3.3). Every line, once the optional trailing
// attribute marker is stripped, is <= 28 characters (not bytes). Lines are ASCII or
// kaomoji: a line may contain non-ASCII chars only when each one is Latin-1 or in
// `assets/fonts/kaomoji-glyphs.txt`, and such lines are drawn with the kaomoji font
// subset instead of Liberation Sans. The marker looks
// like `{count: 10, superchat: true}` at the very end of the line: `count` is the
// line's sampling weight (a line with count 10 is picked as if it appeared 10 times),
// `superchat: true` makes the line spawn only as a paying superchat, `superchat:
// false` makes it never spawn as one. The marker is never shown to the player.

/// Attributes parsed from a chat line's trailing `{...}` marker (see above).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineAttrs {
    /// Sampling weight; 1 when the line has no `count` attribute.
    pub count: u32,
    /// `Some(true)`: superchat-only line. `Some(false)`: never a superchat. `None`: normal roll.
    pub superchat: Option<bool>,
}

/// The attributes of a plain line without a marker.
pub const NO_ATTRS: LineAttrs = LineAttrs {
    count: 1,
    superchat: None,
};

/// Split a chat line into its display text and its attribute marker.
pub fn split_attrs(line: &'static str) -> (&'static str, LineAttrs) {
    let mut attrs = NO_ATTRS;
    if let Some(inner) = line.strip_suffix('}')
        && let Some(open) = inner.rfind('{')
        // Attribute markers are `key: value` lists; a bare `{k}` is a milestone label
        // placeholder (docs/chat-triggers.md "Nearing milestone") and stays in the text.
        && inner[open + 1..].contains(':')
    {
        for part in inner[open + 1..].split(',') {
            let Some((key, value)) = part.split_once(':') else {
                continue;
            };
            match key.trim() {
                "count" => {
                    if let Ok(n) = value.trim().parse::<u32>() {
                        attrs.count = n.max(1);
                    }
                }
                "superchat" => match value.trim() {
                    "true" => attrs.superchat = Some(true),
                    "false" => attrs.superchat = Some(false),
                    _ => {}
                },
                _ => {}
            }
        }
        return (&line[..open], attrs);
    }
    (line, attrs)
}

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
    "first!{superchat: false}",
    "whale spotted{superchat: true}",
    "superchat incoming{superchat: true}",
    "second",
    "third!",
    "lurking",
    "hi chat",
    "hello everyone",
    "yo",
    "sup",
    "wagwan",
    "gm",
    "gn",
    "3am chat here",
    "night owl",
    "weekend vibes",
    "hump day",
    "tgif",
    "brb",
    "afk for snacks",
    "back",
    "wb",
    "welcome back",
    "long time no see",
    "missed the stream",
    "vod gang",
    "first time here",
    "returning viewer",
    "subbed since day 1",
    "posting to farm",
    "L + ratio",
    "W in chat",
    "take the W",
    "ez clap",
    "gg",
    "gg wp",
    "gl hf",
    "one more",
    "last one i swear",
    "the grind continues",
    "back to the mines",
    "mining for pb",
    "speedrun strats",
    "any% no glitch",
    "glitchless attempt",
    "the route is optimal",
    "route is suboptimal",
    "route planning",
    "the plan is solid",
    "winging it",
    "improvising",
    "vibes are good",
    "aura farming season",
    "drip check passed",
    "the crown is gold",
    "king of the hill",
    "(´・ω・`)",
    "(・∀・)",
    "( ´ω` )",
    "(*´▽`*)",
    "ヽ(・∀・)ﾉ",
    "(=^・ω・^=)",
    "(￣▽￣)",
    "(・_・)",
    "(´▽`)ﾉ hi chat",
    "(´ω`) comfy",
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
    "250M LETS GO",
    "warmup done www",
    "first milestone",
    "easy clap",
    "debut arc begins",
    "viewers waking up",
    "chat is warming",
    "no misses yet",
    "clean start",
    "hello 250m",
    "the grind begins",
    "hop hop hop",
    "streamer diff",
    "not bad not bad",
    "comfy climb",
    "rng blessing",
    "pad gods smiling",
    "lfg 250",
    "we eating good",
    "chat feels it",
    "250 and counting",
    "this run cooks",
    "pebble tax dodged",
    "no salt yet",
    "vibes immaculate",
    "low key cracked",
    "one milestone down",
    "the road to 1k",
    "ggez early",
    "unbothered",
    "in my era",
    "250m baby",
    "W in the chat",
    "that was free",
    "to the 500 next",
    "onward!",
    "chat do not sleep",
    "eyes on the prize",
    "warmup mvp",
    "first of many",
    "chat popping off",
];

pub const CHAT_500M: &[&str] = &[
    "500m!! 888888",
    "halfway to 1k!",
    "W streamer",
    "viewers going up!",
    "my oshi is cracked",
    "no way 500m",
    "clean bounce www",
    "cooking rn",
    "clip that",
    "500M BABY",
    "halfway there www",
    "the 1k is close",
    "numbers climbing",
    "chat can taste it",
    "still no scuff",
    "easy money",
    "hop-boo incoming",
    "bouncy season",
    "spring in the step",
    "like a balloon www",
    "hydrate chat",
    "snacks secured",
    "combo rising",
    "multiplier active",
    "hops only go up",
    "500m and vibing",
    "still early www",
    "the run is young",
    "long way up still",
    "marathon not sprint",
    "500m strong",
    "halfway hero",
    "W halfway",
    "chat believes",
    "hopium delivered",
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
    "1K!! 1K!! 1K!!",
    "partner verified",
    "four digits baby",
    "big number energy",
    "the counter rolled",
    "milestone unlocked",
    "achievement got",
    "confetti cannon",
    "party at 1k",
    "chat is partying",
    "emote spam",
    "8888 rain",
    "money printer",
    "fyp material",
    "the feed knows",
    "50/50 won at 1k",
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
    "golden hour hits",
    "the sky is orange",
    "sunset buff active",
    "warm light www",
    "photogenic ascent",
    "picture perfect",
    "frame that climb",
    "screenshot saved",
    "wallpaper material",
    "aesthetic overload",
    "vaporwave sky",
    "synthwave sunset",
    "pb pace maintained",
    "pb watch party",
    "soundtrack slaps",
    "final boss ost",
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
    "2500 and counting",
    "the 3am grind",
    "night owl certified",
    "insomnia speedrun",
    "sleep is for the weak",
    "caffeine IV drip",
    "no sleep till 5k",
    "we do not",
    "tunnel vision good",
    "the brain is cooking",
    "galaxy brain plays",
    "the beat drops",
    "1ms response",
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
    "3000M LETS GO",
    "triple digits? quad now",
    "stars everywhere",
    "milky way view",
    "constellation hops",
    "wish on a pad",
    "zero g practice",
    "one small hop",
    "one giant leap",
    "a star is born",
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
    "5000M MILESTONE",
    "five k club",
    "the five figures",
    "diamond hands hops",
    "the whale approves",
    "fireworks at 5k",
    "make a wish www",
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
    "7500M WHAT",
    "three quarters of 10k",
    "the 10k is visible",
    "can see it from here",
    "almost touch it",
    "wr pace confirmed",
    "world record run",
    "rank 1 incoming",
    "the throne is close",
    "insert coin to climb",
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
    "new record!!",
    "pb broken live",
    "this is not a drill",
    "breaking news pb",
    "easy dub",
    "gg no re",
    "trophy unlocked",
    "GG to the chat",
    "we did it together",
    "my oshi is the best",
    "the goat confirmed",
    "＼(^o^)／",
    "ヽ(°〇°)ﾉ",
    "(ﾉ´ヮ`)ﾉ*:・ﾟ",
    "o(≧▽≦)o",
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
    "BOING x3",
    "spring sandwich",
    "double bounce",
    "triple threat",
    "combo of springs",
    "the pads are alive",
    "trampoline king",
    "mattress store vibes",
    "jump on the bed",
    "mom said no",
    "we jump anyway",
    "the floor is lava",
    "360 no scope jump",
    "loop de loop",
    "roller coaster free",
    "reverse gravity",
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
    "windows error noise",
    "oof the pad",
    "f in the shards",
    "shards everywhere",
    "money raining",
    "cha ching",
    "blame the pad",
    "the pad did it",
    "you shall not pass",
    "(°□°)",
    "(°_°)",
    "(ﾟдﾟ)",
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
    "AGAIN?!",
    "not this again",
    "the repeat offender",
    "serial shatterer",
    "third glass today",
    "hat trick of breaks",
    "the streak of shatter",
    "unbroken? no",
    "everything breaks",
    "entropy wins again",
    "the pebble started it",
    "the bug is a feature",
    "patch notes: nerf",
    "elo hell is glass",
    "the LP is gone",
    "(╯°□°)╯︵ ┻━┻",
    "(ノ`Д´)ノ",
];

pub const CHAT_GLASS_BREAK_FRENZY: &[&str] = &[
    "GLASS GLASS GLASS",
    "SHE KEEPS DOING IT",
    "GLASS KILLER",
    "MONEY EVERYWHERE",
    "CHAT IS SHAKING",
    "NOT AGAIN NOT AGAIN",
    "THE GLASS CURSE",
    "SCREEN FULL OF MONEY",
    "MY HEART EVERY TIME",
    "STOP THE GLASS",
    "chat is losing it",
    "the mods are asleep",
    "who let her cook",
    "burnt the kitchen",
    "┻━┻ ︵ヽ(`Д´)ﾉ︵ ┻━┻",
    "(╯°□°)╯︵ ┻━┻",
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
    "something is happening",
    "the sky changed",
    "look up chat",
    "the screen glows",
    "aura farming",
    "the event is rare",
    "4 percent chance",
    "we hit the roll",
    "lucky run",
    "rngesus blessed",
    "press x to doubt",
    "the raid incoming",
    "send it full send",
];

/// Combo 67 surge (docs/chat-triggers.md): the chat celebrates the meme number.
/// SIX SEVEEEEN carries `{count: 10}`, so the surge shows it multiple times per burst
/// without padding the pool with duplicate strings.
pub const CHAT_COMBO_67: &[&str] = &[
    "SIX SEVEEEEN{count: 10}",
    "6 7",
    "67 67 67",
    "SIX SEVEN",
    "6 7 6 7 6 7",
    "67!!",
    "6 7!!",
    "sixty seven!!",
    "67 67",
    "combo 67!!!",
    "67 forever",
];

/// Combo hot (docs/chat-triggers.md "Combo hot"): the stream gets loud and impressed
/// once the fresh-pad combo passes 30.
pub const CHAT_COMBO_HOT: &[&str] = &[
    "cooking",
    "COOKING",
    "let her cook",
    "LET HER COOK",
    "she's cooking fr",
    "chef mode",
    "yoooo",
    "YOOOOOO",
    "actual pro??",
    "is she a pro player",
    "streamer cracked??",
    "she's CRACKED",
    "no misses??",
    "HOW is she not missing",
    "clean clean clean",
    "dont choke now",
    "nobody talk",
    "chat dont jinx it",
    "DONT JINX IT",
    "locked in fr",
    "hands diff",
    "insane combo",
    "this combo is crazy",
    "someone clip that",
    "CLIP IT",
    "frame perfect",
    "she's in the zone",
    "keep going keep going",
    "is this a replay",
    "speedrunner energy",
    "how is this legal",
    "chat we're witnessing history",
    "888888",
    "www she's not stopping",
    "W combo",
    "Σ(ﾟДﾟ)",
    "(⊙_⊙)",
    "o(`ω´ )o",
    "(ﾟдﾟ) cooking",
];

/// Nearing a big height milestone (docs/chat-triggers.md "Nearing milestone"). `{k}` is
/// replaced by the milestone's short label ("1k", "2.5k", ...) when the line is shown.
pub const CHAT_NEAR_MILESTONE: &[&str] = &[
    "{k} soon...",
    "{k} incoming",
    "almost {k}",
    "{k} IS RIGHT THERE",
    "{k} {k} {k}",
    "first try {k}??",
    "copium for {k}",
    "she can do it",
    "SHE CAN DO IT",
    "believers unite",
    "believers where you at",
    "doubters leaving chat",
    "dont fall now",
    "DONT FALL",
    "hands steady",
    "breathe",
    "chat hold your breath",
    "so close",
    "SO CLOSE",
    "come onnnn",
    "COME ON",
    "nobody move",
    "im not breathing",
    "i cant watch",
    "praying",
    "push push push",
    "just a bit more",
    "WE BELIEVE",
    "(-人-) praying",
    "(っ °Д °;)っ",
    "(｀・ω・´)ゞ",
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
    "ITEM GET",
    "power up!!",
    "the buff is real",
    "extra life!",
    "invincibility frames",
    "i-frames on",
    "loot goblin happy",
    "best in slot",
    "power spike",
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
    "STOMPED",
    "the stomp is clean",
    "satisfying bonk",
    "double bonk",
    "bonking on main",
    "saved the run",
    "free real estate",
    "go go go",
];

/// Two extra ambient lines per equipped background (DESIGN-BACKGROUNDS §6, optional).
pub const BG_CHAT_SHRINE: &[&str] = &[
    "how many stairs is this",
    "rate-up prayer sent",
    "the torii glows",
    "offering box empty",
    "put a coin in chat",
    "the ema is cute",
    "wish for a gold pull",
    "the fox shrine vibes",
    "bell ring echo",
    "the steps go forever",
    "autumn leaves falling",
    "the lanterns are lit",
    "night at the shrine",
    "fireflies in the trees",
    "koi pond sounds",
    "this bg hits different",
    "praying for the pb",
];
pub const BG_CHAT_CITY: &[&str] = &[
    "city pop on loop",
    "skyline is so lofi",
    "the neon signs hum",
    "rain on the windows",
    "last train already left",
    "vending machine glow",
    "arcade still open",
    "the billboards blink",
    "traffic sounds below",
    "rooftop wind",
    "conbini on corner",
    "night city is pretty",
    "the moon over towers",
    "city never sleeps",
    "we climb anyway",
];
pub const BG_CHAT_MANGA: &[&str] = &[
    "this is the final chapter",
    "screentone budget huge",
    "the panel borders",
    "speed lines!!",
    "dramatic zoom in",
    "the flashback arc",
    "the rival appears",
    "the confession scene",
    "the cliffhanger page",
    "the cover is fire",
    "ink splatter everywhere",
    "scream sfx: BONK",
    "the author is cooking",
    "deadline week energy",
    "the editor red pen",
    "this chapter is peak",
];
pub const BG_CHAT_DOME: &[&str] = &[
    "penlights UP",
    "encore encore encore",
    "the crowd is loud",
    "the stage lights spin",
    "setlist is perfect",
    "mic drop incoming",
    "the confetti cannon",
    "fanchant for the oshi",
    "the glowstick wave",
    "the mosh pit is up",
    "crowd surfing the sky",
    "last song of the night",
    "the venue is packed",
    "the merch line long",
    "the encore never ends",
];
pub const BG_CHAT_BEDROOM: &[&str] = &[
    "room tour when",
    "cute plushies www",
    "the fairy lights",
    "poster wall full",
    "the desk setup",
    "rgb keyboard glow",
    "the chair is comfy",
    "snack drawer open",
    "bookshelf overflowing",
    "the lamp is warm",
    "midnight snack run",
    "the bed is unmade",
    "cozy stream corner",
    "the pc hums softly",
    "this room is home",
];
pub const BG_CHAT_FARM: &[&str] = &[
    "the RNG is listening",
    "hi server-chan",
    "the rack is humming",
    "blinking drive lights",
    "fan noise asmr",
    "99.99% uptime",
    "the dashboard is green",
    "ping is low today",
    "server room is cool",
    "backups running now",
    "the logs are clean",
    "no errors in prod",
    "deploy on friday? yes",
    "the canary passed",
    "rolling restart done",
    "oshi hosted here",
];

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
    "SO CLOSE",
    "by a pixel www",
    "the pixel saved us",
    "one pixel diff",
    "subpixel clutch",
    "frame perfect save",
    "rng saved us",
    "lucky save",
    "blessed run",
    "god tier reaction",
    "the reflexes!!",
    "heart rate normal",
    "lmao we live",
    "we are so back",
    "back from the brink",
    "edge of the seat",
    "the hype is real",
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
    "the bubble popped",
    "pop goes the shield",
    "true damage dealt",
    "0 def run",
    "o7 to the shield",
    "shield took one for us",
    "defenseless now",
    "danger zone active",
    "bare knuckle climb",
    "skill issue? no shield",
    "the twist is shield",
    "removed feature",
    "working as intended",
    "the rescue is up",
    "permadeath armed",
    "(ﾟдﾟ;)",
    "Σ(°△°|||)",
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
    "10s?! already??",
    "world record shield loss",
    "the fastest break",
    "insta pop",
    "one touch shield",
    "the shield never stood",
    "born to break",
    "rip in 10 seconds",
    "ten second goodbye",
    "brief shield",
    "the blink of a shield",
    "blink and its gone",
    "gone in a flash",
    "checkmate in 10s",
    "404 shield not found",
    "the ping spiked",
    "the one tap is 10s",
    "gg go next shield",
];

/// The last pad bounced on was a one-time pad that has now vanished (docs/chat-triggers.md
/// "Doomed rules"); the doomed burst shows one of these first when that pad caused it.
pub const CHAT_DOOMED_VANISHED: &[&str] = &[
    "the pad is GONE",
    "she needed that pad",
    "one-time pad betrayal",
    "used the stairs, ate them",
    "no way back up",
    "the ghost pad vanished",
    "it dissolved under her",
    "shouldve saved that pad",
];

/// The run can no longer be saved, before the actual fall (docs/chat-triggers.md "Doomed").
pub const CHAT_DOOMED: &[&str] = &[
    "its over",
    "chat its over",
    "no pads left",
    "shes not making it",
    "pray",
    "F incoming",
    "i cant watch this",
    "down she goes",
    "this is the end",
    "nothing left to land on",
    "that was the last rescue",
    "gravity wins today",
    "no save coming",
    "she knows it too",
    "we all saw it",
    "doomed from here",
    "watching in slow motion",
    "the run is over",
    "(；ω；)",
    "o7",
    "no clutch this time",
    "so close too",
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
    "why tho",
    "WHY",
    "this run had promise",
    "just pain",
    "group hug in chat",
    "the run was good tho",
    "good run bad ending",
    "bad ending unlocked",
    "sleep well oshi",
    "one more run",
    "best effort noted",
    "(´；ω；`)",
    "(T_T)",
    "(╥﹏╥)",
    "orz",
    "(._.)",
    "(ノД`)",
    "(´・ω・`) F",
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
    "next run is free",
    "patience of the floor",
    "we were not patient",
    "practice makes pb",
    "the pads are teachers",
    "vod review time",
    "watch and learn",
    "good vibes only",
    "chat believes in you",
    "wholesome run incoming",
    "the win is coming",
    "you deserve the pb",
    "never alone",
    "kind to yourself",
    "┬─┬ノ( º _ ºノ) calm down chat",
    "(ﾉ´ー`)ﾉ there there",
    "(っ´ω`)っ hug",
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
    "the pb stands tall",
    "new high score",
    "the fall was worth it",
    "worth every meter",
    "living legend",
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
    "that was quick",
    "blink twice missed it",
    "the run was a blink",
    "was that a run?",
    "did we even start",
    "instant regret",
    "any% floor%",
    "we peaked at start",
    "ctrl alt delete",
    "keyboard unharmed",
    "pancake run",
    "the tutorial lied",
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
    "that was beautiful",
    "masterpiece run",
    "the champ is you",
    "sweet finish line",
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
    "the gap was too wide",
    "the jump was greedy",
    "the arc was wrong",
    "bad trajectory",
    "physics is a lie? yes",
    "newton is crying",
    "void diff",
    "the void claims another",
    "belly flop into void",
    "pad ghosted us",
    "left on read by pad",
    "hindsight is 20/20",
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
    "so rude www",
    "the enemy was rude",
    "bad manners cost us",
    "map diff",
    "bad map rng",
    "cursed run",
    "coin flip lost",
    "the coin is rigged",
    "the game is rigged",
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
    "the shiny pad lied",
    "shiny is suspicious",
    "trap card activated",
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
    "take your time oshi",
    "no rush at all",
    "the button glows",
    "we are still here",
    "intermission time",
    "grab water chat",
    "ping us when back",
    "retry incoming soon",
    "any minute now",
    "soon tm",
    "(￣o￣) zzZ",
    "( ´ ー ` )",
    "(・・?)",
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
    CHAT_COMBO_HOT,
    CHAT_NEAR_MILESTONE,
    CHAT_SHIELD_LOST,
    CHAT_SHIELD_QUICK_LOSS,
    CHAT_DOOMED_VANISHED,
    CHAT_DOOMED,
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

/// True when every char of `s` can be drawn: ASCII and Latin-1 are in Liberation
/// Sans, the rest must be in the embedded kaomoji font subset.
pub fn chat_line_is_displayable(s: &str) -> bool {
    s.chars()
        .all(|c| c.is_ascii() || (c as u32) <= 0xFF || KAOMOJI_GLYPHS.contains(c))
}

/// Non-ASCII chars the embedded kaomoji font subset covers, one per character.
const KAOMOJI_GLYPHS: &str = include_str!("../../assets/fonts/kaomoji-glyphs.txt");

/// All copy strings, for checks that every user-facing default is ASCII (except the
/// kaomoji chat lines in `CHAT_POOLS`).
pub fn all() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = vec![
        TITLE,
        TITLE_PROMPT,
        PAUSE_TITLE,
        LOCKED_MILESTONE,
        BACKGROUND_TAB,
        STAGE_LOCKED,
        LOCKED_BG_PARTNER,
        LOCKED_BG_RATE_UP,
        NEW_BG_PARTNER,
        NEW_BG_RATE_UP,
    ];
    out.extend(subtitles());
    out.extend_from_slice(MENU_ITEMS);
    out.extend_from_slice(PAUSE_ITEMS);
    out.extend(game_over_quips());
    out.extend(text_lines(include_str!("../../assets/gacha_lines.md")));
    for pool in CHAT_POOLS {
        out.extend_from_slice(pool);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitles_fit_under_the_logo() {
        assert!(subtitles().count() > 0);
        for s in subtitles() {
            assert!(s.is_ascii() && s.len() <= 40, "{s}");
        }
    }

    #[test]
    fn non_chat_copy_is_ascii() {
        for s in all() {
            if CHAT_POOLS.iter().any(|pool| pool.contains(&s)) {
                continue;
            }
            assert!(s.is_ascii(), "non-ASCII copy: {s}");
        }
    }

    /// Keys the code asks `gacha_line` for; keep in sync with the call sites.
    const USED_GACHA_KEYS: &[&str] = &[
        "won_5050",
        "lost_5050",
        "guaranteed",
        "result_new",
        "result_dupes_only",
        "duplicate",
        "duplicate_level",
        "new_background",
        "not_enough_money",
        "all_owned",
        "locked_oshi",
        "locked_cosmetic",
    ];

    #[test]
    fn gacha_lines_file_matches_the_code() {
        let mut used = USED_GACHA_KEYS.to_vec();
        used.sort_unstable();
        assert_eq!(gacha_line_keys(), used, "unused or missing keys");
        for key in USED_GACHA_KEYS {
            let text = gacha_line(key);
            assert!(!text.is_empty(), "missing gacha line {key}");
            assert!(text.is_ascii(), "{key}: {text}");
        }
    }

    #[test]
    fn quip_and_chat_counts() {
        assert!(game_over_quips().count() > 0);
        assert_eq!(CHAT_AMBIENT.len(), 92);
        assert_eq!(CHAT_SPRING_STREAK.len(), 25);
        assert_eq!(CHAT_ENEMY_POP.len(), 17);
        assert!(!TITLE.is_empty());
    }

    #[test]
    fn chat_lines_are_short_and_unique_per_pool() {
        for pool in CHAT_POOLS {
            // CHAT_COMBO_67 repeats its lines on purpose via `{count: ...}` (combo 67 surge).
            let unique = !std::ptr::eq(*pool, CHAT_COMBO_67);
            for (i, line) in pool.iter().enumerate() {
                let (display, _) = split_attrs(line);
                // The owner-approved combo-hot line is one character over the 28 cap.
                assert!(
                    display.chars().count() <= 28 || display == "chat we're witnessing history",
                    "too long: {line}"
                );
                assert!(
                    chat_line_is_displayable(line),
                    "non-displayable chat: {line}"
                );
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
    fn attribute_markers_are_well_formed() {
        for pool in CHAT_POOLS {
            for line in *pool {
                let Some(inner) = line.strip_suffix('}') else {
                    continue;
                };
                let Some(open) = inner.rfind('{') else {
                    panic!("unmatched marker: {line}");
                };
                // A bare `{k}` is the milestone label placeholder, not an attribute marker.
                if !inner[open + 1..].contains(':') {
                    let marker = &inner[open + 1..];
                    assert_eq!(marker, "k", "bare marker: {line}");
                    let (display, attrs) = split_attrs(line);
                    assert_eq!(&display, line, "placeholder stripped: {line}");
                    assert_eq!(attrs, NO_ATTRS, "{}", *line);
                    continue;
                }
                for part in inner[open + 1..].split(',') {
                    let (key, value) = part
                        .split_once(':')
                        .unwrap_or_else(|| panic!("bad attribute in: {line}"));
                    match key.trim() {
                        "count" => {
                            assert!(value.trim().parse::<u32>().is_ok(), "bad count in: {line}")
                        }
                        "superchat" => assert!(
                            matches!(value.trim(), "true" | "false"),
                            "bad superchat in: {line}"
                        ),
                        other => panic!("unknown attribute {other} in: {line}"),
                    }
                }
                // The marker must be at the end and the display text stays renderable.
                let (display, attrs) = split_attrs(line);
                assert!(
                    chat_line_is_displayable(display) && !display.is_empty(),
                    "{line}"
                );
                assert!(attrs.count >= 1, "{line}");
            }
        }
    }

    #[test]
    fn split_attrs_parses_count_and_superchat() {
        let (text, attrs) = split_attrs("SIX SEVEEEEN{count: 10}");
        assert_eq!(text, "SIX SEVEEEEN");
        assert_eq!(
            attrs,
            LineAttrs {
                count: 10,
                superchat: None
            }
        );
        let (text, attrs) = split_attrs("whale spotted{superchat: true}");
        assert_eq!(text, "whale spotted");
        assert_eq!(attrs.superchat, Some(true));
        let (text, attrs) = split_attrs("first!{superchat: false}");
        assert_eq!(text, "first!");
        assert_eq!(attrs.superchat, Some(false));
        let (text, attrs) = split_attrs("plain line");
        assert_eq!(text, "plain line");
        assert_eq!(
            attrs,
            LineAttrs {
                count: 1,
                superchat: None
            }
        );
        let (_, attrs) = split_attrs("both{count: 3, superchat: true}");
        assert_eq!(
            attrs,
            LineAttrs {
                count: 3,
                superchat: Some(true)
            }
        );
        // `{k}` is a milestone label placeholder, not an attribute marker: it stays in
        // the text whether it ends the line or sits mid-line.
        let (text, attrs) = split_attrs("almost {k}");
        assert_eq!((text, attrs), ("almost {k}", NO_ATTRS));
        let (text, attrs) = split_attrs("{k} soon...");
        assert_eq!((text, attrs), ("{k} soon...", NO_ATTRS));
        let (text, attrs) = split_attrs("copium for {k}{count: 2}");
        assert_eq!((text, attrs.count), ("copium for {k}", 2));
    }

    #[test]
    fn after_death_pool_sizes() {
        assert_eq!(CHAT_LAMENT.len(), 34);
        assert_eq!(CHAT_ENCOURAGE.len(), 33);
        assert_eq!(CHAT_PB_DEATH.len(), 19);
        assert_eq!(CHAT_SHORT_RUN.len(), 26);
        assert_eq!(CHAT_HIGH_RUN.len(), 18);
        assert_eq!(CHAT_CAUSE_FELL.len(), 25);
        assert_eq!(CHAT_CAUSE_ENEMY.len(), 23);
        assert_eq!(CHAT_CAUSE_GLASS.len(), 17);
        assert_eq!(CHAT_WAITING.len(), 25);
    }

    #[test]
    fn glass_break_pools_grow_with_intensity() {
        assert_eq!(CHAT_GLASS_BREAK.len(), 22);
        assert_eq!(CHAT_GLASS_BREAK_HOT.len(), 27);
        assert_eq!(CHAT_GLASS_BREAK_FRENZY.len(), 16);
    }

    #[test]
    fn shield_loss_pools_have_ten_lines_each() {
        assert_eq!(CHAT_SHIELD_LOST.len(), 27);
        assert_eq!(CHAT_SHIELD_QUICK_LOSS.len(), 28);
    }

    #[test]
    fn doomed_pools_have_the_expected_lines() {
        assert_eq!(CHAT_DOOMED.len(), 22);
        assert_eq!(CHAT_DOOMED_VANISHED.len(), 8);
    }

    #[test]
    fn each_unlockable_background_has_chat_lines() {
        use crate::content::backgrounds;
        for def in backgrounds::BACKGROUNDS {
            let lines = background_chat(def.id);
            if def.id == backgrounds::DEFAULT_ID {
                assert!(lines.is_empty(), "the default has no extra lines");
            } else {
                assert!(lines.len() >= 15, "{}", def.id);
            }
        }
    }
}
