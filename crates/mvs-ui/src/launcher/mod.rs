//! The launcher's screens (app/launcher): its own 2D kit (paint.rs: rectangles, rounded rectangles, gradients,
//! strokes, pictures, text from bundled fonts), the splash, the setup steps, the import's progress, Home with the
//! latest releases' patch notes, and the settings overlay. The app crate keeps the launcher's state (the worker,
//! the settings, the routes) and hands a `Model` each frame; the screens draw it and answer the player's choices as
//! `Action`s.
//!
//! The launcher is a program of its own (`mvs-launcher.exe`) in a frameless window of the page's size: the page
//! draws its title bar (its drag band, the minimise and close buttons) and Home its RUNNING state while the game's
//! program it started runs.
//!
//! Deviation: no game log (the game's program writes its lines to its own console; the Game log tab stays off).

pub mod draw;
pub mod fonts;
mod home_art;
pub mod import_view;
pub mod mode;
pub mod mods;
pub mod notes;
pub mod paint;
mod screens;
mod sky;
pub mod words;

use std::path::PathBuf;

use mvs_render::gpu::{Gpu, Texture};

use self::draw::{Canvas, Pointer, fit};
use self::fonts::Fonts;
use self::paint::Painter;
use crate::Result;

/// The title bar's height, page pixels: the window's drag band. (the fork's own) The design's black bar, 44 high.
pub const TITLE_BAR: f32 = 44.0;
/// A window button's width (.wbtn): Minimize and Close at the bar's right.
pub const WINDOW_BUTTON: f32 = 50.0;
/// The bar's width at its right that does not drag: the window buttons and Home's settings button left of them
/// (.topright's 34 px button, 12 px from them) and the Mods button left of it (4 px from it: its icon, its word
/// and their room, about 80 wide).
pub const TITLE_BAR_KEEP: f32 = 2.0 * WINDOW_BUTTON + 12.0 + 34.0 + 4.0 + 90.0;

/// A line's colour (the page's ok / warn / bad notes and log levels).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Plain,
    Ok,
    Warn,
    Bad,
}

/// A line of text in its tone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub text: String,
    pub tone: Tone,
}

impl Note {
    pub fn new(text: impl Into<String>, tone: Tone) -> Note {
        Note { text: text.into(), tone }
    }
}

/// The screen showing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Splash,
    /// Setup's step 1, the install location.
    Install,
    /// Step 2, the beta's folder.
    Beta,
    /// Step 3, the build.
    Build,
    Home,
}

/// Step 1's facts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstallStep {
    pub root: String,
    /// The free space line (None while it is asked).
    pub space: Option<Note>,
    /// What is wrong with the place.
    pub problem: Option<Note>,
    pub can_continue: bool,
    /// "Back to the default" shows (a chosen root other than the default).
    pub can_default: bool,
    /// Setup was done before: Cancel goes back to Home.
    pub can_cancel: bool,
}

/// A folder of step 2's list (setup.ts SourceCandidate).
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub note: String,
    /// The folder shown (the paks, else the folder looked at).
    pub path: String,
    pub paks: PathBuf,
    /// The open beta with its key: it can be chosen.
    pub usable: bool,
}

/// Step 2's facts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BetaStep {
    /// Why the folder is asked for again (setup lost it).
    pub why: Option<String>,
    /// The folders found (None while they are looked for).
    pub sources: Option<Vec<Source>>,
    pub chosen: Option<PathBuf>,
    /// (the port's own) Why the folder typed or picked was not taken, under the folder box.
    pub problem: Option<Note>,
}

/// A group's line of the build (launcher.ts runGroups).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseState {
    Done,
    Now,
    Wait,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Phase {
    pub name: String,
    pub state: PhaseState,
    /// The kinds done of its kinds ('' when done).
    pub n: String,
}

/// A run's progress as the screens draw it (launcher.ts drawRun).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Build {
    /// The run stopped with this message (setup's step shows it; Home goes back to its state).
    pub stopped: Option<String>,
    /// 0..1.
    pub frac: f64,
    /// The step going on.
    pub now: String,
    /// The line under it (bytes checked, a kind's entries).
    pub count: String,
    pub left: String,
    pub written: String,
    /// "Installing to ...".
    pub place: String,
    pub phases: Vec<Phase>,
    /// The details: time, level, text.
    pub log: Vec<(String, Tone, String)>,
}

/// Home's state (launcher.ts HomeState).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HomeState {
    #[default]
    Ready,
    /// A newer release is out: PLAY updates; the new version starts on Home.
    Update,
    /// The release is being downloaded; the launcher starts again as the new version.
    Updating,
    /// A rebuild runs; the game opens after it.
    Rebuild,
    /// The beta's folder cannot be read.
    Problem,
    /// The game started from PLAY runs: PLAY brings its window forward.
    Running,
    /// (the fork's own) Standard is chosen and the official game is not set up: PLAY waits.
    Unavailable,
}

/// A line of the launcher log.
#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    /// hh:mm:ss.
    pub time: String,
    pub tone: Tone,
    /// A word shown in the level's colour first ('' none: the whole line takes it).
    pub em: String,
    pub text: String,
}

