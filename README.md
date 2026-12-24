# Claude's plan

<p align="center">
  <img src="assets/branding/claudes-plan.gif" alt="Clawd in a hard hat hammering on the Claude's plan melon logo" width="300" height="355" />
</p>

<p align="center">
  <b>Minecraft Beta 1.7.3, written again in Rust by a swarm of AI agents that check their work against the real game.</b>
</p>

<p align="center">
  <a href="https://github.com/qfprom/Melon-b1.7.3/actions/workflows/ci.yml"><img src="https://github.com/qfprom/Melon-b1.7.3/actions/workflows/ci.yml/badge.svg" alt="State of the automatic build and tests" /></a>
  <img src="https://img.shields.io/badge/target-Beta%201.7.3-5b8731" alt="Target: Beta 1.7.3" />
  <img src="https://img.shields.io/badge/subagents-43-d97757" alt="Subagents: 43" />
</p>

<p align="center">
  <img src="assets/screenshots/hero.jpg" alt="A valley between steep cliffs, one of them overhanging, with a lake, trees and two cows" width="100%" />
</p>

<p align="center">
  <a href="#play-it">Play it</a> · <a href="#same-as-beta">Same as Beta?</a> · <a href="#the-swarm">The swarm</a> · <a href="docs/INDEX.md">Docs</a>
</p>

## State

**Works:** single player. Survival with its mobs, crafting, redstone, weather, the Nether, every menu, sound, and saves in Beta's own
format.

**Not yet:**

- **Multiplayer.** Our server runs the same world as single player, with mobs, fluids, redstone and pistons, but you can only
  join it from the same PC. We have no original server to compare it with, only what Beta's client sees of ours.
- **Exact parity.** Most of what we compare is equal, not all of it. The list is in
  [known differences](docs/KNOWN_DIFFERENCES.md).
- **Anything but Windows.** It is also meant to build on Linux, but nobody has played it there.

You need your own copy of Beta 1.7.3.

## Pictures

All drawn by our game, nothing retouched ([where and how](assets/screenshots/README.md)). The textures belong to Mojang: the game reads
them from the player's own copy of Beta, and they are not in this repository as files.
The house, its field, animals and monsters, the torches in the cave and the walk were set up for the pictures.

<p align="center">
  <img src="assets/screenshots/hud.jpg" width="100%" alt="What a player sees: a house in the valley, a diamond pickaxe in hand, hearts, armour and the hotbar" />
</p>

<!-- Scaled down and reduced in colours, so shown at its own size and not wider. -->
<p align="center">
  <img src="assets/screenshots/walk.gif" width="560" alt="A walk across the grass to the house, past a torch and a sitting wolf" />
</p>

<!-- Two pictures to a row. A new one is one more <td>. -->
<table>
  <tr>
    <td width="50%"><img src="assets/screenshots/waterfall.jpg" alt="Two waterfalls run down a cliff into a bay with a cave" /></td>
    <td width="50%"><img src="assets/screenshots/snow.jpg" alt="Snow-covered hills with spruces, seen from above" /></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/screenshots/mob.jpg" alt="A tamed wolf with a red collar in front of a wooden house, with a yellow sheep and a pig on the left" /></td>
    <td width="50%"><img src="assets/screenshots/night.jpg" alt="The same house at night, lit by torches, with two zombies and a spider outside" /></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/screenshots/sunset.jpg" alt="The square sun sets behind a lake, under an orange sky" /></td>
    <td width="50%"><img src="assets/screenshots/forest.jpg" alt="A grassy ridge between tall trees" /></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/screenshots/cave.jpg" alt="Lava pools and torches light up a cave with redstone ore in its walls" /></td>
    <td width="50%"><img src="assets/screenshots/nether.jpg" alt="The Nether: a sea of lava with lava falls, fires and glowstone" /></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/screenshots/beach.jpg" alt="A sandy shore with tall grass in front and small islands in blue water" /></td>
    <td width="50%"><img src="assets/screenshots/crafting.jpg" alt="A crafting table: diamonds and sticks make a diamond pickaxe" /></td>
  </tr>
</table>

## Same as Beta?

That is the goal: the same seed gives the same land, the same clicks give the same result, and the same view gives the same
picture. Left is the real Beta 1.7.3, right is our game, which the code calls Melon.

<p align="center">
  <img src="assets/screenshots/side-by-side.jpg" alt="Left the real Beta 1.7.3, right our game: a desert coast and a snowy lake shore. They look the same." width="100%" />
  <img src="assets/screenshots/side-by-side-inventory.jpg" alt="The same inventory in the real Beta 1.7.3 and in our game. They look the same." width="100%" />
