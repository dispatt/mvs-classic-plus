//! The updater's steps as the player sees them.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use mvs_app::launcher::setup_os::pick_folder;
use mvs_app::update::{UPDATE_FAILED, UPDATE_NONE, standalone as s};
use mvs_release::LAUNCHER_EXE;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::w as wide;

use crate::Options;
use crate::dialog::{ask, busy};

/// How long the launcher that opened this updater is waited for.
const LAUNCHER_ENDS: Duration = Duration::from_secs(10);

/// Held while an updater runs.
pub struct OneAtATime(HANDLE);

impl OneAtATime {
    /// None when another updater of this player's holds it.
    pub fn take() -> Option<OneAtATime> {
        // SAFETY: a named mutex made here and closed when this drops; the error is read right after the call.
        unsafe {
            let h = CreateMutexW(None, false, wide!("Local\\MVSC Updater")).ok()?;
            let one = OneAtATime(h);
            (GetLastError() != ERROR_ALREADY_EXISTS).then_some(one)
        }
    }
}

impl Drop for OneAtATime {
    fn drop(&mut self) {
        // SAFETY: the handle `take` made.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub fn already_open() {
    ask("The updater is already open", "", &["Close"]);
}

/// The folder this program is in.
pub fn own_folder() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// The folder to update: the one named, else this program's, else the one the player chooses. None: they closed it.
fn folder(o: &Options) -> Option<PathBuf> {
    if let Some(root) = o.folder.clone().or_else(own_folder).and_then(|d| s::install_at(&d)) {
        return Some(root);
    }
    let mut head = "Where is MVS Classic+?";
    loop {
        ask(head, &format!("Choose the folder that holds {LAUNCHER_EXE}."), &["Choose folder"])?;
        // (a closed picker asks again)
        let Some(dir) = pick_folder(HWND::default(), "Choose the MVS Classic+ folder") else { continue };
        if let Some(root) = s::install_at(&dir) {
            return Some(root);
        }
        head = "MVS Classic+ is not in that folder";
    }
}

fn failed(head: &str, why: &str) -> u8 {
    ask(head, why, &["Close"]);
    UPDATE_FAILED
}

/// Asks until the folder's programs are closed; false when the player gives up.
fn closed(root: &Path) -> bool {
    loop {
        let open = s::running(root);
        if open.is_empty() {
            return true;
        }
        if ask("Close these programs to update", &open.join("\n"), &["Try again", "Cancel"]) != Some(0) {
            return false;
        }
    }
}

/// Gives the launcher that opened this updater a moment to end; one that stays open is asked about later ([`closed`]).
fn wait_closed(root: &Path) {
    let until = Instant::now() + LAUNCHER_ENDS;
    while s::running(root).contains(&LAUNCHER_EXE) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Starts the folder's launcher.
fn open_launcher(root: &Path) -> u8 {
    match Command::new(root.join(LAUNCHER_EXE)).current_dir(root).spawn() {
        Ok(_) => 0,
        Err(e) => failed("The launcher did not start", &e.to_string()),
    }
}

/// The updater with its window; the exit code.
pub fn run(o: &Options) -> u8 {
    let Some(root) = folder(o) else { return UPDATE_NONE };
    let version = s::installed(&root);
    let (feed, have) = (o.feed.clone(), version.clone());
    let closing = o.from_launcher.then(|| root.clone());
    let found = busy("Checking for updates", "", true, move |_| {
        if let Some(root) = closing {
            wait_closed(&root);
        }
        s::newest(&feed, have.as_deref())
    });
    let r = match found {
        None => return UPDATE_NONE,
        Some(Err(e)) => return failed("Could not check for updates", &e.to_string()),
        Some(Ok(None)) => {
            let have = format!("Version {}", version.unwrap_or_default());
            return match ask("You have the newest version", &have, &["Open launcher", "Close"]) {
                Some(0) => open_launcher(&root),
                _ => UPDATE_NONE,
            };
        }
        Some(Ok(Some(r))) => r,
    };
    let have = version.map_or_else(|| "Some of its files are missing.".to_owned(), |v| format!("You have {v}."));
    let text = format!("{have}\n\nYour settings, replays, mods and packages are kept.\n\n{}", root.display());
    // (the launcher's UPDATE already asked)
    if !o.from_launcher && ask(&format!("Version {} is out", r.version), &text, &["Update", "Not now"]) != Some(0) {
        return UPDATE_NONE;
    }

    let head = format!("Downloading {}", r.version);
    let version = r.version.clone();
    let size = format!("{} MB", r.size.div_ceil(1024 * 1024));
    // (a launcher opened meanwhile clears the download: once it is closed, what it cleared is downloaded again)
    let staged = loop {
        if !closed(&root) {
            return UPDATE_NONE;
        }
        let (at, r) = (root.clone(), r.clone());
        match busy(&head, &size, true, move |p| s::download(&at, &r, |pc| p.set(pc))) {
            None => return UPDATE_NONE,
            Some(Err(_)) if !s::running(&root).is_empty() => {}
            Some(Err(e)) => return failed("The download failed. Nothing was changed.", &e.to_string()),
            Some(Ok(dir)) => {
                if !closed(&root) {
                    return UPDATE_NONE;
                }
                if s::missing(&dir).is_none() {
                    break dir;
                }
            }
        }
    };
    let at = root.clone();
    let done = busy(&format!("Installing {version}"), "", false, move |_| s::install(&at, &staged));
    match done {
        Some(Ok(())) => {}
        Some(Err(e)) => return failed("The update failed. Your version was put back.", &e.to_string()),
        None => return failed("The update did not finish", "Run the updater again."),
    }
    if o.from_launcher {
        return open_launcher(&root); // back where the player pressed UPDATE
    }
    match ask(&format!("Updated to {version}"), "", &["Open launcher", "Close"]) {
        Some(0) => open_launcher(&root),
        _ => 0,
    }
}
