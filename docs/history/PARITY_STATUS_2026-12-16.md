# Parity status

> Old. It describes the first prototype, which was replaced on 2026-12-24. Current state: [`docs/PROGRESS.md`](../PROGRESS.md).

Levels: `none`, `partial`, `playable`, `verified`. `verified` needs evidence against the reference.
[REPORTED] means claimed by the previous agent and not checked.

| Area | Level | Note |
|---|---|---|
| Terrain shape, caves, surface | partial | [REPORTED] byte-identical on sampled chunks |
| Populate | partial | [REPORTED] large multi-chunk differences |
| Chunks, NBT, region | partial | [REPORTED] tests pass |
| Protocol, server | partial | handshake, login, chunks only |
| Rendering, GUI | partial | flat colors, main menu |
| Physics, block interaction | partial | point collision, client-only edits |
| Lighting | partial | basic skylight only |
| Items, crafting, entities, fluids, redstone, pistons, audio, weather | none | |
