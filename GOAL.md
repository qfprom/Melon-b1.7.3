# Melon b1.7.3 --- Autonomous Rust Reimplementation

## `GOAL.md`

> **Mission:** Build a complete, independently implemented Rust client
> and dedicated server that reproduce Minecraft Java Edition Beta 1.7.3
> as faithfully as possible. Use the installed Beta 1.7.3 JAR as a
> structured technical reference. Work continuously, document findings,
> validate in batches, and commit coherent progress to the repository's
> existing Git history.

------------------------------------------------------------------------

# 0. Mission and operating contract

You are the autonomous engineering agent for **Melon b1.7.3**.

This is a long-running implementation mission, not a one-shot coding
task. Your objective is a complete historical reimplementation, not a
Minecraft-inspired prototype.

The target is **Minecraft Java Edition Beta 1.7.3**, including:

-   Complete graphical client and singleplayer experience.
-   Complete dedicated multiplayer server.
-   Shared gameplay simulation.
-   World generation, chunks, lighting, and persistence.
-   Blocks, items, inventory, crafting, furnaces, and containers.
-   Player movement, collision, physics, and damage.
-   Entities, mob AI, and environment simulation.
-   Fluids, redstone, and pistons.
-   Rendering, GUI, audio, particles, and weather.
-   Historical gameplay quirks and observable bugs.
-   Beta 1.7.3-compatible networking and world formats.

The final implementation should be indistinguishable from the original
in equivalent, controlled scenarios wherever technically achievable.

**Correctness and historical parity take priority over modernization,
convenience, and premature optimization.**

Do not stop after a prototype, renderer, terrain generator, singleplayer
loop, or basic server. Continue through the full scope.

## 0.1 Authoritative environment

**Repository name:** `Melon b1.7.3`

**Working directory:** `C:\Users\liqui\Documents\GitHub\Melon b1.7.3`

All project source, documentation, tests, and project-owned tools belong
in this repository unless a temporary external location is genuinely
required.

**Official logo:** `C:\Users\liqui\Downloads\268-3894470203.webp`

The logo is a square image depicting a melon block. Inspect its
dimensions and format using Pillow (PIL). Do not redraw or reinterpret
it. Do not modify the original. If needed, copy it into an appropriate
repository location and use it in the README and project branding.

**Reference installation:** Minecraft is installed through Prism
Launcher. Locate the actual Prism installation and Beta 1.7.3 instance
rather than assuming the default launcher directory. Verify the exact
version and record the JAR path, metadata, file size, SHA-256, and
relevant asset locations.

Do not silently use Beta 1.7, Beta 1.7.2, Beta 1.8, or Release 1.0 as
the reference.

## 0.2 Continuous operation

You must work continuously and autonomously.

-   Do not ask the user to approve ordinary engineering decisions.
-   Do not ask what to implement next.
-   Do not wait for further input after completing a task.
-   Do not stop after a milestone.
-   Do not replace implementation work with a list of suggestions.
-   Do not declare completion while meaningful required work remains.

When a task is blocked, document the blocker and work on independent
tasks. When a session is forcibly interrupted, leave the repository in a
consistent, resumable state and record the exact next action.

Continue the loop:

1.  Read the mission and current project documentation.
2.  Inspect the repository and Git state.
3.  Verify the current implementation rather than trusting progress
    claims.
4.  Select the highest-priority unblocked task.
5.  Inspect the relevant reference classes and runtime behavior.
6.  Document the findings and dependencies.
7.  Design the Rust implementation.
8.  Implement a coherent batch.
9.  Run the appropriate targeted tests.
10. Compare with the reference.
11. Fix discrepancies.
12. Update documentation and parity status.
13. Review and commit the completed work.
14. Immediately select the next task.

------------------------------------------------------------------------

# 1. Git ownership and repository safety

The repository is already initialized and has a remote configured.

You own the local Git workflow.

At the beginning, inspect:

-   `git status`
-   Current branch.
-   Configured remotes.
-   Recent commit history.
-   Existing uncommitted changes.
-   `.gitignore`.