/// Home's facts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HomeView {
    /// (the fork's own) The game PLAY starts.
    pub mode: Mode,
    pub state: HomeState,
    /// The status line: its dot, its bold words, the rest.
    pub status: (Tone, String, String),
    pub problem: String,
    pub can_rebuild: bool,
    /// Updating: the download's line and its percent.
    pub progress_label: String,
    pub percent: f64,
    /// The more menu's "Check for updates": None hidden (a build with no feed), else whether it can be pressed.
    pub check_updates: Option<bool>,
    /// (the port's own) A Test connection runs: PLAY waits for it.
    pub testing: bool,
}

/// The desktop and Start menu shortcuts (bridge.ts ShortcutState).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shortcuts {
    /// Shortcuts can be made (a release's exe; not a dev run).
    pub available: bool,
    pub desktop: bool,
    pub start_menu: bool,
}

/// (the port's own) Where custom games or matchmaking go, as the Online tab's summary says it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    #[default]
    Relay,
    Epic,
    Lan,
    /// A custom game with no connection: a local lobby, this PC's players and bots.
    Local,
    /// The game signs in still.
    SigningIn,
    /// Matchmaking with the relay and Epic both off.
    Off,
    /// Matchmaking with the relay or Epic on, neither signed in.
    SignedOut,
    /// Matchmaking with the relay reached but running another version of the game, and Epic not signed in.
    RelayVersion,
}

/// (the port's own) The Online tab's summary: where custom games and matchmaking go, from the switches while no game
/// runs, else from the game's own net state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OnlineSummary {
    pub custom: Way,
    pub queue: Way,
}

/// (the fork's own) A relay of the player's list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedRelay {
    pub name: String,
    pub address: String,
    /// It is the relay in use.
    pub on: bool,
}

/// The settings' Online tab (launcher.ts drawOnline): the config the program runs on and each backend's line. A
/// `Note` with no text is hidden. The boxes' text is the page's while one has the focus.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OnlineSettingsView {
    /// (the fork's own) The relays the player saved.
    pub saved: Vec<SavedRelay>,
    /// (the port's own) Where custom games and matchmaking go, and a change the running game holds until its lobby
    /// or queue closes.
    pub summary: OnlineSummary,
    pub held: bool,
    /// The relay's address ('' none), kept while its switch is off; the switch.
    pub relay: String,
    pub relay_on: bool,
    /// (the port's own) online.json's relay ('' none: no hint, no "Use default") and where it is hosted ('' not said).
    pub relay_default: String,
    pub relay_region: String,
    /// (the port's own) What the default relay's region means for a far player, under the relay's switch while its
    /// address is the default ('' hidden).
    pub relay_far: String,
    pub eos: bool,
    /// LAN's port; None: LAN is off.
    pub lan: Option<u16>,
    /// The port box's text while it has no focus.
    pub lan_port: String,
    pub direct: bool,
    /// The look at the typed address (launcher.ts relayStatus), and the relay's, Epic's, LAN's and the direct
    /// links' lines.
    pub relay_status: Note,
    /// (the port's own) The look's relay is known with another key than it proved: "Trust new key" under its line.
    pub relay_trust: bool,
    pub relay_now: Note,
    pub epic_now: Note,
    pub lan_now: Note,
    pub direct_now: Note,
    /// The boxes' text is not an address / a port.
    pub relay_bad: bool,
    pub port_bad: bool,
    /// (the port's own) The one line of online play, above the test and the switches: its headline, and what it
    /// means or what to do under it ('' none).
    pub line: Note,
    pub line_detail: String,
    /// The last Test connection's lines (none: not run), and a test under way.
    pub test: Vec<Note>,
    pub testing: bool,
    /// (the port's own) The test's relay is one the player chose, known with another key than it proved: "Trust new
    /// key" under the test's lines.
    pub test_trust: bool,
    /// The Advanced fold (LAN's port and the direct links) is open.
    pub advanced: bool,
}

/// The settings overlay's facts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsView {
    pub online: Box<OnlineSettingsView>,
    pub root: String,
    pub beta: Option<String>,
    pub data: (Tone, String),
    pub beta_health: (Tone, String),
    /// A run goes on: the folders and the rebuild wait.
    pub busy: bool,
    pub can_rebuild: bool,
    pub shortcuts: Shortcuts,
}

pub use mode::{Art, Mode};

/// What the launcher shows this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub screen: Screen,
    pub install: InstallStep,
    pub beta: BetaStep,
    pub build: Build,
    pub home: HomeView,
    pub settings: SettingsView,
    /// The launcher's log lines (kept, not drawn).
    pub log: Vec<LogLine>,
    /// A line at the top about the app's own folder.
    pub app_problem: Option<String>,
    /// The splash waits for the update check.
    pub checking: bool,
    /// (the port's own) The latest releases' notes, the newest first: Home's cards and the notes over it.
    pub notes: Vec<notes::PatchNote>,
    /// (the port's own) The Mods page over Home, and Home's "N mods on".
    pub mods: mods::ModsView,
}

