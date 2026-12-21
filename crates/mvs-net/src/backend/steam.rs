//! (the fork's own) Steam as the peer-to-peer backend (`mvs-steam`): once the game signed in to Steam (unless
//! MVS_NO_STEAM_P2P is set), whether or not Epic's SDK is installed, Steam stands in Epic's place: its lobbies
//! (ISteamMatchmaking) and its links (ISteamNetworkingMessages, through Valve's relays unless the relay mode allows
//! direct routes). The sessions and the match paths use it as they use Epic, so its kind is `BackendKind::Epic`.
//! Deviation: Steam's own lobbies differ from Epic's where this backend fills the gaps with lobby data:
//!   ids            a player and a lobby are 's' and their SteamID64 in 16 lowercase hex digits (printable, under the
//!                  host core's 64 and the lobby code's 34, never a 32-digit Epic id)
//!   listing        every lobby is Steam's public kind; a listed one carries its bucket in KEY_BUCKET, which the
//!                  searches filter on, with its owner, `at`, `info` and `code`
//!   owner's leave  Steam hands the lobby on: the owner marks it closed first (KEY_CLOSED), and a member that sees the
//!                  mark, or its owner leave, is told the lobby closed
//!   kick           Steam has none: the owner lists the member in KEY_KICKED, and the member leaves on seeing it
//!   invite         Steam's game invite to a friend, its connect string INVITE_PREFIX and the payload; it reaches the
//!                  friend's game when they accept it in Steam
//!   accept         a session request from a player outside the accept set is held REQUEST_HOLD_MS, as Epic's

use std::collections::VecDeque;
use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};

use mvs_steam::Steam;
use mvs_steam::net::{Message, SessionState};
use mvs_steam::sdk;

use super::{
    Answer, Ask, Backend, BackendEvent, BackendKind, CODE_BYTES, Channel, FoundLobby, INFO_BYTES, Listed, LobbyChange,
    P2P_MAX_PACKET, Presence, RelayMode,
};

/// The lobby data keys.
const KEY_BUCKET: &str = "mvsc_b";
const KEY_OWNER: &str = "mvsc_owner";
const KEY_AT: &str = "at";
const KEY_INFO: &str = "info";
const KEY_CODE: &str = "code";
const KEY_CLOSED: &str = "mvsc_closed";
const KEY_KICKED: &str = "mvsc_kicked";
/// A session request from outside the accept set is held this long, in case the requester becomes a member.
/// Unverified: Epic's backend's guess, kept.
const REQUEST_HOLD_MS: f64 = 5000.0;
/// The links' states are read this often.
const CHECK_MS: f64 = 100.0;
/// The backend is polled at least this often while up (the messages are taken in its polls).
const POLL_MS: f64 = 8.0;
/// The most messages taken from a channel in one poll.
const TAKE_MAX: usize = 256;
/// A connect string's bytes Steam carries (k_cchMaxRichPresenceValueLength less its NUL).
const CONNECT_MAX: usize = sdk::RICH_PRESENCE_VALUE_MAX - 1;

/// A SteamID64 as the backend's id.
pub fn id_of(steam_id: u64) -> String {
    format!("s{steam_id:016x}")
}

/// The SteamID64 of a backend id (None: not one).
pub fn steam_id(id: &str) -> Option<u64> {
    let hex = id.strip_prefix('s').filter(|h| h.len() == 16)?;
    u64::from_str_radix(hex, 16).ok().filter(|&n| n != 0)
}

/// The Steam calls the backend makes (the tests' fake stands in for Steam).
pub trait SteamCalls: Send {
    fn me(&self) -> u64;
    fn pump(&self);
    fn listen_net(&self, on: bool);
    fn take_net(&self) -> Vec<mvs_steam::Callback>;
    fn take_result(&self, call: u64) -> Option<Option<Vec<u8>>>;
    fn create_lobby(&self, max: u32) -> u64;
    fn request_lobby_list(&self, filters: &[(&str, &str)], limit: u32, slots: bool) -> u64;
    fn lobby_by_index(&self, i: u32) -> u64;
    fn join_lobby(&self, lobby: u64) -> u64;
    fn leave_lobby(&self, lobby: u64);
    fn set_lobby_data(&self, lobby: u64, key: &str, value: &str) -> bool;
    fn lobby_data(&self, lobby: u64, key: &str) -> String;
    fn set_lobby_joinable(&self, lobby: u64, on: bool) -> bool;
    fn lobby_members(&self, lobby: u64) -> Vec<u64>;
    fn lobby_counts(&self, lobby: u64) -> (u32, u32);
    fn lobby_owner(&self, lobby: u64) -> u64;
    fn send_message(&self, to: u64, bytes: &[u8], reliable: bool, channel: i32) -> i32;
    fn receive_messages(&self, channel: i32, max: usize) -> Vec<Message>;
    fn accept_session(&self, peer: u64) -> bool;
    fn close_session(&self, peer: u64);
    fn session_state(&self, peer: u64) -> Option<SessionState>;
    fn set_direct(&self, direct: bool) -> bool;
    fn invite_to_game(&self, friend: u64, connect: &str) -> bool;
}

