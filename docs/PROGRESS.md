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
- Verified critical Beta packet layouts from `javap -c` bytecode (read/write methods) and signatures: `lz`(0 keepalive), `nz`(1 login), `mp`(2 handshake), `pe`(3 chat), `hg`(4 time), `rc`(6 spawn position), `eu`(8 health), `ox`(9 respawn), `ig`(10 flying base), `af`(11 position), `vh`(12 look), `ev`(13 pos+look), `yr`(255 disconnect).
- Updated `melon-core::packets` with bytecode-verified encode/decode for those packets and added roundtrip tests.
- Added `ByteBuf::read_java_utf_max` for Beta string max-length enforcement.
- Kept packet registry evidence in `docs/reference/index/packet_registry.json` (57 IDs).

## Build/test evidence (latest)
- `cargo test -p melon-core` - PASS (exit 0, 2026-12-15): **22 passed, 0 failed** (packet roundtrips incl. movement/time/health/spawn/login/handshake/chat/disconnect + NBT + ByteBuf/UTF + config/tick/coord/vec3 tests).
- `cargo run -p melon-server -- --properties <temp>/server.properties --ticks 5` - PASS (exit 0, 2026-12-15): headless bootstrap smoke.

## Current blockers
- No local CFR/Fernflower/JADX CLI found on PATH; decompiled bodies unavailable (using javap/bytecode/constant-pool evidence).
- 675 default-package classes still unmapped/mostly unreviewed.
- Remaining 44 packet classes not yet field-verified/implemented.
- No socket framing / loopback protocol harness yet.
- Mojang online authentication unavailable (deferred by GOAL.md).

## Next exact action
1. Verify/implement next critical packets for login/world/chunk/entity flow (ids 5,7,14-18,20-25,29-34,40,50-54,104-106) using bytecode/signatures.
2. Add packet stream framing + offline loopback TCP harness tests (client/server handshake over 127.0.0.1).
3. Continue mapping/implementing core world/chunk/entity classes (`fd`,`gs`,`ls`,`nb`) and begin chunk/block data model.
