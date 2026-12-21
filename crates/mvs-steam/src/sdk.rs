//! steam_api64.dll's flat C API (`steam_api_flat.h`, Steamworks SDK 1.62) as far as the fork calls it: the functions
//! bound at run time, the callback ids and constants used by name, and the byte offsets of the callback structs read.
//!
//! The callback structs are read from their bytes at the offsets below rather than restated `#[repr(C)]`: Steam packs
//! them by its own pragma (`VALVE_CALLBACK_PACK_LARGE`). Every size, offset and constant here was printed by a probe
//! compiled with MSVC against the SDK's headers, and the tests pin them.

use std::ffi::{c_char, c_void};
use std::path::Path;

use libloading::Library;

/// An ISteam* interface pointer.
pub type Iface = *mut c_void;
/// HSteamPipe.
pub type Pipe = i32;
/// SteamAPICall_t (0: k_uAPICallInvalid).
pub type ApiCall = u64;

/// The DLL's name on Windows.
pub const DLL: &str = "steam_api64.dll";

// ESteamAPIInitResult
pub const INIT_OK: i32 = 0;
/// k_cchMaxSteamErrMsg: SteamErrMsg's length.
pub const ERR_MSG_LEN: usize = 1024;

// k_iCallback of the callbacks read.
pub const CB_PERSONA_STATE_CHANGE: i32 = 304;
pub const CB_GAME_OVERLAY_ACTIVATED: i32 = 331;
pub const CB_GAME_LOBBY_JOIN_REQUESTED: i32 = 333;
pub const CB_FRIEND_RICH_PRESENCE_UPDATE: i32 = 336;
pub const CB_GAME_RICH_PRESENCE_JOIN_REQUESTED: i32 = 337;
pub const CB_LOBBY_INVITE: i32 = 503;
pub const CB_LOBBY_ENTER: i32 = 504;
pub const CB_LOBBY_DATA_UPDATE: i32 = 505;
pub const CB_LOBBY_CHAT_UPDATE: i32 = 506;
pub const CB_LOBBY_MATCH_LIST: i32 = 510;
pub const CB_LOBBY_CREATED: i32 = 513;
pub const CB_API_CALL_COMPLETED: i32 = 703;
pub const CB_MESSAGES_SESSION_REQUEST: i32 = 1251;
pub const CB_MESSAGES_SESSION_FAILED: i32 = 1252;

// CallbackMsg_t: { HSteamUser m_hSteamUser; int m_iCallback; uint8 *m_pubParam; int m_cubParam; }
pub const CALLBACK_MSG_SIZE: usize = 24;
pub const CALLBACK_MSG_ID: usize = 4;
pub const CALLBACK_MSG_PARAM: usize = 8;
pub const CALLBACK_MSG_LEN: usize = 16;

// SteamAPICallCompleted_t: { SteamAPICall_t m_hAsyncCall; int m_iCallback; uint32 m_cubParam; }
pub const CALL_COMPLETED_CALL: usize = 0;
pub const CALL_COMPLETED_ID: usize = 8;
pub const CALL_COMPLETED_LEN: usize = 12;

