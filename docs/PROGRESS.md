# Progress

**Date:** 2026-12-16. **Phase:** P1 Playable. **Next chunk:** C2.

## What exists

- [REPORTED] NBT/region/packet basics/chunk storage/Java random+noise exist.
- [REPORTED] Shape+caves+surface byte-identical to jar on sampled chunks; populate partial.
- [SEEN] Client: minifb window, per-pixel software raycast with flat block colors.
- [DONE] C0: replan docs + `.claude/settings.json` committed; dev profile opt-levels added. `cargo check --workspace` passed.
- [DONE] C1: `melon-core::game::Game` + `tick/step_player` at 20 TPS; in-process windowed singleplayer (no socket/server); chunk generation/streaming off main thread (worker channel); `melon-client --smoke N` (no window). Smoke 200 ticks exits cleanly.

## Known risks

- [SEEN] Client/server read packets with short socket timeout (mid-packet desync risk). P1 takes networking out of singleplayer; fix in C16.
- [SEEN] Mojang textures/font/logo/lang/splashes committed under `crates/client/assets/` (C3 removes from tree).
- [SEEN] Tests/tools contain absolute `C:\Users\liqui` paths.

## Blockers

None.

## Waiting on user

Nothing yet. Chunk checklists go here; continue without waiting for replies.

## Last chunk

C1 (commits e4bed87, 42a2e20): in-process Game + smoke + windowed client wired to Game (no socket) with background chunk generation worker. Verified: `cargo check -p melon-client`; `cargo run -p melon-client -- --smoke 200` => `SMOKE ticks=200 x=0.500 y=65.620 z=-19.500 chunks_loaded=99`.
