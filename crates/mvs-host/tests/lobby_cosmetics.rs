//! (the fork's own) The cosmetics' taunts and ring-outs in a lobby's match: marked in every game's `match.start` when
//! every game, a spectator's too, says it has the same ones; left as they came otherwise, for each game to drop.

use crate::common;

use std::sync::{Arc, Mutex};

use common::{MemoryPeer, PeerLog};
use mvs_host::{ConnKey, Core, HOST_TIMES, HostOptions, HostRand, SessionKind, SystemRand};
use mvs_protocol::version::PROTOCOL;
use serde_json::{Value, json};

struct Peer {
    key: ConnKey,
    log: Arc<Mutex<PeerLog>>,
}

fn say(core: &mut Core, p: &Peer, m: Value) {
    core.message(p.key, &m.to_string(), 0.0);
}

/// The first player's taunts and ring-out in each game's `match.start`: two players and a spectator, `ids` what each
/// game's join says of its cosmetics.
fn started(ids: [&str; 3]) -> Vec<(Value, Value)> {
    let rand: Box<dyn HostRand> = Box::new(SystemRand);
    let mut core = Core::new(
        HostOptions {
            kind: SessionKind::Custom,
            host: "p0".to_string(),
            name: None,
            lobby_id: Some("L1".to_string()),
            times: HOST_TIMES,
            referee: None,
            rand,
            log: Some(Box::new(|_| {})),
            paths: false,
            server: String::new(),
        },
        0.0,
    );
    let peers: Vec<Peer> = (0..3)
        .map(|n| {
            let (p, log) = MemoryPeer::new(&format!("p{n}"), "");
            let p = Peer { key: core.connect(Box::new(p), 0.0), log };
            say(&mut core, &p, json!({ "t": "hello", "proto": PROTOCOL, "name": format!("Player{n}") }));
            p
        })
        .collect();
    let [a, b, s] = &peers[..] else { unreachable!() };
    say(&mut core, a, json!({ "t": "lobby.enter", "compat": "c1", "cosmetics": ids[0] }));
    say(&mut core, a, json!({ "t": "lobby.setTeamStyle", "style": 0 }));
    say(&mut core, b, json!({ "t": "lobby.join", "lobby": "L1", "compat": "c1", "cosmetics": ids[1] }));
    say(&mut core, a, json!({ "t": "lobby.invite", "id": "p2", "spectator": true }));
    say(&mut core, s, json!({ "t": "lobby.join", "lobby": "L1", "compat": "c1", "cosmetics": ids[2] }));
    for p in &peers {
        say(&mut core, p, json!({ "t": "lobby.setReady", "on": true }));
    }
    say(&mut core, a, json!({ "t": "lobby.startMatch" }));
    let empty = json!({ "slug": "", "asset": "" });
    let loadout = json!({ "taunts": ["Mod_T", "Taunt_B", "", ""], "ringOut": "Mod_R", "banner": empty, "badges": [],
        "icon": empty });
    for p in [a, b] {
        say(&mut core, p, json!({ "t": "pm.lock", "character": "", "skin": "", "loadout": loadout }));
    }
    for p in [a, b] {
        say(&mut core, p, json!({ "t": "pm.perks", "perks": [] }));
    }
    let start = |p: &Peer| {
        let log = p.log.lock().expect("log");
        let m = log.got.iter().find(|m| m["t"] == "match.start").expect("a match.start");
        let player = &m["setup"]["players"][0];
        (player["taunts"].clone(), player["ringOut"].clone())
    };
    peers.iter().map(start).collect()
}

#[test]
fn added_names_are_marked_when_every_game_has_them() {
    for (taunts, ring_out) in started(["m1", "m1", "m1"]) {
        assert_eq!((&taunts[0], &taunts[1], &ring_out), (&json!("OkMod_T"), &json!("Taunt_B"), &json!("OkMod_R")));
    }
}

#[test]
fn one_game_without_them_leaves_the_names_unmarked() {
    // (a player with none, one with others, a spectator with none, and nobody saying it has any)
    for ids in [["m1", "", "m1"], ["m1", "m2", "m1"], ["m1", "m1", ""], ["", "", ""]] {
        for (taunts, ring_out) in started(ids) {
            assert_eq!((&taunts[0], &ring_out), (&json!("Mod_T"), &json!("Mod_R")), "{ids:?}");
        }
    }
}
