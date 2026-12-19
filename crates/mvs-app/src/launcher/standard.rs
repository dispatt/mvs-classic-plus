//! (the fork's own) The official game beside the fork's: its release unzipped into `standard` next to the launcher,
//! played on a store, settings and an `online.json` of its own, so it meets the players of the official game and
//! never reads the fork's characters. And the launcher's choice between the two, kept in its data folder.

use std::path::{Path, PathBuf};

use mvs_ui::launcher::Mode;

use super::game::GameArgs;
use super::setup_os::store_dir;

/// The official release's folder beside the launcher, and its data folder in the data root.
const DIR: &str = "standard";
/// The choice's file in the data folder.
const MODE_FILE: &str = "launcher-mode.json";

/// The official game, ready to start.
#[derive(Clone, Debug)]
pub struct Standard {
    pub args: GameArgs,
    pub store: PathBuf,
}

/// Why the official game cannot start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// No program in its folder.
    Program,
    /// No store of its own.
    Store,
    /// Its store holds the fork's characters, which it does not know.
    Modded,
}

/// The official game for the launcher in `app` on the data root `root`; `fork`: what the fork's game starts with.
pub fn find(app: &Path, root: &Path, fork: &GameArgs) -> Result<Standard, Missing> {
    let dir = app.join(DIR);
    // (a release's layout alone: a build of the fork is never taken for it)
    let exe = dir.join(mvs_release::GAME_DIR).join(mvs_release::PLATFORM_GAME_EXE);
    if !exe.is_file() {
        return Err(Missing::Program);
    }
    let data = root.join(DIR);
    let store = store_dir(&data);
    let held = mvs_store::Store::open(&store).map_err(|_| Missing::Store)?;
    if !crate::online::glue::held_characters(&held).is_empty() {
        return Err(Missing::Modded);
    }
    let args = GameArgs { exe, data: Some(data), online_defaults: mvs_release::online_json(&dir), ..fork.clone() };
    Ok(Standard { args, store })
}

/// The mode played last ([`Mode::Modded`] before a choice).
pub fn mode(data: &Path) -> Mode {
    let text = std::fs::read_to_string(data.join(MODE_FILE)).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    if v["mode"] == "standard" { Mode::Standard } else { Mode::Modded }
}

pub fn save_mode(data: &Path, mode: Mode) -> std::io::Result<()> {
    let name = if mode == Mode::Standard { "standard" } else { "modded" };
    std::fs::create_dir_all(data)?;
    std::fs::write(data.join(MODE_FILE), format!("{{ \"mode\": \"{name}\" }}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mvs-standard-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_mode_is_kept() {
        let d = scratch("mode");
        assert_eq!(mode(&d), Mode::Modded);
        save_mode(&d, Mode::Standard).unwrap();
        assert_eq!(mode(&d), Mode::Standard);
        std::fs::write(d.join(MODE_FILE), "not json").unwrap();
        assert_eq!(mode(&d), Mode::Modded);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_official_game_needs_its_program_then_its_store() {
        let d = scratch("find");
        let fork = GameArgs::default();
        assert_eq!(find(&d, &d, &fork).unwrap_err(), Missing::Program);
        let game = d.join(DIR).join(mvs_release::GAME_DIR);
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join(mvs_release::PLATFORM_GAME_EXE), b"").unwrap();
        assert_eq!(find(&d, &d, &fork).unwrap_err(), Missing::Store);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
