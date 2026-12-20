//! Drawn widgets shared by all screens: buttons with press feedback + focus ring, BACK,
//! tab pills, currency bar, list masking and screen backgrounds (DESIGN §5.2, §6, §13.5).

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::{Ctx, fmt_thousands};
use crate::content;
use crate::render::{self, Align, icons, palette as pal, v2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Mint call to action (PLAY).
    Primary,
    Normal,
    /// Gold trim (pulls, affordable gacha).
    Gold,
    Danger,
    /// Greyed out; still tappable so it can buzz `ui_denied`.
    Disabled,
}

pub const BACK_RECT: Rect = Rect {
    x: 10.0,
    y: 8.0,
    w: 98.0,
    h: 48.0,
};

/// Mint focus outline around `r` (keyboard focus; synced with taps).
pub fn focus_ring(r: Rect, time: f32) {
    let pulse = 0.75 + 0.25 * (time * 6.0).sin();
    let g = Rect::new(r.x - 5.0, r.y - 5.0, r.w + 10.0, r.h + 10.0);
    render::rounded_rect(
        g,
        14.0,
        pal::with_alpha(pal::MINT, 0.0),
        Some((pal::with_alpha(pal::MINT, pulse), 3.0)),
    );
}

fn style_colors(style: Style, held: bool) -> (Color, Color, Color) {
    let (fill, border, text) = match style {
        Style::Primary => (pal::MINT, pal::INK, pal::INK),
        Style::Normal => (pal::CARD, pal::INK, pal::INK),
        Style::Gold => (pal::rgb(0xFFFBEB), pal::GOLD, pal::INK),
        Style::Danger => (pal::DANGER, pal::INK, pal::WHITE),
        Style::Disabled => (pal::rgb(0xE2E8F0), pal::MUTED, pal::MUTED),
    };
    let fill = if held { pal::shade(fill, 0.25) } else { fill };
    (fill, border, text)
}

/// Draw a card-style button; returns true when tapped (release inside). Pressed buttons
/// shift down 2 px and lighten. `still` = also require no drag (inside scroll lists).
pub fn button_ex(
    cx: &Ctx,
    r: Rect,
    label: &str,
    size: f32,
    style: Style,
    focused: bool,
    still: bool,
) -> bool {
    let p = &cx.input.pointer;
    let held = if still { p.held_still(r) } else { p.held(r) };
    let tapped = if still {
        p.tapped_still(r)
    } else {
        p.tapped(r)
    };
    let dy = if held { 2.0 } else { 0.0 };
    let rr = Rect::new(r.x, r.y + dy, r.w, r.h);
    let (fill, border, text) = style_colors(style, held);
    if !held {
        let shadow = Rect::new(r.x + 3.0, r.y + 4.0, r.w, r.h);
        render::fill_rounded_rect(shadow, 12.0, pal::CARD_SHADOW);
    }
    let bw = if style == Style::Gold { 3.0 } else { 2.0 };
    render::rounded_rect(rr, 12.0, fill, Some((border, bw)));
    render::text_in_rect(&cx.fonts.bold, label, size, rr, text);
    if focused {
        focus_ring(rr, cx.time);
    }
    tapped
}

pub fn button(cx: &Ctx, r: Rect, label: &str, style: Style, focused: bool) -> bool {
    button_ex(cx, r, label, 16.0, style, focused, false)
}

/// [`button`] with its keyboard shortcut drawn as a keycap at the right end; the keycap
/// is left out on touch devices.
pub fn button_with_key(
    cx: &Ctx,
    r: Rect,
    label: &str,
    key: &str,
    style: Style,
    focused: bool,
) -> bool {
    let tapped = button_ex(cx, r, label, 16.0, style, focused, false);
    if !cx.touch_device() {
        let dy = if cx.input.pointer.held(r) { 2.0 } else { 0.0 };
        let s = (r.h * 0.5).min(26.0);
        let w = icons::keycap_label_width(&cx.fonts.bold, s, key);
        let c = Vec2::new(r.x + r.w - 12.0 - w / 2.0, r.y + r.h / 2.0 + dy - 1.0);
        icons::keycap_label(&cx.fonts.bold, c, s, key);
    }
    tapped
}

