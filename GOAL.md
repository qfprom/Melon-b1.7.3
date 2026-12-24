# Melon b1.7.3: mission

An independently written Rust version of **Minecraft Java Edition Beta 1.7.3**: a client first, then a dedicated server.

**Target:** 1:1 parity with the real Beta 1.7.3 client, verified against the running game.
The Rust is our own, but its results must match: the same seed gives the same blocks, the same inputs give the same
ticks, and screens match pixel for pixel where the GPU allows. Record every remaining difference; never wave one through.

**Order:** fastest playable game, with the most accuracy that costs no extra time, then parity passes.

## Priorities when they conflict

1. The game runs and can be played.
2. Behavior the player notices (movement, mining, crafting, terrain character, mobs).
3. Work that needs few test cycles.
4. Exact parity.

## Scope

| Phase | Outcome |
|---|---|
| P1 Playable | Walk, mine, build, collect and save in a generated, textured world |
| P2 Survival | Crafting, furnaces, tools, light, day/night, fluids, health, first mobs, menus |
| P3 Breadth | Remaining blocks and mobs, redstone, pistons, weather, audio, Nether, multiplayer, dedicated server |
| P4 Parity | Measured passes on worldgen, physics, protocol, saves, visuals |

Chunk-level detail is in `docs/ROADMAP.md`.

## Constraints

- Offline first. Mojang authentication is deferred. Do not attempt to bypass it.
- Target Beta 1.7.3 only. No later-version mechanics or mobs.
- Reference jar details: `docs/REFERENCE_BUILD.md`. Inspect single classes as needed (`javap -c`).
- Do not copy or mechanically translate decompiled code. Do not commit or redistribute Mojang code or assets.
  Load textures, fonts, language files and sounds from the user's own install at runtime.
- Shared game rules live in `melon-core`, which has no window, graphics or audio dependencies.
- Do not reinitialize the repo, replace the remote, force-push or discard existing work.

## Done

Every screen and system in `docs/PARITY_LOOP.md` step 1 matches the real Beta 1.7.3 client when captured side by side, gates P1-P3 are run by the agent with capture evidence, and `docs/P4_PARITY_REPORT.md` lists only differences that could not be fixed after three attempts.
Agent rules and commit attribution: `CLAUDE.md`.
