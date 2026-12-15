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
- Scanned constant-pool refs and identified NBT/packet/network IO candidates: `as` (GZIP/NBT IO), `nu` (NBT compound-like), `ki` (packet base/registry), `a` (packet subclass), `pf` (network manager/socket), `fm` (save handler / level.dat-session.lock strings), `qj` (deflate/inflate helper). Signatures saved.
- Implemented `melon-core::binio::ByteBuf` (big-endian primitives + Java modified UTF-8 encode/decode) with roundtrip tests.
- Confirmed NBT tag class mapping via `javap -c` factory switch in `ij` (0=lh End,1=qp Byte,2=ul Short,3=pp Int,4=mi Long,5=p Float,6=sz Double,7=hn ByteArray,8=xb String,9=sp List,10=nu Compound). Implemented minimal `melon-core::nbt` (NamedTag/Tag read-write) with roundtrip tests (gzip/compressed stream not yet).

## Build/test evidence (latest)
- `cargo test -p melon-core` - PASS (exit 0, 2026-12-15): **12 passed, 0 failed** (NBT roundtrips + ByteBuf/Java UTF + config/tick/coord/vec3 tests).
- `cargo run -p melon-server -- --properties <temp>/server.properties --ticks 5` - PASS (exit 0, 2026-12-15): headless bootstrap smoke, stopped cleanly at tick 5.

## Current blockers
- No local CFR/Fernflower/JADX CLI found on PATH; need to locate existing decompiler or use `javap`/bytecode tooling for signature indexing.
- Reference classes are mostly obfuscated (675 default package) and not yet mapped.
- Mojang online authentication unavailable (deferred by GOAL.md).

## Completed this continuation (latest batch)
- Parsed `ki` static initializer bytecode (`javap -v -c`) and extracted 57 Beta packet ID->class registrations into `docs/reference/index/packet_registry.json` (evidence-backed).
- Implemented initial `melon-core::packets` scaffold (PacketId/Packet enum for keepalive/login/handshake/chat/disconnect + ByteBuf encode/decode) with 5 roundtrip tests. Field layouts for these packets are initial and need field-level verification against decompiled packet classes.

## Build/test evidence (latest)
- `cargo test -p melon-core` - PASS (exit 0, 2026-12-15): **17 passed, 0 failed** (packet roundtrips + NBT + ByteBuf/UTF + config/tick/coord/vec3 tests).
- `cargo run -p melon-server -- --properties <temp>/server.properties --ticks 5` - PASS (exit 0, 2026-12-15): headless bootstrap smoke.

## Current blockers
- No local CFR/Fernflower/JADX CLI found on PATH; decompiled bodies unavailable (using javap/bytecode/constant-pool evidence).
- 675 default-package classes still unmapped/mostly unreviewed.
- Packet field layouts need verification against reference class bytecode/decompilation.
- Mojang online authentication unavailable (deferred by GOAL.md).

## Next exact action
1. Verify/implement field layouts for critical packets (0 keepalive,1 login,2 handshake,3 chat,4 time,5 entity equip,6 spawn pos,7 use entity,8 health,9 respawn,10 flying/player pos/look packets,255 kick) using javap signatures/bytecode.
2. Build packet framing + offline loopback socket harness in `melon-server`/core tests.
3. Continue mapping world/chunk/entity classes (`fd`,`gs`,`ls`,`nb`) and implement core world/chunk data structures.
