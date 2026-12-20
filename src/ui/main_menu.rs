//! Main menu (DESIGN §5.2): currency bar, logo, live chibi preview, PLAY + 2x4 grid
//! (STATS and QUIT share the last row).

use macroquad::math::{Rect, Vec2};

use super::nav::grid_nav;
use super::widgets::{self, Style};
use super::{Ctx, Dest, Nav, character_collection, fmt_thousands, owned_of_kind};
use crate::audio::Sfx;
use crate::content::{self, copy};
use crate::economy;
use crate::render::{self, Align, icons, logo, palette as pal, v2};

/// Focus layout: PLAY / 4 rows of 2, the last one STATS + QUIT.
const ROWS: [usize; 5] = [1, 2, 2, 2, 2];
const BACK_AGAIN: &str = "Tap Back again to exit";

/// Where the main-menu chibi stands (feet), matching `bouncing_chibi`'s base.
const CHIBI_BASE: Vec2 = Vec2::new(240.0, 292.0 + CHIBI_DY);
/// How far the logo, the chibi and the buttons sit below their 800-canvas spots.
const LOGO_DY: f32 = render::EXTRA_H / 6.0;
const CHIBI_DY: f32 = render::EXTRA_H / 3.0;
const BUTTONS_DY: f32 = render::EXTRA_H / 2.0;
const CHIBI_SCALE: f32 = 2.0;
/// Speech bubble lifetime and phase lengths (seconds).
const BUBBLE_HOLD: f32 = 4.0;
const BUBBLE_POP: f32 = 0.18;
const BUBBLE_FADE: f32 = 0.5;
/// Bubble text size and padding.
const BUBBLE_TEXT: f32 = 13.0;
const BUBBLE_PAD: f32 = 9.0;
const BUBBLE_LINE_H: f32 = 17.0;
/// Widest the card gets; long lines wrap instead of stretching across the menu.
const BUBBLE_MAX_W: f32 = 172.0;

/// Main-menu oshi speech bubble. Text is wrapped once when the line changes
/// (no per-frame allocation) and the pop/fade envelope is driven by `age`.
struct OshiBubble {
    character: &'static str,
    lines: Vec<String>,
    /// Index into the character's reveal list (for the no-immediate-repeat rule).
    line: usize,
    age: f32,
}

impl OshiBubble {
    /// Total time one line stays on screen.
    fn lifetime() -> f32 {
        BUBBLE_POP + BUBBLE_HOLD + BUBBLE_FADE
    }

    /// 0..1 alpha/scale envelope: pop in, hold, fade out.
    fn envelope(&self) -> f32 {
        if self.age < BUBBLE_POP {
            (self.age / BUBBLE_POP).clamp(0.0, 1.0)
        } else if self.age < BUBBLE_POP + BUBBLE_HOLD {
            1.0
        } else {
            (1.0 - (self.age - BUBBLE_POP - BUBBLE_HOLD) / BUBBLE_FADE).clamp(0.0, 1.0)
        }
    }
}

#[derive(Default)]
pub struct MainMenu {
    focus: usize,
    /// Time until which a second Back quits.
    back_armed_until: f32,
    bubble: Option<OshiBubble>,
    /// The oshi has said hello once this visit (the bubble only re-opens on tap).
    greeted: bool,
}

/// The cosmetic kinds summed into the single total shown inside the WARDROBE
/// menu button.
const WARDROBE_KINDS: [content::ItemKind; 4] = [
    content::ItemKind::Hat,
    content::ItemKind::Trail,
    content::ItemKind::PlatformSkin,
    content::ItemKind::Background,
];

fn rects() -> [Rect; 9] {
    let top = 418.0 + BUTTONS_DY;
    let cell = |col: f32, row: f32| Rect::new(22.0 + col * 224.0, top + row * 66.0, 212.0, 56.0);
    [
        Rect::new(60.0, 340.0 + BUTTONS_DY, 360.0, 58.0),
        cell(0.0, 0.0),
        cell(1.0, 0.0),
        cell(0.0, 1.0),
        cell(1.0, 1.0),
        cell(0.0, 2.0),
        cell(1.0, 2.0),
        cell(0.0, 3.0),
        cell(1.0, 3.0),
    ]
}

