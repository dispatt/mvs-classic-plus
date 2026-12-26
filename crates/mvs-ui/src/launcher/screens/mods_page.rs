//! (the fork's own) The Mods page in Home's place under the title bar: back, the folder's buttons and the kinds'
//! filters at the top; the mods at the left (each its kind's tile, its name, a line and its switch; a look or sound
//! mod dragged up or down to change the order); the one picked in full at the right, with its order, its problems
//! and its files; the apply line at the foot. With no look or sound mod the list says what one is and the three ways
//! to add one.

use super::super::mods::{Applied, GameplayMod, ModKind, ModRow, ModsView};
use super::super::{Action, Drag, Mode, Model, Note, PageState, Tone, words as w};
use super::{Icon, body, icon, tone};
use crate::launcher::draw::*;
use crate::launcher::fonts::Face;
use crate::launcher::paint::{Fill, Rgba, hex, rgba};

/// The pointer moves this far (page pixels) from where it took a row before the row is dragged.
const DRAG_START: f32 = 5.0;
/// A row's height, the space between rows, its kind's tile, its switch and the room the switch stands in.
const ROW_H: f32 = 76.0;
const ROW_GAP: f32 = 8.0;
const TILE: f32 = 50.0;
const TOGGLE: [f32; 2] = [46.0, 26.0];
const TOGGLE_ROOM: f32 = 76.0;
/// A button's height; the panel at the right, its width and its padding; an order arrow.
const BTN_H: f32 = 44.0;
const SIDE_W: f32 = 348.0;
const SIDE_PAD: f32 = 18.0;
const ARROW: f32 = 28.0;

const PAGE_BG: Rgba = hex(0xffffff, 1.0);
const PALE: Rgba = hex(0x151515, 1.0);
const SOFT: Rgba = hex(0x323232, 1.0);
const LABEL: Rgba = hex(0x3f3f3f, 1.0);
const PICKED: Rgba = hex(0x4d4d4d, 1.0);
const AMBER: Rgba = hex(0xb45309, 1.0);

const ICON_BACK: Icon = &[&[[15.0, 5.0], [8.0, 12.0], [15.0, 19.0]]];
/// A head and shoulders: the curves as polylines.
const ICON_CHARACTER: Icon = &[
    &[
        [16.0, 7.0],
        [15.46, 9.0],
        [14.0, 10.46],
        [12.0, 11.0],
        [10.0, 10.46],
        [8.54, 9.0],
        [8.0, 7.0],
        [8.54, 5.0],
        [10.0, 3.54],
        [12.0, 3.0],
        [14.0, 3.54],
        [15.46, 5.0],
        [16.0, 7.0],
    ],
    &[
        [4.0, 21.0],
        [4.57, 18.0],
        [6.2, 15.75],
        [8.75, 14.4],
        [12.0, 14.0],
        [15.25, 14.4],
        [17.8, 15.75],
        [19.43, 18.0],
        [20.0, 21.0],
    ],
];
/// Two blocks, a plus and a bar.
const ICON_FEATURE: Icon = &[
    &[[4.0, 4.0], [11.0, 4.0], [11.0, 11.0], [4.0, 11.0], [4.0, 4.0]],
    &[[13.0, 13.0], [20.0, 13.0], [20.0, 20.0], [13.0, 20.0], [13.0, 13.0]],
    &[[16.5, 4.0], [16.5, 11.0]],
    &[[13.0, 7.5], [20.0, 7.5]],
    &[[4.0, 16.5], [11.0, 16.5]],
];
/// A palette with its paints.
const ICON_LOOK: Icon = &[
    &[
        [12.0, 3.0],
        [7.5, 4.2],
        [4.2, 7.5],
        [3.0, 12.0],
        [4.2, 16.5],
        [7.5, 19.8],
        [12.0, 21.0],
        [13.3, 20.4],
        [13.5, 18.8],
        [13.6, 17.1],
        [15.5, 16.0],
        [18.0, 16.0],
        [20.1, 15.1],
        [21.0, 13.0],
        [20.3, 8.9],
        [16.9, 4.9],
        [12.0, 3.0],
    ],
    &[[8.0, 9.0]],
    &[[13.0, 7.0]],
    &[[7.0, 14.0]],
];

/// The kinds' filters: a kind (None: every mod) and its label.
const KINDS: [(Option<ModKind>, &str); 5] = [
    (None, w::KIND_ALL),
    (Some(ModKind::Character), w::KIND_CHARACTERS),
    (Some(ModKind::Feature), w::KIND_FEATURES),
    (Some(ModKind::Look), w::KIND_LOOKS),
    (Some(ModKind::Cosmetic), w::KIND_COSMETICS),
];

/// A kind's name, its tile's colour and its icon.
fn kind_look(k: ModKind) -> (&'static str, Rgba, Icon) {
    match k {
        ModKind::Character => (w::KIND_CHARACTER, PICKED, ICON_CHARACTER),
        ModKind::Feature => (w::KIND_FEATURE, PICKED, ICON_FEATURE),
        ModKind::Perks => (w::KIND_PERKS, PICKED, ICON_FEATURE),
        ModKind::Look => (w::KIND_LOOKS, PICKED, ICON_LOOK),
        ModKind::Cosmetic => (w::KIND_COSMETICS, PICKED, ICON_LOOK),
        ModKind::Fighter => (w::KIND_CHARACTER, PICKED, ICON_CHARACTER),
    }
}

