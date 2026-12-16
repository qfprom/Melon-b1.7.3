# Progress

**Date:** 2026-12-16. **Phase:** P2 Survival (in progress). **Next chunk:** C9 block light across chunk borders (see AGENT_WORKFLOW.md "Known traps"), then C10 lava check, then C13 menus. Read `docs/AGENT_WORKFLOW.md` first.

## What exists

- [DONE] C0-C4: setup, in-process Game + smoke, AABB physics, wgpu renderer, block registry, break/place.
- [DONE] C6: save/load level.dat, regions, player.dat (inventory, position, health, spawn).
- [DONE] C7/C8: 2x2 and 3x3 recipes, tool durability, timed mining, furnace smelting, furnace commands.
- [DONE] C11: fall damage, drowning, food, respawn, bed spawn point.
- [DONE] C12: mob framework, cow/sheep/chicken, zombie attacks, spawning, mob drops.
- [PARTIAL] C5: item stacks, pickup, unstackable tools. Inventory screen and 36-slot UI not verified.
- [PARTIAL] C9: sky light spreads sideways into overhangs; block light spreads within a chunk. Light does not cross chunk borders yet. Day/night clock exists.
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

## Last chunk

- 3825588: fluid flow timing/reach (water 5 ticks/7, lava 30/3), water+lava to cobble; title menu Beta layout.
- b2888f1: sky light spreads into overhangs. Verified by `sky_light_spreads_into_overhang`.
- Attempted, reverted: cross-chunk block light. Causes a 64 GB allocation in `game::tests::attack_mob_drops_item`.
- Workspace suite green at HEAD. Title menu verified by screenshot only; the user has not yet confirmed it.
