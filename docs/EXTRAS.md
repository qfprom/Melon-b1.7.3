# Extras: our own additions

Things this client can do that Beta 1.7.3 cannot. They are all behind one build toggle, the cargo feature `extras` of
`melon-client`, which is **off** by default.

```powershell
cargo build --release -p melon-client --features extras   # target/release/melon-client.exe
```

A build without the feature overwrites the same file, so rebuild with it before playing.

## Rules

- Without the feature, the client behaves, draws and writes files exactly like Beta. Parity harnesses always run
  without it.
- With the feature, every default matches Beta. Nothing changes until the player changes a setting.
- Code goes in `crates/client/src/extras.rs`. Other files only get short `#[cfg(feature = "extras")]` hooks.
- Settings go in `extras.txt` in the game folder, as `name:value` lines. `options.txt` stays exactly Beta's. A missing or
  damaged value means the default, and values out of range are clamped.
- Add an entry below for each addition.

## Additions

### FOV slider

Modern Minecraft's field of view setting, in the free cell of the main Options screen after Difficulty.

- 30 to 110 whole degrees, default 70, which is Beta's fixed angle. Shown as "FOV: Normal" at 70 and "FOV: Quake Pro"
  at 110. Takes effect at once. Saved as `fov` when the Options screen closes.
- It sets the vertical angle of the world. Beta's own changes (60 under water, the zoom on death) scale in proportion.
  Culling follows the same projection.
- The hand, the held item and the overlays in front of the eyes (fire, water, inside a block) keep Beta's angle.

### Remembered player name

Without `--username`, Beta plays as "Player" and up to three digits, made up anew at every start. On a server that is a
different player each time, with an empty inventory. This keeps the first name.

- Saved as `name` when it is made up. 1 to 16 letters, digits or underscores; anything else counts as missing.
- `--username` goes first and is not saved.