/// The player's choices.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Step 1: the folder picker for the install location.
    PickRoot,
    /// Step 1: the default install location again.
    DefaultRoot,
    /// Step 1's Cancel (setup done before): Home.
    CancelSetup,
    /// Step 1's Continue.
    ToBeta,
    /// Step 2's Back.
    BackToInstall,
    /// Step 2: the folder picker for the beta.
    PickBeta,
    /// Step 2: look for the beta's folders again.
    Detect,
    /// Step 2: a usable folder clicked.
    Choose(PathBuf),
    /// The guide's Steam console button.
    SteamConsole,
    /// The guide's Copy: the depot command to the clipboard.
    CopyDepot,
    /// Step 2's Continue: the build.
    StartBuild,
    /// Step 3's Cancel.
    CancelBuild,
    /// Step 3's Try again.
    Retry,
    /// Step 3's Back to setup.
    BackToSetup,
    /// PLAY (ready: play, through a rebuild when parts are stale; problem: step 2).
    Play,
    /// Home's banner's Locate it.
    Locate,
    /// Rebuild everything (the more menu, the settings).
    Rebuild,
    /// The more menu's "Play without updating" (an update offered).
    PlayNow,
    /// The more menu's "Check for updates".
    CheckUpdates,
    OpenRoot,
    /// The settings opened: the app refreshes its facts.
    SettingsOpened,
    /// The settings' Move: step 1.
    MoveRoot,
    /// The settings' Change: step 2.
    ChangeBeta,
    ShortcutDesktop,
    ShortcutStartMenu,
    /// The relay box's text, RELAY_TYPE_MS after the last key (launcher.ts oninput): looked at, saved when it
    /// answers; an empty box is saved as no relay.
    RelayTyped(String),
    /// Enter in the relay box: saved at once, then looked at.
    RelayEnter(String),
    /// (the fork's own) The player's list of relays: the one at this address used, the address saved under a name,
    /// the one at this address taken off.
    UseRelay(String),
    SaveRelay {
        name: String,
        address: String,
    },
    RemoveRelay(String),
    /// The port box's text, RELAY_TYPE_MS after the last key / on Enter: saved when it is a port.
    PortTyped(String),
    PortEnter(String),
    /// The relay's, Epic's, LAN's and the direct links' switches clicked.
    ToggleRelay,
    ToggleEos,
    ToggleLan,
    ToggleDirect,
    /// (the port's own) Test connection, its Copy (the result as text to the clipboard), and the Advanced fold.
    TestConnection,
    CopyTest,
    ToggleAdvanced,
    /// (the port's own) "Trust new key": the relay in the box or the test's, known with another key than it proved
    /// now, kept with the new one.
    TrustRelay,
    /// (the port's own) A text box's Ctrl+C / Ctrl+X: its text to the clipboard.
    CopyText(String),
    /// (the port's own) Enter in step 1's install box and in step 2's folder box: the folder typed or pasted.
    RootTyped(String),
    BetaTyped(String),
    /// (the port's own) The Mods page opened: the app looks at the folder at once.
    ModsOpened,
    /// The "Use mods" switch, a mod's switch (its file), a mod moved to a place of the list.
    ToggleUseMods,
    ToggleMod(String),
    MoveMod(String, usize),
    OpenModsFolder,
    /// The file picker for a .pak or .zip.
    AddMod,
    ApplyMods,
    /// (the fork's own) Home's switch: the game PLAY starts.
    SetMode(Mode),
    /// (the fork's own) The mod's file taken out of the mods folder, kept beside it.
    RemoveMod(String),
    /// (the fork's own) A package's switch, and the package taken out (its key).
    TogglePackage(String),
    RemovePackage(String),
    /// After an apply failed: the game without the mod layer.
    PlayWithoutMods,
    /// The title bar's buttons (launcher.ts win-min, win-close).
    Minimize,
    Close,
}

/// A text box that has the keyboard: the Online tab's two, and (the port's own) the setup steps' folder boxes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Focus {
    #[default]
    None,
    Relay,
    /// (the fork's own) The name a relay is saved under.
    RelayName,
    Port,
    Root,
    Beta,
}

/// (the fork's own) The longest name of a saved relay.
const RELAY_NAME_MAX: usize = 40;
/// The longest folder path a setup box holds.
const PATH_MAX: usize = 1024;

/// How long after the last key a box's text is looked at (launcher.ts RELAY_TYPE_MS), s.
const TYPE_PAUSE: f64 = 0.6;

/// The overlays and the parts the page keeps between frames.
#[derive(Clone, Debug, Default)]
struct PageState {
    /// (the fork's own) Home's PLAY!, + and more buttons' hover, eased from 0 to 1, and the clock of its last step.
    hover: [(f32, f64); 3],
    guide: bool,
    settings: bool,
    tab: usize,
    menu: bool,
    details: bool,
    /// The body's scroll of each setup step, the log's, the details'.
    scroll: [f32; 3],
    /// (the port's own) The Online tab's scroll (its Advanced fold and test lines open).
    online_scroll: f32,
    copied_at: Option<f64>,
    /// (the port's own) The patch notes over Home: the release shown (its place in the model's notes), its text's
    /// scroll, and when the cards' pictures' fade in started.
    note: Option<usize>,
    note_scroll: f32,
    note_pictures_at: Option<f64>,
    screen: Screen,
    /// The Online tab's boxes: the focus, their text, and the page clock of the last key in each.
    focus: Focus,
    relay_box: String,
    relay_name_box: String,
    port_box: String,
    typed_at: [Option<f64>; 2],
    /// (the port's own) The setup steps' folder boxes: the install location, the beta's folder.
    root_box: String,
    beta_box: String,
    /// The beta step's problem line was scrolled into view (once each time one appears).
    beta_problem_shown: bool,
    /// (the port's own) The Mods page over Home: open, the mod opened in it (its file), the list's scroll, a row
    /// being dragged, the pointer's button last frame (a press starts a drag).
    mods: bool,
    mod_open: Option<String>,
    /// (the fork's own) The mod the Mods page's right panel shows, and its scroll.
    mod_side: Option<String>,
    mod_side_scroll: f32,
    mods_scroll: f32,
    /// (the fork's own) The kind the Mods page shows alone (None: all).
    mods_kind: Option<mods::ModKind>,
    drag: Option<Drag>,
    was_down: bool,
    /// The scroll bar held by the pointer (any pane's).
    bar: Option<draw::Bar>,
    /// (the fork's own) The question before a rebuild shows.
    ask_rebuild: bool,
    /// (the fork's own) The keyboard's focus: its place in last frame's controls (None: the default control), those
    /// controls and the default, whether the ring shows (until the pointer moves), the pointer last frame, and the
    /// screen and overlays the focus was set on (a change starts it again).
    kb: Option<usize>,
    kb_list: Vec<[f32; 4]>,
    kb_default: Option<[f32; 4]>,
    kb_shown: bool,
    kb_last_at: Option<[f32; 2]>,
    kb_on: KbScene,
}