</p>

So we do not ask the agents whether it is right. We feed the same inputs to the real Beta 1.7.3 jar and to our Rust, and
compare what comes out: every block, every number, every random draw, every pixel. Any difference is a failure.

The results below hold for the seeds and cases that were run. Other seeds still turn up differences now and then.

<!--
Where the numbers come from. Harness = tools/test_<name>_parity.py. Times are 2026-12-24, local.
"refresh" rows wait for the verification run of the merged core, which was on 122dd14 at 17:10.
-->

| Equal so far | Compared | Differences |
|---|---:|---:|
| Overworld land <!-- worldgen, run on swarm/worldgen 4a3e522, merged in 1722f83; PASS at a4a228c in docs/SWARM_AUDIT.md (315d17c). refresh: worldgen on the merged core --> | 3,848 cases | 0 |
| Nether, portals, dimensions <!-- dimension, count from swarm/blocks cac96a7; PASS at af24d5a. refresh: count at the merged core --> | 10,097 cases | 0 |
| Water, lava, redstone, pistons, rails <!-- fluids 236 + redstone 455 + pistons 651 + rails 1,081, run on swarm/perf 55e379b. refresh: the four on the merged core --> | 2,423 setups | 0 |
| Mobs <!-- mobs, run on swarm/blocks cac96a7. refresh: mobs on the merged core --> | 514 cases | 0 |
| Clicks in chests, furnaces and other windows <!-- containers, 4,800 cases, at af24d5a --> | 106,811 clicks | 0 |
| Save files, read and written both ways <!-- nbt_save, 10,901 checks on swarm/saves; PASS at af24d5a. refresh: count at the merged core --> | 10,901 checks | 0 |
| Menus and HUD, as draw calls <!-- gui, run on swarm/client-int at about fa8365b. refresh: gui on the merged core --> | 1,250 cases | 0 |
| World scenes, as draw calls <!-- scene, 1,170 frames, run on swarm/capture 62e884b. refresh: scene on the merged core --> | 320 scenes | 0 |
| Whole games on the game core, every tick <!-- game, 2,578,256 lines, at 34ad5a8. refresh: game on the merged core, which has more games --> | 24 games | 0 |

| Not equal yet | Compared | Differences |
|---|---:|---:|
| Games with quits and reloads, whole save folders <!-- session, at 52a426d. refresh: session on the merged core --> | 32 games | 4 |
| Whole games through mouse and keyboard, with everything drawn <!-- live, swarm/live-harness, 16:32, before af24d5a. refresh: live on the merged core --> | 14 games | 9 |
| Pictures, pixel by pixel <!-- tools/visual_parity.py on swarm/capture with the fog fix c160f7f, 16:17. refresh: a full run on the merged core --> | 190 pictures | 170 |

About the pictures: 20 of the 190 are identical in every pixel. In another 153, at most 0.1 % of the pixels are clearly off, by
more than 8 of 255. The other 17 are worse, and the worst is the mode for red and cyan glasses, with 46 %.
<!-- Same source. Counted from its report: "clear" of 0 to 0.1 % in 173 scenes, 20 of them equal; above 0.1 % in 17. -->

Beta has 583 classes that matter here. The last audit found 551 of them ported, 23 partly, and 9 missing.
<!-- docs/SWARM_AUDIT.md at 315d17c (swarm/ledger), checked at 6240dc7. The other 95 of 678 are unused or Java plumbing.
refresh: when the ledger is next updated. -->

These checks need the original jar, so they run on our PC and not on GitHub. The badge above only says that the code builds and
passes its own tests, on Windows and Linux. More: [harness method](docs/HARNESS_METHOD.md), [audit](docs/SWARM_AUDIT.md).

## Play it

