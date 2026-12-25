# Known Differences / Stuck Harnesses

## GUI (`python tools/test_gui_parity.py --sweeps`)
- Servers that check accounts: Beta asks the login service and shows "Failed to login: ..." or "Internal client error: ...". This client has no login, so it says that authentication is not supported.
- Not reachable in the harness: a real connect timeout (the screen is compared, the dialling is not), and a connection reset by the server in the middle of a session.
- Text is stored as Unicode scalars. Half a surrogate pair, left by a paste that is cut at 32 units or by Backspace, becomes U+FFFD, which draws nothing, as in Beta.
- Beta crashes on slabs with damage above 3 and on dye with damage above 15 when it needs their name. Those are left out.
- The inventory figure is compared up to its matrix, angles, lights and GL state. The model itself belongs to the entity harness.
- `du` and `kw`, the GUI particles, are dead code in 1.7.3: nothing creates one, so there is nothing to draw.

## Multiplayer client (`cargo test -p melon-client play::remote`)
- More than 256 values in one entity metadata list end the connection. There are only 32 indexes, and Beta reads until its memory is full.

## worldgen (matches, with one part that cannot be reproduced)
- `python tools/test_worldgen_parity.py`: climate, shape, surface and caves stage by stage, then whole loaded areas of the live `World` against the jar's own chunk cache, in the overworld and the Sky dimension, with fancy and fast graphics.
- `python tools/test_worldgen_route_parity.py`: the same land while a player walks and flies across it, in the client's own tick.
- `python tools/test_worldgen_saves_parity.py SAVES_COPY`: the land of real saved worlds. Point it at a copy under `.local/`.
- Not reproducible: Beta seeds the world random from the clock. Lava that retreats during population reads it, so two Beta runs of one seed can differ there. The harness fixes this random on both sides.
- Not reproducible: features that cross chunk borders depend on the order in which chunks load. In Beta the renderer also loads chunks, in an order that depends on frame times and on where the player looks. Melon loads what is in view nearest first. Given the same order, both make the same land.
- Snow lies on leaves only while leaves are opaque, that is with fast graphics. The option reaches the leaves only when the first world is shown, so the land around the first spawn of a session is always made as with fast graphics. Melon does the same.
- `game::finished_chunk` (old server and client) always loads a 3x3 around the requested chunk, so its borders can differ from a real session.

## dedicated server (rules without an oracle)
- Harness: `python tools/test_server_session_parity.py` plays with the jar's own client classes. No server jar is at hand, so what a server decides is checked only through what that client sees. The rules themselves come from knowledge of the original.
- Own choice: someone who comes into range of a player who already sneaks or burns is told so. As far as we know the original sends nothing, and the player looks normal until his state changes.
- Own choice: players are saved every 40 ticks together with the chunks. After a kill, chests and pockets are at most a few seconds apart; the autosave writes only some of the changed chunks each time, so an item can still be lost or doubled. As far as we know the original saves them only with the full save.
- Own choice: a rider who steers further than ten blocks in one packet is kicked, like someone who walks that far. As far as we know the original has no limit.
- Own choice: a player whose packet makes the program fail is kicked with "Internal server error" and the server goes on.
- Only the rider is told which vehicle he is in, as far as we know the original. For others he follows the vehicle by his own position.
- Own choice: at most 100 connections may be busy with their login. The original has no limit; both give each connection 30 seconds.
- Kept from the original, as far as we know it: every movement packet runs one tick of that player, up to 100 packets per server tick, so a client that sends faster lives faster.
- Kept from the original, as far as we know it: others are not told when a player dies, so his body does not fall over for them.

## circuits (fluids, redstone, pistons, rails, tile entities)
Harnesses: `tools/test_{fluids,redstone,pistons,rails,tile_order,circuit_effects,circuit_mixed}_parity.py`. They report a case where Beta itself throws as a Beta crash and compare it up to that point.

- Beta crashes, Melon carries on: a rail that is popped while it is being placed (its support or a neighbour rail goes in the same update). Beta throws a `NullPointerException` in `pc.a` on the way back; ours returns quietly and leaves the cell as it is.
- Beta crashes, Melon carries on: a furnace goes on or off while a powered piston points at it and the row behind it cannot move. Beta asks for the missing tile entity, which places the furnace again, which wakes the piston, without end (`StackOverflowError`). Ours says the piston is stuck. When the row can move, both push the furnace block away and leave its contents behind in the cell.
- Depends on rendering: the collision box of a piston base or head *while another piston moves it* (block 36). Beta takes the bounds last set on the shared block object. Melon reproduces what game rules set: collision searches leave a full cube, and rays that test a piston leave the shape of that piston. Not reproduced is what drawing sets. In Beta, building a chunk's mesh, drawing the item and drawing the moving block all leave a full cube, and drawing the outline of the block looked at leaves its shape. Which one came last before a tick depends on the frame rate and on when chunk meshes are rebuilt.
- Order of tile entities in a loaded chunk: Beta lists them in the order of a Java `HashMap`. Melon follows Java 8 and later, which is what launchers run Beta on now. Java 5 to 7 spread the hash differently, so there the order could differ. A chunk with eight or more tile entities in one hash bucket may also differ, because Java then turns the bucket into a tree.

