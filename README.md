# Claude's plan

<p align="center">
  <img src="assets/branding/claudes-plan.gif" alt="Clawd in a hard hat hammering on the Claude's plan melon logo" width="300" height="355" />
</p>

Claude's plan is an in-progress, independently written Rust reimplementation of **Minecraft Java Edition Beta 1.7.3**.

**Goal:** a playable game soon, mostly faithful to Beta, with closer parity afterwards.

**Status (2026-12-16):** early. There is a connector client with a flat-colored software renderer, a minimal
offline server, and partial world generation. It is not yet a playable game.

## Build and run

```powershell
cargo build --workspace
cargo run -p melon-server -- --serve   # terminal 1
cargo run -p melon-client              # terminal 2
```

## Docs

`GOAL.md` (mission), `docs/ROADMAP.md` (plan), `docs/PROGRESS.md` (state), `CLAUDE.md` (agent rules).

## Legal

Independent reimplementation. Do not redistribute Mojang/Microsoft binaries, decompiled source or assets.
