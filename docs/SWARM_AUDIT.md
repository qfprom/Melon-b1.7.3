# Swarm audit

Second audit, 2026-12-24. The branches kept moving, so each part names the commit it was checked on:

| Part | Checked on |
|---|---|
| Reading every class | `swarm/client-int` `521e561` |
| Ledger status and ranked gaps, checked again in the code | `swarm/client-int` `6240dc7`, which holds core-int |
| Harness runs, dead code | `swarm/client-int` `8808128` and `swarm/core-int` `a4a228c`, each alone |

Per-class detail: `docs/port_ledger.tsv`. Rules that exist twice: `docs/DUPLICATED_RULES.md`; accepted differences:
`docs/KNOWN_DIFFERENCES.md` (both written on `swarm/docs`).

Four readers went through every class and its overridden methods (2002 in the jar), decompiled class against Rust, and followed
the calls from `crates/client/src/main.rs`. Classes without a gap were not read a second time. "Reproduced" marks gaps that a
small program or a harness confirmed. The others rest on reading alone.

## 1. Ledger

| Owner | ported | partial | missing | n/a |
|---|---:|---:|---:|---:|
| app | 15 | 3 | 0 | 8 |
| blocks | 68 | 0 | 0 | 0 |
| circuits | 17 | 0 | 0 | 0 |
| dimensions | 12 | 0 | 0 | 2 |
| gui | 48 | 1 | 0 | 5 |
| items | 87 | 4 | 0 | 4 |
| mobs | 24 | 3 | 0 | 0 |
| models | 49 | 1 | 0 | 0 |
| network | 64 | 7 | 0 | 6 |
| objects | 15 | 0 | 0 | 0 |
| player | 14 | 0 | 0 | 2 |
| render | 24 | 1 | 1 | 2 |
| saves | 30 | 0 | 0 | 0 |
| unowned | 41 | 2 | 8 | 58 |
| world | 11 | 1 | 0 | 6 |
| worldgen | 32 | 0 | 0 | 2 |
| **Total** | **551** | **23** | **9** | **95** |

- **ported**: all behaviour was found, the running game reaches it, and a harness runs it or the note says why none does.
- **partial**: something in the note is missing or never reached. **missing**: nothing usable.
- **n/a**: unused in the jar, applet code, Java plumbing, the bundled Argo JSON library, the unreachable Sky dimension.
- The harness column is assigned by module. It says that the harness runs this code, not that it covers every branch.
- Packets count as ported when the client handles them. Notes say where our own server does not.
- Reading misses things. Treat "ported" as "no gap found", and trust the harness more.

## 2. Open gaps, ranked by what a player notices

### Single player

1. **Skeletons hold no bow and zombie pigmen no sword.** Reproduced. `held_item` has no override in `entity/mobs/hostile.rs`.
2. **The camera jumps to 0, 0, 0 one second after death.** Cause reproduced: `Game::player()` is `None` after 21 ticks, and
   `play/local.rs` `player()` falls back to the default view. `play/remote.rs` already uses `entity_or_departed`.
3. **Furnace, dispenser and note block changes can be lost on quitting.** They do not mark their chunk. Hidden when the
   chunk holds an entity or changed in another way, so mostly for blocks away from the player.
4. **The player figure in the inventory is dark at night.** Beta draws it at full brightness. `figures.rs` `figure`.
5. **Crowds of sounds pick other sources than Beta.** Reproduced by `client_mix`: 7 of 250 cases equal. The mixing itself matches.
6. "Advanced OpenGL" does nothing: no occlusion culling, and F3 shows `O: 0`.
7. No downloads: sounds need an existing resources folder. Skins and capes never load, but those servers are gone.
8. A crash shows a plain message box, not Beta's error panel. The world is saved first (since `298ac91`).

### Playing on a server (client side)

1. Wolves show no hearts or smoke when tamed and do not shake: statuses 6, 7 and 8 have no handler.
2. Entities within two chunks of the edge of loaded land stand still, and the player waits for his surroundings.
   `World::area_loaded` has no exception for remote worlds. How visible this is was not measured.
3. Servers in online mode are refused.
4. Rain wets entities in deserts and snow, because a remote world has no climate.
5. No 30 second read timeout, only the 60 second limit.

