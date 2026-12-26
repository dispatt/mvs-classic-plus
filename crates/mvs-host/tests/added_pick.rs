//! (the fork's own) An added character's pick holds in a lobby the game hosts itself: its lock reaches `pm.all`, where a
//! character the game does not have is ignored and the pick falls back on the last stock one.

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

impl Peer {
    fn of(&self, t: &str) -> Vec<Value> {
        self.log.lock().expect("log").got.iter().filter(|m| m["t"] == t).cloned().collect()
    }
}

fn core() -> Core {
    let rand: Box<dyn HostRand> = Box::new(SystemRand);
    Core::new(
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
    )
}

fn peer(core: &mut Core, n: usize) -> Peer {
    let (p, log) = MemoryPeer::new(&format!("p{n}"), "");
    let key = core.connect(Box::new(p), 0.0);
    let p = Peer { key, log };
    say(core, &p, json!({ "t": "hello", "proto": PROTOCOL, "name": format!("Player{n}") }), 0.0);
    p
}

fn say(core: &mut Core, p: &Peer, m: Value, now: f64) {
    core.message(p.key, &m.to_string(), now);
}

#[test]
fn an_added_character_keeps_its_lock() {
    mvs_protocol::roster::set_added(["redx".to_string()]);
    let mut core = core();
    let a = peer(&mut core, 0);
    say(&mut core, &a, json!({ "t": "lobby.enter", "compat": "c1" }), 0.0);
    say(&mut core, &a, json!({ "t": "lobby.setTeamStyle", "style": 0 }), 0.0);
    say(
        &mut core,
        &a,
        json!({ "t": "lobby.addBot", "team": 1, "character": "shaggy", "skin": "", "difficulty": 4 }),
        0.0,
    );
    say(&mut core, &a, json!({ "t": "lobby.setReady", "on": true }), 0.0);
    say(&mut core, &a, json!({ "t": "lobby.startMatch" }), 0.0);
    say(&mut core, &a, json!({ "t": "pm.preview", "character": "batman", "skin": "" }), 0.0);
    say(&mut core, &a, json!({ "t": "pm.lock", "character": "redx", "skin": "" }), 0.0);
    core.pump(600_000.0);
    let all = a.of("pm.all");
    assert_eq!(
        all.len(),
        1,
        "a pm.all: {:?}",
        a.log.lock().expect("log").got.iter().map(|m| m["t"].clone()).collect::<Vec<_>>()
    );
    assert!(all[0].to_string().contains("redx"), "{}", all[0]);
    assert!(!all[0].to_string().contains("batman"), "{}", all[0]);
    mvs_protocol::roster::set_added([]);
}
