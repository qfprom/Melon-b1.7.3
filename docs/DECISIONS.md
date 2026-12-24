# Decisions

## D-001 - Reference target is Prism `b1.7.3` (Beta 1.7.3) (2026-12-15)
- **Decision:** Use `C:\Users\liqui\AppData\Roaming\PrismLauncher\libraries\com\mojang\minecraft\b1.7.3\minecraft-b1.7.3-client.jar` as the primary reference client binary.
- **Rationale:** Prism instance `b1.7.3` (`mmc-pack.json`) resolves to `net.minecraft` version `b1.7.3` with LWJGL 2.9.4-nightly-20150209. The other instance named `1.7.3` resolves to `net.minecraft` version `1.7.3` (release), which is the wrong target.
- **Evidence:** `docs/REFERENCE_BUILD.md`.

## D-002 - Independent Rust reconstruction, not translation (2026-12-15)
- **Decision:** Do not line-copy/translate decompiled Java. Use decompilation/metadata only for structure/behavior reference; implement idiomatic Rust.
- **Rationale:** Required by GOAL.md; also keeps code maintainable and legally/architecturally clean.

## D-003 - Workspace split (core/client/server) (2026-12-15)
- **Decision:** Start with `melon-core`, `melon-client`, `melon-server`.
- **Rationale:** Enforces headless shared simulation boundary required for dedicated server and parity.

## D-004 - Offline-first, no auth blocker (2026-12-15)
- **Decision:** Local/offline paths are first-class; Mojang auth is deferred and isolated.
- **Rationale:** GOAL.md constraint; environment has no auth access.

## D-005 - Playable first, mostly parity (2026-12-16)
- Replaced by D-009.
- Parity work moves to P4. It was consuming the schedule before the game was playable.

## D-006 - In-process singleplayer (2026-12-16)
- Avoids writing a packet for every feature during P1 and P2. Commands and events keep multiplayer possible.

## D-007 - GPU chunk meshes replace the software raycaster (2026-12-16)
- The raycaster cannot reasonably reach textured, smooth play. Meshing is testable without seeing the screen.
- If `wgpu`/`winit` cannot be fetched, keep `minifb` with a multithreaded triangle rasterizer.

## D-008 - Test per chunk, user checks visuals (2026-12-16)
- See `TESTING_STRATEGY.md`.

## D-009 - Exact parity, our own additions behind `extras` (2026-12-24)
- The goal is exact parity with Beta 1.7.3, checked by running the real jar beside our code (`HARNESS_METHOD.md`).
- What Beta does not have goes behind the cargo feature `extras` of the client, which is off by default (`EXTRAS.md`).

## D-010 - The prototype was replaced (2026-12-24)
- Many agents rebuilt the game in parts, one branch each. The parts are joined on `swarm/core-int`.
- The notes about the prototype are in `history/`.
