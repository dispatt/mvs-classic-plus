//! (the fork's own) The relays the player saved to switch between: a name and an address each, in
//! `saved-relays.json` of the data folder. The launcher's Online tab saves and removes them; the game's relay page
//! (`relay_pick`) only picks one. Which relay is in use stays the settings'.

use std::path::{Path, PathBuf};

use mvs_protocol::relay_wire::parse_address;
use mvs_settings::online::same_address;
use serde_json::{Value, json};

const FILE: &str = "saved-relays.json";
/// The most relays kept.
pub const MOST: usize = 50;
/// The relays a list starts with before the player has one of their own (no file yet): MVS Classic's, beside the
/// release's default (`online.json`'s, listed apart as the default). Taken off, they stay off.
pub const STARTERS: [(&str, &str); 1] = [("MVS Classic", "mvsclassic.online")];

/// A saved relay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub name: String,
    pub address: String,
}

/// The list and its file.
#[derive(Debug, Default)]
pub struct SavedRelays {
    file: PathBuf,
    pub list: Vec<Saved>,
}

impl SavedRelays {
    /// The list of the data folder `data`: an entry that names no address is left out, one that names an address
    /// twice too.
    pub fn read(data: &Path) -> SavedRelays {
        let mut s = SavedRelays { file: data.join(FILE), list: Vec::new() };
        if !s.file.exists() {
            for (name, address) in STARTERS {
                s.put(name, address);
            }
            return s;
        }
        let text = std::fs::read_to_string(&s.file).unwrap_or_default();
        let v: Value = serde_json::from_str(&text).unwrap_or_default();
        for e in v.as_array().into_iter().flatten().take(MOST) {
            let text = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
            if s.place(&text("address")).is_none() {
                s.put(&text("name"), &text("address"));
            }
        }
        s
    }

    fn place(&self, address: &str) -> Option<usize> {
        self.list.iter().position(|r| same_address(&r.address, address))
    }

    /// `address` in the list under `name` (its own name again when `name` is empty and it was saved before; else the
    /// address). False when it is no address or the list is full.
    fn put(&mut self, name: &str, address: &str) -> bool {
        let (name, address) = (name.trim(), address.trim());
        if parse_address(address).is_none() {
            return false;
        }
        if let Some(k) = self.place(address) {
            address.clone_into(&mut self.list[k].address);
            if !name.is_empty() {
                name.clone_into(&mut self.list[k].name);
            }
            return true;
        }
        if self.list.len() >= MOST {
            return false;
        }
        let name = if name.is_empty() { address } else { name };
        self.list.push(Saved { name: name.to_owned(), address: address.to_owned() });
        true
    }

    /// [`Self::put`], written to the file: whether it was taken.
    pub fn save(&mut self, name: &str, address: &str) -> std::io::Result<bool> {
        Ok(self.put(name, address) && self.write().map(|()| true)?)
    }

    /// The relay at `address` taken off the list.
    pub fn remove(&mut self, address: &str) -> std::io::Result<()> {
        let Some(k) = self.place(address) else { return Ok(()) };
        self.list.remove(k);
        self.write()
    }

    /// The file written beside itself, then put in its place: a write cut short leaves the list as it was.
    fn write(&self) -> std::io::Result<()> {
        let list: Vec<Value> = self.list.iter().map(|r| json!({ "name": r.name, "address": r.address })).collect();
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let part = self.file.with_extension("json.part");
        std::fs::write(&part, format!("{:#}\n", Value::Array(list)))?;
        std::fs::rename(&part, &self.file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, address: &str) -> Saved {
        Saved { name: name.into(), address: address.into() }
    }

    #[test]
    fn saved_relays_are_kept_renamed_and_removed() {
        let d = std::env::temp_dir().join(format!("mvs-saved-relays-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut s = SavedRelays::read(&d);
        // (no file yet: the starters)
        assert_eq!(s.list, [row("MVS Classic", "mvsclassic.online")]);
        s.list.clear();
        assert!(s.save("Home", " 203.0.113.5 ").unwrap());
        assert!(s.save("", "relay.example.org:7000").unwrap());
        assert!(!s.save("Bad", "not an address").unwrap());
        // (the same relay with its port written: renamed, not listed twice)
        assert!(s.save("My PC", "203.0.113.5:7777").unwrap());
        assert!(s.save("", "203.0.113.5").unwrap());
        let want = [row("My PC", "203.0.113.5"), row("relay.example.org:7000", "relay.example.org:7000")];
        assert_eq!(s.list, want);
        assert_eq!(SavedRelays::read(&d).list, want);
        s.remove("203.0.113.5:7777").unwrap();
        assert_eq!(SavedRelays::read(&d).list, want[1..]);
        std::fs::write(d.join(FILE), "not json").unwrap();
        assert!(SavedRelays::read(&d).list.is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
