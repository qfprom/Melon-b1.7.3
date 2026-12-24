# Duplicated rules

Game rules that exist twice, or that a harness reaches by another way than the running game does. A green harness on one
copy says nothing about the other.

Snapshot of 2026-12-24, about 15:25: client-int `56d0d68`, core-int `ffa88d3`, server-int `ae6148e`. Most differences were
found by reading both copies. The block tables were compared by a script, for all 97 IDs. "None found" means read, not
tested. The resolutions are proposals, except where a branch or commit is named.

Paths without a folder are below `crates/core/src/`. `client/` is `crates/client/src/`, `server/` is `crates/server/src/`.
Open differences that a player can notice are in `docs/KNOWN_DIFFERENCES.md`.

## The player's actions

| Rule | Live copy | Tested or other copy | Difference | Planned resolution |
|---|---|---|---|---|
| Clicks, digging, their timing | `client/app.rs`, `client/digging.rs`, `client/play/hands.rs` | `input.rs`, `entity/player.rs` `left_click`, `dig`, `stop_digging` (game_probe, player_probe) | Our live digging state starts anew on respawn. Beta keeps it. tick_probe runs the live `App`, but on a stand-in session. | Harness over the live path, on `swarm/live-harness`. Then delete one copy, or make `App` call the core's. |
| Middle click | `client/play/mod.rs` `picked_item` | `input.rs` `PickBlock` | None found. `pick_block` in tick_probe is empty, so the live copy is untested. | Move the table to core and use it in both. Let tick_probe print the call. |
| Right click | `App::click`, then `use_block` and `use_item` | `entity/using.rs` `right_click` | None found | As for clicks |
| Digging and guesses on a server | `client/digging.rs`, `client/play/remote.rs` `Land` on a real `World` | `net/client.rs` `start_digging`, `keep_digging`, `stop_digging` with a plain `ClientWorld` (client_probe) | The probe runs no block callbacks, so it cannot see what blocks do on a joined client. | Run client_probe on `Land`. Delete the three functions, which nothing live calls. |
| Item use in the world | `item/world_glue.rs` `WorldHands` | Mock `ItemWorld` in items_probe | The live copy uses the setter for ID and metadata where Beta uses the one for the ID. | Fix the setter calls: started on `swarm/circuits`, uncommitted, where `world_glue.rs` is not among the changed files yet. The hands harness of `09ab00d` covers the live path. |
| Hitting with items, wear | `item/usage.rs` `hit_block`, `hit_entity` | client-int still has `wear_held_item` in `entity/player.rs` | Shears and saddles counted wrongly | Done in `6537df8` on core-int. Merge into client-int. |
| Typing on a sign | `client/gui/screens/game.rs`, `type_sign` | `input.rs` `SignLine` | None since `08d09f5` | As for clicks |

## Blocks and the world

