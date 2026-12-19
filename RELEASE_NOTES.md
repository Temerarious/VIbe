VIbe 1.3.0

The layer is brought up to the VTLE Project Umbrella's 0.8.1 release, from the 0.7.3 that VIbe 1.0.7 to 1.2.0 were built on, so this release carries 0.7.4 to 0.8.1. VIbe's own work is kept, including the phone screen for mods, the bottom progress card, the start-up mark and the compact F9 counter, and the new in-game panels are drawn in VIbe's colours.

First start: keep your cache. Shaders are translated once more, because the translator changed; the pipelines are prepared and the start-up manifest is refreshed, and the driver's pipeline blobs are reused. On AMD cards more shaders are prepared again than on NVIDIA, because of the terrain and ray-query fixes below.

Performance and stutter:
- CPU: command recording and list translation take fewer locks, translators get priority by demand, copy-queue batches are joined within each submission, heap uploads are staged in bulk, and logging is written by a background thread instead of the frame's.
- CPU hot paths in drawing, descriptors, command lists, uploads and audio take less time per frame, and command lists can close on other threads.
- Frame cap: waits to an absolute deadline, so a late frame does not push the next one back.
- VRAM: copy memory is reused in smaller 4 MB slabs instead of growing in 16 MB steps, ray-tracing memory has slabs of its own, and on NVIDIA the game's prebuilt ray-tracing structures are compacted. Idle bind and indirect buffers are trimmed.
- Storage: adjacent DirectStorage writes are batched, texture reads spread across workers, and the decode cache lets go of entries outside its lock.
- Driving: freezes and late textures at speed are fixed without turning off deferred lists, through priority changes between the translators, pipeline compiling and streaming.
- NVIDIA: the driver's shader cache is mapped at start-up, so the first uncached pipeline in the world no longer freezes the game for seconds.
- DLSS Ray Reconstruction on cards with less than 10 GB of VRAM: the fallback Super Resolution feature is released after a few seconds of steady Ray Reconstruction, instead of both staying in VRAM.
- Audio threads stay on fast cores and out of Windows' power throttling.
- CPU, from 0.8: descriptor tables take per-block locks instead of one global lock, lighting and post-pass splits record in parallel, command lists are grouped and closed on worker threads, and copies and Opus decoding use AVX2.
- Streaming, from 0.8: textures are detiled in one pass and DirectStorage reads plain files straight into the mip buffers; unmapped textures are evicted in batches, so long drives no longer build up memory or flash old textures.
- VRAM, from 0.8: copy slabs retire when VRAM is tight, ray-tracing slabs are 2 MB, depth-plane twins are made only when needed, small buffers are packed together and VRAM pressure is relieved faster. Idle sharpening textures are released while sharpening is off.
- Reflex: when the game is CPU-bound, the low-latency mode pauses itself instead of costing frame rate, and Streamline Reflex follows NVIDIA's SDK more closely.
- Shader preparation skips prepared pipelines only after the driver's cache is checked, and no longer throttles itself falsely on 16 GB and 32 GB PCs.

In the game:
- F10 is redesigned: Graphics, Display, Controls, Key bindings and Advanced tabs, usable with the mouse, with an info panel that says what each setting does and when a setting needs a restart. It is drawn in the theme you picked in VIbe's launcher, in Segoe UI as the launcher is, with VIbe's mark.
- F9: the first size is still VIbe's compact counter, now in your theme; the larger sizes are the new full panels, with a 12-second frame-time graph, the frame generation in use and where VRAM goes.
- F10 → Display → Overlays: Overlay opacity (40 to 100%, 80% by default), F9 position (any corner) and F10 size (75 to 115%). The panels, the progress card and the start-up mark are blended into the picture in SDR, HDR10, scRGB and with DLSS Frame Generation.
- Sharpening: NVIDIA Image Scaling (NIS) can be picked, and RCAS and CAS keep bright HDR highlights and bloom.
- Perf Alerts: a banner when something holds the frame rate back (GPU, CPU, VRAM, RAM or shader compiling), and a `Limiter:` line in F9 and F10. Set it to Auto, Always or Off in F10; F11 dismisses an alert.
- HDR: peak brightness, black level, brightness and HUD brightness in F10 → Display, applied at once.
- Rain Fix (off by default, in F10): seasonal wet weather shows falling rain.
- Series S Auto upscaling is now Quality (1280x720 inside 1920x1080).
- Reflex 2 Frame Warp is updated (off by default, experimental).
- The progress card says what is happening: checking the shader cache, loading shaders from it, compiling or building.
- Photo Mode saves full-resolution PNGs, HDR10 included, and phone photos outside 16:9 come out straight.
- Each stick has its own sensitivity and response curve, and Windows' swapped mouse buttons are respected.
- Water transmission is shared across the full grid and local lights.

Fixes, from 0.8:
- Reflections: doubled, smeared or ghosted ray-traced reflections on NVIDIA are fixed, and bathroom and full-length mirrors are no longer dark or patchy. Lighting and Phase 11 splitting are on by default again.
- Lighting: distant streetlamps light again, black squares in sunlight are gone, and underwater light is right.
- Blue or cyan specks from one texture format's memory accounting are fixed.
- AMD: black terrain and stretched mud on RDNA cards are fixed, and ray-query guards stop the GPU hangs on RDNA 4.
- DLSS: openNR works with 2x DLSS Frame Generation on RTX 40. On RTX 20 and 30 cards, DLSS Frame Generation loads with the game when unlocked or INT8 is picked, so it can be turned on in F10 without a restart.
- Crashes: the draw-record crash at +0x4f3fc13 is fixed, indirect work is split to D3D12's limit, and overlay or trainer windows no longer cause a white screen at start-up.
- Wine and Proton: streamed texture views and ray-tracing copies are synchronized, and Ray Reconstruction starts cleanly.
- DirectStorage: failed compressed reads are retried before the slower fallback.

Files:
- **VIbe-Setup.exe**: installs VIbe and its launcher (per user, no administrator rights).
- **vibe-win64.zip**: the same programs, portable.
- **SHA256SUMS.txt**: checksums of both.

Built by GitHub Actions from this tag's source. Verify with `gh attestation verify VIbe-Setup.exe --repo Temerarious/VIbe`.

Credit for the layer goes to The VTLE Project Umbrella.
