# VIbe 3.5.0

An independent compatibility layer for Windows and Direct3D 12, with its launcher. It runs a title in either of two ways, and has a third one for testing.

**Nothing of any title is in this release:** no game files, program code, shaders, pictures or sound. You need your own, lawfully obtained copy. VIbe makes the PC program and the graphics programs from it, on your PC. What it makes is for that PC only and must not be shared. `LEGAL.md` says more.

## Download

- **`VIbe-Setup.exe`** installs for your user, without administrator rights.
- **`vibe-win64.zip`** is the same without a setup: unpack it and start `VIbe-launcher.exe`.
- `SHA256SUMS.txt` has the checksums of both.

The files are not signed, so Windows may show a warning. Every file is built on GitHub from the source of this tag.

## What is new in 3.5.0

This version adds a third rendering method for testing, **Native 2.0**: Native with more fixes. Native and Translation stay as they are.

**It is a test.** The game was started and played with it for a few minutes on one PC with an RTX 3060. What each fix looks like was not compared in the game yet. If something looks wrong, go back to **Native** in the launcher, and please tell where it was.

- **To try it:** choose **Native 2.0** under **Rendering method** and click **Set up**. It makes graphics programs of its own, which takes about as long as Native's and about 1.1 GB.
- **Beside Native:** it begins with a copy of your Native settings, launch options and saves, and keeps its own from then on. Mods and controls are shared with Native.
- **Reflections:** with reflections for every pixel, the lowest third of a 3840x2160 picture should no longer flicker; water, glass and flat mirrors follow what they show.
- **Lamp shadows:** smoothed ray-traced shadows store the right value, and lamps keep their ordinary shadows where rays for them could not work.
- **Levels of quality:** ultra is finer than high for fog, the glitter of lamps, marks of shots, small glass and see-through shadows, and trees hold their shape farther away and in mirrors.
- **New settings:** field of view, distance blur, bloom, colour grading, texture sharpness, mirages, fog detail, bounced light detail, and menus at 120 FPS.
- The graphics programs of Native are made once more after this update too, which takes as long as the first time.

What was wrong in these places was first told by the notes that come with CNF. The changes are written anew for VIbe and hold none of its files.

## What is new in 3.1.0

This version is about speed and steadiness with the Native method. Only its parts were measured, not how much faster a game runs with all of it.

- **DLSS:** from Balanced up VIbe now uses NVIDIA's model K, which is much lighter on the graphics card than M, and a little softer. On an RTX 3060 one picture of 2560x1440 took 2.3 ms instead of 7.6 ms. Performance and Ultra Performance keep M. If you chose a model in the launcher, that one still counts; choose **M** there for the picture of 3.0.5.
- **Smaller processors:** with 8 threads or fewer, the game's idle workers sleep at once and leave the processor to those with work.
- **Loading:** four times the places for the game's jobs, which could run out when much was loaded at once and end the game.
- **Graphics memory:** ray tracing builds share one work buffer instead of one for each recording thread.
- **AMD cards:** the program that places the light probes is far smaller, so AMD's compiler should no longer run out of registers over it. This was not tried on an AMD card here.
- **Lighting on two threads, to try:** the longest job of a frame can be recorded by two threads at once. Its shadows are right now, but it was no faster on the PC it was measured on, so it stays off. The launcher has no switch for it; `docs/PC_SYSTEM.md` says how to try it with `PLAY.cmd`.
- The graphics programs are made once more after this update, which takes as long as the first time.

Some of these come from other open projects; `THIRD-PARTY-LICENSES.txt` names them.

## What is new in 3.0.5

This version is about steadiness with the Native method. On the PC it was measured on, the frame rate is the same as in 3.0.4.

- **Graphics memory:** VIbe watches what all programs use together, and gives back what is only kept for later before the card's memory runs out.
- **Loading:** files unpacked a short time ago are kept for a while, as far as your PC's memory allows, and textures get finer more evenly at driving speed.
- **Sound:** eight places for audio commands instead of two, so the game waits less for them.
- **Guards:** four more against known ends of the game.
- **Processor:** the programs are built for processors with AVX2, which the titles need anyway.
- Each of the first four can be turned off, see `CHANGELOG.md`. Switches under the names of earlier programs are not read any more; use their `VIbe_` names.

## What is new in 3.0.4

- **Tools > OceanBridge:** manage OceanBridge right in the launcher between Mod Settings and VIbe Music. Install it from the store when absent, or tune its bridge geometry, streaming, gameplay, and pause-map settings directly when installed. OceanBridge remains independent of the VIbe folder and defaults to its own window when run outside VIbe.

## What is new in 3.0.3

- **Tools > Mod Settings:** the settings of your installed mods in one place. The arrows go from mod to mod, and changes are saved in the mod's own file. Mod makers can describe their settings, see `docs/MOD-SETTINGS.md`.

## What is new in 3.0.2

- **Tools > VIbe Music:** your own podcasts in the radio's On Demand menu, and your own stations on the radio wheel, from your audio files and links. Each station takes the place of a built-in one while VIbe Music is on.
- **Tools > VIbeStation:** add games you own to the console in the living room, from this PC or by a link, and give each a name, a description and a picture. VIbe names no games and no places to get them. It needs VIbeStation 0.2.0.
- Both can be installed from their page or from the Mod Store's VIbe tab. They work with the Native method.

## What is new in 3.0.1

- The Mod Store's VIbe tab can install **VIbe-Roster**, once VIbe Together is there.
- A project that has no release yet says so more clearly: "Code only, no download yet".

## What is new in 3.0

- **Rendering method:** the launcher's first setting. Setup makes what the chosen one needs out of your copy.
  - **Native** is VIbe 2.0: a PC program and a pack of finished graphics programs.
  - **Translation** is the engine of VIbe 1.0: it translates while the game runs. The special graphics programs that 1.0 was supplied with are not needed any more; what it needs is made on your PC.
- Each method has its own files, settings and saves, and gets a copy of the other one's saves at its first start.
- **Resolution on Auto** now is the size Windows shows your main screen in, also with enlarged text and windows.
- **A tab VIbe in the Mod Store** with this account's own projects, apart from all other mods. Projects without a release are shown, but cannot be installed yet.

## If you have 2.0 or 2.0.1

Run `VIbe-Setup.exe` once instead of updating in the launcher: a launcher of 2.0 updates Native, but does not know the files of Translation and leaves them out. Your settings and saves stay.

## Good to know

- You need about 25 GB of free space, Resizable BAR, and a card with ray tracing and mesh shaders. **Only GeForce cards have been tried.**
- Translation goes up to a width of 4096 pixels, and prepares shaders while you play the first time, so it may stop for moments then.
- Not every effect in Translation was compared with VIbe 1.0's supplied graphics programs. If something looks wrong, try Native.
- The first set-up and preparation take about half an hour on an 8-core processor.
- Ray Reconstruction, the lighter console's settings and frame generation are new and have been tried little.
- Most mods in the store were judged by what they contain, not by playing them. They are other people's programs: keep a copy of your saves, and use mods in single player.
- Settings of an earlier VIbe launcher are taken over; options that the chosen method does not have are dropped.

This project is not affiliated with the maker of any title, console, graphics card or operating system.
