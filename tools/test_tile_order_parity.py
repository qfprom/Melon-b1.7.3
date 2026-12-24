"""Harness: the order tile entities tick in, real Beta 1.7.3 vs Melon.

Spawners, furnaces, moving pistons, note blocks, dispensers and chests share one world. They draw from the
same random generator and push, light or break each other, so a wrong order shows up in the output.
Chunks leave and come back from their save, and tile entities come and go during the pass.

Usage: python tools/test_tile_order_parity.py [--cases N] [--seed N] [--only NAME] [--shrink]
Exits 1 on any difference.
"""
from circuit_harness import Case, main

BOX = (0, 60, 0, 23, 76, 23)
WIRE, TORCH, REPEATER, LEVER = 55, 76, 93, 69
PISTON, STICKY, SPAWNER, FURNACE, NOTE, DISPENSER, CHEST = 33, 29, 52, 61, 25, 23, 54
MOBS = ("Pig", "Zombie", "Skeleton", "Creeper", "Spider", "Cow", "Sheep", "Chicken", "Slime", "PigZombie")
SMELTS = ((15, 0), (4, 0), (12, 0), (337, 0), (319, 0), (17, 1), (1, 0))
FUELS = (263, 5, 280, 6, 327)


def board(name):
    return Case(name, BOX).fill(0, 63, 0, 23, 63, 23).add("ent", 1, "player", 12.5, 66.5, 12.5)


def spawner(c, at, mob="Pig", delay=20):
    c.add("set", *at, SPAWNER, 0).add("spawner", *at, mob, delay)


def furnace(c, at, item=(15, 0), fuel=263, count=2):
    c.add("set", *at, FURNACE, 3).add("put", *at, 0, item[0], count, item[1]).add("put", *at, 1, fuel, count, 0)


def pusher(c, at, block=PISTON, facing=5):
    """A piston with a lever on the block behind it. Returns the lever."""
    x, y, z = at
    c.add("place", x, y, z, block, facing, 0).add("set", x, y - 1, z, 1, 0)
    c.add("set", x - 1, y, z, 1, 0).add("place", x - 1, y + 1, z, LEVER, 1, 0).add("set", x, y + 1, z, WIRE, 0)
    return x - 1, y + 1, z


def fixed():
    out = []
    parts = ("spawner", "furnace", "piston")
    for order in ((0, 1, 2), (0, 2, 1), (1, 0, 2), (1, 2, 0), (2, 0, 1), (2, 1, 0)):
        c = board("made_" + "_".join(parts[i] for i in order))
        lever = None
        for i in order:
            if i == 0:
                spawner(c, (10, 64, 10), "Pig", 3)
            elif i == 1:
                furnace(c, (12, 64, 10))
            else:
                lever = pusher(c, (6, 64, 10))
                c.add("set", 7, 64, 10, 1, 0)
        c.add("set", 8, 64, 11, NOTE, 0)
        for wait in (1, 2, 3, 5, 1):
            c.add("use", *lever).add("tick", wait)
        out.append(c.add("tick", 30))

    # A spawner stops when the player has left, but not when he died and has not respawned.
    for player in ("here", "none", "body"):
        c = board(f"spawner_{player}")
        spawner(c, (10, 64, 10), "Zombie", 5)
        if player != "here":
            c.add("ent", 1, player)
        out.append(c.add("tick", 60))
    for mob in MOBS + ("Squid", "Ghast", "Wolf", "Nothing"):
        c = board(f"mob_{mob}")
        spawner(c, (10, 64, 10), mob, 2)
        out.append(c.add("tick", 12))
    c = board("spawner_crowd").add("set", 10, 64, 10, SPAWNER, 0)
    for _ in range(8):
        c.add("spawner", 10, 64, 10, "Pig", 0).add("tick", 1)
    out.append(c)

    # The furnace swaps its own block while the pass runs. The piston lands beside it in the same tick.
    for first in (True, False):
        c = board(f"swap_{first}")
        if first:
            furnace(c, (8, 64, 10), count=1, fuel=280)
        lever = pusher(c, (6, 64, 10), STICKY)
        if not first:
            furnace(c, (8, 64, 10), count=1, fuel=280)
        c.add("set", 8, 65, 10, NOTE, 0)
        for wait in (1, 1, 1, 2, 3, 1, 120, 3, 200):
            c.add("use", *lever).add("tick", wait)
        out.append(c)

    # Two pistons, one landing where it sets off the other: a tile entity is added during the pass.
    for turn in (0, 1):
        c = board(f"chain_{turn}")
        first = pusher(c, (4, 64, 8 + 4 * turn))
        c.add("set", 5, 64, 8 + 4 * turn, 1, 0).add("place", 6, 65, 8 + 4 * turn, TORCH, 1, 0)
        c.add("place", 7, 64, 8 + 4 * turn, STICKY, 5, 0).add("set", 8, 64, 8 + 4 * turn, NOTE, 0)
        spawner(c, (12, 64, 10), "Pig", 200)
        for wait in (3, 3, 1, 2, 6):
            c.add("use", *first).add("tick", wait)
        out.append(c)

    # Removed while waiting its turn, and replaced at once.
    for block in (SPAWNER, FURNACE, DISPENSER, CHEST, 0, 1):
        for wait in (0, 1):
            c = board(f"replaced{block}_{wait}")
            spawner(c, (10, 64, 10), "Pig", 100)
            furnace(c, (11, 64, 10))
            spawner(c, (12, 64, 10), "Zombie", 100)
            c.add("tick", 2).add("dig", 10, 64, 10).add("dig", 11, 64, 10)
            if wait:
                c.add("tick", 1)
            c.add("set", 10, 64, 10, block, 0).add("set", 11, 64, 10, SPAWNER, 0)
            out.append(c.add("tick", 25))

    # Back from the save: a chunk hands over its tile entities in the order of its hash map.
    spots = [(1, 64, 1), (9, 64, 3), (4, 66, 12), (14, 64, 14), (15, 70, 0), (0, 65, 15), (7, 64, 7), (7, 68, 7), (12, 64, 2)]
    for count in (3, 6, 9):
        for moving in (False, True):
            c = board(f"reload{count}_{moving}")
            for i, at in enumerate(spots[:count]):
                if i % 3 == 1:
                    furnace(c, at)
                else:
                    spawner(c, at, MOBS[i], 30 + i)
            lever = pusher(c, (10, 64, 9))
            c.add("set", 11, 64, 9, 1, 0).add("use", *lever)
            if moving:
                c.add("tick", 1)
            else:
                c.add("tick", 5)
            c.add("unload", 0, 0).add("tick", 2).add("load", 0, 0).add("tick", 5).add("use", *lever)
            out.append(c.add("tick", 40))
    # Unloaded and loaded again before the next pass: Beta then forgets the chunk's tile entities.
    c = board("reload_at_once")
    spawner(c, (10, 64, 10), "Pig", 30)
    furnace(c, (12, 64, 10))
    lever = pusher(c, (4, 64, 10))
    c.add("set", 5, 64, 10, 1, 0).add("use", *lever).add("tick", 1).add("unload", 0, 0).add("load", 0, 0)
    out.append(c.add("tick", 40).add("use", *lever).add("tick", 10))
    return out