/// (the fork's own) What the keyboard's focus belongs to: the screen, the settings and their tab, the guide, the
/// more menu, the patch notes, the Mods page and the mod opened in it, the Rebuild question.
type KbScene = (Screen, bool, usize, bool, bool, Option<usize>, bool, Option<String>, bool);

/// A mod's row held by the pointer: its file, its place when it was taken, the pointer's y then (page pixels), and
/// whether it moved far enough to be a drag (its release is then no click).
#[derive(Clone, Debug, Default, PartialEq)]
struct Drag {
    file: String,
    from: usize,
    y0: f32,
    moved: bool,
}

impl PageState {
    /// (the fork's own) The relay box's address saved under the name box's name, which is then empty for the next.
    fn save_relay(&mut self, out: &mut Vec<Action>) {
        let address = self.relay_box.trim().to_owned();
        if !address.is_empty() {
            out.push(Action::SaveRelay { name: std::mem::take(&mut self.relay_name_box), address });
        }
    }

    /// The keys typed into the focused box: its text, the pause that looks at it, Enter. The relay box holds 255
    /// characters (maxlength), the port box 5, a folder box PATH_MAX. (the port's own) Ctrl+C copies the box's text,
    /// Ctrl+X copies and empties it, Ctrl+Backspace empties it; a Ctrl+V comes as the clipboard's characters (the
    /// app's).
    fn type_into(&mut self, m: &Model, keys: &[&str], typed: &[char], t: f64, out: &mut Vec<Action>) {
        let online = self.settings && self.tab == screens::ONLINE_TAB;
        let open = match self.focus {
            Focus::None => false,
            Focus::Relay | Focus::RelayName | Focus::Port => online,
            Focus::Root => !self.settings && m.screen == Screen::Install,
            Focus::Beta => !self.settings && m.screen == Screen::Beta,
        };
        if !open {
            self.focus = Focus::None;
            return;
        }
        let (k, max) = match self.focus {
            Focus::Relay => (0, 255),
            Focus::Port => (1, 5),
            Focus::RelayName => (2, RELAY_NAME_MAX),
            _ => (2, PATH_MAX),
        };
        let text = match self.focus {
            Focus::Relay => &mut self.relay_box,
            Focus::Port => &mut self.port_box,
            Focus::RelayName => &mut self.relay_name_box,
            Focus::Root => &mut self.root_box,
            _ => &mut self.beta_box,
        };
        let mut edited = false;
        for ch in typed {
            match *ch {
                // Ctrl+C, Ctrl+X
                '\u{3}' | '\u{18}' if !text.is_empty() => {
                    out.push(Action::CopyText(text.clone()));
                    if *ch == '\u{18}' {
                        text.clear();
                        edited = true;
                    }
                }
                // Ctrl+Backspace (Windows' WM_CHAR 0x7F)
                '\u{7f}' if !text.is_empty() => {
                    text.clear();
                    edited = true;
                }
                c if !c.is_control() && text.chars().count() < max => {
                    text.push(c);
                    edited = true;
                }
                _ => {}
            }
        }
        if keys.contains(&"BackSpace") && !typed.contains(&'\u{7f}') && text.pop().is_some() {
            edited = true;
        }
        let text = text.clone();
        if k == 2 {
            // (a folder box acts on Enter only, then lets the keyboard go: the box shows the folder the launcher took)
            if keys.contains(&"Enter") && self.focus == Focus::RelayName {
                self.focus = Focus::None;
                self.save_relay(out);
            } else if keys.contains(&"Enter") {
                self.focus = Focus::None;
                out.push(if m.screen == Screen::Install { Action::RootTyped(text) } else { Action::BetaTyped(text) });
            }
            return;
        }
        if edited {
            self.typed_at[k] = Some(t);
        }
        if keys.contains(&"Enter") {
            self.typed_at[k] = None;
            out.push(if k == 0 { Action::RelayEnter(text) } else { Action::PortEnter(text) });
        } else if self.typed_at[k].is_some_and(|at| t - at >= TYPE_PAUSE) {
            self.typed_at[k] = None;
            out.push(if k == 0 { Action::RelayTyped(text) } else { Action::PortTyped(text) });
        }
    }
}

/// The painter's slot of the first note picture (the others follow it). (the fork's own) Slot 0 was Home's
/// Treehouse picture, gone with white and orange.
const NOTE_PICTURES: u32 = 1;

/// (the fork's own) The painter's slot of Home's first baked picture (`home_art::PNGS`): after the `art` folder's.
const HOME_ART: u32 = NOTE_PICTURES + notes::PICTURES.len() as u32 + mode::Art::ALL.len() as u32;

