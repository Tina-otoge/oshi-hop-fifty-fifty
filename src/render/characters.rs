//! Chibi characters (DESIGN §3.3). Local coordinates: feet at the origin, y up is negative,
//! base size ~36x46 px. `Pose` places, squashes, flips details and fades the whole sticker.

mod roster_a;
mod roster_new;
mod roster_rework1;
mod roster_rework2;
mod roster_s;

use macroquad::color::Color;
use macroquad::math::Vec2;

use super::hats;
use super::palette::{self as pal, rgb};
use super::shapes::{Affine, v2};
use super::sketch::{Sketch, pts};

/// Where/how to draw a character. `scale` is squash & stretch (or zoom for previews),
/// `facing` is -1 (left) or 1 (right), `alpha` 0..1, `rotation` in degrees around the body
/// center (bumper flip). `time` drives idle animation (blink, wag, bob).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub feet: Vec2,
    pub scale: Vec2,
    pub facing: f32,
    pub time: f32,
    pub rising: bool,
    pub alpha: f32,
    pub rotation: f32,
    /// Seconds of the death flail: arms and feet wave wildly instead of the normal pose.
    pub flail: Option<f32>,
    /// Drawn in grays (enemy death).
    pub gray: bool,
}

impl Pose {
    pub fn new(feet: Vec2) -> Self {
        Pose {
            feet,
            scale: v2(1.0, 1.0),
            facing: 1.0,
            time: 0.0,
            rising: false,
            alpha: 1.0,
            rotation: 0.0,
            flail: None,
            gray: false,
        }
    }
}

impl Default for Pose {
    fn default() -> Self {
        Pose::new(v2(0.0, 0.0))
    }
}

/// Body center used as the pivot for flips, relative to the feet.
pub const BODY_CENTER_Y: f32 = -23.0;

pub fn pose_transform(pose: &Pose) -> Affine {
    let mut t = Affine::translate(pose.feet.x, pose.feet.y)
        .then(&Affine::scale(pose.scale.x, pose.scale.y));
    if pose.rotation != 0.0 {
        t = t.then(&Affine::rotate_about(pose.rotation, v2(0.0, BODY_CENTER_Y)));
    }
    t
}

/// Per-draw context handed to the recipes.
pub(crate) struct Ctx {
    /// Facing direction, -1 or 1.
    pub f: f32,
    pub t: f32,
    pub rising: bool,
    pub flail: Option<f32>,
}

impl Ctx {
    /// Side where tails and trailing hair go (opposite of facing).
    pub fn back(&self) -> f32 {
        -self.f
    }

