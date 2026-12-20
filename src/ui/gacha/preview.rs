//! Item preview overlay for the gacha banners: tapping any card opens a modal with a
//! large per-kind preview, the name, the blurb and the item's origin accent. On the
//! oshi banner it carries the MARK AS PITY TARGET / REMOVE PITY TARGET toggle.

use macroquad::math::{Rect, Vec2};

use super::super::wardrobe;
use super::super::widgets::{self, Style};
use super::super::{Ctx, origin_color};
use crate::audio::{Sfx, spectrum};
use crate::content::{self, ItemDef, ItemKind};
use crate::render::{self, Align, PlatformLook, Pose, icons, palette as pal, v2};

/// The preview card stays centered on the taller canvas.
const DY: f32 = render::EXTRA_H / 2.0;
const PANEL: Rect = Rect {
    x: 28.0,
    y: 104.0 + DY,
    w: 424.0,
    h: 592.0,
};
const ART: Rect = Rect {
    x: 48.0,
    y: 124.0 + DY,
    w: 384.0,
    h: 228.0,
};
const TOGGLE: Rect = Rect {
    x: 110.0,
    y: 556.0 + DY,
    w: 260.0,
    h: 48.0,
};
const NAME_Y: f32 = 368.0 + DY;
const BLURB_Y: f32 = 404.0 + DY;
const HINT_Y: f32 = 626.0 + DY;
const CLOSE_HINT: &str = "TAP OUTSIDE, BACK OR ESC TO CLOSE";
const CLOSE_HINT_TOUCH: &str = "TAP OUTSIDE OR BACK TO CLOSE";
/// Copy-count arrows inside the art, shown only for an oshi with a signature item.
const LEFT_ARROW: Rect = Rect {
    x: 54.0,
    y: 210.0 + DY,
    w: 40.0,
    h: 56.0,
};
const RIGHT_ARROW: Rect = Rect {
    x: 386.0,
    y: 210.0 + DY,
    w: 40.0,
    h: 56.0,
};
/// Copy-count subtitle, between the name and the blurb (which shifts down by
/// `VERSION_SHIFT` while it is shown).
const VERSION_Y: f32 = 389.0 + DY;
const VERSION_SHIFT: f32 = 18.0;

/// Restore request left by `close`: `None` = the preview played no BGM, `Some(None)` =
/// stop the preview track, `Some(Some(id))` = resume that track.
type BgmRestore = Option<Option<String>>;

/// What `open` asks the caller to start playing, if the item is a track.
pub type BgmStart = Option<&'static str>;

#[derive(Default)]
pub struct Preview {
    item: Option<&'static ItemDef>,
    /// Wrapped blurb lines, cached when the overlay opens (no per-frame wrapping).
    lines: Vec<String>,
    bgm_before: Option<Option<String>>,
    /// The item's banner has the pity toggle (oshi banner only).
    pity: bool,
    /// `true` shows the 5-copies version (oshi wearing its signature hat).
    signature: bool,
    eq: [f32; spectrum::BANDS],
}

impl Preview {
    pub fn is_open(&self) -> bool {
        self.item.is_some()
    }

    /// Open for `def`, caching its wrapped blurb lines.
    pub fn open(&mut self, cx: &mut Ctx, def: &'static ItemDef) {
        self.open_on(cx, def, false);
    }

    /// Open for `def`; `pity` adds the pity-target toggle.
    pub fn open_on(&mut self, cx: &mut Ctx, def: &'static ItemDef, pity: bool) {
        let text = blurb_text(def);
        let lines = render::wrap_text(&cx.fonts.regular, text, 13.0, PANEL.w - 48.0);
        let now = cx.audio.current_bgm().map(str::to_owned);
        if let Some(id) = self.begin(def, lines, now.as_deref(), pity) {
            cx.audio.play_bgm(id);
        }
    }

