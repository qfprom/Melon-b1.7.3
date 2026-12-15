# Class Mapping (Beta 1.7.3 -> Rust)

This is the authoritative mapping ledger from reference classes to Rust modules/types.

## Status legend
`NOT REVIEWED`, `INDEXED`, `INVESTIGATING`, `SPECIFIED`, `IMPLEMENTING`, `IMPLEMENTED`, `TESTING`, `VERIFIED`, `BLOCKED`, `NOT APPLICABLE`

## Current state (2026-12-15)
- **Inventory:** complete for the reference client JAR (747 classes). See `CLASS_INVENTORY.md`.
- **Mappings:** none implemented/verified yet (signature-level indexing started).
- **Priority next:** expand from `Minecraft` field types (`fd`,`dc`,`da`,`gr`,`px`,`dn`,`ob`,`ji`,`ls`,`mk`,`gs`,`nb`, etc.) and string-seeded candidates to identify world/chunk/entity/packet/NBT classes.

## Mapping table (initial seed)

| Reference class | Role (hypothesis/evidence) | Rust destination | Status | Evidence / notes |
|---|---|---|---|---|
| `net.minecraft.client.Minecraft` | Client entry/game loop owner (name+signature evidence) | `crates/client` (TBD) | INVESTIGATING | `javap` shows abstract Runnable with `main`, `run`, tick/render/input methods, world/player/screen/settings/session fields; behavior not mapped yet |
| `net.minecraft.client.MinecraftApplet` | Applet launcher wrapper (name+signature evidence) | N/A or `crates/client` compat stub (TBD) | INDEXED | Signature extracted; low priority for desktop Rust port |
| `net.minecraft.isom.IsomPreviewApplet` | Isometric preview (name+signature evidence) | TBD | INDEXED | Signature extracted; low priority |
| `com.jcraft.*` / `paulscode.sound.*` | Bundled audio libs | Replace with Rust audio stack (TBD) | NOT APPLICABLE (direct port) | Keep behavioral parity for sound outcomes; do not port libs line-by-line |

## Default-package obfuscated classes
All 675 default-package classes are currently **NOT REVIEWED**. They will be mapped in dependency-aware batches. The mapping table will be expanded as classes are identified (by signatures, constants, string refs, usage).

## Signature-derived seed notes (2026-12-15)

From `net.minecraft.client.Minecraft` (javap, private):
- `public abstract class net.minecraft.client.Minecraft implements java.lang.Runnable`
- Has `main(String[])`, `run()`, display/init/tick methods (`a()`, `e()`, `k()`, `j()` etc.), and world-load methods (`a(fd, String, gs)`, `a(fd)`, `a(fd, String)`).
- Field-type candidates worth chasing next: `fd` (world-like), `dc` (player/entity-like), `da` (screen/gui), `gr` (render global), `px` (game settings), `dn` (session), `ob` (timer), `ji` (texture/render engine), `ls` (player controller), `mk` (font renderer), `cz`/`nb` (minecraft dir/data), `gs` (world metadata/progress).

These are hypotheses from signatures/naming context only; they must be confirmed before being marked DOCUMENTED/VERIFIED.
