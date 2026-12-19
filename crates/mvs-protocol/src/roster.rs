//! The port's playable characters by key: the id list the server picks from (a pre-match's pick,
//! the queue's bots) and every part of the program names its fighters by.

/// The characters by key, in roster order.
pub const CHARACTERS: [&str; 23] = [
    "shaggy",
    "morty",
    "irongiant",
    "wonderwoman",
    "harley",
    "superman",
    "lebron",
    "arya",
    "batman",
    "creature",
    "blackadam",
    "bugs",
    "rick",
    "taz",
    "steven",
    "garnet",
    "finn",
    "jake",
    "tomandjerry",
    "velma",
    "marvin",
    "stripe",
    "gizmo",
];

/// The character a match falls back on.
pub const DEFAULT_CHARACTER: &str = "shaggy";

/// Fork-only fighters: built by the importer from a local custom-fighter source (`customFighters`), never part of
/// the beta's roster. A store without one's source has no data for it, so a list of fighters to show offers it only
/// when the store has its character data.
pub const CUSTOM_CHARACTERS: [&str; 1] = ["jason"];

/// `key` is a fighter of the port: the beta roster's or a custom one.
pub fn is_character(key: &str) -> bool {
    CHARACTERS.contains(&key) || CUSTOM_CHARACTERS.contains(&key)
}
