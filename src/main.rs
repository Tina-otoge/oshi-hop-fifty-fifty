use macroquad::Window;
use macroquad::window::Conf;
use slop_doodlejump::{app, render};

fn window_conf() -> Conf {
    Conf {
        window_title: "OSHI HOP: 50/50".to_owned(),
        window_width: 480,
        window_height: 800,
        high_dpi: true,
        window_resizable: true,
        sample_count: 4,
        ..Default::default()
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--smoke") {
        let samples = slop_doodlejump::audio::render_all_for_smoke();
        println!("smoke ok ({samples} audio samples rendered)");
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--shot-screen") {
        let (Some(screen), Some(png)) = (args.get(i + 1), args.get(i + 2)) else {
            eprintln!("usage: --shot-screen <screen> <file.png>");
            std::process::exit(2);
        };
        if !app::SHOT_SCREENS.contains(&screen.as_str()) {
            eprintln!(
                "unknown screen {screen:?}; one of: {}",
                app::SHOT_SCREENS.join(", ")
            );
            std::process::exit(2);
        }
        Window::from_config(window_conf(), app::run_shot(screen.clone(), png.clone()));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--gallery-shot") {
        let Some(path) = args.get(i + 1).cloned() else {
            eprintln!("usage: --gallery-shot <file.png>");
            std::process::exit(2);
        };
        let height = arg_value(&args, "--height").unwrap_or(0.0);
        let skin = arg_value(&args, "--skin").unwrap_or(0.0) as usize;
        let facing = if args.iter().any(|a| a == "--flip") {
            -1.0
        } else {
            1.0
        };
        Window::from_config(
            window_conf(),
            render::gallery::run(Some(path), height, facing, skin),
        );
        return;
    }
    if args.iter().any(|a| a == "--gallery") {
        Window::from_config(window_conf(), render::gallery::run(None, 0.0, 1.0, 0));
        return;
    }
    Window::from_config(window_conf(), app::run());
}

fn arg_value(args: &[String], name: &str) -> Option<f32> {
    let i = args.iter().position(|a| a == name)?;
    args.get(i + 1)?.parse().ok()
}
