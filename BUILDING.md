# Building it yourself

You need Rust 1.98.1 (`rustup` takes the right one from `rust-toolchain.toml`) and Visual Studio's C++ build tools. `Cargo.lock` names
the exact libraries; the first line fetches them, and nothing is fetched while it builds.

```
cargo fetch --locked
cargo build --release --locked --offline -p VIbe-runtime -p VIbe-shadermaker
```

The Translation method's program is a workspace of its own in the folder `translation`. Its `VIbe.exe` is called `VIbe-translation.exe` in a release:

```
cargo fetch --locked --manifest-path translation/Cargo.toml
cd translation
cargo build --release --locked --offline -p VIbe
```

For a release use `build-release.ps1` instead. It builds the same and the launcher, without the folders of your PC in them, and puts the folder, the zip and (with
NSIS) `VIbe-Setup.exe` into `dist`. The launcher needs Node.js and its packages, once:

```
cd launcher
pnpm install --frozen-lockfile
cargo fetch --locked --manifest-path src-tauri/Cargo.toml
```

To play without the launcher, put `VIbe-maker.exe`, `VIbe_runtime.dll` and `shadermaker.exe` from `target\release` into the folder `bin` of the port, and start its `PLAY.cmd`.

`docs/PC_RENDER.md` and `docs/PC_SYSTEM.md` say how it works. The cache's test of the earlier layer and the parts nothing here uses were left out of this copy.
