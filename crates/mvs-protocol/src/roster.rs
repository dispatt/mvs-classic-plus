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

/// (the fork's own) The added characters this game has installed beside [`CHARACTERS`] and [`CUSTOM_CHARACTERS`]
/// (a player's `.mvschar`), which a host core in this process takes. Empty in a relay's program.
static ADDED: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

/// Sets the installed added characters' keys: the ones neither list above holds.
pub fn set_added(keys: impl IntoIterator<Item = String>) {
    let keys = keys.into_iter().filter(|k| !built_in(k)).collect();
    *ADDED.write().unwrap_or_else(std::sync::PoisonError::into_inner) = keys;
}

/// Whether a character is installed that a relay's program does not know.
pub fn any_added() -> bool {
    !ADDED.read().unwrap_or_else(std::sync::PoisonError::into_inner).is_empty()
}

/// `key` is a character every program of this version knows, a relay's too.
pub fn built_in(key: &str) -> bool {
    CHARACTERS.contains(&key) || CUSTOM_CHARACTERS.contains(&key)
}

/// `key` is a fighter of the port: the beta roster's, a custom one, or an added one installed here.
pub fn is_character(key: &str) -> bool {
    built_in(key) || ADDED.read().unwrap_or_else(std::sync::PoisonError::into_inner).iter().any(|k| k == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_added_character_is_one_once_installed() {
        assert!(!is_character("tester") && !any_added());
        set_added(["tester".to_owned(), "jason".to_owned()]);
        assert!(is_character("tester") && any_added() && !built_in("tester"));
        assert!(is_character("jason") && is_character("shaggy") && !is_character("nobody"));
        // (a fighter a relay knows is not an added one)
        set_added(["jason".to_owned()]);
        assert!(!any_added() && is_character("jason"));
        set_added([]);
    }
}