impl SteamCalls for Arc<Steam> {
    fn me(&self) -> u64 {
        Steam::me(self)
    }
    fn pump(&self) {
        Steam::pump(self);
    }
    fn listen_net(&self, on: bool) {
        Steam::listen_net(self, on);
    }
    fn take_net(&self) -> Vec<mvs_steam::Callback> {
        Steam::take_net(self)
    }
    fn take_result(&self, call: u64) -> Option<Option<Vec<u8>>> {
        Steam::take_result(self, call)
    }
    fn create_lobby(&self, max: u32) -> u64 {
        Steam::create_lobby(self, max)
    }
    fn request_lobby_list(&self, filters: &[(&str, &str)], limit: u32, slots: bool) -> u64 {
        Steam::request_lobby_list(self, filters, limit, slots)
    }
    fn lobby_by_index(&self, i: u32) -> u64 {
        Steam::lobby_by_index(self, i)
    }
    fn join_lobby(&self, lobby: u64) -> u64 {
        Steam::join_lobby(self, lobby)
    }
    fn leave_lobby(&self, lobby: u64) {
        Steam::leave_lobby(self, lobby);
    }
    fn set_lobby_data(&self, lobby: u64, key: &str, value: &str) -> bool {
        Steam::set_lobby_data(self, lobby, key, value)
    }
    fn lobby_data(&self, lobby: u64, key: &str) -> String {
        Steam::lobby_data(self, lobby, key)
    }
    fn set_lobby_joinable(&self, lobby: u64, on: bool) -> bool {
        Steam::set_lobby_joinable(self, lobby, on)
    }
    fn lobby_members(&self, lobby: u64) -> Vec<u64> {
        Steam::lobby_members(self, lobby)
    }
    fn lobby_counts(&self, lobby: u64) -> (u32, u32) {
        Steam::lobby_counts(self, lobby)
    }
    fn lobby_owner(&self, lobby: u64) -> u64 {
        Steam::lobby_owner(self, lobby)
    }
    fn send_message(&self, to: u64, bytes: &[u8], reliable: bool, channel: i32) -> i32 {
        Steam::send_message(self, to, bytes, reliable, channel)
    }
    fn receive_messages(&self, channel: i32, max: usize) -> Vec<Message> {
        Steam::receive_messages(self, channel, max)
    }
    fn accept_session(&self, peer: u64) -> bool {
        Steam::accept_session(self, peer)
    }
    fn close_session(&self, peer: u64) {
        Steam::close_session(self, peer);
    }
    fn session_state(&self, peer: u64) -> Option<SessionState> {
        Steam::session_state(self, peer)
    }
    fn set_direct(&self, direct: bool) -> bool {
        Steam::set_direct(self, direct)
    }
    fn invite_to_game(&self, friend: u64, connect: &str) -> bool {
        Steam::invite_to_game(self, friend, connect)
    }
}

/// The backend on the process's Steam, signed in: the reason when it is not (no Steam, not online).
pub fn load_steam() -> Result<Box<dyn Backend>, String> {
    let s = mvs_steam::get().ok_or("Steam is not running for this game")?;
    if !s.logged_on() {
        return Err("Steam is offline".to_owned());
    }
    s.init_relay_network();
    Ok(Box::new(SteamBackend::new(s)))
}

/// What an API call in flight is for.
enum CallFor {
    Create { bucket: String, listed: Option<Listed> },
    Search { limit: u32 },
    Join { lobby: u64 },
}

/// A lobby this player is in.
struct InLobby {
    owner: u64,
    members: Vec<u64>,
    /// The bucket it was made in (its owner's: set_listed lists it there).
    bucket: String,
}

/// A peer's link as the backend follows it.
#[derive(Default)]
struct Peer {
    /// Some(relayed) once Steam says the session is connected.
    linked: Option<bool>,
}