There is no download yet. You build it yourself. These steps are for Windows; for Linux see [Contributing](CONTRIBUTING.md#build).

**1. Get Beta 1.7.3 ready.** The client reads textures, font and texts from your own jar, and sounds from an installed game.
The easy way is [Prism Launcher](https://prismlauncher.org) with your Minecraft account: add an instance with version `b1.7.3`
and start it once. Then everything is where our client looks:

| | Looked for in | Or set |
|---|---|---|
| Jar, required | `%APPDATA%\PrismLauncher\libraries\com\mojang\minecraft\b1.7.3\minecraft-b1.7.3-client.jar` | `MELON_BETA_JAR` |
| Sounds, optional | `%APPDATA%\.minecraft\resources`, then `minecraft\resources` or `.minecraft\resources` in each Prism instance | `MELON_BETA_RESOURCES` or `--resources` |

For a jar somewhere else:

```powershell
$env:MELON_BETA_JAR = "C:\path\to\b1.7.3.jar"
```

**2. Build and start.** You need stable [Rust](https://rustup.rs) and Git.

```powershell
git clone https://github.com/qfprom/Melon-b1.7.3.git
cd Melon-b1.7.3
cargo run --release -p melon-client
```

The game is then in `target\release\melon-client.exe`. `--username NAME` sets your name, `--help` lists all options.

Our own additions, such as an FOV slider, are left out unless you ask for them ([list](docs/EXTRAS.md)):

```powershell
cargo run --release -p melon-client --features extras
```

**3. Controls.** As in Beta. Those in the first five rows can be changed under Options, Controls.

| Key | Does |
|---|---|
| W A S D, Space, Left Shift | Walk, jump, sneak |
| E | Inventory |
| Q | Drop an item |
| T | Chat, only on a server |
| F | Render distance |
| Left, right, middle mouse button | Dig or hit, use or place, pick the block |
| 1 to 9, mouse wheel | Choose a slot |
| Esc | Pause |
| F1, F2, F3 | Hide the HUD, screenshot, debug screen |
| F5, F8, F11 | Third person, smooth camera, full screen |

**4. Your worlds** are in `%APPDATA%\.melon\saves`, with options and screenshots beside them. `--dir FOLDER` uses another folder.
The real game's folder is never written to.

To play a world you already have, close both games and copy its folder. Always use a copy:

```powershell
New-Item -ItemType Directory -Force "$env:APPDATA\.melon\saves"
Copy-Item -Recurse "C:\path\to\saves\WorldFolder" "$env:APPDATA\.melon\saves\"
```

**5. The server:**

```powershell
cargo run --release -p melon-server -- --dir server
```

It keeps its world and `server.properties` in the folder `server`. Type `help` for commands. `stop` or Ctrl+C saves the world and
ends it. It does not check names, so it only accepts players from the same PC. Join with Multiplayer and the address `127.0.0.1`,
or start the client with `--connect 127.0.0.1`.

## The swarm

> "Use at least 10 subagents." We used **43**.

<!-- Counted from the session transcripts on 2026-12-24 at 17:00. The last four rows are from the README at 47ad846. -->

| | |
|---|---|
| Subagents launched | **43** |
| Working at the same time, at peak | **25** |
| Tool calls by the first 40 | **8,025** |
| Classes in Beta 1.7.3 to account for | **678** |
| Launches that died instantly on the first try | 12 |
| RAM left on the PC running all this | 1.4 GB |
| Unity sessions sacrificed to free some up | 1 |
| Humans yelling "chop chop" | 1 |

<details>
<summary><b>Meet all 43</b></summary>

| Squad | Agents | Job |
|---|---:|---|
| Recon | 2 | Mapped all 678 classes, then exposed the fake tests the last AI left behind |
| Core | 10 | Worldgen, world and light, blocks, redstone and fluids, player, mobs, other entities, Nether, items, saves |
| Client and network | 5 | Renderer, menus, entity models, app and sound, multiplayer |
| Integration | 3 | Joining everything into one game core, one client and one server |
| Bug hunters | 8 | Looking for what the tests cannot see, from lost items to how Java rounds numbers |
| Class readers | 4 | Reading Beta class by class to find what nobody had ported |
| Whole games | 2 | Playing entire games against the real one until every tick is equal |
| Pressure | 3 | Fuzzing, performance, side-by-side screenshots |
| Extras | 1 | Built the FOV slider. Off by default, or it would have joined the last row. |
| Public face | 3 | GitHub Actions, screenshots, and this README. Hello. |
| Sent home | 1 | Was auditing everyone else's code. Recalled halfway. |
| Fallen | 1 | Sent to add DLSS 5. Recalled. Parity first. |

</details>

## Take part

- [Contributing](CONTRIBUTING.md): how to build, test and send a change
- [Docs map](docs/INDEX.md): what to read for what
- [Roadmap](docs/ROADMAP.md) and [open gaps](docs/SWARM_AUDIT.md): what is left
- [Known differences](docs/KNOWN_DIFFERENCES.md): check here before you report one
- [`CLAUDE.md`](CLAUDE.md): the rules the agents work by

## Legal

Independent and unofficial. Not affiliated with, or approved by, Mojang or Microsoft. Minecraft is their trademark.

This repository ships no game files from Mojang: no jar, textures, sounds or fonts. They come from your own copy of the game while
ours runs. The Rust is our own, written by agents that studied how the original behaves, including its decompiled code.

No licence has been chosen for this project yet.
