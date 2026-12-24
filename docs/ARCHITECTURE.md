# Architecture

| Crate | Job |
|---|---|
| `melon-core` | All game rules and state: world, blocks, items, entities, dimensions, saves, protocol. No window, graphics or audio. |
| `melon-client` | Window, input, rendering, screens, sound. Plays single player on the core, or joins a server. |
| `melon-server` | Dedicated server for protocol 14, without a window. |

## Core

- `game` runs one single player world: the world, the local player and the chunks around him, 20 ticks a second.
- `world` holds chunks, light, scheduled ticks, entities and time. `block`, `item`, `entity`, `tile_entity`, `container` and
  `dimension` hold the rules.
- `worldgen`, `caves`, `populate` and `noise` make the land. `dimension` makes the Nether.
- `save`, `region` and `nbt` read and write worlds in Beta's own format.
- `packets` and `net` are the protocol, for client and server.
- What the simulation wants heard or seen comes out as `events`.

## Client

- `app` is the client itself. `host` gives it a window or an offscreen target.
- `play` is the running game behind it: `play/local.rs` on the core, `play/remote.rs` over the network.
- `render` draws the world with `wgpu`, `entity_render` the entities, `gui` every screen, `audio` plays the sounds.
- `extras` holds our own additions, only with the cargo feature of that name ([`EXTRAS.md`](EXTRAS.md)).
- Textures, font, texts and sounds are read from the player's own copy of Beta at runtime.

## Rules

- Single player calls the core directly, without a server in between.
- Rendering reads game state and never changes it.
- One rule lives in one place. The server ticks the core's own `World`, one for each dimension (`crates/server/src/worlds.rs`),
  and adds only what players on a network need.
- No new crate unless a module clearly needs one.