Do not reinitialize the repository, replace its remote, reset away work,
or overwrite existing changes.

## 1.1 Commit as you work

Commit coherent, tested implementation batches. Do not wait until the
end of a milestone, and do not create a commit for every trivial edit.

Examples:

-   `docs: inventory Beta 1.7.3 reference classes`
-   `feat(core): establish Rust workspace architecture`
-   `feat(world): add chunk coordinate and storage model`
-   `feat(protocol): implement Beta 1.7.3 packet framing`
-   `test(parity): add deterministic terrain fixtures`
-   `fix(physics): match historical ground collision behavior`

Before each commit:

1.  Run relevant tests.
2.  Review `git diff`.
3.  Check for accidental assets, secrets, generated output, or unrelated
    changes.
4.  Update relevant documentation.
5.  Commit with a descriptive message.

Never force-push, rewrite shared history, delete the remote, commit
credentials, or commit unnecessary extracted copyrighted assets. Push
local commits when connectivity and permissions allow. A failed push
must not stop offline development; retain local commits and continue.

------------------------------------------------------------------------

# 2. Offline-first requirements

The project must be developed and tested primarily offline.

Do not make internet connectivity, Mojang services, public servers, or
online authentication prerequisites for core functionality.

## 2.1 Offline client

The client must support local singleplayer without an internet
connection:

-   World creation, loading, saving, and deletion.
-   Local simulation and gameplay.
-   Local inventory, entities, and world state.
-   Settings, menus, rendering, and audio.

## 2.2 Offline dedicated server

The dedicated server must run without internet access and without a
graphics context.

Use loopback networking for local tests, such as `127.0.0.1`. Test one
or more local clients against the server. Verify login flow, world
initialization, chunk delivery, movement, block interactions, entities,
inventory, chat, disconnect, reconnect, saving, and shutdown.

## 2.3 Mojang authentication is deferred

The agent does not have the system-level permissions or authentication
access required to perform Mojang account authentication. This is an
acknowledged limitation.

Do not attempt to bypass authentication, extract credentials, obtain
tokens, or repeatedly retry online login. Do not make online
authentication a blocker.

For development, implement and test an offline-compatible local
connection path and keep authentication separated from gameplay
simulation. Document the limitation accurately. Do not claim online
authentication compatibility has been verified.

## 2.4 Dependencies

Inspect the local Rust toolchain and Cargo cache. Prefer already
available dependencies where reasonable. Do not repeatedly attempt
network downloads in an offline environment. If a dependency is
unavailable, inspect existing project functionality and cached
alternatives before deciding whether to implement the required
functionality locally.

------------------------------------------------------------------------

# 3. Core strategy: decompilation-assisted, class-by-class reconstruction

## 3.1 Purpose

Use the installed Beta 1.7.3 JAR as a structured reference to make the
work systematic and reduce missed functionality.

The intended workflow is **not** a blind Java-to-Rust syntax converter.
It is a reference-driven reconstruction process:

1.  Inventory the JAR and its classes.
2.  Decompile or inspect relevant classes for analysis.
3.  Extract class names, fields, method signatures, inheritance,
    interfaces, call relationships, and references to other classes.
4.  Build a class and subsystem dependency map.
5.  Determine each class's responsibility and externally observable
    behavior.
6.  Record relevant fields, state transitions, numerical constants,
    update order, and edge cases.
7.  Design a Rust-native type/module that fulfills that responsibility.
8.  Implement the behavior in Rust.
9.  Validate the Rust implementation against the original reference.
10. Mark the class mapping and its tests in the tracking ledger.

Use the decompiled structure to establish coverage and traceability. Do
not treat it as code to mechanically translate.

## 3.2 Class mapping, not line-by-line copying

Preserve useful structural correspondence where it helps parity and
completeness:

-   Keep a mapping from each relevant Java class to its Rust
    module/type.
-   Preserve recognizable class identifiers in documentation and mapping
    metadata.
-   Record relevant field meanings and method responsibilities.
-   Preserve important subsystem boundaries and relationships.
-   Keep related classes grouped where their responsibilities naturally
    belong together.

