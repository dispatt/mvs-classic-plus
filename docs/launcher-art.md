# The launcher's pictures

MVS Classic + draws its own pictures: Home's look is baked from the design file (`launcher-sketch/mvsclassiclauncher.psd`)
by `tools/launcher-psd/bake.py` into `crates/mvs-ui/launcher/art/home/`. A PNG of the right name in a folder named
`art` beside the launcher's program takes a built-in picture's place the next time the launcher opens; nothing is
built again.

| File | Where it shows | Size |
| --- | --- | --- |
| `logo.png` | In place of the splash's and the setup's title (the MultiVersus logo and CLASSIC) | Any shape, clear background; about 1000 px wide |
| `splash.png` | Behind the splash and the setup | 2200 x 1320 |
| `home-standard.png` | Behind Home in Classic, in place of the design's blue | 2200 x 1320 |
| `home-modded.png` | Behind Home in Classic +, in place of the design's orange | 2200 x 1320 |
| `opening.png` | Behind the game's title screen (the welcome text and ENTER THE MULTIVERSE), read when the game starts | 2560 x 1440 or larger, any shape; 3840 x 2160 for 4K |

The page is 1100 x 660 and grows with the window; a background is scaled to cover it, its middle kept. Keep these
parts of Home's backgrounds calm, as words and buttons stand on them:

- the top left, 49 to 480 across and 82 to 300 down: the logo, CLASSIC and the two lines under them;
- the left, 49 to 530 across and 330 to 490 down: the patch notes' cards, when there are any;
- the foot, from 530 down at the left (the status line, the load bar), and the right from 450 down: the fighter,
  PLAY! and its two small buttons stand there.

A file that does not read is left out and its stand-in stays. To see every screen with the pictures of a folder:
`launcher-shots --out <dir> --art <folder>` (`mvs-ui`).

The title screen's picture is scaled to cover the window, its middle kept: a wide window cuts its top and bottom, a
narrow one its sides. The welcome box stands over its middle and the button under it. With no `opening.png`, or one
that does not read, the game's own picture shows.
