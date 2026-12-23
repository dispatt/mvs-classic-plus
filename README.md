# MVS Classic+

A fork of [MVS Classic](https://github.com/Toxcious/mvs-classic), the fan-made port of the 2023 MultiVersus open
beta. MVS Classic+ is the same game with a new launcher, its own online space and characters added as packages.
For the base game itself, see [MVS Classic](https://github.com/Toxcious/mvs-classic).

<p>
  <a href="https://github.com/dispatt/mvs-classic-plus/releases/latest"><img src="https://img.shields.io/github/v/release/dispatt/mvs-classic-plus?label=Download&style=for-the-badge" alt="Download the latest release"></a>
  <a href="https://discord.gg/kX4YqVVXCP"><img src="https://img.shields.io/badge/Discord-Join-5865F2?logo=discord&logoColor=white&style=for-the-badge" alt="Join the Discord server"></a>
</p>

> [!NOTE]
> Not the official MVS Classic. Report problems with MVS Classic+ here.

> [!IMPORTANT]
> No game files are included. You need your own copy of the 2023 open beta (see [Install](#install)).

## What's new

- **Two games, one launcher.** Switch between **Classic+** and the official **Classic** on Home. Each keeps its own
  settings and online players.
- **Character packages.** New fighters come as `.mvs` files. Add one on the **Mods** page and turn it on or off.
  Players only meet online when they have the same characters on.
- **Community characters.** A `.mvschar` file, such as Marceline's, is added the same way. See
  [docs/mods.md](docs/mods.md).
- **Added cosmetics.** Skins, taunts, ring-outs and announcers made by the community come as `.mvsskins` files. Add one
  on the **Mods** page. See [docs/mods.md](docs/mods.md).
- **New Online features:** You can now select and save multiple relays, change and save relays inside the game and   see a new leaderboard of players for each relay.
- **Support for Steam P2P** Downloading the Steam package mod will let you starts custom games by your own with a    simple Steam invite!
- **New Menu features:** Total and session time played, leaderboards, new backgrounds, Discord button and relay      selection.

<p>
  <a href="docs/images/plus-launcher.jpg"><img src="docs/images/plus-launcher.jpg" alt="The Classic+ launcher" width="49%"></a>
  <a href="docs/images/plus-mods.jpg"><img src="docs/images/plus-mods.jpg" alt="A character package on the Mods page" width="49%"></a>
</p>
<p>
  <a href="docs/images/plus-menu.jpg"><img src="docs/images/plus-menu.jpg" alt="The main menu with a stage background" width="49%"></a>
  <a href="docs/images/plus-relays.jpg"><img src="docs/images/plus-relays.jpg" alt="Saved relays in the launcher" width="49%"></a>
</p>

Packages are shared by their makers and are never hosted here.

## Install

You need Windows 10/11 64-bit (Linux is experimental), MultiVersus in your Steam library and about 16 GB free.

1. Download the zip from the [latest release](https://github.com/dispatt/mvs-classic-plus/releases/latest) and
   unzip it.
2. Download the open beta (about 8 GB): open `steam://open/console` and run

   ```
   download_depot 1818750 1818751 8780239795816477473
   ```

3. Run `MVSC Launcher.exe`, point it at the `depot_1818751` folder and let it build the game (once).
4. Press **Play**.

**To update**, press **UPDATE** when the launcher shows it: it closes, updates and opens again. You can also close the
launcher and run `MVSC Updater.exe`. Your settings, replays, mods and packages are kept. If your folder has no
updater (0.4.0-plus.1 and older), download `MVSC-Updater.exe` from the release and put it beside the launcher.

## Online

By default the game uses the OpenVersus relay. **MVS Classic** (mvsclassic.online) is also in the list, and you
can add any other relay in the launcher under Settings > Online. To host your own, see [docs/relay.md](docs/relay.md).

## For developers

One Rust workspace in [`crates/`](crates/README.md). Start with [docs/development.md](docs/development.md) and
[AGENTS.md](AGENTS.md). Never commit the game's files.

## Disclaimer

MVS Classic+ and MVS Classic are not affiliated with or endorsed by Warner Bros. Games or Player First Games.
MultiVersus and its characters are trademarks of their owners.

## Licence

[MIT](LICENSE), as MVS Classic. Third-party code keeps its own licence (see each crate's `NOTICE` and `LICENSE`).
