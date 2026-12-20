//! UI_WelcomeScreen: the title screen, created by the WelcomeScreen level
//! Blueprint. Its own tree is a 2560 x 1440 SizeBox scaled to fit; the port scales the background image up to cover
//! the whole viewport (Deviation), the content stays as the build lays it out. (the fork's own) The background is the
//! MVS Classic splash art (mvs-render `port_pictures::WELCOME`), or the `art` folder's `opening.png` when the program
//! read it (`Session::opening_picture`); the screen shows no words but its button, ENTER THE MULTIVERSE, bright orange
//! at the foot of the screen (the user's design).

use crate::menu::controller::{Controller, Cx, Handler};
use crate::menu::view::MenuView;
use crate::menu::widgets::controls::interactor::FocusedCommon;
use crate::slate::{VAlign, Vis, WidgetId};

const WELCOME_FADE_IN: f64 = 0.75;
const WELCOME_FADE_OUT: f64 = 1.0;
/// ScaleBox_0 (ScaleToFitX) in the Content overlay with slot padding -5: the square image is 2570 units wide.
const WELCOME_BG: f64 = 2570.0;

/// (the fork's own) The button's colour: bright orange (#FF7A00, linear), and the room under it (the layout's units).
const BUTTON_ORANGE: [f64; 4] = [1.0, 0.195, 0.0, 1.0];
const BUTTON_FOOT: f64 = 40.0;
/// (the fork's own) The widgets the screen hides: the announcement's box, the error box, "PRESS ANY BUTTON TO CONTINUE"
/// and the row of the Player First Games logo, the legal line and the WB Games logo.
const NOT_SHOWN: [&str; 4] = ["Overlay_0", "ErrorOverlay", "PressAnyBtn", "HorizontalBox_0"];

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
    /// (the fork's own) The background's width over its height: the splash art's, or the `art` folder's picture's own
    /// when it shows.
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
    /// (the fork's own) The background, `WELCOME_BG` wide and as tall as its shape asks: the `art` folder's picture when
    /// the program read it, else the splash art.
    fn own_picture(&mut self, cx: &mut Cx<'_>) {
        use mvs_render::port_pictures::{OPENING, WELCOME, WELCOME_SIZE};
        let file = cx.view.session.opening_picture.filter(|[w, h]| *w > 0 && *h > 0);
        let (tex, [pw, ph]) = file.map_or((WELCOME, WELCOME_SIZE), |s| (OPENING, s));
        self.aspect = f64::from(pw) / f64::from(ph);
        let bg = cx.view.tree().find_in(cx.w, "BG");
        let x = cx.view.tree_mut().widget_mut(bg);
        x.tex = Some(tex.to_owned());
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
        // (the fork's own) no words but the button's (the press is the button's, see `handle_key`): the boxes and lines
        // collapsed, the button's column filling the safe zone with the button at its foot, orange
        let tree = cx.view.tree_mut();
        for n in NOT_SHOWN {
            let w = tree.find_in(cx.w, n);
            tree.widget_mut(w).vis = Vis::Collapsed;
        }
        let outer = tree.find_in(cx.w, "VerticalBox_2");
        tree.widget_mut(outer).v_align = VAlign::Fill;
        let column = tree.find_in(cx.w, "VerticalBox_0");
        let c = tree.widget_mut(column);
        c.fill = 1.0;
        c.v_align = VAlign::Bottom;
        c.pad.b = BUTTON_FOOT;
        let bg = tree.find_in(cx.w, "buttonBG");
        let b = tree.widget_mut(bg);
        b.color = BUTTON_ORANGE;
        b.brush_color = [1.0; 4];
        b.brush_tint = [1.0; 4];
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
