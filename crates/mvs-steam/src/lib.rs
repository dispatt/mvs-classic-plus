//! (the fork's own) Steam for the game: Valve's steam_api64.dll (the Steam package's, or beside the exe; only a copy
//! whose SHA-256 is one of [`VALVE_DLL_SHA256`]) loaded at run time, signed in to the Steam client that runs on this
//! PC under the app id of `steam_appid.txt` beside the exe (480, Valve's Spacewar, when there is none). Signed in, Steam counts the hours played, draws its overlay over the game (Shift+Tab) and lists the friends;
//! with no DLL, no Steam client or Steam refusing, the game runs as it does without Steam.
//!
//! One `Steam` per process ([`start`], then [`get`]). Its callbacks come by manual dispatch: [`Steam::pump`] takes
//! them, whichever thread calls it (one at a time), and keeps what each reader asks for: the overlay's state, the
//! friends' changes, the join requests and the API calls' results.

pub mod input;
pub mod net;
pub mod sdk;

use std::collections::{HashMap, VecDeque};
use std::ffi::{CStr, CString, c_char};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};
use std::time::{Duration, Instant};

use sdk::{Api, ApiCall, Iface, Pipe};

/// Valve's test app (Spacewar), whose id the fork runs under when no `steam_appid.txt` names another.
pub const SPACEWAR: u32 = 480;
/// The SHA-256 (lower-case hex) of each steam_api64.dll the game loads: Valve's, as the Steamworks SDK ships it
/// (third_party/steam/README.md). Any other file is refused, so a package cannot hand the game other code.
pub const VALVE_DLL_SHA256: &[&str] = &[
    // SDK 1.62's win64 runtime, file version 10.51.08.25
    "eb17909a76668cf9ae0b92a618a34a50f6c73d3a6787cb4dd8ce36a8b10bfb75",
];
/// The DLL's file name.
pub const DLL: &str = sdk::DLL;

/// The SHA-256 of the file `p`, lower-case hex.
pub fn sha256_file(p: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Whether `p` is one of Valve's DLLs the game loads ([`VALVE_DLL_SHA256`]); why not when it is not.
pub fn valve_dll(p: &Path) -> Result<(), String> {
    let hash = sha256_file(p).map_err(|e| format!("{}: {e}", p.display()))?;
    if VALVE_DLL_SHA256.contains(&hash.as_str()) {
        Ok(())
    } else {
        Err(format!("{} is not Valve's {DLL} (SHA-256 {hash})", p.display()))
    }
}

/// The file beside the exe that names the app id.
pub const APP_ID_FILE: &str = "steam_appid.txt";
/// The rich presence keys a player of the fork publishes: the fork's presence format, and this player's id on the
/// relay (what an invite is sent to).
pub const KEY_FORK: &str = "mvsc";
pub const KEY_RELAY_ID: &str = "mvsc_me";
/// Steam's own key: the line its friends list shows under the name (a game with no localized rich presence).
pub const KEY_STATUS: &str = "status";
/// A net backend's invite's connect string starts so (its payload follows).
pub const INVITE_PREFIX: &str = "mvsc:";
/// A friend's rich presence is asked again at most this often.
const PRESENCE_ASK_EVERY: Duration = Duration::from_secs(30);
/// The most callbacks kept for a reader that does not take them (the oldest dropped first).
const KEPT_MAX: usize = 4096;

/// A callback as Steam gave it: its id (`sdk::CB_*`) and its struct's bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Callback {
    pub id: i32,
    pub data: Vec<u8>,
}

/// A friend who plays the fork now, as their rich presence says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Friend {
    pub steam_id: u64,
    /// Their Steam name.
    pub name: String,
    /// Their id on their relay ('' while their rich presence is not known yet).
    pub relay_id: String,
}

/// A friend's game and presence as the friends list reads them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FriendSeen {
    pub steam_id: u64,
    pub name: String,
    /// The app their game runs as (None: none, or not an app).
    pub app: Option<u32>,
    /// Their KEY_FORK and KEY_RELAY_ID (None: not published).
    pub fork: Option<String>,
    pub relay_id: Option<String>,
}

/// The friends playing the fork, of every friend seen: in `app` and publishing KEY_FORK, by name (case left as is),
/// then id.
pub fn fork_friends(seen: &[FriendSeen], app: u32) -> Vec<Friend> {
    let mut out: Vec<Friend> = seen
        .iter()
        .filter(|f| f.app == Some(app) && f.fork.is_some())
        .map(|f| Friend {
            steam_id: f.steam_id,
            name: f.name.clone(),
            relay_id: f.relay_id.clone().unwrap_or_default(),
        })
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.steam_id.cmp(&b.steam_id)));
    out
}