## sound and options (`python tools/test_client_mix_parity.py`, `test_client_options_parity.py`)
- Depends on real time: which playing sound gives up its channel when many sounds start in one burst. Paul's sound library queues commands for its own thread. That thread first runs all waiting commands and then starts the sounds, so the answer depends on when it wakes up. With both sides settled after each sound, 250 of 250 crowds choose the same channels; without that, 243 of 250 answers differed.
- Beta's drawing can make chunks. A falling block or lit TNT is drawn in its first tick somewhere between 0, 0, 0 and its place, and the search for ground under its shadow loads (or generates) the chunk there if it is less than 256 blocks away. Which chunk it is depends on the moment of the frame, so two runs of Beta differ too. Ours never loads land to draw. The live harness stops Beta from doing it.
- The number over each mob with F3 on is the count of entities the program had made before it. Beta counts every particle too, so the numbers differ from ours and from one Beta run to the next.
- `options.txt` with a slider value above 33 million, which only a hand edit can put there: Java 8 may print one digit more than needed (`3.3773528E7`), Java 19 and later and ours print the shortest (`3.377353E7`). For 224,911 values from -1 to 1, and all slider positions, Java 8 and Java 25 print the same, and the harness compares ours with Java 25.

## world and whole games
Harnesses: `tools/test_world_parity.py`, `tools/test_game_parity.py` (whole games in the client's own tick) and `tools/test_session_parity.py` (the same with quits and saved files).

- Matched, once listed as open: Beta makes a missing chunk whenever something reads a block in it, which can populate further neighbours in turn and changes what random ticks at the edge of the land find. Rules that only read go through `World::look` or `World::reach`, which make the chunk first. The whole-game harness fails when a rule reads a chunk that Beta would have made (`World::missed_reads`). A rule that no script brings to the edge of the loaded land may still miss a call.
- Not reproducible: in play, Melon makes the land around the player on other threads and adds it nearest first. Beta makes it when the renderer or a rule first reads it. The harness turns the workers off and gives both the same order.
- Deliberate: files stay readable when a write fails or stops halfway. Map, statistics and region files are written so that the old data survives. When `idcounts.dat` is damaged or missing, new maps count on from the highest map file; Beta starts at 0 again and overwrites old maps.

## Pictures (`python tools/visual_parity.py`)
- Speed of light: Beta works off waiting light changes while it draws, one batch a frame, so after a large change (an explosion, new land) light arrives sooner at a high frame rate. Melon does up to 20 batches a tick whatever the frame rate. The picture scripts let light finish in each tick on both sides, so they do not measure this.
- Fog on large surfaces: Beta asks for fog by distance from the eye (`GL_NV_fog_distance`) and leaves the rest to the graphics driver. On the card this was measured on (NVIDIA GeForce RTX 5060 Laptop GPU, driver 621.14) the distance is taken at the corners of a polygon and interpolated in between, which shows on the sky and on clouds. `render/draw.wgsl` does the same on every card. What other cards and drivers do with Beta has not been measured.
- Rows of pixels on an edge: when the player looks exactly north, east, south or west, a horizontal edge can run exactly through the middle of a row of pixels. Which face gets the row, and which texel at the border of its tile, depends on the last bit of an interpolation inside the graphics card, and OpenGL counts rows the other way. Most rows agree since the picture is drawn upside down. Three wrong rows, parts of them, remain in `land_noon` (0.07 % of the pixels) and one in `land_sunrise` (0.05 %). Drawing the right way up, with or without a correction for such edges, gave more wrong pixels over all scenes. The order of the corners within a quad makes no difference.
- The matrix functions copy the ones of the same driver, bit by bit (`tools/test_gl_transform_parity.py`). Open: about one angle in 3000 (4 of 12000 measured) is off in the last bit, and a turn about a slanted axis (the portal's spin, a cart on a slope) was not measured to the bit.
- Fences and stairs in the hand: up to 0.3 % of the pixels are off by 1 in 255 where a colour falls on exactly half a step.
- The chunk count on the debug screen: Melon loads the land up to 10 chunks away ahead of need. Beta loads a chunk when it draws or ticks it, so it shows a smaller number until the player has looked around. The scripts of the picture comparison load the same land on both sides.
