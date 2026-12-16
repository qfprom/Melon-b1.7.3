# Progress

**Date:** 2026-12-16. **Phase:** P1 Playable. **Next chunk:** C3.

## What exists

- [REPORTED] NBT/region/packet basics/chunk storage/Java random+noise exist.
- [REPORTED] Shape+caves+surface byte-identical to jar on sampled chunks; populate partial.
- [SEEN] Client: minifb window, per-pixel software raycast with flat block colors.
- [DONE] C0: replan docs + `.claude/settings.json` committed; dev profile opt-levels added. `cargo check --workspace` passed.
- [DONE] C1: in-process Game + tick/step_player 20 TPS; windowed singleplayer (no socket); chunk gen/stream off main thread; `--smoke N`. Smoke 200 ticks clean.
- [DONE] C2: AABB physics (gravity/jump/axis-separated collision, solid block table) wired into Game. Tests: land on floor, stopped by wall, jump height pass. Smoke 200 ticks clean.

## Known risks

- [SEEN] Client/server read packets with short socket timeout (mid-packet desync risk). P1 takes networking out of singleplayer; fix in C16.
- [SEEN] Mojang textures/font/logo/lang/splashes committed under `crates/client/assets/` (C3 removes from tree).
- [SEEN] Tests/tools contain absolute `C:\Users\liqui` paths.

## Blockers

None.

## Waiting on user

Nothing yet. Chunk checklists go here; continue without waiting for replies.

## Last chunk

C2 (44fa318): physics module + Game integration. Verified: `cargo test -p melon-core --lib physics::tests` (3 passed); `cargo run -p melon-client -- --smoke 200` => `SMOKE ticks=200 x=0.500 y=56.620 z=-1.700 chunks_loaded=90`.
