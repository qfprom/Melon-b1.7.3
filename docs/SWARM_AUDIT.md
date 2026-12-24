# Swarm audit

State of `main` at `ee7c9b2`, checked on 2026-12-24 against the b1.7.3 client jar (`javap` and small one-off oracles).
Per-class detail is in `docs/port_ledger.tsv`.

## 1. Ledger summary

678 classes: 675 in the default package and 3 in `net.minecraft.*`.

| Owner | ported | partial | missing | n/a |
|---|---:|---:|---:|---:|
| worldgen | 0 | 28 | 4 | 2 |
| world | 0 | 7 | 9 | 2 |
| blocks | 0 | 24 | 44 | 0 |
| circuits | 0 | 6 | 11 | 0 |
| player | 0 | 10 | 5 | 1 |
| mobs | 0 | 5 | 21 | 1 |
| objects | 0 | 1 | 14 | 0 |
| dimensions | 0 | 1 | 13 | 0 |
| items | 1 | 26 | 66 | 2 |
| saves | 0 | 18 | 9 | 3 |
| network | 8 | 15 | 50 | 4 |
| render | 0 | 6 | 15 | 7 |
| models | 0 | 0 | 50 | 0 |
| gui | 0 | 5 | 48 | 1 |
| app | 0 | 6 | 8 | 12 |
| unowned | 0 | 0 | 40 | 69 |
| **Total** | **9** | **158** | **407** | **104** |

How status was judged:

- **ported**: a harness compares all of the class's own logic with the jar and matches. Only 8 packets (encoding only) and
  the smelting table qualify.
- **partial**: some of the class's own logic exists. A row in a stats table is not enough.
- **missing**: nothing, or only a stats table row.
- **n/a**: applet and launcher code, dead web services, the bundled Argo JSON library (49 classes), pure interfaces, GL plumbing.
- The harness column lists only harnesses whose probe runs Melon code for that class. A name there does not mean it passes
  or proves much; see part 2.
- Targets name the file or folder from the swarm contract, not a file that exists today.
- Roles come from registries, strings, superclasses and references. Names for small helper classes are descriptive guesses.

## 2. Harness audit

Before this change `tools/parity.py` showed 13 PASS and 1 TODO, and exited 0. It now shows 8 PASS and 6 TODO, and exits 1.

| Harness | What it really compares | Verdict |
|---|---|---|
| block_table | hardness, light opacity, light emission for 96 blocks, from the jar, against Melon's tables | Sound but narrow. No resistance, material, slipperiness, drops, bounds or flags. |
| item_table | max stack and max damage for 202 items, from the jar, against Melon's tables | Sound but narrow. No food, armour, tool speed, attack damage or names. |
| smelting | every smelting recipe plus 17 non-recipes | Sound. No fuel times, no cooking ticks. |
| recipes | 1087 fuzzed grids | Proves little. Only 13 grids craft anything, covering 8 distinct outputs of the jar's 151 recipes. The probe cannot express item damage. |
| protocol | encoded bytes of 8 simple packets, 120 cases | Sound but narrow. 57 packet classes exist. No decoding, no login, movement, chunk, entity or window packets. Strings are ASCII only. |
| physics | seven MathHelper functions, with a tolerance of 1e-5 | Misnamed: no physics. Only `sin` and `cos` call Melon code; the other five call Rust's standard library in the probe. The tolerance hides nothing today: all 1468 cases are bit-equal. |
| lighting | opacity and emission tables | Duplicate of block_table. No light propagation. |
| nbt_save | one compound; checks that Rust can re-encode its own output twice | Proves little. It never compares Rust's result with the jar's, and the bytes do differ (probably key order; not checked). A decoder that dropped every field would pass. No byte arrays, lists, gzip, regions, level.dat or chunks. |
| mining | break ticks for 6144 block, tool, ground and water cases | **Wrong oracle.** See below. |
| fluids | tick rate and class name for 5 IDs | **No Melon code runs.** The probe prints hard-coded answers. |
| redstone | class names for 10 block IDs | **No Melon code runs.** Hard-coded answers. |
| mob_ai | superclass and starting health of 14 classes | **No Melon code runs.** Hard-coded answers. No AI. |
| gui_layout | main menu rectangles | **Neither the jar nor Melon runs.** Both sides are the same hand-written formula, and it is wrong. |
| worldgen | blocks, metadata and heightmap of 6 populated chunks | Real comparison, all 6 fail. **Hides the failure** by always exiting 0. |

### Harnesses that give wrong or hidden results

**mining.** The oracle never calls the game's break-speed code. It rebuilds the formula and gets it wrong in two ways, and
`tools.rs` and `game.rs` were tuned to match it. In the jar (`uu.a(gs)`, `ix.b(uu)`):

