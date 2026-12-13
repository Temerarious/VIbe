VIbe 1.0.2

- The pipeline warm manifest is now tied to the source of the shader translator and of the host's pipeline descriptions, not to the whole VIbe.exe. An update that changes only the overlay or the launcher keeps the manifest from the run before, so the startup does not prepare every pipeline again. (The first run of 1.0.2 builds a new manifest.)

Files:
- **VIbe-Setup.exe**: installs VIbe and its launcher (per user, no administrator rights).
- **vibe-win64.zip**: the same programs, portable.
- **SHA256SUMS.txt**: checksums of both.

Built by GitHub Actions from this tag's source. Verify with `gh attestation verify VIbe-Setup.exe --repo Temerarious/VIbe`.

Credit for the layer goes to The VTLE Project Umbrella.