/// What a row is picked by: a mod's file, or a gameplay mod's name (marked: no file's name holds a NUL).
fn gameplay_key(g: &GameplayMod) -> String {
    format!("\0{}", g.key.as_deref().unwrap_or(&g.name))
}

/// The problems a mod carries, the worst first.
fn marks(r: &ModRow) -> Vec<(Tone, String)> {
    let mut out = Vec::new();
    if let Some(why) = &r.refused {
        out.push((Tone::Bad, why.clone()));
    }
    if !r.failures.is_empty() {
        out.push((Tone::Bad, w::files_failed(r.failures.len())));
    }
    if !r.gameplay.is_empty() {
        out.push((Tone::Warn, w::gameplay_ignored(r.gameplay.len())));
    }
    if !r.left_out.is_empty() {
        out.push((Tone::Warn, w::parts_left_out(r.left_out.len())));
    }
    out.extend(r.clashes.iter().map(|c| (Tone::Warn, c.clone())));
    out
}

/// A button's colours: its face, its edge and its words.
#[derive(Clone, Copy)]
struct Ink {
    face: Rgba,
    edge: Rgba,
    words: Rgba,
}

const NONE: Rgba = rgba(255, 255, 255, 0.0);
// (the fork's own) monochrome: Apply now is the page's one accent; Add mod an outlined button
const ADD: Ink = Ink { face: NONE, edge: rgba(0, 0, 0, 0.28), words: WHITE };
const APPLY: Ink = Ink { face: ACCENT, edge: NONE, words: [1.0; 4] };
const OUTLINE: Ink = Ink { face: NONE, edge: rgba(0, 0, 0, 0.2), words: WHITE };
const REMOVE: Ink = Ink { face: NONE, edge: rgba(220, 38, 38, 0.4), words: hex(0xb42318, 1.0) };
const FILTER: Ink = Ink { face: rgba(0, 0, 0, 0.07), edge: NONE, words: PALE };
const FILTER_ON: Ink = Ink { face: PALE, edge: NONE, words: hex(0xe9e9e9, 1.0) };

fn btn_w(c: &mut Canvas, label: &str) -> f32 {
    c.width(Face::Semi, 14.0, 0.0, label) + 34.0
}

/// A flat button; its click (never when `disabled`: faded).
fn flat(c: &mut Canvas, x: f32, y: f32, label: &str, ink: Ink, disabled: bool) -> bool {
    let r = [x, y, btn_w(c, label), BTN_H];
    if !disabled {
        c.control(r);
    }
    let hover = !disabled && c.hover(r);
    let fade = |mut col: Rgba| {
        col[3] *= if disabled { 0.4 } else { 1.0 };
        col
    };
    c.framed(r, Fill::Solid(fade(ink.face)), if ink.edge[3] > 0.0 { 1.0 } else { 0.0 }, fade(ink.edge), RADIUS);
    if hover {
        c.solid(r, rgba(0, 0, 0, 0.1), RADIUS);
    }
    c.text(Face::Semi, 14.0, x + 17.0, y, BTN_H, label, fade(ink.words));
    hover && c.pointer.click
}

