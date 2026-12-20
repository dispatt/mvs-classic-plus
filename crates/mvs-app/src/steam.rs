//! (the fork's own) Steam in the game (`mvs-steam`): signed in before the window is made, its callbacks taken each
//! frame, its overlay holding the game's mouse and keyboard while open, this player's relay id published as rich
//! presence, and the friends playing the fork given to the social panel's Steam friends list.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mvs_ui::menu::online::{OnlinePlayer, OnlineView};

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
    friends: Vec<mvs_steam::Friend>,
    read_at: Option<Instant>,
}

thread_local! {
    static LOCAL: RefCell<Local> = RefCell::new(Local::default());
}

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

/// The online view of the frame given the friends playing the fork (`OnlineView::platform`), and this player's relay
/// id published once it is known or changes.
pub fn online(view: &mut OnlineView) {
    let Some(s) = mvs_steam::get() else { return };
    LOCAL.with(|l| {
        let mut l = l.borrow_mut();
        if l.published.as_deref() != Some(view.me.as_str()) {
            s.set_presence(mvs_steam::KEY_RELAY_ID, &view.me);
            l.published = Some(view.me.clone());
        }
        let due = l.read_at.is_none_or(|t| t.elapsed() >= FRIENDS_EVERY);
        if due && (s.take_friends_changed() || l.read_at.is_none_or(|t| t.elapsed() >= FRIENDS_EVERY * 4)) {
            l.friends = s.fork_friends();
            l.read_at = Some(Instant::now());
        }
        view.platform = rows(&l.friends, &view.listed, &view.me);
    });
}

/// The Steam friends list's rows: each friend playing the fork whose relay id is known, as the relay's online list has
/// them when it does (their presence, so their invite), else as Steam names them, not present.
pub fn rows(friends: &[mvs_steam::Friend], listed: &[OnlinePlayer], me: &str) -> Vec<OnlinePlayer> {
    friends
        .iter()
        .filter(|f| !f.relay_id.is_empty() && f.relay_id != me)
        .map(|f| match listed.iter().find(|p| p.id == f.relay_id) {
            Some(p) => {
                let name = if p.name.is_empty() || p.name == f.name {
                    f.name.clone()
                } else {
                    format!("{} ({})", p.name, f.name)
                };
                OnlinePlayer { name, ..p.clone() }
            }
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
    fn the_same_name_is_said_once() {
        let listed = vec![OnlinePlayer { id: "r1".into(), name: "Ace".into(), ..Default::default() }];
        assert_eq!(rows(&[friend(1, "Ace", "r1")], &listed, "")[0].name, "Ace");
    }
}
