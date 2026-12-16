# Decompilation / Analysis Notes

## 2026-12-15 - Initial inventory
- Reference jar: `b1.7.3` Prism library jar (SHA-256 in `docs/REFERENCE_BUILD.md`).
- Inventory extracted via Python `zipfile` (class/resource listing only). No decompiled source emitted.
- Result: 747 classes / 87 resources. 675 classes are obfuscated in default package.
- Named classes: `net.minecraft.client.Minecraft`, `net.minecraft.client.MinecraftApplet`, `net.minecraft.isom.IsomPreviewApplet`.

## Tooling status
- Local Java available (`openjdk 25.0.5`).
- No obvious CFR/Fernflower/JADX CLI on PATH.
- Python + Pillow available.

## 2026-12-15 - Signature/string index (no decompilation)
- Used JDK `javap` (Temurin 25.0.5) for named-class signature extraction and a small Python constant-pool UTF8 scanner for string seeds.
- Generated artifacts:
  - `docs/reference/index/signatures/net.minecraft.client.Minecraft.txt`
  - `docs/reference/index/signatures/net.minecraft.client.MinecraftApplet.txt`
  - `docs/reference/index/signatures/net.minecraft.isom.IsomPreviewApplet.txt`
  - `docs/reference/index/string_index.json` (177 classes with interesting strings)
  - `docs/reference/index/mapping_seeds.json`
  - `tools/reference/extract_signatures.py` (reproducible generator)
- Observation (signature-level, not full behavior mapping):
  - `net.minecraft.client.Minecraft` is an abstract class implementing `Runnable` with fields/methods indicating game loop (`run`, `k`/tick-like methods), world/player/session/screen/render references (`fd` world, `dc` player-like, `da` screen, `gr` render global, `px` settings, `dn` session), and `main(String[])`.
  - This confirms it as a primary client entry/orchestration mapping target.

## Next analysis step
- Expand signature indexing to candidate classes referenced by Minecraft fields (e.g. `fd`, `dc`, `da`, `gr`, `px`, `dn`, `ob`, `ji`) and to classes surfaced by string seeds (Packet/NBT/World/Chunk/Entity).
- Identify packet/NBT/world/chunk class candidates by method signatures/constants and record mappings.
- Keep decompiled outputs outside git-tracked source (temp or ignored output folder).

## Rule from 2026-12-16
- Inspect one class at a time, only for the current chunk. Record constants and behavior, not code.