def fuzz(rng, name):
    c = board(name).add("seed", rng.randrange(1 << 40))
    size = rng.choice((5, 7, 9))
    ox, oz = rng.choice(((2, 2), (12, 12), (14, 6)))  # some straddle a chunk border
    height = rng.choice((1, 2, 3))
    here = lambda: (ox + rng.randrange(size), 64 + rng.randrange(height), oz + rng.randrange(size))
    c.add("ent", 1, "player", ox + size / 2, 68.0, oz + size / 2)

    def machine():
        at, roll = here(), rng.random()
        if roll < 0.22:
            spawner(c, at, rng.choice(MOBS), rng.randrange(60))
        elif roll < 0.42:
            furnace(c, at, rng.choice(SMELTS), rng.choice(FUELS), rng.randrange(1, 4))
        elif roll < 0.72:
            c.add("place", *at, rng.choice((PISTON, STICKY)), rng.randrange(6), 0)
        elif roll < 0.82:
            c.add("set", *at, NOTE, 0)
        elif roll < 0.92:
            c.add("set", *at, DISPENSER, rng.randrange(2, 6)).add("put", *at, rng.randrange(9), rng.choice((262, 344, 332, 1, 264)), 3, 0)
        else:
            c.add("set", *at, rng.choice((CHEST, 63, 84)), 0)

    away = None
    for _ in range(size * 3):
        machine()
    for _ in range(rng.randrange(20, 60)):
        roll, at = rng.random(), here()
        if roll < 0.25:
            c.add("set", *at, WIRE, 0)
        elif roll < 0.35:
            c.add("place", *at, TORCH, rng.randrange(6), 0)
        elif roll < 0.47:
            c.add("place", *at, LEVER, rng.randrange(6), 0)
        elif roll < 0.52:
            c.add("place", *at, REPEATER, 1, rng.randrange(360))
        elif roll < 0.60:
            c.add("set", *at, rng.choice((1, 1, 12, 20, 0)), 0)
        elif roll < 0.70:
            machine()
        elif roll < 0.76:
            c.add("dig", *at)
        elif roll < 0.95:
            c.add("use", *at).add("use", *here())
        elif away is None:
            away = rng.choice(((0, 0), (1, 1), (0, 1)))
            # Beta forgets the tile entities of a chunk that comes back before the next pass, so wait a tick.
            c.add("unload", *away).add("tick", rng.randrange(1, 4)).add("load", *away)
            away = None
        if rng.random() < 0.5:
            c.add("tick", rng.choice((1, 1, 1, 2, 3, 10)))
    for x in range(size):
        for z in range(size):
            if rng.random() < 0.4:
                c.add("use", ox + x, 64 + rng.randrange(height), oz + z)
        c.add("tick", rng.choice((1, 2, 3)))
    return c.add("tick", 60)


if __name__ == "__main__":
    main("tile order", fixed, fuzz, 300)