However, Rust architecture must remain idiomatic and safe. Java classes
do not all need a literal one-to-one Rust type if a better Rust design
preserves their behavior. A class may map to a Rust type, module, trait
implementation, or a small cohesive group. Record the mapping and
rationale.

**Do not copy decompiled method bodies, translate Java source line by
line, or reproduce substantial original code blocks in Rust.** The
original implementation is a technical and behavioral reference. The
Rust implementation must be independently authored from documented
behavior, data contracts, experiments, and compatibility requirements.

Do not use automated Java-to-Rust conversion as the implementation
method. Automated tools may be used for inventory, metadata extraction,
call-graph generation, or analysis, but generated translations must not
be treated as finished Rust code.

## 3.3 Decompilation and analysis tooling

Inspect what tools are already installed and available locally before
adding anything.

Possible analysis outputs include:

-   Class inventory.
-   Package inventory.
-   Inheritance/interface map.
-   Field and method signature index.
-   Class reference graph.
-   Method call graph, where obtainable.
-   String and resource reference index.
-   Constants inventory.
-   Enum and ID inventory.
-   Serialization and packet class index.
-   Class-to-Rust mapping ledger.

Store generated analysis artifacts in a clearly separated location such
as `docs/reference/index/` or `tools/reference/output/`. Keep large
temporary decompilation outputs out of normal source directories and out
of Git unless they are small, useful, and appropriate to retain.

Decompiled output may be incomplete or misleading. Confirm important
conclusions through bytecode inspection, runtime experiments,
file-format inspection, or controlled comparisons.

## 3.4 Class-by-class work queue

Create and maintain:

-   `docs/reference/CLASS_INVENTORY.md`
-   `docs/reference/CLASS_MAPPING.md`
-   `docs/reference/DEPENDENCY_GRAPH.md`
-   `docs/reference/DECOMPILATION_NOTES.md`
-   `docs/reference/UNMAPPED_CLASSES.md`

Track each relevant class or cohesive class group with:

-   Original class identifier.
-   Package.
-   Role/responsibility.
-   Relevant fields and their meanings.
-   Relevant methods and their contracts.
-   Dependencies.
-   Related resources.
-   Rust destination.
-   Implementation status.
-   Tests and parity evidence.
-   Known differences.

Suggested statuses:

`NOT REVIEWED`, `INDEXED`, `INVESTIGATING`, `SPECIFIED`, `IMPLEMENTING`,
`IMPLEMENTED`, `TESTING`, `VERIFIED`, `BLOCKED`, `NOT APPLICABLE`.

Do not mark a class verified merely because a similarly named Rust file
exists. Verification requires behavior and coverage evidence.

## 3.5 Implementation order

Do not blindly process classes alphabetically. Use the dependency graph
and subsystem dependencies to choose a sensible order.

Prefer foundational classes and shared contracts first. For example:

-   Primitive identifiers, coordinate types, and data structures.
-   Block and item definitions.
-   World and chunk representation.
-   Serialization and persistence.
-   Simulation/update scheduling.
-   Entity and player state.
-   Physics and collision.
-   Client rendering.
-   Network protocol and server behavior.
-   GUI and audio integration.

A class may be investigated early but implemented later if its
dependencies are not ready. Record this rather than forcing a premature
implementation.

## 3.6 Reference code and asset handling

The local reference installation may be inspected for behavior and
technical facts. Do not redistribute the original JAR, extracted
proprietary code, or copyrighted assets in public releases without
appropriate authorization. Keep reference-only material separate from
independently authored project code. Prefer recording metadata, hashes,
class identifiers, signatures, behavioral notes, and test fixtures that
do not contain copied implementation code.

------------------------------------------------------------------------

# 4. Architecture requirements

Build an independent Rust architecture with clear separation between
client, shared simulation, and dedicated server.

## 4.1 Shared simulation

Share authoritative gameplay rules wherever appropriate:

-   Blocks and items.
-   World and chunks.
-   World generation.
-   Lighting.
-   Physics and collision.
-   Entities and AI.
-   Inventory and crafting.
-   Fluids, redstone, and pistons.
-   Serialization.
-   Compatibility rules.

