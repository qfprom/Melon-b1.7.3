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
- Probed yf density generation with reflection harness against real b1.7.3 jar (seed 12345, const temps/humidity 0.5, args 0,0,0,5,17,5). Captured reference values/hash.
- Implemented bytecode-mapped `BetaTerrainGenerator::generate_density` (`crates/core/src/worldgen.rs`) with close value match (1e-4) but hash mismatch (2D perlin ySize==1 fill still approximate).
- Implemented bytecode-mapped yf 5-arg shape pass (`generate_shape`) producing stone(1)/water(9) blocks from density interpolation (deterministic). Not reference-validated against jar (uu static init blocks direct harness) and missing surface/biome/caves/ores/features/sea-level rules.
- Added `Chunk::generate_beta_shape(seed)` and integrated into offline flow:
  - 127.0.0.1 loopback session sends real compressed MapChunk for beta-shape chunk (`server_session` test).
- Tests: `worldgen_ref` (density reference + shape deterministic), loopback beta-shape session.

## Build/test evidence (latest)
- `cargo test --workspace` - PASS (exit 0, 2026-12-15): **40 unit tests + 13 integration tests passed, 0 failed, 1 ignored** (+2 doc-tests).
  - includes worldgen density reference (close) + shape deterministic + beta-shape loopback MapChunk session

## Current blockers
- fl (WorldGenMinable) is bytecode-mapped but single-chunk bounded (cross-chunk placements lost) and not real-jar reference-validated.
- Populate still missing lakes/dungeons/clay/flowers/mushrooms/trees/reeds/pumpkins/snow/ice/cactus/liquid springs and full yf order parity.
- Cave carver (sq/fv) bytecode-mapped but not real-jar reference-validated.
- No lighting propagation, physics/entities/blocks/items/crafting, rendering/GUI/audio, full protocol compatibility.

## Next exact action
1. Add yf populate features in bytecode order (water/lava lakes dj, dungeon er, clay ms, then flowers/trees/etc.) with mapped helpers.
2. Add real-jar/reference chunk comparison harness for worldgen outputs.
3. Continue protocol/gameplay parity (movement/entity/chunk streaming) with offline tests.

## 2026-12-15 (continued) - yf/ih populate bytecode fixes (partial, not parity)
- Bytecode-audited/fixed additional yf/ih populate mismatches (all pushed to `main`):
  - `da0097f` ms clay: replace sand (`uu.F`, id 12) only in world-aware path (matches `ms.a`).
  - `1013bde` dj lake (world path): added border safety rejection (liquid/solid edge checks, ID-approximated) and dirt->grass post-pass when sky-lit.
  - `6d4ffac` er dungeon: fixed ceiling bound to `height+1` (`height=3`, `dy==4`) instead of off-by-one.
  - `f275519` dj lake: lava-material border pass converts non-mask, mask-adjacent air to stone (dj tail).
  - `9ed7fb2` dj lake (single-chunk): aligned lava border to same bytecode rule (still lava 11 only, air->stone).
- Evidence (workspace, 2026-12-15): `cargo test --workspace` PASS (exit 0) — melon-core unit 40 passed; integration/doc 29 passed, 3 ignored; doc-tests 2 passed.
- Evidence (ignored real-world compare, local Beta 1.7.3 save seed `3365863294776449022`, `New World`): `compare_generated_chunks_to_real_beta_world` => `chunk (0,0) match=31595/32768 real_nonair=18375 gen_nonair=18848`, `chunk (15,15) match=29349/32768 real_nonair=16081 gen_nonair=16286`, `TOTAL match=60944/65536 real_nonair=34456 gen_nonair=35134 found=2` (**not parity**).
- Still missing/unvalidated for worldgen parity: full dj/er/ms/fl internals and cross-chunk order/count/coords/RNG semantics; pw/ws/k/ih full shape fidelity; sand/gravel disk confirmation; tile entities/spawners/chests; biome/per-column population exactness; full cave/lighting parity.

## Current blockers / next exact action
- Continue bytecode-porting highest-impact mismatches (dj/er remaining internals, yf decorator cross-chunk rules, tree/feature generators), rerun ignored real-world compares after each fix.
- Then implement/validate Beta lighting parity, gameplay/entities, persistence/protocol, rendering/GUI/audio, and end-to-end client+server parity evidence (GOAL.md scope still largely incomplete).