/// The collection counts shown inside the CHARACTERS / WARDROBE / JUKEBOX / MILESTONES menu
/// buttons (indices 1, 3, 4, 5), as `(label, cur, total)`. Wardrobe shows one
/// combined total over all cosmetic kinds, not per-category counts.
fn menu_counts(i: usize, s: &crate::save::SaveData) -> Vec<(&'static str, u32, u32)> {
    match i {
        1 => {
            let ((own, total), (lv_max, _)) = character_collection(s);
            vec![("OWNED", own, total), ("LV.MAX", lv_max, total)]
        }
        3 => {
            let (owned, total) = WARDROBE_KINDS.iter().fold((0, 0), |(o, t), kind| {
                let (oo, tt) = owned_of_kind(s, *kind);
                (o + oo, t + tt)
            });
            vec![("OWNED", owned, total)]
        }
        4 => {
            let all = content::tracks::all_bgms();
            let owned = all.iter().filter(|b| s.is_unlocked(b.id)).count() as u32;
            vec![("OWNED", owned, all.len() as u32)]
        }
        5 => {
            let done = s.unlocked_achievements.len() as u32;
            vec![("DONE", done, content::achievements().len() as u32)]
        }
        _ => Vec::new(),
    }
}

fn dest(i: usize) -> Nav {
    match i {
        0 => Nav::To(Dest::NewRun(super::play::RunIntro::Full)),
        1 => Nav::To(Dest::CharSelect),
        2 => Nav::To(Dest::Gacha),
        3 => Nav::To(Dest::Wardrobe),
        4 => Nav::To(Dest::Jukebox),
        5 => Nav::To(Dest::Achievements),
        6 => Nav::To(Dest::Settings { from_pause: false }),
        7 => Nav::To(Dest::Stats),
        _ => Nav::Quit,
    }
}

impl MainMenu {
    /// QA capture hook: re-arm the greeting so the very next frame opens a fresh
    /// bubble at its pop-in, guaranteeing it is visible in the `main_menu` shot.
    pub fn shot_bubble(&mut self) {
        self.bubble = None;
        self.greeted = false;
    }