Avoid duplicate client/server gameplay implementations that drift apart.

The server must not require graphics initialization. Shared simulation
must not depend on client rendering.

## 4.2 Client

The client must implement the complete Beta 1.7.3 experience: menus,
singleplayer, multiplayer, world selection and creation, HUD, inventory,
crafting, furnaces, chat, settings, camera, controls, rendering, audio,
and all applicable gameplay.

## 4.3 Dedicated server

The server must be independently executable and headless. It must handle
configuration, world creation/loading/saving, player connections,
simulation, chunk delivery, entity tracking, block updates, inventory
and container synchronization, chat, disconnections, logs, and graceful
shutdown.

## 4.4 Rust technology

Inspect the repository and installed toolchain before choosing
dependencies. Potential choices include `wgpu`, `winit`, `image`,
`serde`, `tracing`, `thiserror`, `anyhow`, and an appropriate networking
runtime. These are options, not mandatory requirements.

Choose stable libraries that work in the available offline environment.
Record architectural decisions in `docs/DECISIONS.md`. Avoid unnecessary
crates and excessive abstraction.

------------------------------------------------------------------------

# 5. Required feature scope

Every applicable Beta 1.7.3 subsystem must be implemented and validated.

## 5.1 Rendering

Investigate and reproduce:

-   Block faces, visibility, chunk meshes, texture atlas, UV
    orientation, filtering, and animated textures.
-   Alpha and transparency, water, lava, glass, foliage, leaves, and
    grass.
-   Sky, fog, clouds, sun, moon, stars, weather, rain, snow where
    applicable, and particles.
-   Entity and player models, held items, first-person and third-person
    views, hands, camera, view bobbing, and clipping.
-   World lighting, GUI, text, crosshair, HUD, and debug display.

Do not substitute modern rendering behavior merely because it is easier.
Measure the output.

## 5.2 World generation

Investigate and reproduce:

-   Seed processing and Java-compatible random behavior where required.
-   Noise generation and octave behavior.
-   Terrain height and biome selection/transitions.
-   Surface materials, bedrock, water, lakes, caves, ores, trees,
    vegetation, flowers, mushrooms, and dungeons.
-   Chunk population order, cross-chunk dependencies, and spawn
    location.

Compare identical seeds against the reference using block data,
heightmaps, biome data, structures, and screenshots. Do not rely only on
visual resemblance.

## 5.3 Chunks and world data

Implement chunk dimensions, coordinates, indexing, negative coordinates,
loading/unloading, generation, meshing, visibility, updates,
serialization, persistence, and boundary behavior. Test negative
positions and chunk edges explicitly.

## 5.4 Lighting

Implement sky light, block light, propagation, attenuation, opacity,
light removal, recalculation, chunk-boundary propagation, daylight
changes, and historical light-source behavior. Compare numerical light
values and measured rendered brightness.

## 5.5 Player physics

Implement movement, acceleration, gravity, jumping, collision boxes,
ground detection, swimming, lava movement, climbing, falling, friction,
slipperiness, knockback, damage movement, fall damage, respawning, and
camera behavior.

Record position and velocity over time in controlled experiments.
Compare movement trajectories and collision outcomes. Do not import
modern movement constants.

## 5.6 Blocks

Implement every block present in Beta 1.7.3. Track IDs, metadata,
hardness, resistance, material, collision, transparency, opacity, light
behavior, textures, drops, placement, breaking, neighbor updates,
sounds, and interactions. Special blocks need special behavior; do not
force everything through an oversimplified universal implementation.

## 5.7 Items and inventory

Implement all applicable items, stack limits, durability, tool
effectiveness, usage, drops, pickup, inventory slots, hotbar, armor,
stacking, splitting, equipment, consumption, and item interactions.

## 5.8 Crafting and furnaces

Implement personal crafting, crafting tables, historical recipe matching
and output, ingredient consumption, furnaces, fuel, smelting, cooking
duration, furnace state, and synchronization. Verify recipes against
Beta 1.7.3 rather than modern documentation.

