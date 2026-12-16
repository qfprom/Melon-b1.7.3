# Reference Build

[REPORTED] Recorded by the previous agent on 2026-12-15; not rechecked.

## Target
- **Game:** Minecraft Java Edition **Beta 1.7.3** (client reference)
- **Verification date:** 2026-12-15
- **Launcher:** Prism Launcher (portable/user install) at `C:\Users\liqui\AppData\Roaming\PrismLauncher`

## Selected Prism instance (correct target)
- **Instance name:** `b1.7.3`
- **Instance path:** `C:\Users\liqui\AppData\Roaming\PrismLauncher\instances\b1.7.3`
- **Instance config:** `instance.cfg` (contains name/icon/java path/memory settings; not committed)
- **mmc-pack.json components:**
  - `net.minecraft` version `b1.7.3` (important)
  - `org.lwjgl` version `2.9.4-nightly-20150209` (dependency)

## Reference client JAR (primary)
- **Path:** `C:\Users\liqui\AppData\Roaming\PrismLauncher\libraries\com\mojang\minecraft\b1.7.3\minecraft-b1.7.3-client.jar`
- **Size:** 1,465,375 bytes
- **SHA-256:** `AF1FA04B8006D3EF78C7E24F8DE4AA56F439A74D7F314827529062D5BAB6DB4C`
- **Jar entry counts (quick inventory):** 834 entries total / 747 `.class` files / 87 non-class resources
- **Manifest:** `META-INF/MANIFEST.MF` present (also MOJANG_C.SF/DSA). Manifest contains per-class SHA1 digests (obfuscated class names).

## Package/class shape (from jar inventory)
- Default package (obfuscated Minecraft classes): 675 classes
- `com.jcraft.jorbis`: 38
- `paulscode.sound`: 21
- `com.jcraft.jogg`: 5
- `paulscode.sound.libraries`: 3
- `net.minecraft.client`: 2 (`Minecraft`, `MinecraftApplet`)
- `paulscode.sound.codecs`: 2
- `net.minecraft.isom`: 1

(See `docs/reference/index/class_inventory.json` and `docs/reference/CLASS_INVENTORY.md`.)

## Non-target instance (do NOT use as Beta 1.7.3 reference)
- Prism instance `1.7.3` (`C:\Users\liqui\AppData\Roaming\PrismLauncher\instances\1.7.3`) has `net.minecraft` version `1.7.3` in `mmc-pack.json` (release 1.7.3), not Beta 1.7.3.

## Assets/resources observed
- The `b1.7.3` instance contains a `minecraft/resources/` directory with sound/music/font/lang/texture-related files (e.g. `terrain.png` exists inside jar; resources folder also contains sounds/music). Full asset inventory to be built in `docs/ASSET_INVENTORY.md`.

## Local toolchain observed
- Rust: `rustc 1.102.0-nightly (6c709eb42 2026-11-25)` / `cargo 1.102.0-nightly (ae8f06eb4 2026-11-21)`
- Java: `openjdk 25.0.5` (Temurin)
- Python: `3.12.10` with Pillow available (`PIL OK`)

## Notes / limitations
- No Mojang auth available; online login is deferred (see GOAL.md / COMPATIBILITY.md).
- Decompiled outputs, if generated, must be kept separate and not committed as project source.