/// The page, while it is open.
pub(super) fn window(c: &mut Canvas, m: &Model, st: &mut PageState, out: &mut Vec<Action>) {
    if !st.mods {
        return;
    }
    let v = &m.mods;
    let r = [24.0, 48.0, c.size[0] - 48.0, c.size[1] - 72.0];
    c.framed(r, Fill::Solid(PAGE_BG), EDGE, [1.0; 4], RADIUS);
    let (x, wd) = (r[0] + 20.0, r[2] - 40.0);
    // Back, the title, the folder's buttons.
    let y = r[1] + 16.0;
    let back = [x, y, BTN_H, BTN_H];
    c.control(back);
    let hover = c.hover(back);
    c.solid(back, rgba(0, 0, 0, if hover { 0.16 } else { 0.08 }), RADIUS);
    icon(c, x + 13.0, y + 13.0, 18.0, 2.5, WHITE, ICON_BACK);
    if hover && c.pointer.click {
        st.mods = false;
        st.mod_open = None;
        st.drag = None;
        return;
    }
    let title = w::MODS.to_uppercase();
    c.text_with(Face::Display, 32.0, 1.0, x + BTN_H + 12.0, y, BTN_H, &title, Fill::Solid(WHITE), None, 1.0);
    let add_x = x + wd - btn_w(c, w::ADD_MOD);
    if flat(c, add_x, y, w::ADD_MOD, ADD, false) {
        out.push(Action::AddMod);
    }
    let open_x = add_x - 12.0 - btn_w(c, w::OPEN_MODS_FOLDER);
    if flat(c, open_x, y, w::OPEN_MODS_FOLDER, OUTLINE, false) {
        out.push(Action::OpenModsFolder);
    }
    // The filters.
    let y = y + BTN_H + 12.0;
    let mut fx = x;
    for (k, label) in KINDS {
        if flat(c, fx, y, label, if st.mods_kind == k { FILTER_ON } else { FILTER }, false) {
            st.mods_kind = k;
            st.mods_scroll = 0.0;
            st.mod_open = None;
            st.drag = None;
        }
        fx += btn_w(c, label) + 6.0;
    }
    // The mods of the kind shown, and the one picked: the first until a row is.
    let kind = st.mods_kind;
    let shown: Vec<&GameplayMod> = v
        .gameplay
        .iter()
        .filter(|g| {
            kind.is_none_or(|k| {
                g.kind == k
                    || (k == ModKind::Feature && g.kind == ModKind::Perks)
                    || (k == ModKind::Character && g.kind == ModKind::Fighter)
            })
        })
        .collect();
    let looks: &[ModRow] = if kind.is_none_or(|k| k == ModKind::Look) { &v.rows } else { &[] };
    let keys = || shown.iter().map(|g| gameplay_key(g)).chain(looks.iter().map(|r| r.file.clone()));
    let picked = st.mod_open.clone().filter(|k| keys().any(|o| o == *k)).or_else(|| keys().next());
    if st.mod_side != picked {
        st.mod_side.clone_from(&picked);
        st.mod_side_scroll = 0.0;
    }
    let top = y + BTN_H + 12.0;
    let h = r[1] + r[3] - 72.0 - top;
    let pane = [x, top, wd - SIDE_W - 16.0, h];
    let mut scroll = st.mods_scroll;
    body(c, pane, &mut scroll, |c, top| {
        let mut y = notes(c, &v.notes, x, pane[2], top);
        #[cfg(feature = "custom-fighters")]
        {
            y = fighter_news(c, &m.fighters, x, pane[2], y, out);
        }
        for g in &shown {
            let key = gameplay_key(g);
            let r = [x, y, pane[2], ROW_H];
            if gameplay_row(c, g, m.home.mode, v.use_mods, r, picked.as_ref() == Some(&key), out) {
                st.mod_open = Some(key);
            }
            y += ROW_H + ROW_GAP;
        }
        if !looks.is_empty() {
            y = list(c, v, st, y, pane, picked.as_deref(), out);
        } else if kind.is_none_or(|k| k == ModKind::Look) {
            y = empty(c, x, pane[2], y + 8.0);
        } else if shown.is_empty() {
            let none = match kind {
                Some(ModKind::Feature) => w::NO_FEATURE_PACKS,
                Some(ModKind::Cosmetic) => w::NO_COSMETICS,
                _ => w::NO_CHARACTERS,
            };
            y += 8.0 + c.para(Face::Body, 15.0, 22.0, x, y + 8.0, pane[2], none, SOFT);
        }
        y - top
    });
    st.mods_scroll = scroll;
    // The picked one in full.
    let side = [x + wd - SIDE_W, top, SIDE_W, h];
    c.solid(side, rgba(0, 0, 0, 0.05), RADIUS);
    if let Some(g) = shown.iter().find(|g| picked.as_ref() == Some(&gameplay_key(g))) {
        #[cfg(feature = "custom-fighters")]
        if g.kind == ModKind::Fighter {
            fighter_side(c, m, g, st, side, out);
        } else {
            gameplay_side(c, g, st, side, out);
        }
        #[cfg(not(feature = "custom-fighters"))]
        gameplay_side(c, g, st, side, out);
    } else if let Some(at) = looks.iter().position(|r| picked.as_ref() == Some(&r.file)) {
        look_side(c, v, at, st, side, out);
    } else {
        c.text(Face::Body, 14.0, side[0] + SIDE_PAD, side[1] + SIDE_PAD, 20.0, w::PICK_ONE, SOFT);
    }
    foot(c, m, [x, r[1] + r[3] - 58.0, wd], out);
}

/// The notes of the last add and of the folder, from `y`; the y after them.
fn notes(c: &mut Canvas, notes: &[Note], x: f32, wd: f32, mut y: f32) -> f32 {
    for n in notes {
        y += c.para(Face::Body, 14.0, 20.0, x, y, wd, &n.text, tone(n.tone, SOFT)) + 6.0;
    }
    if notes.is_empty() { y } else { y + 4.0 }
}

/// With no look or sound mod: what one is, what works and what not, the three ways to add one; the y after it.
fn empty(c: &mut Canvas, x: f32, wd: f32, mut y: f32) -> f32 {
    y += c.para(Face::Body, 14.0, 20.0, x, y, wd, w::MODS_WHAT, PALE) + 8.0;
    y += c.para(Face::Body, 14.0, 20.0, x, y, wd, w::MODS_WORKS, PALE) + 16.0;
    c.text(Face::Semi, 14.0, x, y, 20.0, w::MODS_HOW, WHITE);
    y += 26.0;
    for (k, way) in w::MODS_WAYS.iter().enumerate() {
        c.text(Face::Semi, 14.0, x, y, 20.0, &format!("{}.", k + 1), DIM);
        y += c.para(Face::Body, 14.0, 20.0, x + 22.0, y, wd - 22.0, way, PALE) + 6.0;
    }
    y + 8.0
}

