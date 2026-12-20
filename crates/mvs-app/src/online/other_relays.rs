//! (the fork's own) The players on the player's other saved relays, for the friends panel (`OnlineView::elsewhere`).
//! While online play is on, a thread of its own keeps a watching connection to each relay the relay switch offers
//! but the one in use (`relay_pick::choices`) and asks its online list every ASK_EVERY.
//!
//! A watching connection signs in under a key of this run only (`RelayKey::fresh`), never the player's: it cannot take
//! the player's seat on a relay, and it sends no presence, so the player is not listed there. A relay whose key the
//! player kept (`known_relays`) must prove that key. A connection that fails or ends is tried again after
//! RETRY_AFTER; a relay that will not give its list (one of before the online list) after REFUSED_RETRY. With
//! online play off, or no other relay saved, every connection is closed.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use mvs_net::link::relay::key::RelayKey;
use mvs_net::link::relay::{ClientOptions, RelayClient, RelayError, RelayEvent, StartWith};
use mvs_protocol::relay_wire::WHO_LIMIT;
use mvs_settings::Settings;
use mvs_ui::menu::online::{OnlinePlayer, OnlineView};

/// Each relay's online list is asked this often.
const ASK_EVERY: Duration = Duration::from_secs(30);
/// A connection that failed or ended is tried again after this long.
const RETRY_AFTER: Duration = Duration::from_secs(60);
/// A relay that refused the online list is tried again after this long.
const REFUSED_RETRY: Duration = Duration::from_secs(600);
/// The relays watched are read again from the files this often (the launcher may save one while the game runs).
const READ_EVERY: Duration = Duration::from_secs(5);
/// The thread's step.
const STEP: Duration = Duration::from_millis(250);

/// A relay to watch: its name in the switch, its address and the key id it must prove (None: any).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watched {
    pub name: String,
    pub address: String,
    pub pin: Option<String>,
}

/// What the game thread and the watcher share.
#[derive(Debug, Default)]
struct Shared {
    want: Vec<Watched>,
    /// The last list of each relay watched, by address.
    seen: HashMap<String, Vec<OnlinePlayer>>,
    stop: bool,
}

/// The game thread's side: the watcher's state and when the files were last read.
struct Here {
    shared: Arc<Mutex<Shared>>,
    read_at: Option<Instant>,
    want: Vec<Watched>,
}

