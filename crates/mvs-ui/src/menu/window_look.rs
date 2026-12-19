//! (the fork's own) The look of the fork's windows in the live game's style (the leaderboard's, the relay list's): a
//! navy title band with the close cross, a yellow line, a heading over a list of rows, the list (the page's own scroll
//! box, moved in), a line in place of the list when there is nothing to show, an optional note under it, and the
//! corner's Esc hint, over a blurred and darkened page. Built over the tree the Replays page uses (WBP_CustomGame),
//! whose own parts are hidden.
//!
//! Measures are in the page's 2560 x 1440 units (the live game's window at 1920 x 1080, times 4/3); colours are sRGB
//! as the live game draws them.

use super::controller::Cx;
use super::list_look::{add, block, fit, label, plain, set, sized};
use super::screens::stage_select::tree::{self as keys, Glyph, col};
use super::view::MenuView;
use super::widgets::controls::{bind, find};
use crate::bundle::Rgba;
use crate::slate::{HAlign, Justify, Margin, VAlign, Vis, WidgetId};

/// The window.
pub const WINDOW_W: f64 = 1200.0;
pub const WINDOW_H: f64 = 1279.0;
/// The window sits this much above the middle (its gap under it, twice the lift).
const WINDOW_LIFT: f64 = 29.0;
/// The title band, the title's gap from its left and the cross's size and gap from the right.
const BAND_H: f64 = 119.0;
pub const TITLE_PAD: f64 = 43.0;
const CLOSE_SIZE: f64 = 37.0;
const CLOSE_PAD: f64 = 39.0;
/// The yellow line under the band.
const LINE_H: f64 = 4.0;
/// The list's heading: its gap under the line and over the rows.
const HEADING_ABOVE: f64 = 46.0;
const HEADING_BELOW: f64 = 12.0;
/// A row's height.
pub const ROW_H: f64 = 131.0;
/// The rows' line: its thickness and where it starts.
const RULE_H: f64 = 2.0;
const RULE_FROM: f64 = 31.0;
/// The window's own row's mark: a yellow bar at the row's left.
const MINE_W: f64 = 15.0;
const MINE_H: f64 = 87.0;
/// The list's room right of the rows (its scroll bar's), and the room right of the rows and the heading in the
/// window (the live game's rows end there).
const LIST_RIGHT: f64 = 23.0;
const ROW_RIGHT: f64 = 44.0;
/// The words' sizes.
const TITLE_FONT: f64 = 29.0;
const HEAD_FONT: f64 = 15.0;
const STATUS_FONT: f64 = 26.0;
const NOTE_FONT: f64 = 20.0;
/// The corner's hint: its gap from the page's corner.
const HINT_PAD: f64 = 20.0;
/// The blur behind the window and the darkening over it.
const BLUR: f64 = 18.0;
const DIM: Rgba = [0.0, 0.0, 0.0, 0.55];

/// The faces: the live game's names and numbers (Norms, wide, bold italic) and its headings (bold, upright).
pub const FACE: &str = "Norms-ExtraBoldItalic";
pub const HEAD_FACE: &str = "Norms-ExtraBold";

/// The colours.
const BAND: u32 = 0x262a66;
const BODY: u32 = 0x1b1c32;
const RULE: u32 = 0x252746;
pub const YELLOW: u32 = 0xfec000;
pub const GREY: u32 = 0x9faabd;
pub const WHITE: u32 = 0xffffff;
/// A row under the focus or the mouse.
const ROW_FOCUS: u32 = 0x2a2c52;
/// The cross's icon (the menu bundle's).
const CLOSE_ICON: &str = "ui_icons_x";

/// A column of the heading and the rows: its title, its width and where its words sit in it.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    pub title: &'static str,
    pub width: f64,
    pub align: HAlign,
}

/// What a window shows that its screen picks: the band's title, the cross's handler id (of the screen), the heading's
/// first words (`top`, from `left`) and its columns at the right, whether there is a note under the list, and the
/// corner hint's word.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub title: &'a str,
    pub close_id: u32,
    pub left: f64,
    pub top: &'a str,
    pub columns: &'a [Column],
    pub note: bool,
    pub close_word: &'a str,
}

/// The window's parts its screen fills.
#[derive(Debug, Default)]
pub struct Window {
    /// The list (the page's scroll box), the line in its place, the note under it and the cross's interactor.
    pub list: WidgetId,
    pub status: WidgetId,
    pub note: Option<WidgetId>,
    pub close: WidgetId,
    /// The corner hint's glyphs and the device they are drawn for (None: not yet).
    glyphs: Vec<Glyph>,
    pad: Option<bool>,
}

