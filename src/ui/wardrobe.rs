//! Wardrobe (DESIGN §5.2, §13.5): live preview stage, HATS / TRAILS / PLATFORMS tabs and a
//! drag-scrollable list. Unlocked rows equip on tap; locked rows only preview.

use macroquad::color::Color;
use macroquad::math::Rect;

use super::nav::wrap;
use super::widgets;
use super::{Ctx, Dest, Nav, Scroll, item_rarity, lock_text, rarity_char};
use crate::audio::Sfx;
use crate::content::{self, ItemDef, ItemKind, Source};
use crate::render::{self, Align, PlatformLook, Pose, palette as pal, v2};

const TABS: [(&str, ItemKind); 3] = [
    ("HATS", ItemKind::Hat),
    ("TRAILS", ItemKind::Trail),
    ("PLATFORMS", ItemKind::PlatformSkin),
];
const VIEW: Rect = Rect {
    x: 0.0,
    y: 290.0,
    w: 480.0,
    h: 480.0,
};
const ROW_H: f32 = 56.0;
const ROW_GAP: f32 = 8.0;

#[derive(Default)]
pub struct Wardrobe {
    tab: usize,
    focus: usize,
    scroll: Scroll,
    init: bool,
}

fn items(tab: usize) -> Vec<&'static ItemDef> {
    content::items_of_kind(TABS[tab].1).collect()
}

fn equipped(cx: &Ctx, kind: ItemKind) -> &str {
    match kind {
        ItemKind::Hat => &cx.save.equipped_hat,
        ItemKind::Trail => &cx.save.equipped_trail,
        _ => &cx.save.equipped_platform,
    }
}

impl Wardrobe {
    fn set_tab(&mut self, cx: &Ctx, tab: usize) {
        self.tab = tab;
        let list = items(tab);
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
            self.set_tab(cx, wrap(self.tab, 3, -1));
            cx.sfx(Sfx::UiMove);
        } else if keys.tab_next || keys.right {
            self.set_tab(cx, wrap(self.tab, 3, 1));
            cx.sfx(Sfx::UiMove);
        }
        let list = items(self.tab);
        let n = list.len();
        if keys.up || keys.down {
            self.focus = wrap(self.focus, n, if keys.up { -1 } else { 1 });
            self.scroll
                .ensure_visible(self.focus as f32 * (ROW_H + ROW_GAP), ROW_H, VIEW.h);
            cx.sfx(Sfx::UiMove);
        }
        if keys.confirm() {
            cx.try_equip(list[self.focus].id);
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
                cx.try_equip(list[i].id);
            } else {
                cx.sfx(Sfx::UiMove);
            }
        }

        self.draw_stage(cx, list[self.focus]);
        let rects: Vec<Rect> = (0..3)
            .map(|i| Rect::new(12.0 + i as f32 * 154.0, 232.0, 148.0, 48.0))
            .collect();
        let labels: Vec<&str> = TABS.iter().map(|t| t.0).collect();
        if let Some(t) = widgets::tabs(cx, &rects, &labels, self.tab)
            && t != self.tab
        {
            self.set_tab(cx, t);
            cx.sfx(Sfx::UiMove);
        }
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
        let border = item_rarity(def).map_or(pal::INK, |r| render::rarity_color(rarity_char(r)));
        let fill = if is_eq {
            pal::with_alpha(pal::MINT_LIGHT, 1.0)
        } else if unlocked {
            pal::CARD
        } else {
            pal::rgb(0xE2E8F0)
        };
        render::panel_colored(rr, fill, border);
        let tc = if unlocked { pal::INK } else { pal::MUTED };
        render::draw_text(
            &cx.fonts.bold,
            def.name,
            16.0,
            v2(rr.x + 14.0, rr.y + 12.0),
            tc,
            Align::Left,
            None,
        );
        let sub = match def.source {
            Source::Default => "DEFAULT".to_string(),
            Source::Gacha(r) => format!("{}-RANK", rarity_char(r)),
            Source::Achievement(_) => "MILESTONE".to_string(),
        };
        render::draw_text(
            &cx.fonts.bold,
            &sub,
            11.0,
            v2(rr.x + 14.0, rr.y + 34.0),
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
        let stage = Rect::new(12.0, 64.0, 456.0, 156.0);
        render::panel(stage);
        let s = &cx.save;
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
            v2(150.0, 196.0),
        );

        let f = &cx.fonts;
        render::draw_text(
            &f.bold,
            sel.name,
            16.0,
            v2(262.0, 84.0),
            pal::INK,
            Align::Left,
            None,
        );
        let mut y = 108.0;
        for line in render::wrap_text(&f.regular, sel.blurb, 13.0, 196.0)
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
        if !s.is_unlocked(sel.id) {
            render::icons::padlock(v2(270.0, y + 8.0), 12.0, pal::DANGER);
            let lines = render::wrap_text(&f.bold, lock_text(sel), 11.0, 180.0);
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
}

/// Chibi jumping on a sample pad with trail particles (feet rest on `base`).
pub fn preview(
    cx: &Ctx,
    char_id: &str,
    hat: &str,
    trail: &str,
    skin: &str,
    base: macroquad::math::Vec2,
) {
    let t = cx.time;
    let period = 1.1;
    let ph = (t % period) / period;
    let lift = 4.0 * ph * (1.0 - ph) * 70.0;
    let feet = v2(base.x, base.y - lift);
    let rising = ph < 0.5;
    render::draw_platform(
        PlatformLook::SketchPad,
        skin,
        v2(base.x - 70.0, base.y - 30.0),
        72.0,
        t,
    );
    render::draw_platform(
        PlatformLook::Conveyor { dir: 1.0 },
        skin,
        v2(base.x + 70.0, base.y - 50.0),
        72.0,
        t,
    );
    render::draw_platform(
        PlatformLook::SketchPad,
        skin,
        v2(base.x, base.y + 7.0),
        88.0,
        t,
    );
    for k in 0..12u32 {
        let age = ((t * 2.2 + k as f32 / 12.0).fract()).min(0.99);
        let pos = v2(
            feet.x + ((k * 37) % 13) as f32 - 6.0 + (age * 6.0 + k as f32).sin() * 4.0,
            feet.y - 14.0 + age * 46.0,
        );
        render::draw_trail_particle(trail, pos, age, k * 11 + 3);
    }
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
