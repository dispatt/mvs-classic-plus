//! (the fork's own) The home screen's relay switch, the program's half (`mvs_ui::menu::relay_pick`): the list it
//! offers and the pick it made. A pick is written to the settings file as the launcher's Online tab writes a relay
//! (`launcher::online::set_relay`): the address over online.json's (none when it is online.json's own), the switch
//! on. The running game then follows the file (`glue::follow_settings`), once no lobby or queue is open. The game's
//! own settings are not changed: its later saves write only what it changed (`Settings::save_changes`), so the
//! file's relay stays. (the fork's own) A pick of "" turns the relay off (the launcher's switch off, its address
//! kept), and a relay added in the window is saved to the launcher's list (`add`), its result in `said`.

use std::path::Path;

use mvs_settings::Settings;
use mvs_settings::online::{OnlineSetting, same_address};
use mvs_ui::menu::custom_text;
use mvs_ui::menu::relay_pick::{RelayChoice, RelayChoices};

use super::saved_relays::SavedRelays;

/// Each frame of the menus: a pick written, and the list given when the home screen asks or a pick was written.
pub fn serve(state: &mut RelayChoices) {
    let Some((release, data)) = super::glue::release_relay() else {
        if state.wanted {
            state.set(Vec::new(), None, false);
        }
        state.pick = None;
        return;
    };
    let picked = state.pick.take().is_some_and(|a| write_pick(&data, release.as_deref(), &a));
    let added = state.add.take().map(|(name, address)| {
        state.said = Some(add_relay(&data, &name, &address));
    });
    if state.wanted || picked || added.is_some() {
        let (list, in_use) = choices(&data, release.as_deref());
        state.set(list, in_use, true);
    }
}

/// The relays offered: the release's own first when it is not saved (named RELAY_DEFAULT_NAME), then the saved ones
/// in the launcher's order; and the one the settings file uses (None: off).
pub(crate) fn choices(data: &Path, release: Option<&str>) -> (Vec<RelayChoice>, Option<String>) {
    let saved = SavedRelays::read(data).list;
    let mut list: Vec<RelayChoice> = Vec::new();
    if let Some(r) = release.filter(|r| !saved.iter().any(|s| same_address(&s.address, r))) {
        list.push(RelayChoice { name: custom_text::RELAY_DEFAULT_NAME.to_owned(), address: r.to_owned() });
    }
    list.extend(saved.into_iter().map(|s| RelayChoice { name: s.name, address: s.address }));
    let in_use = in_use(&Settings::load(data).online, release);
    // (the address as the list writes it, when the file writes the same relay another way)
    let in_use = in_use.map(|a| list.iter().find(|c| same_address(&c.address, &a)).map_or(a, |c| c.address.clone()));
    (list, in_use)
}

/// The relay `s` uses over online.json's `release` (None: off).
fn in_use(s: &OnlineSetting, release: Option<&str>) -> Option<String> {
    if s.relay_on == Some(false) {
        return None;
    }
    match &s.relay {
        Some(r) => r.clone(),
        None => release.map(str::to_owned),
    }
}

/// (the fork's own) The relay `name` at `address` saved to the launcher's list; what to tell the player.
fn add_relay(data: &Path, name: &str, address: &str) -> String {
    let said = |t: &str| t.replace("{name}", name.trim()).replace("{address}", address.trim());
    match SavedRelays::read(data).save(name, address) {
        Ok(true) => {
            eprintln!("mvs: online: the relay window added {address}");
            said(custom_text::RELAY_ADDED)
        }
        Ok(false) => said(custom_text::RELAY_NOT_ADDRESS),
        Err(e) => custom_text::RELAY_NOT_SAVED.replace("{why}", &e.to_string()),
    }
}

/// `address` written as the relay in use ("": the relay off, its address kept): true when the file was written.
fn write_pick(data: &Path, release: Option<&str>, address: &str) -> bool {
    let mut s = Settings::load(data);
    if address.is_empty() {
        s.online.relay_on = Some(false);
    } else {
        let value = Some(address.to_owned());
        s.online.relay = (release.map(str::to_owned) != value).then_some(value);
        s.online.relay_on = None;
    }
    match s.save(data) {
        Ok(()) => {
            eprintln!("mvs: online: the relay switch picked {address}");
            true
        }
        Err(e) => {
            eprintln!("mvs: online: the relay switch's pick {address} not saved: {e}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_lists_the_release_relay_then_the_saved_ones_and_writes_a_pick() {
        let d = std::env::temp_dir().join(format!("mvs-relay-pick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut saved = SavedRelays::read(&d);
        saved.save("Home", "203.0.113.5:7777").unwrap();
        saved.save("Friends", "relay.example.org:7000").unwrap();
        let release = Some("play.example.net:7777");
        let (list, used) = choices(&d, release);
        let names: Vec<&str> = list.iter().map(|c| c.name.as_str()).collect();
        // (the list's starters, then the player's own)
        assert_eq!(names, [custom_text::RELAY_DEFAULT_NAME, "MVS Classic", "Home", "Friends"]);
        assert_eq!(used.as_deref(), release);
        // a saved relay picked: written over online.json's, and in use
        assert!(write_pick(&d, release, "relay.example.org:7000"));
        assert_eq!(Settings::load(&d).online.relay, Some(Some("relay.example.org:7000".to_owned())));
        assert_eq!(choices(&d, release).1.as_deref(), Some("relay.example.org:7000"));
        // the release's own picked: the file's relay field goes (online.json's again)
        assert!(write_pick(&d, release, "play.example.net:7777"));
        assert_eq!(Settings::load(&d).online.relay, None);
        // a relay turned off in the launcher is none in use
        let mut s = Settings::load(&d);
        s.online.relay_on = Some(false);
        s.save(&d).unwrap();
        assert_eq!(choices(&d, release).1, None);
        // (the fork's own) a relay picked again turns it on; No relay ("") turns it off, the address kept
        assert!(write_pick(&d, release, "203.0.113.5:7777"));
        assert_eq!(choices(&d, release).1.as_deref(), Some("203.0.113.5:7777"));
        assert!(write_pick(&d, release, ""));
        assert_eq!(choices(&d, release).1, None);
        assert_eq!(Settings::load(&d).online.relay, Some(Some("203.0.113.5:7777".to_owned())));
        // a relay added in the window is saved; a line that is no address is not
        assert_eq!(add_relay(&d, "Mine", "relay.mine.example:7000"), "Mine added. Pick it to play on it.");
        assert!(choices(&d, release).0.iter().any(|c| c.name == "Mine"));
        assert!(add_relay(&d, "Bad", "not an address").starts_with("Not added"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