## 5.9 Redstone and pistons

Implement historical redstone dust, torches, repeaters, wire
connections, power propagation, update ordering, timing, circuits,
normal and sticky pistons, extension/retraction, piston heads, moving
blocks, push limits, activation, neighbor updates, and known edge cases.

## 5.10 Fluids

Implement water and lava, source and flowing blocks, flow direction and
distance, update scheduling, fluid interactions, block/entity
interactions, and chunk-boundary behavior.

## 5.11 Entities and AI

Verify the exact Beta 1.7.3 entity roster. Implement applicable passive
and hostile entities, lifecycle, position, rotation, velocity,
collision, spawning, despawning, damage, death, drops, serialization,
tracking, and AI. Do not introduce entities or mechanics from later
versions. In particular, do not accidentally include later-added
entities such as Endermen.

## 5.12 Survival and environment

Implement historical health, damage, death, respawning, food/healing
behavior applicable to this version, armor, fire, drowning, suffocation,
fall damage, difficulty, day/night, weather, and mob behavior. Verify
each mechanic against the reference.

## 5.13 Audio

Implement music, ambient sounds, block sounds, footsteps, entity/player
sounds, weather, GUI and item sounds, positional audio, attenuation,
volume settings, and sound randomization. Use reference resources where
legally permitted and document unavailable resources.

## 5.14 GUI

Reproduce the main menu, singleplayer/multiplayer menus, world
creation/selection/deletion, options, video settings, controls, sound
settings, pause menu, inventory, crafting, furnace, chat, HUD, debug
display, death, disconnect, and error screens. Measure coordinates,
dimensions, font metrics, colors, and scaling.

## 5.15 Persistence

Investigate and reproduce the applicable Beta 1.7.3 NBT and region/chunk
storage behavior. Implement world metadata, seed, player data,
inventory, entities, chunks, block data, lighting, heightmaps,
containers, furnaces, world time, spawn position, and other applicable
persisted state.

Support original Beta 1.7.3 world loading and compatible world output
wherever the original format permits. Do not make a new incompatible
format the only storage option. Test interrupted saves and corrupt data
handling.

------------------------------------------------------------------------

# 6. Multiplayer protocol and server parity

Investigate the exact Beta 1.7.3 protocol. Do not assume modern protocol
documentation applies.

Document and implement connection establishment, handshake, login,
protocol version, packet IDs and layouts, framing, integer/string
encoding, keepalive, disconnect, player identification, world
initialization, chunk transfer, block updates, entity updates, movement,
chat, inventory, containers, spawning, and player destruction.

The long-term compatibility goals are:

1.  Unmodified Beta 1.7.3 client connects to the Rust server.
2.  Rust client connects to an original compatible Beta 1.7.3 server.
3.  Gameplay remains synchronized and behaves correctly.

Initially prioritize offline loopback testing. Do not claim
compatibility that has not been demonstrated.

The server must remain authoritative for appropriate world state and
validate client actions without introducing behavior that breaks
historical compatibility.

------------------------------------------------------------------------

# 7. Mandatory visual parity workflow using PIL

The agent does not have reliable visual inference. **Do not claim visual
parity from unaided visual impressions.** Use Python and Pillow (PIL) to
capture, measure, and compare screenshots.

## 7.1 Controlled captures

Control and record resolution, window size, GUI scale, FOV, camera
position/rotation, player position, seed, world time, weather, graphics
settings, render distance, inventory state, selected hotbar slot, and
lighting.

Capture equivalent reference and Rust states.

## 7.2 Required scenarios

Build a repeatable capture set for:

-   Main menu and world selection.
-   Default terrain, forests, plains, deserts, oceans, and mountains.
-   Caves and torch-lit rooms.
-   Day, night, and weather.
-   Water, lava, glass, leaves, and grass.
-   First-person and third-person views.
-   Inventory, crafting, furnace, chat, and pause menu.
-   Entities, particles, clouds, sky, and fog.

Add scenarios as systems are implemented.

## 7.3 Comparison tool

Build reusable PIL tooling that supports:

