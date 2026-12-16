#[cfg(not(target_os = "android"))]
use macroquad::Window;
use macroquad::window::Conf;
use slop_doodlejump::app;
use slop_doodlejump::content;
#[cfg(not(target_os = "android"))]
use slop_doodlejump::render;

fn window_conf() -> Conf {
    Conf {
        window_title: "OSHI HOP: 50/50".to_owned(),
        window_width: 480,
        window_height: 800,
        high_dpi: true,
        window_resizable: true,
        // miniquad's EGL setup asserts on a matching config, and not every Android
        // GPU/driver exposes 4x MSAA ones; phones' high DPI hides the aliasing anyway.
        sample_count: if cfg!(target_os = "android") { 1 } else { 4 },
        fullscreen: cfg!(target_os = "android"),
        ..Default::default()
    }
}

#[cfg(target_os = "android")]
#[macroquad::main(window_conf)]
async fn main() {
    app::run(false).await;
}

#[cfg(not(target_os = "android"))]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--help") {
        print_help();
        return;
    }
    // Captures default to silent: agents take many of them and nobody wants the BGM blasting.
    let capture = ["--shot-screen", "--gallery-shot", "--gallery", "--logo"]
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
    if let Some(i) = args.iter().position(|a| a == "--shot-screen") {
        let (Some(screen), Some(png)) = (args.get(i + 1), args.get(i + 2)) else {
            eprintln!("usage: --shot-screen <screen> <file.png> [--skin <id>] [--background <id>]");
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
            window_conf(),
            app::run_shot(screen.clone(), png.clone(), skin, background, height),
        );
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
            window_conf(),
            render::gallery::run(Some(path), height, facing, skin, shatter, page),
        );
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--logo") {
        let Some(path) = args.get(i + 1).cloned() else {
            eprintln!("usage: --logo <file.png>");
            std::process::exit(2);
        };
        Window::from_config(window_conf(), render::logo::run_shot(path));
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
    Window::from_config(window_conf(), app::run(force_unlock));
}

#[cfg(not(target_os = "android"))]
fn print_help() {
    println!(
        "OSHI HOP: 50/50

usage: slop-doodlejump [flags]

game:
  (no flags)                     start the game
  --force-unlock                 unlock everything for this session only
  --volume <0..1>                 pin the master volume for one process

headless (no window):
  --help                         show this help and exit
  --test-music-render            render and analyze the audio, then exit

screenshot captures (silent unless --volume is given):
  --shot-screen <screen> <png>   capture one UI screen, <screen> is one of:
                                 {}
                                 options: --skin <id> --background <id> --height <m>
  --gallery-shot <png>            capture one gallery page
                                 options: --page <n> --height <h> --skin <n> --shatter <t> --flip
  --logo <png>                   render the logo to a png
  --gallery                      open the gallery interactively",
        app::SHOT_SCREENS.join(", ")
    );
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
