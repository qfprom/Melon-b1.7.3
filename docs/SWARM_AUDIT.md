# Swarm audit

Third audit, 2026-12-24, on `main` `753e4d7`. **Everything here comes from reading** the decompiled classes, the jar's
`achievement/map.txt` and our code. Nothing was built and no harness ran, so no finding below was reproduced in a running game.

Per-class detail: `docs/port_ledger.tsv`. Accepted differences: `docs/KNOWN_DIFFERENCES.md`. Rules that exist twice:
`docs/DUPLICATED_RULES.md`. The second audit, with its harness results and list of dead code, is this file at `315d17c`.

What was read:

- All 23 partial and 9 missing rows of the second audit, against the code and the jar.
- 60 of the 551 rows marked ported, drawn at random (Python `random.seed(20261224)`, `random.sample` of the sorted class names).
  Four readers compared them method by method. The findings that changed a row were then checked again on both sides.
- The other 491 rows were not read again.

## 1. Ledger

| Owner | ported | deliberate | partial | missing | n/a |
|---|---:|---:|---:|---:|---:|
| app | 16 | 2 | 0 | 0 | 8 |
| blocks | 68 | 0 | 0 | 0 | 0 |
| circuits | 17 | 0 | 0 | 0 | 0 |
| dimensions | 12 | 0 | 0 | 0 | 2 |
| gui | 48 | 0 | 1 | 0 | 5 |
| items | 90 | 0 | 1 | 0 | 4 |
| mobs | 27 | 0 | 0 | 0 | 0 |
| models | 49 | 1 | 0 | 0 | 0 |
| network | 66 | 2 | 3 | 0 | 6 |
| objects | 15 | 0 | 0 | 0 | 0 |
| player | 12 | 0 | 2 | 0 | 2 |
| render | 23 | 2 | 1 | 0 | 2 |
| saves | 30 | 0 | 0 | 0 | 0 |
| unowned | 41 | 8 | 2 | 0 | 58 |
| world | 12 | 0 | 0 | 0 | 6 |
| worldgen | 32 | 0 | 0 | 0 | 2 |
| **Total** | **558** | **15** | **10** | **0** | **95** |

- **ported**: no gap was found by reading, and the running game reaches the code. A harness runs it, or the note says why none does.
- **deliberate**: differs on purpose. The note names the entry in `KNOWN_DIFFERENCES.md`. Everything else in the class is ported.
- **partial**: open. The note names the item in section 2. **missing**: nothing usable.
- **n/a**: unused in the jar, applet code, Java plumbing, the bundled Argo JSON library, the unreachable Sky dimension.
- The harness column is assigned by module. It says that the harness runs this code, not that it covers every branch.

**How far to trust "ported":** 8 of the 60 sampled rows were marked too well, 13 % (95 % interval about 7 to 24 %). One of the eight
is serious, one is easy to notice, six are small. So expect some dozens of small differences among the rows not read again,
and perhaps a few serious ones.

## 2. Open items

Paths without a folder are below `crates/core/src/`. Ranked by what a player notices.

1. **Statistics and achievements are lost at the next start** (`xi`, serious).
   - Beta: a statistic without a line in `achievement/map.txt` has the GUID null, which goes into the checksum as the text "null", both on
     writing and on reading (`xi.a(String,String,Map)`, `xi.a(String)`).
   - Melon: writing does the same (`save/stats.rs:63`). Reading skips IDs without a GUID (`save/stats.rs:46`), because the game's lookup
     returns `None` for them (`crates/client/src/play/records.rs:29`). The checksum differs and the whole file is refused.
     The next save replaces it; the last good copy is `_unsent.old`, until one save later.
   - When: after mining tall grass, or crafting or using a piston, trapdoor, map or shears, then restarting. IDs concerned: mined 29, 31 to 34,
     36; crafted 29, 33, 96, 358, 359; used 11, 29, 31 to 34, 36, 96, 358, 359; broken 359.
   - Fix: in `records.rs:29` pass
     `|id| stats::exists(id).then(|| guids.get(&id).cloned().unwrap_or_else(|| "null".into()))`.
     Files that Melon already wrote then load, unless they were replaced.
   - Why no harness saw it: `tools/test_nbt_save_parity.py`, `stats()`, takes its GUID list from the jar's objects, which print "null". Add a case with
     the raw `map.txt` and ID 16777247.
