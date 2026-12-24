# Known differences

Every way in which Melon knowingly differs from Beta 1.7.3, and everything that could not be checked.

First read on 2026-12-24 at 15:25, at client-int `56d0d68`, core-int `ffa88d3` and server-int `ae6148e`. Saves entries and
merge states are from 16:23, at client-int `f5448cd` and core-int `b195ecd`; other open entries were not all read again.
Work goes on in all branches, so check the branch before you act on an open entry.

- One line per entry: what differs, where, why. Paths without a folder are below `crates/core/src/`.
- **Read** means found by comparing source code and never seen in a running game. **Ledger** means the entry comes from
  the partial rows of `docs/port_ledger.tsv` on `swarm/ledger` and was not checked again here.
- Rules that exist in two places are listed in `docs/DUPLICATED_RULES.md`.
- When an entry is fixed, move it to the last section with the commit.

## 1. Deliberate

### Beta loses data or crashes, Melon does not
- Torn region files are padded at their end. Beta means to do this, but writes the padding over the location table and loses chunks (`region.rs`, `RegionFile::open`).
- After a failed chunk write the old sectors stay taken. Beta frees them, so another chunk can overwrite data that the table still names (`region.rs`, `c235e24`).
- A chunk that grows in place gets its table entry before its data, so an interrupted write leaves the old chunk readable (`region.rs`, `c235e24`).
- A chunk that could not be written still counts as changed and is tried again. Beta prints the error and loses the changes (`578b61a`).
- Land of a dimension that cannot be saved on leaving stays in memory and is tried again at each full save. Beta loses its changes (`578b61a`).
- `idcounts.dat` and `map_N.dat` are written to `<name>.tmp` and renamed. Beta writes in place, so a kill can leave half a file (`disk.rs`, `c0ea258`).
- If `idcounts.dat` cannot be read, new maps count on from the highest `map_N.dat`. Beta starts at 0 and overwrites old maps (`c0ea258`).
- Statistics: the current file is copied to `.old`, then the new one is renamed over it. Beta renames twice, with a moment without a current file (`save/stats.rs`, `c0ea258`).
- The second portal search, for a small site, stops at y 0. Beta's (`ur`, method `c`) has no check for the bottom of the world, so in a column open to the void it never ends and the game hangs (`dimension/travel.rs`; from the bytecode, not run).
- A rail that is popped while it is being placed leaves its cell as it is. Beta throws a `NullPointerException` in `pc.a` (`block/rails.rs`).
- A furnace that changes state in front of a powered piston whose row cannot move counts as stuck. Beta recurses until `StackOverflowError` (`block/pistons.rs`).
- Names of slabs with damage above 3 and dye with damage above 15 are safe to ask for. Beta crashes. Not obtainable in play (`crates/client/src/gui/data.rs`).
- Saves with a furnace whose fuel is no item, or a map larger than 128, load. Beta crashes, so the save harness leaves them out (`tools/oracle/src/SaveOracle.java`).
- A failure of the game or the graphics card saves the world and gives the reason. Beta shows a crash report window, which we do not have (`crates/client/src/crash.rs`, client-int `298ac91`).

### Weak points kept as in Beta
Finished save files have the same layout as Beta's. These risks are the same too:
- A chunk that keeps its number of sectors is rewritten in place, so a power failure in the middle damages it. The same goes for a chunk whose new place overlaps its old one (`region.rs`).
- `level.dat` is not forced to the disk, because that would hold up the game by 5 to 25 ms every two seconds, as measured on this PC. If it is damaged, `level.dat_old` is read, as in Beta.

### Online services that are gone
- No login. A server that checks accounts is refused with our own message, where Beta says "Failed to login: ..." (`net/client.rs`; decision D-004).
- No downloaded skins and capes, for the player or for others. The drawing code is there, nothing feeds it (`crates/client/src/figures.rs`).
- No sound download. The client uses the resources folder of an installed Beta (`crates/client/src/main.rs`, `find_resources`).
- F3+S reads the sound folder again, where Beta starts its download (`crates/client/src/app.rs`).

### Timing that Beta ties to the machine
- Chunks in view load nearest first, a few per tick, and are made on other threads. Beta loads them as they are drawn, so its order depends on frame times (`game.rs`, `stream_chunks`).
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
knowledge of the original. `tools/test_server_session_parity.py` on server-int checks only what the jar's own client sees.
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
- Statuses 6, 7 and 8 of wolves do nothing: no hearts, smoke or shaking (`entity/living.rs`, `on_status`). **Ledger**, seen in the code. No branch.
- The rain test has no climate on a joined client, so rain counts as falling everywhere (`crates/client/src/play/remote.rs`). **Ledger.** No branch.
- A connection has no 30 second read timeout, only the limit of 1200 ticks (`net/connection.rs`). **Ledger.** No branch.

### World and blocks
- The teleporter runs only part of the block rules: a chest replaced by an exit portal does not spill and leaves an orphan tile entity, and a cactus beside the frame stays (`game.rs`, `world/reactions.rs`). **Read.** Fixed on `swarm/blocks` `3cf218d`, not merged.
- Doors, dispensers and put out fires drew their sound pitch from the wrong random. Fixed on `swarm/blocks` `dc22bcc`, not merged.
- Rays at a ladder and leaves at the edge of the loaded land. Fixed on `swarm/blocks` `df9d5b0` and `11327c4`, not merged.
- Blocks set by using an item and by growing trees still go through the setter for ID and metadata, where Beta uses the one for the ID (`item/world_glue.rs`, `item/usage.rs`). Fixed on `swarm/blocks` `4e3fa15`, not merged.
- `finished_chunk` always loads 3x3 chunks, so borders differ from a real session. The code marks it as a stub for the old server and client (`game.rs`).
- The session scripts nether, dead-in-nether and nether-edge differ from the portal crossing on (`tools/test_session_parity.py`). Reported by the saves agent, not run here. The agent on `swarm/games-a` has them.

