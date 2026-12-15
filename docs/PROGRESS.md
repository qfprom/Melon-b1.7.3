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
- Verified/implemented chunk/world-flow packets from bytecode: PreChunk(50), MapChunk(51 wire format), MultiBlockChange(52), BlockChange(53).
- Added zlib deflate/inflate support (cached flate2/miniz_oxide, offline) and chunk raw payload encode/decode (`Chunk::build_raw_payload/apply_raw_payload`) with roundtrip tests.
- Added minimal flat world generator (`Chunk::generate_flat`) and `Chunk::to_map_chunk_packet()` (compressed MapChunk).
- Extended offline loopback server session (127.0.0.1) to send real PreChunk + compressed MapChunk(flat chunk) + spawn + poslook + keepalive + disconnect; test inflates and verifies chunk payload.
- Added NBT gzip read/write helpers (`nbt::write_gzip/read_gzip`).
- Added minimal Beta-style chunk NBT serialization (`Chunk::to_nbt/from_nbt`, root.Level schema with xPos/zPos/LastUpdate/Blocks/Data/SkyLight/BlockLight/HeightMap/Entities/TileEntities/TerrainPopulated) with in-memory and gzip roundtrip tests. (Schema is common Beta format; not yet verified against original region files.)

## Build/test evidence (latest)
- `cargo test --workspace` - PASS (exit 0, 2026-12-15): **35 unit tests + 2 integration tests passed, 0 failed**.
  - includes loopback TCP session with real compressed MapChunk (inflated/verified) over 127.0.0.1
  - includes packet roundtrips for ids 0,1,2,3,4,6,8,9,10-13,50-53,255
  - includes NBT, gzip NBT, chunk NBT roundtrip, binio, world chunk/nibble/deflate/flatgen, config/tick/coord tests

## Current blockers
- No local CFR/Fernflower/JADX CLI found on PATH; decompiled bodies unavailable (using javap/bytecode/constant-pool evidence).
- 675 default-package classes still unmapped/mostly unreviewed.
- No McRegion/Alpha region file container implementation yet; chunk NBT schema not verified against real Beta world files.
- No real Beta terrain generation, lighting propagation, physics/entities/blocks/items/crafting.
- Mojang online authentication unavailable (deferred by GOAL.md).

## Next exact action
1. Implement McRegion (.mcr) RegionFile read/write primitives and test roundtrip with generated chunk NBT.
2. Load/save a minimal test world directory (level.dat + region) and verify with integration test.
3. Continue world generation mapping (fd/xa/ow/noise classes) and implement deterministic seed/noise foundation.
