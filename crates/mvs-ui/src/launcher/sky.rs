//! The launcher's backgrounds and wordmark: the page of the splash, setup and Home (the fork's own: the design's
//! background and title; the night sky, its glows and Home's Treehouse picture are gone), the stars of a fixed seed,
//! the wordmark drawn in type when no picture is there.

use super::draw::Canvas;
use super::fonts::Face;
use super::paint::{Fill, hex, rgba};
use super::{Art, home_art};

/// A star (its place in % of the sky, its size, its twinkle's period and phase).
#[derive(Clone, Copy, Debug)]
// (the fork's own) monochrome draws no stars: they stay for the screens' signatures
#[allow(dead_code)]
pub struct Star {
    x: f32,
    y: f32,
    size: f32,
    dur: f32,
    delay: f32,
}

/// The stars of the splash's sky, setup's and Home's, in the order they are made (one seeded generator).
pub fn stars() -> [Vec<Star>; 3] {
    let mut seed: u32 = 7;
    let mut rnd = move || {
        // mulberry32
        seed = seed.wrapping_add(0x6d2b_79f5);
        let mut t = (seed ^ (seed >> 15)).wrapping_mul(1 | seed);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t))) ^ t;
        f64::from(t ^ (t >> 14)) as f32 / 4_294_967_296.0
    };
    let mut set = |n: usize, height: f32| -> Vec<Star> {
        (0..n)
            .map(|_| {
                let size = 1.0 + rnd() * 1.6;
                let x = rnd() * 100.0;
                let y = rnd() * height;
                let dur = 2.0 + rnd() * 4.0;
                let delay = -rnd() * 6.0;
                Star { x, y, size, dur, delay }
            })
            .collect()
    };
    let splash = set(90, 75.0);
    let setup = set(90, 75.0);
    let home = set(60, 60.0);
    [splash, setup, home]
}

/// The tag over the wordmark.
const TAG: &str = "CLASSIC +";

/// `.bg.simple`: the splash's and the setup's page. (the fork's own) the `art` folder's splash picture in its place.
pub fn simple(c: &mut Canvas, stars: &[Star]) {
    let full = [0.0, 0.0, c.size[0], c.size[1]];
    if c.picture(Art::Splash.slot(), full, 0.0, 1.0, 1.0, None) {
        return;
    }
    let _ = stars;
    plain(c);
}

/// (the fork's own) The page itself: the design's Classic background (its blue, its dots), else the plain light page
/// under a grid of faint dots.
pub fn plain(c: &mut Canvas) {
    let [w, h] = c.size;
    let full = [0.0, 0.0, w, h];
    if c.picture(super::HOME_ART + home_art::BACK_CLASSIC.png, full, 0.0, 1.0, 1.0, None) {
        return;
    }
    let base = c.down(&[(0.0, hex(0xfafafa, 1.0)), (1.0, hex(0xf1f1f1, 1.0))], full);
    c.rect(full, base, 0.0);
    // a light dotted pattern: a dot every 22 px, faint enough to stay under the words
    const GAP: f32 = 22.0;
    let dot = rgba(0, 0, 0, 0.07);
    let mut y = GAP * 0.5;
    while y < h {
        let mut x = GAP * 0.5;
        while x < w {
            c.dot([x, y], 1.1, dot);
            x += GAP;
        }
        y += GAP;
    }
}

/// (the fork's own) The design's title: the white MultiVersus logo with CLASSIC under its right end, as Home has them;
/// its box on the design's page.
const TITLE: [f32; 4] = [49.0, 82.0, 404.0, 133.0];

/// (the fork's own) The logo as large as a wordmark of `size`: the `art` folder's at its own proportions in that
/// room, else the design's title.
pub fn logo_size(c: &Canvas, size: f32) -> Option<[f32; 2]> {
    let [w, h] = match c.p.picture_size(Art::Logo.slot()) {
        Some(s) => s.map(|v| v as f32),
        None => [TITLE[2], TITLE[3]],
    };
    let k = (3.4 * size / w).min(1.25 * size / h);
    Some([w * k, h * k])
}

