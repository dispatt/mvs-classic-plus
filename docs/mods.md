# Mods

MVS Classic plays mods made for the 2022-2023 open beta: `.pak` files that change how a fighter, a stage or a sound
looks or sounds. They change only your own game. Everyone else in an online match sees and hears their own game, and
the match itself is the same for everyone.

## Adding a mod

Open the launcher's **Mods** page (the cube button left of the settings cogwheel at the launcher's top right; the more menu beside PLAY has **Open mods folder**). There are three ways to add one:

1. **Open mods folder** and put the mod's `.pak` file in it. A mod in a folder of its own inside it works too (one
   level down).
2. **Add mod...** and choose a `.pak`, or the `.zip` a mod site ships it in: the paks and their `.sig` files are taken
   out of the zip, the rest is left.
3. Drag a `.pak` or `.zip` onto the launcher's window.

A new mod is on at once. The next PLAY applies the mods before the game starts (about ten seconds a mod the first
time; **Apply now** does it at once). If an apply fails, the launcher says why and offers to play without mods.

## Added skins, taunts, ring-outs and announcers

A `.mvsskins` file adds to the game's lists and replaces nothing: new skins on the character screen, new taunts,
ring-outs and announcers in the collection. Add one as any mod (**Add mod...**, a drag onto the window, or in a `.zip`),
or put a large one in the mods folder yourself to save a copy. It has a row under **Skins and taunts**, with a switch
and **Remove mod**. Nothing is built from it: a change counts from the next PLAY.

- They load in Classic and Classic +, as look and sound mods do. Characters and feature packs (`.mvs` files) are
  Classic + only.
- Online you can play with anyone. A player without the file sees the default skin in place of an added one, and an
  added announcer is heard only by you.
- An added taunt or ring-out plays only when every game of the match, a spectator's too, has the same ones. Otherwise
  its taunt slot stays empty for that match, and the ring-out is the default one.
- A replay of a match with an added taunt or ring-out needs the same file on to play back right.

The format and its reader are sycaustik's, from the [MVS Classic mod
installer](https://github.com/sycaustik/classic-mod-installer) (MIT). The files are their makers': get them from the
maker's own page.

## Added characters

A `.mvschar` file adds a character to Classic + (sycaustik's format, from the same installer). Add it as any mod
(**Add mod...**, a drag onto the window, or in a `.zip`) once the game files are set up. It gets a row under
**Characters** with a switch and **Remove**, beside the characters that come as `.mvs` files. The next PLAY builds it in.
The skins in the file go to the mods folder, with rows of their own.

- Classic never loads one.
- The file only adds. The launcher takes the character's own rows out of the shared lists it holds, and refuses a file
  that changes something of the game's.
- Players meet online only with the same characters on, from the same files.
- While one is on, online play is custom games over Steam (or LAN). Matchmaking and lobbies on a relay are off, since
  a relay's program does not know the character: turn it off on the Mods page to use them.
- An update of the game that changes its data formats needs the file added again.

Marceline's moves, perks and effects are ported from the installer's source (MIT). No character file comes with the
game: get one from its maker's own page.

## What works and what does not

- Looks and sound work: models, textures, recolours, materials, portraits, effects, stage looks, voices and music.
- Moves, stats, hit boxes and stage collision always stay as the beta had them. A mod's gameplay files (Blueprints,
  the data tables a match reads, collision) are left out; the page lists them as ignored, and the mod's looks still
  work.
- A fighter's character data and skin data give their looks only: the fighter's and the skin's names, the franchise
  and bio, the colours, the portraits and icons, and the skin's meshes and materials (a mesh at a new path too, and
  a sub-mesh only the mod's skin lists). The rest stays as the beta had it: the list of skins and its order, unlocks,
  ids and everything a match reads.
- A sub-mesh only the mod's skin lists shows only when its name is one of the fighter's own model parts. A part the
  beta keeps hidden until a move uses it (a weapon, a prop) starts hidden for the mod too. Any other name never shows.
- A name a mod gives shows as the mod wrote it.
- Data tables only the menus read are taken whole: the loading-screen tips, the button icons, the menu colours, the
  class icons and names, the shop's tiles, the Glossary and each fighter's Move List.
- Mods made for the 2024 game are refused: they are a different format.
- `.sig` files are not needed.
- In a team match, team colours tint a model mod. Turn off "Characters use team colors" (Settings, Interface) to see
  the mod's own colours.

## The order of mods

When two mods change the same thing, the one lower in the list wins; the page marks both and names the winner. Drag
a mod, or pick it and use its arrows, to change the order. **Look and sound mods** at the foot of the page turns them
all on or off at once, to check whether a problem comes from one.

## To remove a mod

Pick it and press **Remove mod**. Its file is kept in the `mods-removed` folder beside the mods folder.

## When a file of a mod does not work

A file the game cannot read keeps the beta's own in its place, so a mod may show partly (its model with the beta's
texture, say). A part a mod names but does not hold, or holds empty, is left out and the rest of the mod still
shows: a material draws as the engine's grey grid, a texture as plain white, a sub-mesh, a prop or a picture is not
drawn. The page marks the mod, and opening it shows each file that failed or was left out, and why.
