# Claude's plan

<p align="center">
  <img src="assets/branding/claudes-plan.gif" alt="Clawd in a hard hat hammering on the Claude's plan melon logo" width="300" height="355" />
</p>

Claude's plan is an in-progress, independently written Rust reimplementation of **Minecraft Java Edition Beta 1.7.3**.

**Goal:** a playable game soon, mostly faithful to Beta, with closer parity afterwards.

**Status (2026-12-24):** the old prototype is being replaced by a swarm of AI agents. Their parts are being joined on
branches, and `main` is not a playable game yet.

## The swarm

> "Use at least 10 subagents." We used **29**.

| | |
|---|---|
| Subagents launched | **29** |
| Working at the same time, at peak | **18** |
| Tool calls in round one alone | **1,900+** |
| Classes in Beta 1.7.3 to account for | **678** |
| Launches that died instantly on the first try | 12 |
| RAM left on the PC running all this | 1.4 GB |
| Unity sessions sacrificed to free some up | 1 |
| Humans yelling "chop chop" | 1 |

<details>
<summary><b>Meet all 29</b></summary>

| Squad | Agents | Job |
|---|---|---|
| Recon | 2 | Mapped all 678 classes, then exposed the fake tests the last AI left behind |
| Core | 10 | Worldgen, world and light, blocks, redstone and fluids, player, mobs, other entities, Nether, items, saves |
| Client and network | 5 | Renderer, menus, entity models, app and sound, multiplayer |
| Integration | 3 | Joining everything into one game core, one client and one server |
| Bug hunters | 5 | Reading Beta class by class, looking for what the tests cannot see |
| Pressure | 3 | Fuzzing, performance, side-by-side screenshots |
| Fallen | 1 | Sent to add DLSS 5. Recalled. Parity first. |

</details>

**How they check their work:** the same inputs go into the real Beta 1.7.3 jar and into our Rust, and the results are
compared. Any difference is a failure. Some of what the agents reported from their own runs:

| Area | Compared with the real game | Differences |
|---|---|---|
| Overworld generation | 2,785 cases | 0 |
| Nether, portals, dimensions | 10,047 cases | 0 |
| Redstone, pistons, fluids, rails | 6,638 setups, every tick | 0 |
| Inventory and container clicks | 60,782 clicks | 0 |
| Save files, both directions | 10,901 checks | 0 |
| Mobs | 504 cases, every tick | 0 |
| Menus and HUD | 9,300 cases | 0 |

These are results for the separate parts. The joined game still has to pass the same checks.

## Build and run

```powershell
cargo build --workspace
cargo run -p melon-server -- --serve   # terminal 1
cargo run -p melon-client              # terminal 2
```

## Docs

`GOAL.md` (mission), `docs/ROADMAP.md` (plan), `docs/PROGRESS.md` (state), `CLAUDE.md` (agent rules).

Our own additions that Beta does not have, off by default: [`docs/EXTRAS.md`](docs/EXTRAS.md).

## Legal

Independent reimplementation. Do not redistribute Mojang/Microsoft binaries, decompiled source or assets.
