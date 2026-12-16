# Progress

**Date:** 2026-12-16. **Phase:** P1 Playable. **Next chunk:** C6 (finish) then C7.

## What exists

- [REPORTED] NBT/region/packet basics/chunk storage/Java random+noise exist.
- [REPORTED] Shape+caves+surface byte-identical to jar on sampled chunks; populate partial.
- [SEEN] Client: winit+wgpu windowed renderer (chunk meshes), in-process Game.
- [DONE] C0: replan docs + `.claude/settings.json`; dev profile opt-levels. `cargo check --workspace` passed.
- [DONE] C1: in-process Game + tick/step_player 20 TPS; windowed singleplayer (no socket); chunk gen/stream off main thread; `--smoke N`. Smoke 200 ticks clean.
- [DONE] C2: AABB physics wired into Game. Tests pass. Smoke clean.
- [DONE] C3: mesher (face-culling+atlas UVs) + tests; winit+wgpu renderer (depth/culling/fog/crosshair), terrain.png from runtime jar, mesh remesh on edit, minimal menu->play launch flow. Smoke clean.
- [DONE] C4: block registry table (Beta IDs) + Game break/place APIs. Tests pass. Smoke clean.
- [DONE] C5: ItemStack/Inventory/ItemEntity, drop-on-break, pickup. Stack tests pass. Smoke clean.
- [DONE] C6 partial: level.dat + region chunk save/load roundtrip in core (blocks roundtrip test passes). Inventory/world-select UI not wired.

## Known risks

- [SEEN] Mid-packet TCP desync risk remains in net code (P1 singleplayer avoids net; fix in C16).
- [SEEN] Mojang assets removed from repo tree; runtime loads from local jar (needs jar present).
- [SEEN] Tests/tools contain absolute `C:\Users\liqui` paths.

## Blockers

None.

## Waiting on user

C3 visual check (run `cargo run -p melon-client`): 1) menu appears and Enter/click starts world? 2) blocks textured/upright, no obvious holes? 3) movement/jump/crosshair feel OK?

## Last chunk

C6 partial (5fc3470): save/load roundtrip (level.dat+regions). Verified: `cargo test -p melon-core save --lib` (1 passed). Next: wire save/load into Game + inventory persistence, then C7.
