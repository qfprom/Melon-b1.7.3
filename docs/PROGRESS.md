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
- Verified/implemented additional chunk/world-flow packets from bytecode:
  - `se` (50 PreChunk): int x, int z, bool load
  - `ef` (51 MapChunk): int x, short y, int z, 3 size bytes, int compressedLen, compressed bytes (wire format; deflate inflate/deflate not yet implemented)
  - `wu` (52 MultiBlockChange): chunkX/Z, short count, coords shorts[], type bytes[], metadata bytes[]
  - `tv` (53 BlockChange): int x, byte y, int z, byte type, byte metadata
- Extended offline loopback server session (127.0.0.1) to include PreChunk + BlockChange in login flow; updated `melon-server --protocol-smoke`.
- Continued shared world/chunk model (`melon-core::world` NibbleArray/Chunk) with 3 tests.

## Build/test evidence (latest)
- `cargo test --workspace` - PASS (exit 0, 2026-12-15): **29 unit tests + 2 integration tests passed, 0 failed**.
  - includes loopback TCP session with handshake/login/prechunk/spawn/poslook/blockchange/keepalive/disconnect
  - includes packet roundtrips for ids 0,1,2,3,4,6,8,9,10-13,50-53,255
  - includes NBT, binio, world chunk/nibble, config/tick/coord tests

## Current blockers
- No local CFR/Fernflower/JADX CLI found on PATH; decompiled bodies unavailable (using javap/bytecode/constant-pool evidence).
- 675 default-package classes still unmapped/mostly unreviewed.
- MapChunk deflate compression/decompression not implemented (wire payload passthrough only).
- No real world generation, lighting propagation, region persistence, physics/entities/blocks/items/crafting.
- Mojang online authentication unavailable (deferred by GOAL.md).

## Next exact action
1. Add deflate/zlib support path for MapChunk (or minimal implementation) and implement chunk-to-packet encoding.
2. Implement minimal flat world generator + server-side chunk send on loopback login.
3. Verify/implement next critical packets (IDs 5,7,14-18,20-25,29-34,40,54,104-106) from bytecode.
