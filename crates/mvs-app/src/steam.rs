//! (the fork's own) Steam in the game (`mvs-steam`): signed in before the window is made, its callbacks taken each
//! frame, its overlay holding the game's mouse and keyboard while open, this player's relay id published as rich
//! presence, and the friends playing the fork given to the social panel's Steam friends list.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mvs_ui::menu::online::{OnlinePlayer, OnlineView, SessionLink};

/// The friends list is read again at most this often (a friend's change asks for it sooner, at most this often too).
const FRIENDS_EVERY: Duration = Duration::from_secs(3);
/// The line Steam's friends list shows under a player of the fork.
const STATUS: &str = "Playing MVS Classic +";
/// MVS_NO_STEAM set: the game does not sign in to Steam (a test run's or a player's choice).
const NO_STEAM: &str = "MVS_NO_STEAM";

/// What the game keeps of Steam between frames (the main thread's alone).
#[derive(Default)]
struct Local {
    overlay: bool,
    published: Option<String>,
    connect: String,
    friends: Vec<mvs_steam::Friend>,
    read_at: Option<Instant>,
}

thread_local! {
    static LOCAL: RefCell<Local> = RefCell::new(Local::default());
}

/// The data folder's folder of the Steam Input manifest and the templates it names (`mvs_steam::input`).
const INPUT_DIR: &str = "steam-input";

/// MVS_STEAM_DLL names the DLL to load (a developer's copy), before the Steam package's and the exe folder's.
const DLL_VAR: &str = "MVS_STEAM_DLL";

/// The DLL the game signs in with: MVS_STEAM_DLL's, else the Steam package's when it is installed and on in the data
/// folder `data` (the launcher's Mods page: `launcher::packages::steam_dll`), else one beside the exe. None: no Steam.
fn dll(data: &Path, exe_dir: &Path) -> Option<PathBuf> {
    if let Some(v) = std::env::var_os(DLL_VAR) {
        return Some(PathBuf::from(v));
    }
    crate::launcher::packages::steam_dll(data).or_else(|| Some(exe_dir.join(mvs_steam::DLL)).filter(|f| f.is_file()))
}

/// Signs in to Steam (`mvs_steam::start`) with Valve's DLL (`dll`) as the app `steam_appid.txt` beside the exe names
/// (480 without one), unless MVS_NO_STEAM is set: the game's start, before its window. No DLL: no Steam, said once
/// in the log; a sign-in that fails is said too, and the game goes on without.
pub fn start(data: &Path) {
    if std::env::var_os(NO_STEAM).is_some() {
        return;
    }
    let Some(exe_dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) else {
        return;
    };
    let Some(dll) = dll(data, &exe_dir) else {
        eprintln!("mvs: steam: off (no Steam package)");
        return;
    };
    let app = mvs_steam::app_id_of(std::fs::read_to_string(exe_dir.join(mvs_steam::APP_ID_FILE)).ok().as_deref());
    match mvs_steam::start(&dll, app) {
        Ok(s) => {
            eprintln!("mvs: steam: signed in as app {}", s.app);
            s.set_presence(mvs_steam::KEY_FORK, "1");
            s.set_presence(mvs_steam::KEY_STATUS, STATUS);
            // (app 480's own Steam Input layout would take the pads: they are made plain gamepads, unless
            // MVS_STEAM_OWN_PADS is set)
            if std::env::var_os("MVS_STEAM_OWN_PADS").is_none() {
                match s.pads_as_gamepads(&data.join(INPUT_DIR)) {
                    Ok(n) => eprintln!("mvs: steam: pads as gamepads ({n} kinds)"),
                    Err(e) => eprintln!("mvs: steam: pads left to Steam Input ({e})"),
                }
            }
        }
        Err(e) => eprintln!("mvs: steam: off ({e})"),
    }
}

/// Steam's shutdown, as the game ends.
pub fn shutdown() {
    if let Some(s) = mvs_steam::get() {
        s.shutdown();
    }
}

/// Steam's overlay is open over the game.
pub fn overlay_active() -> bool {
    LOCAL.with(|l| l.borrow().overlay)
}