/// A text in `face` at `size`, in sRGB `color`, upper case.
pub fn words(cx: &mut Cx<'_>, name: &str, face: &str, size: f64, color: u32, text: &str) -> WidgetId {
    let t = label(cx, name, face, size, col(color));
    set(cx, t, |x| {
        x.text = text.to_owned();
        x.upper = true;
        x.v_align = VAlign::Center;
    });
    t
}

/// A box `w` wide holding `t` at its `align` side.
pub fn cell(cx: &mut Cx<'_>, w: f64, t: WidgetId, align: HAlign) -> WidgetId {
    let b = sized(cx, "Cell", w, f64::NAN);
    let justify = match align {
        HAlign::Right => Justify::Right,
        HAlign::Center => Justify::Center,
        _ => Justify::Left,
    };
    set(cx, t, |x| {
        x.h_align = align;
        x.justify = justify;
    });
    add(cx, b, t);
    set(cx, b, |x| x.v_align = VAlign::Center);
    b
}

/// A text that shrinks to its room (a name), filling what the row leaves.
pub fn fill_words(cx: &mut Cx<'_>, t: WidgetId) -> WidgetId {
    let f = fit(cx, t);
    set(cx, f, |x| {
        x.fill = 1.0;
        x.v_align = VAlign::Center;
    });
    f
}

