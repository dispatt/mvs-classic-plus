//! UI_WelcomeScreen: the title screen, created by the WelcomeScreen level
//! Blueprint. Its own tree is a 2560 x 1440 SizeBox scaled to fit; the port scales the background image up to cover
//! the whole viewport (Deviation), the content stays as the build lays it out. (the fork's own) The `art` folder's
//! `opening.png` takes the background's place when the program read it (`Session::opening_picture`), and the
//! announcement's words are the fork's (`custom_text::WELCOME_TITLE`, `WELCOME_BODY`).

use crate::menu::controller::{Controller, Cx, Handler};
use crate::menu::custom_text;
use crate::menu::view::MenuView;
use crate::menu::widgets::controls::interactor::FocusedCommon;
use crate::slate::{Vis, WidgetId};

const WELCOME_FADE_IN: f64 = 0.75;
const WELCOME_FADE_OUT: f64 = 1.0;
/// ScaleBox_0 (ScaleToFitX) in the Content overlay with slot padding -5: the square image is 2570 units wide.
const WELCOME_BG: f64 = 2570.0;

// Deviation: the announcement is the port's own, not the build's ("MultiVersus Will Return Early 2024!" and its three
// paragraphs); (the fork's own) its words are the fork's, in custom_text. The tag, the fonts and the button's text are
// the tree's.

const DELAY_FOCUS: u32 = 1;
const STEP_IN: u32 = 2;
const STEP_OUT: u32 = 3;

/// UI_WelcomeScreen.
#[derive(Debug, Default)]
pub struct WelcomeScreen {
    can_handle_press: bool,
    handled_press: bool,
    /// The Pressed event, read by the screen that holds the widget (a listener).
    pub pressed: bool,
    /// FadeOut ended and the widget removed itself (the start-up flow goes on from here).
    pub removed: bool,
    /// The clock of the running fade.
    t0: f64,
    /// (the fork's own) The background's width over its height: 1 for the build's square picture, the `art` folder's
    /// picture's own when it shows.
    aspect: f64,
}

impl WelcomeScreen {
    pub fn make(_cx: &mut Cx<'_>) -> Box<dyn Controller> {
        Box::new(WelcomeScreen { aspect: 1.0, ..WelcomeScreen::default() })
    }

    fn content(cx: &Cx<'_>) -> WidgetId {
        cx.view.tree().find_in(cx.w, "Content")
    }

    fn set_opacity(cx: &mut Cx<'_>, a: f64) {
        let c = Self::content(cx);
        cx.view.tree_mut().widget_mut(c).opacity = a;
    }

    /// Port: is a point of the canvas (device pixels) on the "ENTER THE MULTIVERSE" button of the widget `w`, by its
    /// last paint?
    pub fn over_button(cx: &mut Cx<'_>, w: WidgetId, x: f64, y: f64) -> bool {
        let Some(armed) = cx.view.controller::<WelcomeScreen>(w).map(|c| c.can_handle_press && !c.handled_press) else {
            return false;
        };
        let b = cx.view.tree().find_in(w, "FakeButton");
        let Some(p) = cx.view.tree().painted(b) else { return false };
        if !armed {
            return false;
        }
        let m = p.transform;
        let det = m[0] * m[3] - m[1] * m[2];
        if det == 0.0 {
            return false;
        }
        let (dx, dy) = (x - m[4], y - m[5]);
        let lx = (m[3] * dx - m[2] * dy) / det;
        let ly = (m[0] * dy - m[1] * dx) / det;
        lx >= 0.0 && ly >= 0.0 && lx < p.size[0] && ly < p.size[1]
    }

    /// OnPreviewKeyDown (any key but the gamepad stick directions) and OnPreviewMouseButtonDown.
    // Deviation: the screen calls it for a press of the button only (a click on it, or the accept key of the focused
    // button), not for any key.
    pub fn handle_key(&mut self, cx: &mut Cx<'_>) {
        if !self.can_handle_press || self.handled_press {
            return;
        }
        self.handled_press = true;
        self.pressed = true;
        self.fade_out(cx);
    }

    fn fade_in(&mut self, cx: &mut Cx<'_>) {
        Self::set_opacity(cx, 0.0);
        self.t0 = cx.now();
        cx.view.delay(0.0, Handler { owner: cx.w, id: STEP_IN });
    }

    fn fade_out(&mut self, cx: &mut Cx<'_>) {
        Self::set_opacity(cx, 1.0);
        self.t0 = cx.now();
        cx.view.delay(0.0, Handler { owner: cx.w, id: STEP_OUT });
    }

    // Deviation: the image's render scale that covers the viewport at any aspect ratio; (the fork's own) of a picture of
    // any shape (`aspect`), shown `WELCOME_BG` wide.
    fn cover(&self, cx: &mut Cx<'_>) {
        let [w, h] = cx.view.viewport_size();
        if w == 0.0 || h == 0.0 {
            return;
        }
        let r = (w / 2560.0).min(h / 1440.0);
        let bg = cx.view.tree().find_in(cx.w, "BG");
        let s = cover_scale([w, h], r, self.aspect);
        cx.view.tree_mut().widget_mut(bg).transform.scale = [s, s];
    }
}

