# Known differences

Format: area, what differs, how noticeable, phase to fix.

| Area | Difference | Noticeable | Fix |
|---|---|---|---|
| Populate | RNG order and placement differ [REPORTED] | low | P4 |
| Big oak | shape and placement approximate [REPORTED] | low | P4 |
| Liquid springs | flowing-liquid update is stubbed [REPORTED] | low | C10 |
| Lighting | basic skylight, no propagation | high | C9 |
| Auth | no Mojang authentication | offline only | deferred |

## Title menu (C13)
- No random splash text ("100% pure!" etc.). Beta reads splashes from the jar; not wired yet.
- No "Copyright Mojang AB" line bottom-right.
- Multiplayer, Mods and Texture Packs, Options... are drawn but do nothing.
- Button labels use the default font at a fixed scale, not Beta's GUI scale.

## Fluids (C10)
- Water reach 7, lava reach 3, delays 5 and 30 ticks are from memory of Beta, not yet measured against the jar.
- Falling fluid does not spread sideways at its landing cell; water and lava meeting becomes cobblestone for both kinds.
