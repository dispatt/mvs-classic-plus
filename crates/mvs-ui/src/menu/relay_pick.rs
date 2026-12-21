//! (the fork's own) The relay switch beside the home screen's background switch: the relays the player saved in the
//! launcher (and the release's own), the one in use, and the pick the switch made. The menus read no file: the
//! program fills `RelayChoices` when the home screen asks (`wanted`) and writes a pick to the settings file at the
//! frame's end; the running game then moves to that relay once no lobby, queue or party holds it (mvs-app
//! `online::glue::follow_settings`). (the fork's own) The relay window can also turn the relay off (a pick of "") and
//! add a relay (`add`, saved by the program, which says how it went in `said`); relays are removed in the launcher.

use super::online::OnlineView;

/// A relay the switch offers: its name and address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RelayChoice {
    pub name: String,
    pub address: String,
}

/// The switch's state, shared with the program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RelayChoices {
    /// The home screen asks for the list (the program fills it at the frame's end).
    pub wanted: bool,
    /// Moves on each list the program gives.
    pub version: u64,
    /// The relays in the launcher's order, the release's own first when it is not saved.
    pub list: Vec<RelayChoice>,
    /// The address in use (None: the relay is off).
    pub in_use: Option<String>,
    /// False: this run's relay is its config's (a developer's run), and the switch is not shown.
    pub can_switch: bool,
    /// The relay the switch picked, for the program to write ("": no relay, online play off).
    pub pick: Option<String>,
    /// (the fork's own) A relay to save to the launcher's list: its name and address, for the program.
    pub add: Option<(String, String)>,
    /// What the program said of the last relay added.
    pub said: Option<String>,
}

impl RelayChoices {
    /// The program's list: `version` moves and the ask ends.
    pub fn set(&mut self, list: Vec<RelayChoice>, in_use: Option<String>, can_switch: bool) {
        self.list = list;
        self.in_use = in_use;
        self.can_switch = can_switch;
        self.version += 1;
        self.wanted = false;
    }

    /// The choice in use, if it is listed.
    pub fn current(&self) -> Option<&RelayChoice> {
        let a = self.in_use.as_deref()?;
        self.list.iter().find(|c| c.address == a)
    }

    /// The relay after the one in use, or before it when `back` (the first after the last, and when none of them is
    /// in use); None with fewer than two.
    pub fn step(&self, back: bool) -> Option<&RelayChoice> {
        let n = self.list.len();
        if n < 2 {
            return None;
        }
        let at = self.in_use.as_deref().and_then(|a| self.list.iter().position(|c| c.address == a));
        let k = match (at, back) {
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
            (None, false) => 0,
            (None, true) => n - 1,
        };
        self.list.get(k)
    }
}

/// Why the relay cannot change now (None: it can): an open lobby or queue, the online pre-match, a party of two or
/// more. The game would move only once it closes; the switch says so instead of waiting unseen.
pub fn held_by(online: &OnlineView) -> Option<&'static str> {
    if online.pre_match.is_some() || online.session.is_some() {
        return Some(super::custom_text::RELAY_HELD_LOBBY);
    }
    if online.party.as_ref().is_some_and(|p| p.members.len() > 1) {
        return Some(super::custom_text::RELAY_HELD_PARTY);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choices(n: usize, in_use: Option<usize>) -> RelayChoices {
        let list: Vec<RelayChoice> =
            (0..n).map(|i| RelayChoice { name: format!("R{i}"), address: format!("10.0.0.{i}:7777") }).collect();
        let in_use = in_use.map(|i| list[i].address.clone());
        RelayChoices { list, in_use, can_switch: true, ..RelayChoices::default() }
    }

    #[test]
    fn the_switch_steps_round_the_list_both_ways() {
        let name = |c: &RelayChoices, back| c.step(back).map(|r| r.name.clone());
        assert_eq!(name(&choices(3, Some(0)), false).as_deref(), Some("R1"));
        assert_eq!(name(&choices(3, Some(2)), false).as_deref(), Some("R0"));
        assert_eq!(name(&choices(3, Some(0)), true).as_deref(), Some("R2"));
        assert_eq!(name(&choices(3, None), false).as_deref(), Some("R0"));
        assert_eq!(name(&choices(3, None), true).as_deref(), Some("R2"));
        assert_eq!(name(&choices(1, Some(0)), false), None);
        assert_eq!(choices(3, Some(1)).current().map(|c| c.name.as_str()), Some("R1"));
        assert_eq!(choices(3, None).current(), None);
    }

    #[test]
    fn a_lobby_or_a_party_holds_the_relay() {
        use mvs_net::service::api::{PartyMember, PartyView};
        let mut v = OnlineView::default();
        assert_eq!(held_by(&v), None);
        let member = |id: &str| PartyMember { id: id.into(), name: String::new(), icon: String::new() };
        v.party = Some(PartyView { leader: "a".into(), members: vec![member("a")], me: "a".into() });
        assert_eq!(held_by(&v), None);
        v.party.as_mut().unwrap().members.push(member("b"));
        assert_eq!(held_by(&v), Some(super::super::custom_text::RELAY_HELD_PARTY));
    }
}