/// The launcher's page on the GPU.
pub struct LauncherUi {
    painter: Painter,
    fonts: Fonts,
    stars: [Vec<sky::Star>; 3],
    page: PageState,
}

impl std::fmt::Debug for LauncherUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LauncherUi").finish_non_exhaustive()
    }
}

impl LauncherUi {
    pub fn new(gpu: &Gpu) -> Result<LauncherUi> {
        let mut painter = Painter::new(gpu)?;
        // (the fork's own) Home's pictures baked from the design (its title stands in the wordmark's place too; an
        // `art` folder's logo.png still takes its place)
        for (k, png) in home_art::PNGS.iter().enumerate() {
            if let Ok((w, h, px)) = mvs_render::image::decode_png(png) {
                let t = paint::picture_texture(gpu, w, h, &px)?;
                painter.set_picture(HOME_ART + k as u32, Some(std::sync::Arc::new(t)));
            }
        }
        Ok(LauncherUi { painter, fonts: Fonts::new()?, stars: sky::stars(), page: PageState::default() })
    }

    /// (the fork's own) The design's faces drawn from the game's own font files (`fonts::GAME_FONTS`'s entries read
    /// from the store), in place of the bundled stand-ins; a file that does not read keeps its stand-in.
    pub fn set_game_font(&mut self, face: fonts::Face, bytes: Vec<u8>) {
        if let Err(e) = self.fonts.replace(face, bytes) {
            eprintln!("mvs-launcher: the game's font for {face:?}: {e}");
        }
    }

    /// (the fork's own) A picture of the `art` folder, or none: its stand-in is drawn.
    pub fn set_art(&mut self, art: Art, t: Option<std::sync::Arc<Texture>>) {
        self.painter.set_picture(art.slot(), t);
    }

    /// (the fork's own) The Mods page on one kind alone, or all (a tool's pictures).
    pub fn show_mod_kind(&mut self, kind: Option<mods::ModKind>) {
        self.page.mods_kind = kind;
    }

    /// (the port's own) The note picture `k` (a `PatchNote`'s `picture`), or none: a card without it shows its
    /// plain face.
    pub fn set_note_picture(&mut self, k: usize, t: Option<std::sync::Arc<Texture>>) {
        self.painter.set_picture(NOTE_PICTURES + k as u32, t);
    }

    /// The patch notes opened at the model's note `k` as a click on its card would (a tool's pictures), or closed.
    pub fn open_note(&mut self, k: Option<usize>) {
        self.page.note = k;
        self.page.note_scroll = 0.0;
    }

    /// (the port's own) The Mods page opened over Home (`file`: the mod opened in it), or closed (None): a tool's
    /// pictures, and a file dropped on the window.
    pub fn open_mods(&mut self, open: Option<Option<String>>) {
        self.page.mods = open.is_some();
        self.page.mod_open = open.flatten();
        self.page.mods_scroll = 0.0;
        self.page.drag = None;
        if self.page.mods {
            self.page.settings = false;
            self.page.menu = false;
            self.page.note = None;
        }
    }

    /// Whether the Mods page is open.
    pub fn mods_open(&self) -> bool {
        self.page.mods
    }

    /// The Online tab scrolled `px` down as the wheel would (a tool's pictures; its draw clamps it to the foot).
    pub fn scroll_online(&mut self, px: f32) {
        self.page.online_scroll = px;
    }

    /// An overlay opened as a click would (a tool's pictures of each screen): the guide, the settings at `tab`
    /// (0 General, 1 Game files, 2 Online, 3 About), the more menu, the build's details.
    pub fn open(&mut self, guide: bool, settings: Option<usize>, menu: bool, details: bool) {
        self.page.guide = guide;
        self.page.settings = settings.is_some();
        self.page.tab = settings.unwrap_or(0);
        self.page.menu = menu;
        self.page.details = details;
        self.page.ask_rebuild = false;
    }

    /// (the fork's own) The question before a rebuild opened, as the more menu's Rebuild would (a tool's pictures).
    pub fn ask_rebuild(&mut self) {
        self.page.ask_rebuild = true;
    }