impl WelcomeScreen {
    /// (the fork's own) The `art` folder's picture on the background, `WELCOME_BG` wide and as tall as its shape asks,
    /// when the program read it.
    fn own_picture(&mut self, cx: &mut Cx<'_>) {
        let Some([pw, ph]) = cx.view.session.opening_picture.filter(|[w, h]| *w > 0 && *h > 0) else { return };
        self.aspect = f64::from(pw) / f64::from(ph);
        let bg = cx.view.tree().find_in(cx.w, "BG");
        let x = cx.view.tree_mut().widget_mut(bg);
        x.tex = Some(mvs_render::port_pictures::OPENING.to_owned());
        x.mid = None;
        x.brush_w = WELCOME_BG;
        x.brush_h = WELCOME_BG / self.aspect;
    }
}

/// The background's render scale that covers a viewport of `size` (device pixels) laid out at `r` device pixels a
/// unit: the picture is `WELCOME_BG` units wide and `aspect` times wider than tall; never below 1.
fn cover_scale(size: [f64; 2], r: f64, aspect: f64) -> f64 {
    let shown = WELCOME_BG * r;
    1.0f64.max(size[0] / shown).max(size[1] * aspect / shown)
}

impl Controller for WelcomeScreen {
    fn on_initialized(&mut self, cx: &mut Cx<'_>) {
        cx.view.delay(0.5, Handler { owner: cx.w, id: DELAY_FOCUS });
    }

    fn pre_construct(&mut self, cx: &mut Cx<'_>) {
        Self::set_opacity(cx, 0.0);
    }

    fn construct(&mut self, cx: &mut Cx<'_>) {
        Self::set_opacity(cx, 0.0);
        // Deviation: the background is not cut at its ScaleBox.
        let sb = cx.view.tree().find_in(cx.w, "ScaleBox_0");
        cx.view.tree_mut().widget_mut(sb).clip = false;
        self.own_picture(cx);
        self.cover(cx);
        // Deviation: the port's announcement; no "PRESS ANY BUTTON TO CONTINUE" (the press is the button's, see
        // `handle_key`) and no row of the Player First Games logo, the legal line and the WB Games logo. Hidden, not
        // Collapsed: they keep their place, so the box and the button stay where the build has them.
        let tree = cx.view.tree_mut();
        let (title, body, press, row) = (
            tree.find_in(cx.w, "TextBlock_492"),
            tree.find_in(cx.w, "TextBlock_217"),
            tree.find_in(cx.w, "PressAnyBtn"),
            tree.find_in(cx.w, "HorizontalBox_0"),
        );
        tree.widget_mut(title).text = custom_text::WELCOME_TITLE.to_string();
        tree.widget_mut(body).text = custom_text::WELCOME_BODY.join("\r\n\r\n");
        tree.widget_mut(press).vis = Vis::Hidden;
        tree.widget_mut(row).vis = Vis::Hidden;
    }

    fn tick(&mut self, cx: &mut Cx<'_>, _dt: f64) {
        self.cover(cx);
    }

    fn resume(&mut self, cx: &mut Cx<'_>, id: u32) {
        match id {
            DELAY_FOCUS => {
                let f = cx.view.tree().find_in(cx.w, "buttonFocus");
                cx.visit::<FocusedCommon, _>(f, |c, cx| c.focus(cx));
                // PressAnyBtn: every platform with a text has the tree's own text
                self.fade_in(cx);
            }
            STEP_IN => {
                let a = ((cx.now() - self.t0) / WELCOME_FADE_IN).clamp(0.0, 1.0);
                Self::set_opacity(cx, a);
                if a < 1.0 {
                    cx.view.delay(0.0, Handler { owner: cx.w, id: STEP_IN });
                } else {
                    self.can_handle_press = true;
                }
            }
            STEP_OUT => {
                let a = ((cx.now() - self.t0) / WELCOME_FADE_OUT).clamp(0.0, 1.0);
                Self::set_opacity(cx, 1.0 - a);
                if a < 1.0 {
                    cx.view.delay(0.0, Handler { owner: cx.w, id: STEP_OUT });
                } else {
                    let w = cx.w;
                    MenuView::remove_from_viewport(cx, w);
                    self.removed = true;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_background_covers_any_window() {
        // the build's square picture: as before, the longer side over its width
        let r = 1920.0 / 2560.0;
        assert_eq!(cover_scale([1920.0, 1080.0], r, 1.0), 1.0);
        assert!((cover_scale([4000.0, 1080.0], r, 1.0) - 4000.0 / (WELCOME_BG * r)).abs() < 1e-9);
        // a 16:9 picture on a 4:3 window is scaled to its height
        let s = cover_scale([1440.0, 1080.0], 1440.0 / 2560.0, 16.0 / 9.0);
        assert!(s * WELCOME_BG * 1440.0 / 2560.0 * 9.0 / 16.0 >= 1080.0 - 1e-6);
    }
}
