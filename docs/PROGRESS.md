# Progress

**Date:** 2026-12-16. **Phase:** P1 Playable. **Next chunk:** C3 (in progress).

## What exists

- [REPORTED] NBT/region/packet basics/chunk storage/Java random+noise exist.
- [REPORTED] Shape+caves+surface byte-identical to jar on sampled chunks; populate partial.
- [SEEN] Client: minifb window, per-pixel software raycast with flat block colors.
- [DONE] C0: replan docs + `.claude/settings.json` committed; dev profile opt-levels added. `cargo check --workspace` passed.
- [DONE] C1: in-process Game + tick/step_player 20 TPS; windowed singleplayer (no socket); chunk gen/stream off main thread; `--smoke N`. Smoke 200 ticks clean.
- [DONE] C2: AABB physics (gravity/jump/axis-separated collision) wired into Game. Tests pass (land on floor, stopped by wall, jump height). Smoke clean.
- [DONE] C3 partial: chunk mesher (face-culling) + tests pass; runtime jar asset loader (`MELON_BETA_JAR`/default Prism jar path); wgpu/winit/png deps added; committed asset copies removed. Smoke clean.

## Known risks

- [SEEN] Client/server read packets with short socket timeout (mid-packet desync risk). P1 takes networking out of singleplayer; fix in C16.
- [SEEN] Mojang assets removed from repo tree; runtime loads from local jar (needs jar present).
- [SEEN] Tests/tools contain absolute `C:\Users\liqui` paths.

## Blockers

None.

## Waiting on user

Nothing yet. Chunk checklists go here; continue without waiting for replies.

## Last chunk

C3 partial (bb07480): mesher + face-culling tests (2 passed), jar asset loader, wgpu/winit deps. Verified: `cargo test -p melon-client mesher` (2 passed); `cargo run -p melon-client -- --smoke 200` => `SMOKE ticks=200 x=0.500 y=56.620 z=-1.700 chunks_loaded=90`. Remaining C3: wgpu chunk-mesh renderer + textured quads menu + crosshair/fog/depth using runtime jar assets.