// LobbyCreated_t (513, 16 bytes): m_eResult @0, m_ulSteamIDLobby @8.
pub const LOBBY_CREATED_SIZE: usize = 16;
pub const LOBBY_CREATED_RESULT: usize = 0;
pub const LOBBY_CREATED_LOBBY: usize = 8;
// LobbyMatchList_t (510, 4 bytes): m_nLobbiesMatching @0.
pub const LOBBY_MATCH_LIST_SIZE: usize = 4;
// LobbyEnter_t (504, 24 bytes): m_ulSteamIDLobby @0, m_EChatRoomEnterResponse @16.
pub const LOBBY_ENTER_SIZE: usize = 24;
pub const LOBBY_ENTER_LOBBY: usize = 0;
pub const LOBBY_ENTER_RESPONSE: usize = 16;
// LobbyChatUpdate_t (506, 32 bytes): lobby @0, user changed @8, making the change @16, state change flags @24.
pub const LOBBY_CHAT_UPDATE_LOBBY: usize = 0;
pub const LOBBY_CHAT_UPDATE_USER: usize = 8;
pub const LOBBY_CHAT_UPDATE_FLAGS: usize = 24;
// LobbyDataUpdate_t (505, 24 bytes): lobby @0, member @8 (the lobby's id: the lobby's own data changed).
pub const LOBBY_DATA_UPDATE_LOBBY: usize = 0;
pub const LOBBY_DATA_UPDATE_MEMBER: usize = 8;
// LobbyInvite_t (503, 24 bytes): user @0, lobby @8.
pub const LOBBY_INVITE_USER: usize = 0;
pub const LOBBY_INVITE_LOBBY: usize = 8;
// GameLobbyJoinRequested_t (333, 16 bytes): lobby @0, friend @8.
pub const LOBBY_JOIN_REQUESTED_LOBBY: usize = 0;
pub const LOBBY_JOIN_REQUESTED_FRIEND: usize = 8;
// GameRichPresenceJoinRequested_t (337, 264 bytes): friend @0, m_rgchConnect[256] @8.
pub const RP_JOIN_REQUESTED_FRIEND: usize = 0;
pub const RP_JOIN_REQUESTED_CONNECT: usize = 8;
pub const RP_JOIN_REQUESTED_CONNECT_LEN: usize = 256;
// GameOverlayActivated_t (331, 12 bytes): m_bActive @0.
pub const OVERLAY_ACTIVE: usize = 0;
// PersonaStateChange_t (304, 16 bytes): m_ulSteamID @0.
// FriendRichPresenceUpdate_t (336, 12 bytes): m_steamIDFriend @0.
pub const FRIEND_ID: usize = 0;

// FriendGameInfo_t (24 bytes): m_gameID (CGameID) @0.
pub const FRIEND_GAME_INFO_SIZE: usize = 24;

// SteamNetworkingIdentity (136 bytes): m_eType @0, m_steamID64 @8.
pub const IDENTITY_SIZE: usize = 136;
pub const IDENTITY_STEAM_ID: usize = 8;
// SteamNetworkingMessage_t: m_pData @0, m_cbSize @8, m_identityPeer @16, m_nChannel @192.
pub const MESSAGE_DATA: usize = 0;
pub const MESSAGE_SIZE: usize = 8;
pub const MESSAGE_PEER: usize = 16;
pub const MESSAGE_CHANNEL: usize = 192;
// SteamNetworkingMessagesSessionRequest_t (1251): m_identityRemote @0.
// SteamNetworkingMessagesSessionFailed_t (1252): m_info @0, a SteamNetConnectionInfo_t (696 bytes):
// m_identityRemote @0, m_eState @176, m_eEndReason @180, m_nFlags @440.
pub const CONNECTION_INFO_SIZE: usize = 696;
pub const CONNECTION_INFO_STATE: usize = 176;
pub const CONNECTION_INFO_FLAGS: usize = 440;
/// SteamNetConnectionRealTimeStatus_t's size (asked for as null: not read).
pub const REAL_TIME_STATUS_SIZE: usize = 120;

// Constants.
/// EFriendFlags k_EFriendFlagImmediate: the player's friends.
pub const FRIEND_FLAG_IMMEDIATE: i32 = 4;
// ELobbyType
pub const LOBBY_PRIVATE: i32 = 0;
pub const LOBBY_PUBLIC: i32 = 2;
/// ELobbyComparison k_ELobbyComparisonEqual.
pub const LOBBY_EQUAL: i32 = 0;
/// ELobbyDistanceFilter k_ELobbyDistanceFilterWorldwide.
pub const LOBBY_WORLDWIDE: i32 = 3;
/// k_EChatRoomEnterResponseSuccess.
pub const ENTER_SUCCESS: u32 = 1;
/// EResult k_EResultOK.
pub const RESULT_OK: i32 = 1;
// EChatMemberStateChange
pub const MEMBER_ENTERED: u32 = 1;
// k_nSteamNetworkingSend_*
pub const SEND_UNRELIABLE: i32 = 0;
pub const SEND_NO_NAGLE: i32 = 1;
pub const SEND_RELIABLE: i32 = 8;
pub const SEND_AUTO_RESTART: i32 = 32;
/// k_ESteamNetworkingConfig_P2P_Transport_ICE_Enable, and its values.
pub const CONFIG_ICE_ENABLE: i32 = 104;
pub const ICE_DISABLE: i32 = 0;
pub const ICE_PRIVATE: i32 = 2;
pub const ICE_PUBLIC: i32 = 4;
/// k_nSteamNetworkConnectionInfoFlags_Relayed.
pub const CONNECTION_RELAYED: i32 = 16;
// ESteamNetworkingConnectionState
pub const STATE_CONNECTED: i32 = 3;
pub const STATE_CLOSED_BY_PEER: i32 = 4;
pub const STATE_PROBLEM: i32 = 5;
/// k_cchMaxRichPresenceValueLength: a rich presence value's bytes, its NUL included.
pub const RICH_PRESENCE_VALUE_MAX: usize = 256;

