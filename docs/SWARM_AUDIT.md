# Swarm audit

Fourth audit, 2026-12-24, on `main` `6a5f6c9`. **Everything here comes from reading** the decompiled classes, the jar's bytecode and our code.
Nothing was built and no harness ran for it, so no finding was reproduced in a running game.

Per-class detail: `docs/port_ledger.tsv`. Accepted differences: `docs/KNOWN_DIFFERENCES.md`. Rules that exist twice:
`docs/DUPLICATED_RULES.md`. The third audit, with the sample and the fate of the second audit's rows, is this file at `eb46926`.

What was read: the 491 rows marked ported that the third audit had not read, by 25 readers, most rows by one of them. Three more read what those had left out. With the third audit's
sample, every ported row has now been read against the jar once. The places on our side of the heavier findings were checked a second time.
The limits are in section 3.

## 1. Ledger

| Owner | ported | deliberate | partial | missing | n/a |
|---|---:|---:|---:|---:|---:|
| app | 14 | 2 | 2 | 0 | 8 |
| blocks | 66 | 0 | 2 | 0 | 0 |
| circuits | 13 | 0 | 4 | 0 | 0 |
| dimensions | 11 | 0 | 1 | 0 | 2 |
| gui | 43 | 0 | 6 | 0 | 5 |
| items | 87 | 0 | 4 | 0 | 4 |
| mobs | 26 | 0 | 1 | 0 | 0 |
| models | 47 | 1 | 2 | 0 | 0 |
| network | 64 | 2 | 5 | 0 | 6 |
| objects | 13 | 0 | 2 | 0 | 0 |
| player | 10 | 0 | 4 | 0 | 2 |
| render | 22 | 2 | 2 | 0 | 2 |
| saves | 26 | 0 | 4 | 0 | 0 |
| unowned | 36 | 8 | 7 | 0 | 58 |
| world | 10 | 0 | 2 | 0 | 6 |
| worldgen | 32 | 0 | 0 | 0 | 2 |
| **Total** | **520** | **15** | **48** | **0** | **95** |

- **ported**: reading found no gap that a player can meet, and the running game reaches the code. A note that starts with "Trivial" names a difference that
  needs an edited world, or has no visible effect.
- **deliberate**: differs on purpose. The note names the entry in `KNOWN_DIFFERENCES.md`. Everything else in the class is ported.
- **partial**: open. The note names the item in section 2. **missing**: nothing usable.
- **n/a**: unused in the jar, applet code, Java plumbing, the bundled Argo JSON library, the unreachable Sky dimension.
- The harness column is assigned by module. It says that the harness runs this code, not that it covers every branch.

There are more open rows than in the third audit because more was read, not because anything got worse. Of its ten items, two are closed on `main`:
statistics without a GUID (`aabeedf`) and digging through a respawn (`ffa8e08`). Seven are fixed on a branch, see item 21. The tenth is item 22.

## 2. Open items

"Open" means not on `main` `6a5f6c9`. The branch beside an item is where it is being fixed; a commit there was read by its message only, and
the item closes when the branch is merged. Paths without a folder are below `crates/core/src/`; `client/` means `crates/client/src/`.

### Loses data, crashes, or cannot be played

1. **Terrain of the previous world stays on screen** (`dk`). `swarm/perf`, `3f49537`.
   `reset` in `client/render/chunks.rs:211` drops the sections but not the jobs under way. A late mesh is taken for the new section, and the right one is then
   refused as older. After opening a second world, a portal, or two quick changes of a graphics option.
2. **Entity numbers from a server** (`mm`, `nb`). `swarm/net-fixes`, `a52749c`, `5585628`.
   Number 0, which a Beta server gives to its first entity, is replaced (`world/entities.rs:43`). If that is the player, he cannot play. An entity with the
   player's own number replaces him, and the client panics; only a faulty server does that.
3. **Pistons and the edge of the loaded land** (`jq`, `pc`, `vo`, `ve`, `ak`; the blocks of `redstone.rs`, `attached.rs` and `doors.rs` are concerned too).
   - Missing chunks are read as air where Beta loads them, so a block may pop off or a piston may overwrite one. Rare. `swarm/fuzz`, `e7145bb`.
   - Packet 54 with facing 6 or 7 panics, in Beta too. `swarm/net-fixes`, `66f82d0`.