/// The window over the screen's page: the page's own parts hidden (its canvas, moved into the window's page), the
/// blur and the darkening behind, the window with its band, line, heading and list, the note under it, and the
/// corner's hint.
pub fn build(cx: &mut Cx<'_>, f: &Frame<'_>) -> Window {
    let Frame { title, close_id, left, top, columns, note, close_word } = *f;
    let sbox = find(cx, "SizeBox_242");
    let canvas = find(cx, "CanvasPanel_0");
    let scroll = find(cx, "AddPlayerScrollContainer");
    // (behind all, over the whole window: the blur and the darkening)
    let scale = find(cx, "ScaleBox_134");
    if let Some(root) = cx.view.tree().widget(scale).parent {
        let blur = plain(cx, "BackgroundBlur", "WindowBlur");
        let dim = block(cx, "WindowDim", DIM);
        for (k, w) in [blur, dim].into_iter().enumerate() {
            set(cx, w, |x| {
                x.h_align = HAlign::Fill;
                x.v_align = VAlign::Fill;
                x.blur = BLUR;
            });
            cx.view.tree_mut().insert(root, w, Some(k));
        }
    }
    let page = plain(cx, "Overlay", "WindowPage");
    set(cx, page, |x| x.vis = Vis::SelfHitTestInvisible);
    cx.view.tree_mut().insert(page, canvas, None);
    cx.view.tree_mut().insert(sbox, page, None);
    set(cx, canvas, |x| x.vis = Vis::Collapsed);

    // the window
    let window = sized(cx, "Window", WINDOW_W, WINDOW_H);
    set(cx, window, |x| {
        x.h_align = HAlign::Center;
        x.v_align = VAlign::Center;
        x.pad = Margin { b: WINDOW_LIFT, ..Margin::default() };
        x.vis = Vis::SelfHitTestInvisible;
    });
    add(cx, page, window);
    let ov = open_overlay(cx, "WindowOverlay");
    add(cx, window, ov);
    let body = block(cx, "WindowBody", col(BODY));
    add(cx, ov, body);
    let column = plain(cx, "VerticalBox", "WindowColumn");
    set(cx, column, |x| x.vis = Vis::SelfHitTestInvisible);
    add(cx, ov, column);

    // the band: the title and the cross (the boxes over the cross let the mouse through to it)
    let band = sized(cx, "WindowBand", f64::NAN, BAND_H);
    set(cx, band, |x| x.vis = Vis::SelfHitTestInvisible);
    add(cx, column, band);
    let band_ov = open_overlay(cx, "BandOverlay");
    add(cx, band, band_ov);
    let band_fill = block(cx, "BandFill", col(BAND));
    add(cx, band_ov, band_fill);
    let t = words(cx, "WindowTitle", FACE, TITLE_FONT, WHITE, title);
    set(cx, t, |x| x.pad = Margin { l: TITLE_PAD, ..Margin::default() });
    add(cx, band_ov, t);
    let cross = sized(cx, "WindowClose", CLOSE_SIZE, CLOSE_SIZE);
    set(cx, cross, |x| {
        x.h_align = HAlign::Right;
        x.v_align = VAlign::Center;
        x.pad = Margin { r: CLOSE_PAD, ..Margin::default() };
        x.vis = Vis::SelfHitTestInvisible;
    });
    add(cx, band_ov, cross);
    let cross_ov = open_overlay(cx, "CloseOverlay");
    add(cx, cross, cross_ov);
    cx.view.load_texture(CLOSE_ICON);
    let img = plain(cx, "Image", "CloseIcon");
    set(cx, img, |x| {
        x.tex = Some(CLOSE_ICON.to_owned());
        x.brush_w = CLOSE_SIZE;
        x.brush_h = CLOSE_SIZE;
        x.brush_tint = [1.0; 4];
        x.color = col(WHITE);
    });
    add(cx, cross_ov, img);
    let close = keys::interactor(cx, cross_ov, false);
    bind(cx, close, |s| &mut s.on_click, close_id);

    // the line, the heading
    let line = sized(cx, "WindowLine", f64::NAN, LINE_H);
    let line_fill = block(cx, "LineFill", col(YELLOW));
    add(cx, line, line_fill);
    add(cx, column, line);
    let heading = plain(cx, "HorizontalBox", "WindowHeading");
    set(cx, heading, |x| {
        x.pad = Margin { t: HEADING_ABOVE, b: HEADING_BELOW, r: LIST_RIGHT + ROW_RIGHT, ..Margin::default() }
    });
    let top_w = words(cx, "HeadingTop", HEAD_FACE, HEAD_FONT, GREY, top);
    set(cx, top_w, |x| x.letter_spacing = 40.0);
    let top_box = plain(cx, "HorizontalBox", "HeadingTopBox");
    set(cx, top_box, |x| {
        x.pad = Margin { l: left, ..Margin::default() };
        x.fill = 1.0;
        x.v_align = VAlign::Center;
    });
    add(cx, top_box, top_w);
    add(cx, heading, top_box);
    for c in columns {
        let w = words(cx, "HeadingColumn", HEAD_FACE, HEAD_FONT, GREY, c.title);
        let b = cell(cx, c.width, w, c.align);
        add(cx, heading, b);
    }
    add(cx, column, heading);

    // the list (the page's scroll box, its own lists taken out) and the line in its place
    let list_ov = open_overlay(cx, "WindowList");
    set(cx, list_ov, |x| {
        x.fill = 1.0;
        // (a row scrolled up goes under the heading, not over it)
        x.clip = true;
    });
    add(cx, column, list_ov);
    cx.view.tree_mut().insert(list_ov, scroll, None);
    let theirs: Vec<WidgetId> = cx.view.tree().widget(scroll).children.clone();
    for w in theirs {
        cx.view.tree_mut().remove(w);
    }
    set(cx, scroll, |x| {
        x.h_align = HAlign::Fill;
        x.v_align = VAlign::Fill;
        x.pad = Margin { r: LIST_RIGHT, b: LIST_RIGHT, ..Margin::default() };
    });
    let status = words(cx, "WindowStatus", FACE, STATUS_FONT, WHITE, "");
    set(cx, status, |x| {
        x.h_align = HAlign::Center;
        x.v_align = VAlign::Center;
        x.justify = Justify::Center;
        x.upper = false;
        x.auto_wrap = true;
        x.vis = Vis::Collapsed;
        x.pad = Margin { l: TITLE_PAD, r: TITLE_PAD, b: 2.0 * BAND_H, ..Margin::default() };
    });
    add(cx, list_ov, status);
    let note = note.then(|| {
        let n = words(cx, "WindowNote", HEAD_FACE, NOTE_FONT, GREY, "");
        set(cx, n, |x| {
            x.upper = false;
            x.auto_wrap = true;
            x.pad = Margin { l: TITLE_PAD, r: TITLE_PAD, t: HEADING_BELOW, b: HEADING_ABOVE };
        });
        add(cx, column, n);
        n
    });

    // the corner's hint
    let hints = plain(cx, "HorizontalBox", "WindowHints");
    set(cx, hints, |x| {
        x.h_align = HAlign::Right;
        x.v_align = VAlign::Bottom;
        x.pad = Margin { r: HINT_PAD, b: HINT_PAD, ..Margin::default() };
    });
    let mut glyphs = Vec::new();
    keys::hint(cx, hints, &[("Escape", "Gamepad_FaceButton_Right")], close_word, &mut glyphs);
    add(cx, page, hints);
    Window { list: scroll, status, note, close, glyphs, pad: None }
}

