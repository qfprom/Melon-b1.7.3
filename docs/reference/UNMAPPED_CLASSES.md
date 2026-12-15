# Unmapped Classes

## Summary (2026-12-15)
- Total classes in reference jar: 747
- Mapped/verified: 0
- Indexed only: 3 named Minecraft classes
- Not reviewed: 675 default-package classes + bundled audio library classes (treat as not-applicable for direct port unless needed)

## Not reviewed (default package)
All default-package obfuscated classes are not reviewed yet. See `CLASS_INVENTORY.md` for the full list.

## Bundled libraries (likely not directly ported)
- `com.jcraft.jogg.*` (5)
- `com.jcraft.jorbis.*` (38)
- `paulscode.sound.*` (26)

These will be marked `NOT APPLICABLE (direct port)` once audio behavior mapping is documented, unless a specific compatibility reason requires closer inspection.