/// The app id `steam_appid.txt` names (its first word; SPACEWAR when the file is missing or unreadable).
pub fn app_id_of(text: Option<&str>) -> u32 {
    text.and_then(|t| t.split_whitespace().next()).and_then(|w| w.parse().ok()).filter(|&n| n > 0).unwrap_or(SPACEWAR)
}

/// What the dispatch keeps for its readers.
#[derive(Default)]
struct Kept {
    /// The callbacks a net backend reads (the lobbies', the messages' sessions'), while one is listening.
    net: VecDeque<Callback>,
    net_listening: bool,
    /// The API calls' results: the call's struct bytes, or None when Steam says it failed.
    results: HashMap<ApiCall, Option<Vec<u8>>>,
    /// The connect strings of the join requests (GameRichPresenceJoinRequested_t) and the lobbies of the lobby join
    /// requests (GameLobbyJoinRequested_t), for the game.
    joins: VecDeque<Join>,
    /// When each friend's rich presence was last asked for.
    asked: HashMap<u64, Instant>,
}

/// A join the player chose in Steam's overlay or friends list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Join {
    /// A friend's rich presence `connect` string.
    Connect { friend: u64, connect: String },
    /// A friend's Steam lobby.
    Lobby { friend: u64, lobby: u64 },
}

/// Steam, signed in.
pub struct Steam {
    api: Api,
    pipe: Pipe,
    pub app: u32,
    friends: Iface,
    user: Iface,
    matchmaking: Iface,
    messages: Iface,
    net_utils: Iface,
    input: Iface,
    /// Steam Input is started (`pads_as_gamepads`): its frame is run with the game's.
    input_on: AtomicBool,
    kept: Mutex<Kept>,
    overlay: AtomicBool,
    friends_changed: AtomicBool,
    /// False once shut down: no call is made after (read for each call, written once).
    up: RwLock<bool>,
}

// SAFETY: the ISteam* interfaces Steam gives may be called from any thread (Valve's threading notes: the client
// interfaces are thread safe); the manual dispatch, which is not, runs under `kept`'s lock.
unsafe impl Send for Steam {}
// SAFETY: as Send.
unsafe impl Sync for Steam {}

static STEAM: OnceLock<Arc<Steam>> = OnceLock::new();

/// The process's Steam, once [`start`] signed in.
pub fn get() -> Option<Arc<Steam>> {
    STEAM.get().cloned()
}

/// Signs in to Steam with Valve's DLL `dll` ([`valve_dll`]) as the app `app`: the process's Steam from here on.
/// Called once, before the window's device is made (so the overlay can hook it). The reason when it is not signed
/// in: no DLL, not Valve's, no Steam client running, Steam's refusal.
pub fn start(dll: &Path, app: u32) -> Result<Arc<Steam>, String> {
    if let Some(s) = get() {
        return Ok(s);
    }
    if !dll.is_file() {
        return Err(format!("no {DLL} ({})", dll.display()));
    }
    valve_dll(dll)?;
    // The app id as Steam's launch sets it, read by SteamAPI_Init: the game is started by the launcher, not by
    // Steam, and steam_appid.txt is read from the working folder alone.
    // SAFETY: called on the main thread before the game starts its others (the window, audio and net threads).
    unsafe {
        std::env::set_var("SteamAppId", app.to_string());
        std::env::set_var("SteamGameId", app.to_string());
    }
    let api = Api::load(dll)?;
    let mut err = [0 as c_char; sdk::ERR_MSG_LEN];
    // SAFETY: the flat API's own sign-in; `err` is the SteamErrMsg it writes.
    let r = unsafe { (api.init_flat)(err.as_mut_ptr()) };
    if r != sdk::INIT_OK {
        // SAFETY: Steam writes a NUL-ended message into err (zeroed: an empty one when it writes none).
        let why = unsafe { CStr::from_ptr(err.as_ptr()) }.to_string_lossy().into_owned();
        return Err(if why.is_empty() { format!("Steam refused (result {r})") } else { why });
    }
    // SAFETY: after SteamAPI_Init, as steam_api.h asks of the manual dispatch's start and of the interfaces' getters.
    let s = unsafe {
        (api.dispatch_init)();
        let pipe = (api.get_pipe)();
        let utils = (api.utils_v010)();
        let app = if utils.is_null() { app } else { (api.utils_app_id)(utils) };
        Steam {
            pipe,
            app,
            friends: (api.friends_v018)(),
            user: (api.user_v023)(),
            matchmaking: (api.matchmaking_v009)(),
            messages: (api.messages_v002)(),
            net_utils: (api.net_utils_v004)(),
            input: (api.input_v006)(),
            input_on: AtomicBool::new(false),
            api,
            kept: Mutex::new(Kept::default()),
            overlay: AtomicBool::new(false),
            friends_changed: AtomicBool::new(true),
            up: RwLock::new(true),
        }
    };
    if s.friends.is_null() || s.user.is_null() || s.matchmaking.is_null() {
        // SAFETY: signed in above; nothing else holds the API yet.
        unsafe { (s.api.shutdown)() };
        return Err("Steam gave no friends, user or matchmaking interface".to_owned());
    }
    let s = Arc::new(s);
    Ok(STEAM.get_or_init(|| s).clone())
}

