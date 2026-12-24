# Roadmap

## Now (2026-12-24)

The chunks below were written for the first prototype, and the ticks are from it. The swarm has since rebuilt all of
C1 to C18 in new code, so take what is ported from `SWARM_AUDIT.md` and `port_ledger.tsv`. No gate has been run on the new
code. In this order:

- [ ] The merged core is verified and on `main`.
- [x] The server runs the real game core (`swarm/server-int` `9e85fe1`, merged). Two clients play on it, in
  `crates/server/tests/client_session.rs` and `tools/test_server_session_parity.py`.
- [ ] Whole games through mouse and keyboard are equal (`tools/test_live_parity.py`).
- [ ] The clearly different scenes of the picture comparison are fixed (`tools/visual_parity.py`, merged).
- [ ] The ranked gaps in section 2 of `SWARM_AUDIT.md` are closed.
- [ ] Gates P1, P2 and P3, then P4.

## Original plan (2026-12-16)

One chunk = one coherent commit (more if large). **Done** = the automated check. **User** = what a person looks at.

### P1 Playable

- [x] **C0 Setup.** Commit the new docs and `.claude/settings.json`. Add `[profile.dev.package."*"] opt-level = 3`
  and `[profile.dev.package.melon-core] opt-level = 2`.
  Done: `cargo check --workspace`; `git log -1` shows the trailer.
- [x] **C1 In-process game.** `melon-core::game::Game { world, player }` with `tick(input)` at 20 TPS.
  Client calls it directly; no socket or spawned server in singleplayer. Stream chunks around the player off the
  main thread. Generate through the existing shape, caves, surface and populate code **as is**.
  Add `melon-client --smoke N`: no window, scripted input, prints position and loaded chunks, exits.
  Done: smoke for 200 ticks exits cleanly.
- [x] **C2 Physics.** AABB collision, gravity, jump, sneak, sprint excluded (not in Beta). Constants from the jar.
  Done: tests for land on floor, stopped by wall, jump height.
- [x] **C3 Renderer.** Replace the raycaster with GPU chunk meshes (`wgpu` + `winit`): hidden-face culling,
  terrain atlas, depth, simple face shading, fog, crosshair. Read assets from the user's jar at runtime and
  delete the committed copies. Port the menu as textured quads.
  Done: mesher face-count tests; `--smoke` still passes. User: textures upright and correct, no holes, smooth movement.
- [x] **C4 Blocks.** One registry table for all Beta block IDs: name, hardness, textures, solid, opaque, drop.
  Targeting, timed breaking, placing, drops.
  Done: table tests for a few IDs; break and place through `Game`.
- [ ] **C5 Items.** Item entities, pickup, 36 slots, hotbar, inventory screen.
  Done: stack and pickup tests. User: clicks behave as expected.
- [x] **C6 Saves.** World select/create, seed, save and load with the existing NBT and region code.
  Done: save, reload, blocks and inventory equal.
- [ ] **GATE P1.** Full test suite, then user plays 10 minutes. Fix what blocks play before P2.

### P2 Survival

- [x] **C7 Crafting** 2x2 and 3x3, Beta recipes. **C8 Tools and furnace** (mining speeds, durability, smelting).
  Done: `craft_*` tests, `tool_durability`, `timed_breaking_breaks_block`, `smelts_iron`.
- [ ] **C9 Light** sky and block propagation, day/night. **C10 Fluids** water and lava updates.
- [x] **C11 Health** fall, drown, lava, death, respawn. **C12 Mobs** framework, pig and zombie, spawning, combat.
  Done: `fall_damage_and_respawn`, `drowning_reduces_health`, `zombie_attacks`, `spawn_and_basic_ai`. Lava damage unverified.
- [ ] **C13 Menus** pause, options, key bindings, chat.
- [ ] **GATE P2.** Full suite, then user plays a first night. This is the "mostly parity" core.

### P3 Breadth

- [ ] **C14** Remaining blocks, items, mobs. **C15** Redstone, pistons.
- [ ] **C16 Server and multiplayer.** `melon-server` wraps `Game`; packets map to its commands and events.
  Fix packet framing first.
- [ ] **C17** Weather, particles, audio. **C18** Nether.
- [ ] **GATE P3.** Full suite, two clients on loopback.

### P4 Parity passes

Each pass: measure, fix the biggest differences, record the rest. Order: worldgen populate, physics trajectories,
saves against the original game, protocol against the original client and server, visuals (PIL numbers only).

Changing worldgen changes terrain, so worlds made before P4 are disposable.
