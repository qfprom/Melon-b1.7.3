# Known Differences / Stuck Harnesses

## GUI (`python tools/test_gui_parity.py --sweeps`)
- Servers that check accounts: Beta asks the login service and shows "Failed to login: ..." or "Internal client error: ...". This client has no login, so it says that authentication is not supported.
- Not reachable in the harness: a real connect timeout (the screen is compared, the dialling is not), and a connection reset by the server in the middle of a session.
- Text is stored as Unicode scalars. Half a surrogate pair, left by a paste that is cut at 32 units or by Backspace, becomes U+FFFD, which draws nothing, as in Beta.
- Beta crashes on slabs with damage above 3 and on dye with damage above 15 when it needs their name. Those are left out.
- The inventory figure is compared up to its matrix, angles, lights and GL state. The model itself belongs to the entity harness.
- `du` and `kw`, the GUI particles, are dead code in 1.7.3: nothing creates one, so there is nothing to draw.

## Multiplayer client (`cargo test -p melon-client play::remote`)
- Beta reports the player's movement from the login on, also while he still falls through the world without terrain. This client keeps the connection alive until the server first says where he is, and reports from then on.
- Particles over a chunk that the server has not sent are dark and do not burn. In Beta every chunk of a server counts as loaded for them.
- More than 256 values in one entity metadata list end the connection. There are only 32 indexes, and Beta reads until its memory is full.

## worldgen (generation matches, integration has gaps)
- Harness: `python tools/test_worldgen_parity.py`. It compares climate, shape, surface and caves stage by stage, then whole loaded areas (block IDs, metadata, height map, sky light, block light, chests, spawners) with the jar's own chunk cache. Zero mismatches as of 2026-12-24.
- What was wrong before: caves were carved before the surface pass, each chunk was populated alone in an empty world, and population did not run Beta's light, falling sand or fluid ticks, which later features depend on.
- Not reproducible: Beta seeds the world random from the clock. Lava that retreats during population reads it, so by the bytecode two Beta runs of one seed can differ there. The harness fixes this random on both sides.
- Depends on load order: features that cross chunk borders. Beta populates in the order the player loads chunks. `gen_level::finished_chunk` always loads a 3x3 around the requested chunk, so borders can differ from a real session until the live world loads chunks through the same rule as `GenLevel::load_chunk`.
- Lost in the single-chunk API: `Chunk::generate_beta_shape` returns blocks, metadata and light only. Dungeon chest contents, spawner mobs and the block ticks scheduled by generation exist in `GenLevel` (`tiles`, `pending_ticks`) but nothing in the live world reads them yet.
- Snow layers on leaves follow the fancy graphics setting (Beta's default). With fast graphics the bytecode keeps snow on leaves; that setting is not in the harness.

## circuits (fluids, redstone, pistons, rails, tile entities)
Harnesses: `tools/test_{fluids,redstone,pistons,rails,tile_order,circuit_effects,circuit_mixed}_parity.py`. They report a case where Beta itself throws as a Beta crash and compare it up to that point.

- Beta crashes, Melon carries on: a rail that is popped while it is being placed (its support or a neighbour rail goes in the same update). Beta throws a `NullPointerException` in `pc.a` on the way back; ours returns quietly and leaves the cell as it is.
- Beta crashes, Melon carries on: a furnace goes on or off while a powered piston points at it and the row behind it cannot move. Beta asks for the missing tile entity, which places the furnace again, which wakes the piston, without end (`StackOverflowError`). Ours says the piston is stuck. When the row can move, both push the furnace block away and leave its contents behind in the cell.
- Depends on rendering: the collision box of a piston base or head *while another piston moves it* (block 36). Beta takes the bounds last set on the shared block object. Melon reproduces what game rules set: collision searches leave a full cube, and rays that test a piston leave the shape of that piston. Not reproduced is what drawing sets. In Beta, building a chunk's mesh, drawing the item and drawing the moving block all leave a full cube, and drawing the outline of the block looked at leaves its shape. Which one came last before a tick depends on the frame rate and on when chunk meshes are rebuilt.
- Order of tile entities in a loaded chunk: Beta lists them in the order of a Java `HashMap`. Melon follows Java 8 and later, which is what launchers run Beta on now. Java 5 to 7 spread the hash differently, so there the order could differ. A chunk with eight or more tile entities in one hash bucket may also differ, because Java then turns the bucket into a tree.

## sound and options (`python tools/test_client_mix_parity.py`, `test_client_options_parity.py`)
- Depends on real time: which playing sound gives up its channel when many sounds start in one burst. Paul's sound library queues commands for its own thread. That thread first runs all waiting commands and then starts the sounds, so the answer depends on when it wakes up. With both sides settled after each sound, 250 of 250 crowds choose the same channels; without that, 243 of 250 answers differed.
- `options.txt` with a slider value above 33 million, which only a hand edit can put there: Java 8 may print one digit more than needed (`3.3773528E7`), Java 19 and later and ours print the shortest (`3.377353E7`). For 224,911 values from -1 to 1, and all slider positions, Java 8 and Java 25 print the same, and the harness compares ours with Java 25.

## Pictures (`python tools/visual_parity.py`)
- Fog on large surfaces: Beta asks for fog by distance from the eye (`GL_NV_fog_distance`) and leaves the rest to the graphics driver. On the card this was measured on (NVIDIA GeForce RTX 5060 Laptop GPU, driver 621.14) the distance is taken at the corners of a polygon and interpolated in between, which shows on the sky and on clouds. `render/draw.wgsl` does the same on every card. What other cards and drivers do with Beta has not been measured.
