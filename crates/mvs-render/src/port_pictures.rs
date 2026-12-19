//! (the port's own) Pictures of the port's own screens shipped in the program (`res/`), served by name wherever a
//! brush names a texture, as `port_icons` are: never one of the build's files.

/// The launcher's Mods page with three example mods (`launcher-shots --only mods-list --mods <a folder of
/// "Example mod <n>.pak">`): the mods' news page.
pub const NEWS_MODS: &str = "port_picture_news_mods";

/// (the fork's own) Discord's official white symbol (discord.com/branding, "Discord-Symbol-White.png"), scaled
/// evenly and centred on a clear 128 square the size of the build's `ui_icons_*`, as their brand rules allow: not
/// recoloured, reshaped or edited. The main menu's Discord button.
pub const DISCORD: &str = "port_picture_discord";

/// (the fork's own) The start of the names of pictures read from the player's own files (`Assets::add_file_picture`),
/// not shipped in the program.
pub const FILE_PREFIX: &str = "port_picture_file_";

/// (the fork's own) The title screen's picture, from the `art` folder's `opening.png` (mvs-ui widgets/welcome.rs).
pub const OPENING: &str = "port_picture_file_opening";

/// Whether `name` is a picture read from a file (`FILE_PREFIX`).
pub fn is_from_file(name: &str) -> bool {
    name.starts_with(FILE_PREFIX)
}

/// The PNG of the picture `name`; None for a name that is not the port's.
pub fn png(name: &str) -> Option<&'static [u8]> {
    match name {
        NEWS_MODS => Some(include_bytes!("../res/news-mods.png")),
        DISCORD => Some(include_bytes!("../res/discord-symbol-white.png")),
        _ => None,
    }
}

/// Whether `name` is one of these pictures.
pub fn is_port_picture(name: &str) -> bool {
    png(name).is_some()
}
