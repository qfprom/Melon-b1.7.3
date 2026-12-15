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
- Probed yf density generation with reflection harness against real b1.7.3 jar:
  - `yf.a(double[],int,int,int,int,int,int)` (density field) executed via Unsafe-allocated FakeWorld/FakeXv (const temp/humidity 0.5), seed=12345, args (0,0,0,5,17,5).
  - Reference captured: len=425, v0=750.1473871350039 ... v100=-37.90625266658205 v200=-55.45421031391483 v424=-10.0, hash=-4933882312571535651.
- Implemented first bytecode-mapped `BetaTerrainGenerator::generate_density` (`crates/core/src/worldgen.rs`) from yf density method.
- Added `crates/core/tests/worldgen_ref.rs` comparing key density values against real-jar reference.

## Build/test evidence (latest)
- `cargo test -p melon-core --test worldgen_ref -- --nocapture` - PASS (exit 0, 2026-12-15): 1 passed.
  - density values match real-jar reference within 1e-4 at sampled points (v0-v9,v100,v200,v424).
  - hash differs (impl 3982785909898942366 vs reference -4933882312571535651) due to known 2D-perlin fill path precision TODO (not full parity).
- `cargo test --workspace` - PASS (exit 0, 2026-12-15): **40 unit tests + 12 integration tests passed, 0 failed, 1 ignored** (+2 doc-tests).

## Current blockers
- 2D Perlin fill (ySize==1) is approximate; causes small density drift vs real jar (hash mismatch). Needs bytecode-faithful am 2D fill path.
- yf shape method (5-arg) uses uu static block IDs / class init side effects; direct reflection blocked. Need bytecode reimplementation.
- No biomes/caves/ores/features/water/lakes/bedrock parity generation.
- No lighting propagation, physics/entities/blocks/items/crafting, rendering/GUI/audio, full protocol compatibility.

## Next exact action
1. Fix am 2D-noise fill path to match Beta bytecode exactly and make density hash match reference.
2. Implement yf 5-arg terrain shape method (stone/water/air interpolation) in Rust and verify with reference output.
3. Integrate Beta-shape terrain generator into loopback/world-save flow behind selectable mode.
