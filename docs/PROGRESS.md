# Progress

**Date:** 2026-12-16. **Phase:** P2/P3 in progress. **Next small gap:** pick next unchecked ROADMAP item (C13 key bindings/options polish, or C14/C15 breadth) after verifying with tests. Read `docs/AGENT_WORKFLOW.md` first.

## What exists (trust git log over this list)

- [DONE] C0-C4: setup, in-process Game + smoke, AABB physics, wgpu renderer, block registry, break/place.
- [DONE] C6: save/load level.dat, regions, player.dat (inventory, position, health, spawn).
- [DONE] C7/C8: 2x2 and 3x3 recipes, tool durability, timed mining, furnace smelting, furnace commands.
- [DONE] C9: sky light spreads into overhangs; block light spreads within/across chunk borders (border-face seeding; negative-border test passes). Day/night clock.
- [DONE] C10 (basic): water/lava flow timing+reach, water+lava -> cobblestone (including vertical fall into opposite fluid). Lava damage simple.
- [DONE] C11: fall damage, drowning, food, respawn, bed spawn point.
- [DONE] C12: mob framework, cow/sheep/chicken, zombie attacks, spawning, mob drops.
- [PARTIAL] C5: item stacks, pickup, unstackable tools. Inventory screen and 36-slot UI not verified.
- [PARTIAL] C13: chat and /give, options state, pause menu (git log). Key bindings not verified.
- [PARTIAL] C14/C15: common block drops, multi-count drops, basic redstone power/torch, pistons (git log).
- [PARTIAL] C16: server path (handshake, login, chunks, dig/place, time). Two-client gate not run.
- [PARTIAL] C17/C18: weather state machine, sound/particle event types, Nether scaling/portal frame check (git log). Not full parity.
- [PARTIAL] Worldgen: shape, caves, surface, populate match jar references on sampled chunks (see PARITY_STATUS).

## Known risks

- [SEEN] Mid-packet TCP desync risk: framing fixes landed in C16 but fuzz-style check is only smoke-level.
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
5. Walking into water/lava: water spreads, lava spreads slower/shorter, water+lava makes cobble.

## Last chunk

- C9/C15 light: redstone torch (76) now emits light level 7 in block-light recalc (was missing) and basic chunk lighting uses consistent emission values. Verified by `lighting::tests::redstone_torch_emits_light` + full `cargo test --workspace` (151 passed, 0 failed, 3 ignored).
- Prior chunks this session: 19d6eba (fluid vertical fall), e9de50c (lava bucket fuel), f241f2c (bookshelf), c419998 (redstone ore), fca4774 (lapis ore), 6469644 (double slab), 5373425 (wheat seed), 6e2a07c (glowstone), 2028495 (stew bowl), a436c20 (bed drop), e04e6d3 (stew heal), 68ca9a4 (cookie). Cross-chunk block-light seeding confirmed present.
