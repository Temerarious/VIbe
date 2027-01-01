<p align="center">
  <img src="logo.png" alt="VIbe logo" width="320">
</p>

# VIbe 3.0

Runs your own copy of a newer title on Windows and draws it with Direct3D 12, in one of two ways. The launcher asks for one first:

* **Native** makes a Windows program and a pack of finished graphics programs out of your copy, and draws with ordinary Direct3D 12.
* **Translation** runs the copy's own program and translates what it asks of the console's system and graphics chip while it plays. The graphics programs that need
  special treatment, such as those with ray tracing, are made out of your copy during setup.

Both are set up on your PC, and each has its own files, settings and saves. The first time you play with one of them it gets a copy of the other one's saves. You can change between them at any time.

**No part of the game comes with this:** no game files, no shaders, no pictures or sound. You need your own, legally obtained copy, and VIbe is built from it on
your PC. `LEGAL.md` says what is in this project, what is not, and which law on interoperability it was designed around.

## Start with the launcher

1. Run `VIbe-Setup.exe`, or unpack `vibe-win64.zip` somewhere with about 25 GB free, and start `VIbe-launcher.exe`.
2. Choose the folder of your own copy of the game.
3. In the Download manager get the runtimes marked as recommended for your card (DLSS, FSR, XeSS and frame generation come from their makers' own pages).
4. In Settings choose the **Rendering method**, Translation or Native (or Native 2.0, which is Native with fixes still being tested), and click **Set up**. What it needs is made on your PC, from your copy. That takes about ten
   minutes, once for each method.
5. Click **Play**. Settings, mods and saves are in the launcher too.

## Start without the launcher

This is for the Native method only.

1. Unpack the whole folder somewhere with about 25 GB free (most of that is for what the game keeps later).
2. Start `PLAY.cmd`. That is the only file you need, now and later.

The first time, it goes like this:

1. It asks for the folder of your game and a few questions more, then works on its own for about ten minutes.
2. **The game opens once to find out what it needs.** Go through its menu and start the story. When the world begins to load, it closes by itself. That is meant
   to happen.
3. A window shows how everything is prepared for your card. That takes about 15 minutes on an 8-core processor. Let it finish: with `Play now` the game stutters.
4. The game opens again, and you can play.

Every time after that `PLAY.cmd` only asks which console's settings you want and, with NVIDIA's files, whether Ray Reconstruction is to be on and which preset (NVIDIA's model) makes the picture. Only Enter takes the answers of the last time. Then it goes to the game. After a new graphics driver only step 3 comes again. Closed half way, it goes on from there next time.

`F10` in the game has the settings: the resolution, DLSS on or off and its mode, Ray Reconstruction, frame generation, Reflex, frame rate and the picture. Almost all count at once; the resolution counts from the next start on.
**Ray Reconstruction** (NVIDIA RTX, made anew after 808squigg's Fidelity) is off unless you answer `y` when `PLAY.cmd` asks. It is new here and has hardly been tried in the game. It works only while DLSS is on. If something looks wrong, start again and answer `n`.
Depth of field (the blur of what is out of focus) is off to begin with, because it could flicker around bright lights.

### Two Presets

The game has settings for two consoles, and `PLAY.cmd` asks at every start which ones you want. Only Enter takes those of the last time.

* `x`, **Series X**: the full picture.
* `s`, **Series S**: lighter, for weaker graphics cards. It starts at 1920x1080; `F10` has other sizes. **New, and hardly tried so far.**

Each has its own settings and its own saves (`data` and `data-series-s`). The first time you take one of them, it gets a copy of the other one's saves; from then on
what you play in one does not show up in the other. If you begin with the Series S and take the Series X later, step 2 and a shorter step 3 come once more.

`PLAY.cmd setup` asks the questions again, for another folder of the game or if you want NVIDIA's files after all.

Mods (`.dll` and `.asi`) go into a folder `mods` inside `bin`; without one there are none.

### Mod Store

The first tab, **VIbe**, has only the projects of <https://github.com/Temerarious>, apart from all other mods. The list is read from GitHub. A project that has no release
yet is shown as such.

The other tabs show the mods of PortWatch's public list (<https://portwatch-vi.xyz/mods/>) that this project looked at and expects to work with VIbe, in that
list's categories. Most were judged by what they contain and what their creators say, not by playing them.

* The list is read on your PC when you open the store. No mod, and no list of names, is part of VIbe.
* Every mod belongs to its creator and is downloaded from its creator's own releases on GitHub. Mods that have a setup of their own only open their page.
* Mods are other people's programs and run with your rights. VIbe has not tested them for safety. Keep a copy of your saves.
* Whether you may use mods is up to the terms of the company that made the game; read them there. Use mods in single player.

What it makes and fetches the first time, all of it on your PC:

| | From | Takes |
|---|---|---|
| Direct3D 12 runtime | Microsoft (nuget.org), 34 MB, checked against a fixed SHA-256 | a moment |
| DLSS, Ray Reconstruction, frame generation, Reflex: only if you say yes | NVIDIA (their page on GitHub), 263 MB, checked the same way | a few minutes |
| the game's PC program, `bin\VIbe.exe` | your copy | a moment |
| all graphics programs, `bin\render.pack` (about 1.1 GB) | your copy, made for your card | about 11 minutes on half of an 8-core processor |

With this method nothing is translated while the game runs.

## What it needs

* Resizable BAR on (in the computer's firmware), and one of these:
  * Windows 11 24H2 or later, or
  * Windows 10 22H2 or an older Windows 11 with a GeForce card and a new driver. Tried on one PC with Windows 10 so far.
* A card with mesh shaders, ray tracing (DXR 1.1) and shader model 6.6, with a new driver: GeForce RTX 30 or later, Radeon RX 7000 or later.
  **Only GeForce cards have been tried.** On Radeon and Intel cards it may not work.
* Microsoft's Visual C++ runtime. `PLAY.cmd` says so if it is missing.

The picture takes the size of your main screen. Another one is chosen in `F10` (Resolution) and counts from the next start on.

If a title does not start, `logs\play.log` says why, and `logs\play-before.log` is the one of the start before.

## Licence and source

GPL-3.0-or-later, see `LICENSE`. The whole source, with the libraries it is built with, is at <https://github.com/Temerarious/VIbe>; `BUILDING.md` there says how to build it. You may
pass this on under the same licence, with the source. It comes without any warranty.

The files `PLAY.cmd` fetches are Microsoft's and NVIDIA's, under their own licences, and no part of this. Do not pass on a folder in which `PLAY.cmd` has run:
it then has files made from your game, and files of theirs.

This project has nothing to do with, and is not approved by, the makers of any title, Microsoft or NVIDIA. All names belong to their owners.
