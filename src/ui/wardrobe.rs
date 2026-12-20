//! Wardrobe (DESIGN §5.2, §13.5 + DESIGN-BACKGROUNDS §4): live preview stage, the
//! PROPS / TRAILS / PLATFORMS / BACKGROUNDS tabs and a drag-scrollable list. Unlocked rows
//! equip on tap; locked rows preview at full look and only buzz.

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::nav::wrap;
use super::widgets;
use super::{Ctx, Dest, Nav, Scroll, lock_text, obtained_text, origin_color, owned_of_kind};
use crate::audio::Sfx;
use crate::content::backgrounds;
use crate::content::{self, ItemDef, ItemKind, Source};
use crate::render::{self, Align, PlatformLook, Pose, palette as pal, v2};
use crate::save;

const TABS: [(&str, ItemKind); 4] = [
    ("PROPS", ItemKind::Hat),
    ("TRAILS", ItemKind::Trail),
    ("PLATFORMS", ItemKind::PlatformSkin),
    ("BACKGROUNDS", ItemKind::Background),
];
const STAGE: Rect = Rect {
    x: 12.0,
    y: 64.0,
    w: 456.0,
    h: 156.0,
};
const TAB_Y: f32 = 232.0;
const TAB_H: f32 = 48.0;
const TAB_GAP: f32 = 6.0;
/// Collection line under the tab row for the active tab's cosmetic kind (the same
/// full-width line style the milestones page uses for its bar).
const BARS_Y: f32 = 286.0;
const BAR_H: f32 = 16.0;
const VIEW: Rect = Rect {
    x: 0.0,
    y: 312.0,
    w: 480.0,
    h: 458.0 + render::EXTRA_H,
};
const ROW_H: f32 = 56.0;
const ROW_GAP: f32 = 8.0;

/// Preview band cycle: hold 2.4 s, lerp 0.6 s (DESIGN-BACKGROUNDS §4).
const BAND_HOLD: f32 = 2.4;
const BAND_LERP: f32 = 0.6;
/// Stage scroll speed (parallax visible).
const STAGE_SCROLL: f32 = 40.0;

#[derive(Default)]
pub struct Wardrobe {
    tab: usize,
    focus: usize,
    scroll: Scroll,
    init: bool,
}

fn items(tab: usize, save: &crate::save::SaveData) -> Vec<&'static ItemDef> {
    let (mut owned, locked): (Vec<_>, Vec<_>) =
        content::items_of_kind(TABS[tab].1).partition(|d| save.is_unlocked(d.id));
    owned.extend(locked);
    owned
}

/// Re-selecting the equipped prop unequips it, same as picking "none".
fn equip_target<'a>(cx: &Ctx, def: &'a ItemDef) -> &'a str {
    if def.kind == ItemKind::Hat && equipped(cx, def.kind) == def.id {
        save::DEFAULT_HAT
    } else {
        def.id
    }
}

fn equipped(cx: &Ctx, kind: ItemKind) -> &str {
    match kind {
        ItemKind::Hat => &cx.save.equipped_hat,
        ItemKind::Trail => &cx.save.equipped_trail,
        ItemKind::PlatformSkin => &cx.save.equipped_platform,
        _ => &cx.save.equipped_background,
    }
}

/// Four equal-width tab pills filling the 456 px row, each tall enough for its bar.
fn tab_rects(cx: &Ctx) -> Vec<Rect> {
    let widths: Vec<f32> = TABS
        .iter()
        .map(|(label, _)| render::text_width(&cx.fonts.bold, label, 16.0) + 24.0)
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + TAB_GAP * (widths.len() - 1) as f32;
    let mut x = 240.0 - total / 2.0;
    widths
        .into_iter()
        .map(|w| {
            let r = Rect::new(x, TAB_Y, w, TAB_H);
            x += w + TAB_GAP;
            r
        })
        .collect()
}