/// A string for C (one with a NUL in it is cut there).
fn c(s: &str) -> CString {
    CString::new(s.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

/// A C string Steam owns, copied (None for a null pointer).
///
/// # Safety
/// `p` is null or a NUL-ended string that stays valid for the call.
unsafe fn owned(p: *const c_char) -> Option<String> {
    // SAFETY: as the caller promises.
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
}

impl Steam {
    /// Runs `f` on the API while it is up (None after the shutdown).
    fn with<R>(&self, f: impl FnOnce(&Api) -> R) -> Option<R> {
        let up = self.up.read().unwrap_or_else(PoisonError::into_inner);
        (*up).then(|| f(&self.api))
    }

    /// Steam Input told to treat the pads as plain gamepads: the Steam client's "Gamepad" templates (its
    /// `controller_base/templates`) copied into `dir` beside an action manifest naming them (`input::write_manifest`),
    /// the manifest given to Steam Input and Steam Input started. Without it, app 480's own Steam Input layout (Spacewar's
    /// ship controls) takes the pads and the game reads nothing from them. The reason when it is not done.
    pub fn pads_as_gamepads(&self, dir: &Path) -> Result<usize, String> {
        if self.input.is_null() {
            return Err("Steam gave no input interface".to_owned());
        }
        // SAFETY: the flat API's getter; a NUL-ended path Steam keeps, or null.
        let steam = self.with(|a| unsafe {
            let p = (a.install_path)();
            (!p.is_null()).then(|| CStr::from_ptr(p).to_string_lossy().into_owned())
        });
        let steam = steam.flatten().filter(|p| !p.is_empty()).ok_or("Steam named no install folder")?;
        let (manifest, types) = input::write_manifest(&Path::new(&steam).join(input::TEMPLATES), dir)?;
        let path = c(&manifest.to_string_lossy());
        // SAFETY: the input interface's calls with a NUL-ended path that outlives them.
        let ok =
            self.with(|a| unsafe { (a.input_manifest)(self.input, path.as_ptr()) && (a.input_init)(self.input, true) });
        if ok != Some(true) {
            return Err(format!("Steam Input refused the manifest {}", manifest.display()));
        }
        self.input_on.store(true, Ordering::Relaxed);
        Ok(types)
    }

    /// Steam Input's frame, once `pads_as_gamepads` started it (the game's frame, its main thread).
    pub fn input_frame(&self) {
        if self.input_on.load(Ordering::Relaxed) {
            // SAFETY: the input interface's call, started above.
            self.with(|a| unsafe { (a.input_run_frame)(self.input, false) });
        }
    }

    /// Takes Steam's waiting callbacks and keeps each for its reader. Called each frame by the game and by a net
    /// backend's polls; one dispatch at a time.
    pub fn pump(&self) {
        let up = self.up.read().unwrap_or_else(PoisonError::into_inner);
        if !*up {
            return;
        }
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let api = &self.api;
        let mut msg = [0u8; sdk::CALLBACK_MSG_SIZE];
        // SAFETY: the manual dispatch as steam_api.h shows it: RunFrame, then each GetNextCallback's message read and
        // its param copied before FreeLastCallback; a completed call's result fetched into a buffer of its size.
        unsafe {
            (api.dispatch_run_frame)(self.pipe);
            while (api.dispatch_next)(self.pipe, msg.as_mut_ptr()) {
                let id = sdk::u32_at(&msg, sdk::CALLBACK_MSG_ID) as i32;
                let param = sdk::u64_at(&msg, sdk::CALLBACK_MSG_PARAM) as usize as *const u8;
                let len = sdk::u32_at(&msg, sdk::CALLBACK_MSG_LEN) as usize;
                let data = if param.is_null() { Vec::new() } else { std::slice::from_raw_parts(param, len).to_vec() };
                if id == sdk::CB_API_CALL_COMPLETED {
                    let call = sdk::u64_at(&data, sdk::CALL_COMPLETED_CALL);
                    let expected = sdk::u32_at(&data, sdk::CALL_COMPLETED_ID) as i32;
                    let size = sdk::u32_at(&data, sdk::CALL_COMPLETED_LEN) as usize;
                    let mut result = vec![0u8; size];
                    let mut failed = false;
                    let ok = (api.dispatch_call_result)(
                        self.pipe,
                        call,
                        result.as_mut_ptr().cast(),
                        size as i32,
                        expected,
                        &mut failed,
                    );
                    if kept.results.len() < KEPT_MAX {
                        kept.results.insert(call, (ok && !failed).then_some(result));
                    }
                } else {
                    self.keep(&mut kept, Callback { id, data });
                }
                (api.dispatch_free_last)(self.pipe);
            }
        }
    }

    fn keep(&self, kept: &mut Kept, cb: Callback) {
        match cb.id {
            sdk::CB_GAME_OVERLAY_ACTIVATED => {
                let on = cb.data.get(sdk::OVERLAY_ACTIVE).is_some_and(|&b| b != 0);
                self.overlay.store(on, Ordering::Relaxed);
            }
            sdk::CB_PERSONA_STATE_CHANGE | sdk::CB_FRIEND_RICH_PRESENCE_UPDATE => {
                self.friends_changed.store(true, Ordering::Relaxed);
            }
            // (a backend's invite, accepted in Steam: the backend's while one listens)
            sdk::CB_GAME_RICH_PRESENCE_JOIN_REQUESTED
                if kept.net_listening
                    && sdk::str_at(&cb.data, sdk::RP_JOIN_REQUESTED_CONNECT, sdk::RP_JOIN_REQUESTED_CONNECT_LEN)
                        .starts_with(INVITE_PREFIX) =>
            {
                kept.net.push_back(cb);
            }
            sdk::CB_GAME_RICH_PRESENCE_JOIN_REQUESTED => kept.joins.push_back(Join::Connect {
                friend: sdk::u64_at(&cb.data, sdk::RP_JOIN_REQUESTED_FRIEND),
                connect: sdk::str_at(&cb.data, sdk::RP_JOIN_REQUESTED_CONNECT, sdk::RP_JOIN_REQUESTED_CONNECT_LEN),
            }),
            sdk::CB_GAME_LOBBY_JOIN_REQUESTED => kept.joins.push_back(Join::Lobby {
                friend: sdk::u64_at(&cb.data, sdk::LOBBY_JOIN_REQUESTED_FRIEND),
                lobby: sdk::u64_at(&cb.data, sdk::LOBBY_JOIN_REQUESTED_LOBBY),
            }),
            _ if kept.net_listening => {
                kept.net.push_back(cb);
                while kept.net.len() > KEPT_MAX {
                    kept.net.pop_front();
                }
            }
            _ => {}
        }
        while kept.joins.len() > 16 {
            kept.joins.pop_front();
        }
    }

    /// Steam's overlay is open over the game (as its last GameOverlayActivated_t said).
    pub fn overlay_active(&self) -> bool {
        self.overlay.load(Ordering::Relaxed)
    }

    /// A friend's name, game or rich presence changed since the last call (true at the first).
    pub fn take_friends_changed(&self) -> bool {
        self.friends_changed.swap(false, Ordering::Relaxed)
    }

    /// The joins chosen in Steam since the last call.
    pub fn take_joins(&self) -> Vec<Join> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner).joins.drain(..).collect()
    }

    /// This player's SteamID64 (0 after the shutdown).
    pub fn me(&self) -> u64 {
        // SAFETY: the user interface's getter.
        self.with(|a| unsafe { (a.user_steam_id)(self.user) }).unwrap_or(0)
    }

    /// Signed in to Steam's servers (false while the client is offline).
    pub fn logged_on(&self) -> bool {
        // SAFETY: as me.
        self.with(|a| unsafe { (a.user_logged_on)(self.user) }).unwrap_or(false)
    }

    /// This player's Steam name.
    pub fn name(&self) -> String {
        // SAFETY: the friends interface's getter; the string is Steam's, copied at once.
        self.with(|a| unsafe { owned((a.persona_name)(self.friends)) }).flatten().unwrap_or_default()
    }

    /// A Steam user's name as this player's client knows it ('' unknown).
    pub fn name_of(&self, id: u64) -> String {
        // SAFETY: as name.
        self.with(|a| unsafe { owned((a.friend_persona_name)(self.friends, id)) }).flatten().unwrap_or_default()
    }

    /// Publishes one key of this player's rich presence (an empty value removes it); false when Steam refused it.
    pub fn set_presence(&self, key: &str, value: &str) -> bool {
        let (k, v) = (c(key), c(value));
        // SAFETY: two NUL-ended strings that outlive the call.
        self.with(|a| unsafe { (a.set_rich_presence)(self.friends, k.as_ptr(), v.as_ptr()) }).unwrap_or(false)
    }

    /// Every friend: their name, their game's app and, for those in this app, their fork's keys (their rich presence
    /// asked for again past PRESENCE_ASK_EVERY: its answer comes as FriendRichPresenceUpdate_t).
    pub fn friends_seen(&self) -> Vec<FriendSeen> {
        let mut out = Vec::new();
        let now = Instant::now();
        let mut ask = Vec::new();
        self.with(|a| {
            // SAFETY: the friends interface's getters; each string Steam returns is copied at once; FriendGameInfo_t
            // is written into a buffer of its size.
            unsafe {
                let n = (a.friend_count)(self.friends, sdk::FRIEND_FLAG_IMMEDIATE);
                for i in 0..n.max(0) {
                    let id = (a.friend_by_index)(self.friends, i, sdk::FRIEND_FLAG_IMMEDIATE);
                    let mut info = [0u8; sdk::FRIEND_GAME_INFO_SIZE];
                    let app = (a.friend_game_played)(self.friends, id, info.as_mut_ptr())
                        .then(|| sdk::game_app(sdk::u64_at(&info, 0)))
                        .flatten();
                    let mut f = FriendSeen {
                        steam_id: id,
                        name: owned((a.friend_persona_name)(self.friends, id)).unwrap_or_default(),
                        app,
                        fork: None,
                        relay_id: None,
                    };
                    if app == Some(self.app) {
                        let rp = |k: &str| {
                            let k = c(k);
                            owned((a.friend_rich_presence)(self.friends, id, k.as_ptr())).filter(|v| !v.is_empty())
                        };
                        f.fork = rp(KEY_FORK);
                        f.relay_id = rp(KEY_RELAY_ID);
                        ask.push(id);
                    }
                    out.push(f);
                }
            }
        });
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let due: Vec<u64> = ask
            .into_iter()
            .filter(|id| kept.asked.get(id).is_none_or(|t| now.duration_since(*t) >= PRESENCE_ASK_EVERY))
            .collect();
        for id in &due {
            kept.asked.insert(*id, now);
        }
        drop(kept);
        for id in due {
            // SAFETY: the friends interface's request; its answer is a callback.
            self.with(|a| unsafe { (a.request_friend_rich_presence)(self.friends, id) });
        }
        out
    }

    /// The friends playing the fork now ([`fork_friends`] of [`Self::friends_seen`]).
    pub fn fork_friends(&self) -> Vec<Friend> {
        fork_friends(&self.friends_seen(), self.app)
    }

    /// Opens the overlay's invite dialog for a Steam lobby.
    pub fn open_invite_dialog(&self, lobby: u64) {
        // SAFETY: the friends interface's call.
        self.with(|a| unsafe { (a.overlay_invite_dialog)(self.friends, lobby) });
    }

    /// Sends a friend Steam's game invite with a connect string (what their game gets as a join request).
    pub fn invite_to_game(&self, friend: u64, connect: &str) -> bool {
        let s = c(connect);
        // SAFETY: a NUL-ended string that outlives the call.
        self.with(|a| unsafe { (a.invite_user_to_game)(self.friends, friend, s.as_ptr()) }).unwrap_or(false)
    }

    /// Steam's own shutdown: no call reaches the API after it (the process is ending).
    pub fn shutdown(&self) {
        let mut up = self.up.write().unwrap_or_else(PoisonError::into_inner);
        if *up {
            *up = false;
            // SAFETY: signed in, and no call runs (the write lock holds every other out).
            unsafe {
                (self.api.clear_rich_presence)(self.friends);
                (self.api.shutdown)();
            }
        }
    }

    // ---------- for a net backend ----------

    /// The API and the interfaces a backend calls, while Steam is up; None after the shutdown.
    pub fn net<R>(&self, f: impl FnOnce(NetApi<'_>) -> R) -> Option<R> {
        self.with(|api| {
            f(NetApi { api, matchmaking: self.matchmaking, messages: self.messages, net_utils: self.net_utils })
        })
    }

    /// A backend listens (true: the lobbies' and the sessions' callbacks are kept for it) or stops (false: dropped).
    pub fn listen_net(&self, on: bool) {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.net_listening = on;
        if !on {
            kept.net.clear();
        }
    }

    /// The callbacks kept for the backend since the last call.
    pub fn take_net(&self) -> Vec<Callback> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner).net.drain(..).collect()
    }

    /// An API call's result once it came: Some(Some(bytes)) its struct, Some(None) Steam says it failed; None not yet.
    pub fn take_result(&self, call: ApiCall) -> Option<Option<Vec<u8>>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner).results.remove(&call)
    }
}

