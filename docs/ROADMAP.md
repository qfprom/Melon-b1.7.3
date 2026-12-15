# Roadmap (dependency-aware)

This follows GOAL.md milestones. Status reflects reality (early).

## M0 - Repository and reference discovery (IN PROGRESS)
- [x] Inspect repo/git/toolchain
- [x] Locate Prism Launcher + Beta 1.7.3 reference instance/JAR
- [x] Record reference JAR metadata (path/size/SHA-256)
- [x] Copy/inspect official logo (WebP 268x268 RGBA)
- [x] Extract class/resource inventory from reference JAR
- [x] Create initial docs + workspace skeleton
- [x] Generate named-class javap signatures + string seed index
- [~] Build richer reference index (signatures/constants/strings/resource refs) using local tools (named classes + string seeds done; obfuscated class signature sweep pending)
- [ ] Establish class-to-module mapping workflow and first mapped subsystems

## M1 - Core foundation (IN PROGRESS)
- [x] Minimal workspace crates compile
- [x] Basic error/logging/config primitives in melon-core`n- [x] Fixed 20 TPS tick clock + tests
- [x] Headless server bootstrap binary with bounded smoke mode
- [ ] Full CLI/config/logging polish
- [ ] Window/input/timing/render loop (client)
- [ ] Resource management
- Workspace crates, config, logging, error types, time/tick loop, headless server main, client main/window stub

## M2+ (NOT STARTED)
See GOAL.md for full milestone definitions (rendering, world/chunks, gameplay, simulation, entities, singleplayer, protocol, dedicated server, full parity).

