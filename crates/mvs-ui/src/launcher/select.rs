//! (the fork's own) Text the player selects and copies: a press on a line of text (not on a control) and a drag
//! select from there to the pointer, lines in the order they were drawn, as a web page's text selects. The frame's
//! lines (`draw::TextRun`) are read at its end; the selection is kept as its two page points and found again on
//! each frame's lines, so it follows the text while the page stays as it is. Ctrl+C copies it (`PageState::frame`),
//! Ctrl+A selects every line the pointer can reach.

use super::draw::TextRun;

/// The selection's two ends, page pixels: where the press was, and where the pointer is (or was let go). `all`:
/// Ctrl+A's, every line that is not under an overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Selection {
    pub anchor: [f32; 2],
    pub head: [f32; 2],
    /// The button is still down since the press: the head follows the pointer.
    pub dragging: bool,
    pub all: bool,
}

/// A part of the selection: the run (its index in the frame's lines) and its chars `from..to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub run: usize,
    pub from: usize,
    pub to: usize,
}

/// The run's box as shown: its line box cut by its clip (None: clipped away).
pub fn shown(r: &TextRun) -> Option<[f32; 4]> {
    let [x, y, w, h] = r.rect;
    let [cx0, cy0, cx1, cy1] = r.clip;
    let (x0, y0, x1, y1) = (x.max(cx0), y.max(cy0), (x + w).min(cx1), (y + h).min(cy1));
    (x1 > x0 && y1 > y0).then_some([x0, y0, x1 - x0, y1 - y0])
}

fn selectable(r: &TextRun) -> bool {
    !r.blocked && !r.text.trim().is_empty() && shown(r).is_some()
}

/// The last drawn selectable line under `p` (the one on top).
pub fn hit(runs: &[TextRun], p: [f32; 2]) -> Option<usize> {
    runs.iter().enumerate().rev().find_map(|(i, r)| {
        let [x, y, w, h] = shown(r).filter(|_| selectable(r))?;
        (p[0] >= x && p[0] < x + w && p[1] >= y && p[1] < y + h).then_some(i)
    })
}

/// The selectable line nearest `p` (its box's distance; the later on a tie).
fn nearest(runs: &[TextRun], p: [f32; 2]) -> Option<usize> {
    let mut best: Option<(f32, usize)> = None;
    for (i, r) in runs.iter().enumerate() {
        let Some([x, y, w, h]) = shown(r).filter(|_| selectable(r)) else { continue };
        let dx = (x - p[0]).max(p[0] - (x + w)).max(0.0);
        let dy = (y - p[1]).max(p[1] - (y + h)).max(0.0);
        let d = dx * dx + dy * dy;
        if best.is_none_or(|(b, _)| d <= b) {
            best = Some((d, i));
        }
    }
    best.map(|(_, i)| i)
}

/// The char boundary of `r` nearest the page x `x`: `width(r, n)` the width of its first n chars.
fn char_at(r: &TextRun, x: f32, width: &mut dyn FnMut(&TextRun, usize) -> f32) -> usize {
    let n = r.text.chars().count();
    let dx = x - r.rect[0];
    if dx <= 0.0 {
        return 0;
    }
    let mut prev = 0.0;
    for k in 1..=n {
        let w = width(r, k);
        if dx < w {
            return if dx - prev < w - dx { k - 1 } else { k };
        }
        prev = w;
    }
    n
}

/// The selection's parts on this frame's lines, in their order, and its text (the lines of one row joined by a
/// space, the rows by line breaks). Empty when its press found no line or it holds no char.
pub fn resolve(runs: &[TextRun], s: &Selection, width: &mut dyn FnMut(&TextRun, usize) -> f32) -> (Vec<Part>, String) {
    let ends = if s.all {
        let first = runs.iter().position(selectable);
        let last = runs.iter().rposition(selectable);
        first.zip(last).map(|(a, b)| ((a, 0), (b, runs[b].text.chars().count())))
    } else {
        hit(runs, s.anchor).zip(hit(runs, s.head).or_else(|| nearest(runs, s.head))).map(|(a, h)| {
            let mut a = (a, char_at(&runs[a], s.anchor[0], width));
            let mut h = (h, char_at(&runs[h], s.head[0], width));
            if h < a {
                std::mem::swap(&mut a, &mut h);
            }
            (a, h)
        })
    };
    let Some(((a, ca), (h, ch))) = ends else { return (Vec::new(), String::new()) };
    let mut parts = Vec::new();
    let mut text = String::new();
    let mut last_y: Option<f32> = None;
    for (i, r) in runs.iter().enumerate().take(h + 1).skip(a) {
        if !selectable(r) {
            continue;
        }
        let n = r.text.chars().count();
        let from = if i == a { ca } else { 0 };
        let to = if i == h { ch } else { n };
        if from >= to {
            continue;
        }
        if let Some(y) = last_y {
            text.push(if (r.rect[1] - y).abs() < 1.0 { ' ' } else { '\n' });
        }
        last_y = Some(r.rect[1]);
        text.extend(r.text.chars().skip(from).take(to - from));
        parts.push(Part { run: i, from, to });
    }
    (parts, text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::fonts::Face;

    fn run(text: &str, x: f32, y: f32) -> TextRun {
        TextRun {
            face: Face::Body,
            px: 10.0,
            spacing: 0.0,
            rect: [x, y, 10.0 * text.chars().count() as f32, 14.0],
            clip: [-1e6, -1e6, 1e6, 1e6],
            text: text.to_owned(),
            blocked: false,
        }
    }

    /// Every char 10 px wide.
    fn width(_: &TextRun, n: usize) -> f32 {
        10.0 * n as f32
    }

    #[test]
    fn a_drag_selects_from_its_press_to_the_pointer_across_lines() {
        let runs = [run("About", 0.0, 0.0), run("Hours played", 0.0, 20.0), run("12.5", 200.0, 20.0)];
        let s = Selection { anchor: [21.0, 5.0], head: [228.0, 25.0], dragging: false, all: false };
        let (parts, text) = resolve(&runs, &s, &mut width);
        assert_eq!(text, "out\nHours played 12.");
        assert_eq!(parts.len(), 3);
        // (dragged backwards: the same)
        let back = Selection { anchor: s.head, head: s.anchor, ..s };
        assert_eq!(resolve(&runs, &back, &mut width).1, text);
    }

    #[test]
    fn a_press_off_the_text_or_under_an_overlay_selects_nothing() {
        let mut under = run("Home", 0.0, 0.0);
        under.blocked = true;
        let runs = [under, run("Settings", 0.0, 40.0)];
        let s = Selection { anchor: [5.0, 5.0], head: [60.0, 45.0], dragging: false, all: false };
        assert_eq!(resolve(&runs, &s, &mut width).1, "");
        let off = Selection { anchor: [500.0, 500.0], ..s };
        assert_eq!(resolve(&runs, &off, &mut width).1, "");
        let all = Selection { all: true, ..s };
        assert_eq!(resolve(&runs, &all, &mut width).1, "Settings");
    }
}
