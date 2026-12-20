//! (the fork's own) The lobby and peer-to-peer calls a net backend makes on Steam (ISteamMatchmaking,
//! ISteamNetworkingMessages, ISteamNetworkingUtils), safe: each made only while Steam is up, each string copied, each
//! struct read by its offsets.

use std::ffi::c_void;

use crate::sdk::{self, ApiCall, Identity};
use crate::{Steam, c, owned};

/// A message taken from a channel: its sender's SteamID64 and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub from: u64,
    pub bytes: Vec<u8>,
}

/// A peer's session as Steam has it: its ESteamNetworkingConnectionState and whether it goes through Valve's relays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionState {
    pub state: i32,
    pub relayed: bool,
}

impl SessionState {
    pub fn connected(self) -> bool {
        self.state == sdk::STATE_CONNECTED
    }

    /// Closed by the peer or by a problem here (Steam ends such a session).
    pub fn ended(self) -> bool {
        self.state == sdk::STATE_CLOSED_BY_PEER || self.state == sdk::STATE_PROBLEM
    }
}

fn identity(api: &sdk::Api, id: u64) -> Identity {
    let mut i = Identity([0; sdk::IDENTITY_SIZE]);
    // SAFETY: the identity is the C struct's size and alignment; the flat setter writes its type and id.
    unsafe { (api.identity_set_steam_id)(&mut i, id) };
    i
}

impl Steam {
    /// CreateLobby: a public lobby (the searches find it only by its data) of `max` members; its LobbyCreated_t
    /// comes as the call's result (0: Steam refused the call).
    pub fn create_lobby(&self, max: u32) -> ApiCall {
        let max = i32::try_from(max).unwrap_or(i32::MAX);
        // SAFETY: the matchmaking interface's call.
        self.net(|n| unsafe { (n.api.create_lobby)(n.matchmaking, sdk::LOBBY_PUBLIC, max) }).unwrap_or(0)
    }

    /// RequestLobbyList with each `(key, value)` equal, the whole world, at most `limit`, with a free place when
    /// `slots`; its LobbyMatchList_t comes as the call's result.
    pub fn request_lobby_list(&self, filters: &[(&str, &str)], limit: u32, slots: bool) -> ApiCall {
        self.net(|n| {
            // SAFETY: the filters are set just before the request they apply to, each string living through its call.
            unsafe {
                for (k, v) in filters {
                    let (k, v) = (c(k), c(v));
                    (n.api.lobby_list_string_filter)(n.matchmaking, k.as_ptr(), v.as_ptr(), sdk::LOBBY_EQUAL);
                }
                (n.api.lobby_list_distance_filter)(n.matchmaking, sdk::LOBBY_WORLDWIDE);
                (n.api.lobby_list_count_filter)(n.matchmaking, i32::try_from(limit.max(1)).unwrap_or(i32::MAX));
                if slots {
                    (n.api.lobby_list_slots_filter)(n.matchmaking, 1);
                }
                (n.api.request_lobby_list)(n.matchmaking)
            }
        })
        .unwrap_or(0)
    }

    /// The lobby list's lobby `i`, after its LobbyMatchList_t (0: none).
    pub fn lobby_by_index(&self, i: u32) -> u64 {
        let i = i32::try_from(i).unwrap_or(i32::MAX);
        // SAFETY: the matchmaking interface's getter.
        self.net(|n| unsafe { (n.api.lobby_by_index)(n.matchmaking, i) }).unwrap_or(0)
    }

    /// JoinLobby; its LobbyEnter_t comes as the call's result.
    pub fn join_lobby(&self, lobby: u64) -> ApiCall {
        // SAFETY: the matchmaking interface's call.
        self.net(|n| unsafe { (n.api.join_lobby)(n.matchmaking, lobby) }).unwrap_or(0)
    }

    pub fn leave_lobby(&self, lobby: u64) {
        // SAFETY: as join_lobby.
        self.net(|n| unsafe { (n.api.leave_lobby)(n.matchmaking, lobby) });
    }

    /// The owner's lobby data (an empty value deletes the key on Steam's side as it reads it); false: refused.
    pub fn set_lobby_data(&self, lobby: u64, key: &str, value: &str) -> bool {
        let (k, v) = (c(key), c(value));
        // SAFETY: two NUL-ended strings that outlive the call.
        self.net(|n| unsafe { (n.api.set_lobby_data)(n.matchmaking, lobby, k.as_ptr(), v.as_ptr()) }).unwrap_or(false)
    }

    /// A lobby's data ('' none): of a lobby joined, or of one a list gave.
    pub fn lobby_data(&self, lobby: u64, key: &str) -> String {
        let k = c(key);
        // SAFETY: the string Steam returns is copied at once.
        self.net(|n| unsafe { owned((n.api.lobby_data)(n.matchmaking, lobby, k.as_ptr())) })
            .flatten()
            .unwrap_or_default()
    }

    /// Lets the searches find the lobby or not, and joins through its id or not (the owner's).
    pub fn set_lobby_joinable(&self, lobby: u64, on: bool) -> bool {
        // SAFETY: the matchmaking interface's call.
        self.net(|n| unsafe { (n.api.set_lobby_joinable)(n.matchmaking, lobby, on) }).unwrap_or(false)
    }

    /// The members of a lobby joined, in Steam's order.
    pub fn lobby_members(&self, lobby: u64) -> Vec<u64> {
        self.net(|n| {
            // SAFETY: the matchmaking interface's getters.
            unsafe {
                let count = (n.api.lobby_member_count)(n.matchmaking, lobby);
                (0..count.max(0)).map(|i| (n.api.lobby_member_by_index)(n.matchmaking, lobby, i)).collect()
            }
        })
        .unwrap_or_default()
    }

