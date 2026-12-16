# Progress

**Date:** 2026-12-16. **Phase:** P1 Playable. **Next chunk:** C3 (in progress).

## What exists

- [REPORTED] NBT/region/packet basics/chunk storage/Java random+noise exist.
- [REPORTED] Shape+caves+surface byte-identical to jar on sampled chunks; populate partial.
- [SEEN] Client: winit+wgpu windowed renderer (vertex+atlas textured chunk meshes), in-process Game.
- [DONE] C0: replan docs + `.claude/settings.json` committed; dev profile opt-levels added. `cargo check --workspace` passed.
- [DONE] C1: in-process Game + tick/step_player 20 TPS; windowed singleplayer (no socket); chunk gen/stream off main thread; `--smoke N`. Smoke 200 ticks clean.
- [DONE] C2: AABB physics (gravity/jump/axis-separated collision) wired into Game. Tests pass (land on floor, stopped by wall, jump height). Smoke clean.
- [DONE] C3 partial: mesher (face-culling+atlas UVs) + tests pass; runtime jar asset loader; wgpu renderer wired (winit loop, depth, culling, terrain.png from jar, fog, mesh refresh on edit); committed asset copies removed. Smoke clean.

## Known risks

- [SEEN] Mid-packet TCP desync risk remains in net code (P1 singleplayer avoids net; fix in C16).
- [SEEN] Mojang assets removed from repo tree; runtime loads from local jar (needs jar present).
- [SEEN] Tests/tools contain absolute `C:\Users\liqui` paths.

## Blockers

None.

## Waiting on user

Nothing yet. C3 visual check pending when runnable: textures upright/correct, no obvious holes, smooth movement.

## Last chunk

C3 partial (bb07480,93d37d1,40a0750,468ec54): mesher tests (2 pass), jar loader, winit+wgpu renderer, terrain atlas from jar, fog/depth/culling, block-edit remesh. Verified: `cargo check -p melon-client`; `cargo test -p melon-client mesher` (2 passed); `cargo run -p melon-client -- --smoke 200` => `SMOKE ticks=200 x=0.500 y=56.620 z=-1.700 chunks_loaded=90`. Remaining C3: crosshair overlay, menu as textured quads, final C3 user checklist.