/// A drawn icon callback `(center, size, color)`, e.g. `&|c, s, col| icons::pause(c, s, col)`.
pub type IconFn<'a> = &'a dyn Fn(Vec2, f32, Color);

/// Icon button (DESIGN §15): the icon alone centered, or icon + word with an 8 px gap.
/// The icon follows the button's text color and press feedback matches `button_ex`.
/// `word` = `None` draws the icon only; `None` icon with a word is just a labeled button.
pub fn icon_button(
    cx: &Ctx,
    r: Rect,
    icon: Option<IconFn>,
    word: Option<&str>,
    icon_size: f32,
    style: Style,
    focused: bool,
) -> bool {
    let p = &cx.input.pointer;
    let held = p.held(r);
    let tapped = p.tapped(r);
    let dy = if held { 2.0 } else { 0.0 };
    let rr = Rect::new(r.x, r.y + dy, r.w, r.h);
    let (fill, border, text) = style_colors(style, held);
    if !held {
        let shadow = Rect::new(r.x + 3.0, r.y + 4.0, r.w, r.h);
        render::fill_rounded_rect(shadow, 12.0, pal::CARD_SHADOW);
    }
    let bw = if style == Style::Gold { 3.0 } else { 2.0 };
    render::rounded_rect(rr, 12.0, fill, Some((border, bw)));
    let cy = rr.y + rr.h / 2.0;
    match (icon, word) {
        (Some(draw), Some(word)) => {
            let tw = render::text_width(&cx.fonts.bold, word, 16.0);
            let x = rr.x + (rr.w - (icon_size + 8.0 + tw)) / 2.0;
            draw(v2(x + icon_size / 2.0, cy), icon_size, text);
            render::draw_text(
                &cx.fonts.bold,
                word,
                16.0,
                v2(x + icon_size + 8.0, cy - 16.0 * 0.73 / 2.0),
                text,
                Align::Left,
                None,
            );
        }
        (Some(draw), None) => draw(v2(rr.x + rr.w / 2.0, cy), icon_size, text),
        (None, Some(word)) => {
            render::text_in_rect(&cx.fonts.bold, word, 16.0, rr, text);
        }
        (None, None) => {}
    }
    if focused {
        focus_ring(rr, cx.time);
    }
    tapped
}

/// Universal BACK at top-left (98x48): drawn back arrow + the word. Returns true when tapped.
pub fn back_button(cx: &Ctx) -> bool {
    icon_button(
        cx,
        BACK_RECT,
        Some(&|c, s, col| icons::back_arrow(c, s, col)),
        Some("BACK"),
        18.0,
        Style::Normal,
        false,
    )
}

/// Row of tab pills; returns the tapped tab index.
pub fn tabs(cx: &Ctx, rects: &[Rect], labels: &[&str], active: usize) -> Option<usize> {
    let mut hit = None;
    for (i, (&r, label)) in rects.iter().zip(labels).enumerate() {
        let p = &cx.input.pointer;
        let on = i == active;
        let fill = if on {
            pal::MINT_LIGHT
        } else if p.held(r) {
            pal::shade(pal::CARD, -0.05)
        } else {
            pal::CARD
        };
        let border = if on { pal::INK } else { pal::MUTED };
        render::pill(r, fill, Some((border, 2.0)));
        let tc = if on { pal::INK } else { pal::MUTED };
        render::text_in_rect(&cx.fonts.bold, label, 16.0, r, tc);
        if p.tapped(r) {
            hit = Some(i);
        }
    }
    hit
}

/// `MONEY: n` right-aligned from `right_x` at `y` (cap top).
pub fn currency(cx: &Ctx, right_x: f32, y: f32) {
    let f = &cx.fonts.bold;
    let money = format!("MONEY: {}", fmt_thousands(cx.save.money()));
    let r2 = render::draw_text(
        f,
        &money,
        16.0,
        v2(right_x, y),
        pal::MONEY,
        Align::Right,
        None,
    );
    render::money_icon(v2(r2.x - 12.0, y + 6.0), 16.0);
}

