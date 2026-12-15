#[cfg(not(target_os = "android"))]
use macroquad::Window;
use macroquad::window::Conf;
use slop_doodlejump::app;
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
    app::run().await;
}

#[cfg(not(target_os = "android"))]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--smoke") {
        slop_doodlejump::content::tracks::install_default();
        let samples = slop_doodlejump::audio::render_all_for_smoke();
        println!("smoke ok ({samples} audio samples rendered)");
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--shot-screen") {
        let (Some(screen), Some(png)) = (args.get(i + 1), args.get(i + 2)) else {
            eprintln!("usage: --shot-screen <screen> <file.png> [--skin <id>]");
            std::process::exit(2);
        };
        if !app::SHOT_SCREENS.contains(&screen.as_str()) {
            eprintln!(
                "unknown screen {screen:?}; one of: {}",
                app::SHOT_SCREENS.join(", ")
            );
            std::process::exit(2);
        }
        let skin = args
            .iter()
            .position(|a| a == "--skin")
            .and_then(|j| args.get(j + 1))
            .cloned();
        Window::from_config(
            window_conf(),
            app::run_shot(screen.clone(), png.clone(), skin),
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
    if args.iter().any(|a| a == "--gallery") {
        Window::from_config(
            window_conf(),
            render::gallery::run(None, 0.0, 1.0, 0, None, 0),
        );
        return;
    }
    Window::from_config(window_conf(), app::run());
}

#[cfg(not(target_os = "android"))]
fn arg_value(args: &[String], name: &str) -> Option<f32> {
    let i = args.iter().position(|a| a == name)?;
    args.get(i + 1)?.parse().ok()
}
