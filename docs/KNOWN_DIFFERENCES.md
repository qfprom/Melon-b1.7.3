# Known differences

Every way in which Melon knowingly differs from Beta 1.7.3, and everything that could not be checked.

Snapshot of 2026-12-24, about 15:25. Read at client-int `56d0d68`, core-int `ffa88d3`, server-int `ae6148e`, circuits
`15dda0e` and blocks `11327c4`. Work goes on in all of them, so check the branch before you act on an open entry.

- One line per entry: what differs, where, why. Paths without a folder are below `crates/core/src/`.
- **Read** means found by comparing source code and never seen in a running game. **Ledger** means the entry comes from
  the partial rows of `docs/port_ledger.tsv` on `swarm/ledger` and was not checked again here.
- Rules that exist in two places are listed in `docs/DUPLICATED_RULES.md`.
- When an entry is fixed, move it to the last section with the commit.

## 1. Deliberate

### Beta loses data or crashes, Melon does not
- Torn region files are padded at their end. Beta means to do this, but writes the padding over the location table and loses chunks (`region.rs`, `RegionFile::open`).
- A rail that is popped while it is being placed leaves its cell as it is. Beta throws a `NullPointerException` in `pc.a` (`block/rails.rs`).
- A furnace that changes state in front of a powered piston whose row cannot move counts as stuck. Beta recurses until `StackOverflowError` (`block/pistons.rs`).
- Names of slabs with damage above 3 and dye with damage above 15 are safe to ask for. Beta crashes. Not obtainable in play (`crates/client/src/gui/data.rs`).
- Saves with a furnace whose fuel is no item, or a map larger than 128, load. Beta crashes, so the save harness leaves them out (`tools/oracle/src/SaveOracle.java`).
- A failure of the game or the graphics card saves the world and gives the reason. Beta shows a crash report window, which we do not have (`crates/client/src/crash.rs`, client-int `298ac91`).

### Online services that are gone
- No login. A server that checks accounts is refused with our own message, where Beta says "Failed to login: ..." (`net/client.rs`; decision D-004).
- No downloaded skins and capes, for the player or for others. The drawing code is there, nothing feeds it (`crates/client/src/figures.rs`).
- No sound download. The client uses the resources folder of an installed Beta (`crates/client/src/main.rs`, `find_resources`).
- F3+S reads the sound folder again, where Beta starts its download (`crates/client/src/app.rs`).

### Timing that Beta ties to the machine
- Chunks in view load nearest first, a few per tick, and are made on other threads. Beta loads them as they are drawn, so its order depends on frame times (`game.rs`, `stream_chunks`).
- At most 4096 chunks stay loaded in single player, or more at a large load radius. Beta keeps every chunk until the player leaves the dimension (`game.rs`, `MOST_CHUNKS`).
- Light runs in 20 batches per tick. Beta runs one per drawn frame (`game.rs`, `LIGHT_BATCHES_PER_TICK`).
- Tile entities of a chunk are listed in the order of Java 8 and later. Java 5 to 7 hash differently. Eight or more in one hash bucket may also differ (`world/tiles.rs`).

### Drawing and text
- The TNT flash is blended additively. Beta uses the alpha of the frame buffer, which has none, so the picture is the same (`crates/client/src/entity_render/`).
- Half a surrogate pair in a text field becomes U+FFFD. Both draw nothing (`crates/client/src/gui/widgets.rs`).

### Our own additions
- Everything behind the cargo feature `extras`, which is off by default, for now the FOV slider. See `docs/EXTRAS.md` on client-int.
- The dedicated server's own choices are in section 2.

## 2. Cannot be verified

### Server rules
Only the client jar exists here. It holds no server classes, so no server-only rule has an oracle. They come from
knowledge of the original. `tools/test_session_parity.py` on server-int checks only what the jar's own client sees.
- All rules in `crates/server/src/`: movement checks, dig timing, reach, spawn protection, entity tracking, chunk sending, commands, lists and login.
- Own choice: someone who comes into range of a player who already sneaks or burns is told so. As far as we know the original sends nothing (`crates/server/src/tracker.rs`).
- Own choice: at most 100 connections may be busy with their login. The original has no limit (`crates/server/src/server.rs`, `MAX_NEWCOMERS`).
- Kept as we know it: each movement packet runs one tick of that player, up to 100 packets per server tick (`crates/server/src/session.rs`).
- Kept as we know it: other players are not told of a death, so the body does not fall over for them (`crates/server/src/server.rs`).

