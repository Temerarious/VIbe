# Credits

* **Hustler**, the PC renderer and system: CoinTosser, and those who worked on its `main` after version d148.
* **larp**: its authors and contributors.
* **larp more-better** 0.7.0: the rules by which the game's own ray tracing becomes ray queries of Direct3D (`crates/VIbe-shader/src/emit/sites`).
* The corrections of the graphics programs (`crates/VIbe-shader`): contributors of Hustler (FTP and others), after work in **larp more-better** (ZakME, Pina Colada, Bionov) and **DropItLikeItsHot** (RicerBoy and contributors).
* **larp-dilih** 1.2.2 and **Darner**: frame generation and Reflex (`crates/VIbe-pc/src/render/framegen.rs`, `streamline.rs`).
* **HD4s0**: Windows 10, and Windows 11 before 24H2 (`crates/VIbe-pc/src/render/nvapi.rs` and where it is used, `apps/shadermaker/build.rs`).
* **outcome** (VI-Ultrawide 0.1.9): pictures that are not 16:9 (`crates/VIbe-ultrawide`); the bars of cutscenes after DriveLab and weedude12.
* **808squigg** (Fidelity, its branch for Hustler): Ray Reconstruction (`crates/fidelity-shader`, `crates/VIbe-pc/src/render/rr`, `render/fidelity`, `render/parts.rs`, `render/water.rs`), with those whom Fidelity's own credits name for parts of it.
* **Thanontos**: the sharp edges of the sun's shadows.
* **fxceless** (bbc-mods): the entries in the pause menu (`crates/bbc-mods`).
* `apps/shadermaker` and `crates/VIbe-gpu/src/packmake.rs`: made for this release.

All of these are GPL-3.0-or-later or GPL-3.0. What came from where in detail stands in the comments of the source; those notes were kept.

* **FFmpeg** (LGPL-2.1-or-later): the tables of the sound decoder (`crates/VIbe-formats/src/xma/tables.rs`).

Libraries: libdeflate 1.27 (MIT), Opus 1.5.2 (BSD-3-Clause), D3D12 Memory Allocator (MIT, AMD), and the Rust crates in `THIRD-PARTY-LICENSES.txt`.