    /// Start a fresh reveal line for the equipped oshi, avoiding an immediate
    /// repeat of the line it was showing.
    fn start_bubble(&mut self, cx: &mut Ctx) {
        let id = cx.save.equipped_character.clone();
        let Some(def) = content::character(&id) else {
            self.bubble = None;
            return;
        };
        if def.reveals.is_empty() {
            self.bubble = None;
            return;
        }
        let last = self.bubble.as_ref().map(|b| b.line);
        let line = content::characters::pick_reveal(&def.reveals, last, &mut cx.rng);
        let wrapped = render::wrap_text(
            &cx.fonts.regular,
            def.reveals[line],
            BUBBLE_TEXT,
            BUBBLE_MAX_W - BUBBLE_PAD * 2.0,
        );
        self.bubble = Some(OshiBubble {
            character: def.id,
            lines: wrapped,
            line,
            age: 0.0,
        });
    }

    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
        let keys = cx.input.keys;
        if keys.back && !cx.input.right_click {
            if cx.time < self.back_armed_until {
                return Nav::Quit;
            }
            self.back_armed_until = cx.time + 2.0;
            cx.toasts.push(BACK_AGAIN, pal::MUTED);
        }
        if let Some(d) = keys.dir() {
            let f = grid_nav(&ROWS, self.focus, d);
            if f != self.focus {
                self.focus = f;
                cx.sfx(Sfx::UiMove);
            }
        }
        // The oshi says hello once when the menu opens, then again per tap.
        let chibi_rect = chibi_hit_rect();
        if !self.greeted {
            self.greeted = true;
            self.start_bubble(cx);
        }
        if cx.input.pointer.tapped(chibi_rect) {
            self.start_bubble(cx);
        }
        if let Some(b) = &mut self.bubble {
            b.age += cx.dt;
            if b.age >= OshiBubble::lifetime() {
                self.bubble = None;
            }
        }
        let mut nav = Nav::Stay;
        if keys.confirm() {
            nav = dest(self.focus);
        }
        if let Some(i) = self.draw(cx) {
            self.focus = i;
            nav = dest(i);
        }
        if nav != Nav::Stay {
            cx.sfx(Sfx::UiConfirm);
        }
        nav
    }

    /// Draws the menu; returns a tapped item.
    fn draw(&self, cx: &Ctx) -> Option<usize> {
        widgets::equipped_screen_bg(cx);
        let f = &cx.fonts;
        let bar = Rect::new(0.0, 0.0, render::LOGICAL_W, 36.0);
        render::fill_rect(bar, pal::with_alpha(pal::PAPER, 0.9));
        render::fill_rect(Rect::new(0.0, 36.0, 480.0, 2.0), pal::CARD_SHADOW);
        let s = &cx.save;
        render::money_icon(v2(22.0, 18.0), 16.0);
        let money = format!("MONEY: {}", fmt_thousands(s.money()));
        render::draw_text(
            &f.bold,
            &money,
            16.0,
            v2(34.0, 12.0),
            pal::MONEY,
            Align::Left,
            None,
        );
        logo::draw_logo(&f.bold, v2(240.0, 62.0 + LOGO_DY), 0.78, cx.time);
        render::draw_text(
            &f.regular,
            cx.subtitle,
            13.0,
            v2(240.0, 112.0 + LOGO_DY),
            pal::MUTED,
            Align::Center,
            widgets::ON_BACKDROP,
        );
        widgets::bouncing_chibi(
            &s.equipped_character,
            &s.equipped_hat,
            &s.equipped_platform,
            CHIBI_BASE,
            CHIBI_SCALE,
            cx.time,
        );
        self.draw_bubble(cx);

        let can_pull = s.money() >= economy::SINGLE_PULL_PRICE;
        let labels = copy::MENU_ITEMS;
        let mut hit = None;
        for (i, r) in rects().into_iter().enumerate() {
            let style = match i {
                0 => Style::Primary,
                2 if can_pull => Style::Gold,
                _ => Style::Normal,
            };
            let size = if i == 0 { 22.0 } else { 16.0 };
            // CHARACTERS / WARDROBE / JUKEBOX / MILESTONES carry their collection counts inside
            // the regular-sized button, under the title (no bars).
            let tapped = if matches!(i, 1 | 3 | 4 | 5) {
                widgets::button_with_counts(
                    cx,
                    r,
                    labels[i],
                    style,
                    i == self.focus,
                    &menu_counts(i, s),
                )
            } else {
                widgets::button_ex(cx, r, labels[i], size, style, i == self.focus, false)
            };
            if tapped {
                hit = Some(i);
            }
        }
        if can_pull {
            let r = rects()[2];
            icons::notification_dot(v2(r.x + r.w - 10.0, r.y + 10.0), 12.0, pal::DANGER, cx.time);
        }

        let best = format!("BEST: {}m", fmt_thousands(s.best_height_m));
        render::draw_text(
            &f.bold,
            &best,
            13.0,
            v2(18.0, 744.0 + render::EXTRA_H),
            pal::INK,
            Align::Left,
            widgets::ON_BACKDROP,
        );
        if !cx.touch_device() {
            render::draw_text(
                &f.bold,
                "TAP, OR ARROWS AND ENTER",
                11.0,
                v2(462.0, 746.0 + render::EXTRA_H),
                pal::MUTED,
                Align::Right,
                widgets::ON_BACKDROP,
            );
        }
        hit
    }

    /// Speech bubble right of the oshi: rounded card with the cached wrapped
    /// reveal line. Pops in, holds, fades out.
    fn draw_bubble(&self, cx: &Ctx) {
        let Some(b) = &self.bubble else {
            return;
        };
        if b.character != cx.save.equipped_character {
            return;
        }
        let a = b.envelope();
        if a <= 0.0 {
            return;
        }
        let f = &cx.fonts;
        let text_w = b
            .lines
            .iter()
            .map(|l| render::text_width(&f.regular, l, BUBBLE_TEXT))
            .fold(0.0_f32, f32::max);
        let w = (text_w + BUBBLE_PAD * 2.0).clamp(90.0, BUBBLE_MAX_W);
        let h = b.lines.len() as f32 * BUBBLE_LINE_H + BUBBLE_PAD * 2.0;
        // Beside the chibi, not above it: the logo leaves no room overhead and the
        // jump would carry the head into the card.
        let rest_head_y = CHIBI_BASE.y - 28.0 * CHIBI_SCALE - 4.0;
        let y = (rest_head_y - h / 2.0).clamp(150.0 + LOGO_DY, 336.0 + BUTTONS_DY - h);
        let x = (CHIBI_BASE.x + 26.0 * CHIBI_SCALE).min(render::LOGICAL_W - 12.0 - w);
        let rr = Rect::new(x, y, w, h);
        render::rounded_rect(
            rr,
            12.0,
            pal::with_alpha(pal::CARD, a),
            Some((pal::with_alpha(pal::INK, a), 2.0)),
        );
        let mut ty = rr.y + BUBBLE_PAD - 1.0;
        for line in &b.lines {
            render::draw_text(
                &f.regular,
                line,
                BUBBLE_TEXT,
                v2(rr.x + rr.w / 2.0, ty),
                pal::with_alpha(pal::INK, a),
                Align::Center,
                None,
            );
            ty += BUBBLE_LINE_H;
        }
    }
}

