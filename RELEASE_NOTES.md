VIbe 1.0.10

Long play sessions:
- The textures the game draws into each frame are kept on the graphics card first when its memory runs short, so Windows moves textures that are only read to the PC's memory instead (`VIbe_RESIDENCY_TARGETS=0` turns this off).
- Texture compaction only moves textures out of a heap it can then free, instead of copying textures around the card for nothing once its memory is full (`VIbe_COMPACT_WHOLE_HEAPS=0` turns this off).
- The log's card memory summary counts both.

Files:
- **VIbe-Setup.exe**: installs VIbe and its launcher (per user, no administrator rights).
- **vibe-win64.zip**: the same programs, portable.
- **SHA256SUMS.txt**: checksums of both.

Built by GitHub Actions from this tag's source. Verify with `gh attestation verify VIbe-Setup.exe --repo Temerarious/VIbe`.

Credit for the layer goes to The VTLE Project Umbrella.
