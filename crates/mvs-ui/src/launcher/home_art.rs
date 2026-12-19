//! (the fork's own) Home's pictures baked from the design file by tools/launcher-psd/bake.py: each one's
//! picture and its box on the design's page (x, y, width, height; the design is the page's left 1078 x 658).
//! Written by the script: run it again rather than edit this.

/// A baked picture: its index in `PNGS` and its box.
#[derive(Clone, Copy, Debug)]
pub struct Baked {
    pub png: u32,
    pub r#box: [f32; 4],
}

/// The pictures, each file once.
pub const PNGS: [&[u8]; 16] = [
    include_bytes!("../../launcher/art/home/back-classic.png"),
    include_bytes!("../../launcher/art/home/fighter-classic.png"),
    include_bytes!("../../launcher/art/home/play-base-classic.png"),
    include_bytes!("../../launcher/art/home/play-ledge-classic.png"),
    include_bytes!("../../launcher/art/home/play-face-classic.png"),
    include_bytes!("../../launcher/art/home/mode-base-classic.png"),
    include_bytes!("../../launcher/art/home/mode-ledge-classic.png"),
    include_bytes!("../../launcher/art/home/mode-face-classic.png"),
    include_bytes!("../../launcher/art/home/mode-plus-classic.png"),
    include_bytes!("../../launcher/art/home/more-face-classic.png"),
    include_bytes!("../../launcher/art/home/logo-classic.png"),
    include_bytes!("../../launcher/art/home/classic-classic.png"),
    include_bytes!("../../launcher/art/home/back-plus.png"),
    include_bytes!("../../launcher/art/home/fighter-plus.png"),
    include_bytes!("../../launcher/art/home/mode-plus-plus.png"),
    include_bytes!("../../launcher/art/home/mark-plus.png"),
];

/// The background: its base, gradient and soft-light dots.
pub const BACK_CLASSIC: Baked = Baked { png: 0, r#box: [0.00, 0.00, 1100.00, 660.00] };
/// The fighter at the right.
pub const FIGHTER_CLASSIC: Baked = Baked { png: 1, r#box: [732.40, 83.07, 433.25, 818.78] };
/// PLAY!'s white base and its shadow.
pub const PLAY_BASE: Baked = Baked { png: 2, r#box: [540.67, 453.33, 461.00, 163.33] };
/// PLAY!'s ledge, added to what is under it.
pub const PLAY_LEDGE: Baked = Baked { png: 3, r#box: [560.00, 473.00, 430.00, 126.00] };
/// PLAY!'s face.
pub const PLAY_FACE: Baked = Baked { png: 4, r#box: [569.00, 477.00, 403.00, 110.00] };
/// The mode button's white base.
pub const MODE_BASE: Baked = Baked { png: 5, r#box: [986.00, 477.00, 62.00, 49.00] };
/// The mode button's ledge, added.
pub const MODE_LEDGE: Baked = Baked { png: 6, r#box: [989.00, 480.00, 62.00, 49.00] };
/// The mode button's face.
pub const MODE_FACE: Baked = Baked { png: 7, r#box: [990.00, 480.00, 54.00, 43.00] };
/// The mode button's +.
pub const MODE_PLUS_CLASSIC: Baked = Baked { png: 8, r#box: [1000.67, 485.67, 31.00, 30.33] };
/// The more button's white base.
pub const MORE_BASE: Baked = Baked { png: 5, r#box: [967.00, 539.00, 62.00, 49.00] };
/// The more button's ledge, added.
pub const MORE_LEDGE: Baked = Baked { png: 6, r#box: [970.00, 542.00, 62.00, 49.00] };
/// The more button's face.
pub const MORE_FACE: Baked = Baked { png: 9, r#box: [971.00, 542.00, 54.00, 43.00] };
/// The MultiVersus logo and its shade.
pub const LOGO: Baked = Baked { png: 10, r#box: [49.00, 82.00, 404.00, 112.00] };
/// CLASSIC under the logo.
pub const CLASSIC: Baked = Baked { png: 11, r#box: [331.33, 182.33, 118.00, 32.67] };
/// The background: its base, gradient and soft-light dots.
pub const BACK_PLUS: Baked = Baked { png: 12, r#box: [0.00, 0.00, 1100.00, 660.00] };
/// The fighter at the right.
pub const FIGHTER_PLUS: Baked = Baked { png: 13, r#box: [680.32, 73.62, 596.74, 849.37] };
/// The mode button's +.
pub const MODE_PLUS_PLUS: Baked = Baked { png: 14, r#box: [1000.67, 485.67, 31.00, 30.33] };
/// Classic +'s + after CLASSIC, with its shadow.
pub const MARK_PLUS: Baked = Baked { png: 15, r#box: [414.33, 179.00, 78.67, 79.00] };