/// The Steam backend.
pub struct SteamBackend<S: SteamCalls> {
    s: S,
    me: String,
    my: u64,
    asks: u32,
    events: VecDeque<BackendEvent>,
    calls: Vec<(u64, Ask, CallFor)>,
    lobbies: IndexMap<u64, InLobby>,
    accept: IndexSet<String>,
    /// Session requests from outside the accept set, held until then (the service's clock, ms).
    held: Vec<(u64, f64)>,
    peers: IndexMap<u64, Peer>,
    checked_at: f64,
    now: f64,
    down: bool,
}

impl<S: SteamCalls> SteamBackend<S> {
    /// Signed in: relays forced, the lobbies' and the sessions' callbacks kept for it.
    pub fn new(s: S) -> SteamBackend<S> {
        let my = s.me();
        s.set_direct(false);
        s.listen_net(true);
        SteamBackend {
            s,
            me: id_of(my),
            my,
            asks: 0,
            events: VecDeque::new(),
            calls: Vec::new(),
            lobbies: IndexMap::new(),
            accept: IndexSet::new(),
            held: Vec::new(),
            peers: IndexMap::new(),
            checked_at: f64::NEG_INFINITY,
            now: 0.0,
            down: false,
        }
    }

    fn ask(&mut self) -> Ask {
        self.asks += 1;
        Ask(self.asks)
    }

    fn answer(&mut self, ask: Ask, r: Result<Answer, String>) -> Ask {
        self.events.push_back(BackendEvent::Answered(ask, r));
        ask
    }

    /// A call answered later: its result is read in the polls (a call Steam refused at once is answered so).
    fn call(&mut self, call: u64, ask: Ask, f: CallFor) -> Ask {
        if call == 0 {
            return self.answer(ask, Err("Steam refused the call".to_owned()));
        }
        self.calls.push((call, ask, f));
        ask
    }

    fn list(&self, lobby: u64, bucket: &str, l: &Listed) {
        let s = &self.s;
        s.set_lobby_data(lobby, KEY_AT, &format!("{}", l.at));
        s.set_lobby_data(lobby, KEY_INFO, &head(l.info.as_deref().unwrap_or(""), INFO_BYTES));
        s.set_lobby_data(lobby, KEY_CODE, &head(l.code.as_deref().unwrap_or(""), CODE_BYTES));
        s.set_lobby_data(lobby, KEY_BUCKET, bucket);
    }

    fn unlist(&self, lobby: u64) {
        self.s.set_lobby_data(lobby, KEY_BUCKET, "");
    }

    /// Leaves a lobby: its owner marks it closed first.
    fn leave(&mut self, lobby: u64) {
        if let Some(l) = self.lobbies.shift_remove(&lobby) {
            if l.owner == self.my {
                self.s.set_lobby_data(lobby, KEY_CLOSED, "1");
                self.s.set_lobby_joinable(lobby, false);
            }
            self.s.leave_lobby(lobby);
        }
    }

    fn closed(&mut self, lobby: u64, why: &str) {
        if self.lobbies.contains_key(&lobby) {
            self.leave(lobby);
            self.events
                .push_back(BackendEvent::Lobby(LobbyChange::Closed { lobby: id_of(lobby), why: why.to_owned() }));
        }
    }

    fn members_changed(&mut self, lobby: u64) {
        let Some(l) = self.lobbies.get(&lobby) else { return };
        let owner = l.owner;
        let members = self.s.lobby_members(lobby);
        if owner != self.my && !members.contains(&owner) {
            return self.closed(lobby, "its owner left");
        }
        if let Some(l) = self.lobbies.get_mut(&lobby)
            && l.members != members
        {
            l.members.clone_from(&members);
            let members = members.into_iter().map(id_of).collect();
            self.events.push_back(BackendEvent::Lobby(LobbyChange::Members { lobby: id_of(lobby), members }));
        }
    }

    fn data_changed(&mut self, lobby: u64) {
        let Some(l) = self.lobbies.get(&lobby) else { return };
        if l.owner == self.my {
            return;
        }
        if self.s.lobby_data(lobby, KEY_CLOSED) == "1" {
            return self.closed(lobby, "closed by its owner");
        }
        let kicked = self.s.lobby_data(lobby, KEY_KICKED);
        if kicked.split(',').any(|k| k == self.me) {
            self.closed(lobby, "kicked");
        }
    }