### Beta differs from itself
- Randomness seeded by the clock. The harnesses give both sides the same seed (`world.rs`, `entity/unseeded.rs`).
- Lava that retreats while a chunk is populated reads such a random, so two Beta runs of one seed can differ (`worldgen.rs`).
- Features across chunk borders depend on the order in which chunks load. Given the same order, both make the same land (`world/provider.rs`).
- The collision box of a piston that another piston moves is whatever was last set on the shared block, by drawing too. We reproduce what game rules set, not what drawing sets (`block/pistons.rs`).
- `Math.sin` and `Math.cos` run as `StrictMath` in the whole-game harness. Another Java machine may give another last bit (`tools/test_game_parity.py`).

## 3. Open

### Multiplayer client
- Redstone, rails and pistons run their own rules on a joined client: levers and plates act and click at once, block updates can move pistons. **Read.** Fix is uncommitted on `swarm/circuits` (`block/redstone.rs`, `rails.rs`, `pistons.rs`).
- Statuses 6, 7 and 8 of wolves do nothing: no hearts, smoke or shaking (`entity/living.rs`, `on_status`). **Ledger**, seen in the code. No branch.
- The rain test has no climate on a joined client, so rain counts as falling everywhere (`crates/client/src/play/remote.rs`). **Ledger.** No branch.
- Chunks that the client lacks count as not loaded, so entities at the edge stop (`world/entities.rs`, `crates/client/src/play/remote.rs`). **Ledger.** No branch.
- A connection has no 30 second read timeout, only the limit of 1200 ticks (`net/connection.rs`). **Ledger.** No branch.

### World and blocks
- The teleporter runs only part of the block rules: a chest replaced by an exit portal does not spill and leaves an orphan tile entity, and a cactus beside the frame stays (`game.rs:224`, `crates/server/src/server.rs`, `world/reactions.rs`). **Read.** Assigned by the coordinator, no commit found.
- Blocks changed by ID use the setter for ID and metadata. It skips the height map in the Nether and runs other callbacks on a joined client (`block/pos.rs`, `entity/player.rs`, `item/world_glue.rs`, `explosion.rs`). **Read.** Fix is uncommitted on `swarm/circuits`.
- Doors, dispensers and put out fires drew their sound pitch from the wrong random. Fixed on `swarm/blocks` `dc22bcc`, not merged.
- Rays at a ladder and leaves at the edge of the loaded land. Fixed on `swarm/blocks` `df9d5b0` and `11327c4`, not merged.
- Furnaces, dispensers and note blocks that change their contents do not mark the chunk for saving in every case (`tile_entity/mod.rs`). **Ledger.** No branch.
- Terrain made ahead of time could replace a saved chunk. Fixed on `swarm/saves` `d414d05`, not merged.
- `gen_level::finished_chunk` always loads 3x3 chunks, so borders differ from a real session. Only the old server and tests use it. `swarm/worldgen` `53e8107` removes `gen_level.rs`, not merged.

### Client
- Which sounds play when more start than there are channels: 243 of 250 answers differ at `373d22c`, the last commit that says so (`crates/client/src/audio/engine.rs`). On `swarm/app`.
- Skeletons and zombie pigmen are drawn with empty hands: no mob overrides `held_item` (`entity/mobs/hostile.rs`). **Ledger**, seen in the code. No branch.
- The player figure in the inventory takes the light of the world. Beta draws it at full brightness (`crates/client/src/figures.rs`, `figure`). **Ledger.** No branch.
- Pasting into text fields finds nothing on client-int. `swarm/gui` `7c9dd3d` reads the clipboard; its merge into client-int is under way.
- "Advanced OpenGL" is stored and shown but does nothing: no occlusion queries (`crates/client/src/render/scene.rs`). It should cost only speed. **Ledger.** No branch.
- The save conflict screen exists, but nothing opens it (`crates/client/src/gui/screens/menu.rs`, `Conflict`). No branch.
- `stats_<user>.dat` is not read. Only `stats_<user>_unsent.dat` is (`crates/client/src/play/records.rs`, `save/stats.rs`, `load_synced`). **Ledger.** No branch.
- The view of the dead body after 21 ticks is missing (`crates/client/src/app.rs`). **Ledger.** No branch.