## 2026-12-15 (SCS parity + populate harness probe)
- Fixed worldgen order in code (committed b64191b): shape -> caves -> surface.
- Jar-grounded SCS (shape+caves+surface) recheck with corrected temp ScsDump harness (fixed arg-order bug in manual fv inner carve call): seed 3365863294776449022 chunk 0,0 byte-identical (stone=17010 air=14393 water=0); chunk 10,10 byte-identical (stone=14448 air=16430 water=0). Previous 10,10 "983 diffs" was harness bug, not Rust.
- Real save cross-check (Prism New World, seed 3365863294776449022): chunk 0,0 real save blocks are byte-identical to Java/Rust SCS (unpopulated). Java populate harness adds 700 ore/dirt/gravel changes not present in real save.
- Runnable temp jar-direct populate harness (PopHarness/ClShim/MemWorld in %TEMP%\opencode\yfh) executes yf.a for center chunk with 3x3 SCS context; Java vs Rust populate (chunk 10,10, center-only): 162 diffs, only snow layer (78) vs air (0) mismatches (rs->jv: (78,0)=161, (0,78)=1); stone/non-ore/tree/flower/lake/dungeon/clay/liquid counts match on this sample.
- Next: align snow/ice pass to Java e() precip-height + material checks, then extend jar-direct populate comparisons to more chunks and fix remaining populate mismatches.
- Fixed snow/ice post-pass in populate_chunk_world to match yf.a (precip height via fd.e-style scan, +8 block offset, material-blocks-movement + not-ice check, snow placed at precip height). Jar-direct harness result (seed 3365863294776449022, center-only yf.a, 3x3 SCS context): chunk 10,10 post-populate now byte-identical (diffs=0); chunk 0,0 post-populate byte-identical (diffs=0). Remaining: extend to more chunks/contexts and fix other populate/worldgen mismatches.
- Extended temp jar-direct harness to multi-chunk populate (x-then-z order, 3x3 SCS margin). Seed 3365863294776449022, area (0,0)-(1,1): chunk 0,0 still identical, but 0,1 has 60 diffs (all leaves rs=0/jv=18), 1,0 has 1475 diffs (ores+dirt/gravel+leaves/logs), 1,1 has 1213 diffs. SCS for 0,1/1,0/1,1 is byte-identical to Java.
- RNG call-count probe (Java CountingRandom vs Rust JavaRandom): 0,0 Java=7667 Rust=5303, 0,1 Java=5746 Rust=5742, 1,0 Java=7533 Rust=5392, 1,1 Java=6086 Rust=5307. Mismatch shows populate is not RNG-faithful even where 0,0 output matched.
- Next: make populate RNG consumption/order faithful to yf.a (feature-by-feature), recompare multi-chunk post-populate until byte-identical.
- Switched minable ore generator (fl) to Beta MathHelper sin/cos + Java PI constant (evidence: fl bytecode). Multi-chunk post-populate (seed 3365863294776449022, 0,0-1,1) still mismatched after fix (0,0 ok, 0,1 60 leaves, 1,0 1474, 1,1 1213) and RNG counts still diverge; root cause remains broader yf.a RNG/order/feature parity.
- Fixed biome selection to match Java kd.a(float,float) threshold logic (bytecode/jar-verified). Previous table-lookup mapping returned wrong biomes (e.g. 0,0 was Shrubland but Java is Forest/kd.d for seed 3365863294776449022). Updated kd biome test to jar-verified cases.
- Fixed yf populate tree phase to bytecode structure: i13 + rand.nextDouble() + biome bonuses (kd.d/a/c/g/h/k/i) + two tree loops with i14-=20; removed wrong rand.nextInt(10) placement (kept correct one) and use heightmap top.
- Multi-chunk post-populate (seed 3365863294776449022, 0,0-1,1, x-then-z) after biome+tree fixes: 0,0 diffs=473 (leaves/logs, Forest now correct), 0,1 diffs=59, 1,0 diffs=1951, 1,1 diffs=1192. Still not byte-identical; post-ore feature order/RNG parity remains the blocker.
- Post-biome-fix RNG counts (seed 3365863294776449022, 0,0-1,1): Java 7667/5746/7533/6086 vs Rust 8051/5742/7365/5307 (deltas +384/-4/-168/-779). 0,1 is closest on RNG; remaining diffs are feature implementation/order parity (trees/decorators/lakes/etc).
- Phase-count harness (temp, jar-direct/manual yf.a phases, seed 3365863294776449022): 0,0 Forest deltas Java 1/2/42/72/3779/3781/3838/4612/6154/6155/6156/6544/7374/7375/7675 vs Rust 1/2/42/72/3779/3782/3827/4601/6143/6531/6532/6920/7750/7751/8051 (lakes->liquids). Ores identical; first drift at trees (-11), then red-flower decision flips due to drift (+376 cascade). 0,1 Shrubland deltas align through deadbush (Java 3833/Rust 3834 incl nextInt(10) accounting) then diverge at brown mushroom decision. Root cause: tree/feature RNG consumption not yet byte-identical to yf.a.
- 0,0 Forest (seed 3365863294776449022) tree selector results (5 attempts): Big, Normal, Big, Big, Big. Confirms ih (big oak) is dominant path for remaining -11 tree-phase RNG drift / block diffs; yh is secondary. Next: bytecode-map ih.a() shape/RNG/placement.
- Started ih (big oak) bytecode-structured refactor: node-building loop now follows ih.a() shape/RNG pattern (2 nextFloat per inner iteration, branch slope/line checks) instead of old place_approx. Still approximate for block placement; 0,0 RNG total unchanged (8051) so further ih/yh parity work needed.
- ih big-tree placement closer (bytecode-mapped a(III)/b(int) leaf cluster radius/layering): seed 3365863294776449022 0,0-1,1 post-populate diffs improved 473/59/1951/1192 -> 51/59/1566/1192 (0,0 now only 51 extra logs). RNG totals unchanged (8051/5742/7365/5307) so RNG/order parity still unresolved.
- Fixed ih.d() branch direction to match bytecode (base[1]=node.top; line base->node) instead of vertical-at-node. 0,0-1,1 post-populate diffs improved 51/59/1566/1192 -> 33/59/1567/1192 (0,0 now 33 extra logs only); RNG totals unchanged.
- ih.a(int[],int[],int) line placer: fixed secondary-axis rounding to match Java in.b(x+0.5) (was floor(x) without +0.5). Seed 3365863294776449022 0,0-1,1 post-populate diffs improved 33/59/1567/1192 -> 32/59/1566/1192 (0,0: 32 extra logs); RNG totals unchanged (8051/5742/7365/5307 vs Java 7667/5746/7533/6086). Root cause of remaining delta: tree-phase RNG divergence (+1 at treecount, -12 during trees) still unresolved.
- 0,0 call-trace compare (Java PopHarness+LoggingRandom vs Rust same structure): noise construction identical (21484 calls); main-rand identical through lapis (populate call 3783/global 25271) and diverges at populate call ~3793 (global 25281): Java does nextLong(32,32) where Rust does nextInt(31,31) in tree phase (2nd attempt region). Indicates tree-type/generation path mismatch despite identical prior RNG stream; needs exact yf.a tree-loop/select mapping.
- Server: added --listen-once offline mode (127.0.0.1, config port) that performs handshake/login, generates real SCS terrain chunks (shape+caves+surface, simple skylight pass) in 3x3 around spawn, sends PreChunk/MapChunk/SpawnPosition/PlayerPositionLook, then handles keepalive/movement/chat/disconnect loop. Verified by local Python protocol client: login ok, 9 chunks received (compressed MapChunk, raw 81920 bytes each), spawn+poslook received.
- Client: replaced placeholder with runnable offline connector client (melon-client <addr> [out.ppm]) that handshakes/logs in, receives PreChunk/MapChunk, reconstructs chunks into World, sends position/chat/disconnect, and renders a top-down PPM frame. Verified against listen-once server: 9 chunks loaded, spawn/pos received, PPM written (49167 bytes).
- Client: added minifb windowed interactive loop (top-down chunk view, WASD/Space/Shift movement sends PlayerPosition, keepalive, disconnect on ESC/close). Verified: compiles (minifb 0.27); live run against listen-once server completed handshake/login, server sent 3x3 chunks and entered session loop, client ran until killed (connection closed by remote end observed on server).
- Fixed yf.a tree-loop RNG order in populate (both world + chunk-bounded paths): Java is x=nextInt(16)+8, z=nextInt(16)+8, select=kd.a(rand), then generate-at-height; Rust was select,x,z. Seed 3365863294776449022 0,0-1,1 post-populate diffs improved 32/59/1566/1192 -> 1/84/1469/1269; RNG deltas improved +384/-4/-168/-779 -> -20/-4/+230/-4 (Java 7667/5746/7533/6086, Rust 7647/5742/7763/6082). 0,0 now 1 block diff (0,37).
- Client: upgraded to basic first-person 3D software raycast renderer (minifb 640x360, DDA voxel cast, mouse-look + WASD/Space/Shift movement, crosshair) connected to local server. Live smoke: server accepted handshake/login, sent 3x3 SCS chunks, session loop active; client stayed alive 8s then was killed (server saw disconnect). Still no textures/meshing/physics/collision/inventory/GUI/audio. 0,0 post-populate remaining diff identified: single extra yellow flower at local (8,72,12) (Java air, Rust block 37); total RNG delta -20 remains.
- Server: added --serve mode (sequential offline connections on configured address) that reuses SCS 3x3 chunk generation + login/chunk/position session loop; smoke-verified with Python client (9 chunks, spawn/poslook, disconnect, server returned to waiting). 0,0 populate debug: Rust main-rand populate sequence matches Java for all 7647 calls (filtered main rand); Java log has 16 extra calls after (total 7663) likely from xo liquid spring block-update rand use (xo.a triggers uu.m[id].a with rand when placed) which Rust generate_liquid_world does not simulate yet; sole 0,0 block diff remains extra yellow flower at local (8,72,12).
- Worldgen: wired rand into generate_liquid_world/generate_liquid and added liquid_update hook for xo.a placement path (Java: fd.a=true; uu.m[liquid].a(fd,x,y,z,rand); fd.a=false). om.a (flowing liquid) confirmed to use 1x nextInt(4) in its decay path (bytecode 289); Rust stub does not consume rand yet, so 0,0-1,1 post-populate bytes/RNG unchanged (1/84/1469/1269; -20/-4/+230/-4).
- 0,0 debug: with tree-order fix, main-rand populate sequence matches Java exactly for all 7647 calls; Java has 16 extra nextInt(4) calls at end (7663) consistent with om.a spring updates. Rust 0,0 had 0 successful liquid-spring placements (condition never met) so om.a hook would not fire; indicates world-state differs at spring checks (generator shape/placement), not only RNG. Yellow-flower diff at (8,72,12): Rust attempts placement with cur=0 below=2 ok=true under same RNG prefix; Java final remains air (needs canStay/light/order investigation).
- 0,0 flower investigation (Java harness, seed 3365863294776449022 chunk 0,0): fd.l(8,72,12)=false, fd.m=0, but lm.c(8,72,12)=true and chunk heightmap h[200]=0; Java canSeeSky disagreement explains why Java did not place yellow flower while Rust (block-scan can_see_sky=true) did. Treat as comparison-state/heightmap artifact to resolve, not confirmed yf.a RNG/order mismatch. Client: added rough gravity/collision step in minifb loop (not Beta-accurate).
- om.a scaffold: added liquid_material/liquid_level_h/liquid_update structure (no rand consumption; i6/i7 mapped minimally) to avoid wrong RNG. Heightmap-recalc comparison (seed 3365863294776449022, 0,0-1,1, SCS+recalc_heightmap) unchanged: diffs 1/84/1469/1269, RNG -20/-4/+230/-4.
- om.a partial mapping: liquid_update now reads real block meta for h(), computes i6/i7/i9/i10/f-style neighbor mins and consumes rand.nextInt(4) only on mapped lava branch (i6>0 && lava && i10 in (i6,8) && rand!=0). Added World::get_block_meta/set_block_meta. 0,0-1,1 post-populate unchanged (1/84/1469/1269; RNG 7647/5742/7763/6082). Debug trace showed 0,0 Java extra 16 main-rand calls come from yf.a lava-spring loop lines 629-631, not om.a nextInt(4).
- Heightmap fix: Chunk.set_block_id now updates heightmap (Beta-like), recalc_heightmap_column scans to y>=0 and uses heightmap-blocking predicate; apply_raw_payload recalcs heightmap. 0,0-1,1 post-populate bytes/RNG unchanged (1/84/1469/1269; 7647/5742/7763/6082). 0,0 lava attempts (20) all fail xo.a condition in both Rust and Java post-state check (same coords/neighbor states), so 16-call delta remains unresolved; Java harness fd.l vs chunk.c inconsistency observed for (8,72,12).
