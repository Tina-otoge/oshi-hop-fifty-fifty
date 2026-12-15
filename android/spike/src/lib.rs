//! Android spike for oshi-hop: circle + embedded-font text, WAV beep on tap.

use macroquad::audio::{load_sound_from_bytes, play_sound_once};
use macroquad::prelude::*;

static FONT: &[u8] = include_bytes!("../../../assets/fonts/LiberationSans-Regular.ttf");
const SAMPLE_RATE: u32 = 44_100;

/// 0.2 s decaying 880 Hz sine as a mono 16-bit PCM WAV file.
fn beep_wav() -> Vec<u8> {
    let len = SAMPLE_RATE as usize / 5;
    let samples: Vec<i16> = (0..len)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let env = 1.0 - i as f32 / len as f32;
            ((t * 880.0 * std::f32::consts::TAU).sin() * env * env * 12_000.0) as i16
        })
        .collect();
    let data_len = (samples.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

pub async fn run() {
    let font = load_ttf_font_from_bytes(FONT).expect("embedded font");
    let beep = load_sound_from_bytes(&beep_wav()).await.ok();
    let mut taps = 0u32;
    let mut pos: Option<Vec2> = None;

    loop {
        let mut tapped = touches()
            .iter()
            .filter(|t| t.phase == TouchPhase::Started)
            .map(|t| t.position)
            .last();
        if tapped.is_none() && is_mouse_button_pressed(MouseButton::Left) {
            tapped = Some(mouse_position().into());
        }
        if let Some(p) = tapped {
            taps += 1;
            pos = Some(p);
            if let Some(beep) = &beep {
                play_sound_once(beep);
            }
        }

        clear_background(Color::from_rgba(40, 30, 70, 255));
        let center = pos.unwrap_or(vec2(screen_width() / 2.0, screen_height() / 2.0));
        draw_circle(center.x, center.y, 90.0, Color::from_rgba(255, 143, 177, 255));
        draw_circle_lines(center.x, center.y, 90.0, 6.0, WHITE);
        let params = TextParams {
            font: Some(&font),
            font_size: 48,
            color: WHITE,
            ..Default::default()
        };
        draw_text_ex("OSHI HOP: 50/50", 40.0, 120.0, params.clone());
        let info = format!("{}x{}  taps: {taps}", screen_width(), screen_height());
        draw_text_ex(&info, 40.0, 180.0, params);
        next_frame().await;
    }
}
