# Known differences

Every way in which Melon knowingly differs from Beta 1.7.3, and everything that could not be checked.

First read on 2026-12-24 at client-int `56d0d68`, core-int `ffa88d3` and server-int `ae6148e`. What core-int `122dd14` has
fixed was moved to the last section, and so was what `swarm/gaps` `3043296` has fixed. Of the latter, core-int `122dd14` lacks
`f7d849e`, `a63d3f6`, `cc65bcd`, `d79deb6`, `85e26f4` and `aca9121`.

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
- More than 256 values in one entity metadata list end the connection. There are only 32 indexes, and Beta reads until its memory is full (`net/wire.rs`, `META_LIMIT`).
- A block action of a server, or a saved moving block, may name a side of a piston that does not exist. Melon ignores the action and gives the saved block one of the six sides. Beta reads past the end of its tables and crashes (`block/pistons.rs`, `save/live.rs`).
- An entity that a server gives the number of the player himself does not appear. In Beta it stands where it came in until the server removes it, for everything else about that number goes to the player (`net/client.rs`).
- A server that logs the player in again while he plays puts him into the world it names, and the screen closes once he has a place there. Beta shows "Downloading terrain" for good (`net/client.rs`; from the source, not run).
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
- The chunk count on the debug screen: Melon loads the land up to 10 chunks away ahead of need. Beta loads a chunk when it draws or ticks it, so it shows a smaller number until the player has looked around. The scripts of the picture comparison load the same land on both sides.
- Light runs in up to 20 batches per tick at any frame rate. Beta runs one per drawn frame, so after a large change (an explosion, new land) light arrives sooner there at a high frame rate. The picture scripts let light finish in each tick on both sides, so they do not measure this (`game.rs`, `LIGHT_BATCHES_PER_TICK`).
- Tile entities of a chunk are listed in the order of Java 8 and later. Java 5 to 7 hash differently. Eight or more in one hash bucket may also differ (`world/tiles.rs`).

### Drawing and text
- The TNT flash is blended additively. Beta uses the alpha of the frame buffer, which has none, so the picture is the same (`crates/client/src/entity_render/`).
- Half a surrogate pair in a text field becomes U+FFFD. Both draw nothing (`crates/client/src/gui/widgets.rs`).
- "Advanced OpenGL" is kept, saved and rebuilds the chunks as in Beta, but does no occlusion queries, so it should cost only speed (`crates/client/src/render/scene.rs`). In Beta a query hides a chunk section whose box, 6 blocks larger on each side, has no visible pixel. With answers that are up to date the picture stays the same. Beta's answers come late, so sections can appear late there. A box around the camera shows no front side, so Beta can also hide a near section that is not among the 16 nearest; a small simulation puts that at 0.05 to 0.5 % of positions, and nobody has seen it in a game. The F3 count of hidden sections stays 0. **Read** in `n.java`.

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
- Own choice: players are saved every 40 ticks together with the chunks. After a kill, chests and pockets are at most a few seconds apart. The autosave writes only some of the changed chunks each time, so an item can still be lost or doubled. As far as we know the original saves players only with the full save.
- Own choice: a rider who steers further than ten blocks in one packet is kicked, like someone who walks that far. As far as we know the original has no limit.
- Own choice: a player whose packet makes the program fail is kicked with "Internal server error" and the server goes on.
- Kept as we know it: each movement packet runs one tick of that player, up to 100 packets per server tick (`crates/server/src/session.rs`).
- Kept as we know it: other players are not told of a death, so the body does not fall over for them (`crates/server/src/server.rs`).
- Kept as we know it: only the rider is told which vehicle he is in. For others he follows the vehicle by his own position.