    /// The members of a lobby a list gave (0 unknown) and its member limit.
    pub fn lobby_counts(&self, lobby: u64) -> (u32, u32) {
        self.net(|n| {
            // SAFETY: the matchmaking interface's getters.
            unsafe {
                let count = (n.api.lobby_member_count)(n.matchmaking, lobby);
                let limit = (n.api.lobby_member_limit)(n.matchmaking, lobby);
                (u32::try_from(count).unwrap_or(0), u32::try_from(limit).unwrap_or(0))
            }
        })
        .unwrap_or((0, 0))
    }

    /// The owner of a lobby joined (0 unknown).
    pub fn lobby_owner(&self, lobby: u64) -> u64 {
        // SAFETY: the matchmaking interface's getter.
        self.net(|n| unsafe { (n.api.lobby_owner)(n.matchmaking, lobby) }).unwrap_or(0)
    }

    /// SendMessageToUser on `channel`: reliable and in order, or unreliable and at once; the EResult (1 sent).
    pub fn send_message(&self, to: u64, bytes: &[u8], reliable: bool, channel: i32) -> i32 {
        let flags = if reliable {
            sdk::SEND_RELIABLE | sdk::SEND_AUTO_RESTART
        } else {
            sdk::SEND_UNRELIABLE | sdk::SEND_NO_NAGLE | sdk::SEND_AUTO_RESTART
        };
        let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        self.net(|n| {
            let id = identity(n.api, to);
            // SAFETY: the identity and the bytes live through the call, which copies them.
            unsafe {
                (n.api.send_message_to_user)(n.messages, &id, bytes.as_ptr().cast::<c_void>(), len, flags, channel)
            }
        })
        .unwrap_or(0)
    }

    /// The messages waiting on `channel`, at most `max`, in the order they came; each released once copied.
    pub fn receive_messages(&self, channel: i32, max: usize) -> Vec<Message> {
        self.net(|n| {
            let mut ptrs = vec![std::ptr::null_mut::<u8>(); max];
            // SAFETY: the out array holds `max` pointers; each message Steam gives is read at its struct's offsets
            // (its data pointer and size, its peer's SteamID64) and released once.
            unsafe {
                let got = (n.api.receive_messages_on_channel)(
                    n.messages,
                    channel,
                    ptrs.as_mut_ptr(),
                    i32::try_from(max).unwrap_or(i32::MAX),
                );
                let mut out = Vec::new();
                for &m in ptrs.iter().take(usize::try_from(got).unwrap_or(0)) {
                    if m.is_null() {
                        continue;
                    }
                    let data = m.add(sdk::MESSAGE_DATA).cast::<*const u8>().read_unaligned();
                    let size = m.add(sdk::MESSAGE_SIZE).cast::<i32>().read_unaligned();
                    let peer = m.add(sdk::MESSAGE_PEER).cast::<Identity>();
                    let from = (n.api.identity_steam_id)(peer);
                    let bytes = if data.is_null() || size <= 0 {
                        Vec::new()
                    } else {
                        std::slice::from_raw_parts(data, size as usize).to_vec()
                    };
                    (n.api.message_release)(m);
                    out.push(Message { from, bytes });
                }
                out
            }
        })
        .unwrap_or_default()
    }

    /// AcceptSessionWithUser: a peer's session request taken.
    pub fn accept_session(&self, peer: u64) -> bool {
        self.net(|n| {
            let id = identity(n.api, peer);
            // SAFETY: the identity lives through the call.
            unsafe { (n.api.accept_session_with_user)(n.messages, &id) }
        })
        .unwrap_or(false)
    }

    /// CloseSessionWithUser: the session ended, its messages waiting dropped.
    pub fn close_session(&self, peer: u64) {
        self.net(|n| {
            let id = identity(n.api, peer);
            // SAFETY: as accept_session.
            unsafe { (n.api.close_session_with_user)(n.messages, &id) }
        });
    }

    /// A peer's session (None: there is none).
    pub fn session_state(&self, peer: u64) -> Option<SessionState> {
        self.net(|n| {
            let id = identity(n.api, peer);
            let mut info = vec![0u8; sdk::CONNECTION_INFO_SIZE];
            // SAFETY: the info buffer is SteamNetConnectionInfo_t's size; the quick status is not asked for (null).
            let state =
                unsafe { (n.api.session_connection_info)(n.messages, &id, info.as_mut_ptr(), std::ptr::null_mut()) };
            let flags = sdk::u32_at(&info, sdk::CONNECTION_INFO_FLAGS) as i32;
            (state != 0).then_some(SessionState { state, relayed: flags & sdk::CONNECTION_RELAYED != 0 })
        })
        .flatten()
    }

    /// The sessions opened from now on: through Valve's relays alone (false: a direct route where the two networks
    /// allow one, ICE on public and private addresses). False: Steam refused the setting.
    pub fn set_direct(&self, direct: bool) -> bool {
        let v = if direct { sdk::ICE_PUBLIC | sdk::ICE_PRIVATE } else { sdk::ICE_DISABLE };
        // SAFETY: the networking utils' global setting.
        self.net(|n| unsafe { (n.api.set_global_config_int32)(n.net_utils, sdk::CONFIG_ICE_ENABLE, v) })
            .unwrap_or(false)
    }

    /// Starts the relay network's set-up now (else the first session waits on it).
    pub fn init_relay_network(&self) {
        // SAFETY: the networking utils' call.
        self.net(|n| unsafe { (n.api.init_relay_network_access)(n.net_utils) });
    }
}