| Rule | Live copy | Tested or other copy | Difference | Planned resolution |
|---|---|---|---|---|
| Block reactions | `block/fluids.rs`, `ground.rs`, `plants.rs`, `fire.rs` | `dimension/space.rs` (dimension_probe), live for Nether populating and the teleporter | `space.rs` covers part of the blocks and calls no other callbacks. It shares one array of flow directions for both liquids; `fluids.rs` has one for each. | Implement `EditSpace` for `World` with its own setters, for the teleporter first. Then use it for populating and delete the reactions in `space.rs`. |
| Portal: lighting, staying | `block/fire.rs` | `dimension/portal.rs` (dimension_probe) | None, compared line by line | Point dimension_probe at `block/fire.rs`. Delete the copy. |
| Bed explosion | `entity/player.rs` `use_bed` with `block/glue.rs` `explode` | `dimension/travel.rs` `blow_up_bed` (probe only) | The live copy reads the metadata of the head again, as Beta does. Same result for whole beds. | Delete `blow_up_bed`. player_probe covers beds. |
| Block callbacks | Dispatch in `block/mod.rs` | world_probe replaces them through `block_hook` | None found. game_probe runs the live way. | Keep. The hook is there to record the order of calls. |
| Overworld decoration | `world/provider.rs`, `game.rs` `Overworld` | `gen_level.rs` (worldgen_probe), with its own fluids, opacity and emission | None found; the tables are equal. | Done in `53e8107` on `swarm/worldgen`, which removes `gen_level.rs`. Merge. |
| Ticks due after a Nether chunk loads | `world/provider.rs` `populate_around` | `dimension/nether.rs` `due_after_load` (probe only) | None found | Delete with its probe mode once the world harness covers the order. |
| Chunk loading order | `game.rs` `stream_chunks` | game_probe sets `load_radius` to 0 | The live order is never compared. | `test_worldgen_route_parity.py` on `swarm/worldgen` |
| Power queries | `block/mod.rs` `power_from`, `is_powered` (doors, TNT, dispensers, note blocks) and the same names in `block/redstone.rs` (the rest) | circuits and blocks harnesses, one each | None found | Keep one. `redstone.rs` can call `block/mod.rs`, except for its search without wires. |
| Drops | `block/drops.rs` `drop_items` | `drops`, a list for callers without a world | The list lacks the rule for the head of a bed. No caller found. | Delete `drops`. |
| Bone meal on wheat | `WorldHands::ripen_crops` | `block/plants.rs` `ripen_wheat` | None. No caller found for the second. | Delete `ripen_wheat`. |
| Opaque full blocks | `block/mod.rs` `is_opaque_cube` | `populate.rs`, `dimension/blocks.rs` | None for all IDs | Read `block::info` in both. |
| Other block tables | `block/registry.rs` | `world/tables.rs`, `lighting.rs`, `explosion.rs`, `block/fluids.rs`, `dimension/blocks.rs`, `tools.rs` | None for all IDs | Build the fast tables from the registry, or keep them and add a unit test that compares them. |
| Step sounds | `entity/env.rs` `step_sound` | `item/world_glue.rs` `step_sound` | None: same body | Delete the second. |
| Solid blocks, moving a box | `entity/mod.rs` with `block/shape.rs` | `physics.rs` `is_solid`, `move_aabb`, `player_aabb` | 12 IDs differ: 27, 28, 31, 32, 93, 94 are solid there; 63, 64, 68, 70, 71, 72 are not. Only its own tests use it. | Delete, with the tests. |

## Drawing, sound and text

| Rule | Live copy | Tested or other copy | Difference | Planned resolution |
|---|---|---|---|---|
| Block facts for the renderer | `client/render/block_info.rs` (block_render_probe, scene_probe) | `block/registry.rs`, `block/texture.rs`, table in `client/gui/tables.rs` | Side of slabs with metadata over 3: tile 5 against 6. Not obtainable. `solid_cube` means something else on purpose. | Read opacity, light and flammability from the registry. |
| Block sounds | `client/audio/blocks.rs` | `block/registry.rs` | None for all IDs | Read the registry. |
| Sky, fog, stars, brightness | `client/render/environment.rs`, `snapshot.rs` (scene_probe) | `dimension/colors.rs`, `dimension/mod.rs` (dimension_probe) | Same formulas | Keep the live copy. Delete `colors.rs` except what core rules use. |
| Compass and clock | `client/render/animated.rs` (scene_probe) | `dimension/needle.rs` (dimension_probe) | The live copy uses `atan2` of the standard library, the other our own. At most the last bit. | Delete `needle.rs`. |
| Numbers on the statistics screen | `client/gui/screens/stats.rs` | `stats.rs` `Format::show` (stats_probe) | Divisions in another order. At most the last digit. | Let the screen call `Format::show`. |

## Server and network

| Rule | Live copy | Tested or other copy | Difference | Planned resolution |
|---|---|---|---|---|
| World, blocks, items, entities, saves of the server | On client-int: `net/adapter.rs`, 1555 lines, and the old `server/` | The core's modules | Many. The copy has its own digging, drops, armour, food, portals and world tick. The ledger agent counts about 45 functions. | Done in `5748ccf` on server-int, where `net/adapter.rs` has 64 lines. Merge. |
| Window clicks | On client-int: `net/window.rs` with its own slot rules | `container/mod.rs` | Not compared slot by slot. Both have a harness. | Done on server-int, whose `net/window.rs` runs `Container`. Merge. |
| Time that digging takes, on the server | `server/session.rs` | `entity/player.rs` `dig` on the client's side | By design: the server allows 0.7 of the time, as we know the original does. | Keep. Both use `dig_strength`. |
