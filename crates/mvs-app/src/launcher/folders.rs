//! Where the launcher keeps each kind of mod, under the data folder. (The fork's own: pak and cosmetics mods stay in
//! `mods`, so nothing is moved on update.)

#[cfg(feature = "custom-fighters")]
pub(crate) const FIGHTERS: &str = if cfg!(windows) { r"mods\fighters" } else { "mods/fighters" };
