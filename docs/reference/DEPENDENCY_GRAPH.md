# Dependency Graph (initial)

## Current state
No automated call graph yet (no decompiler/indexer integrated in-repo). This file records the planned approach and initial known structure.

## Known top-level structure (from jar)
- `net.minecraft.client.Minecraft` / `MinecraftApplet` - named client entry points.
- Default package - obfuscated core game classes (675).
- Bundled third-party audio libs: JOrbis/Jogg/Paulscode SoundSystem.

## Planned graph artifacts (local, generated)
- Class reference graph (which class refs which)
- Method signature index
- String/constant index
- Resource reference index

These will be generated under `docs/reference/index/` or `tools/reference/output/` and summarized here.

## Immediate dependency-aware investigation order (planned)
1. Entry points (`Minecraft`, applet) to identify boot/game-loop/world/render/audio hooks.
2. Core data types (NBT, packets, chunk/world, block/item IDs, entity base).
3. World generation and persistence.
4. Rendering and GUI.
5. Protocol/server.

This order will be revised based on actual extracted references.