/// A mod's on / off switch at `x`, `y`; its click (never when `locked`: faded).
fn toggle(c: &mut Canvas, x: f32, y: f32, on: bool, locked: bool) -> bool {
    let r = [x, y, TOGGLE[0], TOGGLE[1]];
    if !locked {
        c.control(r);
    }
    let hover = !locked && c.hover(r);
    // (the fork's own) monochrome: (white and orange) on is the orange track with a white knob
    let mut track = if on { ACCENT } else { hex(0xc8c8c8, 1.0) };
    let mut knob = INK;
    if locked {
        track[3] = 0.55;
        knob[3] = 0.6;
    }
    c.solid(r, track, 13.0);
    if hover {
        c.solid(r, rgba(0, 0, 0, 0.12), 13.0);
    }
    let kx = if on { x + TOGGLE[0] - 23.0 } else { x + 3.0 };
    c.solid([kx, y + 3.0, 20.0, 20.0], knob, 10.0);
    hover && c.pointer.click
}

/// Where the switch of the row `r` stands.
fn toggle_at(r: [f32; 4]) -> [f32; 4] {
    let (x, y) = (r[0] + r[2] - TOGGLE_ROOM + (TOGGLE_ROOM - TOGGLE[0]) * 0.5, r[1] + (r[3] - TOGGLE[1]) * 0.5);
    [x, y, TOGGLE[0], TOGGLE[1]]
}

/// A row's frame, its kind's tile, its name and its line.
fn row_face(c: &mut Canvas, r: [f32; 4], kind: ModKind, name: &str, line: (&str, Rgba), picked: bool) {
    let hover = c.hover(r);
    // (the fork's own) monochrome: no box per row, a hairline under each; the picked row lit, the accent at its edge;
    // the kind's icon bare, no tinted tile
    if picked {
        c.solid(r, rgba(0, 0, 0, 0.07), RADIUS);
        let pc = c.p.clip;
        c.clip(Some([r[0], r[1], 3.0, r[3]]));
        c.solid(r, ACCENT, RADIUS);
        c.p.clip = pc;
    } else if hover {
        c.solid(r, rgba(0, 0, 0, 0.04), RADIUS);
    }
    c.hline(r[0] + 12.0, r[1] + r[3] + ROW_GAP * 0.5, r[2] - 24.0, LINE);
    let (_, _, strokes) = kind_look(kind);
    let (tx, ty) = (r[0] + 12.0, r[1] + (r[3] - TILE) * 0.5);
    icon(c, tx + 11.0, ty + 11.0, 28.0, 2.0, if picked { WHITE } else { DIM }, strokes);
    let nx = tx + TILE + 14.0;
    let room = r[0] + r[2] - TOGGLE_ROOM - 8.0 - nx;
    c.text_cut(Face::Semi, 16.0, nx, r[1] + 17.0, 22.0, name, WHITE, room);
    c.text_cut(Face::Body, 13.0, nx, r[1] + 41.0, 18.0, line.0, line.1, room);
}

/// A gameplay mod's row: an installed package's or a cosmetics file's switch (its click sends `TogglePackage` or
/// `ToggleCosmetics`), else a tag that follows the game chosen on Home, as the mod is built into the modded game. The
/// "Use mods" switch (`use_mods`) turns the cosmetics off with the other looks. True when the row was picked.
fn gameplay_row(
    c: &mut Canvas,
    g: &GameplayMod,
    mode: Mode,
    use_mods: bool,
    r: [f32; 4],
    picked: bool,
    out: &mut Vec<Action>,
) -> bool {
    let line = match (&g.refused, g.kind) {
        (Some(why), _) => (why.as_str(), BAD),
        (None, ModKind::Feature) => (w::FEATURE_LINE, SOFT),
        (None, ModKind::Perks) => (w::PERKS_LINE, SOFT),
        (None, ModKind::Cosmetic) => (g.adds.as_str(), SOFT),
        #[cfg(feature = "custom-fighters")]
        (None, ModKind::Fighter) => (w::fighters::TITLE, SOFT),
        (None, _) => (w::CHARACTER_LINE, SOFT),
    };
    row_face(c, r, g.kind, &g.name, line, picked);
    if let Some(key) = &g.key {
        let t = toggle_at(r);
        let cosmetic = g.kind == ModKind::Cosmetic;
        let held = cosmetic && (!use_mods || g.refused.is_some());
        if toggle(c, t[0], t[1], g.on && !held, held) {
            let key = key.clone();
            #[cfg(feature = "custom-fighters")]
            if g.kind == ModKind::Fighter {
                out.push(Action::Fighters(fighter_toggle(&key)));
                return false;
            }
            out.push(if cosmetic { Action::ToggleCosmetics(key) } else { Action::TogglePackage(key) });
            return false;
        }
        return c.clicked(r) && !c.hover(t);
    }
    // (the fork's own) a tag, not a switch: it cannot be turned off
    let t = toggle_at(r);
    let (tag, ink) = if mode == Mode::Modded { (w::BUILT_IN, WHITE) } else { (w::NOT_IN_STANDARD, SOFT) };
    let tw = c.width(Face::Semi, 13.0, 0.0, tag) + 20.0;
    let tr = [t[0] + t[2] - tw, t[1], tw, t[3]];
    c.framed(tr, Fill::Solid(rgba(0, 0, 0, 0.06)), 1.0, rgba(66, 66, 66, 0.22), t[3] * 0.5);
    c.text(Face::Semi, 13.0, tr[0] + 10.0, tr[1], tr[3], tag, ink);
    c.clicked(r)
}

