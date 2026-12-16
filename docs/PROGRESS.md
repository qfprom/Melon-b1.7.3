# Progress

**Date:** 2026-12-16. **Phase:** P1 Playable. **Next chunk:** C4.

## What exists

- [REPORTED] NBT/region/packet basics/chunk storage/Java random+noise exist.
- [REPORTED] Shape+caves+surface byte-identical to jar on sampled chunks; populate partial.
- [SEEN] Client: winit+wgpu windowed renderer (chunk meshes), in-process Game.
- [DONE] C0: replan docs + `.claude/settings.json`; dev profile opt-levels. `cargo check --workspace` passed.
- [DONE] C1: in-process Game + tick/step_player 20 TPS; windowed singleplayer (no socket); chunk gen/stream off main thread; `--smoke N`. Smoke 200 ticks clean.
- [DONE] C2: AABB physics (gravity/jump/axis-separated collision) wired into Game. Tests pass (land/floor, wall, jump height). Smoke clean.
- [DONE] C3: mesher (face-culling+atlas UVs) + tests; winit+wgpu renderer (depth/culling/fog/crosshair), terrain.png loaded from runtime jar, chunk remesh on edit, minimal menu->play launch flow. Smoke clean.

## Known risks

- [SEEN] Mid-packet TCP desync risk remains in net code (P1 singleplayer avoids net; fix in C16).
- [SEEN] Mojang assets removed from repo tree; runtime loads from local jar (needs jar present).
- [SEEN] Tests/tools contain absolute `C:\Users\liqui` paths.

## Blockers

None.

## Waiting on user

C3 visual check (run `cargo run -p melon-client`): 1) menu appears and Enter/click starts world? 2) blocks textured/upright, no obvious holes? 3) movement/jump/crosshair feel OK?

## Last chunk

C3 (bb07480..95d1d55): winit+wgpu renderer + runtime jar terrain atlas + fog/crosshair + menu launch flow. Verified: `cargo check -p melon-client`; `cargo test -p melon-client mesher` (2 passed); `cargo run -p melon-client -- --smoke 200` => `SMOKE ticks=200 x=0.500 y=56.620 z=-1.700 chunks_loaded=90`.
