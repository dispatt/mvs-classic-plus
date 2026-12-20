//! The Steam backend against a fake Steam: what each call asks of Steam, and what Steam's answers and callbacks come
//! to.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use super::*;

const ME: u64 = 0x0110_0001_0000_0001;
const BOB: u64 = 0x0110_0001_0000_0002;
const LOBBY: u64 = 0x0186_0000_0000_0042;

#[derive(Default)]
struct World {
    next_call: u64,
    results: HashMap<u64, Option<Vec<u8>>>,
    net: VecDeque<mvs_steam::Callback>,
    data: HashMap<(u64, String), String>,
    members: HashMap<u64, Vec<u64>>,
    list: Vec<u64>,
    sent: Vec<(u64, Vec<u8>, bool, i32)>,
    inbox: HashMap<i32, Vec<Message>>,
    accepted: Vec<u64>,
    closed: Vec<u64>,
    left: Vec<u64>,
    states: HashMap<u64, SessionState>,
    direct: Vec<bool>,
    invites: Vec<(u64, String)>,
    filters: Vec<(String, String)>,
    listening: bool,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<World>>);

impl Fake {
    fn w(&self) -> std::sync::MutexGuard<'_, World> {
        self.0.lock().expect("fake")
    }
    /// The answer to the last call made.
    fn answer_last(&self, bytes: Option<Vec<u8>>) {
        let mut w = self.w();
        let c = w.next_call;
        w.results.insert(c, bytes);
    }
}

impl SteamCalls for Fake {
    fn me(&self) -> u64 {
        ME
    }
    fn pump(&self) {}
    fn listen_net(&self, on: bool) {
        self.w().listening = on;
    }
    fn take_net(&self) -> Vec<mvs_steam::Callback> {
        self.w().net.drain(..).collect()
    }
    fn take_result(&self, call: u64) -> Option<Option<Vec<u8>>> {
        self.w().results.remove(&call)
    }
    fn create_lobby(&self, _max: u32) -> u64 {
        let mut w = self.w();
        w.next_call += 1;
        w.next_call
    }
    fn request_lobby_list(&self, filters: &[(&str, &str)], _limit: u32, _slots: bool) -> u64 {
        let mut w = self.w();
        w.filters = filters.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
        w.next_call += 1;
        w.next_call
    }
    fn lobby_by_index(&self, i: u32) -> u64 {
        self.w().list.get(i as usize).copied().unwrap_or(0)
    }
    fn join_lobby(&self, _lobby: u64) -> u64 {
        let mut w = self.w();
        w.next_call += 1;
        w.next_call
    }
    fn leave_lobby(&self, lobby: u64) {
        self.w().left.push(lobby);
    }
    fn set_lobby_data(&self, lobby: u64, key: &str, value: &str) -> bool {
        self.w().data.insert((lobby, key.to_owned()), value.to_owned());
        true
    }
    fn lobby_data(&self, lobby: u64, key: &str) -> String {
        self.w().data.get(&(lobby, key.to_owned())).cloned().unwrap_or_default()
    }
    fn set_lobby_joinable(&self, _lobby: u64, _on: bool) -> bool {
        true
    }
    fn lobby_members(&self, lobby: u64) -> Vec<u64> {
        self.w().members.get(&lobby).cloned().unwrap_or_default()
    }
    fn lobby_counts(&self, lobby: u64) -> (u32, u32) {
        (self.lobby_members(lobby).len() as u32, 4)
    }
    fn lobby_owner(&self, lobby: u64) -> u64 {
        self.lobby_members(lobby).first().copied().unwrap_or(0)
    }
    fn send_message(&self, to: u64, bytes: &[u8], reliable: bool, channel: i32) -> i32 {
        self.w().sent.push((to, bytes.to_vec(), reliable, channel));
        sdk::RESULT_OK
    }
    fn receive_messages(&self, channel: i32, _max: usize) -> Vec<Message> {
        self.w().inbox.remove(&channel).unwrap_or_default()
    }
    fn accept_session(&self, peer: u64) -> bool {
        self.w().accepted.push(peer);
        true
    }
    fn close_session(&self, peer: u64) {
        self.w().closed.push(peer);
    }
    fn session_state(&self, peer: u64) -> Option<SessionState> {
        self.w().states.get(&peer).copied()
    }
    fn set_direct(&self, direct: bool) -> bool {
        self.w().direct.push(direct);
        true
    }
    fn invite_to_game(&self, friend: u64, connect: &str) -> bool {
        self.w().invites.push((friend, connect.to_owned()));
        friend == BOB
    }
}

fn backend() -> (SteamBackend<Fake>, Fake) {
    let f = Fake::default();
    (SteamBackend::new(f.clone()), f)
}