static HERE: OnceLock<Mutex<Here>> = OnceLock::new();

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Each frame of the menus, after the online view is made: the relays to watch read again when due (none while the
/// view is not signed in), and the players they listed put in `view.elsewhere`, in the switch's order.
pub fn frame(view: &mut OnlineView) {
    let here = HERE.get_or_init(|| {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let s = shared.clone();
        let app = format!("{} {}", super::glue::PRODUCT, mvs_version::VERSION);
        if let Err(e) = std::thread::Builder::new().name("mvs other relays".into()).spawn(move || run(&s, &app)) {
            eprintln!("mvs: online: the other relays' watcher did not start: {e}");
        }
        Mutex::new(Here { shared, read_at: None, want: Vec::new() })
    });
    let mut h = lock(here);
    if h.read_at.is_none_or(|t| t.elapsed() >= READ_EVERY) {
        h.read_at = Some(Instant::now());
        let want = if view.connected { watched() } else { Vec::new() };
        if want != h.want {
            lock(&h.shared).want.clone_from(&want);
            h.want = want;
        }
    }
    if h.want.is_empty() {
        view.elsewhere.clear();
        return;
    }
    let s = lock(&h.shared);
    view.elsewhere = players(&h.want, &s.seen, &view.me);
}

/// The players the watched relays listed, each with its relay's name: relay by relay in the switch's order, `me` left
/// out (the player may be signed in on one of them through another copy of the game).
fn players(want: &[Watched], seen: &HashMap<String, Vec<OnlinePlayer>>, me: &str) -> Vec<(String, OnlinePlayer)> {
    let mut out = Vec::new();
    for w in want {
        for p in seen.get(&w.address).into_iter().flatten().filter(|p| p.id != me) {
            out.push((w.name.clone(), p.clone()));
        }
    }
    out
}

/// The relays the switch offers but the one in use, each pinned to the key the player kept for it.
fn watched() -> Vec<Watched> {
    let Some((release, data)) = super::glue::release_relay() else { return Vec::new() };
    let (list, in_use) = super::relay_pick::choices(&data, release.as_deref());
    others(&data, list, in_use.as_deref())
}

fn others(data: &Path, list: Vec<mvs_ui::menu::relay_pick::RelayChoice>, in_use: Option<&str>) -> Vec<Watched> {
    let settings = Settings::load(data);
    list.into_iter()
        .filter(|c| in_use.is_none_or(|u| !mvs_settings::online::same_address(&c.address, u)))
        .map(|c| {
            let pin = settings.online.known_relay(&c.address).and_then(|k| k.id.clone());
            Watched { name: c.name, address: c.address, pin }
        })
        .collect()
}

/// A watching connection and its last ask.
struct Link {
    client: RelayClient,
    asked: Option<Instant>,
}

/// The watcher's thread: the connections follow `want`, each relay's list asked every ASK_EVERY.
fn run(shared: &Mutex<Shared>, app: &str) {
    let key = RelayKey::fresh();
    let epoch = Instant::now();
    let mut open: HashMap<String, Link> = HashMap::new();
    let mut retry: HashMap<String, Instant> = HashMap::new();
    loop {
        let want = {
            let s = lock(shared);
            if s.stop {
                break;
            }
            s.want.clone()
        };
        let gone: Vec<String> = open.keys().filter(|a| !want.iter().any(|w| &w.address == *a)).cloned().collect();
        for a in gone {
            if let Some(l) = open.remove(&a) {
                l.client.shutdown();
            }
        }
        {
            let mut s = lock(shared);
            s.seen.retain(|a, _| want.iter().any(|w| &w.address == a));
        }
        retry.retain(|a, _| want.iter().any(|w| &w.address == a));
        for w in &want {
            if !open.contains_key(&w.address) {
                if retry.get(&w.address).is_some_and(|t| Instant::now() < *t) {
                    continue;
                }
                let mut o = ClientOptions::new(app, epoch);
                // (a watcher sends no match: no UDP socket of its own)
                o.udp_blocked = true;
                let x = StartWith { relay_id: w.pin.clone(), ..StartWith::default() };
                match RelayClient::connect_with(&w.address, &key, &o, &x) {
                    Ok(client) => {
                        open.insert(w.address.clone(), Link { client, asked: None });
                    }
                    Err(e) => {
                        eprintln!("mvs: online: the other relay {}: {e}", w.address);
                        retry.insert(w.address.clone(), Instant::now() + RETRY_AFTER);
                        continue;
                    }
                }
            }
            let Some(l) = open.get_mut(&w.address) else { continue };
            let mut ended = None;
            while let Some(ev) = l.client.poll() {
                if let RelayEvent::SignedOut(why) = ev {
                    ended = Some((why, RETRY_AFTER));
                }
            }
            if ended.is_none() && l.asked.is_none_or(|t| t.elapsed() >= ASK_EVERY) {
                l.asked = Some(Instant::now());
                match l.client.who(WHO_LIMIT) {
                    Ok(list) => {
                        let list = list
                            .into_iter()
                            .map(|p| OnlinePlayer {
                                id: p.id,
                                name: p.name,
                                busy: p.busy,
                                icon: p.icon,
                                present: true,
                                status: p.status,
                                modes: p.modes,
                            })
                            .collect();
                        lock(shared).seen.insert(w.address.clone(), list);
                    }
                    Err(e @ RelayError::Refused(_)) => ended = Some((e.to_string(), REFUSED_RETRY)),
                    Err(e) => ended = Some((e.to_string(), RETRY_AFTER)),
                }
            }
            if let Some((why, after)) = ended {
                eprintln!("mvs: online: the other relay {}: {why}", w.address);
                if let Some(l) = open.remove(&w.address) {
                    l.client.shutdown();
                }
                lock(shared).seen.remove(&w.address);
                retry.insert(w.address.clone(), Instant::now() + after);
            }
        }
        std::thread::sleep(STEP);
    }
    for (_, l) in open {
        l.client.shutdown();
    }
}

/// The game's end: the watcher closes its connections (each with a bye).
pub fn shutdown() {
    if let Some(h) = HERE.get() {
        lock(&lock(h).shared).stop = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: &str) -> OnlinePlayer {
        OnlinePlayer { id: id.into(), name: id.to_uppercase(), present: true, ..OnlinePlayer::default() }
    }

    #[test]
    fn players_go_relay_by_relay_without_me() {
        let w = |n: &str, a: &str| Watched { name: n.into(), address: a.into(), pin: None };
        let want = [w("B", "b.example"), w("A", "a.example")];
        let seen = HashMap::from([
            ("a.example".to_owned(), vec![p("x"), p("me")]),
            ("b.example".to_owned(), vec![p("y")]),
            ("gone.example".to_owned(), vec![p("z")]),
        ]);
        let got: Vec<(String, String)> = players(&want, &seen, "me").into_iter().map(|(r, p)| (r, p.id)).collect();
        assert_eq!(got, [("B".to_owned(), "y".to_owned()), ("A".to_owned(), "x".to_owned())]);
    }

    #[test]
    fn the_relay_in_use_is_not_watched() {
        let d = std::env::temp_dir().join(format!("mvs-other-relays-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let c = |n: &str, a: &str| mvs_ui::menu::relay_pick::RelayChoice { name: n.into(), address: a.into() };
        let list = vec![c("One", "one.example"), c("Two", "two.example:9000")];
        let got = others(&d, list.clone(), Some("TWO.example:9000"));
        assert_eq!(got.iter().map(|w| w.address.as_str()).collect::<Vec<_>>(), ["one.example"]);
        assert_eq!(others(&d, list, None).len(), 2, "with the relay off, every saved one is watched");
        let _ = std::fs::remove_dir_all(&d);
    }
}
