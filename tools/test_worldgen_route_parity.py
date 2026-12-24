#!/usr/bin/env python
"""Harness: land that appears while a player travels, in the real client and in Melon.

    python tools/test_worldgen_route_parity.py [-v] [route name regex ...]

Both sides play the same route with the machinery of tools/test_game_parity.py: the client's own tick, its own
start of a world and its own chunk cache against Melon's Game. After every tick the scheduled ticks, tile
entities (chest contents, spawner mobs), entities and random generators are compared, and every 20 ticks all
blocks, metadata, light and heights of all loaded chunks. Chunks load at the start of the world, around the
player, wherever a rule looks, and in view, so neighbours arrive in the order of the route and not of a grid.

Not covered: the real renderer decides from frame times which chunks in view it makes next. Here both sides
make those nearest first.
"""
import re, sys
from concurrent.futures import ThreadPoolExecutor
import test_game_parity as game
from game_cases import lines
from test_worldgen_parity import BIOME_AREAS

VIEW = 4
# The routes start high in the air. This much health survives the fall.
STURDY = "health 5000"


def walk(steps):
    """Walk with changing keys, jumping often, and look around."""
    out = []
    for n in range(steps):
        keys = ("fj", "f", "flj", "frj", "fj")[n % 5]
        out += [f"move {k} 1" for k in keys] + [f"turn {(150, -260, 90, 400, -170)[n % 5]} 0", "tick 40"]
        out += [f"move {k} 0" for k in keys] + [f"view {VIEW}"]
    return out


def fly(steps, dx, dz, view=VIEW):
    """Cross the land at height 100, `dx` and `dz` blocks per tick, turning a corner halfway."""
    out = []
    for n in range(steps):
        if n == steps // 2:
            dx, dz = -dz, dx
        out += [f"tp {dx} 1 {dz}", "tick 1"] + ([f"view {view}"] if n % 8 == 7 else [])
    return out


def routes():
    yield lines("spawn-walk", 42, "difficulty 0", *walk(15))
    yield lines("spawn-walk-fast", 1234, "difficulty 0", "fancy 0", *walk(15))
    yield lines("spawn-fly", 7, "difficulty 0", "tp 0 60 0", STURDY, *fly(200, 3, 1))
    yield lines("no-view-fly", 99, "difficulty 0", "tp 0 60 0", STURDY, *fly(200, 4, -3, 0))
    yield lines("mobs-fly", 404, "difficulty 2", "tp 0 60 0", STURDY, *fly(200, -3, 2))
    # The land around a dead player goes on until he respawns.
    yield lines("dead", 1337, "difficulty 0", "tp 0 60 0", f"view {VIEW}", "tick 160", "respawn", "tick 40")
    for biome, areas in BIOME_AREAS.items():
        name = biome.lower().replace(" ", "-")
        for (seed, cx, cz), kind in zip(areas, ("walk", "fly")):
            there = [f"goto {cx * 16 + 8} 100 {cz * 16 + 8}", STURDY, f"view {VIEW}"]
            moves = walk(10) if kind == "walk" else fly(120, 2, 3)
            yield lines(f"{name}-{kind}", seed, "difficulty 0", *there, *moves)
    # Snow lies on leaves only with fast graphics. The option can change on the way.
    for biome in ("Taiga", "Tundra"):
        seed, cx, cz = BIOME_AREAS[biome][1]
        yield lines(f"{biome.lower()}-fast", seed, "difficulty 0", "fancy 0", f"goto {cx * 16 + 8} 100 {cz * 16 + 8}", STURDY, f"view {VIEW}", *fly(100, 3, 2), "fancy 1", *fly(60, 2, 3))


def main():
    verbose = "-v" in sys.argv
    wanted = [a for a in sys.argv[1:] if not a.startswith("-")]
    scripts = [r for r in routes() if not wanted or any(re.search(w, r.split()[1]) for w in wanted)]
    if not scripts:
        sys.exit("worldgen-route: no route matches")
    game.build()
    failed = compared = 0
    with ThreadPoolExecutor(2) as pool:
        for script, (count, problem, tick) in zip(scripts, pool.map(game.check, scripts)):
            failed += bool(problem)
            compared += count
            print(f"{'FAIL' if problem else 'ok  '} {script.split()[1]:22} {count:6} lines" + (f"  {problem}" if problem else ""), flush=True)
            if verbose and tick is not None:
                game.explain(script, tick)
    print(f"worldgen-route: {len(scripts) - failed}/{len(scripts)} routes identical, {compared} lines compared")
    sys.exit(bool(failed))


if __name__ == "__main__":
    main()
