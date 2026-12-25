# Progress

**Date:** 2026-12-24. **State of:** `swarm/client-int` with `swarm/core-next` `54ab811` merged. Trust `git log` over this file.

The prototype of 2026-12-15 and 16 is gone. A swarm of agents rebuilt the game in parts, one branch each, and the parts are
now joined on `swarm/client-int`: game core, client and server.

## Works

- Single player: world generation, saves, survival, mobs, redstone, the Nether, all screens, sound. `melon-client` plays it.
- 520 of the 583 classes that matter are ported, 15 differ on purpose, 48 have gaps, none is missing (`docs/SWARM_AUDIT.md`, fourth audit: every class read against the jar). <!-- refresh -->
- Multiplayer: `melon-server` runs the same game core as single player, pistons, fire, TNT and the Nether included. The jar's
  own client classes and our client play on it (`tools/test_server_session_parity.py`, `crates/server/tests/client_session.rs`).
- Whole games against the real jar are part of the harnesses, with quits and reloads.

## Open

- **The live client.** `tools/test_live_parity.py` plays whole games through mouse and keyboard and compares what is drawn in
  every tick. 172 of 172 games are equal at `eb4b3d3`, but its two
  portal games never travelled: `portal.travel` is not played in single player (open in main, fix goes into round 3). <!-- refresh: both lines above -->
- **Pictures.** `tools/visual_parity.py` compares pixels. A few scenes are clearly off.
- **Gates P1 to P3** in `docs/ROADMAP.md` were never run on the new code.
- The rest: `docs/KNOWN_DIFFERENCES.md` and section 2 of `docs/SWARM_AUDIT.md`.

## Next

1. Verify the merged core, then bring it to `main`.
2. Make the remaining live games and pictures equal.
3. Close the ranked gaps of the audit, those a player notices first.

Notes on the prototype: `docs/history/`.
