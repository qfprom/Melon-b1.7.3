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
- Mapped worldgen/noise chunk-provider cluster from bytecode/signatures:
  - `xa` WorldProvider (`b()` -> `yf` overworld, dim map 0->rh,-1->wd->qn,- 1->ay->jd)
  - `yf` overworld chunk provider (implements `cl`), `qn` nether, `jd` sky
  - `uf` NoiseGeneratorOctaves (Random,int), `am` NoiseGeneratorPerlin (Random), `df` base, `fv` cave/gen candidate, `kd` biome
- Implemented `melon-core::noise::{PerlinNoise, OctaveNoise}` using verified `JavaRandom`.
- **Parity evidence (real reference jar):** reflection harness (`javac/java` against b1.7.3 client jar) extracted reference outputs for `am`/`uf` (seeds 12345/99); 5 Rust tests match exactly (`crates/core/tests/noise_ref.rs`).

## Build/test evidence (latest)
- `cargo test -p melon-core --test noise_ref` - PASS (exit 0, 2026-12-15): 5 passed (reference-jar parity vectors).
- `cargo test --workspace` - PASS (exit 0, 2026-12-15): **39 unit tests + 8 integration tests passed, 0 failed**.
  - integration: loopback packet harness, noise reference parity, server session (real compressed MapChunk over 127.0.0.1), world save/load (level.dat+region) temp-dir roundtrip

## Current blockers
- No local CFR/Fernflower/JADX CLI found on PATH; decompiled bodies unavailable (using javap/bytecode/constant-pool/reflection evidence).
- 675 default-package classes still unmapped/mostly unreviewed.
- Noise fill methods only partially validated (2D/3D cases tested); full Beta terrain generator (`yf`) not implemented.
- RegionFile/chunk schema minimal and not verified against original Beta worlds.
- No real Beta terrain generation, lighting propagation, physics/entities/blocks/items/crafting.
- Mojang online authentication unavailable (deferred by GOAL.md).

## Next exact action
1. Extract more reference vectors for `uf`/`am` and implement/verify the missing fill semantics used by `yf` (octave scale/amplitude behavior).
2. Map `yf` (ChunkProviderGenerate) bytecode enough to implement a minimal deterministic terrain shape pass for flat/early worldgen.
3. Integrate deterministic generated chunk into loopback server session and world-save tests.