4. **Saves** (`fj`, `qj`, `rj`, `as`, `ld`, `lm`, `cj`). `swarm/save-hotfix`.
   - Create New World opens an existing world whose folder differs only by case or a dot at the end. `1f8d411`, `eb25dea`.
   - A region file that another program holds for a moment is written over later. `0a2857f`.
   - Damage behind the last tag loses a whole file. `a166712`, `3d4da49`. A wrong checksum of a chunk is another matter: in most cases Beta makes such a chunk
     anew too, as that agent measured.
   - An entity saved in the neighbouring chunk is lost on loading. `6e519f9`.
   - A failed rename turns statistics off, a failed write is not tried again, and an unknown number from a server spoils the file. `8141b9a`.
   - Not handled: a chunk or region file moved to another place by hand loses its contents (`save/live.rs:164`).

### A player notices it

5. **Riders on a server stand** in carts and boats and on pigs (`gv`, `sn`). `client/figures.rs:155` does not look at the riding flag. `swarm/net-fixes`.
6. **Joined, order of packets** (`nb`). `swarm/net-fixes`.
   - Entities that arrive in the tick of a dimension change lose metadata, equipment and speed: `meet` runs before `known.clear` (`client/play/remote.rs:325`, `:363`).
   - Getting off a vehicle overrides the position that the server sends after it (`:335`).
7. **The cast of a fishing rod is not reported to the server** (`cs`): `item/world_glue.rs:97`, `client/play/remote.rs:777`. `swarm/net-fixes`.
8. **The last bite of a cake also breaks the air and wears the tool** (`os`, `xk`): `digging.rs:95` reads the block after the click. `swarm/games-b`.
9. **A fish at a bobber that is already gone** is counted but not given (`lx`): `item/world_glue.rs:77`. `swarm/games-b`.
10. **Joined, a portal closes the screen but the window stays in front** (`id`): `client/play/remote.rs:865`. `swarm/net-fixes`.
11. **A container, sign or spawner without a tile entity never gets one** (`rw`, `ow`, `fd`): `world/provider.rs:128`. Edited or damaged saves. `swarm/games-b`.

The inventory hint on the death screen (`client/app.rs:1096`) is fixed on `swarm/gui`, `684e224`.

### Small

12. The last packets before leaving a server may be lost (`pf`, `nb`): `client/play/remote.rs:831`. Not settled. `swarm/net-fixes`.
13. Scheduled ticks pile up in a joined world (`om`): `world/ticks.rs:58`. Memory only. `swarm/games-b`.
14. Beta leaves the riding pose in the shared model, so the bare arm and the map arms stay tilted (`ra`): `client/entity_render/hand.rs`, `bare_arm`. Look at the
    real game before fixing. `swarm/gui`.
15. Death and counters (`gs`, `ix`, `jl`). `swarm/games-b`.
    - Death closes a window one tick early (`entity/using.rs:264`). On a server, the pockets fill again after the death status.
    - The pop counter of a slot stays when the slot empties (`item/inventory.rs:160`).
    - On a server, one tick of statistics is lost at a dimension change, and "items dropped" is 1 to 5 too low on some deaths.
16. Files (`hc`, `hr`). A damaged `map_N.dat` gets no empty map (`world/provider.rs:317`), `swarm/games-b`. A sound file named only by digits or a dot is
    registered (`client/audio/pool.rs:35`), so `music/.DS_Store` can take the turn of a song; no branch yet.
17. Darkness of the sky on entering a world while it rains, one tick (`fd`). Fixed on `swarm/client-round3`, `637b8d6`.
18. Menus (`fj`, `jk`, `mg`, `rq`, `Minecraft`). `swarm/gui`.
    - A seed in digits outside ASCII is hashed (`client/gui/screens/worlds.rs:192`). A missing world name is filled with the folder name (`:269`).
    - Dates always have the US form (`client/gui/lang.rs:197`).
    - New: keys pressed while a single player world loads act after entering, for example E or Esc (`client/app.rs`, `enter_world`). Beta drops them.
    - New: the logo at the start ignores the chosen texture pack (`client/main.rs:164`).