/// Tap target for the main-menu oshi (roughly the bouncing sprite plus platform).
fn chibi_hit_rect() -> Rect {
    Rect::new(
        CHIBI_BASE.x - 30.0 * CHIBI_SCALE,
        CHIBI_BASE.y + 12.0 - 46.0 * CHIBI_SCALE,
        60.0 * CHIBI_SCALE,
        52.0 * CHIBI_SCALE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bubble(age: f32) -> OshiBubble {
        OshiBubble {
            character: "mochi_tan",
            lines: vec!["line".to_string()],
            line: 0,
            age,
        }
    }

    #[test]
    fn bubble_pops_holds_then_fades() {
        assert_eq!(bubble(0.0).envelope(), 0.0);
        assert!((bubble(BUBBLE_POP).envelope() - 1.0).abs() < 1e-6);
        assert_eq!(bubble(BUBBLE_POP + BUBBLE_HOLD * 0.5).envelope(), 1.0);
        let late = bubble(BUBBLE_POP + BUBBLE_HOLD + BUBBLE_FADE * 0.5).envelope();
        assert!((0.0..1.0).contains(&late), "{late}");
        assert_eq!(
            bubble(OshiBubble::lifetime()).envelope(),
            0.0,
            "fully faded at the end"
        );
    }

    #[test]
    fn chibi_hit_rect_stays_on_screen_and_off_the_buttons() {
        let r = chibi_hit_rect();
        assert!(r.x >= 0.0 && r.x + r.w <= render::LOGICAL_W);
        // The tap target stays above PLAY.
        let play = rects()[0];
        assert!(r.y + r.h <= play.y, "hit rect bottom {}", r.y + r.h);
    }

    #[test]
    fn menu_buttons_never_overlap() {
        // The tall CHARACTERS button (with its progress lines inside) must stay
        // clear of every other button.
        let rs = rects();
        for i in 0..rs.len() {
            for j in i + 1..rs.len() {
                let (a, b) = (rs[i], rs[j]);
                let overlap =
                    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
                assert!(!overlap, "buttons {i} and {j} overlap: {a:?} {b:?}");
            }
            assert!(rs[i].x >= 0.0 && rs[i].x + rs[i].w <= render::LOGICAL_W);
            assert!(rs[i].y + rs[i].h <= render::LOGICAL_H);
        }
        // All grid buttons are the regular size again (bars live inside them).
        for (i, r) in rs.iter().enumerate().skip(1) {
            assert_eq!(r.h, 56.0, "button {i} grew");
        }
    }
}