/// A look or sound mod's row; whether its switch was clicked.
fn look_row(c: &mut Canvas, row: &ModRow, r: [f32; 4], picked: bool, all_on: bool) -> bool {
    let problem = marks(row).into_iter().next();
    let line = match &problem {
        Some((t, text)) => (text.as_str(), if *t == Tone::Bad { BAD } else { AMBER }),
        None => (w::KIND_LOOKS, SOFT),
    };
    row_face(c, r, ModKind::Look, &row.name, line, picked);
    let t = toggle_at(r);
    // (with All mods off every switch shows off and waits; each keeps its own choice for when it is back on)
    toggle(c, t[0], t[1], row.on && all_on, !all_on)
}

/// The look and sound mods from `y`: each one's row, the one held by the pointer drawn where the pointer takes it, a
/// gold line where it would land. The y after them.
fn list(
    c: &mut Canvas,
    v: &ModsView,
    st: &mut PageState,
    y: f32,
    pane: [f32; 4],
    picked: Option<&str>,
    out: &mut Vec<Action>,
) -> f32 {
    let (x, wd) = (pane[0], pane[2]);
    let n = v.rows.len();
    let top = |k: usize| y + k as f32 * (ROW_H + ROW_GAP);
    let at = c.pointer.at;
    // The drag: its landing place while held, its move when let go.
    if st.drag.as_ref().is_some_and(|d| d.from >= n || v.rows[d.from].file != d.file) {
        st.drag = None;
    }
    let mut landing = None;
    let mut let_go = false;
    if let Some(d) = st.drag.as_mut() {
        let py = at.map_or(d.y0, |p| p[1]);
        d.moved |= (py - d.y0).abs() > DRAG_START;
        if d.moved {
            let place = (0..n).position(|k| py < top(k) + ROW_H * 0.5);
            let to = place.map_or(n - 1, |k| if k > d.from { k - 1 } else { k });
            landing = Some(to);
            if !c.pointer.down && to != d.from {
                out.push(Action::MoveMod(d.file.clone(), to));
            }
        }
        if !c.pointer.down {
            let_go = d.moved;
            st.drag = None;
        }
    }
    let pressed = c.pointer.down && !st.was_down;
    let held = st.drag.clone();
    for (k, row) in v.rows.iter().enumerate() {
        let r = [x, top(k), wd, ROW_H];
        if held.as_ref().is_some_and(|d| d.moved && d.from == k) {
            // (its place stays as a hollow; the row is drawn over the others after the loop)
            c.framed(r, Fill::Solid(rgba(0, 0, 0, 0.015)), 1.0, LINE, RADIUS);
            continue;
        }
        if look_row(c, row, r, picked == Some(row.file.as_str()), v.use_mods) {
            out.push(Action::ToggleMod(row.file.clone()));
        }
        if pressed && c.hover(r) && !c.hover(toggle_at(r)) {
            st.drag = Some(Drag { file: row.file.clone(), from: k, y0: at.map_or(0.0, |p| p[1]), moved: false });
        }
        if c.clicked(r) && !let_go && held.as_ref().is_none_or(|d| !d.moved) {
            st.mod_open = Some(row.file.clone());
        }
    }
    if let (Some(d), Some(to)) = (held.filter(|d| d.moved), landing) {
        let line_y = if to <= d.from { top(to) - ROW_GAP * 0.5 } else { top(to) + ROW_H + ROW_GAP * 0.5 };
        c.solid([x, line_y - 1.5, wd, 3.0], GOLD, 1.5);
        let r = [x, top(d.from) + at.map_or(0.0, |p| p[1] - d.y0), wd, ROW_H];
        c.shadow([x, r[1] + 10.0, wd, ROW_H], rgba(0, 0, 0, 0.125), 12.0, 24.0);
        c.solid(r, PAGE_BG, RADIUS);
        look_row(c, &v.rows[d.from], r, true, v.use_mods);
    }
    top(n)
}

/// The right panel's head: the mod's name, its kind and what it does; the y after it.
fn side_head(c: &mut Canvas, x: f32, wd: f32, mut y: f32, name: &str, kind: ModKind, about: &str) -> f32 {
    c.text_cut(Face::Semi, 20.0, x, y, 26.0, name, WHITE, wd);
    y += 28.0;
    c.text(Face::Body, 13.0, x, y, 18.0, kind_look(kind).0, SOFT);
    y += 18.0 + 14.0;
    y + c.para(Face::Body, 14.0, 20.0, x, y, wd, about, PALE) + 14.0
}

