use macroquad::prelude::*;

fn window_conf() -> Conf {
    Conf {
        window_title: "OSHI HOP: 50/50".to_owned(),
        window_width: 480,
        window_height: 800,
        high_dpi: true,
        fullscreen: cfg!(target_os = "android"),
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    oshi_hop_spike::run().await;
}
