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
- Mapped worldgen/noise provider cluster (`xa/rh/wd/ay/yf/qn/jd/uf/am/df/fv/kd`) and verified yf noise init sequence against real Beta 1.7.3 jar via reflection.
- Implemented `melon-core::noise::{PerlinNoise, OctaveNoise}` with JavaRandom; 6 reference tests match jar outputs (am/uf/fill + yf constructor sequence).
- Added deterministic seeded simple terrain generator (`Chunk::generate_simple_terrain`, NOT Beta parity) built on verified noise primitives.
- Integrated seeded terrain into offline flow (world-save temp-dir roundtrip, 127.0.0.1 loopback MapChunk session).
- Added ignored real-world compatibility test (`crates/core/tests/real_world.rs`) against local PrismLauncher Beta 1.7.3 save `New World`.

## Build/test evidence (latest)
- `cargo test --workspace` - PASS (exit 0, 2026-12-15): **40 unit tests + 11 integration tests passed, 0 failed** (+ 2 doc-tests).
  - integration: loopback packet harness (1), noise reference parity vs real jar (6), server session flat+seeded (2), world save/load flat+seeded (2)
- `cargo test -p melon-core --test real_world -- --ignored --nocapture` - PASS (exit 0, 2026-12-15, local reference save):
  - parsed real `level.dat` gzip NBT: RandomSeed=3365863294776449022 SpawnX=465 SpawnY=64 SpawnZ=94 Time=220
  - loaded 5 real region files (`r.0.0.mcr`,`r.0.-1.mcr`,`r.-1.0.mcr`,`r.1.0.mcr`,`r.1.-1.mcr`) and parsed **895 chunks** total (388/180/46/190/91) with no errors

## Current blockers
- No local CFR/Fernflower/JADX CLI found on PATH; decompiled bodies unavailable (using javap/bytecode/constant-pool/reflection evidence).
- 675 default-package classes still unmapped/mostly unreviewed.
- `generate_simple_terrain` is deterministic but NOT Beta 1.7.3 terrain parity (no biomes/caves/ores/features/water/lakes/bedrock patterns).
- `yf` density/shape method depends on world/biomes and class static init; direct reflection execution blocked by uu/kd static init chain. Need bytecode-driven reimplementation with extracted reference vectors.
- RegionFile/chunk schema read-compatible with one real Beta world (895 chunks) but write/compaction/edge cases not fully verified.
- No lighting propagation, physics/entities/blocks/items/crafting, rendering/GUI/audio, full protocol compatibility.

## Next exact action
1. Map `yf.a([DIIIIII)[D]` density-field bytecode and implement it in Rust; extract reference density vectors via reflection where possible (mocking world access) or by bytecode-level verification.
2. Implement Beta terrain shape pass (`yf` 5-arg method) in Rust and validate with deterministic/reference checks.
3. Extend loopback server to serve generated chunks by seed/coords using the real generator path.
