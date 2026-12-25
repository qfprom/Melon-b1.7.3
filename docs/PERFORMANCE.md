# Performance

A speed-up may never change a result. Every change below left the benchmark digests and the harnesses as they were.

## Measuring

`cargo run --release -p melon-core --example perf_bench -- [gen fill save idle walk fly trip nether stream] [--runs N] [--ticks N] [--radius N]
[--chunks N]`
runs the game rules without a window: fixed seeds, scripted walking and flight, Far render distance (29x29 chunks).
It prints time, allocations, light work and memory. All scenarios but `stream` end with `hash=`, a digest of blocks,
light, heights, entities, tile entities, scheduled ticks, events and random states. Two builds that do the same print
the same digest; compare it before looking at times.

`cargo run --release -p melon-client --example frame_bench -- [seconds] [--still]` times whole frames of the real
client at Far, 1280x720, without a window. The game clock moves 1/60 s per frame, so every run plays the same ticks.

Times are given in Mcycles, the processor cycles the measuring thread really used. Wall time also counts waiting for
a processor, and on a busy PC it can be off by a factor of ten. Run both builds in turn, several times, and compare
the lowest values. When building two versions of the source into one target folder, touch the files first: `git archive`
keeps old dates, and cargo then takes the other version's library for current.

## Results

The rules of the game: `swarm/core-int` before and after the merge of this work (809ec01), lowest of three alternating
runs on a PC busy with other builds. All digests are equal. 2.4 Mcycles are about 1 ms here, so a tick may take
121 Mcycles before the game falls behind.

| Mcycles | before: median, p99, worst | after: median, p99, worst |
| --- | --- | --- |
| tick, standing still | 7.5, 28.7, 51.6 | 2.5, 16.1, 27.4 |
| tick, walking | 8.0, 35.2, 64.7 | 2.5, 24.4, 42.7 |
| tick, flying (loads chunks) | 23.6, 54.0, 302.0 | 18.5, 42.2, 276.8 |
| tick, Nether | 6.0, 16.0, 20.0 | 2.1, 10.5, 18.6 |
| generate a bare chunk | 3.7, 5.3, 5.8 | 1.4, 2.6, 3.4 |
| light a chunk | 1.1, 6.5, 10.5 | 1.0, 5.6, 9.1 |

| | before | after |
| --- | --- | --- |
| save a chunk, wall time | 0.77 ms | 0.41 ms |
| save it again, wall time | 0.87 ms | 0.39 ms |
| load a chunk, median | 0.31 Mcycles | 0.29 Mcycles |
| memory per loaded chunk | 124 KB | 109 KB |

The client's frames at Far, two runs standing still and one running, main thread only:

| Mcycles, median | before | after |
| --- | --- | --- |
| frame without a tick, standing still | 34.1 and 27.3 | 20.4 and 23.6 |
| frame with a tick, standing still | 46.6 and 45.8 | 33.5 and 40.5 |
| frame without a tick, running | 29.3 | 22.4 |
| frame with a tick, running | 48.3 | 39.9 |

## Long trips

Chunks stay loaded once visited, as in Beta. `perf_bench trip` flies straight on at 20 blocks a second through a saved
world. The table shows the last 400 ticks before each size, from one run. Making the chunks is not part of these ticks.

| loaded chunks | tick: median, worst (Mcycles) | autosave tick: median, worst (Mcycles) | memory |
| --- | --- | --- | --- |
| 1,000 | 11.6, 298.9 (the first tick) | 33.3, 42.7 | 102 MB |
| 3,000 | 9.8, 34.6 | 42.1, 60.9 | 253 MB |
| 6,000 | 7.8, 24.8 | 47.5, 73.7 | 490 MB |

Only memory grows, by about 80 KB a chunk. The one thing that looks at all chunks is the choice of those to save, every
40 ticks: 0.05 ms below 1,000 chunks, 0.5 ms above 5,000. The rest of an autosave tick is writing 24 chunks. The client
keeps nothing for each loaded chunk: its sections are a fixed grid, and its colours and climates have a limit.

The game case `flight` did get slower with every tick, but in the probe: it jumps ahead faster than the land can settle,
until 1.5 million block ticks wait, and the probe wrote each of them as text after every tick. It now hashes them
without that. The same output takes 21 s, not 137 s.

## What was done

- Chunks are found through a 64x64 table, not a hash map (`world/chunk_map.rs`).
- Random ticks read all 80 cells of a chunk at once. Each chunk knows which of its layers hold blocks that take
  random ticks, and the others are not read at all. After every block tick the remaining cells are looked at again,
  so draws and ticks keep their order. Code that writes to `Chunk::blocks` must use `Chunk::note_block` or
  `ChunkMap::get_mut`, which forgets what was noted.
- Light works on columns and reads neighbours only when they can matter.
- Scheduled ticks are kept in one queue for each due time.
- Terrain noise uses byte tables and takes no jumps that depend on random numbers.
- The chunks of one save are packed on up to 8 threads and written in order by one.
- The client's sections are a plain list in the order of Beta's array. Blocks are copied column by column.
- A section keeps its mesh when nothing in it looks different. A new world has many lakes and lava pools that settle,
  which changes flowing liquid to still for minutes without a visible difference: 10 s after the start, 80 to 98% of
  all rebuilds made the mesh that was there already. They still count as chunk updates on the debug screen, because
  Beta does rebuild them.

## What is left

- The frame does not wait for the mesh threads. When it is slow on a busy PC, it lacks a processor. Its largest part is
  wgpu turning about 2000 draw calls into GPU commands (18% of the frame), then copying blocks and uploading meshes
  while chunks load.
- The slowest ticks are those that load many chunks at once, as Beta does on entering a world, and nights with many
  monsters looking for their way.
- Removing an entity moves all that follow it in the list. This shows when much sand falls.
- Scheduled ticks spend most of their time in the set of waiting ticks (cache misses).
- Entities allocate about 1500 times a tick, mostly for collision boxes.
