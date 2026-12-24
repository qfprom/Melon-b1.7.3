# Known Differences / Stuck Harnesses

## worldgen (generation matches, integration has gaps)
- Harness: `python tools/test_worldgen_parity.py`. It compares climate, shape, surface and caves stage by stage, then whole loaded areas (block IDs, metadata, height map, sky light, block light, chests, spawners) with the jar's own chunk cache. Zero mismatches as of 2026-12-24.
- What was wrong before: caves were carved before the surface pass, each chunk was populated alone in an empty world, and population did not run Beta's light, falling sand or fluid ticks, which later features depend on.
- Not reproducible: Beta seeds the world random from the clock. Lava that retreats during population reads it, so by the bytecode two Beta runs of one seed can differ there. The harness fixes this random on both sides.
- Depends on load order: features that cross chunk borders. Beta populates in the order the player loads chunks. `gen_level::finished_chunk` always loads a 3x3 around the requested chunk, so borders can differ from a real session until the live world loads chunks through the same rule as `GenLevel::load_chunk`.
- Lost in the single-chunk API: `Chunk::generate_beta_shape` returns blocks, metadata and light only. Dungeon chest contents, spawner mobs and the block ticks scheduled by generation exist in `GenLevel` (`tiles`, `pending_ticks`) but nothing in the live world reads them yet.
- Snow layers on leaves follow the fancy graphics setting (Beta's default). With fast graphics the bytecode keeps snow on leaves; that setting is not in the harness.
