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
- Implemented Java-compatible `java.util.Random` LCG in `melon-core::java_random::JavaRandom` (setSeed/nextInt/nextInt(bound)/nextLong/nextBoolean/nextFloat/nextDouble).
- Verified against real Java reference values generated locally with Temurin JDK (`javac`+`java`, seed 12345/0/1 cases) in unit tests.
- Minimal McRegion/level.dat persistence groundwork and loopback chunk login session remain passing.

## Build/test evidence (latest)
- `cargo test -p melon-core java_random::` - PASS (exit 0, 2026-12-15): 3 passed.
- `cargo test --workspace` - PASS (exit 0, 2026-12-15): **39 unit tests + 3 integration tests passed, 0 failed**.
  - integration: loopback packet harness, loopback server session with real compressed MapChunk, world save/load (level.dat + region) temp-dir roundtrip
  - unit includes java_random parity tests (Java-generated expected values), packets/NBT/gzip/chunk NBT/region/MapChunk/deflate/world/chunk/binio/config/tick/coords

## Current blockers
- No local CFR/Fernflower/JADX CLI found on PATH; decompiled bodies unavailable (using javap/bytecode/constant-pool evidence).
- 675 default-package classes still unmapped/mostly unreviewed.
- RegionFile/chunk schema minimal and not verified against original Beta worlds.
- No real Beta terrain generation, lighting propagation, physics/entities/blocks/items/crafting.
- Mojang online authentication unavailable (deferred by GOAL.md).

## Next exact action
1. Map Beta noise/worldgen classes (fd/xa/ow/noise/perlin) from signatures/bytecode and implement deterministic noise + flat/early terrain generator foundation.
2. Verify RegionFile/level.dat details against reference format and/or real Beta world if available.
3. Continue packet coverage for movement/entity/inventory IDs (5,7,14-18,20-25,29-34,40,54,104-106) and expand offline loopback session toward gameplay.
