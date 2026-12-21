//! (the fork's own) Steam Input's action manifest that makes every pad a plain gamepad. App 480 (Spacewar) ships a
//! Steam Input layout of its own, made of its ship's actions: while it is on, Steam takes the pads and sends the game
//! only those actions, which it never asks for, so the pads read nothing. The manifest given instead names, for each
//! kind of pad, the Steam client's own "Gamepad" template (`controller_<type>_gamepad_joystick.vdf` in its
//! `controller_base/templates`), which passes the pad through as an Xbox pad that the game's XInput reader reads.
//! The templates are copied from the player's Steam install at run time, never shipped (they are Valve's).
//! Unverified: Steam Input's manifest rules for a config with no actions of the game's (the Steamworks pages show no
//! config's contents); the one action set is a legacy one ("legacy_set"), as a gamepad template's preset is.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The templates' folder in the Steam install.
pub const TEMPLATES: &str = "controller_base/templates";
/// The manifest's file name in its folder.
pub const MANIFEST: &str = "mvs_input_manifest.vdf";

/// The pad kinds of an action manifest's `configurations` (the Steamworks action manifest page's list).
pub const TYPES: &[&str] = &[
    "controller_neptune",
    "controller_steamcontroller_gordon",
    "controller_xbox360",
    "controller_xboxone",
    "controller_xboxelite",
    "controller_ps3",
    "controller_ps4",
    "controller_ps5",
    "controller_ps5_edge",
    "controller_switch_pro",
    "controller_switch2_pro",
    "controller_switch_joycon_left",
    "controller_switch_joycon_right",
    "controller_switch_joycon_pair",
    "controller_generic",
];

/// A pad kind's "Gamepad" template's file name.
pub fn template(kind: &str) -> String {
    format!("{kind}_gamepad_joystick.vdf")
}

/// The manifest's text naming `kinds`' templates (beside it).
pub fn manifest_text(kinds: &[&str]) -> String {
    let mut t = String::from("\"Action Manifest\"\n{\n\t\"configurations\"\n\t{\n");
    for k in kinds {
        let _ = write!(
            t,
            "\t\t\"{k}\"\n\t\t{{\n\t\t\t\"0\"\n\t\t\t{{\n\t\t\t\t\"path\"\t\t\"{}\"\n\t\t\t}}\n\t\t}}\n",
            template(k)
        );
    }
    t.push_str(
        "\t}\n\t\"actions\"\n\t{\n\t\t\"Default\"\n\t\t{\n\t\t\t\"title\"\t\t\"#Set_Default\"\n\t\t\t\"legacy_set\"\t\t\"1\"\n\t\t}\n\t}\n\
         \t\"localization\"\n\t{\n\t\t\"english\"\n\t\t{\n\t\t\t\"Set_Default\"\t\t\"Gamepad\"\n\t\t}\n\t}\n}\n",
    );
    t
}

/// Copies each pad kind's template found in `templates` into `dir` and writes the manifest naming them there: its
/// path and how many kinds it names. None found: the reason.
pub fn write_manifest(templates: &Path, dir: &Path) -> Result<(PathBuf, usize), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut kinds = Vec::new();
    for k in TYPES {
        let from = templates.join(template(k));
        if from.is_file() && std::fs::copy(&from, dir.join(template(k))).is_ok() {
            kinds.push(*k);
        }
    }
    if kinds.is_empty() {
        return Err(format!("no gamepad templates in {}", templates.display()));
    }
    let manifest = dir.join(MANIFEST);
    std::fs::write(&manifest, manifest_text(&kinds)).map_err(|e| format!("{}: {e}", manifest.display()))?;
    Ok((manifest, kinds.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_names_the_templates_found_beside_it() {
        let root = std::env::temp_dir().join(format!("mvs-steam-input-{}", std::process::id()));
        let (templates, out) = (root.join("t"), root.join("o"));
        std::fs::create_dir_all(&templates).unwrap();
        assert!(write_manifest(&templates, &out).is_err(), "no templates: no manifest");
        std::fs::write(templates.join("controller_xboxone_gamepad_joystick.vdf"), "x").unwrap();
        std::fs::write(templates.join("controller_ps5_gamepad_joystick.vdf"), "p").unwrap();
        let (m, n) = write_manifest(&templates, &out).unwrap();
        assert_eq!(n, 2);
        let text = std::fs::read_to_string(&m).unwrap();
        assert!(text.contains("\"controller_xboxone\"") && text.contains("\"controller_ps5\""));
        assert!(!text.contains("\"controller_ps4\""));
        assert!(text.contains("\"path\"\t\t\"controller_ps5_gamepad_joystick.vdf\""));
        assert!(text.contains("\"legacy_set\"\t\t\"1\""));
        assert_eq!(std::fs::read_to_string(out.join("controller_ps5_gamepad_joystick.vdf")).unwrap(), "p");
        let _ = std::fs::remove_dir_all(&root);
    }
}
