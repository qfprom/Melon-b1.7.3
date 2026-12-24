# Harness method (adopted from Horizon)

Horizon (a Rust port of 26.3 by the same owner) reached parity mainly through **harnesses**, not screenshots.
A harness gives the same inputs to the real game and to our code, then compares the outputs exactly.
Horizon has about 690 of them. Melon has none that run the real jar live; its reference numbers are pasted
into tests by hand. Building this pipeline is the top priority. Screenshots (`PARITY_LOOP.md`) are for what a
harness cannot see.

## The three parts of a harness

1. **Oracle (Java):** `tools/oracle/src/<Name>Oracle.java`. It loads the real Beta jar on the classpath
   (`minecraft-b1.7.3-client.jar`, path in `REFERENCE_BUILD.md`), calls the obfuscated classes through
   reflection or direct calls (names: `docs/reference/CLASS_MAPPING.md`, `javap -p`), and prints JSON lines.
   Compile with the local JDK: `javac -cp <jar> -d .local/oracle tools/oracle/src/*.java`, then run with
   `java -cp <jar>;.local/oracle <Name>Oracle < cases.json`. The jar needs no window for world, entity,
   recipe, item, NBT or packet code. Never commit the jar, decompiled code, or oracle output that contains assets.
2. **Probe (Rust):** `crates/core/examples/<name>_probe.rs` (or a `--probe <name>` mode of a binary). It reads
   the same cases and prints the same JSON lines using Melon's code.
3. **Runner (Python):** `tools/test_<name>_parity.py`. It generates cases (fixed seeds plus **random fuzz cases**,
   like Horizon's `hud_parity_cases.py`), runs both sides, diffs line by line, and prints the first mismatches
   with the case that caused them. Exit 0 only when everything matches.
   `tools/parity.py` runs all `tools/test_*_parity.py` scripts and prints a pass/fail table. Cache oracle
   output in `.local/oracle-cache/` keyed by the case file hash, so a Rust-only change reruns only the probe.

## What to harness first (largest player-visible parity per harness)

| Harness | Oracle calls | Compare |
|---|---|---|
| worldgen | chunk provider for seed S, chunk (x,z), with populate | block IDs, meta, heightmap per chunk |
| block_table | every block ID | hardness, resistance, light emission and opacity, material, drop id/count with fixed RNG |
| item_table | every item ID | max stack, durability, tool tiers |
| recipes | the crafting manager with fuzzed 2x2 and 3x3 grids | result id, count, damage |
| smelting | every input | output |
| mining | block × tool × in-water/on-ground | break ticks |
| physics | player entity step with fuzzed motion, position and inputs over N ticks | positions per tick (exact doubles) |
| mob_ai | one mob, fixed seed, empty flat world, N ticks | positions, health, drops |
| lighting | fuzzed block edits in a world | sky and block light of every cell |
| fluids | source placements in a flat world, N ticks | block and meta per tick |
| redstone | fuzzed circuits | power level per cell per tick |
| nbt_save | write a world in Java, read it in Rust, and the reverse | byte-equal or field-equal |
| protocol | packet encode/decode with fuzzed fields | bytes |
| gui (`tools/test_gui_parity.py`) | every Gui screen class, HUD and toast at fuzzed window sizes, options, contents and input, with a recording GL | every quad: texture, position, UV, colour, blend state; resulting actions and options |

Fix order inside a harness: the first mismatching case, smallest input first. Reruns until zero mismatches,
then commit, push, and add the harness to `docs/P4_PARITY_REPORT.md` as "harness: pass (N cases)".

## Port ledger (lighter version of Horizon's)

`docs/port_ledger.tsv`: one row per Beta class (obfuscated name, mapped name, Melon file, status:
`ported | partial | missing | n/a`, harness name or `-`). Build the class list from `javap` over the jar.
Pick work from `missing` and `partial` rows that a player notices. This replaces guessing what is left.

## Driving our client (control mode)

Add `melon-client --control <port>`: a localhost line protocol (`state`, `keys W 20`, `turn yaw pitch`,
`click x y`, `screenshot path`, `command /...`, `quit`) plus `--offscreen` rendering to a texture for
screenshots without a visible window. Scripts then play gates without SendKeys and without taking the user's
screen. For the real Beta client, drive it with SendKeys and mouse events (`PARITY_LOOP.md`).

## What we do NOT copy from Horizon

Horizon translates decompiled vanilla methods line by line and cites them. This project's rules
(`GOAL.md`, `CLAUDE.md` rule 10) forbid copying or line-translating Mojang code. Horizon had to remove code
for licence reasons (see its THIRD_PARTY_NOTICES). Use the oracle to **observe behaviour and constants**
(outputs, numbers, order of RNG draws seen through outputs), and write the Rust yourself.