/// Locked backgrounds at full look plus a padlock at the swatch's bottom-right.
fn draw_lock(c: Vec2, s: f32) {
    render::circle(
        v2(c.x, c.y - 0.18 * s),
        0.26 * s,
        pal::with_alpha(pal::WHITE, 0.0),
        Some((pal::rgb(0xCBD5E1), 0.10 * s)),
    );
    let body = Rect::new(c.x - 0.36 * s, c.y - 0.04 * s, 0.72 * s, 0.50 * s);
    render::fill_rounded_rect(body, 0.08 * s, pal::rgb(0x94A3B8));
    render::fill_rect(
        Rect::new(c.x - 0.06 * s, c.y + 0.16 * s, 0.12 * s, 0.12 * s),
        pal::INK,
    );
    render::polygon(
        &[
            v2(c.x - 0.04 * s, c.y + 0.18 * s),
            v2(c.x + 0.04 * s, c.y + 0.18 * s),
            v2(c.x, c.y + 0.32 * s),
        ],
        pal::INK,
        None,
    );
}

/// 40x40 swatch: four 10 px stripes of the band-0..3 base colors, ink outline.
fn draw_swatch(r: Rect, bg_id: &str) {
    render::rounded_rect(r, 6.0, pal::CARD, Some((pal::INK, 2.0)));
    let inner = Rect::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0);
    for band in 0..4 {
        let heights = [0.0, 1500.0, 3000.0, 5000.0];
        let id = backgrounds::static_id(bg_id);
        let base = bg_base(id, heights[band]);
        let y = inner.y + band as f32 * inner.h / 4.0;
        render::fill_rect(Rect::new(inner.x, y, inner.w, inner.h / 4.0), base);
    }
}

fn bg_base(id: &str, height: f32) -> macroquad::color::Color {
    render::background::base_color(id, height)
}

impl Wardrobe {
    /// QA capture (`--screen-shot wardrobe_backgrounds`): open the BACKGROUNDS tab.
    pub fn focus_tab(&mut self, save: &crate::save::SaveData, tab: usize) {
        self.init = true;
        self.tab = tab.min(TABS.len() - 1);
        let list = items(self.tab, save);
        let eq = TABS[self.tab].1;
        let equipped = match eq {
            ItemKind::Hat => &save.equipped_hat,
            ItemKind::Trail => &save.equipped_trail,
            ItemKind::PlatformSkin => &save.equipped_platform,
            _ => &save.equipped_background,
        };
        self.focus = list.iter().position(|d| d.id == equipped).unwrap_or(0);
        self.scroll = Scroll::default();
    }

    fn set_tab(&mut self, cx: &Ctx, tab: usize) {
        self.tab = tab;
        let list = items(tab, &cx.save);
        let eq = equipped(cx, TABS[tab].1);
        self.focus = list.iter().position(|d| d.id == eq).unwrap_or(0);
        self.scroll = Scroll::default();
        self.scroll
            .ensure_visible(self.focus as f32 * (ROW_H + ROW_GAP), ROW_H, VIEW.h);
    }

    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
        if !self.init {
            self.init = true;
            self.set_tab(cx, 0);
        }
        let keys = cx.input.keys;
        if keys.back {
            return Nav::To(Dest::MainMenu);
        }
        if keys.tab_prev || keys.left {
            self.set_tab(cx, wrap(self.tab, TABS.len(), -1));
            cx.sfx(Sfx::UiMove);
        } else if keys.tab_next || keys.right {
            self.set_tab(cx, wrap(self.tab, TABS.len(), 1));
            cx.sfx(Sfx::UiMove);
        }
        let list = items(self.tab, &cx.save);
        let n = list.len();
        if keys.up || keys.down {
            self.focus = wrap(self.focus, n, if keys.up { -1 } else { 1 });
            self.scroll
                .ensure_visible(self.focus as f32 * (ROW_H + ROW_GAP), ROW_H, VIEW.h);
            cx.sfx(Sfx::UiMove);
        }
        if keys.confirm() && n > 0 {
            let target = equip_target(cx, list[self.focus]);
            if cx.try_equip(target) {
                self.focus = list
                    .iter()
                    .position(|d| d.id == target)
                    .unwrap_or(self.focus);
            }
        }
        let content_h = n as f32 * (ROW_H + ROW_GAP);
        let (input, dt) = (cx.input, cx.dt);
        self.scroll.update(&input, VIEW, content_h, dt);