/// A SteamNetworkingIdentity, aligned as the C struct (its union holds a uint64).
#[repr(C, align(8))]
pub struct Identity(pub [u8; IDENTITY_SIZE]);

/// The DLL's functions the fork calls.
#[allow(clippy::type_complexity)]
pub struct Api {
    _lib: Library,
    pub init_flat: unsafe extern "C" fn(*mut c_char) -> i32,
    pub shutdown: unsafe extern "C" fn(),
    pub get_pipe: unsafe extern "C" fn() -> Pipe,
    pub dispatch_init: unsafe extern "C" fn(),
    pub dispatch_run_frame: unsafe extern "C" fn(Pipe),
    pub dispatch_next: unsafe extern "C" fn(Pipe, *mut u8) -> bool,
    pub dispatch_free_last: unsafe extern "C" fn(Pipe),
    pub dispatch_call_result: unsafe extern "C" fn(Pipe, ApiCall, *mut c_void, i32, i32, *mut bool) -> bool,

    pub friends_v018: unsafe extern "C" fn() -> Iface,
    pub user_v023: unsafe extern "C" fn() -> Iface,
    pub utils_v010: unsafe extern "C" fn() -> Iface,
    pub matchmaking_v009: unsafe extern "C" fn() -> Iface,
    pub messages_v002: unsafe extern "C" fn() -> Iface,
    pub net_utils_v004: unsafe extern "C" fn() -> Iface,
    pub input_v006: unsafe extern "C" fn() -> Iface,
    pub install_path: unsafe extern "C" fn() -> *const c_char,
    pub input_init: unsafe extern "C" fn(Iface, bool) -> bool,
    pub input_manifest: unsafe extern "C" fn(Iface, *const c_char) -> bool,
    pub input_run_frame: unsafe extern "C" fn(Iface, bool),

    pub user_steam_id: unsafe extern "C" fn(Iface) -> u64,
    pub user_logged_on: unsafe extern "C" fn(Iface) -> bool,
    pub utils_app_id: unsafe extern "C" fn(Iface) -> u32,

    pub persona_name: unsafe extern "C" fn(Iface) -> *const c_char,
    pub friend_count: unsafe extern "C" fn(Iface, i32) -> i32,
    pub friend_by_index: unsafe extern "C" fn(Iface, i32, i32) -> u64,
    pub friend_persona_name: unsafe extern "C" fn(Iface, u64) -> *const c_char,
    pub friend_game_played: unsafe extern "C" fn(Iface, u64, *mut u8) -> bool,
    pub friend_rich_presence: unsafe extern "C" fn(Iface, u64, *const c_char) -> *const c_char,
    pub request_friend_rich_presence: unsafe extern "C" fn(Iface, u64),
    pub set_rich_presence: unsafe extern "C" fn(Iface, *const c_char, *const c_char) -> bool,
    pub clear_rich_presence: unsafe extern "C" fn(Iface),
    pub invite_user_to_game: unsafe extern "C" fn(Iface, u64, *const c_char) -> bool,
    pub overlay_invite_dialog: unsafe extern "C" fn(Iface, u64),

    pub create_lobby: unsafe extern "C" fn(Iface, i32, i32) -> ApiCall,
    pub request_lobby_list: unsafe extern "C" fn(Iface) -> ApiCall,
    pub lobby_list_string_filter: unsafe extern "C" fn(Iface, *const c_char, *const c_char, i32),
    pub lobby_list_count_filter: unsafe extern "C" fn(Iface, i32),
    pub lobby_list_distance_filter: unsafe extern "C" fn(Iface, i32),
    pub lobby_list_slots_filter: unsafe extern "C" fn(Iface, i32),
    pub lobby_by_index: unsafe extern "C" fn(Iface, i32) -> u64,
    pub join_lobby: unsafe extern "C" fn(Iface, u64) -> ApiCall,
    pub leave_lobby: unsafe extern "C" fn(Iface, u64),
    pub set_lobby_data: unsafe extern "C" fn(Iface, u64, *const c_char, *const c_char) -> bool,
    pub lobby_data: unsafe extern "C" fn(Iface, u64, *const c_char) -> *const c_char,
    pub set_lobby_type: unsafe extern "C" fn(Iface, u64, i32) -> bool,
    pub set_lobby_joinable: unsafe extern "C" fn(Iface, u64, bool) -> bool,
    pub lobby_member_count: unsafe extern "C" fn(Iface, u64) -> i32,
    pub lobby_member_by_index: unsafe extern "C" fn(Iface, u64, i32) -> u64,
    pub lobby_owner: unsafe extern "C" fn(Iface, u64) -> u64,
    pub lobby_member_limit: unsafe extern "C" fn(Iface, u64) -> i32,
    pub invite_user_to_lobby: unsafe extern "C" fn(Iface, u64, u64) -> bool,

