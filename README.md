# Melon b1.7.3

<p align="center">
  <img src="assets/branding/melon.webp" alt="Melon logo" width="268" height="268" />
</p>

**Melon b1.7.3** is an in-progress, independently authored Rust reimplementation of **Minecraft Java Edition Beta 1.7.3**.

## Mission

- Reproduce Minecraft Java Edition Beta 1.7.3 as faithfully as possible (client + dedicated server).
- Use the local Beta 1.7.3 reference installation as a structured technical/behavioral reference.
- Preserve historical behavior/quirks where they matter for parity.
- Work offline-first (no Mojang auth/services required for core dev/test).

## Status

**Early M0/M1 foundation.** The repository currently contains mission/docs scaffolding and an initial Rust workspace skeleton. No gameplay parity is claimed yet.

See:
- `GOAL.md` (mission contract)
- `docs/INDEX.md`
- `docs/PROGRESS.md`
- `docs/PARITY_STATUS.md`
- `docs/REFERENCE_BUILD.md`

## Repository layout

- `crates/core/` - shared headless game/simulation core (WIP)
- `crates/client/` - client binary (WIP)
- `crates/server/` - dedicated server binary (WIP)
- `docs/` - architecture, reference notes, parity tracking, experiments
- `assets/branding/` - project branding (melon logo)
- `tools/` - reference/visual comparison tooling (WIP)

## Build (Rust)

Requires the Rust toolchain (workspace targets stable-compatible Rust; dev machine has nightly installed).

```powershell
cargo check --workspace
cargo test --workspace
```

## Reference

The reference is the locally installed Prism Launcher Beta 1.7.3 client JAR (see `docs/REFERENCE_BUILD.md` for exact path/hash). Decompiled/reference outputs are kept separate and are not committed as project source.

## License / legal notes

This project is an independent reimplementation. Do not redistribute Mojang/Microsoft game binaries or decompiled proprietary source/assets. The Melon logo is used as provided in `assets/branding/melon.webp`.