19. Texture packs (`vp`, `ik`). `swarm/gui`. 8 bit grey PNGs are probably darker than in Java (`client/render/jar.rs:123`; not measured), other image formats
    are not read, and `pack.txt` in Windows-1252 loses its colour signs. A pack changed on disk is loaded, which Beta fails to do.
20. An arrow at an extended piston uses the wrong box (`sl`, `entity/objects/geom.rs:20`). A mob forgets a target whose chunk unloads (`ii`). The mob in a spawner
    has no shadow or F3 number (`ag`).
21. **Fixed on `swarm/client-round3`, not on `main`** (`wr`, `tm`, `nb`, `xk`, `jc`, `md`, `xw`), items 2 to 8 of the third audit: map numbers `b991888`; guesses and
    packet 52 `c666bd0`; the sign editor `4823335`; drawing positions `b813507`; slot change `10c9041`; "Monster" `00de960`; sections in view `672aa6a`;
    particles at boats `d67b590`. Small things of `nb` still open, `swarm/net-fixes`: packets 30 to 34 and 18 for the own number, a second packet 1, stacks
    above 64 in block windows.
22. A portal that closes a workbench drops the grid once, Beta twice (`oo`). Best kept as deliberate.

### Differences to document

`swarm/docs`, `b523f77`, is to hold those reported before the last reading. New since then:

23. Out of memory: Beta shows a screen and goes on, Melon ends without saving. Closing the window while a world loads: Beta may write a `level.dat` without the player,
    Melon leaves the file alone. Extra arguments on the command line are refused. Off Windows, the jar and the sounds are found only through the environment or
    options, dates and screenshot names are in UTC, and `show_folder` calls `xdg-open` on macOS too.
24. Two sound files with the same relative name in `sound` and `newsound` share one buffer in Beta (`yo`). The 16 pairs on this PC are equal.
25. Blocks with damage above 15 in the hand or dropped show another tile (`client/entity_render/item.rs:81`). Edited saves only; the slots are right.

## 3. Limits of the reading

- Most rows rest on one reader. The third audit found 13 % of a sample marked too well, and one reading does not find everything.
- `Minecraft` was read completely, but compared for single player only. For a server, `client/play/remote.rs` was compared with `nb` and `mm`.
- Audio: the use of the sound library was compared with its bytecode. Panning, resampling and clipping rest on the mix harness and general knowledge of OpenAL. The
  `.mus` codec and the ogg decoder were not read. The live path through the worker thread and the sound card has no harness.
- `client/entity_render/tables.rs` and `client/gui/tables.rs` were compared with the Java text by separate scripts: all entries agree for damage 0 to 15.
  `gui/tables.rs` has no `--check` in its generator, so a hand edit would go unseen.
- Compared by reading, not by script: materials, tick rates, fire chances, push behaviour and slipperiness in `block/registry.rs`, and dig speeds and harvest rules in
  `item/registry.rs`.
- `net/region.rs` and `net/adapter.rs` were read only in part against `fd`.

Doubts, not settled:

- Input left over in a tick goes to the new screen, in Beta to the old one. Two clicks within 50 ms could press a button of the next screen.
- Deleting a world stops at the first locked file; Beta goes on with the others.
- Mouse look uses raw motion. Whether Beta's LWJGL includes the pointer speed of Windows is not in the jar.
- The order within Java 8's tree buckets, for wire and explosions with many colliding cells.

## 4. Harnesses

- None ran for this audit. The last results are in `docs/PROGRESS.md` and the README.
- Where the harnesses were blind, the fault sat in the glue. The model harness sets the riding pose itself, the picture harness waits for all meshes, and the save
  harness tested `folder_for_name`, which the game did not call.
- `tools/test_remote_parity.py` on `swarm/client-round3` is the first that compares the joined session with Beta. Items 2, 5, 6, 7 and 10 belong there.