/// Graph-paper backdrop slowly drifting (menus).
pub fn screen_bg(cx: &Ctx) {
    render::draw_background(cx.time * 14.0, 0.0, cx.time);
}

/// Outline for loose text over `equipped_screen_bg`: some backgrounds are dark.
pub const ON_BACKDROP: Option<(Color, f32)> = Some((pal::PAPER, 1.5));

/// The player's equipped background, slowly drifting (Title, Main Menu).
pub fn equipped_screen_bg(cx: &Ctx) {
    render::draw_background_id(cx.time * 14.0, 0.0, cx.time, &cx.save.equipped_background);
}

/// Paper bands over everything outside `view` vertically, so list rows scrolled past the
/// edges are hidden under the header/footer (cheap clipping without scissor state).
pub fn mask_outside(view: Rect) {
    let top = Rect::new(0.0, 0.0, render::LOGICAL_W, view.y);
    render::fill_rect(top, pal::PAPER);
    render::fill_rect(
        Rect::new(0.0, view.y - 2.0, render::LOGICAL_W, 2.0),
        pal::CARD_SHADOW,
    );
    let bottom_y = view.y + view.h;
    let bottom = Rect::new(
        0.0,
        bottom_y,
        render::LOGICAL_W,
        render::LOGICAL_H - bottom_y,
    );
    render::fill_rect(bottom, pal::PAPER);
    render::fill_rect(
        Rect::new(0.0, bottom_y, render::LOGICAL_W, 2.0),
        pal::CARD_SHADOW,
    );
}

/// Thin scrollbar on the right edge of `view`.
pub fn scrollbar(view: Rect, offset: f32, content_h: f32) {
    if content_h <= view.h {
        return;
    }
    let frac = view.h / content_h;
    let h = (view.h * frac).max(24.0);
    let t = offset / (content_h - view.h);
    let y = view.y + (view.h - h) * t;
    render::pill(
        Rect::new(472.0, y, 4.0, h),
        pal::with_alpha(pal::MUTED, 0.5),
        None,
    );
}

/// Collection progress line: `label` at the left, `cur/total` at the right, and a pill
/// bar between them filled to `cur/total` (gold once complete). `r.h` is the text row
/// height; the bar is centered inside it.
pub fn progress_line(cx: &Ctx, r: Rect, label: &str, cur: u32, total: u32) {
    progress_line_sized(cx, r, label, cur, total, 11.0);
}

/// [`progress_line`] at an explicit text `size` (mini bars inside menu buttons use 9).
pub fn progress_line_sized(cx: &Ctx, r: Rect, label: &str, cur: u32, total: u32, size: f32) {
    let f = &cx.fonts.bold;
    render::draw_text(f, label, size, v2(r.x, r.y), pal::MUTED, Align::Left, None);
    let lw = render::text_width(f, label, size);
    progress_bar_sized(
        cx,
        Rect::new(r.x + lw + 6.0, r.y, r.w - lw - 6.0, r.h),
        cur,
        total,
        size,
    );
}

/// Progress bar with `cur/total` at the right edge of `r` and no label (for bars
/// that live inside a button whose label is the button's own text).
pub fn progress_bar(cx: &Ctx, r: Rect, cur: u32, total: u32) {
    progress_bar_sized(cx, r, cur, total, 11.0);
}

/// [`progress_bar`] at an explicit text `size`.
pub fn progress_bar_sized(cx: &Ctx, r: Rect, cur: u32, total: u32, size: f32) {
    let f = &cx.fonts.bold;
    let count = format!("{cur}/{total}");
    let cw = render::text_width(f, &count, size);
    render::draw_text(
        f,
        &count,
        size,
        v2(r.x + r.w, r.y),
        pal::INK,
        Align::Right,
        None,
    );
    let bh = (size * 0.7).max(5.0);
    let bar = Rect::new(r.x, r.y + (r.h - bh) / 2.0, (r.w - cw - 6.0).max(0.0), bh);
    render::pill(bar, pal::rgb(0xE2E8F0), Some((pal::INK, 1.0)));
    let frac = cur as f32 / total.max(1) as f32;
    if frac > 0.0 {
        let fill_w = (bar.w * frac).max(bar.h);
        let c = if total > 0 && cur >= total {
            pal::GOLD
        } else {
            pal::MINT
        };
        render::pill(Rect::new(bar.x, bar.y, fill_w, bar.h), c, None);
    }
}

