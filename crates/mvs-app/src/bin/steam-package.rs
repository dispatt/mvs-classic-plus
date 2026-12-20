//! (the fork's own) Makes the Steam package (`steam.mvs`) from Valve's steam_api64.dll, which the launcher's Mods page
//! installs (`launcher::packages`). The DLL is Valve's: the package is shared by hand, never put in the repo or a
//! release (third_party/steam/README.md).
//!
//!   steam-package <steam_api64.dll> [--version 1.62] [--out steam.mvs]

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut dll = None;
    let mut version = "1.62".to_owned();
    let mut out = PathBuf::from("steam.mvs");
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--version" => version = it.next().unwrap_or_default(),
            "--out" => out = it.next().map(PathBuf::from).unwrap_or_default(),
            _ if dll.is_none() && !a.starts_with("--") => dll = Some(PathBuf::from(a)),
            _ => {
                eprintln!("steam-package: {a}?");
                return ExitCode::from(2);
            }
        }
    }
    let Some(dll) = dll else {
        eprintln!("steam-package <steam_api64.dll> [--version 1.62] [--out steam.mvs]");
        return ExitCode::from(2);
    };
    match mvs_app::launcher::packages::make_steam(&dll, &version, &out) {
        Ok(()) => {
            println!("{}", out.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("steam-package: {e}");
            ExitCode::FAILURE
        }
    }
}
