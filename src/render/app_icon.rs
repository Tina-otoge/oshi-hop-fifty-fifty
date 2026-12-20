//! App icon (`--icon`, `--icon-android`): Mochi-tan's portrait on the sketchbook page, the
//! logo's LIVE chip top-left and its "50/50" plate bottom-right. Laid out on Android's
//! adaptive-icon canvas: 108 units, of which launchers show the central 72 through their
//! mask shape (a circle at worst, so the badges stay near its rim). The whole picture is
//! the adaptive icon's background layer over a transparent foreground: the framebuffer's
//! alpha is not straight alpha where translucent shapes overlap, so it is made opaque.

use std::path::Path;

use macroquad::math::{Rect, Vec2};
use macroquad::text::Font;
use macroquad::texture::{Image, get_screen_data};
use macroquad::window::next_frame;

use super::characters::{Pose, draw_character};
use super::logo::{draw_live_chip, draw_plate, plate_size};
use super::palette as pal;
use super::shapes::{Mesh, v2};
use super::{Fonts, begin_square, fill_rect};

/// Adaptive-icon layer size, in units (dp).
pub const CANVAS: f32 = 108.0;
/// The part of the canvas a launcher shows.
pub const VISIBLE: f32 = 72.0;
const CENTER: Vec2 = Vec2::new(CANVAS / 2.0, CANVAS / 2.0);
/// Badge outlines and shadows relative to the title logo's.
const LINE: f32 = 0.42;
/// Live-dot pulse phase at full brightness.
const T: f32 = 0.25;

/// Launcher densities: (mipmap folder suffix, px of the 108 dp canvas).
const DENSITIES: [(&str, u32); 5] = [
    ("mdpi", 108),
    ("hdpi", 162),
    ("xhdpi", 216),
    ("xxhdpi", 324),
    ("xxxhdpi", 432),
];
/// Window size for `--icon-android`: a whole multiple of every density, so each one is
/// an exact box downscale.
pub const ANDROID_RENDER_PX: i32 = 1296;

const ADAPTIVE_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@mipmap/ic_launcher_art" />
    <foreground android:drawable="@android:color/transparent" />
</adaptive-icon>
"#;

/// Paper, notebook grid and margin, with a soft spotlight behind the portrait.
fn draw_background() {
    fill_rect(Rect::new(0.0, 0.0, CANVAS, CANVAS), pal::PAPER);
    let mut m = Mesh::new();
    let step = 9.0;
    let mut x = step / 2.0;
    while x < CANVAS {
        m.rect(Rect::new(x, 0.0, 0.5, CANVAS), pal::PAPER_GRID);
        m.rect(Rect::new(0.0, x, CANVAS, 0.5), pal::PAPER_GRID);
        x += step;
    }
    m.rect(Rect::new(25.0, 0.0, 0.9, CANVAS), pal::MARGIN);
    m.disc(
        CENTER + v2(0.0, 4.0),
        30.0,
        pal::with_alpha(pal::MINT_LIGHT, 0.30),
    );
    m.disc(
        CENTER + v2(0.0, 4.0),
        22.0,
        pal::with_alpha(pal::WHITE, 0.55),
    );
    m.draw();
}

fn draw_foreground(font: &Font) {
    let mut pose = Pose::new(v2(CENTER.x, 96.0));
    pose.scale = v2(1.3, 1.3);
    pose.time = T;
    draw_character("mochi_tan", "none", &pose);
    draw_live_chip(font, v2(42.0, 25.0), 8.0, T, LINE);
    let ps = 9.0;
    let size = plate_size(font, ps);
    let plate = Rect::new(83.0 - size.x, 80.0 - size.y, size.x, size.y);
    draw_plate(font, plate, ps, LINE, LINE);
}