    /// One frame of `m` drawn over `target` at the page's clock `t` (s): the player's choices. `pointer` in the
    /// target's pixels; `keys` the keys that went down (Escape closes the overlays).
    #[allow(clippy::too_many_arguments)] // the frame's inputs: gpu, target, model, pointer, keys, typed, clock
    pub fn frame(
        &mut self,
        gpu: &Gpu,
        target: &Texture,
        m: &Model,
        pointer: Pointer,
        keys: &[&str],
        typed: &[char],
        t: f64,
    ) -> Result<Vec<Action>> {
        let (size, s) = fit([target.desc.size[0], target.desc.size[1]]);
        let mut pointer = Pointer { at: pointer.at.map(|p| [p[0] / s, p[1] / s]), ..pointer };
        if keys.contains(&"Escape") {
            self.page.ask_rebuild = false;
            self.page.settings = false;
            self.page.guide = false;
            self.page.menu = false;
            self.page.note = None;
            self.page.mods = false;
            self.page.mod_open = None;
            self.page.drag = None;
        }
        if self.page.note.is_some_and(|k| k >= m.notes.len()) {
            self.page.note = None;
        }
        if m.screen != self.page.screen {
            if m.screen != Screen::Home {
                self.page.settings = false;
                self.page.menu = false;
                self.page.note = None;
                self.page.mods = false;
                self.page.mod_open = None;
                self.page.drag = None;
            }
            if m.screen != Screen::Beta {
                self.page.guide = false;
            }
            self.page.scroll = [0.0; 3];
            self.page.screen = m.screen;
        }
        let pictures = m.notes.iter().any(|n| self.painter.has_picture(NOTE_PICTURES + n.picture as u32));
        if !pictures {
            self.page.note_pictures_at = None;
        } else if self.page.note_pictures_at.is_none() && m.screen == Screen::Home {
            self.page.note_pictures_at = Some(t);
        }
        self.page.keyboard(m, keys, &mut pointer);
        let mut c = Canvas {
            gpu,
            p: &mut self.painter,
            fonts: &mut self.fonts,
            s,
            size,
            pointer,
            t,
            blocked: false,
            xf: None,
            pressed: pointer.down && !self.page.was_down,
            bar: self.page.bar.take(),
            controls: Default::default(),
            default_control: Default::default(),
        };
        let mut out = Vec::new();
        self.page.type_into(m, keys, typed, t, &mut out);
        screens::page(&mut c, m, &mut self.page, &self.stars, &mut out);
        // (the fork's own) this frame's controls for the next Tab, and the focus ring over everything
        self.page.kb_list = c.controls.take();
        self.page.kb_default = c.default_control.get();
        if self.page.kb.is_some_and(|i| i >= self.page.kb_list.len()) {
            self.page.kb = None;
        }
        let focused = self.page.kb.and_then(|i| self.page.kb_list.get(i).copied()).or(self.page.kb_default);
        if self.page.kb_shown
            && let Some(r) = focused
        {
            c.xf = None;
            c.clip(None);
            c.framed(
                [r[0] - 4.0, r[1] - 4.0, r[2] + 8.0, r[3] + 8.0],
                paint::Fill::Solid(paint::CLEAR),
                2.0,
                draw::GOLD,
                13.0,
            );
        }
        // (a bar let go of is dropped)
        self.page.bar = c.bar.filter(|_| pointer.down);
        self.page.was_down = pointer.down;
        self.painter.draw(gpu, target)?;
        Ok(out)
    }
}

impl PageState {
    /// (the fork's own) The keyboard over the page: Tab and Shift+Tab move the focus through last frame's
    /// controls (and let a text box go), Enter or Space presses the focused control, else the default one (PLAY),
    /// as a click at its centre would. The ring shows from the first such key until the pointer moves.
    fn keyboard(&mut self, m: &Model, keys: &[&str], pointer: &mut Pointer) {
        let st = self;
        let scene =
            (m.screen, st.settings, st.tab, st.guide, st.menu, st.note, st.mods, st.mod_open.clone(), st.ask_rebuild);
        if st.kb_on != scene {
            st.kb_on = scene;
            st.kb = None;
        }
        if pointer.at.is_some() && st.kb_last_at.is_some() && pointer.at != st.kb_last_at {
            st.kb_shown = false;
        }
        st.kb_last_at = pointer.at;
        let n = st.kb_list.len();
        if keys.contains(&"Tab") && n > 0 {
            let at_default = st.kb_default.and_then(|d| st.kb_list.iter().position(|r| *r == d));
            st.kb = Some(match (st.kb.or(at_default), keys.contains(&"Shift")) {
                (None, false) => 0,
                (None, true) => n - 1,
                (Some(i), false) => (i + 1) % n,
                (Some(i), true) => (i + n - 1) % n,
            });
            st.kb_shown = true;
            st.focus = Focus::None;
        }
        if st.focus == Focus::None && (keys.contains(&"Enter") || keys.contains(&"SpaceBar")) {
            let target = st.kb.and_then(|i| st.kb_list.get(i).copied()).or(st.kb_default);
            if let Some(r) = target {
                *pointer =
                    Pointer { at: Some([r[0] + r[2] * 0.5, r[1] + r[3] * 0.5]), down: false, click: true, wheel: 0.0 };
                st.kb_shown = true;
            }
        }
    }
}

/// hh:mm:ss of the local time now (launcher.ts clock).
pub fn clock_now() -> String {
    clock(local_seconds())
}

/// hh:mm:ss of the local time `at` was (a log line's time).
pub fn clock_at(at: std::time::SystemTime) -> String {
    let ago = std::time::SystemTime::now().duration_since(at).map_or(0, |d| d.as_secs());
    clock(local_seconds() + 86_400 - ago % 86_400)
}

/// hh:mm:ss of seconds since midnight.
pub fn clock(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600 % 24, secs / 60 % 60, secs % 60)
}

/// The local time of day, s (the system's local time; UTC when it cannot be read).
#[cfg(windows)]
fn local_seconds() -> u64 {
    // SAFETY: GetLocalTime only reads the clock.
    let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    u64::from(st.wHour) * 3600 + u64::from(st.wMinute) * 60 + u64::from(st.wSecond)
}

/// Linux: the local time of day, s, that `localtime_r` gives for `time(NULL)` (the zone `TZ` names, else
/// `/etc/localtime`); UTC when it cannot be read.
#[cfg(not(windows))]
fn local_seconds() -> u64 {
    // SAFETY: time with a null pointer only returns the clock; localtime_r writes only the tm it is given.
    let local = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        (!libc::localtime_r(&now, &mut tm).is_null()).then_some(tm)
    };
    match local {
        Some(tm) => (tm.tm_hour * 3600 + tm.tm_min * 60 + tm.tm_sec) as u64,
        None => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() % 86_400),
    }
}

