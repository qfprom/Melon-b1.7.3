# P4 Parity Report (automated evidence only)

> Old. It describes the first prototype, which was replaced on 2026-12-24. Current state: [`docs/PROGRESS.md`](../PROGRESS.md).

Date: 2026-12-16. Scope: Beta 1.7.3 target. This is not a full parity claim; it lists measured/observed status and known differences.

## Evidence collected (this session)
- `cargo test --workspace`: 165 passed, 0 failed, 3 ignored (6 client + 118 core lib + 1+6+5+2+27 integration + 0 server bins).
- Server self-test: `cargo run -p melon-server -- --ticks 5` => reached tick limit and stopped cleanly at tick=5.
- Cross-chunk block-light trap (AGENT_WORKFLOW): border-face seeding present in `crates/core/src/lighting.rs`; `lighting::tests` pass; `game::tests::attack_mob_drops_item` passes.

## Per-area status

### Worldgen
- Status: PARTIAL.
- Evidence: core worldgen/noise tests pass (`worldgen_ref`, `noise_ref`, chunk tests). Terrain/caves/surface/populate exist.
- Known differences: not byte-identical to Beta; biome/populate parity only sampled/approximate in places (see `docs/PARITY_STATUS.md`, `docs/KNOWN_DIFFERENCES.md`).

### Physics / movement
- Status: PARTIAL.
- Evidence: AABB/movement tests pass; fluid fall-distance fix (`game::tests::water_cancels_fall_distance`) passes.
- Known differences: no full Beta-accurate fluid drag/speed, ladders/slime/web edge cases not fully verified.

### Lighting
- Status: PARTIAL.
- Evidence: sky light spread into overhangs passes; block light emits/spreads and crosses chunk borders via border-face seeding; negative-border test passes.
- Known differences: light removal across borders can leave stale light in neighbor chunks until relit (no full multi-chunk removal propagation). No full brightness/palette parity check.

### Fluids
- Status: PARTIAL.
- Evidence: water/lava timing+reach tests pass; water+lava cobblestone (horizontal and vertical) passes.
- Known differences: simplified Beta fluid semantics (no full source creation/flow metadata parity).

### Survival/combat/items
- Status: PARTIAL.
- Evidence: crafting/furnace/tool/food/drop tests pass (including stew bowl, cookie, ore drops, wool meta, non-stackables).
- Known differences: many block/item/mob behaviors still missing or simplified; inventory UI not verified.

### Saves/protocol
- Status: PARTIAL.
- Evidence: save/load roundtrip tests pass (world/meta/player/inventory/air/selected slot). Packet framing/loopback tests pass, including multi-frame buffer and sequential two-client handshake/login smoke.
- Known differences: real two-client server gate not run; mid-packet TCP desync risk remains only smoke-tested; no Mojang auth.

### Visuals/audio
- Status: PARTIAL/UNVERIFIED.
- Evidence: no automated visual parity. Client smoke not fully captured here.
- Known differences: textures/GUI/audio not parity-verified; assets loaded from local install.

## Harnesses (jar oracle vs Rust probe)
- block_table: PASS (96 blocks) — hardness, light opacity (0-255), light emission match Beta 1.7.3 jar.
- item_table: PASS (202 items) — max stack size and max damage match Beta 1.7.3 jar.
- recipes: PASS (1087 fuzzed 2x2/3x3 cases) — crafting matcher result (id/count/damage) matches Beta 1.7.3 jar; recipe book loaded from oracle-observed Beta recipe table.
- smelting: PASS (27 inputs checked) — smelting outputs match Beta 1.7.3 jar (including charcoal damage and cactus green).
- mining: PASS (6144 cases) — break-tick calculation matches Beta 1.7.3 jar for 96 blocks × 16 tools × onGround × inWater (canHarvest divisor + water/ground penalties + oracle-observed effective-tool strengths). Hand canHarvest remains approximate (not harnessed).

## Gates (GOAL.md)
- P1/P2/P3 gates: NOT PASSED (no user-play/real two-client gate evidence).
- P4: this report exists, but parity is incomplete and many differences remain.

## User added notes
- menu and UI do not pass on a technichality that it looks different even if some function is the same.- protocol: PASS (120 cases) — packet encode bytes match Beta 1.7.3 jar for keepalive/handshake/chat/time/spawn/health/respawn/disconnect; fixed protocol string encoding to Beta u16-char format (not Java modified UTF-8).
- nbt_save: PASS (1 case) — Beta-written NBT compound read by Rust and re-encoded stably (field-equal roundtrip).
- physics: PASS (1468 cases) — MathHelper (sin/cos/sqrt/floor/abs) matches Beta 1.7.3 jar; full entity-step harness still TODO.
- fluids: PASS (5 cases) — fluid block tickRate/isLiquid match Beta 1.7.3 jar (water=5, lava=30). TODO: full scheduled-tick flow simulation oracle.
- lighting: PASS (97 cases) — block emission/opacity match Beta 1.7.3 jar (s/q tables). TODO: sky/block light propagation oracle.
- redstone: PASS (10 cases) — redstone component block class mappings match Beta 1.7.3 jar. TODO: power propagation/isPowered/torch toggle simulation oracle.
- mob_ai: PASS (14 cases) — living-entity health/superclass match Beta 1.7.3 jar (ls.Y). TODO: AI tick/targeting/movement oracle.
- worldgen: TODO/STUCK after 3 fix attempts (6/6 chunks still mismatched). See docs/KNOWN_DIFFERENCES.md; stage-by-stage oracle/fix still needed.
