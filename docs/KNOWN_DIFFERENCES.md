# Known Differences / Stuck Harnesses

## worldgen (matches, with one part that cannot be reproduced)
- `python tools/test_worldgen_parity.py`: climate, shape, surface and caves stage by stage, then whole loaded areas of the live `World` against the jar's own chunk cache, in the overworld and the Sky dimension, with fancy and fast graphics.
- `python tools/test_worldgen_route_parity.py`: the same land while a player walks and flies across it, in the client's own tick.
- `python tools/test_worldgen_saves_parity.py SAVES_COPY`: the land of real saved worlds. Point it at a copy under `.local/`.
- Not reproducible: Beta seeds the world random from the clock. Lava that retreats during population reads it, so two Beta runs of one seed can differ there. The harness fixes this random on both sides.
- Not reproducible: features that cross chunk borders depend on the order in which chunks load. In Beta the renderer also loads chunks, in an order that depends on frame times and on where the player looks. Melon loads what is in view nearest first. Given the same order, both make the same land.
- Snow lies on leaves only while leaves are opaque, that is with fast graphics. The option reaches the leaves only when the first world is shown, so the land around the first spawn of a session is always made as with fast graphics. Melon does the same.
- `game::finished_chunk` (old server and client) always loads a 3x3 around the requested chunk, so its borders can differ from a real session.

## circuits (fluids, redstone, pistons, rails, tile entities)
Harnesses: `tools/test_{fluids,redstone,pistons,rails,tile_order,circuit_effects,circuit_mixed}_parity.py`. They report a case where Beta itself throws as a Beta crash and compare it up to that point.

- Beta crashes, Melon carries on: a rail that is popped while it is being placed (its support or a neighbour rail goes in the same update). Beta throws a `NullPointerException` in `pc.a` on the way back; ours returns quietly and leaves the cell as it is.
- Beta crashes, Melon carries on: a furnace goes on or off while a powered piston points at it and the row behind it cannot move. Beta asks for the missing tile entity, which places the furnace again, which wakes the piston, without end (`StackOverflowError`). Ours says the piston is stuck. When the row can move, both push the furnace block away and leave its contents behind in the cell.
- Depends on rendering: the collision box of a piston base or head *while another piston moves it* (block 36). Beta takes the bounds last set on the shared block object. Melon reproduces what game rules set: collision searches leave a full cube, and rays that test a piston leave the shape of that piston. Not reproduced is what drawing sets. In Beta, building a chunk's mesh, drawing the item and drawing the moving block all leave a full cube, and drawing the outline of the block looked at leaves its shape. Which one came last before a tick depends on the frame rate and on when chunk meshes are rebuilt.
- Order of tile entities in a loaded chunk: Beta lists them in the order of a Java `HashMap`. Melon follows Java 8 and later, which is what launchers run Beta on now. Java 5 to 7 spread the hash differently, so there the order could differ. A chunk with eight or more tile entities in one hash bucket may also differ, because Java then turns the bucket into a tree.

## world and whole games
Harnesses: `tools/test_world_parity.py`, `tools/test_game_parity.py` (whole games in the client's own tick) and `tools/test_session_parity.py` (the same with quits and saved files).

- Matched, once listed as open: Beta makes a missing chunk whenever something reads a block in it, which can populate further neighbours in turn and changes what random ticks at the edge of the land find. Rules that only read go through `World::look` or `World::reach`, which make the chunk first. The whole-game harness fails when a rule reads a chunk that Beta would have made (`World::missed_reads`). A rule that no script brings to the edge of the loaded land may still miss a call.
- Not reproducible: in play, Melon makes the land around the player on other threads and adds it nearest first. Beta makes it when the renderer or a rule first reads it. The harness turns the workers off and gives both the same order.
- Deliberate: files stay readable when a write fails or stops halfway. Map, statistics and region files are written so that the old data survives. When `idcounts.dat` is damaged or missing, new maps count on from the highest map file; Beta starts at 0 again and overwrites old maps.
