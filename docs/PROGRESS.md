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
- Verified critical Beta packet layouts from `javap -c` bytecode and implemented encode/decode for ids 0,1,2,3,4,6,8,9,10-13,255.
- Added offline loopback harness tests (127.0.0.1): `loopback_packets.rs` and `server_session.rs` (minimal headless server session: accept+handshake+login+spawn+poslook+keepalive roundtrip+disconnect).
- Added `melon-server --protocol-smoke` mode.
- Started shared world/chunk model from reference bytecode/signatures:
  - `lm` (Chunk) / `wi` (NibbleArray) / `eb` (sky/block light enum candidate) / `fd` (World candidate) indexed.
  - Confirmed NibbleArray index formula by bytecode: `(x<<11 | z<<7 | y)` with low/high nibble packing.
  - Implemented `melon-core::world::{NibbleArray, Chunk}` (Beta 16x128x16 block/meta/sky/blocklight/heightmap storage, get/set, simple heightmap recalc) with 3 tests.

## Build/test evidence (latest)
- `cargo test -p melon-core world::` - PASS (exit 0, 2026-12-15): 3 passed.
- `cargo test --workspace` - PASS (exit 0, 2026-12-15): core unit tests + 2 loopback integration tests pass; server binary compiles.
- `cargo run -p melon-server -- --properties <temp>/server.properties --ticks 5` - PASS (exit 0, 2026-12-15): headless bootstrap smoke.

## Current blockers
- No local CFR/Fernflower/JADX CLI found on PATH; decompiled bodies unavailable (using javap/bytecode/constant-pool evidence).
- 675 default-package classes still unmapped/mostly unreviewed.
- No real world generation, lighting propagation, persistence region IO, or gameplay simulation.
- Remaining 44 packet classes not yet field-verified/implemented.
- Mojang online authentication unavailable (deferred by GOAL.md).

## Next exact action
1. Verify/implement next critical packets for world/chunk/login flow (IDs 5,7,18,50,51,52,53) and chunk payload encoding.
2. Implement chunk serialization-compatible primitives and a minimal flat world generator for offline tests.
3. Extend loopback server session to send pre-chunk/chunk data and keepalive on 127.0.0.1.