    /// Set up the overlay and return the BGM id to start playing, if any.
    fn begin(
        &mut self,
        def: &'static ItemDef,
        lines: Vec<String>,
        now_playing: Option<&str>,
        pity: bool,
    ) -> BgmStart {
        self.item = Some(def);
        self.lines = lines;
        self.pity = pity;
        self.signature = false;
        self.bgm_before = (def.kind == ItemKind::Bgm).then(|| now_playing.map(str::to_owned));
        if def.kind == ItemKind::Bgm {
            Some(def.id)
        } else {
            None
        }
    }

    /// Whether this preview has the two copy-count versions (a gacha oshi with a
    /// signature item).
    fn has_versions(&self) -> bool {
        self.item.is_some_and(|d| {
            d.kind == ItemKind::Character
                && matches!(d.source, content::Source::Gacha)
                && content::signature_item(d.id).is_some()
        })
    }

    /// Signature hat to draw in the 5-copies view, if that view is showing.
    fn shown_hat(&self) -> Option<&'static str> {
        if !self.signature || !self.has_versions() {
            return None;
        }
        content::signature_item(self.item?.id).map(|h| h.id)
    }

    /// Switch copy-count view; `false` when there is nothing to switch.
    fn set_signature(&mut self, on: bool) -> bool {
        if !self.has_versions() || self.signature == on {
            return false;
        }
        self.signature = on;
        true
    }

    /// QA capture: show the 5-copies version (no-op without a signature item).
    pub fn show_signature(&mut self) {
        if self.has_versions() {
            self.signature = true;
        }
    }

    /// Close and report the BGM to restore.
    fn close(&mut self) -> BgmRestore {
        self.item = None;
        self.lines.clear();
        self.pity = false;
        self.signature = false;
        self.bgm_before.take()
    }

    /// Close and put the previous track back.
    pub fn dismiss(&mut self, cx: &mut Ctx) {
        match self.close() {
            Some(Some(id)) => cx.audio.play_bgm(&id),
            Some(None) => cx.audio.stop_bgm(),
            None => {}
        }
        cx.sfx(Sfx::UiMove);
    }

    /// Draw + handle input; returns true when the overlay should close.
    pub fn frame(&mut self, cx: &mut Ctx) -> bool {
        let Some(def) = self.item else {
            return false;
        };
        let accent = origin_color(def);
        render::panel_colored(PANEL, pal::CARD, accent);
        render::rounded_rect(
            PANEL,
            10.0,
            pal::with_alpha(pal::WHITE, 0.0),
            Some((accent, 3.0)),
        );
        self.draw_art(cx, def, accent);

        let f = &cx.fonts;
        render::draw_text(
            &f.bold,
            content::item_name(def),
            22.0,
            v2(PANEL.x + PANEL.w / 2.0, NAME_Y),
            pal::INK,
            Align::Center,
            None,
        );
        let versions = self.has_versions();
        if versions {
            self.draw_versions(cx);
        }
        let mut y = BLURB_Y + if versions { VERSION_SHIFT } else { 0.0 };
        for line in &self.lines {
            render::draw_text(
                &f.regular,
                line,
                13.0,
                v2(PANEL.x + 24.0, y),
                pal::MUTED,
                Align::Left,
                None,
            );
            y += 17.0;
        }
        let hint = cx.hint(CLOSE_HINT, CLOSE_HINT_TOUCH);
        super::super::caption(f, hint, PANEL.x + PANEL.w / 2.0, HINT_Y);

        let mut close = cx.input.keys.back;
        if self.has_versions() {
            let keys = cx.input.keys;
            let switched = if keys.left {
                self.set_signature(false)
            } else if keys.right {
                self.set_signature(true)
            } else {
                self.versions_tapped(cx)
            };
            if switched {
                cx.sfx(Sfx::UiMove);
                cx.input.pointer.consume();
            }
        }
        if self.pity {
            close |= self.draw_toggle(cx, def);
        }
        let p = cx.input.pointer;
        if p.tapped_anywhere() && !PANEL.contains(p.pos) {
            close = true;
        }
        close
    }

    fn draw_art(&mut self, cx: &Ctx, def: &ItemDef, accent: macroquad::color::Color) {
        match def.kind {
            ItemKind::Character => {
                let mut pose = bounce_pose(v2(ART.x + ART.w / 2.0, ART.y + ART.h - 24.0), cx.time);
                pose.scale = v2(2.6, 2.6);
                render::draw_character(def.id, self.shown_hat().unwrap_or("none"), &pose);
            }
            ItemKind::Hat => wardrobe::preview(
                cx,
                &cx.save.equipped_character,
                def.id,
                &cx.save.equipped_trail,
                &cx.save.equipped_platform,
                &wardrobe::SIDE_PADS,
                v2(ART.x + ART.w / 2.0, ART.y + ART.h - 34.0),
            ),
            ItemKind::Trail => wardrobe::preview(
                cx,
                &cx.save.equipped_character,
                &cx.save.equipped_hat,
                def.id,
                &cx.save.equipped_platform,
                &wardrobe::SIDE_PADS,
                v2(ART.x + ART.w / 2.0, ART.y + ART.h - 34.0),
            ),
            ItemKind::PlatformSkin => {
                let base_y = ART.y + ART.h - 52.0;
                let bob = (cx.time * 2.0).sin() * 2.0;
                let looks = [
                    (PlatformLook::SketchPad, -138.0),
                    (PlatformLook::Conveyor { dir: 1.0 }, -46.0),
                    (PlatformLook::CopiumGlass { shatter: 0.0 }, 46.0),
                    (
                        PlatformLook::GhostPing {
                            bounces_left: 2,
                            vanish: 0.0,
                        },
                        138.0,
                    ),
                ];
                for (look, dx) in looks {
                    render::draw_platform(
                        look,
                        def.id,
                        v2(ART.x + ART.w / 2.0 + dx, base_y + bob),
                        80.0,
                        cx.time,
                    );
                }
            }
            ItemKind::Background => {
                let inner = Rect::new(ART.x + 4.0, ART.y + 4.0, ART.w - 8.0, ART.h - 8.0);
                let (_, height) = wardrobe::band_cycle(cx.time);
                render::draw_background_in(inner, cx.time * 40.0, height, cx.time, def.id);
                render::rounded_rect(
                    ART,
                    6.0,
                    pal::with_alpha(pal::WHITE, 0.0),
                    Some((pal::INK, 2.0)),
                );
            }
            ItemKind::Bgm => {
                spectrum::smooth_levels(&mut self.eq, cx.audio.spectrum().as_ref(), cx.dt);
                render::icons::equalizer(
                    v2(ART.x + ART.w / 2.0, ART.y + ART.h / 2.0),
                    180.0,
                    &self.eq,
                );
            }
        }
        if def.kind != ItemKind::Background {
            render::rounded_rect(
                ART,
                6.0,
                pal::with_alpha(pal::WHITE, 0.0),
                Some((pal::with_alpha(accent, 0.6), 1.5)),
            );
        }
    }

    /// Level arrows and the "LV.1" / "LV.5" subtitle. An arrow is drawn
    /// only when it switches to the other version.
    fn draw_versions(&self, cx: &Ctx) {
        let f = &cx.fonts;
        let label = if self.signature { "LV.5" } else { "LV.1" };
        if self.signature {
            widgets::icon_button(
                cx,
                LEFT_ARROW,
                Some(&|c, s, col| icons::chevron_left(c, s, col)),
                None,
                22.0,
                Style::Normal,
                false,
            );
        } else {
            widgets::icon_button(
                cx,
                RIGHT_ARROW,
                Some(&|c, s, col| icons::chevron_right(c, s, col)),
                None,
                22.0,
                Style::Normal,
                false,
            );
        }
        render::draw_text(
            &f.bold,
            label,
            14.0,
            v2(PANEL.x + PANEL.w / 2.0, VERSION_Y),
            pal::ORIGIN_SIGNATURE,
            Align::Center,
            None,
        );
    }

    /// Arrow tap handling; returns true when the view switched.
    fn versions_tapped(&mut self, cx: &Ctx) -> bool {
        let p = cx.input.pointer;
        if self.signature && p.tapped(LEFT_ARROW) {
            return self.set_signature(false);
        }
        if !self.signature && p.tapped(RIGHT_ARROW) {
            return self.set_signature(true);
        }
        false
    }

    /// Pity toggle on the oshi banner; returns true when it was tapped and acted on.
    fn draw_toggle(&self, cx: &mut Ctx, def: &ItemDef) -> bool {
        let is_target = cx.save.target_oshi == def.id;
        let (label, style) = if is_target {
            ("REMOVE PITY TARGET", Style::Normal)
        } else {
            ("MARK AS PITY TARGET", Style::Gold)
        };
        if widgets::button(cx, TOGGLE, label, style, false) {
            if is_target {
                cx.save.target_oshi.clear();
            } else {
                cx.save.target_oshi = def.id.to_string();
            }
            cx.sfx(Sfx::UiConfirm);
            cx.persist();
            return true;
        }
        false
    }
}

