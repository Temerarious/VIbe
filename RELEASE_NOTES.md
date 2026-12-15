VIbe 1.0.7

The layer is brought up to the VTLE Project Umbrella's 0.7.3 release. VIbe 1.0.0 to 1.0.4 were built on its 0.7.0, so this release also carries everything from 0.7.1 and 0.7.2. VIbe's own work is kept, including the phone screen for mods, the Mod Manager, the bottom progress card and the shader cache limit.

Performance and stutter:
- CPU scheduling: the translator's priority now follows demand, urgent work is sent first, and the worker counts are set by the number of cores.
- Streaming: a GPU detile scratch pool (opt-in batching with `VIbe_BATCH_DETILE=1`), and BCPack texture decoding about twice as fast through the pinned `fast-bcpack` 0.2.0. DirectStorage gets extra workers on CPUs with few cores, and the mip work is now compacted in the background.
- Host D3D12 barrier and descriptor fixes (opt-in scoped barriers with `VIbe_SCOPED_BARRIERS=1`), and fixes to the caching and write ordering of promoted bindings.
- On low memory, the "Compiling shaders" card says why fewer workers are making pipelines.

Stability:
- RTX 40: two of NVIDIA's sun-tile compute shaders run through unpromoted bindings. They compile once, and the shader cache otherwise stays as it is.
- `shader-replace` checks: bad dimensions, shift fields, corrupt DXIL and mismatched sidecar files are now rejected. The new sidecar files (`.cbvs`, `.srvs`, `.tsrvs`, `.tuavs`) are packaged.
- XMA audio fixes, and Proton/Wine watchdog diagnostics.
- The runtime support for DLSS 5 Neural Rendering is included (experimental and opt-in). The launcher doesn't download its files yet.

Launcher:
- "Download manager" fits on its menu line instead of ending in "...".

Files:
- **VIbe-Setup.exe**: installs VIbe and its launcher (per user, no administrator rights).
- **vibe-win64.zip**: the same programs, portable.
- **SHA256SUMS.txt**: checksums of both.

Built by GitHub Actions from this tag's source. Verify with `gh attestation verify VIbe-Setup.exe --repo Temerarious/VIbe`.

Credit for the layer goes to The VTLE Project Umbrella.
