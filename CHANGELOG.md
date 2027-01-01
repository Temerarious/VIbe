# Changelog

## VIbe 3.5.0

- A third rendering method for testing, **Native 2.0**: Native with more fixes. It has its own launch options, settings, shaders and saves, and begins with a copy of Native's; Native stays as it is. The game was started and played with it for a few minutes on an RTX 3060; what the fixes look like was not compared yet.
- Native 2.0 runs Native's program in Native's folder, so mods, their loaders (VISE, ViceHook) and the controls are the same for both.
- Native 2.0: new settings for the field of view, the blur of distant haze, bloom, colour grading and texture sharpness. Each leaves the game as it is until it is changed.
- Native 2.0: with reflections for every pixel, each pixel finds its own ray at 3840x2160 (the lowest third of the picture took others' and flickered), water and glass take each pixel's own ray, and flat mirrors move with what they show.
- Native 2.0: smoothed ray-traced shadows of lamps store the mean and not the sum, lamps keep their ordinary shadows where the rays for them could not work, and the chance of bounced light repeats after 65536 frames instead of 32.
- Native 2.0: new settings for mirages on hot roads, the detail of bounced light (squares of 32, 16 or 8 pixels), the detail of fog, and menus at 120 FPS while the game stands still behind them.
- Native 2.0: the finest quality of bounced light no longer has more places than their numbers can tell apart at 3840x2160.
- Native 2.0: more of the levels do what they say. Ultra is finer than high for marks of shots, small glass, see-through shadows, fog and the glitter of lamps; trees in mirrors keep their models farther at low and medium; the flat pictures of trees begin where their models end at high and ultra; and a changed setting no longer shifts the sun's shadows.
- What was wrong in these places was first told by the notes that come with CNF. The changes are written anew for VIbe and hold none of its files.

## VIbe 3.1.0

- Native: DLSS takes NVIDIA's model K from Balanced up, and M for Performance and Ultra Performance. K is lighter on the card, and a little softer. A model chosen in the launcher still counts for every mode, and with the INT8 package it stays M (`VIbe_DLSS_PRESET=M` has it as before).
- Native: with 8 processor threads or fewer the game's workers sleep at once when there is nothing to do, and leave the processor to those with work (`VIbe_PC_JOB_LOOK=30` has it as before).
- Native: four times the places for the game's jobs, which ran out when much was loaded at once and ended the game (`VIbe_PC_JOB_ROOM=0`).
- Native: everything that is built for ray tracing on the graphics queue shares one work buffer, which takes less of the graphics card's memory.
- Native: the program that places the light probes is far smaller, which AMD's cards need (3 ms a frame were measured on an RX 6600 by the project it comes from). For this the graphics programs are made once more after the update.
- Native: the lighting recorded by two threads is cut at an earlier place, which mends its dark shadows. Still off, as it was no faster where it was measured (`VIbe_PC_JOB_HALVES=1`, or `turns` to compare).

## VIbe 3.0.5

- Native looks at what Windows has moved out of the graphics card's memory, for all programs together, and gives back what is only kept for later before memory runs out (`VIbe_MEMORY_GOVERNOR=0` leaves it as it was).
- Native keeps streams it unpacked a short time ago, as far as the PC's memory allows (`VIbe_INFLATE_CACHE_MB`).
- Native: textures get finer more evenly at driving speed, and keep what they have when memory is short (`VIbe_TEXTURES_AT_SPEED=off`).
- Native: finished graphics lists go to the card earlier when the next one is not ready (`VIbe_PC_HAND_OVER=0`), and sizes the driver has told for ray tracing are not asked for again.
- Native: eight places for audio commands instead of two (`VIbe_AUDIO_RING_8=0`), and four more guards against ends of the game (`VIbe_PC_GAME_GUARDS=0`).
- Native: the log is written by a thread of its own, and the program's own memory comes in large pages where the account may have them (`VIbe_LARGE_PAGES`).
- Releases are built for processors with AVX2, which the titles need anyway.
- Switches of earlier programs under other names are not read any more; each has its `VIbe_` name.

## VIbe 3.0.4

- Tools has a new **OceanBridge** tab between **Mod Settings** and **VIbe Music**. When OceanBridge is not installed, it offers a one-click install from the store; when installed, it shows OceanBridge's main settings and customization options (`ocean_bridge.ini` and optional `ls_map.ini`), build status, and a button to open its standalone builder.

## VIbe 3.0.3

- Tools has a last page, **Mod Settings**: the settings of the installed mods, one mod at a time, with arrows to the one before and after. It is made out of each mod's own .ini file and its comments. A mod can describe its settings better with a file in the folder `mod-settings`; `docs/MOD-SETTINGS.md` says how.

## VIbe 3.0.2

- Tools has a page for **VIbe Music**: your own podcasts and radio stations. It can be installed there or from the store's VIbe tab.
- Tools has a page for **VIbeStation**: add your own games from this PC or by a link, and give each a name, a description and a picture for the television. It needs VIbeStation 0.2.0.

## VIbe 3.0.1

- The store can install VIbe-Roster. It asks for VIbe Together first and never touches VIbe Together's files.
- A project without a release now says "Code only, no download yet".

## VIbe 3.0.0

- One launcher for both ways to run a title: **Rendering method** is its first setting. Native is VIbe 2.0. Translation is the engine of VIbe 1.0, whose source is in the folder `translation`.
- Translation needs no supplied graphics programs any more: those with ray tracing, and the others that need special treatment, are made during setup out of the player's own copy.
- Each method has its own files, settings, cache and saves. The first start with one copies the other one's saves.
- Resolution on Auto is the size Windows shows the main screen in, also when Windows enlarges text and windows.
- The start-up mark says only "The Sweet Taste Of VIctory".
- The Mod Store has a tab VIbe with Temerarious' own projects only.
- Native: some graphics programs hand less from one step to the next, constants read past their end are nought as on the console, and frame generation ends properly when it is turned off in the game.
- Translation's corrections of graphics programs are written as differences, as Native's are: what stays the title's is taken from the player's copy when a correction is applied.

## VIbe-2.0.1

- 15 live themes: realistic moving scenes, drawn by code. They stand still while a game runs. An accent color of your own colors the scene too.
- The launcher's main tabs can sit on the left, at the top, on the right or at the bottom, with names or as icons only.
- The launcher's panels can be glass, clear glass or solid.
- The VIbe logo is black obsidian with a red outline, in the launcher and in the counter (`F9`).

## VIbe-2.0

- The PC program and every graphics program are made on the player's PC, out of their own copy. No part of a title is in this source or in a release.
- Corrections of single graphics programs are written as differences: what stays the title's is taken from the player's copy when the correction is applied.
- The effect of dirt and injuries on surfaces is no longer in squares of 8 by 8 pixels.
- The menu (`F10`) has the tabs, groups, switches and sliders of VIbe, and the counter (`F9`) its look.
- Reflections at the picture's full size (`full_reflections`).
- Moving figures stay in the ray traced shadows of every frame.
- The first start also prepares the programs of what fades in or out. Before, the game stood still for a moment at the first sight of each.
- A draw is no longer left out when it wants a pipeline state at the very moment that state is put away as unused.
- The Mod Store is back in a new form: it reads PortWatch's public list on the player's PC and shows, in that list's categories, the mods that were looked at and expected to work. VIbe carries only the rules of how each is put in place.
- What an earlier version of a base this stands on did is in that base's own history; the licences are in `LICENSE` and `THIRD-PARTY-LICENSES.txt`.