/// Every event the backend has by `now`.
fn events(b: &mut SteamBackend<Fake>, now: f64) -> Vec<BackendEvent> {
    let mut out = Vec::new();
    while let Some(e) = b.poll(now) {
        out.push(e);
    }
    out
}

fn bytes_at(len: usize, fields: &[(usize, u64)]) -> Vec<u8> {
    let mut b = vec![0u8; len];
    for &(at, v) in fields {
        b[at..at + 8].copy_from_slice(&v.to_le_bytes());
    }
    b
}

#[test]
fn ids_are_s_and_sixteen_hex_digits() {
    assert_eq!(id_of(ME), "s0110000100000001");
    assert_eq!(steam_id("s0110000100000001"), Some(ME));
    assert_eq!(steam_id("0110000100000001"), None);
    assert_eq!(steam_id("s0"), None);
    assert_eq!(steam_id("s0000000000000000"), None);
    // (never an Epic product user id's 32 digits)
    assert_eq!(steam_id("0002aa3d5cf54d1b9a9c3b0e9d2d6f0a"), None);
}

#[test]
fn a_backend_forces_relays_and_listens_from_its_start() {
    let (b, f) = backend();
    assert_eq!(b.me(), "s0110000100000001");
    assert_eq!(b.kind(), BackendKind::Epic);
    let w = f.w();
    assert_eq!(w.direct, [false]);
    assert!(w.listening);
}

#[test]
fn a_created_lobby_is_listed_in_its_bucket() {
    let (mut b, f) = backend();
    let ask = b.create_lobby("b1", 4, Some(Listed { at: 5.0, info: Some("hi".into()), code: Some("c".into()) }));
    assert!(events(&mut b, 1.0).is_empty());
    f.answer_last(Some(bytes_at(sdk::LOBBY_CREATED_SIZE, &[(0, 1), (sdk::LOBBY_CREATED_LOBBY, LOBBY)])));
    assert_eq!(events(&mut b, 2.0), [BackendEvent::Answered(ask, Ok(Answer::Created(id_of(LOBBY))))]);
    assert_eq!(f.lobby_data(LOBBY, KEY_BUCKET), "b1");
    assert_eq!(f.lobby_data(LOBBY, KEY_OWNER), id_of(ME));
    assert_eq!(f.lobby_data(LOBBY, KEY_INFO), "hi");
    // (taken out of the searches, then listed again)
    b.set_listed(&id_of(LOBBY), None);
    assert_eq!(f.lobby_data(LOBBY, KEY_BUCKET), "");
    b.set_listed(&id_of(LOBBY), Some(Listed { at: 6.0, info: None, code: None }));
    assert_eq!(f.lobby_data(LOBBY, KEY_BUCKET), "b1");
}

#[test]
fn a_refused_lobby_is_answered_so() {
    let (mut b, f) = backend();
    let ask = b.create_lobby("b1", 4, None);
    f.answer_last(Some(bytes_at(sdk::LOBBY_CREATED_SIZE, &[(0, 2)])));
    let e = events(&mut b, 1.0);
    assert!(matches!(&e[..], [BackendEvent::Answered(a, Err(_))] if *a == ask), "{e:?}");
    let ask = b.create_lobby("b1", 4, None);
    f.answer_last(None);
    let e = events(&mut b, 2.0);
    assert!(matches!(&e[..], [BackendEvent::Answered(a, Err(_))] if *a == ask), "{e:?}");
}

#[test]
fn a_search_finds_the_bucket_but_not_closed_or_own_lobbies() {
    let (mut b, f) = backend();
    let (other, closed, bad) = (LOBBY + 1, LOBBY + 2, LOBBY + 3);
    f.set_lobby_data(other, KEY_OWNER, &id_of(BOB));
    f.set_lobby_data(other, KEY_AT, "12");
    f.set_lobby_data(other, KEY_INFO, &"x".repeat(INFO_BYTES + 10));
    f.set_lobby_data(closed, KEY_OWNER, &id_of(BOB));
    f.set_lobby_data(closed, KEY_CLOSED, "1");
    // (no owner of the fork's: another Spacewar lobby)
    f.w().members.insert(other, vec![BOB]);
    f.w().list = vec![closed, bad, other];
    let ask = b.search_lobbies("b1", 10, false);
    assert_eq!(f.w().filters, [(KEY_BUCKET.to_owned(), "b1".to_owned())]);
    f.answer_last(Some(3u32.to_le_bytes().to_vec()));
    let e = events(&mut b, 1.0);
    let [BackendEvent::Answered(a, Ok(Answer::Found(found)))] = &e[..] else { panic!("{e:?}") };
    assert_eq!(*a, ask);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].id.as_str(), found[0].owner.as_str()), (id_of(other).as_str(), id_of(BOB).as_str()));
    assert_eq!((found[0].members, found[0].max, found[0].at), (1, 4, 12.0));
    assert_eq!(found[0].info.len(), INFO_BYTES);
}

