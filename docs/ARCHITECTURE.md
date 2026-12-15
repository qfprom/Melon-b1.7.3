# Architecture (M0 draft)

## Goals
- Independent Rust implementation (no line-by-line Java translation).
- Clear separation: **shared simulation core** vs **client** vs **dedicated server**.
- Server is headless (no graphics/audio/window dependencies).
- Offline-first; local loopback networking for multiplayer tests.

## Workspace (initial)

Cargo workspace members:
- `crates/core` (`melon-core`) - shared, headless simulation/data types. Owns deterministic game logic, IDs/registries, world/chunk data models, serialization formats, protocol types (to be split later if needed).
- `crates/client` (`melon-client`) - client executable. Will own window/input/render/audio/UI and local singleplayer integration.
- `crates/server` (`melon-server`) - dedicated server executable. Will own headless runtime, config, networking, console/logging, world hosting.

Planned (when justified by real code): `crates/protocol`, `crates/world`, `crates/render`, etc. Avoid premature crate explosion.

## Boundaries / rules
- `melon-core` MUST NOT depend on rendering/window/audio crates.
- `melon-server` MUST NOT initialize graphics.
- Client/server gameplay rules should live in `melon-core` (or shared crates) to avoid drift.
- Reference-driven mapping: keep a class-to-Rust mapping in docs; Rust types may be idiomatic rather than 1:1.

## Current state (2026-12-15)
- Workspace skeleton compiles (`cargo test --workspace` passes).
- `melon-core` contains bootstrap primitives: version/constants, errors, logging, server properties parse/load, fixed 20-TPS tick clock.
- `melon-server` runs a headless bounded tick loop (`--ticks`) and creates default `server.properties`.
- Reference index artifacts exist for named Minecraft entry classes and string seeds (`docs/reference/index/*`).
- No gameplay/rendering/networking/parity implemented yet.