#[cfg(test)]
mod page_tests {
    use super::{Action, Focus, Model, PageState, Screen};

    /// (the fork's own) Tab walks last frame's controls from the default one and Shift+Tab walks back; Enter or
    /// Space presses the focused control, else the default, as a click at its centre; a text box keeps Enter; a new
    /// overlay starts the focus again.
    #[test]
    fn the_keyboard_walks_and_presses_the_controls() {
        use super::draw::Pointer;
        let m = Model { screen: Screen::Home, ..Model::default() };
        let mut st = PageState::default();
        let (a, b, c) = ([0.0, 0.0, 10.0, 10.0], [20.0, 0.0, 10.0, 10.0], [40.0, 0.0, 10.0, 20.0]);
        let mut p = Pointer::default();
        st.keyboard(&m, &[], &mut p);
        st.kb_list = vec![a, b, c];
        st.kb_default = Some(b);
        st.keyboard(&m, &["Enter"], &mut p);
        assert_eq!((p.at, p.click), (Some([25.0, 5.0]), true));
        let mut p = Pointer::default();
        st.keyboard(&m, &["Tab"], &mut p);
        assert_eq!(st.kb, Some(2));
        st.keyboard(&m, &["Tab"], &mut p);
        assert_eq!(st.kb, Some(0));
        st.keyboard(&m, &["Tab", "Shift"], &mut p);
        assert_eq!(st.kb, Some(2));
        assert!(!p.click);
        st.keyboard(&m, &["SpaceBar"], &mut p);
        assert_eq!((p.at, p.click), (Some([45.0, 10.0]), true));
        st.focus = Focus::Relay;
        let mut p = Pointer::default();
        st.keyboard(&m, &["Enter"], &mut p);
        assert!(!p.click);
        st.settings = true;
        st.keyboard(&m, &[], &mut p);
        assert_eq!(st.kb, None);
    }

    /// (the fork's own) Clicks on Home's + button and PLAY and on the Mods page, at the places the page draws them.
    #[test]
    fn the_mode_button_and_the_mods_page_take_clicks() {
        use super::draw::Pointer;
        use super::mods::{Applied, GameplayMod, ModKind, ModRow, ModsView};
        use super::{LauncherUi, Mode};
        use mvs_render::gpu::{Gpu, TexDesc, TexKind, TexViews};
        let Ok(gpu) = Gpu::new(None, false) else {
            eprintln!("no GPU: skipped");
            return;
        };
        let target = gpu
            .texture(
                &TexDesc {
                    kind: TexKind::D2,
                    size: [1100, 660, 1],
                    mips: 1,
                    format: mvs_d3d::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM,
                    views: TexViews { rtv: true, srv: true, ..TexViews::default() },
                },
                &[],
            )
            .unwrap();
        let row = |f: &str| ModRow { file: f.into(), name: f.into(), on: true, ..ModRow::default() };
        let mut m = Model { screen: Screen::Home, ..Model::default() };
        m.home.state = super::HomeState::Ready;
        m.mods = ModsView {
            gameplay: vec![GameplayMod { kind: ModKind::Character, name: "Jason".into(), ..GameplayMod::default() }],
            use_mods: true,
            rows: vec![row("a.pak"), row("b.pak")],
            applied: Applied::Pending,
            on: 2,
            ..ModsView::default()
        };
        let mut ui = LauncherUi::new(&gpu).unwrap();
        let mut frame = |at: [f32; 2], down: bool, click: bool| {
            let p = Pointer { at: Some(at), down, click, wheel: 0.0 };
            let out = ui.frame(&gpu, &target, &m, p, &[], &[], 1.0).unwrap();
            (out, ui.mods_open())
        };
        let mut click = |x: f32, y: f32| frame([x, y], false, true);
        click(0.0, 300.0);
        // the + button switches to the other game; PLAY plays
        assert_eq!(click(1017.0, 501.0).0, vec![Action::SetMode(Mode::Standard)]);
        assert_eq!(click(770.0, 530.0).0, vec![Action::Play]);
        assert_eq!(click(930.0, 24.0), (vec![Action::ModsOpened], true));
        // Jason's switch waits; a mod's works, and its row is picked by it
        assert!(click(654.0, 214.0).0.is_empty());
        assert_eq!(click(654.0, 298.0).0, vec![Action::ToggleMod("a.pak".into())]);
        assert!(click(300.0, 382.0).0.is_empty());
        assert_eq!(click(780.0, 524.0).0, vec![Action::RemoveMod("b.pak".into())]);
        assert_eq!(click(1009.0, 600.0).0, vec![Action::ApplyMods]);
        // the second mod dragged over the first
        frame([300.0, 382.0], true, false);
        frame([300.0, 270.0], true, false);
        assert_eq!(frame([300.0, 270.0], false, false).0, vec![Action::MoveMod("b.pak".into(), 0)]);
        // the characters alone: no mod's row under Jason's; then back
        let mut click = |x: f32, y: f32| frame([x, y], false, true);
        click(160.0, 142.0);
        assert!(click(654.0, 298.0).0.is_empty());
        assert_eq!(click(66.0, 86.0), (vec![], false));
        // the Online tab's saved relays: a click down the rows uses the one not in use, one down the crosses takes
        // each off
        let saved = |address: &str, on| super::SavedRelay { name: "A".into(), address: address.into(), on };
        m.settings.online.saved = vec![saved("203.0.113.5", true), saved("198.51.100.7", false)];
        ui.open(false, Some(super::screens::ONLINE_TAB), false, false);
        let mut down = |x: f32| -> Vec<Action> {
            let at = |y: i32| Pointer { at: Some([x, y as f32]), down: false, click: true, wheel: 0.0 };
            let clicks = (12..62).flat_map(|k| ui.frame(&gpu, &target, &m, at(k * 10), &[], &[], 1.0).unwrap());
            let mut out: Vec<Action> = Vec::new();
            for a in clicks.filter(|a| matches!(a, Action::UseRelay(_) | Action::RemoveRelay(_))) {
                if !out.contains(&a) {
                    out.push(a);
                }
            }
            out
        };
        assert_eq!(down(500.0), vec![Action::UseRelay("198.51.100.7".into())]);
        let off = |a: &str| Action::RemoveRelay(a.into());
        assert_eq!(down(950.0), vec![off("203.0.113.5"), off("198.51.100.7")]);
    }