fn joined(b: &mut SteamBackend<Fake>, f: &Fake) {
    f.set_lobby_data(LOBBY, KEY_OWNER, &id_of(BOB));
    f.w().members.insert(LOBBY, vec![BOB, ME]);
    let ask = b.join_lobby(&id_of(LOBBY));
    f.answer_last(Some(bytes_at(sdk::LOBBY_ENTER_SIZE, &[(0, LOBBY), (sdk::LOBBY_ENTER_RESPONSE, 1)])));
    let e = events(b, 1.0);
    assert_eq!(
        e,
        [BackendEvent::Answered(
            ask,
            Ok(Answer::Joined { owner: id_of(BOB), members: vec![id_of(BOB), id_of(ME)], lobby: None })
        )]
    );
}

#[test]
fn a_joined_lobby_tells_its_members_and_its_close() {
    let (mut b, f) = backend();
    joined(&mut b, &f);
    let chat = bytes_at(32, &[(0, LOBBY)]);
    f.w().members.insert(LOBBY, vec![BOB, ME, BOB + 5]);
    f.w().net.push_back(mvs_steam::Callback { id: sdk::CB_LOBBY_CHAT_UPDATE, data: chat.clone() });
    let members = vec![id_of(BOB), id_of(ME), id_of(BOB + 5)];
    assert_eq!(events(&mut b, 2.0), [BackendEvent::Lobby(LobbyChange::Members { lobby: id_of(LOBBY), members })]);
    // (the owner's mark: closed for the member, who leaves)
    f.set_lobby_data(LOBBY, KEY_CLOSED, "1");
    let data = bytes_at(24, &[(0, LOBBY), (8, LOBBY)]);
    f.w().net.push_back(mvs_steam::Callback { id: sdk::CB_LOBBY_DATA_UPDATE, data });
    let why = "closed by its owner".to_owned();
    assert_eq!(events(&mut b, 3.0), [BackendEvent::Lobby(LobbyChange::Closed { lobby: id_of(LOBBY), why })]);
    assert_eq!(f.w().left, [LOBBY]);
}

#[test]
fn the_owner_gone_closes_the_lobby() {
    let (mut b, f) = backend();
    joined(&mut b, &f);
    f.w().members.insert(LOBBY, vec![ME]);
    f.w().net.push_back(mvs_steam::Callback { id: sdk::CB_LOBBY_CHAT_UPDATE, data: bytes_at(32, &[(0, LOBBY)]) });
    let e = events(&mut b, 2.0);
    assert!(matches!(&e[..], [BackendEvent::Lobby(LobbyChange::Closed { .. })]), "{e:?}");
}

#[test]
fn a_kicked_member_leaves() {
    let (mut b, f) = backend();
    joined(&mut b, &f);
    f.set_lobby_data(LOBBY, KEY_KICKED, &format!("{},{}", id_of(BOB + 9), id_of(ME)));
    f.w().net.push_back(mvs_steam::Callback {
        id: sdk::CB_LOBBY_DATA_UPDATE,
        data: bytes_at(24, &[(0, LOBBY), (8, LOBBY)]),
    });
    let why = "kicked".to_owned();
    assert_eq!(events(&mut b, 2.0), [BackendEvent::Lobby(LobbyChange::Closed { lobby: id_of(LOBBY), why })]);
}

#[test]
fn the_owner_marks_its_lobby_closed_as_it_leaves_and_lists_a_kick() {
    let (mut b, f) = backend();
    b.create_lobby("b1", 4, None);
    f.answer_last(Some(bytes_at(sdk::LOBBY_CREATED_SIZE, &[(0, 1), (sdk::LOBBY_CREATED_LOBBY, LOBBY)])));
    events(&mut b, 1.0);
    b.kick(&id_of(LOBBY), &id_of(BOB));
    b.kick(&id_of(LOBBY), &id_of(BOB));
    assert_eq!(f.lobby_data(LOBBY, KEY_KICKED), id_of(BOB));
    let ask = b.leave_lobby(&id_of(LOBBY));
    assert_eq!(events(&mut b, 2.0), [BackendEvent::Answered(ask, Ok(Answer::Done))]);
    assert_eq!(f.lobby_data(LOBBY, KEY_CLOSED), "1");
    assert_eq!(f.w().left, [LOBBY]);
}