    pub send_message_to_user: unsafe extern "C" fn(Iface, *const Identity, *const c_void, u32, i32, i32) -> i32,
    pub receive_messages_on_channel: unsafe extern "C" fn(Iface, i32, *mut *mut u8, i32) -> i32,
    pub accept_session_with_user: unsafe extern "C" fn(Iface, *const Identity) -> bool,
    pub close_session_with_user: unsafe extern "C" fn(Iface, *const Identity) -> bool,
    pub session_connection_info: unsafe extern "C" fn(Iface, *const Identity, *mut u8, *mut u8) -> i32,
    pub message_release: unsafe extern "C" fn(*mut u8),

    pub init_relay_network_access: unsafe extern "C" fn(Iface),
    pub set_global_config_int32: unsafe extern "C" fn(Iface, i32, i32) -> bool,
    pub identity_set_steam_id: unsafe extern "C" fn(*mut Identity, u64),
    pub identity_steam_id: unsafe extern "C" fn(*const Identity) -> u64,
}

impl Api {
    /// The DLL at `path` loaded and its functions bound; the reason when it cannot be (not there, an older SDK's).
    pub fn load(path: &Path) -> Result<Api, String> {
        // SAFETY: loading Valve's DLL runs its initialisers, which have no requirements of the caller; each symbol
        // is bound to the C signature steam_api_flat.h gives it.
        unsafe {
            let lib = Library::new(path).map_err(|e| format!("{} could not be loaded: {e}", path.display()))?;
            macro_rules! f {
                ($name:literal) => {
                    *lib.get(concat!($name, "\0").as_bytes()).map_err(|e| format!("{}: {e}", $name))?
                };
            }
            Ok(Api {
                init_flat: f!("SteamAPI_InitFlat"),
                shutdown: f!("SteamAPI_Shutdown"),
                get_pipe: f!("SteamAPI_GetHSteamPipe"),
                dispatch_init: f!("SteamAPI_ManualDispatch_Init"),
                dispatch_run_frame: f!("SteamAPI_ManualDispatch_RunFrame"),
                dispatch_next: f!("SteamAPI_ManualDispatch_GetNextCallback"),
                dispatch_free_last: f!("SteamAPI_ManualDispatch_FreeLastCallback"),
                dispatch_call_result: f!("SteamAPI_ManualDispatch_GetAPICallResult"),
                friends_v018: f!("SteamAPI_SteamFriends_v018"),
                user_v023: f!("SteamAPI_SteamUser_v023"),
                utils_v010: f!("SteamAPI_SteamUtils_v010"),
                matchmaking_v009: f!("SteamAPI_SteamMatchmaking_v009"),
                messages_v002: f!("SteamAPI_SteamNetworkingMessages_SteamAPI_v002"),
                net_utils_v004: f!("SteamAPI_SteamNetworkingUtils_SteamAPI_v004"),
                input_v006: f!("SteamAPI_SteamInput_v006"),
                install_path: f!("SteamAPI_GetSteamInstallPath"),
                input_init: f!("SteamAPI_ISteamInput_Init"),
                input_manifest: f!("SteamAPI_ISteamInput_SetInputActionManifestFilePath"),
                input_run_frame: f!("SteamAPI_ISteamInput_RunFrame"),
                user_steam_id: f!("SteamAPI_ISteamUser_GetSteamID"),
                user_logged_on: f!("SteamAPI_ISteamUser_BLoggedOn"),
                utils_app_id: f!("SteamAPI_ISteamUtils_GetAppID"),
                persona_name: f!("SteamAPI_ISteamFriends_GetPersonaName"),
                friend_count: f!("SteamAPI_ISteamFriends_GetFriendCount"),
                friend_by_index: f!("SteamAPI_ISteamFriends_GetFriendByIndex"),
                friend_persona_name: f!("SteamAPI_ISteamFriends_GetFriendPersonaName"),
                friend_game_played: f!("SteamAPI_ISteamFriends_GetFriendGamePlayed"),
                friend_rich_presence: f!("SteamAPI_ISteamFriends_GetFriendRichPresence"),
                request_friend_rich_presence: f!("SteamAPI_ISteamFriends_RequestFriendRichPresence"),
                set_rich_presence: f!("SteamAPI_ISteamFriends_SetRichPresence"),
                clear_rich_presence: f!("SteamAPI_ISteamFriends_ClearRichPresence"),
                invite_user_to_game: f!("SteamAPI_ISteamFriends_InviteUserToGame"),
                overlay_invite_dialog: f!("SteamAPI_ISteamFriends_ActivateGameOverlayInviteDialog"),
                create_lobby: f!("SteamAPI_ISteamMatchmaking_CreateLobby"),
                request_lobby_list: f!("SteamAPI_ISteamMatchmaking_RequestLobbyList"),
                lobby_list_string_filter: f!("SteamAPI_ISteamMatchmaking_AddRequestLobbyListStringFilter"),
                lobby_list_count_filter: f!("SteamAPI_ISteamMatchmaking_AddRequestLobbyListResultCountFilter"),
                lobby_list_distance_filter: f!("SteamAPI_ISteamMatchmaking_AddRequestLobbyListDistanceFilter"),
                lobby_list_slots_filter: f!("SteamAPI_ISteamMatchmaking_AddRequestLobbyListFilterSlotsAvailable"),
                lobby_by_index: f!("SteamAPI_ISteamMatchmaking_GetLobbyByIndex"),
                join_lobby: f!("SteamAPI_ISteamMatchmaking_JoinLobby"),
                leave_lobby: f!("SteamAPI_ISteamMatchmaking_LeaveLobby"),
                set_lobby_data: f!("SteamAPI_ISteamMatchmaking_SetLobbyData"),
                lobby_data: f!("SteamAPI_ISteamMatchmaking_GetLobbyData"),
                set_lobby_type: f!("SteamAPI_ISteamMatchmaking_SetLobbyType"),
                set_lobby_joinable: f!("SteamAPI_ISteamMatchmaking_SetLobbyJoinable"),
                lobby_member_count: f!("SteamAPI_ISteamMatchmaking_GetNumLobbyMembers"),
                lobby_member_by_index: f!("SteamAPI_ISteamMatchmaking_GetLobbyMemberByIndex"),
                lobby_owner: f!("SteamAPI_ISteamMatchmaking_GetLobbyOwner"),
                lobby_member_limit: f!("SteamAPI_ISteamMatchmaking_GetLobbyMemberLimit"),
                invite_user_to_lobby: f!("SteamAPI_ISteamMatchmaking_InviteUserToLobby"),
                send_message_to_user: f!("SteamAPI_ISteamNetworkingMessages_SendMessageToUser"),
                receive_messages_on_channel: f!("SteamAPI_ISteamNetworkingMessages_ReceiveMessagesOnChannel"),
                accept_session_with_user: f!("SteamAPI_ISteamNetworkingMessages_AcceptSessionWithUser"),
                close_session_with_user: f!("SteamAPI_ISteamNetworkingMessages_CloseSessionWithUser"),
                session_connection_info: f!("SteamAPI_ISteamNetworkingMessages_GetSessionConnectionInfo"),
                message_release: f!("SteamAPI_SteamNetworkingMessage_t_Release"),
                init_relay_network_access: f!("SteamAPI_ISteamNetworkingUtils_InitRelayNetworkAccess"),
                set_global_config_int32: f!("SteamAPI_ISteamNetworkingUtils_SetGlobalConfigValueInt32"),
                identity_set_steam_id: f!("SteamAPI_SteamNetworkingIdentity_SetSteamID64"),
                identity_steam_id: f!("SteamAPI_SteamNetworkingIdentity_GetSteamID64"),
                _lib: lib,
            })
        }
    }
}

