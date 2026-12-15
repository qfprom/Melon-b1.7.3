# Class Mapping (Beta 1.7.3 -> Rust)

This is the authoritative mapping ledger from reference classes to Rust modules/types.

## Status legend
`NOT REVIEWED`, `INDEXED`, `INVESTIGATING`, `SPECIFIED`, `IMPLEMENTING`, `IMPLEMENTED`, `TESTING`, `VERIFIED`, `BLOCKED`, `NOT APPLICABLE`

## Current state (2026-12-15)
- **Inventory:** complete for the reference client JAR (747 classes). See `CLASS_INVENTORY.md`.
- **Mappings:** none implemented/verified yet.
- **Priority next:** identify/map entry points and foundational data/model classes (`net.minecraft.client.Minecraft`, world/chunk/block/item/entity/protocol classes) via decompilation/indexing.

## Mapping table (initial seed)

| Reference class | Role (hypothesis/evidence) | Rust destination | Status | Evidence / notes |
|---|---|---|---|---|
| `net.minecraft.client.Minecraft` | Client entry/game loop owner (name evidence) | `crates/client` (TBD) | INDEXED | Present in jar; not decompiled/mapped yet |
| `net.minecraft.client.MinecraftApplet` | Applet launcher wrapper (name evidence) | N/A or `crates/client` compat stub (TBD) | INDEXED | Applet path likely low priority for desktop Rust port |
| `net.minecraft.isom.IsomPreviewApplet` | Isometric preview (name evidence) | TBD | INDEXED | Low priority |
| `com.jcraft.*` / `paulscode.sound.*` | Bundled audio libs | Replace with Rust audio stack (TBD) | NOT APPLICABLE (direct port) | Keep behavioral parity for sound outcomes; do not port libs line-by-line |

## Default-package obfuscated classes
All 675 default-package classes are currently **NOT REVIEWED**. They will be mapped in dependency-aware batches. The mapping table will be expanded as classes are identified (by signatures, constants, string refs, usage).
