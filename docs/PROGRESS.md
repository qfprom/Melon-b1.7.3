# Progress

**Date:** 2026-12-16. **Phase:** P2 Survival (in progress). **Next chunk:** C9/C10 finish (light propagation, lava), then C13 menus.

## What exists

- [DONE] C0-C4: setup, in-process Game + smoke, AABB physics, wgpu renderer, block registry, break/place.
- [DONE] C6: save/load level.dat, regions, player.dat (inventory, position, health, spawn).
- [DONE] C7/C8: 2x2 and 3x3 recipes, tool durability, timed mining, furnace smelting, furnace commands.
- [DONE] C11: fall damage, drowning, food, respawn, bed spawn point.
- [DONE] C12: mob framework, cow/sheep/chicken, zombie attacks, spawning, mob drops.
- [PARTIAL] C5: item stacks, pickup, unstackable tools. Inventory screen and 36-slot UI not verified.
- [PARTIAL] C9: basic skylight and torch light, day/night clock. No block-propagation recalc beyond place/break.
- [PARTIAL] C10: water spread tick only. Lava not done.
- [PARTIAL] C13: chat and /give (item names and IDs), options state, HUD in title. No pause menu, key bindings.
- [PARTIAL] C14/C15: common block drops, multi-count drops, basic redstone power, torch powering.
- [PARTIAL] C16: server path in serve mode (handshake, login, chunks, dig/place, time). Two-client gate not run.
- [PARTIAL] Worldgen: shape, caves, surface, populate match jar references on sampled chunks (see PARITY_STATUS).
- Not started: C17 weather/particles/audio, C18 Nether, pistons, pause/options GUI.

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

Rendering fix: camera matrix multiplied in the wrong order (world drew as stretched slivers) — fixed, with a unit test that fails on the old order. Title menu now uses the jar's gui/background, gui/logo, gui/gui sprites and font/default text; Singleplayer and Quit Game are clickable. Options and Multiplayer are not shown yet. Visual result not checked by the agent; see the checklist.

Reconciled docs with git history and pushed `77fb111` (`/give` item names). Verified: `cargo check --workspace` clean (warnings only); `cargo test --workspace` all green.