/// A little-endian u64 at `at` of a callback's bytes (0 when they are too short).
pub fn u64_at(b: &[u8], at: usize) -> u64 {
    b.get(at..at + 8).map_or(0, |s| u64::from_le_bytes(s.try_into().expect("8 bytes")))
}

/// A little-endian u32 at `at` (0 when the bytes are too short).
pub fn u32_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |s| u32::from_le_bytes(s.try_into().expect("4 bytes")))
}

/// A NUL-ended string of at most `len` bytes at `at`, read as UTF-8 with the bad bytes replaced.
pub fn str_at(b: &[u8], at: usize, len: usize) -> String {
    let s = b.get(at..b.len().min(at + len)).unwrap_or_default();
    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf8_lossy(&s[..end]).into_owned()
}

/// CGameID's app id: its low 24 bits, for a game id of the app kind (k_EGameIDTypeApp, bits 24-31 zero); None for a
/// mod, shortcut or P2P id.
pub fn game_app(game_id: u64) -> Option<u32> {
    ((game_id >> 24) & 0xff == 0).then_some((game_id & 0x00ff_ffff) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pins the probe printed for the 1.62 headers (MSVC x64).
    #[test]
    fn struct_layouts_match_the_headers() {
        assert_eq!(CALLBACK_MSG_SIZE, 24);
        assert_eq!((CALLBACK_MSG_ID, CALLBACK_MSG_PARAM, CALLBACK_MSG_LEN), (4, 8, 16));
        assert_eq!((CALL_COMPLETED_CALL, CALL_COMPLETED_ID, CALL_COMPLETED_LEN), (0, 8, 12));
        assert_eq!((LOBBY_CREATED_SIZE, LOBBY_CREATED_RESULT, LOBBY_CREATED_LOBBY), (16, 0, 8));
        assert_eq!((LOBBY_ENTER_SIZE, LOBBY_ENTER_LOBBY, LOBBY_ENTER_RESPONSE), (24, 0, 16));
        assert_eq!((LOBBY_CHAT_UPDATE_LOBBY, LOBBY_CHAT_UPDATE_USER, LOBBY_CHAT_UPDATE_FLAGS), (0, 8, 24));
        assert_eq!((RP_JOIN_REQUESTED_FRIEND, RP_JOIN_REQUESTED_CONNECT, RP_JOIN_REQUESTED_CONNECT_LEN), (0, 8, 256));
        assert_eq!(FRIEND_GAME_INFO_SIZE, 24);
        assert_eq!(std::mem::size_of::<Identity>(), IDENTITY_SIZE);
        assert_eq!(std::mem::align_of::<Identity>(), 8);
        assert_eq!((MESSAGE_DATA, MESSAGE_SIZE, MESSAGE_PEER, MESSAGE_CHANNEL), (0, 8, 16, 192));
        assert_eq!((CONNECTION_INFO_SIZE, CONNECTION_INFO_STATE, CONNECTION_INFO_FLAGS), (696, 176, 440));
    }

    #[test]
    fn callback_bytes_read_as_the_structs() {
        let mut b = vec![0u8; 264];
        b[..8].copy_from_slice(&76561197960287930u64.to_le_bytes());
        b[8..8 + 5].copy_from_slice(b"+join");
        assert_eq!(u64_at(&b, RP_JOIN_REQUESTED_FRIEND), 76561197960287930);
        assert_eq!(str_at(&b, RP_JOIN_REQUESTED_CONNECT, RP_JOIN_REQUESTED_CONNECT_LEN), "+join");
        // (short bytes read as zero, never past their end)
        assert_eq!(u64_at(&b[..4], 0), 0);
        assert_eq!(u32_at(&[1, 0, 0, 0], 0), 1);
        assert_eq!(str_at(b"abc", 0, 256), "abc");
    }

    /// Every function binds in the local copy of the DLL (loaded only: no sign-in, no Steam client needed). The DLL is
    /// Valve's and never committed (third_party/steam/README.md): with no copy there, the test says so and passes.
    #[cfg(windows)]
    #[test]
    fn every_function_binds_in_the_dll() {
        let dll = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/steam").join(DLL);
        if !dll.is_file() {
            eprintln!("no {} here: not checked (third_party/steam/README.md)", dll.display());
            return;
        }
        crate::valve_dll(&dll).expect("the local copy is Valve's");
        if let Err(e) = Api::load(&dll) {
            panic!("{e}");
        }
    }

    #[test]
    fn a_game_id_names_its_app() {
        assert_eq!(game_app(480), Some(480));
        // (a mod's or a shortcut's id has its type in bits 24-31)
        assert_eq!(game_app(480 | (2 << 24)), None);
        assert_eq!(game_app(0), Some(0));
    }
}