    fn accept_peer(&mut self, peer: u64) {
        self.s.accept_session(peer);
        self.peers.entry(peer).or_default();
    }

    /// A call's result come: its answer.
    fn result(&mut self, ask: Ask, f: CallFor, r: Option<Vec<u8>>) {
        let Some(b) = r else {
            self.answer(ask, Err("Steam's call failed".to_owned()));
            return;
        };
        let r = match f {
            CallFor::Create { bucket, listed } => {
                let ok = sdk::u32_at(&b, sdk::LOBBY_CREATED_RESULT) as i32 == sdk::RESULT_OK;
                let lobby = sdk::u64_at(&b, sdk::LOBBY_CREATED_LOBBY);
                if !ok || lobby == 0 {
                    Err(format!("Steam refused the lobby (result {})", sdk::u32_at(&b, sdk::LOBBY_CREATED_RESULT)))
                } else {
                    self.s.set_lobby_data(lobby, KEY_OWNER, &self.me);
                    match &listed {
                        Some(l) => self.list(lobby, &bucket, l),
                        None => self.unlist(lobby),
                    }
                    self.lobbies.insert(lobby, InLobby { owner: self.my, members: vec![self.my], bucket });
                    Ok(Answer::Created(id_of(lobby)))
                }
            }
            CallFor::Search { limit } => {
                let n = sdk::u32_at(&b, 0);
                let mut found = Vec::new();
                for i in 0..n {
                    let lobby = self.s.lobby_by_index(i);
                    if lobby == 0 || self.lobbies.get(&lobby).is_some_and(|l| l.owner == self.my) {
                        continue;
                    }
                    let owner = self.s.lobby_data(lobby, KEY_OWNER);
                    if owner == self.me || steam_id(&owner).is_none() || self.s.lobby_data(lobby, KEY_CLOSED) == "1" {
                        continue;
                    }
                    let (members, max) = self.s.lobby_counts(lobby);
                    found.push(FoundLobby {
                        id: id_of(lobby),
                        owner,
                        members,
                        max,
                        at: self.s.lobby_data(lobby, KEY_AT).parse().unwrap_or(0.0),
                        info: head(&self.s.lobby_data(lobby, KEY_INFO), INFO_BYTES),
                        code: head(&self.s.lobby_data(lobby, KEY_CODE), CODE_BYTES),
                    });
                    if found.len() >= limit as usize {
                        break;
                    }
                }
                Ok(Answer::Found(found))
            }
            CallFor::Join { lobby } => {
                let response = sdk::u32_at(&b, sdk::LOBBY_ENTER_RESPONSE);
                if response != sdk::ENTER_SUCCESS {
                    Err(format!("Steam refused the join (response {response})"))
                } else if self.s.lobby_data(lobby, KEY_CLOSED) == "1" {
                    self.s.leave_lobby(lobby);
                    Err("the lobby is closed".to_owned())
                } else {
                    let owner = steam_id(&self.s.lobby_data(lobby, KEY_OWNER)).unwrap_or(self.s.lobby_owner(lobby));
                    let members = self.s.lobby_members(lobby);
                    self.lobbies.insert(lobby, InLobby { owner, members: members.clone(), bucket: String::new() });
                    Ok(Answer::Joined {
                        owner: id_of(owner),
                        members: members.into_iter().map(id_of).collect(),
                        lobby: None,
                    })
                }
            }
        };
        self.answer(ask, r);
    }

    /// One turn: Steam's callbacks, the calls' results, the messages, the links' states.
    fn turn(&mut self, now: f64) {
        self.s.pump();
        for cb in self.s.take_net() {
            self.callback(cb, now);
        }
        let calls = std::mem::take(&mut self.calls);
        for (call, ask, f) in calls {
            match self.s.take_result(call) {
                Some(r) => self.result(ask, f, r),
                None => self.calls.push((call, ask, f)),
            }
        }
        for (ch, channel) in [(0, Channel::Messages), (1, Channel::Match)] {
            for m in self.s.receive_messages(ch, TAKE_MAX) {
                self.peers.entry(m.from).or_default();
                self.events.push_back(BackendEvent::Packet { from: id_of(m.from), channel, bytes: m.bytes });
            }
        }
        self.held.retain(|&(_, until)| until > now);
        if now - self.checked_at >= CHECK_MS {
            self.checked_at = now;
            self.check_links();
        }
    }

