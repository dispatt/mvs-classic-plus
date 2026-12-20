# Steam

(the fork's own) The game can sign in to the Steam client running on the player's PC. Steam is optional: with no
Steam, the game runs as it always has.

## What it gives
- **Hours**: Steam counts the time the game runs.
- **Overlay**: Shift+Tab opens Steam's overlay over the game. While it is open, the game lets go of the mouse and
  the menus take no keyboard or mouse input.
- **Steam friends in the social panel**: friends who are playing the fork are listed under "Steam Friends". A friend
  who is on the same relay's online list can be invited with the row's "+", which is the relay's own party or lobby
  invite.
- **Steam peer-to-peer (opt-in)**: with `MVS_STEAM_P2P` set and no Epic SDK in the game's folder, Steam stands in
  Epic's place: its lobbies, and links through Valve's relays (no port forwarding, no address shown). The relay can
  then send a match's packets straight between two Steam players when that is faster (the match path), as it does
  with Epic.

## How to turn it on
Steam comes as a package, `steam.mvs`, shared by hand like a fighter's package: it holds Valve's `steam_api64.dll`,
which is Valve's to give and so is never in this repo or a release (`third_party/steam/README.md`).

1. Drop `steam.mvs` on the launcher's Mods page (or Add mod). It shows as the feature "Steam", with its switch.
2. Start the game from the launcher with Steam running and signed in.

The game's log says `mvs: steam: signed in as app 480`, or why it is off. The package's switch off, or
`MVS_NO_STEAM` set, keeps the game from signing in.

Only Valve's own DLL is taken: the launcher and the game check its SHA-256 against the ones in
`mvs_steam::VALVE_DLL_SHA256`, so a package cannot hand the game other code. The package never reaches the store (no
import, no rebuild).

**Making the package** (whoever shares it): with Valve's DLL from the Steamworks SDK (its `redistributable_bin/win64`),
`cargo run --profile trace -p mvs-app --bin steam-package -- <steam_api64.dll> --out steam.mvs`.

**Developers:** `MVS_STEAM_DLL` names a DLL to load instead (checked the same way); a DLL beside `mvs.exe` is taken
too when there is no package.

## App ID 480
480 is Spacewar, Valve's test app. With it:
- the profile and the friends list show "Spacewar" and its hours, not the fork's name;
- Steam's "Join game" from the friends list works only when the friend already has the fork open (with the game
  closed, Steam would start the real Spacewar);
- every player needs Steam running and signed in for the Steam parts.

Another app id in `steam_appid.txt` is used as it is.

## Checking it
1. Open the game with Steam running: Shift+Tab opens the overlay, in the menus and in a match, and closing it gives
   back the mouse and keyboard.
2. The Steam profile shows "Playing Spacewar" and its hours go up.
3. With a friend running the fork on the same relay: they show under Steam Friends in the social panel, and "+"
   invites them to the party.
4. Steam peer-to-peer, both players with `MVS_STEAM_P2P=1`: a custom lobby's match and a queue match play. The
   launcher does not sign in to Steam itself, so its Epic line and network test still say Epic is not set up; the
   game's own status shows the lane signed in. Its menus name the lane "Epic".