/// A regular-sized menu button that carries collection counts inside it, under the
/// `label`: each `(label, cur, total)` is drawn as plain `LABEL n/m` text (no bar),
/// split across the remaining width (two per row, so two counts sit half/half the
/// width instead of stacked). Returns true when tapped.
pub fn button_with_counts(
    cx: &Ctx,
    r: Rect,
    label: &str,
    style: Style,
    focused: bool,
    counts: &[(&str, u32, u32)],
) -> bool {
    let p = &cx.input.pointer;
    let held = p.held(r);
    let tapped = p.tapped(r);
    let dy = if held { 2.0 } else { 0.0 };
    let rr = Rect::new(r.x, r.y + dy, r.w, r.h);
    let (fill, border, text) = style_colors(style, held);
    if !held {
        let shadow = Rect::new(r.x + 3.0, r.y + 4.0, r.w, r.h);
        render::fill_rounded_rect(shadow, 12.0, pal::CARD_SHADOW);
    }
    let bw = if style == Style::Gold { 3.0 } else { 2.0 };
    render::rounded_rect(rr, 12.0, fill, Some((border, bw)));
    // The title is centered in the full button rect, exactly like `button_ex`, so it
    // sits on the same px as the plain buttons' titles; the counts hug the bottom.
    render::text_in_rect(&cx.fonts.bold, label, 16.0, rr, text);
    let n = counts.len();
    if n > 0 {
        let cols = if n > 2 { 2 } else { n };
        let rows = n.div_ceil(cols);
        let row_h = 15.0;
        let gap = 3.0;
        let counts_h = rows as f32 * row_h + (rows - 1) as f32 * gap;
        let area = Rect::new(rr.x + 8.0, rr.y + rr.h - counts_h, rr.w - 16.0, counts_h);
        let cw = (area.w - gap * (cols - 1) as f32) / cols as f32;
        for (i, (lab, cur, total)) in counts.iter().enumerate() {
            let lr = Rect::new(
                area.x + (i % cols) as f32 * (cw + gap),
                area.y + (i / cols) as f32 * (row_h + gap),
                cw,
                row_h,
            );
            let s = format!("{lab} {cur}/{total}");
            render::text_in_rect(&cx.fonts.bold, &s, 9.0, lr, pal::MUTED);
        }
    }
    if focused {
        focus_ring(rr, cx.time);
    }
    tapped
}

/// Screen header text (22 px bold) centered at `y`.
pub fn header(cx: &Ctx, title: &str, y: f32) {
    render::draw_text(
        &cx.fonts.bold,
        title,
        22.0,
        v2(240.0, y),
        pal::INK,
        Align::Center,
        Some((pal::PAPER, 2.0)),
    );
}

/// Small status pill with a drawn icon before the word (padlock / check); returns its rect.
pub fn tag_icon(
    cx: &Ctx,
    draw: IconFn,
    text: &str,
    pos: Vec2,
    fill: Color,
    fg: Color,
    align: Align,
) -> Rect {
    let icon = 12.0;
    let w = render::text_width(&cx.fonts.bold, text, 11.0) + 14.0 + icon + 4.0;
    let x = match align {
        Align::Left => pos.x,
        Align::Center => pos.x - w / 2.0,
        Align::Right => pos.x - w,
    };
    let r = Rect::new(x, pos.y, w, 18.0);
    render::pill(r, fill, Some((pal::INK, 1.5)));
    draw(v2(r.x + 7.0 + icon / 2.0, r.y + r.h / 2.0), icon, fg);
    render::draw_text(
        &cx.fonts.bold,
        text,
        11.0,
        v2(r.x + 7.0 + icon + 4.0, r.y + (r.h - 11.0 * 0.73) / 2.0),
        fg,
        Align::Left,
        None,
    );
    r
}