2. **A map crafted on a server gets the wrong number** (`wr`).
   - Beta: the client predicts the click and numbers the map from the counter of the connection: 0, 1, 2 (`wr.b(iz,fd,gs)`). It also makes the map's
     data, centred on the player.
   - Melon: `Thrown::new_map` always returns 0 (`net/window.rs:115`) and the map store of the connection hears nothing.
   - When: from the second map of a session on. The hand shows map 0 until the server sends that slot again. Single player is right.
   - Fix: hand the counter through `NetClient::click` (`net/client.rs:636`) and `Window::click` into `Thrown`, supplied by
     `Remote::click_window` with `world.maps.craft(x, z, dimension)`. Add two crafts in one session to `tools/test_map_parity.py`.
3. **Ghost block after a burst of packets** (`tm`).
   - Beta: a change that a block sent by the server makes to itself, such as a torch that turns, counts as a prediction at once. The next packet for that
     cell ends it.
   - Melon: `receive_blocks` (`net/client.rs:814`) does not collect these guesses. They wait until the end of `Remote::talk`
     (`crates/client/src/play/remote.rs:340`), so a later packet in the same tick finds nothing to end.
   - When: a server places a torch and removes it, and both packets are handled in one tick. About 4 seconds later the torch is back.
   - Fix: call `self.await_guesses(world)` after each `world.set_block` in `receive_blocks` (lines 831 and 837).
4. **Small differences in packet handlers** (`nb`).
   - Packet 52: Beta sets the block, then ends the predictions of the cell. Melon does it the other way round (`net/client.rs:830`), right only
     for packet 53. Fix with item 3: set, await, then confirm.
   - Packet 130: Beta's sign editor types into the sign itself, so the packet replaces what was typed. `EditSign` has its own copy
     (`crates/client/src/gui/screens/game.rs:225`) and writes it back with the next key. Fix: give the new text to an open editor of that sign.
   - Packets 20 and 24: Beta leaves the drawing position at the raw packet numbers for players and at 0 for mobs, until their first tick. So they slide in
     from far away. `Entity::place_exactly` (`entity/mod.rs:187`) puts them in place. At most 50 ms. Set `drawn_from` in `arrival`
     (`remote.rs:612`), or list it as deliberate.
   - Packets 10 to 13: when the server moves the player, Beta's picture slides there until the next tick, ours jumps (`place_exactly`, and
     `eye` in `crates/client/src/render/camera.rs:77`). At most 50 ms. Same choice.
5. **A slot change is sent one tick early** (`xk`). Beta reports the slot at the start of a tick, before the input (`xk.c()`). Melon does it after the
   input (`net/client.rs:364`). Others see the new item up to 50 ms sooner. Fix: report beside `digging.settle()`
   (`crates/client/src/app.rs:867`) and drop the call at line 364. Keep the calls at 391 and 521.
6. **Packet 24 with number 49, "Monster", shows nothing** (`jc`). Beta makes a plain `gz`, drawn as a person. `new_by_network_id`
   (`entity/mobs/mod.rs:83`) lacks the name. Our server does not send it either (`net/entity.rs:118`); its comment that no client knows the number
   holds only for 48. Fix: add "Monster" to `NAMES` and return `None` only for `Live::Mob`. Needs a spawner of that kind, so only edited worlds.
7. **Sections in view are not built first** (`md`). Beta ranks a dirty section in view above all others farther than 16 blocks. Melon goes by distance
   alone (`crates/client/src/render/chunks.rs:345`). It shows only while sections are pending, after joining or turning round. Fix: two passes over the
   far sections, `seen` first. Or list it as deliberate.
8. **Particles pass through boats** (`xw`). Beta's particles collide with the boxes of entities too. `collision_boxes` in
   `crates/client/src/play/source.rs:121` gives blocks only. Fix: add `solid_box` of the entities near, as `obstacles` in `entity/env.rs:81` does.
9. **Dig state starts over with a new player** (`os`). Beta keeps progress, pause and target through respawn and a change of dimension, as the controller
   stays. `App::new_player` resets them (`crates/client/src/app.rs:675`). A few frames of cracks, or up to 5 ticks of pause. Fix: reset only on
   entering or leaving a world.
10. **A portal that closes a workbench** (`oo`). Beta drops the grid twice there, as `dc.o()` closes the screen without putting the player's own window
    back first. The two entities share one stack. Melon drops it once (`container/mod.rs:171`). This is a bug of Beta, best kept as deliberate, but
    `KNOWN_DIFFERENCES.md` has no entry for it yet.

Already listed in `KNOWN_DIFFERENCES.md`, section 3, and still true: `populate` keeps one random per chunk, where Beta's generator shares one. The
second entry there, `finished_chunk`, no longer concerns the game: only tests and `worldgen_probe` call it, and the old server it names is gone.

