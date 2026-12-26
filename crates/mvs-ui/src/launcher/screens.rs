//! The launcher's screens (app/launcher/index.html, styles.css, launcher.ts's drawing): the splash, setup's three
//! steps and the guide over them, Home with PLAY and the more menu, and the settings over Home.

use std::f32::consts::PI;

use super::draw::*;
use super::fonts::Face;
use super::home_art::{self as art, Baked};
use super::paint::{Fill, Rgba, hex, rgba};
use super::sky::{self, Star};
use super::{
    Action, HomeState, Mode, Model, PageState, PhaseState, Screen, TITLE_BAR, Tone, WINDOW_BUTTON, words as w,
};

mod mods_page;
mod patch_notes;

fn tone(t: Tone, plain: Rgba) -> Rgba {
    match t {
        Tone::Plain => plain,
        Tone::Ok => GOOD,
        Tone::Warn => WARN,
        Tone::Bad => BAD,
    }
}

/// The page: its screen, then the overlays over it.
pub(super) fn page(c: &mut Canvas, m: &Model, st: &mut PageState, stars: &[Vec<Star>; 3], out: &mut Vec<Action>) {
    c.blocked = st.guide || st.settings || st.mods || st.note.is_some() || st.ask_rebuild;
    let shut = (!st.guide, !st.settings, st.note.is_none(), !st.mods, !st.ask_rebuild);
    match m.screen {
        Screen::Splash => splash(c, m, &stars[0]),
        Screen::Install | Screen::Beta | Screen::Build => setup(c, m, st, &stars[1], out),
        Screen::Home => home(c, m, st, &stars[2], out),
    }
    // (the title bar over the screens, under the overlays: styles.css .titlebar's z-index 20, .overlay's 25)
    title_bar(c, out);
    if m.screen == Screen::Home {
        home_buttons(c, st, out);
    }
    c.blocked = false;
    // The click that opened an overlay is the opener's: the overlay, drawn this same frame, would take it for a
    // click outside its box and close at once.
    if (shut.0 && st.guide)
        || (shut.1 && st.settings)
        || (shut.2 && st.note.is_some())
        || (shut.3 && st.mods)
        || (shut.4 && st.ask_rebuild)
    {
        c.pointer.click = false;
    }
    if st.guide {
        guide(c, st, out);
    }
    if st.settings && m.screen == Screen::Home {
        settings(c, m, st, out);
    }
    if m.screen == Screen::Home {
        mods_page::window(c, m, st, out);
    } else {
        st.mods = false;
    }
    if m.screen == Screen::Home {
        patch_notes::window(c, m, st);
    }
    if st.ask_rebuild && m.screen == Screen::Home {
        rebuild_ask(c, st, out);
    } else {
        st.ask_rebuild = false;
    }
    if let Some(p) = &m.app_problem {
        banner(c, 52.0, 760.0, 0.0, p, None, hex(0xfdecea, 1.0));
    }
}

/// The title bar: (the fork's own) the design's black bar across the top, 44 high, its icons grey; the window
/// buttons each 50 wide at its right (styles.css .wbtn): Minimize, then Close. The rest of the bar drags the window
/// (the app's drag band: `TITLE_BAR`, `TITLE_BAR_KEEP`).
fn title_bar(c: &mut Canvas, out: &mut Vec<Action>) {
    c.solid([0.0, 0.0, c.size[0], TITLE_BAR], hex(0x000000, 1.0), 0.0);
    let x = c.size[0] - 2.0 * WINDOW_BUTTON;
    for (k, action) in [Action::Minimize, Action::Close].into_iter().enumerate() {
        let r = [x + k as f32 * WINDOW_BUTTON, 0.0, WINDOW_BUTTON, TITLE_BAR];
        c.control(r);
        let hover = c.clickable(r);
        let close = action == Action::Close;
        c.tip(r, if close { w::TIP_CLOSE } else { w::TIP_MINIMIZE });
        if hover {
            c.solid(r, if close { hex(0xe81123, 1.0) } else { rgba(255, 255, 255, 0.1) }, 0.0);
        }
        // (a 12 px icon of 10 units, stroke 1.3; the design keeps the icons 24 down, as the old 48 px bar had them)
        let (cx, cy) = (r[0] + WINDOW_BUTTON * 0.5, 24.0);
        let u = 1.2;
        let lines: &[[f32; 4]] =
            if close { &[[0.0, 0.0, 10.0, 10.0], [10.0, 0.0, 0.0, 10.0]] } else { &[[0.0, 5.0, 10.0, 5.0]] };
        let col = if hover { BAR_ICON_ON } else { BAR_ICON };
        for l in lines {
            let a = [cx + (l[0] - 5.0) * u, cy + (l[1] - 5.0) * u];
            let b = [cx + (l[2] - 5.0) * u, cy + (l[3] - 5.0) * u];
            c.seg(a, b, 1.3 * u, col);
        }
        if hover && c.pointer.click {
            out.push(action);
        }
    }
}

/// A problem line centred at `y` (.app-problem, .problem-banner): its button's click. (the fork's own) `left`: the
/// line starts no further left (Home's: right of the logo).
/// (the fork's own) The game's last crash as a banner: its title and reason, Copy report, Open folder and a close;
/// the button pressed.
fn crash_banner(c: &mut Canvas, y: f32, max: f32, left: f32, n: &super::CrashNotice) -> Option<super::CrashButton> {
    use super::CrashButton;
    let (cw, fw) = (c.btn_width(w::COPY_REPORT, true, Btn::Ghost), c.btn_width(w::OPEN_CRASH_FOLDER, true, Btn::Plain));
    let bw = cw + 8.0 + fw + 12.0 + 30.0 + 8.0;
    let lh = 14.5 * 1.45;
    let tw = c.width(Face::Bold, 14.5, 0.0, w::CRASH_TITLE).max(c.width(Face::Body, 14.5, 0.0, &n.text));
    let tw = tw.min(max - 32.0 - 20.0 - bw);
    let lines = c.lines(Face::Body, 14.5, tw + 1.0, &n.text);
    let h = ((lines.len() + 1) as f32 * lh).max(30.0) + 20.0;
    let wd = 16.0 + 8.0 + 12.0 + tw + bw + 14.0;
    let x = ((c.size[0] - wd) * 0.5).max(left);
    c.shadow([x, y + 6.0, wd, h], SHADE, 0.0, 24.0);
    c.framed([x, y, wd, h], Fill::Solid(PANEL_SOLID), EDGE, [1.0; 4], RADIUS);
    c.solid([x + EDGE, y + EDGE, 4.0, h - 2.0 * EDGE], BAD, 0.0);
    c.shadow([x + 16.0 - 3.0, y + h * 0.5 - 7.0, 14.0, 14.0], BAD, 7.0, 10.0);
    c.dot([x + 20.0, y + h * 0.5], 4.0, BAD);
    let ty = y + (h - (lines.len() + 1) as f32 * lh) * 0.5;
    c.text_cut(Face::Bold, 14.5, x + 36.0, ty, lh, w::CRASH_TITLE, WHITE, tw);
    for (k, l) in lines.iter().enumerate() {
        c.text(Face::Body, 14.5, x + 36.0, ty + (k + 1) as f32 * lh, lh, l, DIM);
    }
    let (bx, by) = (x + 36.0 + tw + 12.0, y + (h - 30.0) * 0.5);
    let mut pressed = None;
    if c.button(bx, by, w::COPY_REPORT, true, Btn::Ghost, false).0 {
        pressed = Some(CrashButton::Copy);
    }
    if c.button(bx + cw + 8.0, by, w::OPEN_CRASH_FOLDER, true, Btn::Plain, false).0 {
        pressed = Some(CrashButton::Folder);
    }
    let close = [bx + cw + 8.0 + fw + 12.0, by, 30.0, 30.0];
    let hover = c.clickable(close);
    c.control(close);
    icon(c, close[0] + 6.0, close[1] + 6.0, 18.0, 2.0, if hover { WHITE } else { DIM }, ICON_X);
    if hover && c.pointer.click {
        pressed = Some(CrashButton::Close);
    }
    pressed
}

fn banner(c: &mut Canvas, y: f32, max: f32, left: f32, text: &str, button: Option<&str>, bg: Rgba) -> bool {
    let bw = button.map_or(0.0, |b| c.btn_width(b, true, Btn::Plain) + 12.0);
    let tw = c.width(Face::Body, 14.5, 0.0, text).min(max - 32.0 - 20.0 - bw);
    let lines = c.lines(Face::Body, 14.5, tw + 1.0, text);
    let lh = 14.5 * 1.45;
    let h = (lines.len() as f32 * lh).max(if button.is_some() { 30.0 } else { 0.0 }) + 20.0;
    let wd = 16.0 + 8.0 + 12.0 + tw + bw + 14.0;
    let x = ((c.size[0] - wd) * 0.5).max(left);
    let _ = bg;
    c.shadow([x, y + 6.0, wd, h], SHADE, 0.0, 24.0);
    c.framed([x, y, wd, h], Fill::Solid(PANEL_SOLID), EDGE, [1.0; 4], RADIUS);
    c.solid([x + EDGE, y + EDGE, 4.0, h - 2.0 * EDGE], BAD, 0.0);
    c.shadow([x + 16.0 - 3.0, y + h * 0.5 - 7.0, 14.0, 14.0], BAD, 7.0, 10.0);
    c.dot([x + 20.0, y + h * 0.5], 4.0, BAD);
    let ty = y + (h - lines.len() as f32 * lh) * 0.5;
    for (k, l) in lines.iter().enumerate() {
        c.text(Face::Body, 14.5, x + 36.0, ty + k as f32 * lh, lh, l, WHITE);
    }
    button.is_some_and(|b| c.button(x + 36.0 + tw + 12.0, y + (h - 30.0) * 0.5, b, true, Btn::Plain, false).0)
}

/// Page pixels a wheel notch scrolls.
// Unverified: Chromium's step on Windows at the default three lines a notch (100 px), not read from the page.
const WHEEL_PX: f32 = 100.0;

/// A panel (.panel). (the fork's own) The design's light face in its white edge, square.
// Deviation: no backdrop-filter blur under the panels, the dialogs and the log tab: the page behind shows sharp.
fn panel(c: &mut Canvas, r: [f32; 4], bg: Rgba, border: Rgba) {
    let _ = border;
    c.framed(r, Fill::Solid(bg), EDGE, [1.0; 4], RADIUS);
}

fn splash(c: &mut Canvas, m: &Model, stars: &[Star]) {
    sky::simple(c, stars);
    let wm_line = c.fonts.normal(Face::Wordmark, 128.0 * c.s) / c.s;
    let h = wm_line + 56.0 + 4.0 + 12.0 + 18.0;
    let y = (c.size[1] - h) * 0.5;
    let ww = match sky::logo_size(c, 128.0) {
        Some([lw, _]) => lw,
        None => c.width(Face::Wordmark, 128.0, -2.56, "MVS") + 10.0,
    };
    sky::wordmark(c, (c.size[0] - ww) * 0.5, y, 128.0);
    let bx = (c.size[0] - 220.0) * 0.5;
    let by = y + wm_line + 56.0;
    // (the fork's own) white on the design's background
    let r = [bx, by, 220.0, 4.0];
    c.solid(r, rgba(255, 255, 255, 0.3), 0.0);
    let q = (c.t / 1.6).fract() as f32;
    let q = q * q * (3.0 - 2.0 * q);
    let iw = 0.35 * r[2];
    let pc = c.p.clip;
    c.clip(Some(r));
    c.solid([r[0] + (-1.0 + 3.9 * q) * iw, r[1], iw, r[3]], [1.0; 4], 0.0);
    c.p.clip = pc;
    let text = if m.checking { w::CHECKING_UPDATES } else { w::STARTING };
    let tw = c.width(Face::Norms, 15.0, 0.0, text);
    c.text(Face::Norms, 15.0, (c.size[0] - tw) * 0.5, by + 4.0 + 12.0, 18.0, text, [1.0; 4]);
}

/// The amber bar's fill (.bar > i: its gradient flowing).
/// `moving`: the gradient sweeps along (a bar that shows work going on), else it stands still.
fn bar_fill(c: &mut Canvas, r: [f32; 4], stops: &[(f32, Rgba)], radius: f32, moving: bool) {
    let grad = c.p.gradient(stops);
    let shift = if moving { (c.t / 2.4).fract() as f32 * 2.0 } else { 0.0 };
    let fill = Fill::Linear { grad, from: [r[0], 0.0], to: [r[0] + 2.0 * r[2].max(1.0), 0.0], repeat: true, shift };
    c.rect(r, fill, radius);
}