        widgets::screen_bg(cx);
        let mut tapped = None;
        for (i, def) in list.iter().enumerate() {
            let y = VIEW.y + 4.0 + i as f32 * (ROW_H + ROW_GAP) - self.scroll.offset;
            if y + ROW_H < VIEW.y || y > VIEW.y + VIEW.h {
                continue;
            }
            let r = Rect::new(18.0, y, 444.0, ROW_H);
            if self.draw_row(cx, def, r, i == self.focus) && VIEW.contains(cx.input.pointer.pos) {
                tapped = Some(i);
            }
        }
        widgets::mask_outside(VIEW);
        widgets::scrollbar(VIEW, self.scroll.offset, content_h);
        if let Some(i) = tapped {
            self.focus = i;
            if cx.save.is_unlocked(list[i].id) {
                let target = equip_target(cx, list[i]);
                if cx.try_equip(target) {
                    self.focus = list.iter().position(|d| d.id == target).unwrap_or(i);
                }
            } else {
                cx.sfx(Sfx::UiDenied);
            }
        }

        if list.is_empty() {
            widgets::header(cx, TABS[self.tab].0, 22.0);
        } else {
            self.draw_stage(cx, list[self.focus]);
        }
        let rects = tab_rects(cx);
        let labels: Vec<&str> = TABS.iter().map(|t| t.0).collect();
        if let Some(t) = widgets::tabs(cx, &rects, &labels, self.tab)
            && t != self.tab
        {
            self.set_tab(cx, t);
            cx.sfx(Sfx::UiMove);
        }
        let (owned, total) = owned_of_kind(&cx.save, TABS[self.tab].1);
        widgets::progress_line(
            cx,
            Rect::new(18.0, BARS_Y, 444.0, BAR_H),
            "OWNED",
            owned,
            total,
        );
        if widgets::back_button(cx) {
            return Nav::To(Dest::MainMenu);
        }
        Nav::Stay
    }

    fn draw_row(&self, cx: &Ctx, def: &ItemDef, r: Rect, focused: bool) -> bool {
        let p = &cx.input.pointer;
        let held = p.held_still(r);
        let rr = Rect::new(r.x, r.y + if held { 2.0 } else { 0.0 }, r.w, r.h);
        let unlocked = cx.save.is_unlocked(def.id);
        let is_eq = equipped(cx, def.kind) == def.id;
        let border = origin_color(def);
        let fill = if is_eq {
            pal::with_alpha(pal::MINT_LIGHT, 1.0)
        } else if unlocked {
            pal::CARD
        } else {
            pal::rgb(0xE2E8F0)
        };
        render::panel_colored(rr, fill, border);
        if def.kind == ItemKind::Background {
            draw_swatch(Rect::new(rr.x + 8.0, rr.y + 8.0, 40.0, 40.0), def.id);
            if !unlocked {
                draw_lock(v2(rr.x + 48.0, rr.y + 48.0), 16.0);
            }
        }
        // Background rows carry a swatch, so their text shifts right by 48 px.
        let text_x = if def.kind == ItemKind::Background {
            rr.x + 56.0
        } else {
            rr.x + 14.0
        };
        let tc = if unlocked { pal::INK } else { pal::MUTED };
        render::draw_text(
            &cx.fonts.bold,
            content::item_name(def),
            16.0,
            v2(text_x, rr.y + 12.0),
            tc,
            Align::Left,
            None,
        );
        let sub = match def.source {
            Source::Default => "DEFAULT",
            Source::Gacha => "GACHA",
            Source::Achievement(_) => "MILESTONE",
            Source::Signature(_) => "LV.5",
            Source::Owns(_) => "OSHI SET",
        };
        render::draw_text(
            &cx.fonts.bold,
            sub,
            11.0,
            v2(text_x, rr.y + 34.0),
            pal::MUTED,
            Align::Left,
            None,
        );
        let (label, bg, icon): (&str, Color, Option<widgets::IconFn>) = if is_eq {
            (
                "EQUIPPED",
                pal::MINT,
                Some(&|c, s, col| render::icons::check(c, s, col)),
            )
        } else if unlocked {
            ("OWNED", pal::CARD, None)
        } else if matches!(def.source, Source::Achievement(_)) {
            (
                "LOCKED - MILESTONE",
                pal::CARD_SHADOW,
                Some(&|c, s, col| render::icons::padlock(c, s, col)),
            )
        } else if matches!(def.source, Source::Signature(_)) {
            (
                "LOCKED - LV.5",
                pal::CARD_SHADOW,
                Some(&|c, s, col| render::icons::padlock(c, s, col)),
            )
        } else {
            (
                "LOCKED - GACHA",
                pal::CARD_SHADOW,
                Some(&|c, s, col| render::icons::padlock(c, s, col)),
            )
        };
        let tag_pos = v2(rr.x + rr.w - 12.0, rr.y + 19.0);
        match icon {
            Some(draw) => widgets::tag_icon(cx, draw, label, tag_pos, bg, pal::INK, Align::Right),
            None => widgets::tag(cx, label, tag_pos, bg, pal::INK, Align::Right),
        };
        if focused {
            widgets::focus_ring(rr, cx.time);
        }
        p.tapped_still(r)
    }

    fn draw_stage(&self, cx: &Ctx, sel: &ItemDef) {
        let s = &cx.save;
        if sel.kind == ItemKind::Background {
            self.draw_background_stage(cx, sel);
            return;
        }
        render::panel(STAGE);
        let pick = |kind: ItemKind, cur: &str| -> String {
            if sel.kind == kind {
                sel.id.to_string()
            } else {
                cur.to_string()
            }
        };
        let hat = pick(ItemKind::Hat, &s.equipped_hat);
        let trail = pick(ItemKind::Trail, &s.equipped_trail);
        let skin = pick(ItemKind::PlatformSkin, &s.equipped_platform);
        preview(
            cx,
            &s.equipped_character,
            &hat,
            &trail,
            &skin,
            if sel.kind == ItemKind::PlatformSkin {
                &SKIN_SIDE_PADS
            } else {
                &SIDE_PADS
            },
            v2(150.0, 196.0),
        );

        let f = &cx.fonts;
        render::draw_text(
            &f.bold,
            content::item_name(sel),
            16.0,
            v2(262.0, 84.0),
            pal::INK,
            Align::Left,
            None,
        );
        let mut y = 108.0;
        for line in render::wrap_text(&f.regular, content::blurb(sel.id), 13.0, 196.0)
            .iter()
            .take(4)
        {
            render::draw_text(
                &f.regular,
                line,
                13.0,
                v2(262.0, y),
                pal::MUTED,
                Align::Left,
                None,
            );
            y += 17.0;
        }
        if s.is_unlocked(sel.id) {
            if let Some(how) = obtained_text(sel) {
                render::draw_text(
                    &f.bold,
                    &how,
                    11.0,
                    v2(262.0, y + 2.0),
                    pal::MUTED,
                    Align::Left,
                    None,
                );
            }
        } else {
            render::icons::padlock(v2(270.0, y + 8.0), 12.0, pal::DANGER);
            let lines = render::wrap_text(&f.bold, &lock_text(sel), 11.0, 180.0);
            for line in lines.iter().take(2) {
                render::draw_text(
                    &f.bold,
                    line,
                    11.0,
                    v2(284.0, y + 2.0),
                    pal::DANGER,
                    Align::Left,
                    None,
                );
                y += 14.0;
            }
        }
    }

    /// Background stage: the focused background clipped to the stage with the chibi on
    /// three sample pads using the equipped skin, cycling the four bands.
    fn draw_background_stage(&self, cx: &Ctx, sel: &ItemDef) {
        render::panel(STAGE);
        let inner = Rect::new(STAGE.x + 3.0, STAGE.y + 3.0, STAGE.w - 6.0, STAGE.h - 6.0);
        let (band, height) = band_cycle(cx.time);
        let scroll = cx.time * STAGE_SCROLL;
        render::draw_background_in(inner, scroll, height, cx.time, sel.id);
        // Three sample pads on the equipped skin: normal, moving, intact glass decoy.
        let skin = &cx.save.equipped_platform;
        let base_y = inner.y + inner.h - 26.0;
        let bob = (cx.time * 2.0).sin() * 2.0;
        let looks = [
            (PlatformLook::SketchPad, inner.x + 74.0),
            (PlatformLook::Conveyor { dir: 1.0 }, inner.x + 226.0),
            (PlatformLook::CopiumGlass { shatter: 0.0 }, inner.x + 382.0),
        ];
        for (look, x) in looks {
            render::draw_platform(look, skin, v2(x, base_y + bob), 64.0, cx.time);
        }
        let mut pose = Pose::new(v2(inner.x + 226.0, base_y + bob - 14.0));
        pose.scale = v2(1.3, 1.3);
        pose.time = cx.time;
        pose.rising = ((cx.time * 1.1) % 1.1) < 0.55;
        render::draw_character_outfit(
            &cx.save.equipped_character,
            &cx.save.equipped_hat,
            cx.save.character_outfit(&cx.save.equipped_character),
            &pose,
        );

        let f = &cx.fonts;
        let name = backgrounds::band_name(sel.id, band);
        let w = render::text_width(&f.bold, name, 11.0) + 16.0;
        let pill = Rect::new(inner.x + 8.0, inner.y + inner.h - 26.0, w, 20.0);
        render::pill(pill, pal::CARD, Some((pal::INK, 1.5)));
        render::text_in_rect(&f.bold, name, 11.0, pill, pal::INK);

        if !cx.save.is_unlocked(sel.id) {
            let lw = render::text_width(&f.bold, content::copy::STAGE_LOCKED, 16.0) + 40.0;
            let lr = Rect::new(inner.x + inner.w - lw - 8.0, inner.y + 8.0, lw, 28.0);
            render::pill(lr, pal::CARD, Some((pal::INK, 2.0)));
            draw_lock(v2(lr.x + 16.0, lr.y + 14.0), 14.0);
            render::draw_text(
                &f.bold,
                content::copy::STAGE_LOCKED,
                16.0,
                v2(lr.x + 28.0, lr.y + 7.0),
                pal::INK,
                Align::Left,
                None,
            );
        }
    }
}

