#[cfg(not(target_os = "android"))]
use macroquad::Window;
use macroquad::window::Conf;
use slop_doodlejump::app;
#[cfg(not(target_os = "android"))]
use slop_doodlejump::content;
#[cfg(not(target_os = "android"))]
use slop_doodlejump::render;

/// Desktop window: the 480x1040 canvas scaled to 960 px tall, so it fits a 1080p
/// screen with its taskbar and title bar.
const WINDOW_W: i32 = 443;
const WINDOW_H: i32 = 960;

fn window_conf() -> Conf {
    Conf {
        window_title: "OSHI HOP: 50/50".to_owned(),
        window_width: WINDOW_W,
        window_height: WINDOW_H,
        high_dpi: true,
        window_resizable: true,
        // miniquad's EGL setup asserts on a matching config, and not every Android
        // GPU/driver exposes 4x MSAA ones; phones' high DPI hides the aliasing anyway.
        sample_count: if cfg!(target_os = "android") { 1 } else { 4 },
        fullscreen: cfg!(target_os = "android"),
        ..Default::default()
    }
}

/// Captures render the canvas at its native 480x1040.
#[cfg(not(target_os = "android"))]
fn capture_conf() -> Conf {
    Conf {
        window_width: render::LOGICAL_W as i32,
        window_height: render::LOGICAL_H as i32,
        ..window_conf()
    }
}

#[cfg(target_os = "android")]
#[macroquad::main(window_conf)]
async fn main() {
    app::run(false, None, None).await;
}

#[cfg(not(target_os = "android"))]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--help") {
        print_help();
        return;
    }
    // Captures default to silent: agents take many of them and nobody wants the BGM blasting.
    let capture = [
        "--screen-shot",
        "--banner-shot",
        "--gallery-shot",
        "--gallery",
        "--logo",
        "--characters",
        "--icon",
        "--icon-android",
    ]
    .iter()
    .any(|flag| args.iter().any(|a| a == flag));
    match (arg_value(&args, "--volume"), capture) {
        (Some(volume), _) => slop_doodlejump::audio::override_master_volume(volume),
        (None, true) => slop_doodlejump::audio::override_master_volume(0.0),
        (None, false) => {}
    }
    if args.iter().any(|a| a == "--test-music-render") {
        slop_doodlejump::content::tracks::install_default();
        let (samples, envelope_bytes) = slop_doodlejump::audio::render_and_analyze_for_smoke();
        println!("smoke ok ({samples} audio samples rendered, {envelope_bytes} spectrum bytes)");
        return;
    }
    if args.iter().any(|a| a == "--stats") {
        use std::io::Write as _;
        print!("{}", slop_doodlejump::stats::markdown());
        let _ = std::io::stdout().flush();
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--screen-shot") {
        let (Some(screen), Some(png)) = (args.get(i + 1), args.get(i + 2)) else {
            eprintln!("usage: --screen-shot <screen> <file.png> [--skin <id>] [--background <id>]");
            std::process::exit(2);
        };
        if !app::SHOT_SCREENS.contains(&screen.as_str()) {
            eprintln!(
                "unknown screen {screen:?}; one of: {}",
                app::SHOT_SCREENS.join(", ")
            );
            std::process::exit(2);
        }
        let skin = arg_string(&args, "--skin");
        let background = arg_string(&args, "--background")
            .and_then(|id| content::backgrounds::def(&id).map(|d| d.id.to_string()));
        let height = arg_value(&args, "--height");
        Window::from_config(
            capture_conf(),
            app::run_shot(screen.clone(), png.clone(), skin, background, height),
        );
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--banner-shot") {
        let Some(png) = args.get(i + 1) else {
            eprintln!("usage: --banner-shot <file.png> [--skin <id>] [--background <id>]");
            std::process::exit(2);
        };
        let skin = arg_string(&args, "--skin");
        let background = arg_string(&args, "--background")
            .and_then(|id| content::backgrounds::def(&id).map(|d| d.id.to_string()));
        // Social embed size, 1:1 pixels (no dpi scaling, so the export is exactly
        // 1280x640).
        let mut conf = window_conf();
        conf.window_width = 1280;
        conf.window_height = 640;
        conf.high_dpi = false;
        Window::from_config(conf, app::run_banner_shot(png.clone(), skin, background));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--gallery-shot") {
        let Some(path) = args.get(i + 1).cloned() else {
            eprintln!("usage: --gallery-shot <file.png>");
            std::process::exit(2);
        };
        let height = arg_value(&args, "--height").unwrap_or(0.0);
        let skin = arg_value(&args, "--skin").unwrap_or(0.0) as usize;
        let shatter = arg_value(&args, "--shatter");
        // `--page n` is 1-based on the command line.
        let page = arg_value(&args, "--page").unwrap_or(1.0).max(1.0) as usize - 1;
        let facing = if args.iter().any(|a| a == "--flip") {
            -1.0
        } else {
            1.0
        };
        Window::from_config(
            capture_conf(),
            render::gallery::run(Some(path), height, facing, skin, shatter, page),
        );
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--logo") {
        let Some(path) = args.get(i + 1).cloned() else {
            eprintln!("usage: --logo <file.png>");
            std::process::exit(2);
        };
        Window::from_config(capture_conf(), render::logo::run_shot(path));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--characters") {
        let Some(path) = args.get(i + 1).cloned() else {
            eprintln!("usage: --characters <file.png>");
            std::process::exit(2);
        };
        // The grid grows one row per 4 characters, so the window matches the sheet.
        let mut conf = capture_conf();
        conf.window_height = render::roster_shot::shot_height();
        Window::from_config(conf, render::roster_shot::run_shot(path));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--icon") {
        let Some(path) = args.get(i + 1).cloned() else {
            eprintln!("usage: --icon <file.png> [--size <px>]");
            std::process::exit(2);
        };
        let size = arg_value(&args, "--size")
            .unwrap_or(512.0)
            .clamp(16.0, 4096.0) as i32;
        Window::from_config(square_conf(size), render::app_icon::run_shot(path));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--icon-android") {
        let Some(dir) = args.get(i + 1).cloned() else {
            eprintln!("usage: --icon-android <android res dir>");
            std::process::exit(2);
        };
        Window::from_config(
            square_conf(render::app_icon::ANDROID_RENDER_PX),
            render::app_icon::run_android_set(dir),
        );
        return;
    }
    if args.iter().any(|a| a == "--gallery") {
        Window::from_config(
            window_conf(),
            render::gallery::run(None, 0.0, 1.0, 0, None, 0),
        );
        return;
    }
    let force_unlock = args.iter().any(|a| a == "--force-unlock");
    let debug_event = match arg_string(&args, "--event") {
        Some(value) => match slop_doodlejump::game::events::DebugEvent::parse(&value) {
            Some(d) => Some(d),
            None => {
                eprintln!(
                    "usage: --event <{}>",
                    slop_doodlejump::game::events::DebugEvent::usage()
                );
                std::process::exit(2);
            }
        },
        None => None,
    };
    let debug_height = match arg_string(&args, "--height") {
        Some(value) => match value.parse::<u32>() {
            Ok(m) => Some(m),
            Err(_) => {
                eprintln!("usage: --height <meters>");
                std::process::exit(2);
            }
        },
        None => None,
    };
    // `--event` and `--height` debug sessions always run force-unlocked and never save.
    let debug = debug_event.is_some() || debug_height.is_some();
    Window::from_config(
        window_conf(),
        app::run(force_unlock || debug, debug_event, debug_height),
    );
}

