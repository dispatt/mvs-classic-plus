# Steam

(the fork's own) The game can sign in to the Steam client running on the player's PC. Steam is optional: with no
Steam, the game runs as it always has.

## What it gives
- **Hours**: Steam counts the time the game runs.
- **Overlay**: Shift+Tab opens Steam's overlay over the game. While it is open, the game lets go of the mouse and
  the menus take no keyboard or mouse input.
- **Controllers**: app 480 ships Spacewar's own Steam Input layout, which would take the pads and send the game
  nothing it reads. The game gives Steam Input a manifest of its own (`steam-input` in the data folder) naming the
  Steam client's "Gamepad" templates, copied from the player's Steam install, so every pad reaches the game as a
  plain gamepad. `MVS_STEAM_OWN_PADS` set leaves the pads to Steam Input's own layout.
- **Steam friends in the social panel**: friends who are playing the fork are listed under "Steam Friends", each
  invitable with the row's "+". The invite goes through Steam: no relay is needed on either side.
- **Steam peer-to-peer**: with the Steam package on, Steam stands in Epic's place (an Epic SDK in the game's
  folder is then left unused): its lobbies, and links through Valve's network (direct where it can, Valve's relays
  where it cannot; no port forwarding, no address shown). A custom game is hosted on Steam first, so Steam friends join it peer-to-peer; when
  Steam's lobby cannot be made it is hosted on the relay as before. Players on the relay alone cannot join a game
  hosted on Steam. The launcher's Settings > Online switch "Steam peer-to-peer" (in Epic's place;
  greyed out until the Steam package is installed) turns it off, as `MVS_NO_STEAM_P2P` does: Steam then keeps to
  the overlay, hours and friends list.
- **Steam's own invites**: while a custom game is hosted on Steam, the friends list's "Invite to game" (and a
  friend's "Join game") sends it to the friend's game, which shows it as an invite.
- **Mods**: two games meet only with the same packages on, at the same files (the compatibility id holds them), so
  a modded game plays online with players running the same mods, on Steam or the relay.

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
3. With a Steam friend running the fork (no relay needed): they show under Steam Friends in the social panel.
   Host a custom game: its lobby line says "via Steam". "+" on their row, or Steam's "Invite to game", reaches their
   game as an invite; they accept and join, and the match plays.
4. With the same packages on both sides (Jason, say), the same works; with different packages the games do not meet.