/// A bar of `frac` (.bar): its track and its fill, swept along when `moving`.
fn bar(c: &mut Canvas, r: [f32; 4], frac: f32, stops: &[(f32, Rgba)], moving: bool) {
    c.solid(r, rgba(68, 68, 68, 0.12), r[3]);
    if frac > 0.0 {
        let fr = [r[0], r[1], r[2] * frac.min(1.0), r[3]];
        let pc = c.p.clip;
        c.clip(Some(r));
        let mut clip = c.p.clip;
        clip = [clip[0].max(pc[0]), clip[1].max(pc[1]), clip[2].min(pc[2]), clip[3].min(pc[3])];
        c.p.clip = clip;
        bar_fill(c, fr, stops, r[3], moving);
        c.p.clip = pc;
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Setup

const CARD_W: f32 = 610.0;

fn setup(c: &mut Canvas, m: &Model, st: &mut PageState, stars: &[Star], out: &mut Vec<Action>) {
    sky::simple(c, stars);
    let step = match m.screen {
        Screen::Install => 1,
        Screen::Beta => 2,
        _ => 3,
    };
    brand(c, step);
    let card = [c.size[0] - 48.0 - CARD_W, 70.0, CARD_W, c.size[1] - 110.0];
    panel(c, card, PANEL, LINE);
    let inner = [card[0] + 34.0, card[1] + 30.0, CARD_W - 68.0, card[3] - 60.0];
    match m.screen {
        Screen::Install => install(c, m, st, inner, out),
        Screen::Beta => beta(c, m, st, inner, out),
        _ => build(c, m, st, inner, out),
    }
}

/// The brand column: the wordmark, the line, the steps, the foot. (the fork's own) White on the design's background.
fn brand(c: &mut Canvas, step: u32) {
    let (white, soft, faint) = ([1.0; 4], rgba(255, 255, 255, 0.9), rgba(255, 255, 255, 0.78));
    let (x, top, bottom) = (64.0, 70.0, c.size[1] - 40.0);
    let wm = c.fonts.normal(Face::Wordmark, 112.0 * c.s) / c.s;
    let lead = c.lines(Face::Body, 16.5, 320.0, w::TAGLINE);
    let lh = 16.5 * 1.45;
    let li = 3.0 + 15.5 * 1.45 + 1.0 + 14.0 * 1.45;
    let h = wm + 30.0 + lead.len() as f32 * lh + 44.0 + (li + 20.0) * 2.0 + li;
    let mut y = top + ((bottom - top - 40.0) - h) * 0.5;
    sky::wordmark(c, x - 4.0, y, 104.0);
    y += wm + 30.0;
    for l in &lead {
        c.text(Face::Norms, 16.5, x, y, lh, l, white);
        y += lh;
    }
    y += 44.0;
    for (k, (title, small)) in w::STEPS.iter().enumerate() {
        let n = k as u32 + 1;
        let (done, cur) = (n < step, n == step);
        let centre = [x + 14.0, y + 14.0];
        if k < 2 {
            let col = if done { rgba(55, 55, 55, 0.7) } else { rgba(255, 255, 255, 0.35) };
            c.solid([x + 13.0, y + 32.0, 2.0, li + 20.0 - 36.0], col, 1.0);
        }
        if cur {
            c.dot(centre, 14.0, white);
        } else if done {
            c.dot(centre, 14.0, GOOD);
        } else {
            c.ring(centre, 14.0, 2.0, faint, None);
        }
        if done {
            check(c, centre, 1.0, hex(0xffffff, 1.0), 2.5);
        } else {
            let num = n.to_string();
            let nw = c.width(Face::Display, 15.0, 0.0, &num);
            c.text(Face::Display, 15.0, centre[0] - nw * 0.5, y, 28.0, &num, if cur { WHITE } else { faint });
        }
        let tx = x + 28.0 + 14.0;
        c.text(Face::Semi, 15.5, tx, y + 3.0, 15.5 * 1.45, title, if done || cur { white } else { faint });
        c.text(Face::Body, 14.0, tx, y + 3.0 + 15.5 * 1.45 + 1.0, 14.0 * 1.45, small, if cur { soft } else { faint });
        y += li + 20.0;
    }
    let foot = c.lines(Face::Body, 13.5, 320.0, w::FOOT);
    let flh = 13.5 * 1.45;
    let mut fy = bottom - foot.len() as f32 * flh;
    for l in &foot {
        c.text(Face::Body, 13.5, x, fy, flh, l, soft);
        fy += flh;
    }
}

/// A check mark (the steps' and the phases' done: a rotated L) centred at `at`.
fn check(c: &mut Canvas, at: [f32; 2], k: f32, col: Rgba, width: f32) {
    let pts =
        [[at[0] - 4.0 * k, at[1] - 0.5 * k], [at[0] - 1.2 * k, at[1] + 2.3 * k], [at[0] + 4.2 * k, at[1] - 3.0 * k]];
    c.path(&pts, width, col);
}

/// A step's head: the eyebrow, the heading, the lead; the y under it.
fn head(c: &mut Canvas, r: [f32; 4], eyebrow: &str, extra: Option<&str>, title: &str, lead: Option<&str>) -> f32 {
    let mut y = r[1];
    // (the fork's own) monochrome: the eyebrow in sentence case, semibold, untracked
    let ew = c.text(Face::Semi, 13.5, r[0], y, 15.95, eyebrow, CYAN);
    if let Some(x) = extra {
        c.text(Face::Semi, 13.5, r[0] + ew, y, 15.95, x, FAINT);
    }
    y += 15.95 + 6.0;
    let hl = c.fonts.normal(Face::Display, 32.0 * c.s) / c.s;
    c.text_with(Face::Display, 32.0, 0.32, r[0], y, hl, &title.to_uppercase(), Fill::Solid(WHITE), None, 1.0);
    y += hl;
    if let Some(l) = lead {
        y += 8.0;
        y += c.para(Face::Body, 15.0, 21.75, r[0], y, r[2], l, DIM);
    }
    y
}

/// A note (.note: 13px, its tone) wrapped to `wd` at `y`; its height with its 10px margin.
fn note(c: &mut Canvas, x: f32, y: f32, wd: f32, n: &str, t: Tone) -> f32 {
    10.0 + c.para(Face::Body, 14.5, 14.5 * 1.45, x, y + 10.0, wd, n, tone(t, DIM))
}

/// A path box (.path); its height.
fn path_box(c: &mut Canvas, r: [f32; 3], text: &str, pad: [f32; 2]) -> f32 {
    let lh = c.fonts.normal(Face::Mono, 15.0 * c.s) / c.s;
    let h = lh + 2.0 * pad[1] + 2.0;
    c.framed([r[0], r[1], r[2], h], Fill::Solid(rgba(255, 255, 255, 0.3)), 1.0, LINE, RADIUS);
    c.text_cut(
        Face::Mono,
        12.5,
        r[0] + pad[0] + 1.0,
        r[1] + pad[1] + 1.0,
        lh,
        text,
        hex(0x191919, 1.0),
        r[2] - 2.0 * pad[0] - 2.0,
    );
    h
}

/// A line of the Online tab's notes in its tone (the page's .desc.spaced with ok / bad; a warning the launcher's
/// orange); the y after it. Nothing for a note with no text.
fn note_line(c: &mut Canvas, n: &super::Note, x: f32, y: f32, wd: f32) -> f32 {
    if n.text.is_empty() {
        return y;
    }
    let col = match n.tone {
        Tone::Ok => GOOD,
        Tone::Bad => BAD,
        Tone::Warn => WARN,
        _ => DIM,
    };
    let h = c.para(Face::Body, 14.0, 14.0 * 1.45, x, y + 10.0, wd, &n.text, col);
    y + 10.0 + h
}

/// (the port's own) "Trust new key" at `x, y`, orange as "Use default", white under the pointer; the y after it.
fn trust_link(c: &mut Canvas, x: f32, y: f32, out: &mut Vec<Action>) -> f32 {
    let lh = 14.0 * 1.45;
    let tw = c.width(Face::Semi, 14.0, 0.0, w::TRUST_NEW_KEY);
    let r = [x, y, tw, lh];
    let col = if c.hover(r) { WHITE } else { ORANGE };
    c.text(Face::Semi, 14.0, x, y, lh, w::TRUST_NEW_KEY, col);
    if c.clicked(r) {
        out.push(Action::TrustRelay);
    }
    y + lh
}

/// A text box (styles.css .field): its text, or the placeholder, and the caret while it has the
/// focus; whether it was clicked.
#[allow(clippy::too_many_arguments)]
/// `dim`: its text dim (the relay's box while its switch is off).
fn field(
    c: &mut Canvas,
    r: [f32; 4],
    text: &str,
    placeholder: &str,
    focused: bool,
    bad: bool,
    dim: bool,
    editor: &mut super::edit::Editor,
    id: super::Focus,
) -> bool {
    let border = if bad {
        BAD
    } else if focused {
        GOLD
    } else {
        LINE
    };
    c.framed(r, Fill::Solid(rgba(255, 255, 255, 0.3)), 1.0, border, RADIUS);
    field_text(c, r, text, placeholder, focused, dim, editor, id)
}

/// A text box's words and caret in `r`, its frame aside; whether it was clicked. While it has the focus (or is
/// pressed) the editor's caret and selection are drawn, and a press or drag places them (upstream 0.4.0's editing).
#[allow(clippy::too_many_arguments)]
fn field_text(
    c: &mut Canvas,
    r: [f32; 4],
    text: &str,
    placeholder: &str,
    focused: bool,
    dim: bool,
    editor: &mut super::edit::Editor,
    id: super::Focus,
) -> bool {
    let pad = 12.0;
    let lh = 20.0;
    let ty = r[1] + (r[3] - lh) * 0.5;
    // (a control: the keyboard reaches it, and the page's text selection never starts in it)
    c.control(r);
    let hit = c.clickable(r);
    let pressed = hit && (c.pressed || (c.pointer.click && !editor.pressed));
    let focused = focused || pressed;
    if !focused {
        if text.is_empty() {
            c.text_cut(Face::Body, 15.0, r[0] + pad, ty, lh, placeholder, FAINT, r[2] - 2.0 * pad);
        } else {
            c.text_cut(Face::Body, 15.0, r[0] + pad, ty, lh, text, if dim { DIM } else { WHITE }, r[2] - 2.0 * pad);
        }
        return hit && c.pointer.click;
    }
    editor.bind(id, text);
    let old = c.p.clip;
    let left = r[0] + pad;
    let width = r[2] - pad * 2.0;
    let measure = |c: &mut Canvas, i: usize| c.width(Face::Body, 15.0, 0.0, &text[..i]);
    if (pressed || (editor.dragging && c.pointer.down))
        && let Some([px, _]) = c.pointer.at
    {
        let target = px - left + editor.scroll;
        let mut last = 0.0;
        let mut at = text.len();
        for (i, ch) in text.char_indices() {
            let next = last + c.width(Face::Body, 15.0, 0.0, &text[i..i + ch.len_utf8()]);
            if target < (last + next) * 0.5 {
                at = i;
                break;
            }
            last = next;
        }
        if pressed {
            editor.pressed = c.pointer.down;
            editor.dragging = c.pointer.down;
            if !editor.shift {
                editor.anchor = at;
            }
            if editor.last_press.is_some_and(|(t, x)| c.t - t < 0.35 && (px - x).abs() < 4.0) {
                editor.select_all(text);
                editor.dragging = false;
                editor.last_press = None;
            } else {
                editor.caret = at;
                editor.last_press = Some((c.t, px));
            }
        } else {
            editor.caret = at;
        }
    }
    if !c.pointer.down {
        editor.dragging = false;
    }
    let caret = measure(c, editor.caret);
    editor.scroll =
        editor.scroll.min(caret).max(caret - width + 2.0).min((measure(c, text.len()) - width + 2.0).max(0.0));
    let tx = left - editor.scroll;
    c.p.clip[0] = old[0].max(left * c.s);
    c.p.clip[2] = old[2].min((left + width) * c.s);
    if editor.anchor != editor.caret {
        let a = measure(c, editor.anchor);
        let mut sel = ACCENT;
        sel[3] = 0.35;
        c.solid([tx + a.min(caret), ty - 1.0, (caret - a).abs(), lh + 2.0], sel, 0.0);
    }
    if text.is_empty() {
        c.text_cut(Face::Body, 15.0, left, ty, lh, placeholder, FAINT, width);
    } else {
        c.text(Face::Body, 15.0, tx, ty, lh, text, if dim { DIM } else { WHITE });
    }
    if editor.anchor == editor.caret && (c.t * 2.0).floor() % 2.0 == 0.0 {
        c.solid([tx + caret, ty + 1.0, 1.5, lh - 2.0], WHITE, 0.0);
    }
    c.p.clip = old;
    pressed || hit && c.pointer.click
}

/// A switch with its label and words (styles.css .toggle.switch); whether it was clicked; the y after it.
fn switch(c: &mut Canvas, x: f32, y: f32, wd: f32, label: &str, text: &str, on: bool) -> (bool, f32) {
    switch_if(c, x, y, wd, label, text, on, true)
}

/// A switch, greyed out and not clickable unless `enabled` (shown off then).
#[allow(clippy::too_many_arguments)]
fn switch_if(c: &mut Canvas, x: f32, y: f32, wd: f32, label: &str, text: &str, on: bool, enabled: bool) -> (bool, f32) {
    let sw = [x + wd - 44.0, y + 2.0, 44.0, 24.0];
    let on = on && enabled;
    c.text(Face::Bold, 15.0, x, y, 20.0, label, if enabled { WHITE } else { FAINT });
    let h = c.para(Face::Body, 14.0, 14.0 * 1.45, x, y + 22.0, wd - 64.0, text, if enabled { DIM } else { FAINT });
    let hover = enabled && c.hover(sw);
    // (the fork's own) monochrome: (white and orange) on is the orange track with a white knob
    let track = if on {
        ACCENT
    } else if !enabled {
        rgba(0, 0, 0, 0.06)
    } else {
        rgba(0, 0, 0, if hover { 0.2 } else { 0.14 })
    };
    c.solid(sw, track, 12.0);
    let kx = if on { sw[0] + 22.0 } else { sw[0] + 2.0 };
    let mut knob = INK;
    if !enabled {
        knob[3] = 0.6;
    }
    c.solid([kx, sw[1] + 2.0, 20.0, 20.0], knob, 10.0);
    (enabled && c.clicked([x, y, wd, 22.0 + h]), y + 22.0 + h)
}

/// A test line's mark at `at` (10 px round): a check, a cross, a "!" or a dot in its tone on a tinted disc; a dot
/// that pulses while the test runs.
fn mark(c: &mut Canvas, at: [f32; 2], t: Tone, running: bool) {
    let col = tone(t, DIM);
    let mut disc = col;
    disc[3] = 0.16;
    c.dot(at, 10.0, disc);
    let [cx, cy] = at;
    match t {
        Tone::Ok => c.path(&[[cx - 4.0, cy + 0.2], [cx - 1.2, cy + 3.0], [cx + 4.2, cy - 2.8]], 2.0, col),
        Tone::Bad => {
            c.seg([cx - 3.2, cy - 3.2], [cx + 3.2, cy + 3.2], 2.0, col);
            c.seg([cx - 3.2, cy + 3.2], [cx + 3.2, cy - 3.2], 2.0, col);
        }
        Tone::Warn => {
            c.seg([cx, cy - 4.0], [cx, cy + 0.8], 2.0, col);
            c.dot([cx, cy + 3.8], 1.1, col);
        }
        Tone::Plain => {
            let mut d = col;
            if running {
                d[3] *= 0.55 + 0.45 * (c.t * 4.0).sin().abs() as f32;
            }
            c.dot(at, 3.0, d);
        }
    }
}

/// The Online tab (launcher.ts index.html data-pane="online"): where custom games and matchmaking go, the one line of
/// online play, Test connection and its lines with Copy (the port's own), then the relay's switch with its address,
/// Epic's and LAN's switches, each with its sign-in line, and under the Advanced fold LAN's port and the direct links.
/// The pane scrolls in `r` (x, y, width, height) when the fold and the test's lines pass its foot.
fn online_pane(c: &mut Canvas, o: &super::OnlineSettingsView, st: &mut PageState, r: [f32; 4], out: &mut Vec<Action>) {
    let mut scroll = st.online_scroll;
    body(c, r, &mut scroll, |c, top| online_lines(c, o, st, r[0], r[2], top, out) - top);
    st.online_scroll = scroll;
}

/// The Online tab's content from `y`; the y after it.
fn online_lines(
    c: &mut Canvas,
    o: &super::OnlineSettingsView,
    st: &mut PageState,
    x: f32,
    wd: f32,
    y: f32,
    out: &mut Vec<Action>,
) -> f32 {
    let mut y = online_summary(c, o, x, y + 16.0) + 14.0;
    // (the port's own) The status card: the one line of online play behind its glowing dot, Test connection and
    // Copy result at its right, or under it when the line would wrap beside them.
    let pad = 16.0;
    let tw = c.btn_width(w::TEST_CONNECTION, true, Btn::Plain);
    let copy = !o.testing && !o.test.is_empty();
    let cw = if copy { c.btn_width(w::COPY_TEST, true, Btn::Ghost) + 8.0 } else { 0.0 };
    // (no line before the game runs or a test is done: "not tested yet", dim, behind a grey dot)
    let (head, head_col, dc) = if o.line.text.is_empty() {
        (w::LINE_UNTESTED, DIM, FAINT)
    } else {
        (o.line.text.as_str(), WHITE, tone(o.line.tone, DIM))
    };
    let (lh, dpx) = (15.0 * 1.45, 15.0);
    let dlh = dpx * 1.45;
    // (the headline and the buttons share the top row; what it means runs the card's width under them)
    let full_w = wd - 2.0 * pad - 22.0;
    let beside_w = full_w - tw - cw - 16.0;
    let beside = c.width(Face::Semi, 15.0, 0.0, head) <= beside_w;
    let head_w = if beside { beside_w } else { full_w };
    let head_h = c.lines(Face::Semi, 15.0, head_w, head).len().max(1) as f32 * lh;
    let row_h = if beside { head_h.max(30.0) } else { head_h };
    let detail_h = if o.line_detail.is_empty() {
        0.0
    } else {
        6.0 + c.lines(Face::Body, dpx, full_w, &o.line_detail).len() as f32 * dlh
    };
    let ch = row_h + detail_h + 2.0 * pad + if beside { 0.0 } else { 12.0 + 30.0 };
    c.framed([x, y, wd, ch], Fill::Solid(rgba(0, 0, 0, 0.04)), 1.0, LINE, RADIUS);
    let ty = y + pad + (row_h - head_h) * 0.5;
    let dy = ty + lh * 0.5;
    if !o.line.text.is_empty() {
        c.shadow([x + pad - 1.0, dy - 5.0, 10.0, 10.0], dc, 5.0, 12.0);
    }
    c.dot([x + pad + 4.0, dy], 4.0, dc);
    c.para(Face::Semi, 15.0, lh, x + pad + 22.0, ty, head_w, head, head_col);
    if !o.line_detail.is_empty() {
        c.para(Face::Body, dpx, dlh, x + pad + 22.0, y + pad + row_h + 6.0, full_w, &o.line_detail, DIM);
    }
    let (bx, by) = if beside {
        (x + wd - pad - tw - cw, y + pad + (row_h - 30.0) * 0.5)
    } else {
        (x + pad + 22.0 - 2.0, y + pad + row_h + detail_h + 12.0)
    };
    if c.button(bx, by, w::TEST_CONNECTION, true, Btn::Plain, o.testing).0 {
        out.push(Action::TestConnection);
    }
    if copy && c.button(bx + tw + 8.0, by, w::COPY_TEST, true, Btn::Ghost, false).0 {
        st.feedback_at = Some(c.t);
        out.push(Action::CopyTest);
    }
    y += ch;
    // The test's lines: one row each, a mark of its tone at the left; before a test, what it checks, dim.
    let testing = [super::Note::new(w::TESTING, Tone::Plain)];
    let hint = [super::Note::new(w::TEST_HINT, Tone::Plain)];
    let rows = if o.testing { &testing[..] } else { &o.test[..] };
    let rows: Vec<&super::Note> = rows.iter().filter(|n| !n.text.is_empty()).collect();
    let untested = rows.is_empty() && !o.testing;
    let rows: Vec<&super::Note> = if untested { hint.iter().collect() } else { rows };
    if !rows.is_empty() {
        y += 10.0;
        let (rp, px) = (14.0, 15.0);
        let rlh = px * 1.45;
        let tx = x + rp + 30.0;
        let tww = x + wd - rp - tx;
        let hs: Vec<f32> =
            rows.iter().map(|n| c.lines(Face::Body, px, tww, &n.text).len() as f32 * rlh + 22.0).collect();
        c.framed([x, y, wd, hs.iter().sum()], Fill::Solid(rgba(255, 255, 255, 0.22)), 1.0, LINE, RADIUS);
        for (k, (n, h)) in rows.iter().zip(&hs).enumerate() {
            if k > 0 {
                c.hline(x + rp, y, wd - 2.0 * rp, LINE);
            }
            mark(c, [x + rp + 10.0, y + 11.0 + rlh * 0.5], n.tone, o.testing);
            let col = match n.tone {
                _ if untested => DIM,
                Tone::Bad => hex(0xb42318, 1.0),
                _ => hex(0x111111, 1.0),
            };
            c.para(Face::Body, px, rlh, tx, y + 11.0, tww, &n.text, col);
            y += h;
        }
    }
    if o.test_trust && !o.testing {
        y = trust_link(c, x, y + 8.0, out);
    }
    y += 16.0;
    c.hline(x, y, wd, LINE);
    online_switches(c, o, st, x, wd, y + 17.0, out) + 16.0
}

/// (the port's own) The summary at the tab's top: where custom games and matchmaking go, one row each, and the line
/// of a change the running game holds; the y after it.
fn online_summary(c: &mut Canvas, o: &super::OnlineSettingsView, x: f32, y: f32) -> f32 {
    use super::Way;
    let (px, lh) = (15.0, 15.0 * 1.45);
    let rows = [(w::SUMMARY_CUSTOM, o.summary.custom), (w::SUMMARY_QUEUE, o.summary.queue)];
    let lw = rows.iter().map(|(l, _)| c.width(Face::Body, px, 0.0, l)).fold(0.0, f32::max) + 20.0;
    let mut y = y;
    for (label, way) in rows {
        // (the body face sits lower in its line than the semibold one: lifted onto the words' baseline)
        c.text(Face::Body, px, x, y - 1.5, lh, label, DIM);
        let (words, why) = w::way(way);
        let col = if matches!(way, Way::Off | Way::SignedOut | Way::RelayVersion) { WARN } else { WHITE };
        let ww = c.text(Face::Semi, px, x + lw, y, lh, words, col);
        if !why.is_empty() {
            c.text(Face::Body, px, x + lw + ww + 8.0, y - 1.5, lh, why, DIM);
        }
        y += lh + 4.0;
    }
    if o.held {
        c.text(Face::Body, 14.0, x, y + 2.0, 14.0 * 1.45, w::APPLIES_LATER, WARN);
        y += 2.0 + 14.0 * 1.45 + 4.0;
    }
    y - 4.0
}

/// The Online tab's connections: the relay's switch with its address box and the default relay under it, Epic's and
/// LAN's switches, each with its sign-in line, then the Advanced fold (LAN's port, the direct links); the y after it.
fn online_switches(
    c: &mut Canvas,
    o: &super::OnlineSettingsView,
    st: &mut PageState,
    x: f32,
    wd: f32,
    y: f32,
    out: &mut Vec<Action>,
) -> f32 {
    use super::Focus;
    let mut y = y;
    // (the fork's own) a name being typed keeps the address typed over it
    if !matches!(st.focus, Focus::Relay | Focus::RelayName) {
        st.relay_box.clone_from(&o.relay);
    }
    if st.focus != Focus::Port {
        st.port_box.clone_from(&o.lan_port);
    }
    let (hit, ny) = switch(c, x, y, wd, w::RELAY, w::RELAY_DESC, o.relay_on);
    if hit {
        out.push(Action::ToggleRelay);
    }
    y = ny;
    if !o.relay_far.is_empty() {
        y += 4.0 + c.para(Face::Body, 13.5, 13.5 * 1.45, x, y + 4.0, wd, &o.relay_far, FAINT);
    }
    y += 10.0;
    let (mut inside, ny) = relay_box(c, o, st, x, wd, y, out);
    y = ny;
    // (the default relay under the box, and "Use default" at its right while the box holds another address or none)
    if !o.relay_default.is_empty() {
        y += 6.0;
        let lh = 13.5 * 1.45;
        let hint = w::relay_default(&o.relay_default, &o.relay_region);
        c.text_cut(Face::Body, 13.5, x, y, lh, &hint, FAINT, wd - 120.0);
        if st.relay_box.trim() != o.relay_default {
            let uw = c.width(Face::Semi, 13.5, 0.0, w::USE_DEFAULT);
            let ur = [x + wd - uw, y, uw, lh];
            let hover = c.hover(ur);
            c.text(Face::Semi, 13.5, ur[0], y, lh, w::USE_DEFAULT, if hover { WHITE } else { ORANGE });
            if c.clicked(ur) {
                out.push(Action::RelayEnter(o.relay_default.clone()));
            }
        }
        y += lh;
    }
    y = note_line(c, &o.relay_status, x, y, wd);
    if o.relay_trust {
        y = trust_link(c, x, y + 6.0, out);
    }
    y = note_line(c, &o.relay_now, x, y, wd);
    y += 16.0;
    c.hline(x, y, wd, LINE);
    y += 17.0;
    if o.relay_on && !o.servers.is_empty() {
        let (on_box, ny) = servers(c, o, st, x, wd, y, out);
        inside |= on_box;
        y = ny + 16.0;
        c.hline(x, y, wd, LINE);
        y += 17.0;
    }
    // (the fork's own) Steam peer-to-peer's switch in Epic's place, greyed out without the Steam package
    let (hit, ny) = switch_if(c, x, y, wd, w::STEAM_LABEL, w::STEAM_DESC, o.steam, o.steam_installed);
    if hit {
        out.push(Action::ToggleSteam);
    }
    y = note_line(c, &o.steam_now, x, ny, wd);
    y += 16.0;
    c.hline(x, y, wd, LINE);
    y += 17.0;
    let (hit, ny) = switch(c, x, y, wd, w::LAN_LABEL, w::LAN_DESC, o.lan.is_some());
    if hit {
        out.push(Action::ToggleLan);
    }
    y = note_line(c, &o.lan_now, x, ny, wd);
    y += 16.0;
    c.hline(x, y, wd, LINE);
    y += 12.0;
    // the fold: its label and a chevron, LAN's port and the direct links under it while open
    let fold = [x, y, wd, 24.0];
    let hover = c.hover(fold);
    c.text(Face::Bold, 15.0, x, y + 2.0, 20.0, w::ADVANCED, if hover { WHITE } else { DIM });
    let (cx, cy) = (x + wd - 10.0, y + 12.0);
    let k = 5.0;
    let path: [[f32; 2]; 3] = if o.advanced {
        [[cx - k, cy - k * 0.5], [cx, cy + k * 0.5], [cx + k, cy - k * 0.5]]
    } else {
        [[cx - k * 0.5, cy - k], [cx + k * 0.5, cy], [cx - k * 0.5, cy + k]]
    };
    c.path(&path, 1.8, if hover { WHITE } else { DIM });
    if c.clicked(fold) {
        out.push(Action::ToggleAdvanced);
    }
    y += 24.0;
    if o.advanced {
        y += 12.0;
        // (LAN's port while LAN is on: a port typed with LAN off would turn it on)
        if o.lan.is_some() {
            c.text(Face::Bold, 15.0, x, y + 9.0, 20.0, w::LAN_PORT, WHITE);
            let lw = c.width(Face::Bold, 15.0, 0.0, w::LAN_PORT);
            let pb = [x + lw + 16.0, y, 90.0, 38.0];
            let port_text = st.port_box.clone();
            let hit =
                field(c, pb, &port_text, "", st.focus == Focus::Port, o.port_bad, false, &mut st.editor, Focus::Port);
            inside |= hit || c.hover(pb);
            if hit {
                st.focus = Focus::Port;
            }
            y += 38.0 + 16.0;
            c.hline(x, y, wd, LINE);
            y += 17.0;
        }
        let (hit, ny) = switch(c, x, y, wd, w::DIRECT_LABEL, w::DIRECT_DESC, o.direct);
        if hit {
            out.push(Action::ToggleDirect);
        }
        y = note_line(c, &o.direct_now, x, ny, wd);
    } else if st.focus == Focus::Port {
        // (a box folded away lets the keyboard go)
        st.focus = Focus::None;
    }
    // a click outside both boxes lets the keyboard go
    if c.pointer.click && !inside {
        st.focus = Focus::None;
    }
    y
}

/// The match servers in the look of the saved relays' box: a line each with the ping, which a click switches, a cross
/// on the player's own, and the box that adds one under them. Whether the pointer is on that box, and the y after.
fn servers(
    c: &mut Canvas,
    o: &super::OnlineSettingsView,
    st: &mut PageState,
    x: f32,
    wd: f32,
    y: f32,
    out: &mut Vec<Action>,
) -> (bool, f32) {
    use super::{Focus, Ping};
    const LINE_H: f32 = 38.0;
    const ROW_H: f32 = 34.0;
    let mut y = y;
    c.text(Face::Bold, 15.0, x, y, 20.0, w::MATCH_SERVERS, WHITE);
    y += 24.0;
    y += c.para(Face::Body, 13.5, 13.5 * 1.45, x, y, wd, w::MATCH_SERVERS_HELP, DIM) + 8.0;
    let h = o.servers.len() as f32 * ROW_H;
    c.framed([x, y, wd, h], Fill::Solid(rgba(255, 255, 255, 0.3)), 1.0, LINE, RADIUS);
    for (k, s) in o.servers.iter().enumerate() {
        let ry = y + k as f32 * ROW_H;
        let row = [x + 1.0, ry, wd - 2.0, ROW_H];
        let cross = [x + wd - 34.0, ry, 33.0, ROW_H];
        let on_cross = s.added && c.hover(cross);
        if k > 0 {
            c.hline(x + 1.0, ry, wd - 2.0, LINE);
        }
        if c.hover(row) && !on_cross {
            c.solid([row[0], ry + 1.0, row[2], ROW_H - 2.0], rgba(0, 0, 0, 0.06), 5.0);
        }
        let dot = [x + 18.0, ry + ROW_H * 0.5];
        c.ring(dot, 5.5, 1.5, if s.on { GOOD } else { FAINT }, None);
        if s.on {
            c.dot(dot, 2.8, GOOD);
        }
        let (word, col) = match s.ping {
            Ping::Checking => (w::CHECKING_PING.to_owned(), DIM),
            Ping::Ms(ms) => (w::ping(ms), GOOD),
            Ping::NoAnswer => (w::PING_NO_ANSWER.to_owned(), WARN),
            Ping::OtherVersion => (w::PING_OTHER_VERSION.to_owned(), WARN),
        };
        let ww = c.width(Face::Medium, 13.0, 0.0, &word);
        c.text(Face::Medium, 13.0, cross[0] - 8.0 - ww, ry, ROW_H, &word, if s.on { col } else { FAINT });
        let nx = x + 34.0;
        let room = cross[0] - 16.0 - ww - nx;
        let name = if s.name.is_empty() { &s.address } else { &s.name };
        c.text_cut(Face::Medium, 14.0, nx, ry, ROW_H, name, if s.on { WHITE } else { DIM }, room);
        if s.added {
            let (cx, cy, d) = (cross[0] + 14.0, ry + ROW_H * 0.5, 4.0);
            let col = if on_cross { WHITE } else { FAINT };
            c.seg([cx - d, cy - d], [cx + d, cy + d], 1.6, col);
            c.seg([cx - d, cy + d], [cx + d, cy - d], 1.6, col);
        }
        if on_cross {
            if c.clicked(cross) {
                out.push(Action::RemoveServer(s.address.clone()));
            }
        } else if c.clicked(row) {
            out.push(Action::ToggleServer(s.address.clone()));
        }
    }
    y += h + 8.0;
    if o.servers_full {
        y += c.para(Face::Body, 13.5, 13.5 * 1.45, x, y, wd, w::SERVERS_FULL, DIM);
        return (false, y);
    }
    // (an address the app took leaves the box)
    if st.servers_added != o.added {
        st.servers_added = o.added;
        st.server_box.clear();
    }
    c.framed([x, y, wd, LINE_H], Fill::Solid(rgba(255, 255, 255, 0.3)), 1.0, LINE, RADIUS);
    let bw = c.width(Face::Semi, 14.0, 0.0, w::ADD_SERVER_SHORT) + 28.0;
    let fb = [x, y, wd - bw, LINE_H];
    let text = st.server_box.clone();
    let focused = st.focus == Focus::Server;
    if field_text(c, fb, &text, w::SERVER_PLACEHOLDER, focused, false, &mut st.editor, Focus::Server) {
        st.focus = Focus::Server;
    }
    let ab = [x + fb[2], y, bw, LINE_H];
    let free = !text.trim().is_empty();
    let col = match (free, c.hover(ab)) {
        (true, true) => WHITE,
        (true, false) => ORANGE,
        (false, _) => FAINT,
    };
    c.text(Face::Semi, 14.0, ab[0] + 14.0, y, LINE_H, w::ADD_SERVER_SHORT, col);
    if free && c.clicked(ab) {
        out.push(Action::AddServer(text));
    }
    let inside = c.hover(fb) || c.hover(ab);
    let y = note_line(c, &o.add_note, x, y + LINE_H, wd);
    (inside, y)
}

/// (the fork's own) The relay's box (the address, the name to save it under, Save) and, close under it, the box of
/// the player's saved relays: a slim line for each, which a click uses and its cross takes off. Whether the pointer
/// is on the address or the name, and the y after them.
fn relay_box(
    c: &mut Canvas,
    o: &super::OnlineSettingsView,
    st: &mut PageState,
    x: f32,
    wd: f32,
    y: f32,
    out: &mut Vec<Action>,
) -> (bool, f32) {
    use super::Focus;
    const LINE_H: f32 = 38.0;
    const ROW_H: f32 = 34.0;
    const GAP: f32 = 8.0;
    let typing = matches!(st.focus, Focus::Relay | Focus::RelayName);
    let border = match (o.relay_bad, typing) {
        (true, _) => BAD,
        (false, true) => GOLD,
        (false, false) => LINE,
    };
    c.framed([x, y, wd, LINE_H], Fill::Solid(rgba(255, 255, 255, 0.3)), 1.0, border, RADIUS);
    // The first line: the address, the name, Save (Saved while the address is in the list and no name is typed).
    let address = st.relay_box.trim().to_owned();
    let saved = st.relay_name_box.is_empty() && o.saved.iter().any(|r| r.address == address);
    let label = if saved { w::RELAY_SAVED } else { w::SAVE_RELAY };
    let sw = c.width(Face::Semi, 14.0, 0.0, label) + 28.0;
    let name_w = 150.0;
    let ab = [x, y, wd - name_w - sw, LINE_H];
    let nb = [x + ab[2], y, name_w, LINE_H];
    let sb = [nb[0] + name_w, y, sw, LINE_H];
    let text = st.relay_box.clone();
    if field_text(
        c,
        ab,
        &text,
        w::RELAY_PLACEHOLDER,
        st.focus == Focus::Relay,
        !o.relay_on,
        &mut st.editor,
        Focus::Relay,
    ) {
        st.focus = Focus::Relay;
    }
    let text = st.relay_name_box.clone();
    if field_text(
        c,
        nb,
        &text,
        w::RELAY_NAME_PLACEHOLDER,
        st.focus == Focus::RelayName,
        false,
        &mut st.editor,
        Focus::RelayName,
    ) {
        st.focus = Focus::RelayName;
    }
    let inside = c.hover(ab) || c.hover(nb);
    for bx in [nb[0], sb[0]] {
        c.solid([bx, y + 9.0, 1.0, LINE_H - 18.0], rgba(0, 0, 0, 0.14), 0.0);
    }
    let free = !saved && !address.is_empty();
    let col = match (free, c.hover(sb)) {
        (true, true) => WHITE,
        (true, false) => ORANGE,
        (false, _) => FAINT,
    };
    c.text(Face::Semi, 14.0, sb[0] + 14.0, y, LINE_H, label, col);
    if free && c.clicked(sb) {
        st.focus = Focus::None;
        st.save_relay(out);
    }
    if o.saved.is_empty() {
        return (inside, y + LINE_H);
    }
    let top = y + LINE_H + GAP;
    let h = o.saved.len() as f32 * ROW_H;
    c.framed([x, top, wd, h], Fill::Solid(rgba(255, 255, 255, 0.3)), 1.0, LINE, RADIUS);
    // The saved ones: a dot (filled: the one in use), the name, the address, the cross.
    for (k, r) in o.saved.iter().enumerate() {
        let ry = top + k as f32 * ROW_H;
        let row = [x + 1.0, ry, wd - 2.0, ROW_H];
        let cross = [x + wd - 34.0, ry, 33.0, ROW_H];
        let on_cross = c.hover(cross);
        let hover = c.hover(row) && !on_cross;
        if k > 0 {
            c.hline(x + 1.0, ry, wd - 2.0, LINE);
        }
        if r.on {
            c.solid([row[0], ry + 1.0, row[2], ROW_H - 2.0], rgba(55, 55, 55, 0.09), 5.0);
        } else if hover {
            c.solid([row[0], ry + 1.0, row[2], ROW_H - 2.0], rgba(0, 0, 0, 0.06), 5.0);
        }
        let dot = [x + 18.0, ry + ROW_H * 0.5];
        c.ring(dot, 5.5, 1.5, if r.on { GOOD } else { FAINT }, None);
        if r.on {
            c.dot(dot, 2.8, GOOD);
        }
        // (the words at the right: In use, or Use under the pointer)
        let (word, col) = if r.on { (w::RELAY_IN_USE, GOOD) } else { (w::USE_RELAY, WHITE) };
        let ww = c.width(Face::Medium, 13.0, 0.0, word);
        if r.on || hover {
            c.text(Face::Medium, 13.0, cross[0] - 8.0 - ww, ry, ROW_H, word, col);
        }
        let nx = x + 34.0;
        let room = cross[0] - 16.0 - c.width(Face::Medium, 13.0, 0.0, w::RELAY_IN_USE) - nx;
        if r.name == r.address {
            c.text_cut(Face::Medium, 14.0, nx, ry, ROW_H, &r.name, WHITE, room);
        } else {
            c.text_cut(Face::Medium, 14.0, nx, ry, ROW_H, &r.name, WHITE, room * 0.5 - 10.0);
            c.text_cut(Face::Body, 13.5, nx + room * 0.5, ry, ROW_H, &r.address, DIM, room * 0.5);
        }
        let (cx, cy, d) = (cross[0] + 14.0, ry + ROW_H * 0.5, 4.0);
        let col = if on_cross { WHITE } else { FAINT };
        c.seg([cx - d, cy - d], [cx + d, cy + d], 1.6, col);
        c.seg([cx - d, cy + d], [cx + d, cy - d], 1.6, col);
        if c.clicked(cross) {
            out.push(Action::RemoveRelay(r.address.clone()));
        } else if !r.on && hover && c.clicked(row) {
            // (a text still being typed is dropped: the box takes this relay's address)
            st.focus = Focus::None;
            st.typed_at[0] = None;
            out.push(Action::UseRelay(r.address.clone()));
        }
    }
    (inside, top + h)
}

/// The step's body between `top` and its actions, scrolled (`slot` the scroll kept): `draw` lays it out from a y and
/// answers its height. Its bar at the right scrolls it too: its thumb dragged, or a press on its track, which moves
/// the thumb under the pointer and holds it.
fn body(c: &mut Canvas, r: [f32; 4], scroll: &mut f32, draw: impl FnOnce(&mut Canvas, f32) -> f32) {
    let pc = c.p.clip;
    c.clip(Some([r[0] - 4.0, r[1], r[2] + 16.0, r[3]]));
    let h = draw(c, r[1] - *scroll);
    c.p.clip = pc;
    let max = (h - r[3]).max(0.0);
    if c.hover([r[0], r[1], r[2] + 12.0, r[3]]) && c.pointer.wheel != 0.0 {
        *scroll -= c.pointer.wheel * WHEEL_PX;
    }
    let th = if max > 0.0 { (r[3] * r[3] / h).max(24.0) } else { r[3] };
    let track = [r[0] + r[2], r[1]];
    let held = c.bar.filter(|b| b.track == track && max > 0.0);
    let py = c.pointer.at.map_or(0.0, |p| p[1]);
    if let Some(b) = held {
        *scroll = b.scroll0 + (py - b.y0) * max / (r[3] - th);
    } else if max > 0.0 && c.pressed && c.hover([r[0] + r[2] + 1.0, r[1], 14.0, r[3]]) {
        let ty = r[1] + (r[3] - th) * (scroll.clamp(0.0, max) / max);
        if py < ty || py >= ty + th {
            // (a press on the track off the thumb: the thumb's middle comes to the pointer)
            *scroll = (py - th * 0.5 - r[1]) * max / (r[3] - th);
        }
        c.bar = Some(Bar { track, y0: py, scroll0: scroll.clamp(0.0, max) });
    }
    *scroll = scroll.clamp(0.0, max);
    if max > 0.0 {
        let ty = r[1] + (r[3] - th) * (*scroll / max);
        let lit = c.bar.is_some_and(|b| b.track == track) || c.hover([r[0] + r[2] + 1.0, ty, 14.0, th]);
        let col = if lit { rgba(59, 59, 59, 0.45) } else { rgba(59, 59, 59, 0.22) };
        c.solid([r[0] + r[2] + 6.0, ty + 3.0, 4.0, th - 6.0], col, 2.0);
    }
}

fn install(c: &mut Canvas, m: &Model, st: &mut PageState, r: [f32; 4], out: &mut Vec<Action>) {
    let s = &m.install;
    let y = head(c, r, &w::step_of(1), None, w::INSTALL_TITLE, Some(w::INSTALL_LEAD));
    let actions = r[1] + r[3] - 38.0;
    let br = [r[0], y + 18.0, r[2], actions - 16.0 - (y + 18.0)];
    body(c, br, &mut st.scroll[0], |c, mut y| {
        let y0 = y;
        c.text(Face::Semi, 13.5, r[0], y, 19.6, w::INSTALL_LABEL, FAINT);
        y += 19.6 + 6.0;
        // (the port's own) the box takes a typed or pasted folder, Enter to use it
        if st.focus != super::Focus::Root {
            st.root_box.clone_from(&s.root);
        }
        let rb = [r[0], y, r[2], 38.0];
        let text = st.root_box.clone();
        if field(
            c,
            rb,
            &text,
            w::ROOT_PLACEHOLDER,
            st.focus == super::Focus::Root,
            false,
            false,
            &mut st.editor,
            super::Focus::Root,
        ) {
            st.focus = super::Focus::Root;
        } else if c.pointer.click && !c.hover(rb) && st.focus == super::Focus::Root {
            st.focus = super::Focus::None;
        }
        y += 38.0;
        y += 10.0;
        let (pick, bw) = c.button(r[0], y, w::CHANGE_LOCATION, true, Btn::Plain, false);
        if pick {
            out.push(Action::PickRoot);
        }
        let mut x = r[0] + bw + 8.0;
        if s.can_default {
            let (d, dw) = c.button(x, y, w::BACK_TO_DEFAULT, true, Btn::Ghost, false);
            if d {
                out.push(Action::DefaultRoot);
            }
            x += dw + 8.0;
        }
        if let Some(n) = &s.space {
            let left = r[0] + r[2] - x - 6.0;
            let lines = c.lines(Face::Body, 14.5, left, &n.text);
            let lh = 14.5 * 1.45;
            let ty = y + (30.0 - lines.len() as f32 * lh) * 0.5;
            for (k, l) in lines.iter().enumerate() {
                c.text(Face::Body, 14.5, x + 6.0, ty + k as f32 * lh, lh, l, tone(n.tone, DIM));
            }
        }
        y += 30.0;
        if let Some(n) = &s.problem {
            y += note(c, r[0], y, r[2], &n.text, n.tone);
        }
        y - y0
    });
    if s.can_cancel && c.button(r[0], actions, w::CANCEL, false, Btn::Ghost, false).0 {
        out.push(Action::CancelSetup);
    }
    let cw = c.btn_width(w::CONTINUE, false, Btn::Primary);
    if c.button(r[0] + r[2] - cw, actions, w::CONTINUE, false, Btn::Primary, !s.can_continue).0 {
        out.push(Action::ToBeta);
    }
}

/// An icon in an 24-unit box at `r` (x, y, side), as the page's SVG paths draw it.
fn icon(c: &mut Canvas, x: f32, y: f32, side: f32, width: f32, col: Rgba, paths: &[&[[f32; 2]]]) {
    let k = side / 24.0;
    for p in paths {
        let pts: Vec<[f32; 2]> = p.iter().map(|q| [x + q[0] * k, y + q[1] * k]).collect();
        if pts.len() == 1 {
            c.dot(pts[0], width * k * 0.5, col);
        } else {
            c.path(&pts, width * k, col);
        }
    }
}

/// An icon's strokes, each a polyline (one point: a dot).
type Icon = &'static [&'static [[f32; 2]]];

const ICON_OK: Icon = &[&[[5.0, 12.0], [10.0, 17.0], [20.0, 7.0]]];
const ICON_NO: Icon = &[&[[12.0, 8.0], [12.0, 13.0]], &[[12.0, 16.0], [12.0, 16.5]]];
const ICON_X: Icon = &[&[[6.0, 6.0], [18.0, 18.0]], &[[18.0, 6.0], [6.0, 18.0]]];
const ICON_FOLDER: Icon = &[&[[3.0, 7.0], [8.0, 7.0], [10.0, 9.0], [21.0, 9.0], [21.0, 19.0], [3.0, 19.0], [3.0, 7.0]]];
const ICON_DOWN: Icon =
    &[&[[12.0, 3.0], [12.0, 15.0]], &[[7.0, 10.0], [12.0, 15.0], [17.0, 10.0]], &[[5.0, 21.0], [19.0, 21.0]]];
/// M7 4l13 8-13 8z
const ICON_PLAY: Icon = &[&[[7.0, 4.0], [20.0, 12.0], [7.0, 20.0], [7.0, 4.0]]];
/// M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5: the arc as a polyline, 30 degrees a point.
const ICON_CHECK: Icon = &[
    &[
        [21.0, 12.0],
        [19.794, 16.5],
        [16.5, 19.794],
        [12.0, 21.0],
        [7.5, 19.794],
        [4.206, 16.5],
        [3.0, 12.0],
        [4.206, 7.5],
        [7.5, 4.206],
        [12.0, 3.0],
        [16.5, 4.206],
        [18.0, 5.3],
        [21.0, 8.0],
    ],
    &[[21.0, 3.0], [21.0, 8.0], [16.0, 8.0]],
];

fn beta(c: &mut Canvas, m: &Model, st: &mut PageState, r: [f32; 4], out: &mut Vec<Action>) {
    let b = &m.beta;
    let y = head(c, r, &w::step_of(2), None, w::BETA_TITLE, Some(w::BETA_LEAD));
    let actions = r[1] + r[3] - 38.0;
    let br = [r[0], y + 18.0, r[2], actions - 16.0 - (y + 18.0)];
    let mut guide = false;
    // (a new problem line under the folder box, at the body's end: scrolled into view once)
    if b.problem.is_some() != st.beta_problem_shown {
        st.beta_problem_shown = b.problem.is_some();
        if st.beta_problem_shown {
            // (far past the end, clamped by `body`; f32::MAX would lose the body's height to rounding)
            st.scroll[1] = 1.0e5;
        }
    }
    body(c, br, &mut st.scroll[1], |c, mut y| {
        let y0 = y;
        if let Some(why) = &b.why {
            y += note(c, r[0], y - 10.0, r[2], &w::beta_again(why), Tone::Warn) - 10.0 + 10.0;
        }
        match &b.sources {
            None => y += note(c, r[0], y - 10.0, r[2], w::LOOKING, Tone::Plain) - 10.0,
            Some(list) => {
                for (k, s) in list.iter().enumerate() {
                    if k > 0 {
                        y += 10.0;
                    }
                    let chosen = b.chosen.as_ref() == Some(&s.paks);
                    let lh = c.fonts.normal(Face::Mono, 15.0 * c.s) / c.s;
                    let h = 12.0 + (15.0 * 1.45 + 6.0 + lh + 12.0).max(38.0) + 12.0;
                    let row = [r[0], y, r[2], h];
                    if s.usable {
                        c.control(row);
                    }
                    let hover = s.usable && c.hover(row);
                    let (bg, border) = if chosen {
                        (rgba(55, 55, 55, 0.08), rgba(55, 55, 55, 0.35))
                    } else if hover {
                        (rgba(0, 0, 0, 0.03), rgba(55, 55, 55, 0.3))
                    } else {
                        (rgba(0, 0, 0, 0.03), LINE)
                    };
                    c.framed(row, Fill::Solid(bg), 1.0, border, RADIUS);
                    let ic = [r[0] + 15.0, y + (h - 38.0) * 0.5, 38.0, 38.0];
                    let (ibg, icol) =
                        if s.usable { (rgba(55, 55, 55, 0.18), GOOD) } else { (rgba(0, 0, 0, 0.06), FAINT) };
                    c.solid(ic, ibg, RADIUS);
                    icon(c, ic[0] + 9.0, ic[1] + 9.0, 20.0, 2.4, icol, if s.usable { ICON_OK } else { ICON_NO });
                    let tx = ic[0] + 38.0 + 14.0;
                    let tw = r[0] + r[2] - 15.0 - tx;
                    let ty = y + (h - (15.0 * 1.45 + 6.0 + lh + 12.0)) * 0.5;
                    c.text_cut(Face::Semi, 15.0, tx, ty, 15.0 * 1.45, &s.note, WHITE, tw);
                    path_box(c, [tx, ty + 15.0 * 1.45 + 6.0, tw], &s.path, [8.0, 5.0]);
                    if hover && c.pointer.click {
                        out.push(Action::Choose(s.paks.clone()));
                    }
                    y += h;
                }
                if list.is_empty() {
                    y += note(c, r[0], y - 10.0, r[2], w::NONE_FOUND, Tone::Plain) - 10.0;
                }
            }
        }
        y += 10.0;
        let (pick, bw) = c.button(r[0], y, w::CHOOSE_FOLDER, true, Btn::Plain, false);
        if pick {
            out.push(Action::PickBeta);
        }
        if c.button(r[0] + bw + 8.0, y, w::AUTO_DETECT, true, Btn::Ghost, false).0 {
            out.push(Action::Detect);
        }
        y += 30.0 + 16.0;
        // (the port's own) a folder typed or pasted, Enter to check it as the picker's
        c.text(Face::Semi, 13.5, r[0], y, 19.6, w::BETA_PATH_LABEL, FAINT);
        y += 19.6 + 6.0;
        let fb = [r[0], y, r[2], 38.0];
        let text = st.beta_box.clone();
        if field(
            c,
            fb,
            &text,
            w::BETA_PATH_PLACEHOLDER,
            st.focus == super::Focus::Beta,
            false,
            false,
            &mut st.editor,
            super::Focus::Beta,
        ) {
            st.focus = super::Focus::Beta;
        } else if c.pointer.click && !c.hover(fb) && st.focus == super::Focus::Beta {
            st.focus = super::Focus::None;
        }
        y += 38.0;
        if let Some(n) = &b.problem {
            y += note(c, r[0], y, r[2], &n.text, n.tone);
        }
        y += 22.0;
        // The help row.
        let sw = c.btn_width(w::SHOW_ME, true, Btn::Plain);
        let tw = r[2] - 32.0 - 20.0 - 28.0 - sw;
        let lines = c.lines(Face::Body, 14.5, tw, w::NO_BETA_TEXT);
        let text_h = 13.5 * 1.4 + 2.0 + lines.len() as f32 * 13.0 * 1.4;
        let h = text_h.max(30.0) + 28.0;
        c.framed([r[0], y, r[2], h], Fill::Solid(rgba(0, 0, 0, 0.025)), 1.0, LINE, RADIUS);
        let ix = [r[0] + 16.0, y + (h - 20.0) * 0.5];
        let mut cyan = CYAN;
        cyan[3] = 0.8;
        c.ring([ix[0] + 10.0, ix[1] + 10.0], 7.5, 1.7, cyan, None);
        icon(c, ix[0], ix[1], 20.0, 2.0, cyan, ICON_NO);
        let tx = ix[0] + 20.0 + 14.0;
        let ty = y + (h - text_h) * 0.5;
        c.text(Face::Semi, 15.0, tx, ty, 13.5 * 1.4, w::NO_BETA, WHITE);
        for (k, l) in lines.iter().enumerate() {
            c.text(Face::Body, 14.5, tx, ty + 13.5 * 1.4 + 2.0 + k as f32 * 18.2, 18.2, l, rgba(20, 20, 20, 0.8));
        }
        guide = c.button(r[0] + r[2] - 16.0 - sw, y + (h - 30.0) * 0.5, w::SHOW_ME, true, Btn::Plain, false).0;
        y += h;
        y - y0
    });
    if guide {
        st.guide = true;
    }
    if c.button(r[0], actions, w::BACK, false, Btn::Ghost, false).0 {
        out.push(Action::BackToInstall);
    }
    let cw = c.btn_width(w::CONTINUE, false, Btn::Primary);
    if c.button(r[0] + r[2] - cw, actions, w::CONTINUE, false, Btn::Primary, b.chosen.is_none()).0 {
        out.push(Action::StartBuild);
    }
}

fn build(c: &mut Canvas, m: &Model, st: &mut PageState, r: [f32; 4], out: &mut Vec<Action>) {
    let b = &m.build;
    let stopped = b.stopped.is_some();
    let title = if stopped { w::BUILD_STOPPED } else { w::BUILDING };
    let mut y = head(c, r, &w::step_of(3), (!stopped).then_some(w::ONLY_ONCE), title, None);
    // The hero: the percent, the facts beside it, the bar, the place.
    y += 26.0;
    let f = b.frac.clamp(0.0, 1.0) as f32;
    let pct = ((f * 100.0).floor() as u32).to_string();
    let pl = 84.0;
    let pw = c.width(Face::Display, 100.0, -1.0, &pct);
    // text-shadow: 0 6px 18px rgba(244, 244, 244, .35)
    c.text_with(
        Face::Display,
        100.0,
        -1.0,
        r[0],
        y + 2.0 + 6.0,
        pl,
        &pct,
        Fill::Solid(rgba(244, 244, 244, 0.25)),
        None,
        1.0,
    );
    c.text_with(Face::Display, 100.0, -1.0, r[0], y + 2.0, pl, &pct, Fill::Solid(hex(0x111111, 1.0)), None, 1.0);
    let sl = c.fonts.normal(Face::Display, 40.0 * c.s) / c.s;
    let base = y + 2.0 + c.fonts.baseline(Face::Display, 100.0 * c.s, pl * c.s) / c.s;
    let small_top = base - c.fonts.baseline(Face::Display, 40.0 * c.s, sl * c.s) / c.s;
    c.text(Face::Display, 40.0, r[0] + pw + 2.0, small_top, sl, "%", FAINT);
    let hero_h = pl + 2.0;
    let fx = r[0] + 184.0_f32.max(pw + 30.0);
    c.solid([fx, y, 1.0, hero_h], LINE, 0.0);
    let tx = fx + 1.0 + 26.0;
    let tw = r[0] + r[2] - tx;
    let facts_h = 17.0 * 1.45 + 19.0 + 8.0 + 19.0;
    let mut fy = y + (hero_h - facts_h) * 0.5;
    c.text_cut(Face::Semi, 17.0, tx, fy, 17.0 * 1.45, &b.now, WHITE, tw);
    fy += 17.0 * 1.45;
    c.text_cut(Face::Body, 14.5, tx, fy, 19.0, &b.count, DIM, tw);
    fy += 19.0 + 8.0;
    let mut mx = tx;
    if !b.left.is_empty() {
        mx += c.text(Face::Body, 14.5, mx, fy, 19.0, &b.left, DIM);
    }
    if !b.written.is_empty() {
        if !b.left.is_empty() {
            mx += 8.0;
            mx += c.text(Face::Body, 14.5, mx, fy, 19.0, "\u{b7}", FAINT) + 8.0;
        }
        c.text(Face::Medium, 14.5, mx, fy, 19.0, &b.written, WHITE);
    }
    y += hero_h + 26.0;
    let blue = [
        (0.0, rgba(59, 59, 59, 0.45)),
        (0.25, rgba(59, 59, 59, 0.7)),
        (0.5, rgba(21, 21, 21, 0.85)),
        (0.75, rgba(59, 59, 59, 0.7)),
        (1.0, rgba(59, 59, 59, 0.45)),
    ];
    bar(c, [r[0], y, r[2], 8.0], f, &blue, true);
    y += 8.0 + 10.0;
    c.text_cut(Face::Body, 13.5, r[0], y, 19.6, &b.place, FAINT, r[2]);
    y += 19.6 + 18.0;
    c.hline(r[0], y, r[2], LINE);
    y += 1.0;
    if let Some(msg) = &b.stopped {
        y += note(c, r[0], y, r[2], msg, Tone::Bad);
    }
    let actions = r[1] + r[3] - 38.0;
    let br = [r[0], y + 12.0, r[2], actions - 14.0 - (y + 12.0)];
    let details = st.details;
    body(c, br, &mut st.scroll[2], |c, y| {
        if details {
            let lh = 13.5 * 1.6;
            let mut ly = y;
            for (time, t, text) in &b.log {
                let col = tone(*t, rgba(28, 28, 28, 0.78));
                let line = format!("{time}  {text}");
                for l in c.lines(Face::Mono, 13.5, r[2], &line) {
                    c.text(Face::Mono, 13.5, r[0], ly, lh, &l, col);
                    ly += lh;
                }
            }
            ly - y
        } else {
            // two columns of four rows, filled down
            let col_w = (r[2] - 28.0) * 0.5;
            let rh = 8.0 + 19.6 + 8.0;
            for (k, p) in b.phases.iter().enumerate() {
                let (cx, row) = (r[0] + (k / 4) as f32 * (col_w + 28.0), (k % 4) as f32);
                let py = y + row * (rh + 1.0);
                if k % 4 != 3 && k + 1 != b.phases.len() {
                    c.hline(cx, py + rh, col_w, LINE);
                }
                let centre = [cx + 9.0, py + rh * 0.5];
                match p.state {
                    PhaseState::Done => {
                        c.dot(centre, 9.0, GOOD);
                        check(c, centre, 0.75, hex(0xffffff, 1.0), 2.0);
                    }
                    PhaseState::Now => {
                        c.ring(centre, 9.0, 2.0, rgba(0, 0, 0, 0.2), None);
                        let a = (c.t / 0.9).fract() as f32 * 2.0 * PI;
                        c.ring(centre, 9.0, 2.0, CYAN, Some([a - 0.75 * PI + PI * 1.5, PI * 0.5]));
                    }
                    PhaseState::Wait => c.ring(centre, 9.0, 2.0, rgba(0, 0, 0, 0.2), None),
                }
                let col = match p.state {
                    PhaseState::Done => DIM,
                    PhaseState::Now => WHITE,
                    PhaseState::Wait => FAINT,
                };
                let nw = if p.n.is_empty() { 0.0 } else { c.width(Face::Body, 14.0, 0.0, &p.n) };
                c.text_cut(Face::Body, 15.0, cx + 32.0, py + 8.0, 19.6, &p.name, col, col_w - 32.0 - nw - 10.0);
                if !p.n.is_empty() {
                    c.text(Face::Body, 14.0, cx + col_w - nw, py + 8.0, 19.6, &p.n, FAINT);
                }
            }
            4.0 * (rh + 1.0)
        }
    });
    let label = if st.details { w::HIDE_DETAILS } else { w::SHOW_DETAILS };
    if c.button(r[0], actions, label, false, Btn::Ghost, false).0 {
        st.details = !st.details;
        st.scroll[2] = if st.details { 1e9 } else { 0.0 };
    }
    let mut x = r[0] + r[2];
    if stopped {
        x -= c.btn_width(w::TRY_AGAIN, false, Btn::Primary);
        if c.button(x, actions, w::TRY_AGAIN, false, Btn::Primary, false).0 {
            out.push(Action::Retry);
        }
        x -= 10.0 + c.btn_width(w::BACK_TO_SETUP, false, Btn::Ghost);
        if c.button(x, actions, w::BACK_TO_SETUP, false, Btn::Ghost, false).0 {
            out.push(Action::BackToSetup);
        }
    } else {
        x -= c.btn_width(w::CANCEL, false, Btn::Plain);
        if c.button(x, actions, w::CANCEL, false, Btn::Plain, false).0 {
            out.push(Action::CancelBuild);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The guide, over setup

/// A centred dialog's box (.dialog: translate(-50%, -48%)) with its scrim.
fn dialog(c: &mut Canvas, wd: f32, h: f32) -> [f32; 4] {
    let full = [0.0, 0.0, c.size[0], c.size[1]];
    c.solid(full, rgba(6, 9, 0, 0.45), 0.0);
    let r = [(c.size[0] - wd) * 0.5, c.size[1] * 0.5 - 0.48 * h, wd, h];
    c.shadow([r[0], r[1] + 12.0, r[2], r[3]], SHADE, 0.0, 40.0);
    panel(c, r, PANEL_SOLID, rgba(0, 0, 0, 0.14));
    r
}

/// The round close button (.iconbtn.close); its click.
fn close_button(c: &mut Canvas, x: f32, y: f32) -> bool {
    let r = [x, y, 38.0, 38.0];
    c.control(r);
    let hover = c.clickable(r);
    c.tip(r, w::TIP_CLOSE);
    c.framed(r, Fill::Solid(if hover { rgba(0, 0, 0, 0.1) } else { rgba(233, 233, 233, 0.5) }), 1.0, LINE, 19.0);
    icon(c, x + 10.0, y + 10.0, 18.0, 2.0, if hover { WHITE } else { DIM }, ICON_X);
    hover && c.pointer.click
}

/// Words with `*bold*` parts, wrapped to `wd`: each line's runs (bold, text).
fn rich_lines(c: &mut Canvas, px: f32, wd: f32, text: &str) -> Vec<Vec<(bool, String)>> {
    let mut words: Vec<(bool, String)> = Vec::new();
    for (k, part) in text.split('*').enumerate() {
        for word in part.split(' ').filter(|w| !w.is_empty()) {
            words.push((k % 2 == 1, word.to_string()));
        }
    }
    let space = c.width(Face::Body, px, 0.0, " ");
    let mut lines = vec![Vec::new()];
    let mut x = 0.0;
    for (bold, word) in words {
        let ww = c.width(if bold { Face::Bold } else { Face::Body }, px, 0.0, &word);
        let line = lines.last_mut().expect("a line");
        if !line.is_empty() && x + space + ww > wd {
            lines.push(vec![(bold, word)]);
            x = ww;
        } else {
            x += if line.is_empty() { ww } else { space + ww };
            line.push((bold, word));
        }
    }
    lines
}

#[allow(clippy::too_many_arguments)]
fn rich(c: &mut Canvas, px: f32, lh: f32, x: f32, y: f32, wd: f32, text: &str, col: Rgba) -> f32 {
    let lines = rich_lines(c, px, wd, text);
    let space = c.width(Face::Body, px, 0.0, " ");
    for (k, line) in lines.iter().enumerate() {
        let mut lx = x;
        for (bold, word) in line {
            lx += c.text(
                if *bold { Face::Bold } else { Face::Body },
                px,
                lx,
                y + k as f32 * lh,
                lh,
                word,
                if *bold { WHITE } else { col },
            ) + space;
        }
    }
    lines.len() as f32 * lh
}

fn guide(c: &mut Canvas, st: &mut PageState, out: &mut Vec<Action>) {
    let (wd, px, lh) = (640.0, 15.0, 15.0 * 1.55);
    let text = rgba(16, 16, 16, 0.86);
    let inner_w = wd - 60.0;
    let li_w = inner_w - 20.0;
    // Measure, then draw: the dialog is as tall as its text.
    let h_title = c.fonts.normal(Face::Display, 26.0 * c.s) / c.s;
    let items_h = |c: &mut Canvas| -> f32 {
        let intro = c.lines(Face::Body, px, inner_w, w::GUIDE_INTRO).len() as f32 * lh + 12.0;
        let l1 = lh + 12.0;
        let l2 = lh + 6.0 + 30.0 + 2.0 + c.lines(Face::Body, px, li_w, w::GUIDE_2_OR).len() as f32 * lh + 12.0;
        let l3 = lh + 6.0 + 30.0 + 12.0 + 12.0;
        let l4 = c.lines(Face::Body, px, li_w, w::GUIDE_4).len() as f32 * lh + 12.0;
        let l5 = rich_lines(c, px, li_w, w::GUIDE_5).len() as f32 * lh + 12.0;
        intro + l1 + l2 + l3 + l4 + l5
    };
    let body_h = items_h(c);
    let h = (26.0 + h_title + 14.0 + body_h + 14.0 + 38.0 + 26.0).min(560.0);
    let r = dialog(c, wd, h);
    let (x, mut y) = (r[0] + 30.0, r[1] + 26.0);
    c.text_with(
        Face::Display,
        26.0,
        0.26,
        x,
        y,
        h_title,
        &w::GUIDE_TITLE.to_uppercase(),
        Fill::Solid(WHITE),
        None,
        1.0,
    );
    if close_button(c, r[0] + wd - 16.0 - 38.0, r[1] + 16.0) {
        st.guide = false;
    }
    y += h_title + 14.0;
    y += c.para(Face::Body, px, lh, x, y, inner_w, w::GUIDE_INTRO, text) + 12.0;
    let lx = x + 20.0;
    let marker = |c: &mut Canvas, n: u32, y: f32| {
        let t = format!("{n}.");
        let tw = c.width(Face::Bold, px, 0.0, &t);
        c.text(Face::Bold, px, lx - 6.0 - tw, y, lh, &t, WHITE);
    };
    marker(c, 1, y);
    c.text(Face::Body, px, lx, y, lh, w::GUIDE_1, text);
    y += lh + 12.0;
    marker(c, 2, y);
    c.text(Face::Body, px, lx, y, lh, w::GUIDE_2, text);
    y += lh + 6.0;
    if c.button(lx, y, w::STEAM_CONSOLE, true, Btn::Plain, false).0 {
        out.push(Action::SteamConsole);
    }
    y += 32.0;
    y += c.para(Face::Body, px, lh, lx, y, li_w, w::GUIDE_2_OR, text) + 12.0;
    marker(c, 3, y);
    c.text(Face::Body, px, lx, y, lh, w::GUIDE_3, text);
    y += lh + 6.0;
    let cmd = [lx, y, li_w, 30.0 + 12.0];
    c.framed(cmd, Fill::Solid(rgba(255, 255, 255, 0.3)), 1.0, LINE, RADIUS);
    let ml = c.fonts.normal(Face::Mono, 15.0 * c.s) / c.s;
    c.text(Face::Mono, 14.0, lx + 11.0, y + (cmd[3] - ml) * 0.5, ml, w::DEPOT, hex(0x191919, 1.0));
    let copied = st.copied_at.is_some_and(|t| c.t - t < 2.0);
    let label = if copied { w::COPIED } else { w::COPY };
    let bw = c.btn_width(label, true, Btn::Ghost);
    if c.button(lx + li_w - 6.0 - bw, y + 6.0, label, true, Btn::Ghost, false).0 {
        st.copied_at = Some(c.t);
        out.push(Action::CopyDepot);
    }
    y += cmd[3] + 12.0;
    marker(c, 4, y);
    y += c.para(Face::Body, px, lh, lx, y, li_w, w::GUIDE_4, text) + 12.0;
    marker(c, 5, y);
    rich(c, px, lh, lx, y, li_w, w::GUIDE_5, text);
    let gw = c.btn_width(w::GOT_IT, false, Btn::Primary);
    if c.button(r[0] + wd - 30.0 - gw, r[1] + h - 26.0 - 38.0, w::GOT_IT, false, Btn::Primary, false).0 {
        st.guide = false;
    }
    // (a click on the scrim closes it)
    if c.pointer.click && !c.hover(r) {
        st.guide = false;
    }
}

/// (the fork's own) The question before a rebuild from the more menu: Cancel, or Rebuild.
fn rebuild_ask(c: &mut Canvas, st: &mut PageState, out: &mut Vec<Action>) {
    let (wd, px, lh) = (460.0, 15.0, 15.0 * 1.55);
    let inner = wd - 60.0;
    let h_title = c.fonts.normal(Face::Display, 26.0 * c.s) / c.s;
    let body = c.lines(Face::Body, px, inner, w::REBUILD_ASK).len() as f32 * lh;
    let h = 26.0 + h_title + 14.0 + body + 24.0 + 38.0 + 26.0;
    let r = dialog(c, wd, h);
    let (x, mut y) = (r[0] + 30.0, r[1] + 26.0);
    let title = w::REBUILD_TITLE.to_uppercase();
    c.text_with(Face::Display, 26.0, 0.26, x, y, h_title, &title, Fill::Solid(WHITE), None, 1.0);
    y += h_title + 14.0;
    c.para(Face::Body, px, lh, x, y, inner, w::REBUILD_ASK, rgba(16, 16, 16, 0.86));
    let by = r[1] + h - 26.0 - 38.0;
    let gw = c.btn_width(w::REBUILD_GO, false, Btn::Primary);
    let cw = c.btn_width(w::CANCEL, false, Btn::Plain);
    let gx = r[0] + wd - 30.0 - gw;
    if c.button(gx - 10.0 - cw, by, w::CANCEL, false, Btn::Plain, false).0 {
        st.ask_rebuild = false;
    }
    if c.button(gx, by, w::REBUILD_GO, false, Btn::Primary, false).0 {
        st.ask_rebuild = false;
        out.push(Action::Rebuild);
    }
    // (a click on the scrim closes it)
    if c.pointer.click && !c.hover(r) {
        st.ask_rebuild = false;
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Home

fn home(c: &mut Canvas, m: &Model, st: &mut PageState, stars: &[Star], out: &mut Vec<Action>) {
    let _ = stars;
    // (the fork's own) a mode switch slides the page out and the other mode's in: Classic to Classic + to the left,
    // back to the right; nothing on either takes the pointer until it ends. The page left keeps its own Home as it
    // was drawn last (its PLAY and lines), not the new mode's.
    let now = m.home.mode;
    if let Some((was, home)) = &st.shown
        && *was != now
    {
        st.slide = (!st.mods).then(|| (home.clone(), c.t));
        st.shown = Some((now, m.home.clone()));
    }
    let Some((from, at)) = st.slide.clone() else {
        st.shown = Some((now, m.home.clone()));
        return home_page(c, m, st, out);
    };
    let t = (c.t - at) as f32;
    if t >= SLIDE_SECONDS || st.mods {
        st.slide = None;
        st.shown = Some((now, m.home.clone()));
        return home_page(c, m, st, out);
    }
    let dir = if now == Mode::Modded { -1.0 } else { 1.0 };
    let (pointer, blocked) = (c.pointer, c.blocked);
    c.pointer = Pointer { at: None, down: false, click: false, wheel: 0.0 };
    c.blocked = true;
    let mut left = m.clone();
    left.home = from;
    // the two backgrounds side by side, then each page's parts over both, the arriving page's last
    let w = c.size[0];
    let e = ease_in_out(t / SLIDE_BACK);
    c.shift = [dir * e * w, 0.0];
    home_back(c, &left);
    c.shift = [dir * (e - 1.0) * w, 0.0];
    home_back(c, m);
    for (page, arriving) in [(&left, false), (m, true)] {
        st.layers = Some(Layers { t, dir, arriving });
        home_parts(c, page, st, &mut Vec::new());
    }
    st.layers = None;
    c.shift = [0.0; 2];
    c.xf = None;
    c.clip(None);
    (c.pointer, c.blocked) = (pointer, blocked);
}

/// (the fork's own) Home's mode slide, in seconds: all of it, and the backgrounds' part of it.
const SLIDE_SECONDS: f32 = 1.05;
const SLIDE_BACK: f32 = 0.8;
/// When each of a page's parts (`Part`) starts to go, after the one before it, and how long its way takes; the
/// arriving page's parts start after `SLIDE_ARRIVE`.
const SLIDE_STAGGER: f32 = 0.06;
const SLIDE_LEAVE: f32 = 0.42;
const SLIDE_ARRIVE: f32 = 0.3;
const SLIDE_LAND: f32 = 0.55;
/// The fighter's lean on its way, at its most (radians).
const SLIDE_LEAN: f32 = 0.14;

/// (the fork's own) Where a slide is, for the page drawn now: the time since it started, its way (-1 to the left),
/// and whether this page is the one arriving.
#[derive(Clone, Copy, Debug)]
pub(super) struct Layers {
    t: f32,
    dir: f32,
    arriving: bool,
}

/// (the fork's own) Home's parts that move on their own in a slide, in the order they go.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Title,
    Fighter,
    Play,
    Notes,
}

/// (the fork's own) The shift (and the fighter's lean) of `part` in the slide going on, set on the canvas; none
/// outside one. `pivot`: the point the fighter leans about.
fn layer(c: &mut Canvas, st: &PageState, part: Part, pivot: [f32; 2]) {
    c.xf = None;
    let Some(l) = st.layers else {
        c.shift = [0.0; 2];
        return;
    };
    let w = c.size[0];
    let k = part as usize as f32;
    let (x, q) = if l.arriving {
        let q = ((l.t - SLIDE_ARRIVE - k * SLIDE_STAGGER) / SLIDE_LAND).clamp(0.0, 1.0);
        (-l.dir * w * (1.0 - ease_out_back(q)), q)
    } else {
        let q = ((l.t - k * SLIDE_STAGGER) / SLIDE_LEAVE).clamp(0.0, 1.0);
        (l.dir * w * 1.2 * ease_in_back(q), q)
    };
    c.shift = [x, 0.0];
    if part == Part::Fighter {
        // (leaning into its way, most in the middle of it)
        let a = l.dir * SLIDE_LEAN * (PI * q).sin();
        let (s, co) = a.sin_cos();
        c.xf = Some(([co, -s, s, co], pivot));
    }
}

fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

/// Going back a little before it goes (CSS easeInBack).
fn ease_in_back(t: f32) -> f32 {
    let (c1, c3) = (1.70158, 2.70158);
    c3 * t * t * t - c1 * t * t
}

/// Past its place a little before it settles (CSS easeOutBack).
fn ease_out_back(t: f32) -> f32 {
    let (c1, c3) = (1.70158, 2.70158);
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// Home in its mode: the background, then the logo, PLAY and the rest (or the Mods page in their place).
fn home_page(c: &mut Canvas, m: &Model, st: &mut PageState, out: &mut Vec<Action>) {
    home_back(c, m);
    // (the fork's own) the Mods page stands in the screen's place, under the buttons at the top
    if !st.mods {
        home_parts(c, m, st, out);
    } else if !st.settings && !st.guide && st.note.is_none() {
        c.blocked = false;
    }
}

/// (the fork's own) Home's look in each mode: the design's two groups, Classic (the official game) and Classic +
/// (the fork's), their pictures and colours.
struct Look {
    back: Baked,
    fighter: Baked,
    /// Classic +'s + after CLASSIC.
    mark: Option<Baked>,
    /// PLAY!'s words and the more button's dots.
    ink: Rgba,
    /// The load bar's fill, from its left end to its right.
    bar: [Rgba; 2],
}

impl Look {
    fn of(m: &Model) -> Look {
        match m.home.mode {
            Mode::Standard => Look {
                back: art::BACK_CLASSIC,
                fighter: art::FIGHTER_CLASSIC,
                mark: None,
                ink: DESIGN_INK,
                bar: [hex(0x6b6b6b, 1.0), DESIGN_INK],
            },
            Mode::Modded => Look {
                back: art::BACK_PLUS,
                fighter: art::FIGHTER_PLUS,
                mark: Some(art::MARK_PLUS),
                ink: DESIGN_ORANGE,
                bar: [hex(0xffb070, 1.0), hex(0xff2a12, 1.0)],
            },
        }
    }
}

/// (the fork's own) The design's dark grey (PLAY!, the + and the dots in Classic, its load bar) and Classic +'s orange.
const DESIGN_INK: Rgba = hex(0x373737, 1.0);
const DESIGN_ORANGE: Rgba = hex(0xf29758, 1.0);
/// The design's light face (PLAY!'s, the small buttons').
const DESIGN_FACE: Rgba = hex(0xf9f7f3, 1.0);

/// (the fork's own) The side of the mode button's two-arrows icon, page pixels.
const MODE_ICON_SIDE: f32 = 36.0;

/// (the fork's own) The painter's slot of a baked picture.
const HOME_ART: u32 = super::HOME_ART;

/// (the fork's own) A baked picture at its box moved by `at` (the design's corner the part keeps to: its top left
/// stays, a part at the right or the foot moves with the window's edge), laid over or `add`ed; its box.
fn baked(c: &mut Canvas, b: &Baked, at: [f32; 2], add: bool) -> [f32; 4] {
    let r = [b.r#box[0] + at[0], b.r#box[1] + at[1], b.r#box[2], b.r#box[3]];
    c.baked(HOME_ART + b.png, r, 1.0, add);
    r
}

/// (the fork's own) How far the window's right and foot have moved from the page's 1100 x 660: the design's right and
/// bottom parts move with them.
fn corner(c: &Canvas) -> [f32; 2] {
    [c.size[0] - super::draw::PAGE[0], c.size[1] - super::draw::PAGE[1]]
}

/// (the fork's own) A line of text with its baseline at `base`; its width.
#[allow(clippy::too_many_arguments)]
fn on_line(c: &mut Canvas, f: Face, px: f32, x: f32, base: f32, text: &str, col: Rgba, opacity: f32) -> f32 {
    let (a, d) = c.fonts.ascent(f, px);
    c.text_with(f, px, 0.0, x, base - a, a + d, text, Fill::Solid(col), None, opacity)
}

/// (the fork's own) Home's background in its mode: the design's; an `art` folder's picture still takes its place.
fn home_back(c: &mut Canvas, m: &Model) {
    let full = [0.0, 0.0, c.size[0], c.size[1]];
    let look = Look::of(m);
    if !c.picture(super::Art::home(m.home.mode).slot(), full, 0.0, 1.0, 1.0, None)
        && !c.picture(HOME_ART + look.back.png, full, 0.0, 1.0, 1.0, None)
    {
        sky::plain(c);
    }
}

/// Home's logo, banners, PLAY and patch notes (each part where a mode slide has it, `layer`).
fn home_parts(c: &mut Canvas, m: &Model, st: &mut PageState, out: &mut Vec<Action>) {
    let look = Look::of(m);
    // (the fork's own) the fighter at the right, under PLAY
    let at = corner(c);
    let f = look.fighter.r#box;
    layer(c, st, Part::Fighter, [f[0] + at[0] + f[2] * 0.5, f[1] + at[1] + f[3]]);
    baked(c, &look.fighter, at, false);
    // (the fork's own) a problem's line stands right of the logo, no wider than the room there
    layer(c, st, Part::Title, [0.0; 2]);
    let left = title(c, &look, m.home.mode) + 28.0;
    let room = (c.size[0] - left - 24.0).min(640.0);
    let h = &m.home;
    if h.state == HomeState::Problem && banner(c, 52.0, room, left, &h.problem, Some(w::LOCATE_IT), hex(0xfdecea, 1.0))
    {
        out.push(Action::Locate);
    }
    if let super::mods::Applied::Failed(why) = &m.mods.applied
        && banner(c, 52.0, room, left, &w::mods_failed(why), Some(w::PLAY_WITHOUT_MODS), hex(0xfdecea, 1.0))
    {
        out.push(Action::PlayWithoutMods);
    }
    // (upstream 0.4.0's crash notice, in the fork's banner look, while no other banner has the spot)
    let other = h.state == HomeState::Problem || matches!(m.mods.applied, super::mods::Applied::Failed(_));
    if let Some(n) = h.crash.as_ref().filter(|_| !other)
        && let Some(b) = crash_banner(c, 52.0, room, left, n)
        && let Some(a) = n.action(b)
    {
        out.push(a);
    }
    layer(c, st, Part::Play, [0.0; 2]);
    play_zone(c, m, st, &look, out);
    layer(c, st, Part::Notes, [0.0; 2]);
    patch_notes::cards(c, m, st);
    c.shift = [0.0; 2];
    c.xf = None;
}

/// The Mods and settings buttons at the top right.
fn home_buttons(c: &mut Canvas, st: &mut PageState, out: &mut Vec<Action>) {
    // (the port's own) The Mods button, left of the settings button: the Mods page.
    let lw = c.width(Face::Medium, 14.0, 0.0, w::MODS);
    let mw = 34.0 + lw + 12.0;
    let mr = [c.size[0] - 2.0 * WINDOW_BUTTON - 12.0 - 34.0 - 4.0 - mw, 7.0, mw, 34.0];
    c.control(mr);
    let mhover = c.clickable(mr);
    if mhover {
        c.solid(mr, rgba(255, 255, 255, 0.1), 17.0);
    }
    let col = if mhover || st.mods { BAR_ICON_ON } else { BAR_ICON };
    mods_icon(c, [mr[0] + 17.0, mr[1] + 17.0], col);
    c.text(Face::Medium, 14.0, mr[0] + 34.0, mr[1], 34.0, w::MODS, col);
    if mhover && c.pointer.click {
        st.mods = !st.mods;
        st.mod_open = None;
        st.menu = false;
        out.push(Action::ModsOpened);
    }
    // The settings button, top right: left of the window buttons, 12 px from them (.topright).
    let r = [c.size[0] - 2.0 * WINDOW_BUTTON - 12.0 - 34.0, 7.0, 34.0, 34.0];
    c.control(r);
    let hover = c.clickable(r);
    c.tip(r, w::TIP_SETTINGS);
    if hover {
        c.solid(r, rgba(255, 255, 255, 0.1), 17.0);
    }
    gear(c, [r[0] + 17.0, r[1] + 17.0], if hover { BAR_ICON_ON } else { BAR_ICON });
    if hover && c.pointer.click {
        st.settings = true;
        st.mods = false;
        st.menu = false;
        st.tab = 0;
        out.push(Action::SettingsOpened);
    }
}

/// (the fork's own) Home's top left as the design has it: the MultiVersus logo, CLASSIC under its right end (and
/// Classic +'s + after it), the mode's two lines under them; the title's right edge.
fn title(c: &mut Canvas, look: &Look, mode: Mode) -> f32 {
    let logo = baked(c, &art::LOGO, [0.0; 2], false);
    let classic = baked(c, &art::CLASSIC, [0.0; 2], false);
    let mut right = (logo[0] + logo[2]).max(classic[0] + classic[2]);
    if let Some(mark) = &look.mark {
        let r = baked(c, mark, [0.0; 2], false);
        right = right.max(r[0] + r[2]);
    }
    // (the design's 22 px TT Norms Pro Bold, white, its lines 25 apart)
    let lines = match mode {
        Mode::Standard => w::TAGLINE_CLASSIC,
        Mode::Modded => w::TAGLINE_PLUS,
    };
    for (k, l) in lines.iter().enumerate() {
        on_line(c, Face::Norms, 22.2, 49.0, 268.9 + 25.0 * k as f32, l, [1.0; 4], 1.0);
    }
    right
}

/// The title bar's icons' grey and their colour under the pointer.
const BAR_ICON: Rgba = hex(0xafafaf, 1.0);
const BAR_ICON_ON: Rgba = hex(0xffffff, 1.0);

/// (the fork's own) How far a Home button rises off its ledge under the pointer, page pixels, and how fast it gets
/// there (the share of the way left it closes each second, roughly: about 0.15 s to rise).
const RISE: f32 = 4.0;
const RISE_RATE: f32 = 18.0;

/// (the fork's own) Button `k`'s hover eased toward `on` since its last frame, smoothed (0 at rest, 1 risen).
fn ease_hover(c: &Canvas, st: &mut PageState, k: usize, on: bool) -> f32 {
    let (v, at) = st.hover[k];
    let dt = if at > 0.0 { (c.t - at).clamp(0.0, 0.1) as f32 } else { 0.0 };
    let target = if on { 1.0 } else { 0.0 };
    let v = v + (target - v) * (1.0 - (-RISE_RATE * dt).exp());
    st.hover[k] = (v, c.t.max(1e-6));
    v * v * (3.0 - 2.0 * v)
}

/// (the fork's own) Home's foot as the design has it. At its left the status line, the load bar under it (the run's
/// progress; full when ready or running, empty with an update waiting) and the detail line; at its right PLAY!, the
/// + button that switches the game (Classic / Classic +) and the more button, the more menu opening above it.
fn play_zone(c: &mut Canvas, m: &Model, st: &mut PageState, look: &Look, out: &mut Vec<Action>) {
    let h = &m.home;
    let [_, dy] = corner(c);
    let foot = [0.0, dy];
    let right = corner(c);
    // The left: the status line, the load bar, the detail line.
    let progress = match h.state {
        HomeState::Rebuild => {
            let b = &m.build;
            let pct = (b.frac.clamp(0.0, 1.0) * 100.0).floor() as u32;
            let value = if b.written.is_empty() { format!("{pct}%") } else { format!("{} \u{b7} {pct}%", b.written) };
            Some((b.now.as_str(), value, b.frac))
        }
        HomeState::Updating => {
            Some((h.progress_label.as_str(), format!("{}%", h.percent.floor()), h.percent.clamp(0.0, 100.0) / 100.0))
        }
        _ => None,
    };
    let (dot, bold, rest) = &h.status;
    let bar_r = [40.0 + foot[0], 569.0 + foot[1], 500.0, 13.0];
    // (the design's "Ready to play": 22 px TT Norms Pro Bold, white; a problem's in its tone)
    let _ = dot;
    on_line(c, Face::Norms, 21.9, 41.0, 554.3 + foot[1], bold, [1.0; 4], 1.0);
    if let Some((_, value, _)) = &progress {
        let vw = c.width(Face::Norms, 16.0, 0.0, value);
        on_line(c, Face::Norms, 16.0, bar_r[0] + bar_r[2] - vw, 554.3 + foot[1], value, [1.0; 4], 0.9);
    }
    // (the fork's own) The bar in the design's language: leaning as PLAY! does, in a white edge over a soft shade,
    // its dark track, its fill a gradient with a light top; a light sweeps along it while work goes on.
    let lean = (-12.0f32).to_radians().tan();
    c.xf = Some(([1.0, lean, 0.0, 1.0], [bar_r[0] + bar_r[2] * 0.5, bar_r[1] + bar_r[3] * 0.5]));
    let edge = [bar_r[0] - EDGE, bar_r[1] - EDGE, bar_r[2] + 2.0 * EDGE, bar_r[3] + 2.0 * EDGE];
    c.shadow([edge[0], edge[1] + 3.0, edge[2], edge[3]], SHADE, 0.0, 12.0);
    c.solid(edge, [1.0; 4], 0.0);
    c.solid(bar_r, rgba(6, 9, 0, 0.62), 0.0);
    let frac = match (&progress, h.state) {
        (Some((_, _, frac)), _) => (*frac as f32).clamp(0.0, 1.0),
        (None, HomeState::Ready | HomeState::Running | HomeState::Problem) => 1.0,
        _ => 0.0,
    };
    if frac > 0.0 {
        let stops =
            if h.state == HomeState::Problem && progress.is_none() { [hex(0xf26b6b, 1.0), BAD] } else { look.bar };
        let fr = [bar_r[0], bar_r[1], bar_r[2] * frac, bar_r[3]];
        let fill = c.linear(&[(0.0, stops[0]), (1.0, stops[1])], [bar_r[0], 0.0], [bar_r[0] + bar_r[2], 0.0]);
        c.rect(fr, fill, 0.0);
        // (its light top, as a lit edge)
        c.solid([fr[0], fr[1], fr[2], fr[3] * 0.4], rgba(255, 255, 255, 0.28), 0.0);
        if progress.is_some() {
            let band = 70.0;
            let x = fr[0] - band + ((c.t / 1.8).fract() as f32) * (fr[2] + band);
            let (a, b) = (x.max(fr[0]), (x + band).min(fr[0] + fr[2]));
            if b > a {
                let glow = c.linear(
                    &[
                        (0.0, rgba(255, 255, 255, 0.0)),
                        (0.5, rgba(255, 255, 255, 0.45)),
                        (1.0, rgba(255, 255, 255, 0.0)),
                    ],
                    [x, 0.0],
                    [x + band, 0.0],
                );
                c.rect([a, fr[1], b - a, fr[3]], glow, 0.0);
            }
        }
    }
    c.xf = None;
    let dy_line = bar_r[1] + bar_r[3] + 8.0;
    let detail = progress.as_ref().map_or(rest.as_str(), |p| p.0);
    let hint_w = if h.state == HomeState::Running { c.width(Face::Body, 14.0, 0.0, w::PLAY_HINT) + 16.0 } else { 0.0 };
    let mut soft = [1.0; 4];
    soft[3] = 0.85;
    c.text_cut(Face::Body, 14.5, bar_r[0], dy_line, 21.0, detail, soft, bar_r[2] - hint_w);
    // (.playhint: while the game runs, at the detail line's right)
    if hint_w > 0.0 {
        c.text(Face::Body, 14.0, bar_r[0] + bar_r[2] - hint_w + 16.0, dy_line, 21.0, w::PLAY_HINT, soft);
    }
    // PLAY!: the design's white base and its shadow, its ledge added, its face; it takes the pointer over the base.
    let face = [art::PLAY_FACE.r#box[0] + right[0], art::PLAY_FACE.r#box[1] + right[1]];
    let pr = [face[0] - 13.0, face[1] - 8.0, art::PLAY_FACE.r#box[2] + 17.0, art::PLAY_FACE.r#box[3] + 12.0];
    // (the fork's own) Enter presses PLAY while no control has the keyboard's focus
    if matches!(h.state, HomeState::Ready | HomeState::Update | HomeState::Problem | HomeState::Running) {
        c.default_control(pr);
    }
    let hover = !c.blocked && c.hover(pr);
    // (the port's own) A Test connection under way holds PLAY as a rebuild does: its words say so
    let play = match h.state {
        HomeState::Ready | HomeState::Update | HomeState::Problem if h.testing => HomeState::Rebuild,
        s => s,
    };
    let live = matches!(play, HomeState::Ready | HomeState::Update | HomeState::Problem | HomeState::Running);
    let rise = ease_hover(c, st, 0, live && hover);
    let lift = match (play, hover, c.pointer.down) {
        (HomeState::Ready | HomeState::Update, true, true) => 2.0,
        _ => -RISE * rise,
    };
    let at = [right[0], right[1] + lift];
    baked(c, &art::PLAY_LEDGE, right, true);
    baked(c, &art::PLAY_BASE, at, false);
    baked(c, &art::PLAY_FACE, at, false);
    let (text, col, opacity) = match play {
        HomeState::Ready => (w::PLAY, look.ink, 1.0),
        HomeState::Update => (w::UPDATE, look.ink, 1.0),
        HomeState::Rebuild if h.state == HomeState::Rebuild => (w::PLAY_BUILDING, DESIGN_INK, 0.55),
        HomeState::Rebuild => (w::PLAY_TESTING, DESIGN_INK, 0.55),
        HomeState::Updating => (w::UPDATING, DESIGN_INK, 0.55),
        HomeState::Problem => (w::FIX_IT, hex(0xb42318, 1.0), 1.0),
        HomeState::Unavailable => (w::NOT_SET_UP, DESIGN_INK, 0.55),
        HomeState::Running => (w::RUNNING, GOOD, 1.0),
    };
    // (the design's 78 px TT Bluescreens ExtraBold Italic, centred on the face; a longer word made smaller to fit;
    // drawn at 79.5, as FreeType's hinting draws its 78 a little narrower than the design's)
    let full = 79.5 * (1.0 + 0.04 * rise);
    let wd = c.width(Face::Blue, full, 0.0, text);
    let px = full * (art::PLAY_FACE.r#box[2] - 60.0).min(wd).max(1.0) / wd.max(1.0);
    let k = px / full;
    let tw = c.width(Face::Blue, px, 0.0, text);
    let base = face[1] + lift + 54.26 + 26.94 * k;
    on_line(c, Face::Blue, px, face[0] + 195.6 - tw * 0.5, base - 0.5, text, col, opacity);
    if hover && c.pointer.click {
        match play {
            HomeState::Ready | HomeState::Update | HomeState::Problem | HomeState::Running => out.push(Action::Play),
            HomeState::Rebuild | HomeState::Updating | HomeState::Unavailable => {}
        }
    }
    // (the fork's own) The + button: Classic and Classic + in turn. It waits while the game or a run goes on, and
    // under the more menu.
    let busy = matches!(h.state, HomeState::Running | HomeState::Rebuild | HomeState::Updating);
    let free = !st.menu && !busy;
    let mode_r = [art::MODE_BASE.r#box[0] + right[0], art::MODE_BASE.r#box[1] + right[1], 62.0, 49.0];
    if free {
        c.control(mode_r);
    }
    let mode_hover = free && !c.blocked && c.hover(mode_r);
    if free {
        c.tip(mode_r, if h.mode == Mode::Modded { w::TIP_TO_STANDARD } else { w::TIP_TO_MODDED });
    }
    let rise = ease_hover(c, st, 1, mode_hover);
    let mode_down = mode_hover && c.pointer.down;
    let at = [right[0], right[1] + if mode_down { 2.0 } else { -RISE * rise }];
    baked(c, &art::MODE_LEDGE, right, true);
    baked(c, &art::MODE_BASE, at, false);
    baked(c, &art::MODE_FACE, at, false);
    // (the game's two-arrows icon, the main menu's background switch's, in the look's ink where the design had
    // its +; before the game is built, two arrows drawn alike)
    let g = art::MODE_PLUS_CLASSIC.r#box;
    let centre = [g[0] + g[2] * 0.5 + at[0], g[1] + g[3] * 0.5 + at[1]];
    let opacity = if busy { 0.45 } else { 1.0 };
    let swap = [centre[0] - MODE_ICON_SIDE * 0.5, centre[1] - MODE_ICON_SIDE * 0.5, MODE_ICON_SIDE, MODE_ICON_SIDE];
    if !c.tinted(super::MODE_ICON, swap, look.ink, opacity, false) {
        let ink = [look.ink[0], look.ink[1], look.ink[2], look.ink[3] * opacity];
        let [x, y] = centre;
        c.path(&[[x - 10.0, y - 5.0], [x + 10.0, y - 5.0], [x + 5.0, y - 10.0]], 3.0, ink);
        c.path(&[[x + 10.0, y + 5.0], [x - 10.0, y + 5.0], [x - 5.0, y + 10.0]], 3.0, ink);
    }
    if free && !c.blocked && c.clicked(mode_r) {
        out.push(Action::SetMode(match h.mode {
            Mode::Standard => Mode::Modded,
            Mode::Modded => Mode::Standard,
        }));
    }
    // The more button: its three dots climb to the right with the face's slant.
    let more_r = [art::MORE_BASE.r#box[0] + right[0], art::MORE_BASE.r#box[1] + right[1], 62.0, 49.0];
    let more_hover = !c.blocked && c.hover(more_r);
    if !st.menu {
        c.tip(more_r, w::TIP_MORE);
    }
    let rise = ease_hover(c, st, 2, more_hover || st.menu);
    let more_down = more_hover && c.pointer.down;
    let at = [right[0], right[1] + if more_down { 2.0 } else { -RISE * rise }];
    baked(c, &art::MORE_LEDGE, right, true);
    baked(c, &art::MORE_BASE, at, false);
    baked(c, &art::MORE_FACE, at, false);
    for (x, y) in [(994.0, 575.0), (998.0, 562.0), (1002.0, 549.0)] {
        c.dot([x + at[0], y + at[1]], 5.0, look.ink);
    }
    c.control(more_r);
    let more_clicked = !c.blocked && c.clicked(more_r);
    // The more menu: the design's light face, white edge and dark words.
    if st.menu {
        let mut items: Vec<(&str, Icon, bool, Action)> = Vec::new();
        if h.state == HomeState::Update {
            items.push((w::PLAY_NOW, ICON_PLAY, !h.testing, Action::PlayNow));
        }
        // Deviation: hidden in a build with no feed (the page always showed it).
        if let Some(enabled) = h.check_updates {
            items.push((w::CHECK_UPDATES, ICON_CHECK, enabled, Action::CheckUpdates));
        }
        items.push((w::OPEN_INSTALL_FOLDER, ICON_FOLDER, true, Action::OpenRoot));
        items.push((w::OPEN_MODS_FOLDER, ICON_FOLDER, true, Action::OpenModsFolder));
        // (upstream 0.4.0's crash reports' folder)
        items.push((w::OPEN_CRASH_REPORTS, ICON_FOLDER, true, Action::OpenCrashFolder));
        // (the rule above the last item)
        let rule = items.len();
        items.push((w::REBUILD, ICON_DOWN, h.can_rebuild, Action::Rebuild));
        let ih = 9.0 + 21.0 + 9.0;
        let mh = 12.0 + ih * items.len() as f32 + 11.0;
        let r = [more_r[0] + more_r[2] - 270.0, more_r[1] - 12.0 - mh, 270.0, mh];
        c.shadow([r[0], r[1] + 14.0, r[2], r[3]], SHADE, 0.0, 30.0);
        c.framed(r, Fill::Solid(DESIGN_FACE), EDGE, [1.0; 4], RADIUS);
        let mut iy = r[1] + 6.0;
        for (k, (label, ic, enabled, action)) in items.into_iter().enumerate() {
            if k == rule {
                c.hline(r[0] + 10.0, iy + 5.0, r[2] - 20.0, rgba(55, 55, 55, 0.15));
                iy += 11.0;
            }
            let ir = [r[0] + 6.0, iy, r[2] - 12.0, ih];
            if enabled {
                c.control(ir);
            }
            let hv = enabled && c.hover(ir);
            if hv {
                c.solid(ir, rgba(55, 55, 55, 0.08), 0.0);
            }
            let op = if enabled { 1.0 } else { 0.4 };
            let mut ink = DESIGN_INK;
            ink[3] *= op;
            icon(c, ir[0] + 12.0, iy + (ih - 16.0) * 0.5, 16.0, 2.0, ink, ic);
            let base = iy + ih * 0.5 + 5.5;
            on_line(c, Face::Norms, 15.5, ir[0] + 12.0 + 16.0 + 10.0, base, label, DESIGN_INK, op);
            if hv && c.pointer.click {
                st.menu = false;
                // (the fork's own) a rebuild is asked first
                if action == Action::Rebuild {
                    st.ask_rebuild = true;
                } else {
                    out.push(action);
                }
            }
            iy += ih;
        }
        if c.pointer.click && !c.hover(r) && !more_clicked {
            st.menu = false;
        }
    }
    if more_clicked {
        st.menu = !st.menu;
    }
}

/// (the port's own) The Mods button's icon: a cube seen corner on (17 px across), its three edges meeting in the middle.
fn mods_icon(c: &mut Canvas, at: [f32; 2], col: Rgba) {
    let r = 8.0;
    let p = |k: usize| {
        let a = k as f32 * PI / 3.0 - PI / 2.0;
        [at[0] + r * a.cos(), at[1] + r * a.sin()]
    };
    for k in 0..6 {
        c.seg(p(k), p((k + 1) % 6), 1.8, col);
    }
    for k in [1, 3, 5] {
        c.seg(at, p(k), 1.8, col);
    }
}

/// The settings cogwheel: a solid wheel with a round hole and eight rounded teeth (17 px across).
fn gear(c: &mut Canvas, at: [f32; 2], col: Rgba) {
    let k = 17.0 / 24.0;
    // (the wheel: a ring's border lies inside its radius, so a band from the hole's radius 3 out to 7.4)
    c.ring(at, 7.4 * k, 4.4 * k, col, None);
    for n in 0..8 {
        let a = n as f32 * PI / 4.0 + PI / 8.0;
        let (s, co) = a.sin_cos();
        // (a segment's round caps stick out by half its width: from 7 to 10.4 with the caps)
        c.seg([at[0] + co * 8.2 * k, at[1] + s * 8.2 * k], [at[0] + co * 9.0 * k, at[1] + s * 9.0 * k], 2.8 * k, col);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Settings, over Home

const TABS: [&str; 4] = [w::TAB_GENERAL, w::TAB_FILES, w::TAB_ONLINE, w::TAB_ABOUT];
/// The Online tab's index in TABS.
pub(super) const ONLINE_TAB: usize = 2;

fn settings(c: &mut Canvas, m: &Model, st: &mut PageState, out: &mut Vec<Action>) {
    let s = &m.settings;
    let r = dialog(c, 900.0, 560.0);
    // The tabs' column.
    c.rect([r[0] + 1.0, r[1] + 1.0, 219.0, r[3] - 2.0], Fill::Solid(rgba(255, 255, 255, 0.25)), 0.0);
    c.solid([r[0] + 220.0, r[1] + 1.0, 1.0, r[3] - 2.0], LINE, 0.0);
    let (tx, mut ty) = (r[0] + 12.0, r[1] + 22.0);
    let tl = c.fonts.normal(Face::Display, 24.0 * c.s) / c.s;
    c.text_with(
        Face::Display,
        24.0,
        0.24,
        tx + 12.0,
        ty,
        tl,
        &w::SETTINGS.to_uppercase(),
        Fill::Solid(WHITE),
        None,
        1.0,
    );
    ty += tl + 18.0;
    for (k, name) in TABS.iter().enumerate() {
        let br = [tx, ty, 220.0 - 24.0, 40.0];
        let on = st.tab == k;
        let hv = c.hover(br);
        if on {
            c.solid(br, rgba(0, 0, 0, 0.08), 6.0);
            let pc = c.p.clip;
            c.clip(Some([br[0], br[1], 3.0, br[3]]));
            c.solid(br, ACCENT, 6.0);
            c.p.clip = pc;
        } else if hv {
            c.solid(br, rgba(0, 0, 0, 0.04), RADIUS);
        }
        let col = if on || hv { WHITE } else { DIM };
        let ic = [br[0] + 12.0, br[1] + 11.5];
        match k {
            0 => gear(c, [ic[0] + 8.5, ic[1] + 8.5], col),
            1 => icon(c, ic[0], ic[1], 17.0, 2.0, col, ICON_FOLDER),
            2 => {
                c.ring([ic[0] + 8.5, ic[1] + 8.5], 9.0 * 17.0 / 24.0, 2.0 * 17.0 / 24.0, col, None);
                icon(c, ic[0], ic[1], 17.0, 2.0, col, &[&[[3.0, 12.0], [21.0, 12.0]], &[[12.0, 3.0], [12.0, 21.0]]]);
            }
            _ => {
                c.ring([ic[0] + 8.5, ic[1] + 8.5], 9.0 * 17.0 / 24.0, 2.0 * 17.0 / 24.0, col, None);
                icon(c, ic[0], ic[1], 17.0, 2.0, col, &[&[[12.0, 11.0], [12.0, 17.0]], &[[12.0, 7.75]]]);
            }
        }
        c.text(Face::Medium, 15.0, br[0] + 12.0 + 17.0 + 10.0, br[1], 40.0, name, col);
        c.control(br);
        if hv && c.pointer.click {
            st.tab = k;
        }
        ty += 42.0;
    }
    // The pane.
    let (x, wd) = (r[0] + 221.0 + 30.0, r[2] - 221.0 - 60.0);
    let mut y = r[1] + 24.0;
    if close_button(c, r[0] + r[2] - 16.0 - 38.0, r[1] + 16.0) {
        st.settings = false;
    }
    c.text_with(Face::Display, 24.0, 0.24, x, y, tl, &TABS[st.tab].to_uppercase(), Fill::Solid(WHITE), None, 1.0);
    y += tl;
    let h3 = |c: &mut Canvas, y: &mut f32, t: &str| {
        *y += 16.0;
        c.text(Face::Bold, 15.0, x, *y, 15.0 * 1.45, t, WHITE);
        *y += 15.0 * 1.45 + 4.0;
    };
    let desc = |c: &mut Canvas, y: &mut f32, t: &str| {
        *y += c.para(Face::Body, 14.0, 14.0 * 1.45, x, *y, wd, t, DIM);
    };
    let end = |c: &mut Canvas, y: &mut f32, last: bool| {
        *y += 16.0;
        if !last {
            c.hline(x, *y, wd, LINE);
            *y += 1.0;
        }
    };
    match st.tab {
        // Deviation: General holds the shortcuts alone: the page's two switches (keep the launcher open, close it
        // when the game starts) were never wired in the TS, and this launcher has no window of its own to keep.
        0 => {
            h3(c, &mut y, w::SHORTCUTS);
            desc(c, &mut y, w::SHORTCUTS_DESC);
            y += 10.0;
            let sc = s.shortcuts;
            let (d, dw) = c.button(x, y, w::shortcut_desktop(sc.desktop), false, Btn::Plain, !sc.available);
            if d {
                out.push(Action::ShortcutDesktop);
            }
            if c.button(x + dw + 10.0, y, w::shortcut_start(sc.start_menu), false, Btn::Plain, !sc.available).0 {
                out.push(Action::ShortcutStartMenu);
            }
        }
        1 => {
            h3(c, &mut y, w::STATUS);
            y += 12.0 - 4.0;
            // Deviation: no third cell with the version (launcher.ts health('h-version', ...)): the launcher shows
            // no version.
            let cw = (wd - 10.0) / 2.0;
            let cells = [
                (w::GAME_DATA, s.data.0, s.data.1.as_str()),
                (w::OPEN_BETA, s.beta_health.0, s.beta_health.1.as_str()),
            ];
            let ch = 10.0 + 19.6 + 2.0 + 21.75 + 10.0 + 2.0;
            for (k, (label, t, text)) in cells.iter().enumerate() {
                let cx = x + k as f32 * (cw + 10.0);
                c.framed([cx, y, cw, ch], Fill::Solid(rgba(0, 0, 0, 0.04)), 1.0, LINE, RADIUS);
                c.text(Face::Body, 13.5, cx + 13.0, y + 11.0, 19.6, label, DIM);
                let by = y + 11.0 + 19.6 + 2.0;
                let mut bx = cx + 13.0;
                c.dot([bx + 3.5, by + 10.15], 3.5, tone(*t, GOOD));
                bx += 7.0 + 7.0;
                c.text_cut(Face::Semi, 15.0, bx, by, 21.75, text, WHITE, cx + cw - 13.0 - bx);
            }
            y += ch + 10.0;
            if c.button(x, y, w::REBUILD, false, Btn::Plain, !s.can_rebuild || s.busy).0 {
                st.settings = false;
                out.push(Action::Rebuild);
            }
            y += 38.0;
            end(c, &mut y, false);
            h3(c, &mut y, w::INSTALL_LOCATION);
            desc(c, &mut y, w::ROOT_NOTE);
            y += 10.0;
            let mw = c.btn_width(w::MOVE, false, Btn::Plain);
            let ow = c.btn_width(w::OPEN, false, Btn::Ghost);
            let pw = wd - mw - ow - 20.0;
            let ph = path_box(c, [x, y, pw], &s.root, [10.0, 8.0]);
            let by = y + (ph - 38.0) * 0.5;
            if c.button(x + pw + 10.0, by, w::MOVE, false, Btn::Plain, s.busy).0 {
                st.settings = false;
                out.push(Action::MoveRoot);
            }
            if c.button(x + pw + 10.0 + mw + 10.0, by, w::OPEN, false, Btn::Ghost, false).0 {
                out.push(Action::OpenRoot);
            }
            y += ph.max(38.0);
            end(c, &mut y, false);
            h3(c, &mut y, w::BETA_FOLDER);
            desc(c, &mut y, w::BETA_FOLDER_DESC);
            y += 10.0;
            let cw2 = c.btn_width(w::CHANGE, false, Btn::Plain);
            let pw = wd - cw2 - 10.0;
            let ph = path_box(c, [x, y, pw], s.beta.as_deref().unwrap_or(w::NOT_CHOSEN), [10.0, 8.0]);
            if c.button(x + pw + 10.0, y + (ph - 38.0) * 0.5, w::CHANGE, false, Btn::Plain, s.busy).0 {
                st.settings = false;
                out.push(Action::ChangeBeta);
            }
        }
        ONLINE_TAB => online_pane(c, &s.online, st, [x, y, wd, r[1] + r[3] - 16.0 - y], out),
        // Deviation: no line with the version and the graphics card above these.
        _ => {
            h3(c, &mut y, w::PROJECT);
            desc(c, &mut y, w::PROJECT_DESC);
            end(c, &mut y, false);
            h3(c, &mut y, w::DISCLAIMER);
            desc(c, &mut y, w::DISCLAIMER_DESC);
            // (the fork's own) the game's play time, a section like the others
            if let Some(secs) = s.played {
                end(c, &mut y, false);
                h3(c, &mut y, w::PLAY_TIME);
                desc(c, &mut y, &w::hours_played(secs));
            }
        }
    }
    if c.pointer.click && !c.hover(r) {
        st.settings = false;
    }
}