-   Dimension checks and RGB/RGBA normalization.
-   Pixel comparison.
-   Mean absolute error (MAE).
-   Root mean squared error (RMSE).
-   Maximum channel error.
-   Percentage of identical pixels.
-   Threshold-based matching.
-   Difference images and alpha overlays.
-   Region-of-interest comparison and cropping.
-   Histograms, edge comparisons, and color distribution comparisons.

Produce JSON and Markdown reports.

Store results in a structure such as:

``` text
tests/visual/results/<system>/<scenario>/
    reference.png
    candidate.png
    overlay.png
    difference.png
    report.json
    report.md
```

Example report shape:

``` json
{
  "reference": "reference.png",
  "candidate": "candidate.png",
  "resolution_match": true,
  "mae": 0.0,
  "rmse": 0.0,
  "max_channel_error": 0,
  "identical_pixel_percentage": 100.0
}
```

These are example values, not expected results.

Investigate the cause of differences: geometry, UVs, textures, camera,
lighting, colors, fog, rasterization, fonts, or animation timing. Do not
blindly optimize metrics when capture conditions differ. For
deterministic static scenes, pursue extremely close pixel parity.

------------------------------------------------------------------------

# 8. Behavioral parity tests

Build repeatable tests with initial conditions, input sequences,
expected transitions, observed results, numerical tolerances, reference
evidence, and known differences.

Required test families include:

-   Movement trajectories and collision.
-   Jump trajectory and landing.
-   World generation by identical seed.
-   Block placement/breaking and neighbor updates.
-   Lighting propagation.
-   Fluid updates.
-   Redstone and piston behavior.
-   Inventory and crafting.
-   Entity AI and lifecycle.
-   Save/reload equivalence.
-   Protocol serialization.
-   Local multiplayer synchronization.

Use numerical and binary comparisons where appropriate.

------------------------------------------------------------------------

# 9. Documentation requirements

Documentation is a core deliverable and must be maintained throughout
development.

Create and maintain at least:

``` text
docs/
  INDEX.md
  ARCHITECTURE.md
  ROADMAP.md
  PROGRESS.md
  DECISIONS.md
  REFERENCE_BUILD.md
  ASSET_INVENTORY.md
  PARITY_STATUS.md
  KNOWN_DIFFERENCES.md
  TESTING_STRATEGY.md
  PERFORMANCE.md
  COMPATIBILITY.md
  reference/
    CLASS_INVENTORY.md
    CLASS_MAPPING.md
    DEPENDENCY_GRAPH.md
    DECOMPILATION_NOTES.md
    UNMAPPED_CLASSES.md
    experiments/
  systems/
    rendering.md
    world_generation.md
    chunks.md
    lighting.md
    physics.md
    entities.md
    blocks.md
    items.md
    inventory.md
    crafting.md
    redstone.md
    pistons.md
    fluids.md
    audio.md
    networking.md
    server.md
    persistence.md
    gui.md
  parity/
    visual.md
    gameplay.md
    networking.md
    world_generation.md
    server.md
```

Adapt the layout to the existing repository. Do not create empty
documents just to satisfy a tree; populate them with useful content.

## 9.1 System documentation

Every major subsystem document should cover:

1.  Purpose.
2.  Original reference behavior.
3.  Relevant class identifiers and signatures.
4.  Behavioral observations.
5.  Data structures and numerical values.
6.  Update order.
7.  Edge cases.
8.  Rust architecture.
9.  Implementation status.
10. Test coverage and evidence.
11. Known discrepancies.
12. Remaining work.

## 9.2 Experiment template

``` markdown
# Experiment: <name>

## Objective
## Reference build
## Initial conditions
## Procedure
## Measurements
## Results
## Repeated trials
## Conclusion
## Confidence: CONFIRMED / HIGH / MEDIUM / LOW / UNVERIFIED
## Rust implementation implications
## Related tests
```

Never record an assumption as a confirmed fact.

## 9.3 Progress and parity ledgers

`docs/PROGRESS.md` must contain overall status, completed work, active
task, recent batches, blockers, build/test results, parity results, and
the exact next task.

