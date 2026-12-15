# Testing Strategy

## Principles (from GOAL.md)
- Test in coherent batches, not after every tiny edit.
- Prefer deterministic/offline tests.
- Never claim parity without evidence.
- Keep evidence (command output, reports, fixtures) tied to commits.

## Levels
- **L1 Targeted:** unit tests for a specific module/behavior batch (`cargo test -p melon-core <name>` etc.).
- **L2 Subsystem integration:** subsystem milestone tests (world gen/chunk/io, movement, protocol encode/decode).
- **L3 Cross-system:** connected systems (world+lighting+meshing, physics+entities+net).
- **L4 Full regression:** major milestones / before completion; includes visual/parity suites.

## Current test commands
- `cargo check --workspace`
- `cargo test --workspace`

## Evidence to collect going forward
- Reference class/signature indexes under `docs/reference/index/`
- Deterministic fixtures for worldgen/protocol/physics
- PIL visual diff reports under `tests/visual/results/...`
- Local loopback server/client logs and packet traces