#[cfg(not(target_os = "android"))]
fn print_help() {
    let screens = app::SHOT_SCREENS.join(", ");
    // Flag order mirrors the Debug section of README.md.
    let rows: [(&str, &str, &[&str]); 15] = [
        ("--help", "show this help and exit", &[]),
        (
            "--volume <0..1>",
            "launch at a different audio volume (one process only)",
            &[],
        ),
        (
            "--force-unlock",
            "run the game with everything unlocked (not saved)",
            &[],
        ),
        (
            "--event <kind>",
            "debug: boot straight into a run with forced events (100 m normal, event, 100 m normal, ...), unlocked, never saved",
            &["kinds: all, break, moving, wrap, money, enemy, power, raid, bunny"],
        ),
        (
            "--height <m>",
            "debug: boot straight into a run starting at that height (its stage included), unlocked, never saved",
            &[],
        ),
        ("--gallery", "interactive sprites gallery", &[]),
        (
            "--gallery-shot <png>",
            "capture one page of the gallery",
            &["options: --page <n> --height <h> --skin <n> --shatter <t> --flip"],
        ),
        (
            "--screen-shot <screen> <png>",
            "capture a game screen",
            &["options: --skin <id> --background <id> --height <m>"],
        ),
        (
            "--banner-shot <png>",
            "capture a 1280x640 gameplay banner: tilted playfield, no HUD, logo on top",
            &["options: --skin <id> --background <id>"],
        ),
        ("--logo <png>", "render the logo to a png", &[]),
        (
            "--icon <png>",
            "render the app icon as a launcher shows it",
            &["options: --size <px> (default 512)"],
        ),
        (
            "--icon-android <res dir>",
            "write the Android adaptive launcher icon set (android/res)",
            &[],
        ),
        (
            "--characters <png>",
            "render every character with its signature item and name, in a 4-column grid",
            &[],
        ),
        (
            "--test-music-render",
            "verify all music and SFX render, without touching the graphics stack",
            &[],
        ),
        (
            "--stats",
            "print a markdown table of expected viewers, superchat chances and money",
            &[],
        ),
    ];
    println!("OSHI HOP: 50/50\n\nusage: slop-doodlejump [flags]\n");
    for (flag, desc, extras) in rows {
        println!("  {flag:<28}  {desc}");
        if flag.starts_with("--screen-shot") {
            println!("  {:<28}  screens: {screens}", "");
        }
        for extra in extras {
            println!("  {:<28}  {extra}", "");
        }
    }
    println!("\ncapture modes are silent unless --volume is given");
}

/// A `size` x `size` window at 1:1 pixels, so captures are exactly that size.
#[cfg(not(target_os = "android"))]
fn square_conf(size: i32) -> Conf {
    let mut conf = window_conf();
    conf.window_width = size;
    conf.window_height = size;
    conf.high_dpi = false;
    conf
}

#[cfg(not(target_os = "android"))]
fn arg_string(args: &[String], name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    args.get(i + 1).cloned()
}

#[cfg(not(target_os = "android"))]
fn arg_value(args: &[String], name: &str) -> Option<f32> {
    let i = args.iter().position(|a| a == name)?;
    args.get(i + 1)?.parse().ok()
}