### Fixed on core-int, not yet in client-int
The game that players start is built from client-int, so these are open there until the next merge.
- Kills by arrow count, lines that vanished cost a click (`e2d9ba8`).
- Statistics and wear of shears and saddles (`6537df8`).
- A container that breaks while it is open keeps working. Clicks could panic before (`da77de5`).
- Respawning at any time after death (`d2e593c`), a dead player still counts for ticks (`ffd6f85`) and is saved dead (`88afea9`).
- Randoms start from the clock on each load (`9c474dd`). Before, each load of a save replayed the same events.
- Chunks remember that they had entities (`7822b95`). Before, what left or died there came back on the next load.
- Entities have numbers that are unique in all dimensions (`469f74d`). Falling sand from a save has Beta's size (`97f2d9b`).

## 4. Never tested

- **The live client as a whole.** `game_probe` plays through `input.rs`, players play through `crates/client/src/app.rs` and `play/`. The harness for that path is being built on `swarm/live-harness`.
- **Pixels.** Scenes, screens and models are compared as recorded draw calls, not as pictures. `tools/visual_parity.py` compares pictures of the real client, drawn off screen, with ours. No commit records a clean run, and nobody has compared the two windows side by side.
- **Audio by ear.** Mixes are compared with Beta's OpenAL as numbers, with made-up noise. Nobody has listened to both games.
- **Joined play against an original server.** There is none here. Beta's client on our server and our client on our server are the only pairs.
- **Block rules with `World.remote` set.** At core-int `ffa88d3` only `objects_probe` sets it on a real world. This is why the redstone entry above went unseen.
- **Loading order of the live client.** `game_probe` sets `load_radius` to 0.
- **Sounds and drawing in whole games.** `test_game_parity.py` leaves them out.
- **A real connect timeout, and a reset in the middle of a session.** The GUI harness compares the screen, not the network.
- **Other systems.** No commit records a run on macOS or Linux, or on a second graphics card.
- **`tools/test_session_parity.py`: two different harnesses use this name.** The one on core-int plays sessions with quits; `dc6e599` says seven of eleven failed. Later commits fix causes, but none records a full pass. The one on server-int plays on our server. The merge must rename one of them.

Allowances in harnesses that compare numbers: block mesh 2e-6 for positions and 1e-6 for textures, scenes 3e-5 and 2e-6
(2e-6 for colours), audio mixes 4e-5.

## 5. Fixed, removed from this list

| Entry | Commit |
|---|---|
| Caves were carved before the surface, chunks were populated alone | `d68dafd` |
| Dungeon chests, spawners and scheduled ticks of generation did not reach the live world | `27bda30`; `53e8107` on `swarm/worldgen` tests it |
| Snow on leaves with fast graphics was not in the harness | `53e8107` on `swarm/worldgen` |
| "Your bed was missing" appeared twice | `761efbc` |
| Cake healed on a server before the server said so | `7f530bd` |
| Signs showed their text only after the editor closed | `08d09f5` |
| Closing the game with a container open saved its loose items | `56d0d68` |
| Maps on servers went blank after a change of dimension, got other numbers than in Beta; thrown stacks did not count | `c7c8110` |
| A window that the server replaces was reported as closed | `8aa3062` |
| Middle click on an entity did not pick the block at 0, 0, 0, as it does in Beta | `a425a5e` |
| Statistics were written only on leaving the world | `4defe1b` |
| The hand did not dip after placing or using an item in the whole-game harness | `119c00e` |