/// `(band, height_m)` for the stage cycle: hold each band, then lerp to the next.
pub(crate) fn band_cycle(time: f32) -> (usize, f32) {
    let period = BAND_HOLD + BAND_LERP;
    let total = period * 4.0;
    let t = time.rem_euclid(total);
    let step = (t / period).floor() as usize;
    let local = t - step as f32 * period;
    let starts = backgrounds::BAND_STARTS;
    let band = step.min(3);
    let next = (band + 1).min(3);
    if band == 3 {
        return (3, starts[3]);
    }
    if local < BAND_HOLD {
        (band, starts[band])
    } else {
        let k = (local - BAND_HOLD) / BAND_LERP;
        (band, starts[band] + (starts[next] - starts[band]) * k)
    }
}

/// Twelve trail particles (or a sample path) streaming down from a chibi whose feet are at `feet`.
pub fn trail_particles(t: f32, trail: &str, feet: Vec2) {
    if render::trail_spec(trail).style == render::TrailStyle::Path {
        render::trail_paths::draw_demo(trail, t, v2(feet.x, feet.y - 14.0), 46.0);
        return;
    }
    for k in 0..12u32 {
        let age = ((t * 2.2 + k as f32 / 12.0).fract()).min(0.99);
        let pos = v2(
            feet.x + ((k * 37) % 13) as f32 - 6.0 + (age * 6.0 + k as f32).sin() * 4.0,
            feet.y - 14.0 + age * 46.0,
        );
        render::draw_trail_particle(trail, pos, age, k * 11 + 3);
    }
}