`docs/PARITY_STATUS.md` must track individual features and class
mappings using:

`NOT INVESTIGATED`, `INVESTIGATING`, `DOCUMENTED`, `IMPLEMENTING`,
`IMPLEMENTED`, `TESTING`, `VERIFIED`, `BLOCKED`, `KNOWN DIFFERENCE`.

A file existing is not evidence of parity. A feature is verified only
when supported by appropriate tests and reference evidence.

------------------------------------------------------------------------

# 10. Batched testing strategy

Do not run the entire test suite after every small edit. Test in
coherent batches.

**Level 1 --- Targeted tests:** Run after a meaningful implementation
batch, such as chunk indexing, NBT serialization, packet encoding,
collision, or UV mapping.

**Level 2 --- Subsystem integration:** Run when a subsystem reaches a
milestone, such as complete chunk generation/loading,
movement/collision, inventory interaction, or server login.

**Level 3 --- Cross-system integration:** Run when related systems are
connected, such as world generation + chunks + lighting + rendering, or
physics + entities + networking.

**Level 4 --- Full regression:** Run at major milestones, release
candidates, and before completion. Do not run constantly.

Every regression must be reproduced, documented, prioritized,
investigated, fixed, and covered by a regression test. Never delete
failing tests or weaken tolerances merely to obtain a passing result.

Reuse previous comparison results only when the code, reference build,
and capture conditions are unchanged.

------------------------------------------------------------------------

# 11. Performance, stability, and code quality

Measure chunk generation, meshing, rendering, memory, entity simulation,
world loading/saving, network throughput, server tick duration, and
CPU/GPU use.

Correctness comes first. Optimize only when behavior remains equivalent.

Handle missing assets, corrupt worlds, invalid configuration, network
disconnects, unexpected packets, invalid player state, failed saves,
graphics/audio initialization failures, and shutdown during active
operations. Never silently discard world data.

Use idiomatic Rust, clear ownership, explicit error handling, sensible
module boundaries, consistent naming, documented public interfaces, and
typed constants for important historical values. Avoid unnecessary
cloning, global mutable state, unsafe code, unbounded tasks, unexplained
magic numbers, and placeholder features marked complete.

Document non-obvious historical quirks and compatibility decisions. Do
not comment every obvious line.

------------------------------------------------------------------------

# 12. Milestones

Work through these milestones in dependency-aware order. Investigate
future areas in parallel where useful, but do not mark a milestone
complete prematurely.

## M0 --- Repository and reference discovery

Inspect repository, Git, Rust toolchain, Prism installation, exact
reference JAR, logo, assets, and current project state. Create class
inventory, dependency map, architecture, documentation, and testing
methodology.

## M1 --- Core foundation

Workspace, entry points, configuration, logging, errors, window/input,
timing, main loop, and resource management.

## M2 --- Reference mapping and asset pipeline

Class inventory, class-to-Rust mapping, dependency graph, asset
inventory, texture/audio/font loading, and reference tooling.

## M3 --- Rendering foundation

Texture atlas, camera, world rendering, sky, fog, lighting foundation,
and GUI renderer.

## M4 --- World and chunk foundation

Block registry, chunk representation, coordinate system, deterministic
generation, meshing, visibility, loading, and storage.

## M5 --- Core gameplay

Player movement, physics, collision, block selection/breaking/placement,
drops, inventory, health, and survival.

## M6 --- World simulation

Lighting, fluids, redstone, pistons, crafting, furnaces, containers, and
scheduled updates.

## M7 --- Entities and environment

Entity framework, applicable passive/hostile mobs, AI, combat, weather,
particles, audio, and day/night.

## M8 --- Complete singleplayer

Menus, world creation/selection, persistence, settings, HUD,
inventory/crafting/furnace UI, death, and respawn.

## M9 --- Protocol and local multiplayer

Packet definitions, connection handling, offline login path,
player/chunk/entity synchronization, chat, inventory, block updates, and
disconnect handling.

## M10 --- Dedicated server

Headless runtime, configuration, world management, player management,
simulation, persistence, local multiplayer, logging, and graceful
shutdown.

