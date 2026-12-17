//! `--gallery` preview of every procedural asset; `--gallery-shot <png>` saves one frame.

use macroquad::input::{KeyCode, is_key_pressed};
use macroquad::math::Vec2;
use macroquad::texture::get_screen_data;
use macroquad::time::get_time;
use macroquad::window::next_frame;

use super::characters::{Pose, draw_character};
use super::cosmetics::{SKIN_IDS, TRAIL_IDS, TrailStyle, draw_trail_particle, trail_spec};
use super::palette as pal;
use super::platforms::{PLATFORM_W, PlatformLook, draw_platform, sample_looks};
use super::trail_paths;
use super::{Align, Fonts, begin_logical, draw_background, draw_text, panel, v2};

/// Roster order, shown `PER_PAGE` at a time.
pub const CHARACTER_IDS: [&str; 22] = [
    "mochi_tan",
    "twin_wan",
    "gnomie_roo",
    "gold_sprint",
    "shore_echo",
    "kuji_ra",
    "hazel_hex",
    "racco",
    "pebbo",
    "sensei_chan",
    "beep_ko",
    "oni_giri",
    "lotl_lulu",
    "momo_lop",
    "shroomi",
    "overtime_oto",
    "vamp_pip",
    "peli_can",
    "chen_ching",
    "visor_rin",
    "mili_mu",
    "usa_peko",
];

pub const PER_PAGE: usize = 8;

pub fn page_count() -> usize {
    CHARACTER_IDS.len().div_ceil(PER_PAGE)
}

pub const HAT_IDS: [&str; 24] = [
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
    "legend_trophy",
];

/// Interactive gallery. Left/Right: skin, Up/Down: sky height, F: facing, Esc: quit.
/// With `shot = Some(path)`, renders a few frames at a fixed time, saves a PNG and returns.
/// `height` / `facing` / `skin` (index into `SKIN_IDS`) set the starting state. `shatter`
/// freezes the Copium Glass shatter animation at that progress (0..1) for QA shots.
pub async fn run(
    shot: Option<String>,
    height: f32,
    facing: f32,
    skin: usize,
    shatter: Option<f32>,
    page: usize,
) {
    let fonts = match Fonts::load() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("font load failed: {e}");
            return;
        }
    };
    let mut skin = skin % SKIN_IDS.len();
    let mut height = height.max(0.0);
    let mut facing = if facing < 0.0 { -1.0 } else { 1.0 };
    let mut page = page.min(page_count() - 1);
    let mut frame = 0u32;
    loop {
        if is_key_pressed(KeyCode::Escape) {
            return;
        }
        if is_key_pressed(KeyCode::PageDown) {
            page = (page + 1) % page_count();
        }
        if is_key_pressed(KeyCode::PageUp) {
            page = (page + page_count() - 1) % page_count();
        }
        if is_key_pressed(KeyCode::Right) {
            skin = (skin + 1) % SKIN_IDS.len();
        }
        if is_key_pressed(KeyCode::Left) {
            skin = (skin + SKIN_IDS.len() - 1) % SKIN_IDS.len();
        }
        if is_key_pressed(KeyCode::Up) {
            height += 1000.0;
        }
        if is_key_pressed(KeyCode::Down) {
            height = (height - 1000.0).max(0.0);
        }
        if is_key_pressed(KeyCode::F) {
            facing = -facing;
        }
        let t = if shot.is_some() {
            1.25
        } else {
            get_time() as f32
        };
        if shatter.is_some() {
            draw_glass_frame(&fonts, SKIN_IDS[skin], height, facing, shatter);
        } else {
            draw_frame(&fonts, SKIN_IDS[skin], height, facing, t, page);
        }
        frame += 1;
        if let Some(path) = &shot
            && frame >= 3
        {
            get_screen_data().export_png(path);
            println!("saved {path}");
            return;
        }
        next_frame().await;
    }
}

/// Focused Copium Glass QA frame: intact pane, frozen mid-shatter pane, and the two Ghost
/// Ping looks at the same skin/height so contrast and readability can be judged.
fn draw_glass_frame(fonts: &Fonts, skin_id: &str, height: f32, facing: f32, shatter: Option<f32>) {
    begin_logical(Vec2::ZERO);
    draw_background(0.0, height, 1.25);
    draw_text(
        &fonts.bold,
        "GLASS QA",
        22.0,
        v2(240.0, 10.0),
        pal::INK,
        Align::Center,
        Some((pal::PAPER, 2.0)),
    );
    let s = shatter.unwrap_or(0.45).clamp(0.01, 1.0);
    let hint = format!(
        "skin: {skin_id}  height: {height}m  facing: {facing:.0}  shatter: {s:.2}  (arrows, F, --shatter)"
    );
    label(fonts, &hint, v2(240.0, 446.0), 11.0);
    let pads: [(&str, PlatformLook); 4] = [
        (
            "Copium Glass intact",
            PlatformLook::CopiumGlass { shatter: 0.0 },
        ),
        (
            "Copium Glass shatter",
            PlatformLook::CopiumGlass { shatter: s },
        ),
        (
            "Ghost Ping deep",
            PlatformLook::GhostPing {
                bounces_left: 1,
                vanish: 0.0,
            },
        ),
        (
            "Ghost Ping hairline",
            PlatformLook::GhostPing {
                bounces_left: 2,
                vanish: 0.0,
            },
        ),
    ];
    for (i, (name, look)) in pads.iter().enumerate() {
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        let c = v2(120.0 + col * 240.0, 130.0 + row * 190.0);
        draw_platform(*look, skin_id, c, PLATFORM_W * 2.0, 1.25);
        label(fonts, name, v2(c.x, c.y + 46.0), 13.0);
    }
}

