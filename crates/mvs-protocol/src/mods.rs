//! (the fork's own) The cosmetics' taunts and ring-outs online (`mvs_store::cosmetics`, after sycaustik's MVS Classic
//! mod installer, <https://github.com/sycaustik/classic-mod-installer>, MIT): one plays only when every game of the
//! match has the same ones, as a game without its montage would play the match another way.
//!
//! Each join carries an id of the ones its game has ('' none). When every game's is the same, the host marks their
//! names in the match's set-up; a game takes the marked ones as its own and drops the rest, so a host that does not
//! know the rule leaves them off for everyone. A skin's name needs none of this: the match does not read it, and a
//! game without the skin draws the default one.

use crate::setup::MatchSetupWire;

/// What an added taunt's or ring-out's asset name starts with (`mvs_store::cosmetics::MOD_NAME`).
const MOD: &str = "Mod_";
/// The host's mark: every game of the match has it.
const ALL_HAVE: &str = "OkMod_";

fn names(setup: &mut MatchSetupWire) -> impl Iterator<Item = &mut String> {
    setup.players.iter_mut().flat_map(|p| p.taunts.iter_mut().flatten().chain(&mut p.ring_out))
}

/// The host's side, for a match whose games all have the same ones: their names marked.
pub fn allow(setup: &mut MatchSetupWire) {
    for n in names(setup) {
        if let Some(rest) = n.strip_prefix(MOD) {
            *n = format!("{ALL_HAVE}{rest}");
        }
    }
}

/// Whether [`allow`] marked a name of `setup`: a game that has not the same ones cannot play or watch the match.
pub fn allowed(setup: &MatchSetupWire) -> bool {
    let marked = |n: &String| n.starts_with(ALL_HAVE);
    setup.players.iter().any(|p| p.taunts.iter().flatten().chain(&p.ring_out).any(marked))
}

/// A game's side, on match.start: the marked names as its own, the unmarked ones dropped (an empty taunt slot, no
/// ring-out).
pub fn receive(setup: &mut MatchSetupWire) {
    for n in names(setup) {
        if let Some(rest) = n.strip_prefix(ALL_HAVE) {
            *n = format!("{MOD}{rest}");
        } else if n.starts_with(MOD) {
            n.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::MatchPlayerWire;

    #[test]
    fn an_added_name_needs_the_hosts_mark() {
        let player = MatchPlayerWire {
            taunts: Some(vec!["Mod_Taunt_A".into(), "Taunt_B".into()]),
            ring_out: Some("Mod_ROV_A".into()),
            ..Default::default()
        };
        let mut sent = MatchSetupWire { players: vec![player], ..Default::default() };
        assert!(!allowed(&sent));
        let mut plain = sent.clone();
        receive(&mut plain);
        assert_eq!(plain.players[0].taunts.as_deref().unwrap(), ["", "Taunt_B"]);
        assert_eq!(plain.players[0].ring_out.as_deref(), Some(""));
        let mine = sent.clone();
        allow(&mut sent);
        assert!(allowed(&sent));
        receive(&mut sent);
        assert_eq!(sent, mine);
    }
}
