//! (the fork's own) The updater's program's work, its window apart: which release a folder holds, whether its programs
//! run, the fork's newest release ([`mvs_release::PLUS_RELEASES`]), and that release copied over the folder. The
//! download and the copy are the launcher's updater's own ([`super::stage`], [`super::finish`]): `data\` and the files
//! the player added are left alone, and a copy that fails is undone.

use std::path::{Path, PathBuf};

use mvs_release::{GAME_DIR, GAME_EXE, LAUNCHER_EXE, RELEASE_FILES, Release, plus_version};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{HSTRING, PWSTR, w as wide};

use super::{Place, UpdateError, finish, stage};

/// The folder of the release that `dir` is, or is the game folder of; None when it is neither.
pub fn install_at(dir: &Path) -> Option<PathBuf> {
    let holds = |d: &Path| d.join(LAUNCHER_EXE).is_file() || d.join(GAME_DIR).join(GAME_EXE).is_file();
    if holds(dir) {
        return Some(dir.to_path_buf());
    }
    let up = dir.parent().filter(|_| dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case(GAME_DIR)))?;
    holds(up).then(|| up.to_path_buf())
}

/// The version in program `exe`'s Windows resources, its suffix included; None when it has none.
fn version_in(exe: &Path) -> Option<String> {
    let file = HSTRING::from(exe);
    // SAFETY: the buffer is the size the call before asked for and outlives the text read out of it.
    unsafe {
        let size = GetFileVersionInfoSizeW(&file, None);
        let mut block = vec![0u8; usize::try_from(size).ok().filter(|n| *n > 0)?];
        GetFileVersionInfoW(&file, None, size, block.as_mut_ptr().cast()).ok()?;
        let (mut text, mut len) = (std::ptr::null_mut(), 0u32);
        // (the language and code page mvs-app's build.rs writes)
        let key = wide!("\\StringFileInfo\\040904B0\\ProductVersion");
        if !VerQueryValueW(block.as_ptr().cast(), key, &mut text, &mut len).as_bool() || text.is_null() {
            return None;
        }
        let units: Vec<u16> =
            (0..len as usize).map(|k| text.cast::<u16>().add(k).read_unaligned()).take_while(|c| *c != 0).collect();
        Some(String::from_utf16_lossy(&units))
    }
}

/// The version of the release in `root`: the earlier of its two programs', so a folder with one of them out of date is
/// brought up to date. None when a program is missing or names no version.
pub fn installed(root: &Path) -> Option<String> {
    let launcher = version_in(&root.join(LAUNCHER_EXE))?;
    let game = version_in(&root.join(GAME_DIR).join(GAME_EXE))?;
    Some(if plus_version(&game) < plus_version(&launcher) { game } else { launcher })
}

/// The program of process `pid`; None for one that ended or may not be asked.
fn program_of(pid: u32) -> Option<PathBuf> {
    // SAFETY: a handle opened and closed here; the buffer outlives the call that fills it.
    unsafe {
        let h: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut name = vec![0u16; 32 * 1024];
        let mut len = name.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&name[..len as usize])))
    }
}

/// The names of `root`'s programs that run (the launcher, the game), each once. Another program under the folder, a
/// relay of the player's say, is not the release's and is left out.
pub fn running(root: &Path) -> Vec<&'static str> {
    let mut pids = vec![0u32; 16 * 1024];
    let mut bytes = 0u32;
    // SAFETY: the buffer outlives the call, which is told its size.
    if unsafe { EnumProcesses(pids.as_mut_ptr(), (pids.len() * 4) as u32, &mut bytes) }.is_err() {
        return Vec::new();
    }
    pids.truncate(bytes as usize / 4);
    let programs = [(LAUNCHER_EXE, root.join(LAUNCHER_EXE)), (GAME_EXE, root.join(GAME_DIR).join(GAME_EXE))]
        .map(|(name, p)| (name, p.canonicalize()));
    let mut out = Vec::new();
    for at in pids.into_iter().filter_map(program_of).filter_map(|p| p.canonicalize().ok()) {
        for (name, p) in &programs {
            if p.as_ref().is_ok_and(|p| *p == at) && !out.contains(name) {
                out.push(*name);
            }
        }
    }
    out
}

/// The newest release of the feed when it is later than `version` (None: a release that does not read, which any
/// release replaces), else None.
pub fn newest(feed: &str, version: Option<&str>) -> Result<Option<Release>, UpdateError> {
    super::offered(feed, version)
}

/// Downloads release `r` for the folder `root`, checks and unpacks it under `data\update\`; the unpacked folder.
pub fn download(root: &Path, r: &Release, progress: impl FnMut(u32)) -> Result<PathBuf, UpdateError> {
    let place = Place { app_dir: root.to_path_buf(), exe: LAUNCHER_EXE.to_owned() };
    let staged = stage(&place, r, progress)?;
    match missing(&staged) {
        None => Ok(staged),
        Some(file) => Err(UpdateError::NoExe(file)),
    }
}

/// The first file the unpacked release in `staged` lacks of its own list, or the list itself. A launcher clears
/// `data\update\` a moment after it starts, so one opened during the download leaves part of it, which must not be
/// installed.
pub fn missing(staged: &Path) -> Option<String> {
    let Some(files) = finish::listed(staged) else { return Some(format!("{GAME_DIR}/{RELEASE_FILES}")) };
    let programs = [LAUNCHER_EXE.to_owned(), format!("{GAME_DIR}/{GAME_EXE}")];
    programs.into_iter().chain(files).find(|f| !finish::at(staged, f).is_file())
}

/// Copies the unpacked release over `root`, whose programs must have ended ([`running`]); refused when it is not
/// whole ([`missing`]).
pub fn install(root: &Path, staged: &Path) -> Result<(), UpdateError> {
    if let Some(file) = missing(staged) {
        return Err(UpdateError::NoExe(file));
    }
    finish::finish(staged, root, None)
}