/// One of the right panel's facts: its label, then its words beside it; the y after it.
fn fact(c: &mut Canvas, x: f32, wd: f32, y: f32, label: &str, text: &str) -> f32 {
    c.text(Face::Body, 13.0, x, y, 18.0, label, LABEL);
    y + c.para(Face::Body, 13.0, 18.0, x + 94.0, y, wd - 94.0, text, WHITE) + 9.0
}

/// The room of the right panel's words, over its Remove button.
fn side_pane(side: [f32; 4]) -> [f32; 4] {
    let p = SIDE_PAD;
    [side[0] + p, side[1] + p, side[2] - 2.0 * p, side[3] - 2.0 * p - BTN_H - 12.0]
}

/// The Remove button at the right panel's foot; its click.
fn remove(c: &mut Canvas, side: [f32; 4], disabled: bool) -> bool {
    flat(c, side[0] + SIDE_PAD, side[1] + side[3] - SIDE_PAD - BTN_H, w::REMOVE_MOD, REMOVE, disabled)
}

fn gameplay_side(c: &mut Canvas, g: &GameplayMod, st: &mut PageState, side: [f32; 4], out: &mut Vec<Action>) {
    let pane = side_pane(side);
    let (x, wd) = (pane[0], pane[2]);
    let mut scroll = st.mod_side_scroll;
    body(c, pane, &mut scroll, |c, top| {
        let about = match g.kind {
            ModKind::Feature => w::FEATURE_ABOUT.to_owned(),
            ModKind::Cosmetic => w::COSMETICS_ABOUT.to_owned(),
            ModKind::Perks => w::PERKS_ABOUT.to_owned(),
            _ => w::character_about(&g.name),
        };
        let mut y = side_head(c, x, wd, top, &g.name, g.kind, &about);
        if g.kind == ModKind::Cosmetic {
            y = match &g.refused {
                Some(why) => y + c.para(Face::Body, 13.0, 18.0, x, y, wd, why, BAD) + 9.0,
                None => fact(c, x, wd, y, w::COSMETICS_ADDS, &g.adds),
            };
            y = fact(c, x, wd, y, w::WORKS_IN, w::WORKS_BOTH);
            y = fact(c, x, wd, y, w::MOD_ONLINE, w::ONLINE_COSMETICS);
            return fact(c, x, wd, y, w::MOD_SIZE, &g.size) - top;
        }
        y = fact(c, x, wd, y, w::WORKS_IN, w::MODE_MODDED);
        y = fact(c, x, wd, y, w::MOD_ONLINE, w::ONLINE_SAME);
        if g.key.is_some() {
            y = fact(c, x, wd, y, w::VERSION, &g.version);
        }
        let switch = match g.key {
            Some(_) if g.kind == ModKind::Perks => w::SWITCH_PERKS,
            Some(_) => w::SWITCH_PACKAGE,
            None => w::SWITCH_BUILT_IN,
        };
        fact(c, x, wd, y, w::MOD_SWITCH, switch) - top
    });
    st.mod_side_scroll = scroll;
    if remove(c, side, g.key.is_none())
        && let Some(key) = &g.key
    {
        let key = key.clone();
        let cosmetic = g.kind == ModKind::Cosmetic;
        out.push(if cosmetic { Action::RemoveCosmetics(key) } else { Action::RemovePackage(key) });
    }
}

#[cfg(feature = "custom-fighters")]
fn fighter_toggle(key: &str) -> crate::launcher::FighterAction {
    use crate::launcher::FighterAction as A;
    key.split_once(':').map_or(A::Master, |(_, id)| A::Toggle(id.to_owned()))
}

/// What the fighter checker says, and its question when an installed fighter has the same id; the y after them.
#[cfg(feature = "custom-fighters")]
fn fighter_news(
    c: &mut Canvas,
    v: &crate::launcher::FighterView,
    x: f32,
    wd: f32,
    mut y: f32,
    out: &mut Vec<Action>,
) -> f32 {
    use crate::launcher::{FighterAction as A, words::fighters as text};
    if !v.note.is_empty() {
        y += c.para(Face::Body, 15.0, 22.0, x, y, wd, &v.note, SOFT) + 8.0;
    }
    if let Some(swap) = &v.replace {
        for (label, fighter) in [(text::INSTALLED, &swap.old), (text::NEW, &swap.new)] {
            y += c.para(Face::Semi, 15.0, 22.0, x, y, wd, &text::named(label, fighter), WHITE);
        }
        y += 6.0;
        if flat(c, x, y, text::REPLACE, APPLY, false) {
            out.push(Action::Fighters(A::Confirm));
        }
        let cancel_x = x + btn_w(c, text::REPLACE) + 8.0;
        if flat(c, cancel_x, y, text::CANCEL, OUTLINE, false) {
            out.push(Action::Fighters(A::Cancel));
        }
        y += BTN_H + ROW_GAP;
    }
    y
}