/// Previewed name, then the blurb; registry tracks fall back to their mood line.
fn blurb_text(def: &ItemDef) -> &'static str {
    let text = content::blurb(def.id);
    if !text.is_empty() {
        return text;
    }
    content::bgm(def.id).map_or("", |b| b.mood)
}

fn bounce_pose(base: Vec2, time: f32) -> Pose {
    let period = 1.1;
    let ph = (time % period) / period;
    let lift = 4.0 * ph * (1.0 - ph) * 60.0;
    let mut pose = Pose::new(v2(base.x, base.y - lift));
    pose.scale = v2(2.0, 2.0);
    pose.time = time;
    pose.rising = ph < 0.5;
    pose
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(id: &str) -> &'static ItemDef {
        content::item(id).unwrap()
    }

    #[test]
    fn opening_a_non_track_previews_without_audio() {
        let mut p = Preview::default();
        assert!(!p.is_open());
        let start = p.begin(def("twin_wan"), vec!["line".into()], Some("x"), false);
        assert_eq!(start, None);
        assert!(p.is_open());
        assert_eq!(p.lines.len(), 1);
        assert_eq!(p.close(), None);
        assert!(!p.is_open());
        assert!(p.lines.is_empty());
    }

    #[test]
    fn closing_a_track_restores_the_previous_bgm() {
        let mut p = Preview::default();
        let start = p.begin(
            def("heartbreak_5050"),
            Vec::new(),
            Some("sketchbook_debut"),
            true,
        );
        assert_eq!(start, Some("heartbreak_5050"));
        assert!(p.pity);
        assert_eq!(
            p.close(),
            Some(Some("sketchbook_debut".to_string())),
            "the prior track resumes"
        );
    }

    #[test]
    fn no_previous_track_means_stop_on_close() {
        let mut p = Preview::default();
        assert_eq!(
            p.begin(def("heartbreak_5050"), Vec::new(), None, false),
            Some("heartbreak_5050")
        );
        assert_eq!(p.close(), Some(None));
    }

    #[test]
    fn opening_another_item_replaces_the_state() {
        let mut p = Preview::default();
        p.begin(def("heartbreak_5050"), Vec::new(), Some("a"), false);
        assert_eq!(
            p.begin(def("twin_wan"), vec!["b".into()], Some("a"), false),
            None
        );
        assert_eq!(p.item.unwrap().id, "twin_wan");
        assert_eq!(p.lines, ["b"]);
        assert!(!p.pity);
    }
}
