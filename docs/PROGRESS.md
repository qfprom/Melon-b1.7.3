# Progress

**Date:** 2026-12-16. **Phase:** P1 Playable. **Next chunk:** C1 (in progress).

## What exists

- [REPORTED] Workspace builds. NBT/region/packet basics/chunk storage/Java random+noise exist.
- [REPORTED] Shape+caves+surface byte-identical to jar on sampled chunks; populate partial.
- [SEEN] Client: minifb window, menu, per-pixel software raycast with flat block colors (socket-based).
- [SEEN] Break/place changes only the client's copy of the world. Nothing is sent to the server.
- [SEEN] Collision is a single point under the player. No walls.
- [SEEN] Server ignores player movement, saves nothing, uses seed 1, and does not call populate.
- [DONE] C0: replan docs + `.claude/settings.json` committed; dev profile opt-levels added. `cargo check --workspace` passed.
- [DONE] C1 (partial): `melon-core::game::Game` + `tick(input)` at 20 TPS, chunk gen (shape+caves+surface+populate as-is), `melon-client --smoke N` (no window). Smoke 200 ticks exits cleanly.

## Known risks

- [SEEN] Client/server read packets with short socket timeout (mid-packet desync risk). P1 takes networking out of singleplayer; fix in C16.
- [SEEN] Mojang textures/font/logo/lang/splashes committed under `crates/client/assets/` (C3 removes from tree).
- [SEEN] Tests/tools contain absolute `C:\Users\liqui` paths.

## Blockers

None.

## Waiting on user

Nothing yet. Chunk checklists go here; continue without waiting for replies.

## Last chunk

C1 partial (commit e4bed87): added in-process Game and headless smoke. Remaining C1: wire windowed client to in-process Game (no socket), stream chunks around player off main thread.