#[test]
fn packets_go_on_their_channels_and_come_back_as_packets() {
    let (mut b, f) = backend();
    assert!(b.send(&id_of(BOB), Channel::Messages, b"hi"));
    assert!(b.send(&id_of(BOB), Channel::Match, b"go"));
    assert!(!b.send(&id_of(BOB), Channel::Match, &vec![0; P2P_MAX_PACKET + 1]));
    assert!(!b.send("r123", Channel::Match, b"go"));
    assert!(!b.send(&id_of(ME), Channel::Match, b"go"));
    assert_eq!(f.w().sent, [(BOB, b"hi".to_vec(), true, 0), (BOB, b"go".to_vec(), false, 1)]);
    f.w().inbox.insert(1, vec![Message { from: BOB, bytes: b"x".to_vec() }]);
    let e = events(&mut b, 1.0);
    assert_eq!(e, [BackendEvent::Packet { from: id_of(BOB), channel: Channel::Match, bytes: b"x".to_vec() }]);
}

#[test]
fn a_link_stands_once_steam_says_so_and_ends_with_its_session() {
    let (mut b, f) = backend();
    b.send(&id_of(BOB), Channel::Messages, b"hi");
    f.w().states.insert(BOB, SessionState { state: sdk::STATE_CONNECTED, relayed: true });
    assert_eq!(events(&mut b, 200.0), [BackendEvent::Link { peer: id_of(BOB), relayed: Some(true) }]);
    assert_eq!(b.relayed(&id_of(BOB)), Some(true));
    assert_eq!(b.linked_peers(), [id_of(BOB)]);
    f.w().states.insert(BOB, SessionState { state: sdk::STATE_CLOSED_BY_PEER, relayed: true });
    assert_eq!(
        events(&mut b, 400.0),
        [BackendEvent::Link { peer: id_of(BOB), relayed: None }, BackendEvent::PeerClosed(id_of(BOB))]
    );
    assert!(b.linked_peers().is_empty());
}

#[test]
fn a_request_is_held_until_its_player_is_accepted() {
    let (mut b, f) = backend();
    let req = bytes_at(sdk::IDENTITY_SIZE, &[(sdk::IDENTITY_STEAM_ID, BOB)]);
    f.w().net.push_back(mvs_steam::Callback { id: sdk::CB_MESSAGES_SESSION_REQUEST, data: req.clone() });
    events(&mut b, 1.0);
    assert!(f.w().accepted.is_empty());
    b.set_accept([id_of(BOB)].into_iter().collect());
    assert_eq!(f.w().accepted, [BOB]);
    // (a request held past its hold is dropped)
    let (mut b, f) = backend();
    f.w().net.push_back(mvs_steam::Callback { id: sdk::CB_MESSAGES_SESSION_REQUEST, data: req });
    events(&mut b, 1.0);
    events(&mut b, 1.0 + REQUEST_HOLD_MS + 1.0);
    b.set_accept([id_of(BOB)].into_iter().collect());
    assert!(f.w().accepted.is_empty());
}

#[test]
fn an_invite_goes_as_steams_game_invite_and_comes_back_as_one() {
    let (mut b, f) = backend();
    let ask = b.invite(&id_of(BOB), r#"{"kind":"party"}"#);
    assert_eq!(events(&mut b, 1.0), [BackendEvent::Answered(ask, Ok(Answer::Done))]);
    assert_eq!(f.w().invites, [(BOB, r#"mvsc:{"kind":"party"}"#.to_owned())]);
    // (not a friend, too long)
    let ask = b.invite(&id_of(BOB + 1), "{}");
    assert!(matches!(&events(&mut b, 2.0)[..], [BackendEvent::Answered(a, Err(_))] if *a == ask));
    let ask = b.invite(&id_of(BOB), &"x".repeat(300));
    assert!(matches!(&events(&mut b, 3.0)[..], [BackendEvent::Answered(a, Err(_))] if *a == ask));
    let mut join = bytes_at(264, &[(0, BOB)]);
    join[8..8 + 7].copy_from_slice(b"mvsc:{}");
    f.w().net.push_back(mvs_steam::Callback { id: sdk::CB_GAME_RICH_PRESENCE_JOIN_REQUESTED, data: join });
    assert_eq!(events(&mut b, 4.0), [BackendEvent::Invite { from: id_of(BOB), payload: "{}".to_owned() }]);
}

#[test]
fn the_relay_mode_sets_steams_direct_routes() {
    let (mut b, f) = backend();
    b.set_relay_mode(RelayMode::Allow).expect("set");
    b.set_relay_mode(RelayMode::Force).expect("set");
    assert_eq!(f.w().direct, [false, true, false]);
}

#[test]
fn the_shutdown_leaves_and_closes_everything() {
    let (mut b, f) = backend();
    joined(&mut b, &f);
    b.send(&id_of(BOB), Channel::Messages, b"hi");
    let ask = b.shutdown();
    assert_eq!(events(&mut b, 2.0), [BackendEvent::Answered(ask, Ok(Answer::Done))]);
    assert_eq!(b.next_due(), None);
    let w = f.w();
    assert_eq!((w.left.clone(), w.closed.clone(), w.listening), (vec![LOBBY], vec![BOB], false));
}
