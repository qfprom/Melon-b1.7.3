# Swarm audit

Fifth audit, 2026-12-24, on `965d530`, the commit of the public alpha. The 48 rows and 25 items that the fourth audit left open were gone through
again. **Everything here comes from reading** our code, the decompiled classes and the jar's bytecode. Nothing was built and no harness ran for it. A row
counts as ported only where the fix was seen in the code; commit messages did not count.

Per-class detail: `docs/port_ledger.tsv`. Accepted differences: `docs/KNOWN_DIFFERENCES.md`. Rules that exist twice:
`docs/DUPLICATED_RULES.md`. The fourth audit, which read every ported row against the jar once, is this file at `919edf5`. The other rows were not read again.

## 1. Ledger

| Owner | ported | deliberate | partial | missing | n/a |
|---|---:|---:|---:|---:|---:|
| app | 15 | 2 | 1 | 0 | 8 |
| blocks | 67 | 1 | 0 | 0 | 0 |
| circuits | 16 | 1 | 0 | 0 | 0 |
| dimensions | 12 | 0 | 0 | 0 | 2 |
| gui | 49 | 0 | 0 | 0 | 5 |
| items | 88 | 1 | 2 | 0 | 4 |
| mobs | 26 | 1 | 0 | 0 | 0 |
| models | 49 | 1 | 0 | 0 | 0 |
| network | 68 | 3 | 0 | 0 | 6 |
| objects | 14 | 0 | 1 | 0 | 0 |
| player | 13 | 0 | 1 | 0 | 2 |
| render | 24 | 2 | 0 | 0 | 2 |
| saves | 29 | 1 | 0 | 0 | 0 |
| unowned | 40 | 9 | 2 | 0 | 58 |
| world | 12 | 0 | 0 | 0 | 6 |
| worldgen | 32 | 0 | 0 | 0 | 2 |
| **Total** | **554** | **22** | **7** | **0** | **95** |

- **ported**: reading found no gap that a player can meet, and the running game reaches the code. A note that starts with "Trivial" names a difference that
  needs an edited world, or has no visible effect.
- **deliberate**: differs on purpose. The note names the entry in `KNOWN_DIFFERENCES.md`. Everything else in the class is ported.
- **partial**: open. The note names the item in section 2. **missing**: nothing usable.
- **n/a**: unused in the jar, applet code, Java plumbing, the bundled Argo JSON library, the unreachable Sky dimension.
- The harness column is assigned by module. It says that the harness runs this code, not that it covers every branch.

Of the 48 rows, 34 are now ported, 7 deliberate and 7 still open.

## 2. Open items

Paths without a folder are below `crates/core/src/`; `client/` means `crates/client/src/`, `server/` means `crates/server/src/`.

1. **Arrows at a moving piston** (`sl`). Once a moving piston has been drawn, Beta pushes arrows stuck in it further than we do, by up to 1.375 blocks; dropped items and the player as well. In Beta, drawing it
   changes the box that all pistons share. Described in `KNOWN_DIFFERENCES.md`, section 2, but not settled. Game `arrow-at-piston`.
   The box of a piston that is out is fixed: `8e996db`, `entity/objects/geom.rs`.
2. **The cast of a fishing rod on our own server** (`cs`). Other players do not see the arm swing. The client reports the swing since `38b9182`, but using the rod has
   already set `swinging` on the server, so the packet that follows tells nobody (`server/session.rs:133`).
3. **Pictures in other formats** (`vp`). A texture pack with JPEG, GIF or BMP content in a file named `.png` works in Beta. Ours reads PNG only and takes the picture
   from the jar (`client/render/jar.rs:126`).
4. **The program around the game** (`Minecraft`). None of these is in `KNOWN_DIFFERENCES.md`.
   - Out of memory: Beta shows a screen and goes on, Melon ends without saving.
   - Joined, Beta shows "Respawning" for a moment after a death or a journey. Ours does not (`client/play/remote.rs:375`).
   - Closing the window while a world loads: Beta may write a `level.dat` without the player, Melon leaves the file alone.
   - Extra arguments on the command line are refused (`client/main.rs:117`).
   - Off Windows, the jar and the sounds are found only through the environment or options, times are in UTC, and macOS gets `xdg-open` (`client/host.rs:201`).
5. **Joined, the pockets after a death status** (`gs`). Status 3 for the player himself empties them in the world, but the client's copy of the inventory stays full
   and fills them again (`client/play/remote.rs`, `receive_inventory`). As far as we know the original server never sends it to the player concerned.
6. **Joined, "Items Dropped"** (`jl`) is 1 to 5 too low when the player dies with stacks on the cursor or in his own grid. Only his pockets and window clicks count
   (`client/play/remote.rs:887`).
7. **The mob in a spawner** (`ag`) has no shadow, and no number with F3 (`client/entity_render/tiles.rs:68`).

Without a row of its own: two sound files with the same relative name in `sound` and `newsound` share one buffer in Beta (`yo`, trivial). The 16 pairs on this PC are equal.

## 3. Closed since the fourth audit

The numbers are those of the fourth audit. Each fix was seen at the place named.