#[cfg(feature = "custom-fighters")]
fn fighter_side(c: &mut Canvas, m: &Model, g: &GameplayMod, st: &mut PageState, side: [f32; 4], out: &mut Vec<Action>) {
    use crate::launcher::{FighterAction as A, words::fighters as text};
    let key = g.key.clone().unwrap_or_default();
    let row = key.split_once(':').and_then(|(_, id)| m.fighters.rows.iter().find(|r| r.id == id));
    let pane = side_pane(side);
    let (x, wd) = (pane[0], pane[2]);
    let mut scroll = st.mod_side_scroll;
    body(c, pane, &mut scroll, |c, top| {
        let mut y = side_head(c, x, wd, top, &g.name, g.kind, text::WHERE);
        if let Some(r) = row {
            y = fact(c, x, wd, y, w::VERSION, &g.version);
            if !r.creator.is_empty() {
                y = fact(c, x, wd, y, "By", &r.creator);
            }
        } else {
            y += c.para(Face::Body, 13.0, 18.0, x, y, wd, text::TIP, SOFT) + 9.0;
        }
        y - top
    });
    st.mod_side_scroll = scroll;
    let Some(r) = row else { return };
    // (deleting a fighter's files takes a second click)
    let sure = st.delete_fighter.as_deref() == Some(r.id.as_str());
    let label = if sure { text::DELETE } else { w::REMOVE_MOD };
    if flat(c, side[0] + SIDE_PAD, side[1] + side[3] - SIDE_PAD - BTN_H, label, REMOVE, !r.managed) {
        if sure {
            st.delete_fighter = None;
            out.push(Action::Fighters(A::Remove(r.id.clone())));
        } else {
            st.delete_fighter = Some(r.id.clone());
        }
    }
}

/// A small square button with a chevron up or down; its click (never when `disabled`).
fn arrow(c: &mut Canvas, x: f32, y: f32, up: bool, disabled: bool) -> bool {
    let r = [x, y, ARROW, ARROW];
    if !disabled {
        c.control(r);
    }
    let hover = !disabled && c.hover(r);
    c.solid(r, rgba(0, 0, 0, if hover { 0.16 } else { 0.08 }), RADIUS);
    let (cx, cy, k) = (x + ARROW * 0.5, y + ARROW * 0.5, if up { 4.5 } else { -4.5 });
    let col = if disabled { rgba(0, 0, 0, 0.25) } else { WHITE };
    c.path(&[[cx - k, cy + k * 0.5], [cx, cy - k * 0.5], [cx + k, cy + k * 0.5]], 1.8, col);
    hover && c.pointer.click
}

/// The look or sound mod at the list's place `at`: its facts, its order, its problems in full, its files.
fn look_side(c: &mut Canvas, v: &ModsView, at: usize, st: &mut PageState, side: [f32; 4], out: &mut Vec<Action>) {
    let (row, n) = (&v.rows[at], v.rows.len());
    let pane = side_pane(side);
    let (x, wd) = (pane[0], pane[2]);
    let mut scroll = st.mod_side_scroll;
    body(c, pane, &mut scroll, |c, top| {
        let mut y = side_head(c, x, wd, top, &row.name, ModKind::Look, w::LOOK_ABOUT);
        y = fact(c, x, wd, y, w::WORKS_IN, w::WORKS_BOTH);
        y = fact(c, x, wd, y, w::MOD_ONLINE, w::ONLINE_ALONE);
        let changes = match () {
            () if !row.applied => w::NOT_APPLIED,
            () if row.changes.is_empty() => w::MOD_NO_FILES,
            () => row.changes.as_str(),
        };
        y = fact(c, x, wd, y, w::MOD_CHANGES, changes);
        y = fact(c, x, wd, y, w::MOD_SIZE, &row.size);
        if n > 1 {
            c.text(Face::Body, 13.0, x, y, ARROW, w::MOD_ORDER, LABEL);
            if arrow(c, x + 94.0, y, true, at == 0) {
                out.push(Action::MoveMod(row.file.clone(), at - 1));
            }
            if arrow(c, x + 94.0 + ARROW + 6.0, y, false, at + 1 == n) {
                out.push(Action::MoveMod(row.file.clone(), at + 1));
            }
            let place = w::place_of(at + 1, n);
            c.text(Face::Body, 13.0, x + 94.0 + 2.0 * ARROW + 18.0, y, ARROW, &place, WHITE);
            y += ARROW + 8.0;
            y += c.para(Face::Body, 13.0, 18.0, x, y, wd, w::MODS_ORDER, SOFT) + 10.0;
        }
        y = problems(c, row, x, wd, y);
        y = files(c, row, x, wd, y + 4.0);
        for h in [w::MODS_SIG, w::MODS_TEAM_COLOURS] {
            y += c.para(Face::Body, 13.0, 18.0, x, y, wd, h, FAINT) + 6.0;
        }
        y - top
    });
    st.mod_side_scroll = scroll;
    if remove(c, side, v.applied == Applied::Applying) {
        out.push(Action::RemoveMod(row.file.clone()));
    }
}