/// The calls a net backend makes, borrowed from a [`Steam`] that is up.
pub struct NetApi<'a> {
    pub api: &'a Api,
    pub matchmaking: Iface,
    pub messages: Iface,
    pub net_utils: Iface,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(id: u64, name: &str, app: Option<u32>, fork: bool, relay: Option<&str>) -> FriendSeen {
        FriendSeen {
            steam_id: id,
            name: name.into(),
            app,
            fork: fork.then(|| "1".into()),
            relay_id: relay.map(Into::into),
        }
    }

    #[test]
    fn only_friends_in_the_fork_are_listed() {
        let all = [
            seen(1, "zed", Some(480), true, Some("r1")),
            seen(2, "Amy", Some(480), true, None),
            // (in Spacewar itself, not the fork: no fork key)
            seen(3, "bob", Some(480), false, None),
            // (another game, or none)
            seen(4, "cat", Some(570), true, Some("r4")),
            seen(5, "dan", None, false, None),
        ];
        let f = fork_friends(&all, 480);
        assert_eq!(f.iter().map(|f| f.steam_id).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(f[0].relay_id, "");
        assert_eq!(f[1].relay_id, "r1");
    }

    #[test]
    fn the_app_id_file_names_the_app() {
        assert_eq!(app_id_of(None), SPACEWAR);
        assert_eq!(app_id_of(Some("480\r\n")), 480);
        assert_eq!(app_id_of(Some(" 1234 ")), 1234);
        assert_eq!(app_id_of(Some("abc")), SPACEWAR);
        assert_eq!(app_id_of(Some("0")), SPACEWAR);
        assert_eq!(app_id_of(Some("")), SPACEWAR);
    }

    #[test]
    fn a_missing_dll_is_said() {
        let dir = std::env::temp_dir().join(format!("mvs-steam-none-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("made");
        let e = start(&dir.join(DLL), SPACEWAR).err().expect("no DLL");
        assert!(e.contains(sdk::DLL), "{e}");
        // (a file of another hash is never loaded)
        std::fs::write(dir.join(DLL), b"not Valve's").expect("written");
        let e = start(&dir.join(DLL), SPACEWAR).err().expect("refused");
        assert!(e.contains("is not Valve's"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The repo's DLL with the Steam client: signed in when it runs (the hours count while the test does), else
    /// refused with Steam's reason, at once. Run by hand: `cargo test -p mvs-steam -- --ignored`.
    #[cfg(windows)]
    #[test]
    #[ignore = "signs in to the Steam client on this PC when it runs"]
    fn the_real_dll_signs_in_or_says_why() {
        let dll = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/steam").join(DLL);
        let t = Instant::now();
        match start(&dll, SPACEWAR) {
            Ok(s) => {
                eprintln!("signed in as app {} (me {}, {})", s.app, s.me(), s.name());
                s.pump();
                eprintln!("fork friends: {:?}", s.fork_friends());
                s.shutdown();
            }
            Err(e) => eprintln!("refused: {e}"),
        }
        assert!(t.elapsed() < Duration::from_secs(10), "the sign-in took {:?}", t.elapsed());
    }

    #[test]
    fn a_c_string_stops_at_a_nul() {
        assert_eq!(c("ab\0cd").as_bytes(), b"ab");
        assert_eq!(c("").as_bytes(), b"");
    }
}
