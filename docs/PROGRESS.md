# Progress

**Date:** 2026-12-16. **Phase:** P1 Playable (C6 done). **Next chunk:** P1 gate then C7.

## What exists

- [DONE] C0-C2: setup, in-process Game+smoke, AABB physics.
- [DONE] C3: winit+wgpu renderer, terrain atlas from runtime jar, fog/crosshair, menu->play flow, mesher tests.
- [DONE] C4: block registry + break/place through Game.
- [DONE] C5: ItemStack/Inventory/ItemEntity, drop-on-break, pickup.
- [DONE] C6: save/load level.dat+regions+player.dat (inventory/pos). Roundtrip tests pass (blocks+inventory).
- [REPORTED] Shape+caves+surface byte-identical to jar on sampled chunks; populate partial.

## Known risks

- [SEEN] Mid-packet TCP desync risk remains in net code (fix in C16).
- [SEEN] Mojang assets removed from repo tree; runtime loads from local jar.
- [SEEN] Tests/tools contain absolute `C:\Users\liqui` paths.

## Blockers

None.

## Waiting on user

C3 visual check (run `cargo run -p melon-client`): menu/Enter starts world, textures upright, movement/jump/crosshair OK?

## Last chunk

C6 (5fc3470,a943374): save/load world+player+inventory. Verified: `cargo test -p melon-core save --lib` (2 passed, incl blocks+inventory roundtrip). Smoke previously clean: `--smoke 200 => SMOKE ticks=200 x=0.500 y=56.620 z=-1.700 chunks_loaded=90`.
