# mvs-steam

(the fork's own) Steam for the game, optional: with Valve's `steam_api64.dll` (the Steam package's, installed by the
launcher's Mods page, or one beside `mvs.exe`; only a copy whose SHA-256 is in `VALVE_DLL_SHA256`) and the Steam
client running, the game signs in to Steam under the app id of `steam_appid.txt`
beside the exe (480, Valve's Spacewar test app, when there is none). Steam then counts the hours played, draws its
overlay over the game (Shift+Tab, hooked because the sign-in comes before the window's device) and lists the
player's friends. With no DLL, no client, or Steam refusing, the game runs as it does without Steam.

## Files
- `lib.rs`: `start` (the sign-in, once per process, from `mvs.exe` before its window) and `get`; `Steam::pump`, the
  manual dispatch of Steam's callbacks, keeping the overlay's state, the friends' changes, the join requests and
  the API calls' results for their readers; the friends list (`friends_seen`, `fork_friends`) and the rich presence.
- `net.rs`: the lobby and peer-to-peer calls of the Steam backend (`mvs-net` `backend/steam.rs`), made safe.
- `sdk.rs`: the flat C API's functions bound at run time, the callback ids, constants and struct offsets, pinned
  by tests to what MSVC printed of the SDK 1.62 headers.

## How the friends list works
Each player of the fork publishes two rich presence keys: `mvsc` (the fork's mark) and `mvsc_me` (their id on the
relay). A friend whose game is this app and who publishes `mvsc` is a friend playing the fork; the social panel lists
them under Steam friends with their relay id, so its invite is the relay's own party or lobby invite.

## To add a Steam call
Bind it in `sdk.rs` `Api` with the signature `steam_api_flat.h` gives, read any struct it returns by its offsets
(print them with a probe compiled against the headers, and pin them in the tests), and wrap it in `Steam` behind
`with` so no call reaches the API after the shutdown.