/// The wordmark: MVS in Barlow 900 italic at `size` with its gradient and ledge, the CLASSIC + tag over its lower right;
/// `x`, `y` its box's top left. Its box's width and height.
/// (the fork's own) The `art` folder's logo in its place when there is one, else the design's title.
pub fn wordmark(c: &mut Canvas, x: f32, y: f32, size: f32) -> [f32; 2] {
    if let Some([lw, lh]) = logo_size(c, size) {
        if c.picture(Art::Logo.slot(), [x, y, lw, lh], 0.0, 1.0, 1.0, None) {
            return [lw, lh];
        }
        let k = lw / TITLE[2];
        for b in [home_art::LOGO, home_art::CLASSIC] {
            let r = [x + (b.r#box[0] - TITLE[0]) * k, y + (b.r#box[1] - TITLE[1]) * k, b.r#box[2] * k, b.r#box[3] * k];
            if !c.baked(super::HOME_ART + b.png, r, 1.0, false) {
                break;
            }
        }
        if c.p.picture_size(super::HOME_ART + home_art::LOGO.png).is_some() {
            return [lw, lh];
        }
    }
    let spacing = -0.02 * size;
    let line = c.fonts.normal(Face::Wordmark, size * c.s) / c.s;
    let tw = c.width(Face::Wordmark, size, spacing, "MVS") + 10.0;
    // (the span's font shorthand sets its line-height to normal: the box is that line's)
    let bh = line;
    let ty = y;
    let (asc, desc) = c.fonts.ascent(Face::Wordmark, size * c.s);
    let base = ty + c.fonts.baseline(Face::Wordmark, size * c.s, line * c.s) / c.s;
    let (top, bottom) = (base - asc / c.s, base + desc / c.s);
    // drop-shadow(0 12px 26px rgba(3,10,40,.52)), drop-shadow(0 3px 0 #964716)
    c.text_with(
        Face::Wordmark,
        size,
        spacing,
        x,
        ty + 12.0,
        line,
        "MVS",
        Fill::Solid(rgba(3, 10, 40, 0.22)),
        None,
        1.0,
    );
    c.text_with(Face::Wordmark, size, spacing, x, ty + 3.0, line, "MVS", Fill::Solid(hex(0x964716, 1.0)), None, 1.0);
    let fill = c.linear(
        &[
            (0.06, hex(0xffeca8, 1.0)),
            (0.40, hex(0xf9c850, 1.0)),
            (0.70, hex(0xf0a030, 1.0)),
            (0.96, hex(0xe27f2c, 1.0)),
        ],
        [x, top],
        [x, bottom],
    );
    c.text_with(Face::Wordmark, size, spacing, x, ty, line, "MVS", fill, None, 1.0);
    // The tag: right -16, bottom -6, skew(-12deg) rotate(-4deg).
    let px = 28.0;
    let tag_spacing = 0.14 * px;
    let tline = c.fonts.normal(Face::Display, px * c.s) / c.s;
    let tw2 = c.width(Face::Display, px, tag_spacing, TAG) + 30.0;
    let th = tline + 1.0;
    let r = [x + tw + 16.0 - tw2, y + bh + 6.0 - th, tw2, th];
    let (sk, rot) = ((-12.0f32).to_radians().tan(), (-4.0f32).to_radians());
    let (cs, sn) = (rot.cos(), rot.sin());
    // skew * rotate (CSS applies the rightmost first)
    let m = [cs + sk * sn, -sn + sk * cs, sn, cs];
    c.xf = Some((m, [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5]));
    c.shadow([r[0], r[1] + 10.0, r[2], r[3]], rgba(3, 10, 40, 0.45), 3.0, 20.0);
    c.solid([r[0], r[1] + 3.0, r[2], r[3]], hex(0x6c0f1c, 1.0), 3.0);
    let f = c.down(&[(0.0, hex(0xe64f5b, 1.0)), (0.55, hex(0xc92a3b, 1.0)), (1.0, hex(0xa91e31, 1.0))], r);
    c.rect(r, f, 3.0);
    c.solid([r[0] + 2.0, r[1], r[2] - 4.0, 1.0], rgba(255, 255, 255, 0.4), 0.0);
    c.text_with(Face::Display, px, tag_spacing, r[0] + 16.0, r[1] + 1.0, tline, TAG, Fill::Solid([1.0; 4]), None, 1.0);
    c.xf = None;
    [tw, bh]
}