### Our server

At `8808128` the server does not run the game. `net/adapter.rs` and `server.rs` hold their own small rules (about 45 functions
with a real twin), so a player there gets a building and fighting sandbox. Missing:

- block ticks, growth, fire, fluids, falling sand, support checks, redstone, pistons, rails, TNT
- all mobs, boats, minecarts, paintings, arrows; lightning; statistics
- dungeon loot and spawner mobs; a real Nether (it is one flat hollow layer); portals cannot be lit
- buckets, flint and steel, bone meal, bow, fishing rod, records, maps and most other items

Drops are also wrong: lapis ore gives ink, leaves no saplings, gravel no flint, wheat nothing. `swarm/server-int` moves the server to
the real `World`, which should close this list. That branch was not audited.

### Found by this audit or beside it, fixed at `6240dc7`

- A player who quit on the death screen could come back alive with his items while they also lay on the ground (reproduced on
  the older code: deaths at ticks 120 to 135 gave both, 100 to 115 did not). Fixed in `88afea9`.
- Save conflict screen, paste, signs while typing, one message about a missing bed, statistics for shears and saddles
- Kills by arrow, broken shears on sheep, respawn within a second of death, clock seeds, chunks that had entities
- Nether, respawn and saving screens, records after a portal, Mojang logo, F3 memory and mob numbers, egg distance, font under
  texture packs, statistics written during play, saving in the pause menu, middle click on entities

## 3. Integration

- `client-int` `6240dc7` and `core-int` `051ddb9` conflict in `core/src/world.rs`.
- Not merged there at this cut: `swarm/worldgen` (removes `gen_level.rs`), `swarm/server-int`, `swarm/live-harness`, `swarm/fuzz`.

## 4. Harnesses

`tools/parity.py` still counts TODO as failure.

Results of `tools/parity.py`, one tip at a time. The committed core and client tips have different harness sets.

- **client-int `8808128`, client and network harnesses: 13 of 15 PASS.** PASS: block_render, client, client_input,
  client_options, client_sound, client_tick, client_timer, entity_models, gui, protocol, region, scene, window.
  - FAIL `client_mix`: 400 of 400 mixes match, but 243 of 250 crowds of sounds play other sources (gap 5).
  - FAIL `session` (network): 1 of 80 checks, knockback 0.13 blocks where the check wants 0.2. **The harness is
    unstable:** four runs gave 0, 1, 0 and 2 failures, each time other checks. It depends on real time.
- **core-int `a4a228c`, all harnesses: 26 of 30 PASS.** All 17 whole games in `game` match. Protocol and entity_models ran on both tips.
  - FAIL `session` (saves): `dead`, `dead-at-night` and `dead-in-nether` differ in the saved player. The last one stores
    health 20 where Beta stores 0. The fix came later (`88afea9`); this harness was not run again.
  - FAIL `circuit_mixed`: 2 of 140 cases, a wooden pressure plate that clicks only in Melon, and one particle height.
  - FAIL `tile_order`: 1 of 346 cases, particles and the random state of a mob spawner.
  - TODO `gui_layout`: obsolete, and gone at `6240dc7`.

### Where a harness runs something other than the live path

| Harness | Stand-in | What it hides |
|---|---|---|
| entity_models | the harness builds each `Living` by hand, including `held=261` for skeletons | `client/src/figures.rs`, which fills it in the game, is never run. Gaps 1 and 4 pass this harness. |
| game, session (saves) | `core/src/input.rs` clicks and digs, as `Game.steered` is false | the client sets `steered` and uses `app.rs`, `digging.rs`, `play/hands.rs`. They have no test together with the world. |
| client_tick | scripted session, watching renderer | the calls are right; what `play/local.rs` does with them is not checked. Its docstring still says stub menus; the real `Menus` run. |
| gui | a hand-built `View` | `menus.rs`, which fills the view. Paste passed here while it did nothing in the game. |
| scene | a scripted world and viewer | `painter.rs` and `play/source.rs`. |
| item_use | mock world; placement answers come from the jar | `item/world_glue.rs`. Until `6537df8` the game did not call `hit_block` and `hit_entity`, the rules tested here. |
| furnace, containers, map | the parts alone | marking the chunk (gap 3). |
| dimension | `blow_up_bed`, `compass_target`, `clock_target`, `due_after_load` are called by the harness only | the live twins are not compared here. Light is excluded, so mushrooms always see 0. |
| worldgen | `gen_level.rs` | the live world loads through `world/provider.rs`. `game` compares that in part; `swarm/worldgen` changes the harness to the live world. |
| client, region, window, session (network) | real client code, but a world of our server or random packets | nothing shows the server follows Beta's rules. No oracle exists for that. |