Not counted, as it needs a stack above 64 from an edited save: shift-click on such a stack in a chest cuts it to 64 when not all of it fits
(`container/mod.rs:343` with `capped` in `container/storage.rs:23`). Beta leaves it.

## 3. The 32 rows of the second audit

| Rows | Result | Where |
|---|---|---|
| `fr`, `ya` | ported, `f7d849e` | `entity/mobs/hostile.rs:69`, `:200` |
| `gi`, `jf` | ported, `cc65bcd` | `entity/mobs/wolf.rs:163` |
| `az`, `sk`, `tn`, `ow` | ported, `a0b6b86` | `world/entities.rs:350`; callers `block/glue.rs:126`, `tile_entity/mod.rs:132`, `block/containers.rs:241`, `entity/using.rs:197` |
| `fd` | ported, `a0b6b86`, `8e71a2d` | the same, and `world.rs:293` |
| `mm` | ported, `d79deb6`, `8e71a2d` | `crates/client/src/play/remote.rs:348`, `world/provider.rs:350` |
| `uv` | ported, `8e71a2d` | `world.rs:293`; a repeated load blanks the chunk: `net/adapter.rs:30` |
| `ue` | ported, `a63d3f6` | `crates/client/src/figures.rs:469` |
| `pf` | ported, `85e26f4` | `net/connection.rs:20`, `:173` |
| `cj`, `vk` | ported, `aca9121` | `save/stats.rs:107`, `:110` |
| `Minecraft` | ported, `1479f93` | `game.rs:181`, `crates/client/src/play/local.rs:103` |
| `n`, `cx` | deliberate | "Advanced OpenGL" is kept |
| `cb`, `fy`, `mh`, `wv`, `kq` | deliberate | A failure of the game or the graphics card |
| `cz` | deliberate | No sound download |
| `ds`, `xz`, `ek`, `tj`, `rr`, `nf` | deliberate | No downloaded skins and capes |
| `mp` | deliberate | No login |
| `nb` | open, item 4 | no login is deliberate; the packet handlers have small differences |

## 4. The sample

Marked too well: `xi`, `wr`, `tm`, `jc`, `md`, `xw`, `os`, `oo`. Reading the packets also led to `nb` and `xk`, which were not in the sample.

No difference found: `ob`, `yx`, `fe`, `pl`, `ko`, `hh`, `ea`, `je`, `ll`, `fp`, `yc` (but see item 4), `oz`, `ga`, `ke`, `if`, `dr`, `dp`, `ac`, `vg`, `sg`, `jb`, `tl`,
`bs`, `mt`, `og`, `js`, `yk`, `ff`, `bp`, `gb`, `yl`, `fw`, `bl`, `cy`, `iu`, `rx`, `wc`, `km`, `dm`, `tr`, `yf`, `rb`, `c`, `wu`, `ho`, `a`, `ui`, `ox`, `ig`, `mf`, `gx`, `pe`.
For packets this means format and sending; their handlers belong to `nb`.

Doubts, not settled:

- A same-dimension respawn packet closes any screen (`remote.rs:367`), Beta's only the death screen. It matters only if a server sends it to a living player.
- `StatsStorage::open` fails if an old file cannot be renamed, and then nothing is saved. Beta goes on.
- At render distance Tiny, Beta draws tile entities only in built sections, Melon all within 64 blocks. Fog should hide the difference.
- Mobs drop a target whose chunk was unloaded, Beta's keep it. Riders of an unloaded vehicle are let go, Beta's stop ticking.
- After a respawn the player has a new entity number. Beta gives him the old one.

Not read in the sample: caves, big oaks, and the simplex noise line by line; the drawing of creepers, carts, spawners and ghasts; the crafting and
dig tables of single items; subclasses of the particle class.

## 5. Harnesses

- None ran for this audit. The last results are in `docs/PROGRESS.md` and the README.
- `live` drives the real client in single player and compares what `figures.rs`, the camera and the hand give to the renderer. That closes the biggest hole of
  the second audit. `play/remote.rs` still has no harness that compares it with Beta; `server_session` compares it with our own server.
- Items 1 to 3 need new cases: a raw `map.txt`, two maps crafted on a server, and two packets for one cell in one tick.

## 6. Stale places seen on the way

- One `SWARM-STUB` mark is left: `game.rs:68`.
- `docs/HARNESS_METHOD.md`, line 49, does not list the status `deliberate`. README line 131 and `PROGRESS.md` line 11 quote the numbers of the second audit.
