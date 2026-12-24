# Known Differences / Stuck Harnesses

## worldgen (matches, with one part that cannot be reproduced)
- `python tools/test_worldgen_parity.py`: climate, shape, surface and caves stage by stage, then whole loaded areas of the live `World` against the jar's own chunk cache, in the overworld and the Sky dimension, with fancy and fast graphics.
- `python tools/test_worldgen_route_parity.py`: the same land while a player walks and flies across it, in the client's own tick.
- `python tools/test_worldgen_saves_parity.py SAVES_COPY`: the land of real saved worlds. Point it at a copy under `.local/`.
- Not reproducible: Beta seeds the world random from the clock. Lava that retreats during population reads it, so two Beta runs of one seed can differ there. The harness fixes this random on both sides.
- Not reproducible: features that cross chunk borders depend on the order in which chunks load. In Beta the renderer also loads chunks, in an order that depends on frame times and on where the player looks. Melon loads what is in view nearest first. Given the same order, both make the same land.
- Snow lies on leaves only while leaves are opaque, that is with fast graphics. The option reaches the leaves only when the first world is shown, so the land around the first spawn of a session is always made as with fast graphics. Melon does the same.
- `game::finished_chunk` (old server and client) always loads a 3x3 around the requested chunk, so its borders can differ from a real session.