Documented exclusions that look harmless: UV and position limits in block_render and scene, shadow colour and TNT blend in
entity_models, menu keep-alives in client, F3+S in client_tick, input that crashes Beta.

**Biggest hole:** `figures.rs`, `painter.rs`, `menus.rs`, `play/local.rs`, `play/remote.rs`, `play/hands.rs` and `play/records.rs`
have no harness and no unit tests. Several of the gaps above sit there. `swarm/live-harness` drives the real client tick,
screens and session. It should also compare the player view and what `figures.rs` hands to the renderer, or gaps 1, 2 and 4 stay
invisible.

### Redundant

- `gui_layout` (`test_gui_layout_parity.py`, `GuiLayoutOracle.java`, `gui_layout_probe.rs`): replaced by `gui`, and wrong. Gone at
  `6240dc7`, still in core-int.
- `window` and `containers` test two implementations of the same rules. One goes when `net/window.rs` does.
- `core/tests/worldgen_ref.rs` and `noise_ref.rs`: covered by `worldgen`. Keep only as quick checks without Java.

## 5. Dead code, stubs and leftovers

**`SWARM-STUB` marks:** 28 at `6240dc7`. At `8808128` 13 of 29 were in `net/adapter.rs` and 3 in the
server, the rest in `game`, `world`, `world/chunk`, `worldgen`, `gen_level`, `save/live`, `items`, `physics`, `events`, `big_tree`.

**Whole files or parts to delete:**

- `core/src/items.rs` (old `ItemEntity`, re-exports) and `core/src/blocks.rs` (old names; `tools.rs` and `net/adapter.rs` still use it)
- `core/src/lib.rs`: `ServerConfig`, `TickClock`, `StopFlag`, `ChunkPos`, `VersionInfo`. Nothing outside the file uses them.
- `core/src/world/chunk.rs`: `generate_beta_shape`, `generate_flat`, `generate_simple_terrain`, `apply_raw_payload`, `inflate_zlib`,
  `to_map_chunk_packet`, `recalc_basic_lighting` and four old getters
- `core/src/physics.rs`: `player_aabb`, `move_aabb`, `average_edge`
- old client in core-int (`assets.rs`, `gpu.rs`, `mesher.rs`): already gone in client-int
- `gen_level.rs`, once `swarm/worldgen` is in

**Functions nobody calls** (from a search by name in client-int; harness-only ones not listed):
in `binio.rs` `write_bool`, `read_bool`, `read_java_utf_max` and the three `b17_string` functions; `container/mod.rs` `slot_pos`, `changed_slots`, `changed_progress`, `next_transaction`;
`dimension` `view_fog`, `fog_starts_at_camera`; `block` `set_furnace_lit`, `empty_part`, `drop_count`, `ripen_wheat`;
`world` `evaporate`, `play_aux_except`, `is_free_of_entities`, `is_open`; `item` `max_uses`, `is_tool`; `furnace` `set_progress`;
`input` `open_slots`; `objects` `shaken`; `nbt` `as_compound_mut`; `save/stats` `load_synced`; client `mouse_move`, `in_memory`,
`texture_generation`, `texture_size`, `is_default`. A name used twice escapes the search.

**Duplicates, by name** (details in `DUPLICATED_RULES.md`): `net/adapter.rs` and `server.rs` against the game; `net/window.rs` against
`container/`; `core/src/input.rs` against the client's shell; three
`is_opaque_cube`; two `step_sound`; light tables in `gen_level.rs` and `render/block_info.rs`; sky and brightness in
`render/environment.rs` against `dimension/`.

No toy files are left in the paths the single player game uses.
