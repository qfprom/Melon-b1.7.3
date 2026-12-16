# Progress

**Date:** 2026-12-16. **Phase:** P1 Playable. **Next chunk:** C1.

Tags: **[REPORTED]** claimed by the previous agent, treated as true, **not verified**.
**[SEEN]** read in the source on 2026-12-16, not run. Nothing was built or tested during this replan.

## What exists

- [REPORTED] Workspace builds. `cargo test --workspace` passed on 2026-12-15 (counts differ between log entries).
- [REPORTED] NBT, region files, packet basics, chunk storage, Java-compatible random and noise.
- [REPORTED] Shape + caves + surface byte-identical to the jar on sampled chunks.
- [REPORTED] Populate (ores, trees, lakes and so on) is partial: chunk (0,0) is 1 block off, neighbors over 1,000 blocks off.
- [REPORTED] Server `--serve` handles one offline client at a time and sends a 3x3 spawn area.
- [SEEN] Client: minifb window, menu, per-pixel software raycast with flat block colors.
- [SEEN] Break/place changes only the client's copy of the world. Nothing is sent to the server.
- [SEEN] Collision is a single point under the player. No walls.
- [SEEN] Server ignores player movement, saves nothing, uses seed 1, and does not call populate.

## Known risks

- [SEEN] Client and server read packets with a short socket timeout. A timeout mid-packet would likely desync the
  stream. P1 takes networking out of singleplayer; fix this in C16.
- [SEEN] Mojang textures, font, logo, language file and splashes are committed under `crates/client/assets/`.
  C3 removes them from the tree. They stay in git history; the user decides what to do about that.
- [SEEN] Tests and `tools/reference/extract_signatures.py` contain absolute `C:\Users\liqui` paths.

## Blockers

None.

## Waiting on user

Nothing yet. Chunk checklists go here; continue without waiting for replies.

## Last chunk

C0 Setup (commit dddfc0d): replan docs/.claude settings committed; dev profile opt-levels added to Cargo.toml; `cargo check --workspace` passed.
