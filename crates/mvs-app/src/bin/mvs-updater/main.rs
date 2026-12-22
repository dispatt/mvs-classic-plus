//! (the fork's own) The updater: brings the launcher and the game in a folder to the newest release of MVS Classic+,
//! with both closed. The player's `data\` is never touched. It updates the folder it is in, else the one the player
//! chooses.
//!
//! mvs-updater [--folder <dir>] [--feed <url>] [--from-launcher | --now | --check]
//!   `--folder`: the folder to update
//!   `--feed`: another list of releases in the GitHub API's shape (a test's own, or the launcher's)
//!   `--from-launcher`: the launcher's UPDATE opened it: the player is not asked again, and the launcher is given a
//!   moment to close
//!   `--now`: no window, a line a step on stdout; `--check`: the same, but only says whether a release is out
//!   (exit 0 updated, or a release is out; 3 none is; 1 failed; 2 usage)
//! mvs-updater --version   (prints `mvs-updater <version>` and leaves)

// a desktop program: no console window of its own (mvs_app::console)
#![windows_subsystem = "windows"]

use std::process::ExitCode;

#[cfg(windows)]
mod dialog;
#[cfg(windows)]
mod window;

const USAGE: &str =
    "mvs-updater [--folder <dir>] [--feed <url>] [--from-launcher | --now | --check]\nmvs-updater --version";

/// What the arguments ask for.
#[cfg_attr(not(windows), allow(dead_code))]
struct Options {
    folder: Option<std::path::PathBuf>,
    feed: String,
    from_launcher: bool,
    now: bool,
    check: bool,
}

fn parse(mut it: impl Iterator<Item = String>) -> Result<Options, String> {
    let feed = mvs_release::PLUS_RELEASES.to_owned();
    let mut o = Options { folder: None, feed, from_launcher: false, now: false, check: false };
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--folder" => {
                let dir = it.next().ok_or("--folder: no value")?;
                o.folder = Some(std::path::absolute(&dir).map_err(|e| format!("--folder: {e}"))?);
            }
            "--feed" => o.feed = it.next().ok_or("--feed: no value")?,
            "--from-launcher" => o.from_launcher = true,
            "--now" => o.now = true,
            "--check" => o.check = true,
            _ => return Err(format!("{arg}: not an option")),
        }
    }
    Ok(o)
}

fn main() -> ExitCode {
    mvs_app::console::attach_parent();
    match std::env::args().nth(1).as_deref() {
        Some("--version") => {
            println!("mvs-updater {}", mvs_version::VERSION);
            return ExitCode::SUCCESS;
        }
        Some("--help") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    match parse(std::env::args().skip(1)) {
        Ok(o) => ExitCode::from(run(&o)),
        Err(e) => {
            eprintln!("mvs-updater: {e}\nusage: {USAGE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(windows)]
fn run(o: &Options) -> u8 {
    // (two at once would clear each other's download)
    let Some(_one) = window::OneAtATime::take() else {
        if !o.now && !o.check {
            window::already_open();
        }
        println!("updater: failed: another one is open");
        return mvs_app::update::UPDATE_FAILED;
    };
    if o.now || o.check { now(o) } else { window::run(o) }
}

#[cfg(not(windows))]
fn run(_: &Options) -> u8 {
    println!("updater: failed: {}", mvs_app::update::UpdateError::ByHand);
    mvs_app::update::UPDATE_FAILED
}

/// `--now` and `--check`: a line a step.
#[cfg(windows)]
fn now(o: &Options) -> u8 {
    use mvs_app::update::{UPDATE_FAILED, UPDATE_NONE, UpdateError, standalone as s};
    let say = |line: &str| println!("updater: {line}");
    let Some(root) = o.folder.clone().or_else(window::own_folder).and_then(|d| s::install_at(&d)) else {
        say("failed: no MVS Classic+ in that folder");
        return UPDATE_FAILED;
    };
    let steps = || -> Result<u8, UpdateError> {
        let version = s::installed(&root);
        say(&format!("{} holds {}", root.display(), version.as_deref().unwrap_or("no whole release")));
        let Some(r) = s::newest(&o.feed, version.as_deref())? else {
            say("no newer release");
            return Ok(UPDATE_NONE);
        };
        say(&format!("{} is out", r.version));
        if o.check {
            return Ok(0);
        }
        // (before the download, which an open launcher clears, and before the copy)
        let open = || {
            let open = s::running(&root);
            if !open.is_empty() {
                say(&format!("failed: still running: {}", open.join(", ")));
            }
            !open.is_empty()
        };
        if open() {
            return Ok(UPDATE_FAILED);
        }
        let staged = s::download(&root, &r, |_| {})?;
        say("downloaded");
        if open() {
            return Ok(UPDATE_FAILED);
        }
        s::install(&root, &staged)?;
        say(&format!("updated to {}", r.version));
        Ok(0)
    };
    steps().unwrap_or_else(|e| {
        say(&format!("failed: {e}"));
        UPDATE_FAILED
    })
}