    fn callback(&mut self, cb: mvs_steam::Callback, now: f64) {
        let d = &cb.data;
        match cb.id {
            sdk::CB_LOBBY_CHAT_UPDATE => self.members_changed(sdk::u64_at(d, sdk::LOBBY_CHAT_UPDATE_LOBBY)),
            sdk::CB_LOBBY_DATA_UPDATE => {
                let lobby = sdk::u64_at(d, sdk::LOBBY_DATA_UPDATE_LOBBY);
                if sdk::u64_at(d, sdk::LOBBY_DATA_UPDATE_MEMBER) == lobby {
                    self.data_changed(lobby);
                }
            }
            sdk::CB_MESSAGES_SESSION_REQUEST => {
                let peer = sdk::u64_at(d, sdk::IDENTITY_STEAM_ID);
                if self.accept.contains(&id_of(peer)) {
                    self.accept_peer(peer);
                } else {
                    self.held.retain(|(p, _)| *p != peer);
                    self.held.push((peer, now + REQUEST_HOLD_MS));
                }
            }
            sdk::CB_MESSAGES_SESSION_FAILED => {
                let peer = sdk::u64_at(d, sdk::IDENTITY_STEAM_ID);
                self.peer_lost(peer);
            }
            sdk::CB_GAME_RICH_PRESENCE_JOIN_REQUESTED => {
                let from = sdk::u64_at(d, sdk::RP_JOIN_REQUESTED_FRIEND);
                let connect = sdk::str_at(d, sdk::RP_JOIN_REQUESTED_CONNECT, sdk::RP_JOIN_REQUESTED_CONNECT_LEN);
                if let Some(payload) = connect.strip_prefix(mvs_steam::INVITE_PREFIX) {
                    self.events.push_back(BackendEvent::Invite { from: id_of(from), payload: payload.to_owned() });
                }
            }
            _ => {}
        }
    }

    fn peer_lost(&mut self, peer: u64) {
        if let Some(p) = self.peers.shift_remove(&peer) {
            if p.linked.is_some() {
                self.events.push_back(BackendEvent::Link { peer: id_of(peer), relayed: None });
            }
            self.events.push_back(BackendEvent::PeerClosed(id_of(peer)));
        }
    }

    fn check_links(&mut self) {
        let ids: Vec<u64> = self.peers.keys().copied().collect();
        for peer in ids {
            match self.s.session_state(peer) {
                Some(st) if st.connected() => {
                    let p = self.peers.entry(peer).or_default();
                    if p.linked != Some(st.relayed) {
                        p.linked = Some(st.relayed);
                        self.events.push_back(BackendEvent::Link { peer: id_of(peer), relayed: Some(st.relayed) });
                    }
                }
                Some(st) if st.ended() => {
                    self.s.close_session(peer);
                    self.peer_lost(peer);
                }
                _ => {}
            }
        }
    }
}

/// `s` cut to at most `max` bytes, on a character's edge.
fn head(s: &str, max: usize) -> String {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}

impl<S: SteamCalls> Backend for SteamBackend<S> {
    fn me(&self) -> &str {
        &self.me
    }

    fn kind(&self) -> BackendKind {
        BackendKind::Epic
    }

    fn hosts_first(&self) -> bool {
        true
    }

    fn create_lobby(&mut self, bucket: &str, max: u32, listed: Option<Listed>) -> Ask {
        let ask = self.ask();
        let call = self.s.create_lobby(max);
        self.call(call, ask, CallFor::Create { bucket: bucket.to_owned(), listed })
    }

    fn search_lobbies(&mut self, bucket: &str, limit: u32, full: bool) -> Ask {
        let ask = self.ask();
        if limit == 0 {
            return self.answer(ask, Ok(Answer::Found(Vec::new())));
        }
        let own = self.lobbies.values().filter(|l| l.owner == self.my).count() as u32;
        let call = self.s.request_lobby_list(&[(KEY_BUCKET, bucket)], limit.saturating_add(own), !full);
        self.call(call, ask, CallFor::Search { limit })
    }

    fn set_listed(&mut self, id: &str, listed: Option<Listed>) -> Ask {
        let ask = self.ask();
        let Some(lobby) = steam_id(id).filter(|l| self.lobbies.get(l).is_some_and(|l| l.owner == self.my)) else {
            return self.answer(ask, Err("not a lobby of this player's".to_owned()));
        };
        let bucket = self.lobbies.get(&lobby).map(|l| l.bucket.clone()).unwrap_or_default();
        match &listed {
            Some(l) => self.list(lobby, &bucket, l),
            None => self.unlist(lobby),
        }
        self.answer(ask, Ok(Answer::Done))
    }