### Client
- Which sounds play when more start than there are channels (`crates/client/src/audio/engine.rs`). `swarm/app` `64d83b3` reports all 250 states equal, not merged.
- Skeletons and zombie pigmen are drawn with empty hands: no mob overrides `held_item` (`entity/mobs/hostile.rs`). **Ledger**, seen in the code. No branch.
- The player figure in the inventory takes the light of the world. Beta draws it at full brightness (`crates/client/src/figures.rs`, `figure`). **Ledger.** No branch.
- "Advanced OpenGL" is stored and shown but does nothing: no occlusion queries (`crates/client/src/render/scene.rs`). It should cost only speed. **Ledger.** No branch.
- `stats_<user>.dat` is not read. Only `stats_<user>_unsent.dat` is (`crates/client/src/play/records.rs`, `save/stats.rs`, `load_synced`). **Ledger.** No branch.
- The view of the dead body after 21 ticks is missing (`crates/client/src/app.rs`). **Ledger.** No branch.

### Fixed on core-int, not yet in client-int
The game that players start is built from client-int, so these are open there until the next merge. Details are in section 5.
- `2907293`, `77b7ec8`, `a0b6b86`, `65d61eb` and `53e8107`.
- The safer saving of `c235e24` and `c0ea258` in section 1.

## 4. Never tested

- **The live client as a whole.** `game_probe` plays through `input.rs`, players play through `crates/client/src/app.rs` and `play/`. `tools/test_live_parity.py` (`30f502c`, on client-int) now plays whole games on that path, with sounds. Its results were not checked for this list.
- **Pixels.** Scenes, screens and models are compared as recorded draw calls, not as pictures. `tools/visual_parity.py` compares pictures of the real client, drawn off screen, with ours. No commit records a clean run, and nobody has compared the two windows side by side.
- **Audio by ear.** Mixes are compared with Beta's OpenAL as numbers, with made-up noise. Nobody has listened to both games.
- **Joined play against an original server.** There is none here. Beta's client on our server and our client on our server are the only pairs.
- **Block rules with `World.remote` set.** At core-int `ffa88d3` only `objects_probe` sets it on a real world. This is why nobody saw that redstone ran its own rules on a joined client (fixed in `2907293`).
- **Loading order of the live client.** `game_probe` sets `load_radius` to 0.
- **Sounds and drawing in whole games.** `test_game_parity.py` leaves them out. Only the live client harness above compares sounds.
- **A real connect timeout, and a reset in the middle of a session.** The GUI harness compares the screen, not the network.
- **Other systems.** No commit records a run on macOS or Linux, or on a second graphics card.
- **`tools/test_session_parity.py`, which plays sessions with quits.** `dc6e599` says seven of eleven failed. Later commits fix causes, but none that was read here records a full pass.

Allowances in harnesses that compare numbers: block mesh 2e-6 for positions and 1e-6 for textures, scenes 3e-5 and 2e-6
(2e-6 for colours), audio mixes 4e-5.

## 5. Fixed, removed from this list

| Entry | Commit |
|---|---|
| Caves were carved before the surface, chunks were populated alone | `d68dafd` |
| Dungeon chests, spawners and scheduled ticks of generation did not reach the live world | `27bda30`; `53e8107` tests it |
| Snow on leaves with fast graphics was not in the harness | `53e8107` |
| "Your bed was missing" appeared twice | `761efbc` |
| Cake healed on a server before the server said so | `7f530bd` |
| Signs showed their text only after the editor closed | `08d09f5` |
| Closing the game with a container open saved its loose items | `56d0d68` |
| Maps on servers went blank after a change of dimension, got other numbers than in Beta; thrown stacks did not count | `c7c8110` |
| A window that the server replaces was reported as closed | `8aa3062` |
| Middle click on an entity did not pick the block at 0, 0, 0, as it does in Beta | `a425a5e` |
| Statistics were written only on leaving the world | `4defe1b` |
| The hand did not dip after placing or using an item in the whole-game harness | `119c00e` |
| At most 4096 chunks stayed loaded; the furthest were dropped with their block ticks and riders | `65d61eb` |
| Furnaces, note blocks, jukeboxes and dispensers did not always mark their chunk for saving | `a0b6b86` |
| Redstone, rails and pistons ran their own rules on a joined client | `2907293` |
| Blocks changed by ID used the setter for ID and metadata, except by items and growing trees, see section 3 | `77b7ec8` |
| Terrain made ahead of time could replace a saved chunk | `d414d05` |
| `gen_level.rs` was a second terrain pipeline | `53e8107` |
| Nothing opened the save conflict screen; failed saves were silent | `578b61a`, client side in merge `6240dc7` |
| Entities near chunks that a server had not sent stood still | `8e71a2d` |
| Pasting into text fields found nothing | `7c9dd3d` |
| Kills by arrow did not count, lines that vanished cost a click | `e2d9ba8` |
| Statistics and wear of shears and saddles | `6537df8` |
| Clicks could panic when a container broke while it was open | `da77de5` |
| Respawning late after death; a dead player did not count for ticks and was not saved dead | `d2e593c`, `ffd6f85`, `88afea9` |
| Each load of a save replayed the same random events | `9c474dd` |
| What left a chunk or died there came back on the next load | `7822b95` |
| Entity numbers were not unique across dimensions | `469f74d` |
| Falling sand from a save had the wrong size | `97f2d9b` |
| Two harnesses were named `tools/test_session_parity.py` | The one for our server is now `tools/test_server_session_parity.py` |
