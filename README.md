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
  <img src="https://img.shields.io/badge/subagents-89-d97757" alt="Subagents: 89" />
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

The results below hold for the seeds and cases that were run. On 24 December, random seeds turned up differences all day. Most
are fixed, a few are still being looked into, and the search goes on.
<!-- refresh: the paragraph above -->

<!--
Where the numbers come from. Harness = tools/test_<name>_parity.py, with its base seeds, on 2026-12-24.
"at e076974": run on that commit of main.
To do for a new state: search this file for "refresh". Each one stands in the line that changes or right below its paragraph.
-->

| Equal so far | Compared | Differences |
|---|---:|---:|
| Overworld land <!-- worldgen, at 965d530 --> | 3,848 cases | 0 |
| Nether, portals, dimensions <!-- dimension, at 965d530 --> | 10,097 cases | 0 |
| Water, lava, redstone, pistons, rails <!-- fluids 236 + redstone 455 + pistons 651 + rails 1,081, at 965d530; Beta itself crashes in 22 of them, compared up to there --> | 2,423 setups | 0 |
| Mobs <!-- mobs, at 965d530 --> | 613 cases | 0 |
| Clicks in chests, furnaces and other windows <!-- containers, at 965d530 --> | 106,811 clicks | 0 |
| Save files, read and written both ways, damaged ones too <!-- nbt_save, at 965d530 --> | 14,016 checks | 0 |
| Menus and HUD, as draw calls <!-- gui, at 965d530 --> | 1,250 cases | 0 |
| World scenes, as draw calls <!-- scene, at 965d530 --> | 330 scenes | 0 |
| Whole games on the game core, every tick <!-- game, at 965d530, 13,320,473 lines --> | 124 games | 0 |
| Whole games through mouse and keyboard <!-- live, at 965d530, 17,439,507 lines; terrain, sky and particles are not compared in it --> | 205 games | 0 |
| Games with quits and reloads, whole save folders <!-- session, at 965d530 --> | 40 games | 0 |
| Our server, as Beta's own client sees it <!-- server_session, at 965d530 --> | 172 checks | 0 |

Also equal: movement (140 cases), using items (17,145), damage, fighting, riding and sleeping (115), games about windows and the item in
hand (60), mixed circuits (141), mobs and items as drawn (5,461), blocks as drawn (6,642) and client ticks (30,350).
<!-- physics, item_use, player, hands, circuit_mixed, entity_models, block_render, client_tick, all at 965d530 -->

About the server: we have no original one to compare it with, only Beta's client.

About the 205 games: equal does not always mean covered. In an earlier run, 65 of 186 such games were equal but did not do what their
script was for. Now each game also has to reach its goal, such as going through the portal, or it does not count.
<!-- live, at 965d530: tools/live_goals.py -->

| Not equal yet | Compared | Differences |
|---|---:|---:|
| Pictures, pixel by pixel <!-- tools/visual_parity.py, 263 scenes, at 965d530, with the paragraph on pictures below --> | 412 pictures | 365 |
| Arrows stuck in a moving piston, through mouse and keyboard <!-- live game arrow-at-piston, at 965d530, left out of the 205 --> | 1 game | 1 |

Most of these differences are too small to see. 47 of the 412 pictures are identical in every pixel. In 364, at most 0.1 % of the
pixels are clearly off, by more than 8 of 255. One is just above that: a single row of pixels in a boat, 0.11 %. In the game with the piston, some arrows are up to 1.4 blocks away
from where they are in Beta. Dropped items and the player are sometimes pushed less far as well. The fix comes with the next version.
<!-- Same source as the row on pictures. 47 + 364 + 1 = 412. -->

Beta has 583 classes that matter here. An audit has read every one of them against the jar: 554 are
ported, 22 are different on purpose, 7 still have small gaps, and none is missing.
<!-- docs/SWARM_AUDIT.md at 15c02ef (swarm/ledger), checked at 965d530. The other 95 of 678 are unused or Java plumbing. -->

These checks need the original jar, so they run on our PC and not on GitHub. The badge above only says that the code builds and
passes its own tests, on Windows and Linux. More: [harness method](docs/HARNESS_METHOD.md), [audit](docs/SWARM_AUDIT.md).

## Play it

> **This is an alpha.** Only play copies of your worlds. What was tested is single player on Windows; the Linux build has not been tried
> by anyone. Multiplayer is experimental, was tested only with our own server, and has no Microsoft login, so servers that check accounts
> refuse you. The programs are not signed, so Windows may warn about an unknown program. There is no licence yet.

These steps are for Windows.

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

Start the game from the same window then, for example with `.\melon-client.exe`.

**2. Get the game and start it.** Download the newest Windows zip from the
[Releases page](https://github.com/qfprom/Melon-b1.7.3/releases), unpack it and start `melon-client.exe`.
`--username NAME` sets your name, `--help` lists all options.

Or build it yourself. You need stable [Rust](https://rustup.rs) and Git. For Linux see [Contributing](CONTRIBUTING.md#build).

```powershell
git clone https://github.com/qfprom/Melon-b1.7.3.git
cd Melon-b1.7.3
cargo run --release -p melon-client
```

The game is then in `target\release\melon-client.exe`.

Our own additions, such as an FOV slider, are left out of the download and of a normal build. To build with them ([list](docs/EXTRAS.md)):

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
.\melon-server.exe --dir server
```

From source it is `cargo run --release -p melon-server -- --dir server`.

It keeps its world and `server.properties` in the folder `server`. Type `help` for commands. `stop` or Ctrl+C saves the world and
ends it. It does not check names, so it only accepts players from the same PC. Join with Multiplayer and the address `127.0.0.1`,
or start the client with `--connect 127.0.0.1`.

## The swarm

> "Use at least 10 subagents." We used **89**.

<!-- Counted from the session transcripts on 2026-12-24 at 23:06; the peak at 17:00.
refresh: subagents (also in the badge at the top, the quote and the squads below), tool calls.
The last four rows are from the README at 47ad846. -->

| | |
|---|---|
| Subagents launched | **89** |
| Working at the same time, at peak | **25** |
| Tool calls by all 89 | **14,641** |
| Classes in Beta 1.7.3 to account for | **678** |
| Launches that died instantly on the first try | 12 |
| RAM left on the PC running all this | 1.4 GB |
| Unity sessions sacrificed to free some up | 1 |
| Humans yelling "chop chop" | 1 |

<details>
<summary><b>Meet all 89</b></summary>

| Squad | Agents | Job |
|---|---:|---|
| Recon | 2 | Mapped all 678 classes, then exposed the fake tests the last AI left behind |
| Core | 10 | Worldgen, world and light, blocks, redstone and fluids, player, mobs, other entities, Nether, items, saves |
| Client and network | 5 | Renderer, menus, entity models, app and sound, multiplayer |
| Integration | 3 | Joining everything into one game core, one client and one server |
| Bug hunters | 8 | Looking for what the tests cannot see, from lost items to how Java rounds numbers |
| Class readers | 36 | Reading Beta class by class to find what nobody had ported, then reading every class again |
| Night shift | 14 | Christmas Eve: testing the alpha, fixing pistons, painting our own textures, building a launcher, planning VR |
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
