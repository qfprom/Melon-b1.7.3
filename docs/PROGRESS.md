# Progress

**Date:** 2026-12-24. **State of:** `swarm/core-int` at `af24d5a`. Trust `git log` over this file.

The prototype of 2026-12-15 and 16 is gone. A swarm of agents rebuilt the game in parts, one branch each, and the parts are
now joined on `swarm/core-int`: game core, client and server.

## Works

- Single player: world generation, saves, survival, mobs, redstone, the Nether, all screens, sound. `melon-client` plays it.
- 551 of the 583 classes that matter are ported, 23 partly, 9 are missing (`docs/SWARM_AUDIT.md`, checked at `6240dc7`).
- Whole games against the real jar are part of the harnesses, with quits and reloads.

## Open

- **Server.** The one at `af24d5a` still has its own small block and item rules. `swarm/server-int` runs the real `World`
  and is not merged.
- **The live client.** `tools/test_live_parity.py` plays whole games through mouse and keyboard and compares what is drawn in
  every tick. Most of its games still differ somewhere.
- **Pictures.** `tools/visual_parity.py` (`swarm/capture`, not merged) compares pixels. A few scenes are clearly off.
- **Gates P1 to P3** in `docs/ROADMAP.md` were never run on the new code.
- The rest: `docs/KNOWN_DIFFERENCES.md` and section 2 of `docs/SWARM_AUDIT.md`.

## Next

1. Verify the merged core, then bring `swarm/core-int` to `main`.
2. Merge `swarm/server-int`, `swarm/live-harness`, `swarm/capture` and `swarm/pixels`.
3. Close the ranked gaps of the audit, those a player notices first.

Notes on the prototype: `docs/history/`.
