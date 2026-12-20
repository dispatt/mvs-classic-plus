# Steamworks SDK runtime

The Windows runtime of the Steamworks SDK (the `steam_api64.dll` of `redistributable_bin/win64`, as the steamworks-sys
0.13.0 crate ships it; file version 10.51.08.25, signed by Valve Corp.):

| File | Platform | SHA-256 |
|---|---|---|
| `steam_api64.dll` | Windows x64 | `eb17909a76668cf9ae0b92a618a34a50f6c73d3a6787cb4dd8ce36a8b10bfb75` |

It is Valve's material, licensed under the Steamworks SDK Access Agreement; it is not part of MVS Classic's source,
and the MIT licence in the repo's `LICENSE` does not cover it. It is never committed (`.gitignore`): put a copy here by
hand, from the Steamworks SDK or the steamworks-sys crate, and check its hash against the one above.

Players get it in the Steam package (`steam.mvs`, made by the `steam-package` tool from this copy), which the
launcher's Mods page installs; the game loads only a DLL of the SHA-256 above (`crates/mvs-steam`, `docs/steam.md`).

Steam and the Steam logo are trademarks of Valve Corporation. MVS Classic is not made, endorsed or supported by Valve.