/// One frame: Steam's callbacks taken; the overlay's opening lets go of the game's mouse and keyboard (as the window's
/// loss of focus does), and while it is open the menus take no input from them.
#[cfg(windows)]
pub fn frame(window: &mut crate::platform::Window, devices: &mut crate::input::Devices) {
    let Some(s) = mvs_steam::get() else { return };
    s.pump();
    s.input_frame();
    let on = s.overlay_active();
    let was = LOCAL.with(|l| std::mem::replace(&mut l.borrow_mut().overlay, on));
    if on && !was {
        window.overlay_blur(devices);
    }
    if on {
        window.drop_menu_input();
    }
}

/// One frame (no Steam off Windows).
#[cfg(not(windows))]
pub fn frame(_window: &mut crate::platform::Window, _devices: &mut crate::input::Devices) {}

/// The online view of the frame given the friends playing the fork (`OnlineView::platform`), this player's id
/// published once it is known or changes, and (Steam peer-to-peer on) the custom game this player hosts on Steam
/// published as the `connect` string Steam's own "Invite to game" and "Join game" send.
pub fn online(view: &mut OnlineView) {
    let Some(s) = mvs_steam::get() else { return };
    let p2p = crate::online::glue::steam_p2p();
    LOCAL.with(|l| {
        let mut l = l.borrow_mut();
        // (a Steam id, the Steam lane signed in first, is no relay id: friends would invite it over the relay)
        let relay_me = mvs_net::backend::steam::steam_id(&view.me).is_none();
        if relay_me && l.published.as_deref() != Some(view.me.as_str()) {
            s.set_presence(mvs_steam::KEY_RELAY_ID, &view.me);
            l.published = Some(view.me.clone());
        }
        // (a lobby on the Epic lane is Steam's while Steam stands in Epic's place)
        if p2p && let Some(sv) = view.session.as_mut().filter(|sv| sv.link == Some(SessionLink::Epic)) {
            sv.link = Some(SessionLink::Steam);
        }
        let connect = if p2p { connect_of(view) } else { String::new() };
        if l.connect != connect {
            s.set_presence(KEY_CONNECT, &connect);
            l.connect = connect;
        }
        let due = l.read_at.is_none_or(|t| t.elapsed() >= FRIENDS_EVERY);
        if due && (s.take_friends_changed() || l.read_at.is_none_or(|t| t.elapsed() >= FRIENDS_EVERY * 4)) {
            l.friends = s.fork_friends();
            l.read_at = Some(Instant::now());
        }
        view.platform =
            if p2p { steam_rows(&l.friends, &view.listed) } else { rows(&l.friends, &view.listed, &view.me) };
    });
}

/// Steam's rich presence key of the string a friend's "Join game" or this player's "Invite to game" sends.
const KEY_CONNECT: &str = "connect";

