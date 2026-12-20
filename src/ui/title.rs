//! Title screen: logo, bouncing chibi, blinking prompt. Tap/any key -> Main Menu;
//! Escape / Android Back quits (DESIGN §5.1, §13.6).

use super::{Ctx, Dest, Nav, widgets};
use crate::content::copy;
use crate::render::{self, Align, EXTRA_H, logo, palette as pal, v2};

#[derive(Default)]
pub struct Title;

impl Title {
    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
        let keys = cx.input.keys;
        let nav = if keys.back && !cx.input.right_click {
            Nav::Quit
        } else if keys.any() || cx.input.pointer.tapped_anywhere() {
            cx.sfx(crate::audio::Sfx::UiConfirm);
            Nav::To(Dest::MainMenu)
        } else {
            Nav::Stay
        };
        self.draw(cx);
        nav
    }

    fn draw(&self, cx: &Ctx) {
        widgets::equipped_screen_bg(cx);
        let f = &cx.fonts;
        let bob = (cx.time * 2.0).sin() * 4.0;
        let (top, mid, low) = (EXTRA_H * 0.25, EXTRA_H * 0.5, EXTRA_H * 0.7);
        logo::draw_logo(&f.bold, v2(240.0, 150.0 + top + bob), 1.0, cx.time);
        render::draw_text(
            &f.regular,
            cx.subtitle,
            16.0,
            v2(240.0, 226.0 + top),
            pal::MUTED,
            Align::Center,
            widgets::ON_BACKDROP,
        );
        let s = &cx.save;
        widgets::bouncing_chibi(
            &s.equipped_character,
            &s.equipped_hat,
            &s.equipped_platform,
            v2(240.0, 470.0 + mid),
            2.4,
            cx.time,
        );
        let a = 0.55 + 0.45 * (cx.time * 3.2).sin().abs();
        let touch = cx.touch_device();
        let prompt = cx.hint(copy::TITLE_PROMPT, copy::TITLE_PROMPT_TOUCH);
        render::draw_text(
            &f.bold,
            prompt,
            16.0,
            v2(240.0, 590.0 + low),
            pal::with_alpha(pal::INK, a),
            Align::Center,
            Some((pal::with_alpha(pal::PAPER, a), 1.5)),
        );
        if !touch {
            render::draw_text(
                &f.bold,
                "TAP ANYWHERE",
                11.0,
                v2(240.0, 618.0 + low),
                pal::MUTED,
                Align::Center,
                widgets::ON_BACKDROP,
            );
        }
    }
}
