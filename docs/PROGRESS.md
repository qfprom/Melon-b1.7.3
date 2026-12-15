# Progress

## Overall status
- **Date:** 2026-12-15
- **Phase:** M0 reference indexing + M1 foundation bootstrap
- **Summary:** Reference Beta 1.7.3 jar located/inventoried, named-class signatures/string seeds extracted, and a minimal headless server tick/config bootstrap now exists. No gameplay parity implemented yet.

## Completed this session
- Inspected repo/git state (clean `main`, remote configured to `https://github.com/qfprom/Melon-b1.7.3.git`, only GOAL.md committed before this work).
- Verified local toolchain: Rust nightly (`rustc 1.102.0-nightly`, `cargo 1.102.0-nightly`), Java Temurin 25.0.5, Python 3.12.10 + Pillow.
- Located Prism Launcher install and identified correct reference instance: `b1.7.3` (net.minecraft b1.7.3 + LWJGL 2.9.4-nightly-20150209).
- Rejected wrong instance name `1.7.3` (release 1.7.3, not Beta 1.7.3).
- Recorded reference jar metadata: path, size (1,465,375 bytes), SHA-256 `AF1FA04B8006D3EF78C7E24F8DE4AA56F439A74D7F314827529062D5BAB6DB4C`.
- Extracted jar inventory: 834 entries, 747 classes, 87 resources; package summary recorded.
- Copied official logo into repo (`assets/branding/melon.webp`, WebP 268x268 RGBA, 20466 bytes) without modification.
- Created initial docs/reference scaffolding and class inventory artifacts.
- Created initial Rust workspace (`melon-core`, `melon-client`, `melon-server`) that compiles.

## Completed this continuation
- Generated local reference signature/string index artifacts (no decompiled source committed):
  - `tools/reference/extract_signatures.py`
  - `docs/reference/index/signatures/net.minecraft.client.Minecraft.txt`
  - `docs/reference/index/signatures/net.minecraft.client.MinecraftApplet.txt`
  - `docs/reference/index/signatures/net.minecraft.isom.IsomPreviewApplet.txt`
  - `docs/reference/index/string_index.json` (177 classes with interesting strings)
  - `docs/reference/index/mapping_seeds.json`
- Confirmed via `javap` that `net.minecraft.client.Minecraft` is an abstract `Runnable` with `main`/`run`/tick/load-world methods and obfuscated field types to chase next.
- Implemented M1 bootstrap primitives in `melon-core`: version info, error type, logging helper, `ServerConfig` properties parse/load-create, fixed-step `TickClock` (20 TPS), stop flag.
- Implemented headless `melon-server` bootstrap: loads/creates `server.properties`, runs bounded tick loop (`--ticks N` smoke mode), logs startup/stop.
- Added/updated targeted unit tests for config parsing and tick clock.

## Completed this continuation (latest batch)
- Probed yf density generation with reflection harness against real b1.7.3 jar (seed 12345, const temps/humidity 0.5, args 0,0,0,5,17,5). Captured reference values/hash.
- Implemented bytecode-mapped `BetaTerrainGenerator::generate_density` (`crates/core/src/worldgen.rs`) with close value match (1e-4) but hash mismatch (2D perlin ySize==1 fill still approximate).
- Implemented bytecode-mapped yf 5-arg shape pass (`generate_shape`) producing stone(1)/water(9) blocks from density interpolation (deterministic). Not reference-validated against jar (uu static init blocks direct harness) and missing surface/biome/caves/ores/features/sea-level rules.
- Added `Chunk::generate_beta_shape(seed)` and integrated into offline flow:
  - 127.0.0.1 loopback session sends real compressed MapChunk for beta-shape chunk (`server_session` test).
- Tests: `worldgen_ref` (density reference + shape deterministic), loopback beta-shape session.

## Build/test evidence (latest)
- `cargo test --workspace` - PASS (exit 0, 2026-12-15): **40 unit tests + 13 integration tests passed, 0 failed, 1 ignored** (+2 doc-tests).
  - includes worldgen density reference (close) + shape deterministic + beta-shape loopback MapChunk session

## Current blockers
- Cave carver (sq/fv) 11-arg tunnel method is bytecode-mapped but NOT real-jar reference-validated (fd/world dependency for harness). Needs reference harness or chunk-vs-jar comparison.
- No ravines, ores, trees/features/population passes. No lighting propagation.
- kd biome lookup bytecode-mapped but not real-jar-executed reference-validated (kd clinit depends on uu). Humidity formula bytecode-mapped but not jar-hash-validated.
- No physics/entities/blocks/items/crafting, rendering/GUI/audio, full protocol compatibility.

## Next exact action
1. Add ore/population passes (mapped from yf post-gen: dirt/gravel/coal/iron/gold/diamond/etc) and/or ravine pass; add deterministic tests.
2. Build a reference comparison for carved chunks against real Beta world chunk data where possible.
3. Continue protocol/gameplay parity (movement/entity/chunk streaming) with offline tests.
