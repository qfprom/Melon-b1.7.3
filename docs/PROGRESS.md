# Progress

**Date:** 2026-12-16. **Phase:** P2 Survival (in progress). **Next chunk:** C13 options/key bindings, then C17 weather/particles/audio. Read `docs/AGENT_WORKFLOW.md` first.

## What exists

- [DONE] C0-C4: setup, in-process Game + smoke, AABB physics, wgpu renderer, block registry, break/place.
- [DONE] C6: save/load level.dat, regions, player.dat (inventory, position, health, spawn).
- [DONE] C7/C8: 2x2 and 3x3 recipes, tool durability, timed mining, furnace smelting, furnace commands.
- [DONE] C11: fall damage, drowning, food, respawn, bed spawn point.
- [DONE] C12: mob framework, cow/sheep/chicken, zombie attacks, spawning, mob drops.
- [PARTIAL] C5: item stacks, pickup, unstackable tools. Inventory screen and 36-slot UI not verified.
- [PARTIAL] C9: sky light spreads sideways into overhangs; block light spreads across chunk borders. Day/night clock exists.
- [PARTIAL] C10: water spread tick only. Lava not done.
- [PARTIAL] C13: chat and /give (item names and IDs), options state, HUD in title, pause menu (Back to Game / Save and Quit). No key bindings screen.
- [PARTIAL] C14/C15: common block drops, multi-count drops, basic redstone power, torch powering.
- [PARTIAL] C16: server path in serve mode (handshake, login, chunks, dig/place, time). Two-client gate not run.
- [PARTIAL] Worldgen: shape, caves, surface, populate match jar references on sampled chunks (see PARITY_STATUS).
- [PARTIAL] C17: weather state machine (rain/thunder timers) in core; particles/audio not started.
- [PARTIAL] C18: Nether 1:8 coordinate scaling and 4x5 portal frame detection in core.
- [PARTIAL] Pistons: 12-block push line with bedrock/obsidian blocking in core.
- Not started: key bindings GUI, P4 parity passes.

## Known risks

- [SEEN] Mid-packet TCP desync risk: framing fixes landed in C16 but the fuzz-style check is only smoke-level.
- [SEEN] Mojang assets are not in the repo tree; runtime loads from the local jar.
- [SEEN] `world/` (save output from manual runs) is untracked; keep it out of commits.
- [SEEN] `minifb` is an unused dependency in `melon-client`.

## Blockers

None.

## Waiting on user

Run `cargo run -p melon-client` and check (up to 5, yes/no):
1. Main menu shows the dirt background, logo, and labelled buttons; hover highlights; Singleplayer starts a world.
2. Terrain textures are upright and no holes show.
3. Mining a block with a pickaxe holds for a while and drops the item.
4. Crafting via chat (`/give planks 4`, then the recipe path) gives the expected result.
5. Walking into water and lava: water spreads, lava does not yet (expected gap).

## Last chunk

- C9/mesher: added `light_brightness` curve and culled glass/ice internal faces in `crates/client/src/mesher.rs`. Verified with `light_brightness_scales_from_dark_to_full`, `water_to_water_faces_are_culled`, and `cargo test --workspace`.