/// Pads around the chibi's own pad, offsets from its feet.
pub const SIDE_PADS: [(PlatformLook, Vec2); 2] = [
    (PlatformLook::SketchPad, Vec2::new(-70.0, -30.0)),
    (PlatformLook::Conveyor { dir: 1.0 }, Vec2::new(70.0, -50.0)),
];
/// The platforms tab shows every pad type a skin recolors.
const SKIN_SIDE_PADS: [(PlatformLook, Vec2); 3] = [
    (PlatformLook::Conveyor { dir: 1.0 }, Vec2::new(-80.0, -30.0)),
    (
        PlatformLook::CopiumGlass { shatter: 0.0 },
        Vec2::new(70.0, -50.0),
    ),
    (
        PlatformLook::GhostPing {
            bounces_left: 2,
            vanish: 0.0,
        },
        Vec2::new(-80.0, -100.0),
    ),
];

/// Chibi jumping on a sample pad with trail particles (feet rest on `base`).
pub fn preview(
    cx: &Ctx,
    char_id: &str,
    hat: &str,
    trail: &str,
    skin: &str,
    side_pads: &[(PlatformLook, Vec2)],
    base: Vec2,
) {
    let t = cx.time;
    let period = 1.1;
    let ph = (t % period) / period;
    let lift = 4.0 * ph * (1.0 - ph) * 70.0;
    let feet = v2(base.x, base.y - lift);
    let rising = ph < 0.5;
    for &(look, offset) in side_pads {
        render::draw_platform(look, skin, base + offset, 72.0, t);
    }
    render::draw_platform(
        PlatformLook::SketchPad,
        skin,
        v2(base.x, base.y + 7.0),
        88.0,
        t,
    );
    trail_particles(t, trail, feet);
    let mut pose = Pose::new(feet);
    pose.scale = if ph < 0.06 {
        v2(2.3, 1.7)
    } else {
        v2(2.0, 2.0)
    };
    pose.time = t;
    pose.rising = rising;
    render::draw_character(char_id, hat, &pose);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_cycle_holds_then_lerps_each_band() {
        let (b, h) = band_cycle(0.0);
        assert_eq!((b, h), (0, 0.0));
        let (b, h) = band_cycle(BAND_HOLD - 0.01);
        assert_eq!((b, h), (0, 0.0));
        let (b, h) = band_cycle(BAND_HOLD + BAND_LERP / 2.0);
        assert_eq!(b, 0);
        assert!((h - 750.0).abs() < 1.0, "{h}");
        let (b, h) = band_cycle((BAND_HOLD + BAND_LERP) + 0.5);
        assert_eq!((b, h), (1, 1500.0));
        // Last band holds forever (never wraps to a brighter band).
        let (b, h) = band_cycle((BAND_HOLD + BAND_LERP) * 3.0 + 1.0);
        assert_eq!((b, h), (3, 5000.0));
        assert_eq!(band_cycle((BAND_HOLD + BAND_LERP) * 4.0 + 0.5), (0, 0.0));
    }

    #[test]
    fn four_tabs_in_the_documented_order() {
        let ids: Vec<ItemKind> = TABS.iter().map(|t| t.1).collect();
        assert_eq!(ids[3], ItemKind::Background);
        assert_eq!(TABS[3].0, "BACKGROUNDS");
        assert_eq!(TABS.len(), 4);
    }

    #[test]
    fn tab_pills_are_regular_and_the_bars_sit_below_them() {
        // Tabs are the plain 48 px pills again; the collection line lives under
        // them and the list viewport starts below that line.
        const { assert!(TAB_H == 48.0) };
        const { assert!(VIEW.y >= BARS_Y + BAR_H) };
    }
}
