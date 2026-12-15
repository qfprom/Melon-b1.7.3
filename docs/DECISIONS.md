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