/// The `connect` string of the custom game this player hosts on Steam (its invite's payload after
/// `mvs_steam::INVITE_PREFIX`, as `mvs_net` sends it); '' for none.
fn connect_of(view: &OnlineView) -> String {
    let Some(sv) = view.session.as_ref() else { return String::new() };
    if !sv.host || sv.code.is_empty() || sv.queued || sv.link != Some(SessionLink::Steam) {
        return String::new();
    }
    let q = |x: &str| serde_json::to_string(x).unwrap_or_default();
    format!(r#"{}{{"kind":"custom","code":{},"name":{}}}"#, mvs_steam::INVITE_PREFIX, q(&sv.code), q(&view.name))
}

/// The Steam friends list's rows with Steam peer-to-peer on: each friend playing the fork by their Steam id (invited
/// through Steam, no relay needed), present and so invitable; what the relay's online list says of them (busy,
/// status, icon) kept when it has them by the relay id they publish.
pub fn steam_rows(friends: &[mvs_steam::Friend], listed: &[OnlinePlayer]) -> Vec<OnlinePlayer> {
    friends
        .iter()
        .map(|f| {
            let id = mvs_net::backend::steam::id_of(f.steam_id);
            match listed.iter().find(|p| !f.relay_id.is_empty() && p.id == f.relay_id) {
                Some(p) => OnlinePlayer { id, name: named(&p.name, &f.name), present: true, ..p.clone() },
                None => OnlinePlayer { id, name: f.name.clone(), present: true, ..OnlinePlayer::default() },
            }
        })
        .collect()
}

/// A friend's name: the game's, with Steam's after it when they differ.
fn named(game: &str, steam: &str) -> String {
    if game.is_empty() || game == steam { steam.to_owned() } else { format!("{game} ({steam})") }
}

/// The Steam friends list's rows: each friend playing the fork whose relay id is known, as the relay's online list has
/// them when it does (their presence, so their invite), else as Steam names them, not present.
pub fn rows(friends: &[mvs_steam::Friend], listed: &[OnlinePlayer], me: &str) -> Vec<OnlinePlayer> {
    friends
        .iter()
        .filter(|f| !f.relay_id.is_empty() && f.relay_id != me)
        .map(|f| match listed.iter().find(|p| p.id == f.relay_id) {
            Some(p) => OnlinePlayer { name: named(&p.name, &f.name), ..p.clone() },
            None => OnlinePlayer { id: f.relay_id.clone(), name: f.name.clone(), ..OnlinePlayer::default() },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn friend(id: u64, name: &str, relay: &str) -> mvs_steam::Friend {
        mvs_steam::Friend { steam_id: id, name: name.into(), relay_id: relay.into() }
    }

    #[test]
    fn friends_on_the_online_list_take_its_row() {
        let listed = vec![OnlinePlayer { id: "r1".into(), name: "Ace".into(), present: true, ..Default::default() }];
        let f = [friend(1, "ace_steam", "r1"), friend(2, "Bo", "r2"), friend(3, "Cy", ""), friend(4, "Me", "me")];
        let r = rows(&f, &listed, "me");
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].id.as_str(), r[0].name.as_str(), r[0].present), ("r1", "Ace (ace_steam)", true));
        // (not on the online list: named as Steam names them, not present, so not invitable)
        assert_eq!((r[1].id.as_str(), r[1].name.as_str(), r[1].present), ("r2", "Bo", false));
    }

    #[test]
    fn with_steam_p2p_every_fork_friend_is_invitable_by_steam_id() {
        let listed = vec![OnlinePlayer { id: "r1".into(), name: "Ace".into(), busy: true, ..Default::default() }];
        let r = steam_rows(&[friend(1, "ace_steam", "r1"), friend(0x1100001, "Cy", "")], &listed);
        assert_eq!(
            (r[0].id.as_str(), r[0].name.as_str(), r[0].present, r[0].busy),
            ("s0000000000000001", "Ace (ace_steam)", true, true)
        );
        assert_eq!((r[1].id.as_str(), r[1].name.as_str(), r[1].present), ("s0000000001100001", "Cy", true));
        assert_eq!(mvs_net::backend::steam::steam_id(&r[1].id), Some(0x1100001));
    }

    #[test]
    fn a_game_hosted_on_steam_is_published_for_steams_invites() {
        use mvs_ui::menu::online::SessionView;
        let mut v = OnlineView { name: "Dis".into(), ..Default::default() };
        assert_eq!(connect_of(&v), "");
        v.session = Some(SessionView {
            code: "s00ab".into(),
            me: String::new(),
            host: true,
            chosen: true,
            lobby: None,
            queued: false,
            link: Some(SessionLink::Steam),
            fighters: Default::default(),
        });
        assert_eq!(connect_of(&v), r#"mvsc:{"kind":"custom","code":"s00ab","name":"Dis"}"#);
        v.session.as_mut().unwrap().link = Some(SessionLink::Relay);
        assert_eq!(connect_of(&v), "");
    }

    #[test]
    fn the_same_name_is_said_once() {
        let listed = vec![OnlinePlayer { id: "r1".into(), name: "Ace".into(), ..Default::default() }];
        assert_eq!(rows(&[friend(1, "Ace", "r1")], &listed, "")[0].name, "Ace");
    }
}
