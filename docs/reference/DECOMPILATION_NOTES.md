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

## Next analysis step
- Locate or install/use a local decompiler/indexer already present on disk (search common locations) OR use `javap` for signature indexing as a no-network fallback.
- Generate a signature/string-constant index for default-package classes to start identifying core types (packets, NBT, world/chunk, entities).
- Keep decompiled outputs outside git-tracked source (temp or ignored output folder).