/// An Overlay that lets the mouse through to its children.
fn open_overlay(cx: &mut Cx<'_>, name: &str) -> WidgetId {
    let o = plain(cx, "Overlay", name);
    set(cx, o, |x| x.vis = Vis::SelfHitTestInvisible);
    o
}

impl Window {
    /// The line in place of the list ('' the list).
    pub fn status(&self, cx: &mut Cx<'_>, line: &str) {
        set(cx, self.status, |w| {
            w.text = line.to_string();
            w.vis = if line.is_empty() { Vis::Collapsed } else { Vis::HitTestInvisible };
        });
        set(cx, self.list, |x| x.vis = if line.is_empty() { Vis::Visible } else { Vis::Collapsed });
    }

    /// The note under the list ('' none).
    pub fn note(&self, cx: &mut Cx<'_>, text: &str) {
        if let Some(n) = self.note {
            set(cx, n, |w| {
                w.text = text.to_string();
                w.vis = if text.is_empty() { Vis::Collapsed } else { Vis::HitTestInvisible };
            });
        }
    }

    /// The corner hint's glyphs for the device last used: the pad's when it was a pad.
    pub fn glyphs_follow(&mut self, cx: &mut Cx<'_>) {
        let pad = cx.view.manager.last_interaction_type[0] == 0;
        if self.pad == Some(pad) {
            return;
        }
        self.pad = Some(pad);
        for g in &self.glyphs {
            if let Some(icon) = cx.view.input_icon(g.pad_key).map(str::to_string) {
                cx.view.load_texture(&icon);
            }
        }
        let glyphs = self.glyphs.clone();
        keys::show_glyphs(cx, &glyphs, pad);
    }
}

/// A row's frame in the list: its line, the yellow mark when `mine`, and (when `focusable`) a lighter back shown
/// under the focus (`Row::focus`). The caller fills `columns`, a HorizontalBox, and may put an interactor in `over`.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub root: WidgetId,
    pub over: WidgetId,
    pub columns: WidgetId,
    back: Option<WidgetId>,
}

impl Row {
    pub fn new(cx: &mut Cx<'_>, list: WidgetId, mine: bool, focusable: bool, gap_above: f64) -> Row {
        let root = sized(cx, "WindowRow", f64::NAN, ROW_H);
        set(cx, root, |x| {
            x.pad = Margin { t: gap_above, r: ROW_RIGHT, ..Margin::default() };
            x.vis = Vis::SelfHitTestInvisible;
        });
        let over = open_overlay(cx, "RowOverlay");
        add(cx, root, over);
        let back = focusable.then(|| {
            let b = block(cx, "RowFocus", col(ROW_FOCUS));
            set(cx, b, |x| {
                x.vis = Vis::Collapsed;
                x.pad = Margin { l: RULE_FROM, ..Margin::default() };
            });
            add(cx, over, b);
            b
        });
        // (the line under the row, from its left edge's room)
        let rule = sized(cx, "RowRule", f64::NAN, RULE_H);
        set(cx, rule, |x| {
            x.v_align = VAlign::Bottom;
            x.pad = Margin { l: RULE_FROM, ..Margin::default() };
        });
        let rule_fill = block(cx, "RuleFill", col(RULE));
        add(cx, rule, rule_fill);
        add(cx, over, rule);
        if mine {
            let bar = sized(cx, "MineBar", MINE_W, MINE_H);
            set(cx, bar, |x| {
                x.h_align = HAlign::Left;
                x.v_align = VAlign::Center;
            });
            let fill = block(cx, "MineFill", col(YELLOW));
            add(cx, bar, fill);
            add(cx, over, bar);
        }
        let columns = plain(cx, "HorizontalBox", "RowColumns");
        add(cx, over, columns);
        MenuView::add_child(cx, list, root, None);
        Row { root, over, columns, back }
    }

    /// The lighter back shown (the row under the focus) or hidden.
    pub fn focus(&self, cx: &mut Cx<'_>, on: bool) {
        if let Some(b) = self.back {
            set(cx, b, |x| x.vis = if on { Vis::HitTestInvisible } else { Vis::Collapsed });
        }
    }
}
