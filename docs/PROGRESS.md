# Progress

## Overall status
- **Date:** 2026-12-15
- **Phase:** M0/M1 foundation bootstrap
- **Summary:** Reference Beta 1.7.3 jar located and inventoried; docs/workspace skeleton created; no gameplay features implemented yet.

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

## Build/test evidence (latest)
- `cargo check --workspace` - PASS (exit 0, 2026-12-15)
- `cargo test --workspace` - PASS (exit 0, 2026-12-15): melon-core 2 passed, 0 failed; client/server bin test targets 0 tests; doc-tests 0.

## Current blockers
- No local CFR/Fernflower/JADX CLI found on PATH; need to locate existing decompiler or use `javap`/bytecode tooling for signature indexing.
- Reference classes are mostly obfuscated (675 default package) and not yet mapped.

## Next exact action
1. Add a small local reference-index tool/script that uses `javap` (available via JDK?) / jar metadata to emit class signatures/constants/string refs for named/selected classes.
2. Identify `net.minecraft.client.Minecraft` responsibilities and map the startup/game-loop surface.
3. Start M1 core foundation: config/logging/tick loop/headless server main loop skeleton + tests.