- A block can be harvested if its material needs no tool (`ln.i()`), or if the held tool says so. The oracle only asks the tool.
- If the block cannot be harvested, damage per tick is `1 / hardness / 100`. Tool speed, water and being airborne do not apply.

Recomputing with those rules changes 4097 of the 6144 expected values. Dirt with a wooden shovel should take 8 ticks; the
oracle, and the game, say 25. Bare hands, swords and hoes are not tested. Replace the formula with a call to `uu.a(gs)`.

**gui_layout.** In the jar (`fu.b()`), Options and Quit are 98 wide at `height / 4 + 48 + 72 + 12`. Both sides of the harness
use `+ 72`. The client does neither: `gpu.rs` sizes its five menu buttons as percentages of the window.

**worldgen.**

- It ends with `sys.exit(0 if bad else 0)`.
- The oracle swallows exceptions from populate.
- The probe tests `Chunk::generate_beta_shape`, which neither client nor server calls. They use `Game::generate_chunk_static`,
  a second copy of the same pipeline.

### A cause found for worldgen

The jar's `yf.b(int, int)` runs shape, then **surface, then caves**. Both Melon pipelines run caves before surface, under a comment
that calls this Beta's order. Swapping the two calls in `generate_beta_shape` (tried and reverted) gave:

| Chunk | Differing blocks before | after |
|---|---:|---:|
| seed 404 (0, 0) | 4032 | 1612 |
| seed 404 (1, 0) | 3880 | 1503 |
| seed 404 (0, 1) | 4254 | 2433 |
| seed 404 (-1, -1) | 3770 | 1769 |
| seed 1337 (0, 0) | 1972 | 1972 |
| seed 1337 (2, 3) | 2807 | 2479 |

Another certain cause remains: Melon populates each chunk alone in an empty world. Beta's populate works on a 2x2 chunk area, so
features from the west and north neighbours are lost, and features that read neighbouring blocks see air. The unit tests named
`*_runs_deterministically` only compare Melon with itself.

### Recipe coverage measured separately

A one-off oracle listed all 151 jar recipes. Melon's `craft()` gave the right result for all 121 that the probe can express. The
other 30 need item damage (mostly dyes and coloured wool) and are unverified: `craft()` treats every input as damage 0.

### Runner changes

`tools/parity.py`:

- TODO or known-stuck in a harness's output counts as a failure. So does TODO in its module docstring, because that is where these
  harnesses admit they do not test what they are named for. To clear it, finish the harness and delete the note.
- Exit code 0 with no output counts as a failure. An unknown harness name is an error; before, it ran nothing and exited 0.
- Harnesses run in parallel (`-j`), with a timeout for each that also kills child Java and Cargo processes.
- Harnesses are found by file name, in subfolders too. No registration is needed.

`tools/oracle_lib.py`: oracles compile once per source change, under a lock, and cache files are written atomically. Without
this, parallel harnesses compiled over each other.

Known limits:

- All oracles compile together, so one that does not compile fails every harness with no cached output.
- The oracle cache key covers the oracle source and its input, not the jar. Delete `.local/oracle-cache` after changing `MELON_BETA_JAR`.

## 3. Beta features that no agent owns

The contract names no owner for these. The last column is a suggestion.

| Feature | Classes | Suggested owner |
|---|---|---|
| Particles: manager and 16 effects | `dn`, `xw` and subclasses | render |
| Sign, mob spawner and moving piston rendering | `je`, `ll`, `po`, `rf`, `ag`, `hy` | models |
| Maps: item, colours, exploration, markers, drawing | `cp`, `wr`, `iu`, `ax`, `si`, `dx`, `iy` | items, with render for `iy` |
| Shared world data files (`data/`, map id counters) | `hc`, `hm` | saves |
| Texture packs: list, zip loading, live switch | `ik`, `i`, `pa`, `vp` | render; the screen `ft` is gui |
| Language files and text lookup | `nh`, `do` | gui |
| F2 screenshots | `hj` | app |

Features the contract implies but does not name. Each owner should confirm that it has them:

| Feature | Likely owner | Why it can fall through |
|---|---|---|
| Sky, stars, sun, moon, clouds, sunrise colours, fog | render | Only "render" is listed. |
| Rain and snow drawing, splashes, rain sound | render, app | world owns the weather state only. |
| Animated textures: water, lava, fire, portal, compass, clock | render | Compass and clock need world state. |
| Biome colours for grass, leaves and water | render | Needs climate data from worldgen. |
| Block-breaking overlay and selection box | render | Needs state from player and app. |
| Lightning: strike choice, bolt entity, drawing, fire, creeper charging, pigmen | world, objects, models, mobs | Four owners. |
| Sleeping: bed use, night skip, wake-up, sleep screen, nightmare spawns | blocks, player, world, gui, mobs | Five owners. |
| Statistics and achievement triggers | items | Calls belong in nearly every other module. |
| World list, rename, delete, old-format conversion | saves | Contract lists only `save.rs` and `region.rs`. |
| Multiplayer client world: entity tracking, block prediction, chunk store | network | Contract lists `net/`, not a client world. |
| Block break timing and reach, per game mode | player | `tools.rs` is listed; the controller classes are not. |
| Autosave, chunk unloading, session lock | world, saves | Neither names it. |

