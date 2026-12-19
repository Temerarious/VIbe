VIbe 1.3.0

The layer is brought up to the VTLE Project Umbrella's 0.7.7 release, from the 0.7.3 that VIbe 1.0.7 to 1.2.0 were built on, so this release carries 0.7.4 to 0.7.7. VIbe's own work is kept, including the phone screen for mods, the bottom progress card, the start-up mark and the compact F9 counter.

First start: keep your cache. Shaders are translated once more, because the translator changed; the pipelines are prepared and the start-up manifest is refreshed, and the driver's pipeline blobs are reused.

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

In the game:
- Perf Alerts: a banner when something holds the frame rate back (GPU, CPU, VRAM, RAM or shader compiling), and a `Limiter:` line in F9 and F10. Set it to Auto, Always or Off in F10; F11 dismisses an alert.
- HDR: peak brightness, black level, brightness and HUD brightness in F10 → HDR & FX, applied at once.
- Rain Fix (off by default, in F10): seasonal wet weather shows falling rain.
- Series S Auto upscaling is now Quality (1280x720 inside 1920x1080).
- Reflex 2 Frame Warp is updated (off by default, experimental).
- The progress card says what is happening: checking the shader cache, loading shaders from it, compiling or building.
- Photo Mode saves full-resolution PNGs, HDR10 included, and phone photos outside 16:9 come out straight.
- Each stick has its own sensitivity and response curve, and Windows' swapped mouse buttons are respected.
- Lighting and Phase 11 splitting are opt-in, as a reflection fix; water transmission is shared across the full grid and local lights.

Files:
- **VIbe-Setup.exe**: installs VIbe and its launcher (per user, no administrator rights).
- **vibe-win64.zip**: the same programs, portable.
- **SHA256SUMS.txt**: checksums of both.

Built by GitHub Actions from this tag's source. Verify with `gh attestation verify VIbe-Setup.exe --repo Temerarious/VIbe`.

Credit for the layer goes to The VTLE Project Umbrella.
