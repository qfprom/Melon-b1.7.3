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
- Integrated seeded terrain into offline flow:
  - world-save temp-dir roundtrip test saves/loads seeded chunk via level.dat+region (`world_save` integration)
  - loopback 127.0.0.1 session sends real compressed MapChunk for seeded terrain and client inflates/verifies (`server_session` integration)

## Build/test evidence (latest)
- `cargo test --workspace` - PASS (exit 0, 2026-12-15): **40 unit tests + 11 integration tests passed, 0 failed** (+ 2 doc-tests).
  - integration: loopback packet harness (1), noise reference parity vs real jar (6), server session flat+seeded loopback (2), world save/load flat+seeded (2)

## Current blockers
- No local CFR/Fernflower/JADX CLI found on PATH; decompiled bodies unavailable (using javap/bytecode/constant-pool/reflection evidence).
- 675 default-package classes still unmapped/mostly unreviewed.
- `generate_simple_terrain` is deterministic but NOT Beta 1.7.3 terrain parity (no biomes/caves/ores/features/water/lakes/bedrock patterns).
- Noise fill methods only partially validated; full `yf` terrain shape/carving/population not implemented.
- RegionFile/chunk schema minimal and not verified against original Beta worlds.
- No lighting propagation, physics/entities/blocks/items/crafting, rendering/GUI/audio, full protocol compatibility.

## Next exact action
1. Extract reference vectors for `yf` full chunk generation (shape/noise field) by reflection/harness where possible; map `yf.a(double[],...)`/`b(int,int)` bytecode.
2. Implement Beta-like terrain density/height pass (starting from `yf` logic) with fixed-seed parity tests.
3. Expand packet coverage and loopback session toward actual movement/chunk streaming.