| Item | Rows | Fix |
|---:|---|---|
| 1 | `dk` | Meshes for an older grid are dropped: `client/render/chunks.rs`, `accept` (`3f49537`) |
| 2 | `mm`, `nb` | Number 0 is kept: `world/entities.rs`, `spawn_numbered` (`a52749c`). The player's own number is skipped: `net/client.rs`, `receive_entity` |
| 3 | `jq`, `pc`, `vo`, `ve`, `ak` | `World::look` loads the chunks it reads, in all files of `block/` concerned (`e7145bb`). Sides 6 and 7 do nothing (`66f82d0`) |
| 4 | `fj`, `qj`, `rj`, `as`, `ld`, `lm`, `cj` | `1f8d411`, `0a2857f`, `a166712`, `6e519f9`, `8141b9a`. Chunks moved by hand keep their chests: `save/chunk.rs` (`65d0fee`) |
| 5 | `gv`, `sn` | Riders sit: `client/figures.rs:156` (`5091477`) |
| 6 | `nb` | Events are split at a change of world (`3a608f9`), getting on and off keeps its place (`12f0469`): `client/play/remote.rs`, `talk`, `hear` |
| 7 | `cs` | The client reports the swing (`38b9182`). The rest is item 2 above |
| 8 | `os`, `xk` | The strength is that of the block before the click: `digging.rs`, `start` (`3907e3a`) |
| 9 | `lx` | `entity/objects/hook.rs`, `wind_in` (`f4cef0d`) |
| 10 | `id` | The inventory opens over a covered window: `net/client.rs` (`23b204e`) |
| 11 | `rw`, `ow`, `fd` | `world/entities.rs`, `want_tile_entity` (`3c7b297`) |
| 12 | `pf` | `net/connection.rs`, `linger` (`38d693c`) |
| 13 | `om` | `world/ticks.rs`, `schedule_tick` (`20ebd0a`) |
| 14 | `ra` | `client/entity_render/hand.rs`, `bare_arm` (`d4ae420`) |
| 15 | `gs`, `ix`, `jl` | Window of the dead (`62c6f39`), pop counter in the stack (`7ad9fc7`), the tick before a journey (`3a608f9`). The rest is items 5 and 6 above |
| 16 | `hc`, `hr` | `world/provider.rs`, `read_map` (`66edfc4`); `client/audio/pool.rs` (`8765e69`) |
| 17 | `fd` | `world.rs:220`, `save/live.rs:188` (`637b8d6`) |
| 18 | `fj`, `jk`, `mg`, `rq`, `Minecraft` | `36dfdb4`, `5c71f7b`, `426220f`, `6f18ac7`, `9e2cd5b` |
| 19 | `vp`, `ik` | Grey pictures and `pack.txt` as in Java 8 (`59d5d05`). The rest is item 3 above |
| 20 | `sl`, `ii`, `ag` | `ii` is deliberate. The rest is items 1 and 7 above |
| 21 | `wr`, `tm`, `nb`, `xk`, `jc`, `md`, `xw` | `b991888`, `c666bd0`, `4823335`, `b813507`, `10c9041`, `00de960`, `672aa6a`, `d67b590`. Rest of `nb`: `2bc0796`, `4085380`, `a7a82b1` |
| 22 | `oo` | The grid drops twice, as in Beta: `entity/using.rs`, `portal_shuts_window` (`b128ea7`) |
| 23, 24 | `Minecraft`, `yo` | Open, see section 2 |
| 25 | `uu` | `client/entity_render/item.rs` (`b81a18f`) |

Deliberate since this audit, each with its entry in `KNOWN_DIFFERENCES.md`: `jq` (a side of a piston that does not exist), `nb` (no login, the player's own number,
a second login), `ld` (a chunk moved by hand),
`rw` and `ow` (a block without its tile entity), `ik` (a pack that changes on the disk), `ii` (a mob whose target's chunk is unloaded, on a server).

## 4. Limits of the reading

- Only the open rows were read again. Changes since the fourth audit to other classes were not compared with the jar.
- Most rows rest on one reader. The third audit found 13 % of a sample marked too well, and one reading does not find everything.
- `Minecraft` was read completely, but compared for single player only. For a server, `client/play/remote.rs` was compared with `nb` and `mm`.
- Audio: the use of the sound library was compared with its bytecode. Panning, resampling and clipping rest on the mix harness and general knowledge of OpenAL. The
  `.mus` codec and the ogg decoder were not read. The live path through the worker thread and the sound card has no harness.
- `client/entity_render/tables.rs` and `client/gui/tables.rs` were compared with the Java text by separate scripts: all entries agree for damage 0 to 15.
  The generator of `gui/tables.rs` has a `--check` since `0e16f58`.
- Compared by reading, not by script: materials, tick rates, fire chances, push behaviour and slipperiness in `block/registry.rs`, and dig speeds and harvest rules in
  `item/registry.rs`.
- `net/region.rs` and `net/adapter.rs` were read only in part against `fd`.

Doubts, not settled:

- Deleting a world stops at the first locked file; Beta goes on with the others.
- Mouse look uses raw motion. Whether Beta's LWJGL includes the pointer speed of Windows is not in the jar.
- The order within Java 8's tree buckets, for wire and explosions with many colliding cells.


## 5. Harnesses

- None ran for this audit. The last results are in `docs/PROGRESS.md` and the README.
- No check was found for items 2, 5 and 6: `crates/server/tests/client_session.rs` has two players but casts no rod, and `tools/test_remote_parity.py` sends no
  death status and does not count dropped items.