    fn join_lobby(&mut self, id: &str) -> Ask {
        let ask = self.ask();
        let Some(lobby) = steam_id(id) else {
            return self.answer(ask, Err("not a Steam lobby".to_owned()));
        };
        let call = self.s.join_lobby(lobby);
        self.call(call, ask, CallFor::Join { lobby })
    }

    fn leave_lobby(&mut self, id: &str) -> Ask {
        let ask = self.ask();
        if let Some(lobby) = steam_id(id) {
            self.leave(lobby);
        }
        self.answer(ask, Ok(Answer::Done))
    }

    fn kick(&mut self, lobby: &str, member: &str) {
        let (Some(l), Some(m)) = (steam_id(lobby), steam_id(member)) else { return };
        if !self.lobbies.get(&l).is_some_and(|x| x.owner == self.my) || m == self.my {
            return;
        }
        let mut kicked: Vec<String> =
            self.s.lobby_data(l, KEY_KICKED).split(',').filter(|k| !k.is_empty()).map(str::to_owned).collect();
        if !kicked.iter().any(|k| k == member) {
            kicked.push(member.to_owned());
        }
        self.s.set_lobby_data(l, KEY_KICKED, &kicked.join(","));
    }

    fn send(&mut self, to: &str, channel: Channel, bytes: &[u8]) -> bool {
        let Some(peer) = steam_id(to) else { return false };
        if self.down || peer == self.my || bytes.len() > P2P_MAX_PACKET {
            return false;
        }
        self.peers.entry(peer).or_default();
        let reliable = channel == Channel::Messages;
        self.s.send_message(peer, bytes, reliable, channel as i32) == sdk::RESULT_OK
    }

    fn close_peer(&mut self, peer: &str) {
        if let Some(p) = steam_id(peer) {
            self.s.close_session(p);
            self.peers.shift_remove(&p);
        }
    }

    fn relayed(&self, peer: &str) -> Option<bool> {
        self.peers.get(&steam_id(peer)?)?.linked
    }

    fn linked_peers(&self) -> Vec<String> {
        self.peers.iter().filter(|(_, p)| p.linked.is_some()).map(|(id, _)| id_of(*id)).collect()
    }

    fn set_relay_mode(&mut self, mode: RelayMode) -> Result<(), String> {
        if self.s.set_direct(mode == RelayMode::Allow) {
            Ok(())
        } else {
            Err("Steam refused the relay setting".to_owned())
        }
    }

    fn set_accept(&mut self, ids: IndexSet<String>) {
        self.accept = ids;
        let held = std::mem::take(&mut self.held);
        for (peer, until) in held {
            if self.accept.contains(&id_of(peer)) {
                self.accept_peer(peer);
            } else {
                self.held.push((peer, until));
            }
        }
    }

    fn invite(&mut self, to: &str, payload: &str) -> Ask {
        let ask = self.ask();
        let connect = format!("{}{payload}", mvs_steam::INVITE_PREFIX);
        let r = match steam_id(to) {
            None => Err("not a Steam player".to_owned()),
            Some(_) if connect.len() > CONNECT_MAX => Err("the invite is too long for Steam".to_owned()),
            Some(friend) if self.s.invite_to_game(friend, &connect) => Ok(Answer::Done),
            Some(_) => Err("Steam refused the invite (not a friend)".to_owned()),
        };
        self.answer(ask, r)
    }

    fn presence(&mut self) -> Option<&mut dyn Presence> {
        None
    }

    fn poll(&mut self, now: f64) -> Option<BackendEvent> {
        self.now = now;
        if self.events.is_empty() && !self.down {
            self.turn(now);
        }
        self.events.pop_front()
    }

    fn next_due(&self) -> Option<f64> {
        (!self.down).then_some(self.now + POLL_MS)
    }

    fn shutdown(&mut self) -> Ask {
        let ask = self.ask();
        if !self.down {
            let lobbies: Vec<u64> = self.lobbies.keys().copied().collect();
            for l in lobbies {
                self.leave(l);
            }
            for p in self.peers.keys() {
                self.s.close_session(*p);
            }
            self.peers.clear();
            self.s.listen_net(false);
            self.down = true;
        }
        self.answer(ask, Ok(Answer::Done))
    }
}

#[cfg(test)]
mod tests;
