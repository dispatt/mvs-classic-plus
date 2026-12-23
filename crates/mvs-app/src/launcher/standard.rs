//! (the fork's own) The launcher's choice between Classic (`Mode::Standard`: the game as it was released, the same
//! program and store with the added characters and feature packs taken out) and Classic + (`Mode::Modded`), kept in
//! its data folder. Look and sound mods and added skins and taunts change no match, so both have them.

use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;

use mvs_ui::launcher::Mode;

/// The choice's file in the data folder.
const MODE_FILE: &str = "launcher-mode.json";

/// The mode played last ([`Mode::Standard`], Classic, before a choice).
pub fn mode(data: &Path) -> Mode {
    let text = std::fs::read_to_string(data.join(MODE_FILE)).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    if v["mode"] == "modded" { Mode::Modded } else { Mode::Standard }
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
        assert_eq!(mode(&d), Mode::Standard);
        save_mode(&d, Mode::Modded).unwrap();
        assert_eq!(mode(&d), Mode::Modded);
        save_mode(&d, Mode::Standard).unwrap();
        assert_eq!(mode(&d), Mode::Standard);
        std::fs::write(d.join(MODE_FILE), "not json").unwrap();
        assert_eq!(mode(&d), Mode::Standard);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
