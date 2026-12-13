VIbe 1.0.3

- Mods can draw on the in-game phone's own screen. A native mod hands VIbe a picture of the phone's screen (VIbe.exe exports `VIbe_phone_give`, `VIbe_phone_hold` and `VIbe_phone_painted`); while it holds it, VIbe puts it on the phone in the player's hand and keeps the phone's buttons (d-pad, A, B, left stick, arrows, WASD, Enter, Space, Backspace) from the game, so the mod's app can be used without moving the phone underneath. VIbe Together 0.2.0 opens on the phone this way.
- Mod Store: a mod's button reads Installed while it is current and Update when a newer release is out; mods placed by hand are recognised as installed.

Files:
- **VIbe-Setup.exe**: installs VIbe and its launcher (per user, no administrator rights).
- **vibe-win64.zip**: the same programs, portable.
- **SHA256SUMS.txt**: checksums of both.

Built by GitHub Actions from this tag's source. Verify with `gh attestation verify VIbe-Setup.exe --repo Temerarious/VIbe`.

Credit for the layer goes to The VTLE Project Umbrella.