The jar holds no dedicated server, so nothing in the ledger covers server commands, operators, whitelist or entity tracking.
They have no oracle and are not in this count.

## 4. Existing Rust to delete once replacements land

Contract owners already plan to delete `fluids.rs`, `redstone.rs`, `pistons.rs`, `mobs.rs`, `nether.rs`, `gpu.rs`, `mesher.rs` and `assets.rs`.

| File | Reason |
|---|---|
| `crates/core/src/redstone.rs` | Never called. Levers and buttons always count as powered; no wire signal, repeater or delay. |
| `crates/core/src/pistons.rs` | Never called. Loses block metadata; no head, moving block, power or entity push. |
| `crates/core/src/nether.rs` | Never called. Coordinate scaling and a frame check only; no terrain, portal block or travel. |
| `crates/core/src/fluids.rs` | Scans a 17-block cube around the player instead of scheduled ticks. Flow reach is from memory, by its own comment. Fluid never recedes; no source creation or obsidian. |
| `crates/core/src/mobs.rs` | Five mobs that slide towards the player. No pathfinding, no randomness, no mob collision box. Spawns one mob at a fixed offset every 200 ticks. |
| `crates/core/src/weather.rs` | Never called. Two timers; no strength fade, lightning or saving. |
| `crates/core/src/events.rs` | Never called. Two structs and a sound-name lookup that covers 11 block IDs. |
| `crates/core/src/game.rs` | Invented player movement (no step-up, sneaking does nothing), items and spawning. Starter diamond pickaxe and block stacks. Crafting and furnaces work only through chat commands. |
| `crates/core/src/tools.rs` | Tables fitted to the wrong mining oracle. |
| `crates/core/src/physics.rs` | Full cubes only: no slabs, stairs, fences or step-up. Doors never block. |
| `crates/core/src/lighting.rs` | Recomputes whole chunks and does not spread sky light across chunk borders. Keep the two tables; the jar confirms them. |
| `crates/core/src/furnace.rs` | Keep `smelt_result`. The rest guesses fuel by ID and misses most wooden blocks and saplings. |
| `crates/core/src/save.rs` | Writes the player to `player.dat` with invented tag names instead of `level.dat` `Data.Player`. Loads every region at once. |
| `crates/core/src/world.rs` | Keep the chunk layout. Delete `generate_flat`, `generate_simple_terrain`, `generate_beta_shape` and `recalc_basic_lighting`: two toys, a duplicate pipeline and a duplicate light pass. |
| `crates/core/src/populate.rs` | Holds two copies of every generator. The array-based set (`populate_chunk` and helpers) is used only by tests and clips features at chunk edges. |
| `crates/client/src/gpu.rs` | Percent-based menus, fixed font spacing, and only a crosshair for HUD. Items, mobs and sky are not drawn. |
| `crates/client/src/mesher.rs` | Every block is a full cube. 28 block IDs have a texture; the rest show grass. No light, no biome colours. |
| `crates/client/src/assets.rs` | Starts PowerShell for each texture and keeps copies of game assets in the temp folder. |
| `crates/client/src/main.rs` | One 500-line event loop written twice, for singleplayer and multiplayer. Fixed keys; no screens. |
| `crates/server/src/main.rs` | Serves one client at a time and ignores most packets. |
| `crates/core/tests/server_session.rs`, `world_save.rs` | Test the toy terrain and Melon against itself. |
| `fluids_probe.rs`, `redstone_probe.rs`, `mob_ai_probe.rs`, `gui_layout_probe.rs` in `crates/core/examples/` | Hard-coded answers, as described in part 2. Rewrite with their harnesses. |

The `minifb` dependency in `crates/client/Cargo.toml` is unused.

**Data loss risk until saves are replaced:** `Chunk::to_nbt` always writes empty `Entities` and `TileEntities` lists. Opening a real
Beta world with today's code and saving it would erase its chest contents, signs, furnaces and mobs.

Keep: `java_random.rs`, `noise.rs`, `caves.rs` and the density code in `worldgen.rs`. Their tests match numbers taken from the jar
(noise to 1e-10, one density field by hash). Those numbers are pasted into the tests, so the ledger still says partial.
