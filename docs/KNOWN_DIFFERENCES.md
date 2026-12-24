# Known Differences / Stuck Harnesses

## worldgen (generation matches, integration has gaps)
- Harness: `python tools/test_worldgen_parity.py`. It compares climate, shape, surface and caves stage by stage, then whole loaded areas (block IDs, metadata, height map, sky light, block light, chests, spawners) with the jar's own chunk cache. Zero mismatches as of 2026-12-24.
- What was wrong before: caves were carved before the surface pass, each chunk was populated alone in an empty world, and population did not run Beta's light, falling sand or fluid ticks, which later features depend on.
- Not reproducible: Beta seeds the world random from the clock. Lava that retreats during population reads it, so by the bytecode two Beta runs of one seed can differ there. The harness fixes this random on both sides.
- Depends on load order: features that cross chunk borders. Beta populates in the order the player loads chunks. `gen_level::finished_chunk` always loads a 3x3 around the requested chunk, so borders can differ from a real session until the live world loads chunks through the same rule as `GenLevel::load_chunk`.
- Lost in the single-chunk API: `Chunk::generate_beta_shape` returns blocks, metadata and light only. Dungeon chest contents, spawner mobs and the block ticks scheduled by generation exist in `GenLevel` (`tiles`, `pending_ticks`) but nothing in the live world reads them yet.
- Snow layers on leaves follow the fancy graphics setting (Beta's default). With fast graphics the bytecode keeps snow on leaves; that setting is not in the harness.

## dedicated server (rules without an oracle)
- Harness: `python tools/test_session_parity.py` plays with the jar's own client classes. No server jar is at hand, so what a server decides is checked only through what that client sees. The rules themselves come from knowledge of the original.
- Own choice: someone who comes into range of a player who already sneaks or burns is told so. As far as we know the original sends nothing, and the player looks normal until his state changes.
- Own choice: at most 100 connections may be busy with their login. The original has no limit; both give each connection 30 seconds.
- Kept from the original, as far as we know it: every movement packet runs one tick of that player, up to 100 packets per server tick, so a client that sends faster lives faster.
- Kept from the original, as far as we know it: others are not told when a player dies, so his body does not fall over for them.
