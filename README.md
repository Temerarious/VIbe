# VIbe

An independent compatibility layer project bundled with a user friendly launcher, targeting clean room translations of RDNA2 on Nvidia Backends. This Project is open source, and will remain available to the public.

## Download

Get `VIbe-Setup.exe` from the [latest release](https://github.com/Temerarious/VIbe/releases/latest). It installs VIbe and its launcher into your user folder (`C:\Users\User\AppData\Local\Programs\VIbe`); no administrator rights are needed. The release also has `vibe-win64.zip` (the same programs, portable) and the source as a zip.

VIbe needs your own copy of the title's files. Nothing from any game is in this repository or in a release (see [docs/asset-policy.md](docs/asset-policy.md)).

## Verify it yourself

Every release is built by GitHub Actions from this repository, never on a private machine ([.github/workflows/release.yml](.github/workflows/release.yml)). To check a download:

- **Checksums:** compare `Get-FileHash VIbe-Setup.exe` with the release's `SHA256SUMS.txt`.
- **Provenance:** `gh attestation verify VIbe-Setup.exe --repo Temerarious/VIbe` shows the workflow run and the commit it was built from.
- **Build log:** the run behind a release is public under the repository's Actions tab.

## Build from source

Windows 10 or 11, x64, with Rust (`rustup`), the Visual Studio 2022 C++ build tools and Windows SDK, Node.js 24 with pnpm, and NSIS for the installer:

```powershell
git clone https://github.com/Temerarious/VIbe.git
cd VIbe
.\scripts\build-release.ps1
```

The programs, `VIbe-Setup.exe` and `SHA256SUMS.txt` are written to `dist\`.

## Credits

The layer is the work of The VTLE Project Umbrella. External tools and runtimes keep their own credits and licenses: see `third-party/`, `crates/VIbe-gpu/d3d12ma/` and the launcher's Download manager.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