/// A path's last part.
fn leaf(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The mod's problems in full; the y after them.
fn problems(c: &mut Canvas, row: &ModRow, x: f32, wd: f32, mut y: f32) -> f32 {
    let mut line = |c: &mut Canvas, text: &str, col: Rgba| {
        y += c.para(Face::Body, 13.0, 18.0, x, y, wd, text, col) + 8.0;
    };
    if let Some(why) = &row.refused {
        line(c, why, BAD);
    }
    for f in &row.failures {
        line(c, &format!("{}: {}: {}", leaf(&f.path), f.kind, f.reason), BAD);
    }
    if !row.gameplay.is_empty() {
        line(c, w::MOD_GAMEPLAY, AMBER);
    }
    if row.looks {
        line(c, w::MOD_LOOK_FIELDS, SOFT);
    }
    for l in &row.left_out {
        line(c, &format!("{}: {}", leaf(&l.path), l.reason), AMBER);
    }
    for clash in &row.clashes {
        line(c, clash, AMBER);
    }
    y
}

/// The mod's files: each its name and what it is; the y after them.
fn files(c: &mut Canvas, row: &ModRow, x: f32, wd: f32, mut y: f32) -> f32 {
    c.text(Face::Semi, 13.0, x, y, 18.0, w::MOD_FILES, WHITE);
    y += 22.0;
    if !row.applied || row.files.is_empty() {
        let why = if row.applied { w::MOD_NO_FILES } else { w::MOD_FILES_LATER };
        return y + c.para(Face::Body, 13.0, 18.0, x, y, wd, why, SOFT) + 10.0;
    }
    for (path, part) in &row.files {
        let ignored = row.gameplay.iter().any(|g| g.eq_ignore_ascii_case(path));
        let failed = row.failures.iter().any(|f| f.path.eq_ignore_ascii_case(path));
        let part = if ignored { w::MOD_IGNORED } else { part.as_str() };
        let pw = c.width(Face::Body, 12.0, 0.0, part);
        c.text_cut(Face::Mono, 12.0, x, y, 18.0, leaf(path), if failed { BAD } else { PALE }, wd - pw - 10.0);
        c.text(Face::Body, 12.0, x + wd - pw, y, 18.0, part, if ignored { AMBER } else { FAINT });
        y += 18.0;
    }
    y + 10.0
}

/// The foot in the line `[x, y, width]`: where the mods stand at the left; the All mods switch and, with changes to
/// apply, Apply now (after a failed apply, Play without mods too) at the right.
fn foot(c: &mut Canvas, m: &Model, [x, y, wd]: [f32; 3], out: &mut Vec<Action>) {
    let v = &m.mods;
    // (a cosmetics file counts while it is loaded: on, and with the looks', in both games; the rest in Classic +)
    let counts = |g: &&GameplayMod| match g.kind {
        ModKind::Cosmetic => g.on && v.use_mods && g.refused.is_none(),
        _ => m.home.mode == Mode::Modded,
    };
    let built_in = v.gameplay.iter().filter(counts).count();
    let (text, col) = match &v.applied {
        Applied::Current if v.gameplay.is_empty() && v.rows.is_empty() => (w::MODS_NONE_ON.to_owned(), SOFT),
        Applied::Current => (w::mods_on_of(built_in + v.on, v.gameplay.len() + v.rows.len()), SOFT),
        Applied::Pending => (w::MODS_PENDING.to_owned(), AMBER),
        Applied::Applying => (w::MODS_APPLYING.to_owned(), SOFT),
        Applied::Failed(why) => (w::mods_failed(why), BAD),
    };
    let mut right = x + wd;
    if matches!(v.applied, Applied::Pending | Applied::Failed(_)) {
        right -= btn_w(c, w::APPLY_NOW);
        if flat(c, right, y, w::APPLY_NOW, APPLY, false) {
            out.push(Action::ApplyMods);
        }
        right -= 12.0;
    }
    if matches!(v.applied, Applied::Failed(_)) {
        right -= btn_w(c, w::PLAY_WITHOUT_MODS);
        if flat(c, right, y, w::PLAY_WITHOUT_MODS, OUTLINE, false) {
            out.push(Action::PlayWithoutMods);
        }
        right -= 12.0;
    }
    if !v.rows.is_empty() {
        right -= TOGGLE[0] + 4.0;
        if toggle(c, right, y + (BTN_H - TOGGLE[1]) * 0.5, v.use_mods, false) {
            out.push(Action::ToggleUseMods);
        }
        right -= c.width(Face::Medium, 14.0, 0.0, w::ALL_LOOKS) + 10.0;
        c.text(Face::Medium, 14.0, right, y, BTN_H, w::ALL_LOOKS, WHITE);
        right -= 20.0;
    }
    let lines = c.lines(Face::Body, 14.0, right - x, &text);
    let ty = y + (BTN_H - lines.len().min(2) as f32 * 20.0) * 0.5;
    for (k, l) in lines.iter().take(2).enumerate() {
        c.text(Face::Body, 14.0, x, ty + k as f32 * 20.0, 20.0, l, col);
    }
}