### Beta differs from itself
- Fog on large surfaces: Beta asks for the distance from the eye (`GL_NV_fog_distance`) and leaves the rest to the graphics driver. On the one card measured (NVIDIA GeForce RTX 5060 Laptop GPU, driver 621.14), the distance is taken at the corners of a polygon. `render/draw.wgsl` does that on every card.
- Rows of pixels on an edge: when the player looks exactly north, east, south or west, a horizontal edge can run exactly through the middle of a row of pixels. Which face gets the row, and which texel at the border of its tile, depends on the last bit of an interpolation inside the graphics card, and OpenGL counts rows the other way. Most rows agree since the picture is drawn upside down. Three wrong rows, parts of them, remain in `land_noon` (0.07 % of the pixels) and one in `land_sunrise` (0.05 %). Drawing the right way up, with or without a correction for such edges, gave more wrong pixels over all scenes.
- The matrix functions copy the ones of the same driver, bit by bit (`tools/test_gl_transform_parity.py`). Open: about one angle in 3000 (4 of 12000 measured) is off in the last bit, and a turn about a slanted axis (the portal's spin, a cart on a slope) was not measured to the bit.
- Fences and stairs in the hand: up to 0.3 % of the pixels are off by 1 in 255 where a colour falls on exactly half a step.
- Randomness seeded by the clock. The harnesses give both sides the same seed (`world.rs`, `entity/unseeded.rs`).
- Which sound gives up its channel when many start in one burst depends on when the thread of Paul's sound library wakes up. With both sides settled after each sound, all 250 crowds agree (`crates/client/src/audio/engine.rs`, `64d83b3`).
- Beta's drawing can make chunks. A falling block or lit TNT is drawn in its first tick somewhere between 0, 0, 0 and its place, and the search for ground under its shadow loads or generates the chunk there if it is less than 256 blocks away. Which chunk it is depends on the moment of the frame, so two runs of Beta differ too. Ours never loads land to draw. The live harness stops Beta from doing it.
- The number over each mob with F3 on is the count of entities the program had made before it. Beta counts every particle too, so the numbers differ from ours and from one Beta run to the next.
- `options.txt` with a slider value above 33 million, which only a hand edit can put there: Java 8 may print one digit more than needed (`3.3773528E7`), Java 19 and later and ours print the shortest (`3.377353E7`). For 224,911 values from -1 to 1, and all slider positions, Java 8 and Java 25 print the same, and the harness compares ours with Java 25.
- Lava that retreats while a chunk is populated reads such a random, so two Beta runs of one seed can differ (`worldgen.rs`).
- Features across chunk borders depend on the order in which chunks load. Given the same order, both make the same land (`world/provider.rs`).
- The collision box of a piston that another piston moves is whatever was last set on the shared block, by drawing too. We reproduce what game rules set, not what drawing sets (`block/pistons.rs`).
- `Math.sin` and `Math.cos` run as `StrictMath` in the whole-game harness. Another Java machine may give another last bit (`tools/test_game_parity.py`).

## 3. Open

Short because every partial row of the ledger at `315d17c` is fixed or deliberate by now, not because all is proven equal. Section 4
says what nobody has tested.

### World and blocks
- If an Overworld feature loads a neighbouring chunk while it is being placed, the rest of the chunk could differ. Beta's generator goes on with its one random, which the neighbour has moved. Ours keeps a random per chunk (`worldgen.rs`, `populate`). It did not happen in 16 seeds of 17x17 chunks. The Nether is right in this (`74a3892`).
- `finished_chunk` always loads 3x3 chunks, so borders differ from a real session. On client-int only tests and the old server (`net/adapter.rs`) still use it; server-int no longer has the latter (`game.rs`).

## 4. Never tested

- **The live client as a whole.** `game_probe` plays through `input.rs`, players play through `crates/client/src/app.rs` and `play/`. `tools/test_live_parity.py` (`30f502c`, on client-int) now plays whole games on that path, with sounds. Its results were not checked for this list.
- **Pixels.** Scenes, screens and models are compared as recorded draw calls, not as pictures. `tools/visual_parity.py` compares pictures of the real client, drawn off screen, with ours. No commit records a clean run, and nobody has compared the two windows side by side.
- **Audio by ear.** Mixes are compared with Beta's OpenAL as numbers, with made-up noise. Nobody has listened to both games.
- **Joined play against an original server.** There is none here. Beta's client on our server and our client on our server are the only pairs.
- **Block rules with `World.remote` set.** At core-int `ffa88d3` only `objects_probe` sets it on a real world. This is why nobody saw that redstone ran its own rules on a joined client (fixed in `2907293`). `swarm/gaps` adds cases for mobs (`cc65bcd`) and rain (`d79deb6`).
- **Loading order of the live client.** `game_probe` sets `load_radius` to 0.
- **Sounds and drawing in whole games.** `test_game_parity.py` leaves them out. Only the live client harness above compares sounds.
- **A real connect timeout, and a reset in the middle of a session.** The GUI harness compares the screen, not the network.
- **Other systems.** No commit records a run on macOS or Linux, or on a second graphics card.

Allowances in harnesses that compare numbers: block mesh 2e-6 for positions and 1e-6 for textures, scenes 3e-5 and 2e-6
(2e-6 for colours), audio mixes 4e-5.

The hand harness (`tools/test_client_tick_parity.py`) leaves out the damage of the tool on screen. It also treats an equal
stack put into the same slot as the same object, because our stacks are values. Beta tells them apart.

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
| The teleporter ran only part of the block rules | `3cf218d` |
| Doors, dispensers and put out fires drew their sound pitch from the wrong random | `dc22bcc` |
| Rays at a ladder, leaves at the edge of the loaded land | `df9d5b0`, `11327c4` |
| Blocks set by using an item or growing a tree used the setter for ID and metadata | `4e3fa15` |
| Rules that read a chunk which is not loaded did not make it first; the whole-game harness now fails on such a read (`World::missed_reads`) | `1c9e425` |
| A journey through a portal happened after the tick, not in the player's turn | `0e51af3`, `bd4639e` |
| A loaded player's previous yaw lost its full turns | `a428938` |
| A pressure plate was pressed by an item leaving it | `ab7ff65` |
| The Nether could freeze when a feature reached into land not made yet | `74a3892` |
| The view and the sounds of a dead player fell back to 0, 0, 0 after 21 ticks | `1479f93` |
| Skeletons and zombie pigmen were drawn with empty hands | `f7d849e` |
| The figure in the inventory took the light of the world | `a63d3f6` |
| The bare "Monster" class was not drawn; Beta draws it as a person | `a63d3f6` |
| Statuses 6, 7 and 8 of wolves did nothing | `cc65bcd` |
| Rain on a joined client had no climate | `d79deb6` |
| A connection had no 30 second read timeout | `85e26f4` |
| A tick handled 100 waiting packets, Beta 101 | `85e26f4` |
| `stats_<user>.dat` was not read | `aca9121` |
| The item in hand dipped one tick early for an equal item, and not for the same tool with other damage | `d2b0397` |
| The first picture of a world did not load the 3x3 chunks around the nearest section of Beta's grid, which still lies at the origin then (`n.java`, methods `a(fd)` and `a(ls, boolean)`). They stay loaded, so furnaces and water in them go on | `fcbbbb7` |
