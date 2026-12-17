# Known Differences / Stuck Harnesses

## worldgen (STUCK after 3 fix attempts)
- Harness: `tools/test_worldgen_parity.py` (oracle: real Beta b1.7.3 jar `fd` provider generate+populate; probe: `Chunk::generate_beta_shape`).
- Status: FAIL (6/6 chunks mismatched). TODO: fix stage-by-stage until 0 mismatches.
- Evidence (2026-12-16, seed 404/1337): 6 chunks, all differ. Example seed=404 cx=0 cz=0: blocks=4032/32768 meta=81 heightmap=252 differ; dominant diffs stone<->dirt/sandstone/water/ore (1->3 1289, 1->24 1154, 3->1 278, 12->3 274, 9->0 102 ...).
- Attempts:
  1. Fixed surface block index x/z ordering in `crates/core/src/worldgen.rs` (used `(x*16+z)*128+y` Beta index). Result: still 6/6 mismatched.
  2. Fixed raw block index x/z ordering in `crates/core/src/world.rs` snow/ice post-pass and `crates/core/src/populate.rs` raw-array helpers. Result: still 6/6 mismatched.
  3. Stage diagnosis: first diffs appear at deep Y (y=4/5) as material swaps (stone/dirt/sandstone/water/ore) across whole chunk, indicating shape/biome noise + surface material selection diverge from Beta (not only populate). Beta provider generation is a black box through `cl`; needs per-stage oracle split (shape-only / caves / surface / populate) or deeper noise/biome parity.
- Next: build stage-split oracle (or compare pre-populate chunk from Beta provider internals) and fix earliest differing stage.