    /// (the fork's own) Enter on a relay's name saves the address typed over it, and empties the name's box.
    #[test]
    fn a_relay_is_saved_under_its_name() {
        let m = Model { screen: Screen::Home, ..Model::default() };
        let mut st =
            PageState { focus: Focus::Relay, settings: true, tab: super::screens::ONLINE_TAB, ..PageState::default() };
        let mut out = Vec::new();
        st.type_into(&m, &[], &"203.0.113.5".chars().collect::<Vec<_>>(), 0.0, &mut out);
        st.focus = Focus::RelayName;
        st.type_into(&m, &["Enter"], &['P', 'C'], 0.1, &mut out);
        let want = Action::SaveRelay { name: "PC".into(), address: "203.0.113.5".into() };
        assert_eq!((out, st.relay_name_box.as_str(), st.focus), (vec![want], "", Focus::None));
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::{Action, Focus, Model, PageState, Screen, local_seconds};

    /// The setup's folder boxes: typed and pasted characters, Ctrl+C / Ctrl+X / Ctrl+Backspace, and Enter that hands
    /// the folder on and lets the keyboard go; a box of another screen takes nothing.
    #[test]
    fn a_folder_box_takes_typing_copy_and_enter() {
        let m = Model { screen: Screen::Install, ..Model::default() };
        let mut st = PageState { focus: Focus::Root, ..PageState::default() };
        let mut out = Vec::new();
        let typed: Vec<char> = "D:\\Games".chars().collect();
        st.type_into(&m, &[], &typed, 0.0, &mut out);
        assert_eq!((st.root_box.as_str(), out.len()), ("D:\\Games", 0));
        st.type_into(&m, &[], &['\u{3}'], 0.0, &mut out);
        assert_eq!(out.pop(), Some(Action::CopyText("D:\\Games".into())));
        assert_eq!(st.root_box, "D:\\Games");
        st.type_into(&m, &[], &['\u{18}'], 0.0, &mut out);
        assert_eq!(out.pop(), Some(Action::CopyText("D:\\Games".into())));
        assert!(st.root_box.is_empty());
        st.type_into(&m, &[], &['E', ':', '\\'], 0.0, &mut out);
        st.type_into(&m, &["BackSpace"], &['\u{7f}'], 0.0, &mut out);
        assert!(st.root_box.is_empty());
        st.type_into(&m, &[], &['F', ':', '\\', 'x'], 0.0, &mut out);
        st.type_into(&m, &["BackSpace"], &[], 0.0, &mut out);
        st.type_into(&m, &["Enter"], &[], 0.0, &mut out);
        assert_eq!(out, vec![Action::RootTyped("F:\\".into())]);
        assert_eq!(st.focus, Focus::None);
        // the beta's box on step 1: dropped
        st.focus = Focus::Beta;
        st.type_into(&m, &["Enter"], &['x'], 0.0, &mut out);
        assert_eq!((st.focus, st.beta_box.as_str(), out.len()), (Focus::None, "", 1));
    }

    /// The offset from UTC, s, of the zone `TZ` names: `UTC` or `Etc/GMT±N` (POSIX signs: `Etc/GMT+5` is UTC-5).
    fn tz_offset() -> i64 {
        let tz = std::env::var("TZ").expect("run with TZ set, e.g. TZ=Etc/GMT+5");
        match tz.as_str() {
            "UTC" | "Etc/UTC" => 0,
            _ => {
                let n = tz.strip_prefix("Etc/GMT").expect("TZ is UTC or Etc/GMT+N / Etc/GMT-N");
                -n.parse::<i64>().expect("TZ's hour offset") * 3600
            }
        }
    }

    /// The UTC time of day, s.
    fn utc_seconds() -> i64 {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
        (now.as_secs() % 86_400) as i64
    }

    // Ignored: it reads the process's TZ, which a test cannot set safely (set_var in a threaded test binary), so it
    // runs on its own with TZ given from outside: `TZ=Etc/GMT+5 <test binary> --ignored local_seconds_follows_tz`.
    #[test]
    #[ignore]
    fn local_seconds_follows_tz() {
        let offset = tz_offset();
        let before = utc_seconds();
        let local = local_seconds() as i64;
        let after = utc_seconds();
        let shifted = |utc: i64| (utc + offset).rem_euclid(86_400);
        assert!(
            local == shifted(before) || local == shifted(after),
            "local {local} s, UTC {before} s shifted by {offset} s is {}",
            shifted(before)
        );
    }
}
