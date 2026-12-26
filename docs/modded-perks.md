# Modded Perks

Installing `perks-all.mvs` (14) or `perks.mvs` (the 6 with art) (launcher, Mods) adds perks the beta ships hidden (and Rick's own Nerd Portals), with
the community mod's numbers, in every mode of the modded game. Without it nothing changes.

- Online and replays need the same package file: its hash is part of the compatibility and replay ids.
- Lists: `packages/modded-perks*.json`, packed by `modded-package <json> --store <dir> [--art <dir>]`.
- Code: `mvs-sim` `combat/perks/modded.rs` (logic the beta lacks), `world/modded.rs` (numbers).
