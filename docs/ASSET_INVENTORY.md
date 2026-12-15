# Asset Inventory

## Branding (project-owned)
- `assets/branding/melon.webp` - copied from `C:\Users\liqui\Downloads\268-3894470203.webp` (WebP, 268x268, RGBA, 20466 bytes). Original not modified.

## Reference jar resources (Beta 1.7.3 client jar)
The reference jar contains 87 non-class resources (fonts, GUI textures, terrain/particles, mob/item textures, lang, etc.). A full extracted list will be generated into `docs/reference/index/` and summarized here.

Known examples observed in jar manifest/resources:
- `terrain.png`, `particles.png`, `gui/*.png`, `mob/*.png`, `item/*.png`, `font/default.png`, `lang/stats_US.lang`, `title/splashes.txt`, etc.

## Reference instance resources
Prism instance `b1.7.3` also has `minecraft/resources/` (sound/music/newmusic/newsound/streaming etc.). These are local reference assets; do not copy into git unless necessary and permitted.

## Policy
- Do not commit extracted proprietary Mojang assets en masse.
- Record paths/hashes/counts and keep small, justified derived metadata only.