    pub fn blinking(&self) -> bool {
        (self.t % 3.4) > 3.27
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Eyes {
    Normal,
    Smug,
}

// Kept for recipes that share the generic boot colour; currently unclaimed after the rework.
#[allow(dead_code)]
pub(crate) const SHOE: Color = rgb(0x4B5563);

/// Body trapezoid (y -18..-2), feet and arm nubs. While flailing, the arms wave above
/// the shoulders in turn and the feet kick.
pub(crate) fn body(sk: &mut Sketch, cx: &Ctx, outfit: Color, sleeve: Color, shoes: Color) {
    for side in [-1.0f32, 1.0] {
        let kick = cx.flail.map_or(Vec2::ZERO, |t| {
            let k = (t * 17.0 + side * 1.6).sin();
            v2(side * 2.0 * k.abs(), 2.4 * k)
        });
        sk.sil_ellipse(v2(side * 4.5, -1.8) + kick, 3.4, 2.4, 0.0, shoes);
    }
    let b = pts(&[
        (-7.0, -18.5),
        (7.0, -18.5),
        (9.0, -15.0),
        (10.0, -5.0),
        (8.5, -2.5),
        (-8.5, -2.5),
        (-10.0, -5.0),
        (-9.0, -15.0),
    ]);
    sk.sil(b, outfit);
    if let Some(t) = cx.flail {
        for side in [-1.0f32, 1.0] {
            let k = (t * 19.0 + side * 1.4).sin();
            let pos = v2(side * (12.5 + 2.0 * k.abs()), -22.0 + 5.5 * k);
            sk.sil_ellipse(pos, 2.8, 3.6, side * (40.0 + 30.0 * k), sleeve);
        }
        return;
    }
    let (ay, ax) = if cx.rising {
        (-17.0, 11.0)
    } else {
        (-10.5, 10.0)
    };
    sk.sil_ellipse(v2(-ax, ay), 2.8, 3.4, 20.0, sleeve);
    sk.sil_ellipse(v2(ax, ay), 2.8, 3.4, -20.0, sleeve);
}

pub(crate) fn head(sk: &mut Sketch, r: f32) {
    sk.sil_circle(v2(0.0, -28.0), r, pal::SKIN);
}

/// Eyes (shifted 2 px toward facing), blush and a tiny mouth.
pub(crate) fn face(sk: &mut Sketch, cx: &Ctx, eyes: Eyes) {
    let dx = 2.0 * cx.f;
    let ey = -26.5;
    sk.ellipse(v2(-7.5 + dx * 0.5, -22.8), 2.2, 1.3, 0.0, pal::BLUSH);
    sk.ellipse(v2(7.5 + dx * 0.5, -22.8), 2.2, 1.3, 0.0, pal::BLUSH);
    for side in [-1.0f32, 1.0] {
        let x = side * 4.5 + dx;
        if eyes == Eyes::Smug {
            let s = -side;
            sk.line(
                pts(&[
                    (x - s * 2.0, ey - 2.2),
                    (x + s * 1.8, ey),
                    (x - s * 2.0, ey + 2.2),
                ]),
                1.4,
                pal::EYE,
            );
        } else if cx.blinking() {
            sk.line(
                pts(&[(x - 2.0, ey + 0.5), (x, ey + 1.3), (x + 2.0, ey + 0.5)]),
                1.3,
                pal::EYE,
            );
        } else {
            sk.ellipse(v2(x, ey), 2.0, 2.5, 0.0, pal::EYE);
            sk.circle(v2(x + 0.7, ey - 1.0), 0.8, pal::WHITE);
        }
    }
    let mx = dx * 0.6;
    if eyes == Eyes::Smug {
        sk.line(
            pts(&[(mx - 1.6, -21.6), (mx, -20.6), (mx + 1.6, -21.6)]),
            1.1,
            pal::EYE,
        );
    } else {
        sk.line(
            pts(&[(mx - 1.5, -21.5), (mx - 0.6, -20.8), (mx, -21.3)]),
            1.0,
            pal::EYE,
        );
        sk.line(
            pts(&[(mx, -21.3), (mx + 0.6, -20.8), (mx + 1.5, -21.5)]),
            1.0,
            pal::EYE,
        );
    }
}

/// Hair cap over the top of the head, bottom edge at roughly `y = -31.5`.
pub(crate) fn hair_cap(sk: &mut Sketch, color: Color, r: f32) {
    let c = v2(0.0, -28.0);
    let p = super::shapes::arc_pts(c, r, r, 198f32.to_radians(), 342f32.to_radians(), 16);
    sk.sil(p, color);
}

/// Zig-zag bangs hanging from `y`, from `x0` to `x1`.
pub(crate) fn bangs(
    sk: &mut Sketch,
    color: Color,
    x0: f32,
    x1: f32,
    y: f32,
    tips: usize,
    depth: f32,
) {
    let w = (x1 - x0) / tips as f32;
    for i in 0..tips {
        let a = x0 + w * i as f32;
        sk.detail(pts(&[(a, y), (a + w, y), (a + w * 0.5, y + depth)]), color);
    }
}

/// Convex points of an ellipse (for `Sketch::inked` etc.).
pub(crate) fn oval(c: Vec2, rx: f32, ry: f32, rot: f32) -> Vec<Vec2> {
    super::shapes::ellipse_pts(c, rx, ry, rot, 28)
}

/// Side locks framing the face.
pub(crate) fn side_locks(sk: &mut Sketch, color: Color, len: f32) {
    for s in [-1.0f32, 1.0] {
        let p = pts(&[
            (s * 12.4, -32.0),
            (s * 8.6, -31.5),
            (s * 9.6, -26.0 + len * 0.3),
            (s * 11.0, -27.0 + len),
            (s * 13.2, -28.0 + len * 0.5),
        ]);
        sk.sil(p, color);
    }
}

/// Faceless stand-in figure for showing a cosmetic on its own (item icons), so the
/// accessory doesn't read as belonging to one character.
pub const SILHOUETTE: &str = "silhouette";

fn silhouette(sk: &mut Sketch, cx: &Ctx) {
    let fill = rgb(0xCBD5E1);
    body(sk, cx, fill, fill, rgb(0x94A3B8));
    sk.sil_circle(v2(0.0, -28.0), 12.8, rgb(0xE2E8F0));
}

/// Draw a character with its hat, default look. Unknown ids fall back to Mochi-tan / no hat.
pub fn draw_character(char_id: &str, hat_id: &str, pose: &Pose) {
    draw_character_outfit(char_id, hat_id, 0, pose);
}

/// Draw a character with its hat and an alternative outfit (0 = default;
/// 1/2 are the level-2/level-5 unlocks, applied as a hue shift that keeps
/// skin, blush, eyes and near-neutral fills untouched).
pub fn draw_character_outfit(char_id: &str, hat_id: &str, outfit: u8, pose: &Pose) {
    let cx = Ctx {
        f: if pose.facing < 0.0 { -1.0 } else { 1.0 },
        t: pose.time,
        rising: pose.rising,
        flail: pose.flail,
    };
    let xf = pose_transform(pose);
    let anchor = hat_anchor(char_id);
    let mut back = Sketch::new();
    hats::draw_back(&mut back, hat_id, &cx, anchor);
    if pose.gray {
        back.remap_colors(&petrified);
    }
    back.render(&xf, pose.alpha);

    let mut sk = Sketch::new();
    let mut extra = Sketch::new();
    match char_id {
        "racco" => roster_a::racco(&mut sk, &cx),
        "pebbo" => roster_a::pebbo(&mut sk, &cx),
        "sensei_chan" => roster_a::sensei_chan(&mut sk, &cx),
        "twin_wan" => roster_rework1::fifty_fifi(&mut sk, &cx),
        "gnomie_roo" => roster_s::gnomie_roo(&mut sk, &cx),
        "gold_sprint" => roster_s::gold_sprint(&mut sk, &cx),
        "shore_echo" => roster_s::shore_echo(&mut sk, &cx),
        SILHOUETTE => silhouette(&mut sk, &cx),
        "momo_lop" => roster_rework2::momo_lop(&mut sk, &cx),
        "shroomi" => roster_rework2::shroomi(&mut sk, &cx),
        "overtime_oto" => roster_rework2::overtime_oto(&mut sk, &cx),
        "beep_ko" => roster_rework1::glam_bot(&mut sk, &cx),
        "oni_giri" => roster_rework1::oni_giri(&mut sk, &cx),
        "lotl_lulu" => roster_rework2::lotl_lulu(&mut sk, &mut extra, &cx),
        "kuji_ra" => roster_rework1::koko_nocrit(&mut sk, &cx),
        "hazel_hex" => roster_rework1::kaboomin(&mut sk, &cx),
        "vamp_pip" => roster_new::vamp_pip(&mut sk, &cx),
        "peli_can" => roster_new::peli_can(&mut sk, &mut extra, &cx),
        "chen_ching" => roster_new::chen_ching(&mut sk, &cx),
        "visor_rin" => roster_new::visor_rin(&mut sk, &cx),
        "mili_mu" => roster_new::mili_mu(&mut sk, &cx),
        "usa_peko" => roster_new::usa_peko(&mut sk, &cx),
        _ => roster_a::mochi_tan(&mut sk, &cx),
    }
    if let Some(tint) = outfit_tint(outfit) {
        sk.remap_colors(&tint);
        extra.remap_colors(&tint);
    }
    if pose.gray {
        sk.remap_colors(&petrified);
        extra.remap_colors(&petrified);
    }
    sk.render(&xf, pose.alpha);
    extra.render(&xf, pose.alpha);

    let mut front = Sketch::new();
    hats::draw_front(&mut front, hat_id, &cx, anchor);
    if pose.gray {
        front.remap_colors(&petrified);
    }
    front.render(&xf, pose.alpha);
}

/// Cold stone gray of the same lightness (enemy death).
fn petrified(c: Color) -> Color {
    let l = 0.299 * c.r + 0.587 * c.g + 0.114 * c.b;
    let l = 0.18 + 0.72 * l;
    Color::new(l * 0.96, l * 0.98, l * 1.04, c.a)
}

/// Hue-shift map for an alt outfit; `None` for the default look.
fn outfit_tint(outfit: u8) -> Option<impl Fn(Color) -> Color> {
    match outfit {
        1 => Some(hue_shift(100.0)),
        2 => Some(hue_shift(230.0)),
        _ => None,
    }
}

fn hue_shift(deg: f32) -> impl Fn(Color) -> Color {
    move |c| {
        let (h, s, l) = rgb_to_hsl(c);
        // Skin, blush, eyes and near-neutral fills stay put so the face and
        // ink outlines keep reading.
        if s < 0.18 || near(c, pal::SKIN) || near(c, pal::BLUSH) || near(c, pal::EYE) {
            return c;
        }
        hsl_to_rgb((h + deg).rem_euclid(360.0), s, l, c.a)
    }
}

fn near(a: Color, b: Color) -> bool {
    (a.r - b.r).abs() < 0.07 && (a.g - b.g).abs() < 0.07 && (a.b - b.b).abs() < 0.07
}

fn rgb_to_hsl(c: Color) -> (f32, f32, f32) {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    let l = (max + min) / 2.0;
    if max == min {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == c.r {
        (c.g - c.b) / d + if c.g < c.b { 6.0 } else { 0.0 }
    } else if max == c.g {
        (c.b - c.r) / d + 2.0
    } else {
        (c.r - c.g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32, a: f32) -> Color {
    if s == 0.0 {
        return Color::new(l, l, l, a);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue = |mut t: f32| {
        t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    Color::new(
        hue(h / 360.0 + 1.0 / 3.0),
        hue(h / 360.0),
        hue(h / 360.0 - 1.0 / 3.0),
        a,
    )
}

/// Local y of the top of the head where hats sit (DESIGN §3.5: `(0, -40)`).
fn hat_anchor(char_id: &str) -> Vec2 {
    match char_id {
        "mochi_tan" => v2(0.0, -42.0),
        "pebbo" | "gnomie_roo" => v2(0.0, -41.0),
        "momo_lop" | "overtime_oto" | "vamp_pip" | "peli_can" | "chen_ching" | "visor_rin" => {
            v2(0.0, -41.0)
        }
        "lotl_lulu" => v2(0.0, -42.0),
        "oni_giri" | "beep_ko" => v2(0.0, -41.5),
        // Gloomi lost the mushroom cap, so hats now sit on her hair top.
        "shroomi" => v2(0.0, -42.0),
        "hazel_hex" => v2(0.0, -50.0),
        "kuji_ra" => v2(0.0, -41.0),
        _ => v2(0.0, -40.5),
    }
}