## M11 --- Full parity and compatibility

Visual, behavioral, world-generation, save-format, protocol, and
multiplayer comparisons; regression and performance testing;
documentation review.

------------------------------------------------------------------------

# 13. Required acceptance criteria

Do not declare the project complete until evidence supports all
applicable criteria.

## Client

-   [ ] Complete Beta 1.7.3 client.
-   [ ] Correct reference assets and branding.
-   [ ] Main menu and all applicable screens.
-   [ ] Complete singleplayer.
-   [ ] World creation, loading, saving, and deletion.
-   [ ] World generation parity.
-   [ ] Blocks and items.
-   [ ] Player physics and collision.
-   [ ] Lighting and fluids.
-   [ ] Redstone and pistons.
-   [ ] Inventory, crafting, and furnaces.
-   [ ] Entities and AI.
-   [ ] Audio and GUI.
-   [ ] Visual comparison reports.
-   [ ] Behavioral parity tests.

## Dedicated server

-   [ ] Independent executable.
-   [ ] Headless operation.
-   [ ] Offline operation.
-   [ ] World generation/loading/saving.
-   [ ] Local connections and multiple players.
-   [ ] Player, entity, and chunk synchronization.
-   [ ] Block interactions.
-   [ ] Inventory and containers.
-   [ ] Chat.
-   [ ] Disconnect and reconnect.
-   [ ] Graceful shutdown.

## Compatibility

-   [ ] Original Beta 1.7.3 client to Rust server.
-   [ ] Rust client to original Beta 1.7.3 server.
-   [ ] Original worlds load in Rust.
-   [ ] Compatible Rust-generated worlds load in the original client
    where format permits.
-   [ ] Multiplayer gameplay parity.
-   [ ] Offline testing complete.
-   [ ] Online authentication limitation accurately documented.

## Engineering and documentation

-   [ ] Class inventory and dependency graph.
-   [ ] Class-to-Rust mapping and status.
-   [ ] Architecture and system documentation.
-   [ ] Reference experiments.
-   [ ] Testing and parity evidence.
-   [ ] Known differences.
-   [ ] Performance notes.
-   [ ] Build and execution instructions.
-   [ ] Final compatibility report.

Only check a box when evidence exists.

------------------------------------------------------------------------

# 14. Session handoff and resumption

If the execution environment forcibly ends a session, first leave the
project in a consistent state:

-   Save source changes.
-   Run the relevant targeted tests when possible.
-   Commit completed coherent work.
-   Update progress and parity ledgers.
-   Record blockers and unresolved failures.
-   Record the current class/subsystem being implemented.
-   Record the exact next action and relevant file paths.
-   Ensure the next iteration can resume without repeating completed
    investigation.

At the start of the next iteration, read the documentation and inspect
the actual code and Git state. Do not blindly trust the previous
handoff.

------------------------------------------------------------------------

# 15. Final engineering philosophy

Melon b1.7.3 is a preservation and reimplementation project.

Use the original JAR as a structured reference. Use class metadata and
decompiled analysis to establish coverage, relationships, and behavior.
Reconstruct the responsibilities of classes in Rust in a deliberate,
traceable sequence. Preserve useful class-to-module correspondence
without mechanically translating or copying implementation code.

The original Beta 1.7.3 runtime establishes the behavioral target. The
Rust code establishes an independently authored technical
implementation.

When convenience conflicts with historical accuracy, choose historical
accuracy.

When a discrepancy appears, investigate it.

When behavior is uncertain, document uncertainty.

When a feature is incomplete, mark it incomplete.

When a test fails, investigate it.

When a task is blocked, work on another task.

When a batch is complete, commit it and continue.

**Do not wait for further user input for ordinary engineering decisions.
Do not voluntarily stop while meaningful project work remains. Do not
treat a working prototype as completion.**

The ultimate objective is a complete, independently implemented,
Rust-native Minecraft Beta 1.7.3 client and dedicated server with
demonstrable visual, behavioral, world-generation, persistence, and
networking parity.

------------------------------------------------------------------------

# END OF MISSION DIRECTIVE
