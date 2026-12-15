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
- Implemented minimal McRegion `.mcr` RegionFile read/write (`crates/core/src/region.rs`): 4KB location+timestamp headers, sector allocation, zlib-compressed chunk NBT write (type 2), read support for zlib(2)/gzip(1). Roundtrip test passes.
- Added temp-dir world save/load integration test (`crates/core/tests/world_save.rs`): writes `level.dat` (gzip NBT Data compound) + `region/r.0.0.mcr` with flat chunk, reads back and verifies seed/chunk blocks.
- Existing chunk/NBT/gzip/deflate/MapChunk/loopback session groundwork remains passing.

## Build/test evidence (latest)
- `cargo test --workspace` - PASS (exit 0, 2026-12-15): **36 unit tests + 3 integration tests passed, 0 failed**.
  - integration: loopback packet harness, loopback server session with real compressed MapChunk, world save/load (level.dat + region) temp-dir roundtrip
  - unit: packets/NBT/gzip/chunk NBT/region/MapChunk/deflate/world/chunk/binio/config/tick/coords

## Current blockers
- No local CFR/Fernflower/JADX CLI found on PATH; decompiled bodies unavailable (using javap/bytecode/constant-pool evidence).
- 675 default-package classes still unmapped/mostly unreviewed.
- RegionFile is minimal (no sector reuse/compaction, not verified against original Beta worlds yet).
- No real Beta terrain generation, lighting propagation, physics/entities/blocks/items/crafting.
- Mojang online authentication unavailable (deferred by GOAL.md).

## Next exact action
1. Verify RegionFile against real Beta 1.7.3 world format details (compression type, sector layout) and add load test against a reference-generated world if available.
2. Implement deterministic noise/seed foundation (Java Random-compatible where needed) and start Beta terrain generation mapping.
3. Continue packet coverage for entity/movement/inventory and expand server session toward actual gameplay.