/// Small status/origin pill with text, sized to fit; returns its rect.
pub fn tag(cx: &Ctx, text: &str, pos: Vec2, fill: Color, fg: Color, align: Align) -> Rect {
    let w = render::text_width(&cx.fonts.bold, text, 11.0) + 14.0;
    let x = match align {
        Align::Left => pos.x,
        Align::Center => pos.x - w / 2.0,
        Align::Right => pos.x - w,
    };
    let r = Rect::new(x, pos.y, w, 18.0);
    render::pill(r, fill, Some((pal::INK, 1.5)));
    render::text_in_rect(&cx.fonts.bold, text, 11.0, r, fg);
    r
}

/// Full-screen dim used behind modals and overlays.
pub fn dim(alpha: f32) {
    let r = Rect::new(0.0, 0.0, render::LOGICAL_W, render::LOGICAL_H);
    render::fill_rect(r, pal::with_alpha(pal::rgb(0x0F1020), alpha));
}

/// Truncate `s` with `...` so it fits `max_w` at `size` in `font`.
fn fit_text(font: &crate::render::Font, s: &str, size: f32, max_w: f32) -> String {
    if render::text_width(font, s, size) <= max_w {
        return s.to_owned();
    }
    let mut out = String::new();
    for ch in s.chars() {
        let candidate = format!("{out}{ch}...");
        if render::text_width(font, &candidate, size) > max_w {
            break;
        }
        out.push(ch);
    }
    format!("{out}...")
}

/// Global now-playing chip (DESIGN §13.4, owner request): bottom-left pill with the drawn
/// music-note icon and the playing track's title. Drawn by the app above every other
/// element (main menu, run, pause and result screen alike) and tappable as a master
/// mute toggle. Returns true when tapped.
pub fn now_playing_chip(cx: &Ctx) -> bool {
    let id = cx
        .audio
        .current_bgm()
        .map(str::to_owned)
        .unwrap_or_else(|| cx.save.equipped_bgm.clone());
    let title = content::tracks::display_title(&id);
    if title.is_empty() {
        return false;
    }
    let size = 11.0;
    let text = fit_text(&cx.fonts.bold, title, size, 220.0);
    let tw = render::text_width(&cx.fonts.bold, &text, size);
    let r = Rect::new(12.0, 772.0 + render::EXTRA_H, 36.0 + tw, 26.0);
    let p = &cx.input.pointer;
    let dy = if p.held(r) { 2.0 } else { 0.0 };
    let rr = Rect::new(r.x, r.y + dy, r.w, r.h);
    render::pill(rr, pal::with_alpha(pal::PAPER, 0.85), Some((pal::INK, 1.5)));
    let icon_c = v2(rr.x + 15.0, rr.y + rr.h / 2.0);
    if cx.save.muted {
        icons::music_note_muted(icon_c, 14.0, pal::INK);
    } else {
        icons::music_note(icon_c, 14.0, pal::INK);
    }
    render::text_in_rect(
        &cx.fonts.bold,
        &text,
        size,
        Rect::new(rr.x + 28.0, rr.y, tw, rr.h),
        pal::INK,
    );
    p.tapped(r)
}

/// Draw the equipped/preview chibi standing on a platform, bouncing.
pub fn bouncing_chibi(char_id: &str, hat: &str, skin: &str, base: Vec2, scale: f32, time: f32) {
    use crate::render::{PlatformLook, Pose, platforms::PLATFORM_W};
    let period = 0.9;
    let ph = (time % period) / period;
    let jump = 4.0 * ph * (1.0 - ph);
    let h = 46.0 * scale * jump;
    let mut pose = Pose::new(v2(base.x, base.y - h));
    let squash = if !(0.08..=0.95).contains(&ph) {
        (1.18, 0.84)
    } else {
        (1.0, 1.0)
    };
    pose.scale = v2(scale * squash.0, scale * squash.1);
    pose.time = time;
    pose.rising = ph < 0.5;
    render::draw_platform(
        PlatformLook::SketchPad,
        skin,
        v2(base.x, base.y + 7.0),
        PLATFORM_W * scale.min(1.6),
        time,
    );
    render::draw_character(char_id, hat, &pose);
}
