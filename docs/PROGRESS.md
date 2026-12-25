# Progress

**Date:** 2026-12-24. **State of:** the alpha `v0.1.0-alpha`, game code of `965d530`. Trust `git log` over this file.

The prototype of 2026-12-15 and 16 is gone. A swarm of agents rebuilt the game in parts, one branch each, and the parts are
joined on `main`: game core, client and server.

## Works

- Single player: world generation, saves, survival, mobs, redstone, the Nether, all screens, sound. `melon-client` plays it.
- 554 of the 583 classes that matter are ported, 22 differ on purpose, 7 have small gaps, none is missing (`docs/SWARM_AUDIT.md`, fifth audit, at `965d530`).
- Multiplayer: `melon-server` runs the same game core as single player, pistons, fire, TNT and the Nether included. The jar's
  own client classes and our client play on it (`tools/test_server_session_parity.py`, `crates/server/tests/client_session.rs`).
- Whole games against the real jar are part of the harnesses, with quits and reloads.

## Open

- **The live client.** `tools/test_live_parity.py` plays whole games through mouse and keyboard and compares what is drawn in
  every tick. 205 of 206 games are equal at `965d530`; `arrow-at-piston` differs. The cause (drawing resets the box that all
  pistons share) also moves players and items; the fix is on `swarm/piston-box`, for the version after the alpha.
- **Pictures.** `tools/visual_parity.py`: of 412 pictures 47 are equal, 364 have at most 0.1 % of their pixels clearly off, one has 0.11 %.
- **Gates P1 to P3** in `docs/ROADMAP.md` were never run on the new code.
- The rest: `docs/KNOWN_DIFFERENCES.md` and section 2 of `docs/SWARM_AUDIT.md`.

## Next

1. Join the fixes made after the alpha (pistons, multiplayer, texture packs, low memory, small gaps) and test them together.
2. Make the remaining pictures equal.
3. Then the additions that are not Beta: own assets (`swarm/own-assets`), the launcher, VR.

Notes on the prototype: `docs/history/`.
