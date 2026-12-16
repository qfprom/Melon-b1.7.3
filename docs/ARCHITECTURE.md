# Architecture

- `melon-core`: all game rules and state. Headless.
- `melon-client`: window, input, rendering, GUI, audio.
- `melon-server`: headless host and networking.

## Target shape (built in C1 to C3)

- `Game` owns the world and entities and advances in 20 TPS ticks.
- Inputs are commands (move, break, place, click slot). Changes come out as events (block changed, entity moved).
- Singleplayer calls `Game` in-process. The server (C16) maps the same commands and events to Beta packets,
  so nothing is implemented twice.
- Chunk generation and meshing run on worker threads.
- Rendering reads game state and never changes it.

No new crates unless a module clearly needs one.
