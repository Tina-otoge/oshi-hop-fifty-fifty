//! Negative-color disc (stage transition bubble): a white mesh drawn with a
//! `1 - destination` blend inverts whatever is already on screen under it, with no
//! screen read-back.

use std::cell::OnceCell;

use macroquad::material::{
    Material, MaterialParams, gl_use_default_material, gl_use_material, load_material,
};
use macroquad::math::{Rect, Vec2};
use macroquad::miniquad::{
    BlendFactor, BlendState, BlendValue, Equation, PipelineParams, ShaderSource,
};

use super::palette as pal;
use super::shapes::{Mesh, v2};

const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
}"#;

const FRAGMENT: &str = r#"#version 100
varying lowp vec4 color;
void main() {
    gl_FragColor = color;
}"#;

const SEGMENTS: usize = 72;

thread_local! {
    /// `None` when the backend refused the shader; the bubble then draws as a plain
    /// translucent disc.
    static MATERIAL: OnceCell<Option<Material>> = const { OnceCell::new() };
}

fn material() -> Option<Material> {
    MATERIAL.with(|m| {
        m.get_or_init(|| {
            let blend = BlendState::new(
                Equation::Add,
                BlendFactor::OneMinusValue(BlendValue::DestinationColor),
                BlendFactor::Zero,
            );
            load_material(
                ShaderSource::Glsl {
                    vertex: VERTEX,
                    fragment: FRAGMENT,
                },
                MaterialParams {
                    pipeline_params: PipelineParams {
                        color_blend: Some(blend),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            )
            .ok()
        })
        .clone()
    })
}

/// Disc of radius `r` around `c`, cut to `clip`, built as a fan whose rim is pulled in to
/// the clip edge along each spoke, so no triangle folds over another (a doubled
/// inversion would cancel out).
fn clipped_disc(c: Vec2, r: f32, clip: Rect, color: macroquad::color::Color) -> Mesh {
    let mut m = Mesh::new();
    let reach = |dir: Vec2| {
        let mut t = r;
        if dir.x > 1e-6 {
            t = t.min((clip.x + clip.w - c.x) / dir.x);
        } else if dir.x < -1e-6 {
            t = t.min((clip.x - c.x) / dir.x);
        }
        if dir.y > 1e-6 {
            t = t.min((clip.y + clip.h - c.y) / dir.y);
        } else if dir.y < -1e-6 {
            t = t.min((clip.y - c.y) / dir.y);
        }
        c + dir * t.max(0.0)
    };
    let rim: Vec<Vec2> = (0..SEGMENTS)
        .map(|i| {
            let a = i as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            reach(v2(a.cos(), a.sin()))
        })
        .collect();
    for i in 0..SEGMENTS {
        m.tri(c, rim[i], rim[(i + 1) % SEGMENTS], color);
    }
    m
}

/// Invert the colors inside the disc. `c` must lie inside `clip`.
pub fn draw_inverted_disc(c: Vec2, r: f32, clip: Rect) {
    if r <= 0.5 {
        return;
    }
    let c = v2(
        c.x.clamp(clip.x, clip.x + clip.w),
        c.y.clamp(clip.y, clip.y + clip.h),
    );
    match material() {
        Some(mat) => {
            let disc = clipped_disc(c, r, clip, pal::WHITE);
            gl_use_material(&mat);
            disc.draw();
            gl_use_default_material();
        }
        None => clipped_disc(c, r, clip, pal::with_alpha(pal::INK, 0.55)).draw(),
    }
}
