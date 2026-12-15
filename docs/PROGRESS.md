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
- Extracted `javap -private` signatures for Minecraft-referenced obfuscated classes (`ob,cx,py,fd,n,dc,ls,dn,gr,ji,sj,da,mk,px,cz,vu,uq,fh,vf,kv,yo,vy,ik,nl,xi,vs,cg,nb,gs,mh,pd`) into `docs/reference/index/signatures/` with summary `docs/reference/index/minecraft_field_summary.json`.
- Added hypothesis-level role classifications for those classes in `docs/reference/CLASS_MAPPING.md` (evidence: signatures/field context only).
- Added shared math primitives in `melon-core` (`BlockPos`, `ChunkPos` with euclidean chunk coord conversion, `Vec3d`) with unit tests.

## Build/test evidence (latest)
- `cargo check --workspace` - PASS (exit 0, 2026-12-15)
- `cargo test --workspace` - PASS (exit 0, 2026-12-15): melon-core 2 passed, 0 failed; client/server bin test targets 0 tests; doc-tests 0.

## Current blockers
- No local CFR/Fernflower/JADX CLI found on PATH; need to locate existing decompiler or use `javap`/bytecode tooling for signature indexing.
- Reference classes are mostly obfuscated (675 default package) and not yet mapped.

## Next exact action
1. Use string/signature index to identify NBT/packet/world/chunk candidate classes (inspect signatures for top candidates like `fd`, `gs`, `ls`, and packet/NBT-named string hits).
2. Implement core data primitives needed everywhere (NBT/value model or at least packet byte buffer + var/UTF read-write matching Beta semantics) with tests.
3. Continue M1 server runtime polish (graceful shutdown signal, CLI flags) and keep expanding class mapping ledger with evidence.