/// Average `factor x factor` blocks (premultiplied, so transparent edges stay clean).
fn downscale(img: &Image, factor: usize) -> Image {
    let (w, h) = (img.width as usize, img.height as usize);
    let (dw, dh) = (w / factor, h / factor);
    let mut out = vec![0u8; dw * dh * 4];
    let n = (factor * factor) as f32;
    for dy in 0..dh {
        for dx in 0..dw {
            let mut acc = [0.0f32; 4];
            for y in dy * factor..(dy + 1) * factor {
                for x in dx * factor..(dx + 1) * factor {
                    let p = &img.bytes[(y * w + x) * 4..(y * w + x) * 4 + 4];
                    let a = f32::from(p[3]) / 255.0;
                    for c in 0..3 {
                        acc[c] += f32::from(p[c]) * a;
                    }
                    acc[3] += a;
                }
            }
            let a = acc[3] / n;
            let o = (dy * dw + dx) * 4;
            for c in 0..3 {
                out[o + c] = if acc[3] > 0.0 {
                    (acc[c] / acc[3]).round() as u8
                } else {
                    0
                };
            }
            out[o + 3] = (a * 255.0).round() as u8;
        }
    }
    Image {
        width: dw as u16,
        height: dh as u16,
        bytes: out,
    }
}

/// The icon art, opaque.
fn capture_opaque() -> Image {
    let mut img = get_screen_data();
    for px in img.bytes.chunks_mut(4) {
        px[3] = 255;
    }
    img
}

/// Clear the corners outside a rounded square of corner radius `r` (fraction of the side),
/// the way a launcher masks the icon.
fn round_corners(img: &mut Image, r: f32) {
    let s = img.width as f32;
    let rad = r * s;
    for y in 0..img.height as usize {
        for x in 0..img.width as usize {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let cx = px.clamp(rad, s - rad);
            let cy = py.clamp(rad, s - rad);
            let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let cover = (rad - d + 0.5).clamp(0.0, 1.0);
            let a = &mut img.bytes[(y * img.width as usize + x) * 4 + 3];
            *a = (f32::from(*a) * cover).round() as u8;
        }
    }
}

/// `--icon <png>`: the icon as a launcher shows it (the visible 72 units, rounded corners)
/// at the window's size.
pub async fn run_shot(png: String) {
    let Ok(fonts) = Fonts::load() else {
        eprintln!("font load failed");
        return;
    };
    for frame in 0..3 {
        begin_square(VISIBLE, CENTER);
        draw_background();
        draw_foreground(&fonts.bold);
        if frame == 2 {
            let mut img = capture_opaque();
            round_corners(&mut img, 0.22);
            img.export_png(&png);
            println!("saved {png} ({}x{})", img.width, img.height);
        }
        next_frame().await;
    }
}

/// `--icon-android <res dir>`: write the adaptive launcher icon (the art at every density)
/// plus its XML into an Android `res` folder.
pub async fn run_android_set(res: String) {
    let Ok(fonts) = Fonts::load() else {
        eprintln!("font load failed");
        return;
    };
    let res = Path::new(&res);
    let mut art = None;
    for frame in 0..3 {
        begin_square(CANVAS, CENTER);
        draw_background();
        draw_foreground(&fonts.bold);
        if frame == 2 {
            art = Some(capture_opaque());
        }
        next_frame().await;
    }
    let Some(img) = art else {
        return;
    };
    for (density, px) in DENSITIES {
        let dir = res.join(format!("mipmap-{density}"));
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("{}: {e}", dir.display());
            return;
        }
        let factor = img.width as usize / px as usize;
        let path = dir.join("ic_launcher_art.png");
        downscale(&img, factor).export_png(&path.to_string_lossy());
        println!("saved {}", path.display());
    }
    let dir = res.join("mipmap-anydpi-v26");
    let path = dir.join("ic_launcher.xml");
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, ADAPTIVE_XML))
    {
        eprintln!("{}: {e}", path.display());
        return;
    }
    println!("saved {}", path.display());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_density_is_an_exact_downscale() {
        for (_, px) in DENSITIES {
            assert_eq!(ANDROID_RENDER_PX as u32 % px, 0, "{px}");
        }
    }

    #[test]
    fn downscale_averages_with_premultiplied_alpha() {
        // One opaque red pixel and three transparent ones.
        let img = Image {
            width: 2,
            height: 2,
            bytes: vec![255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        };
        let out = downscale(&img, 2);
        assert_eq!(out.bytes, vec![255, 0, 0, 64]);
    }
}