fn label(fonts: &Fonts, s: &str, pos: Vec2, size: f32) {
    draw_text(
        &fonts.bold,
        s,
        size,
        pos,
        pal::INK,
        Align::Center,
        Some((pal::PAPER, 1.5)),
    );
}

fn draw_frame(fonts: &Fonts, skin_id: &str, height: f32, facing: f32, t: f32, page: usize) {
    begin_logical(Vec2::ZERO);
    draw_background(t * 30.0, height, t);
    draw_text(
        &fonts.bold,
        "OSHI HOP GALLERY",
        22.0,
        v2(240.0, 10.0),
        pal::INK,
        Align::Center,
        Some((pal::PAPER, 2.0)),
    );
    let hint = format!(
        "skin: {skin_id}  height: {height}m  page: {}/{}  (arrows, F, PgUp/PgDn)",
        page + 1,
        page_count()
    );
    label(fonts, &hint, v2(240.0, 446.0), 11.0);

    let start = page * PER_PAGE;
    let ids = &CHARACTER_IDS[start..(start + PER_PAGE).min(CHARACTER_IDS.len())];
    let cycle = (t / 1.5) as usize;
    for (i, id) in ids.iter().enumerate() {
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        let feet = v2(60.0 + col * 120.0, 156.0 + row * 150.0);
        let hat = HAT_IDS[(start + i + cycle) % HAT_IDS.len()];
        let mut pose = Pose::new(feet);
        pose.scale = v2(2.0, 2.0);
        pose.facing = facing;
        pose.time = t + (start + i) as f32 * 0.37;
        pose.rising = i % 2 == 1;
        draw_character(id, hat, &pose);
        label(fonts, id, v2(feet.x, feet.y + 8.0), 11.0);
        draw_text(
            &fonts.regular,
            hat,
            11.0,
            v2(feet.x, feet.y + 22.0),
            pal::MUTED,
            Align::Center,
            None,
        );
    }

    for (i, id) in ids.iter().enumerate() {
        let mut pose = Pose::new(v2(34.0 + i as f32 * 59.0, 412.0));
        pose.facing = if i.is_multiple_of(2) { facing } else { -facing };
        pose.time = t + (start + i) as f32;
        if i == 3 {
            pose.scale = v2(1.22, 0.78);
        } else if i == 4 {
            pose.scale = v2(0.9, 1.12);
        }
        draw_character(id, "none", &pose);
    }

    let looks = sample_looks(t);
    for (i, look) in looks.iter().enumerate() {
        let (col, row) = (i % 4, i / 4);
        let c = v2(60.0 + col as f32 * 120.0, 486.0 + row as f32 * 58.0);
        if let PlatformLook::HopBoo { .. } = look {
            draw_platform(PlatformLook::SketchPad, skin_id, c, PLATFORM_W, t);
            draw_platform(*look, skin_id, v2(c.x, c.y - 7.0), PLATFORM_W, t);
        } else {
            draw_platform(*look, skin_id, c, PLATFORM_W, t);
        }
    }

    const PER_ROW: usize = 16;
    let step = 480.0 / PER_ROW as f32;
    for (i, id) in TRAIL_IDS.iter().enumerate() {
        let (col, row) = (i % PER_ROW, i / PER_ROW);
        let x = step / 2.0 + col as f32 * step;
        let top = 578.0 + row as f32 * 56.0;
        if trail_spec(id).style == TrailStyle::Path {
            trail_paths::draw_demo(id, t, v2(x, top), 40.0);
        } else {
            for k in 0..9u32 {
                let age = ((t * 2.5 + k as f32 / 9.0).fract()).min(0.99);
                let pos = v2(
                    x + ((k * 37) % 11) as f32 - 5.0,
                    top + 6.0 + k as f32 * 4.0 - age * 10.0,
                );
                draw_trail_particle(id, pos, age, k * 7 + i as u32);
            }
        }
        label(fonts, &id[..id.len().min(6)], v2(x, top + 46.0), 7.0);
    }

    panel(macroquad::math::Rect::new(16.0, 694.0, 448.0, 92.0));
    draw_text(
        &fonts.bold,
        "1,240 m",
        34.0,
        v2(30.0, 706.0),
        pal::INK,
        Align::Left,
        None,
    );
    draw_text(
        &fonts.bold,
        "NEW BEST!",
        22.0,
        v2(450.0, 708.0),
        pal::GOLD,
        Align::Right,
        Some((pal::INK, 2.0)),
    );
    draw_text(
        &fonts.bold,
        "RUN IT BACK (R)",
        16.0,
        v2(30.0, 748.0),
        pal::INK,
        Align::Left,
        None,
    );
    let quip = "\"One day, after dinner, my jump arc missed.\"";
    draw_text(
        &fonts.regular,
        quip,
        13.0,
        v2(30.0, 768.0),
        pal::MUTED,
        Align::Left,
        None,
    );
    draw_text(
        &fonts.bold,
        "50/50 IN 3 PULLS",
        11.0,
        v2(450.0, 750.0),
        pal::MONEY,
        Align::Right,
        None,
    );
}
