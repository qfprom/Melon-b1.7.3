"""Harness: every block of Beta 1.7.3 thrown together, with whole game ticks, against the real jar.

The other circuit harnesses take one subject at a time and switch entities, light and random block ticks off.
Here a scene of any blocks at all runs as the game runs it: entities, weather, light, random and scheduled
block ticks, tile entities. Scenes lie across chunk borders at negative and positive coordinates, at the bottom
and the top of the world as well as in the middle, in the Overworld, in storms and in the Nether, and chunks are
saved, taken out and brought back while things are going on.

Usage: python tools/test_anything_parity.py [--cases N] [--seed N] [--only NAME] [--shrink]
Exits 1 on any difference.
"""
from circuit_harness import Case, main

WIDE = 9
MOVING, HEAD = 36, 34
ALL = [b for b in range(1, 97) if b not in (MOVING, HEAD)]
LOOSE = [12, 13]
FLUID = [8, 9, 10, 11]
CIRCUIT = [23, 25, 27, 28, 29, 33, 46, 55, 64, 66, 69, 70, 71, 72, 75, 76, 77, 93, 94, 96]
PLANT = [2, 3, 6, 18, 31, 32, 37, 38, 39, 40, 59, 60, 81, 83, 86]
HOT = [5, 10, 11, 17, 18, 35, 46, 47, 51, 53, 87]
STORE = [23, 54, 61, 62, 84]
SLOTS = {23: 9, 54: 27, 61: 3, 62: 3}
SPAWN = ["Pig", "Zombie", "Skeleton", "Creeper", "Spider"]


def meta(rng, block):
    """Metadata the game itself can give to a block, and now and then any other."""
    if rng.random() < 0.05 and block not in (26, 29, 33, 54, 61, 62, 23, 64, 71, 27, 28, 66, 50, 69, 75, 76, 77, 65, 68):
        return rng.randrange(16)
    if block in (23, 54, 61, 62, 65, 68):
        return rng.randint(2, 5)
    if block in (50, 75, 76, 69):
        return rng.randint(1, 5)
    if block in (77,):
        return rng.randint(1, 4)
    if block in (53, 67, 86, 91, 96, 26):
        return rng.randrange(4)
    if block in (59, 8, 10, 92, 78):
        return rng.randrange(6)
    if block == 60:
        return rng.randrange(8)
    if block in (17, 18):
        return rng.randrange(3)
    if block in (81, 83):
        return rng.randrange(16)
    if block == 6:
        return rng.randrange(16) & 11
    if block in (43, 44):
        return rng.randrange(4)
    if block == 35:
        return rng.randrange(16)
    return 0


def fixed():
    """Smallest forms of what the random cases found."""
    out = []
    # Without a sky, blocks set by ID alone move the height map and the light above it; others do not.
    c = Case("nether_heights", (-9, 60, -9, 9, 77, 9)).add("nether").add("init", 1, 64, -1, 13, 0).add("full")
    out.append(c.add("set", 2, 64, -1, 46, 0).add("tick", 8))
    # Lit TNT from a save draws no direction, so the torch that drops next hops as if it had not come back.
    c = Case("saved_tnt", (-9, 0, -9, 9, 17, 9)).fill(0, 3, 0, 9, 3, 9).add("init", 5, 4, 1, 46, 0).add("full").add("set", 6, 4, 1, 76, 5).add("tick", 2)
    out.append(c.add("unload", 0, 0).add("load", 0, 0).add("set", 2, 8, 2, 50, 0).add("tick", 2))
    # A jukebox whose chunk came back within a tick has lost its tile entity, which kills Beta when it is broken. One that
    # was away for a tick has not.
    for name, wait in (("jukebox_back_at_once", 0), ("jukebox_back_later", 1)):
        c = Case(name, (-9, 0, -9, 9, 17, 9)).fill(0, 3, 0, 9, 3, 9).add("full").add("set", 7, 6, 8, 84, 0).add("tick", 1)
        out.append(c.add("unload", 0, 0).add("tick", wait).add("load", 0, 0).add("tick", 1).add("set", 7, 6, 8, 0, 0).add("tick", 2))
    return out


def fuzz(rng, name):
    y0 = rng.choice((0, 60, 60, 60, 60, 110))
    x0, z0 = rng.choice(((-WIDE, -WIDE), (16 - WIDE, -WIDE), (-16 - WIDE, 16 - WIDE), (0, 0)))
    size = rng.choice((3, 5, 8))
    c = Case(name, (x0, y0, z0, x0 + 2 * WIDE, y0 + 17, z0 + 2 * WIDE))
    c.add("seed", rng.randrange(1 << 40))
    nether = rng.random() < 0.2
    if nether:
        c.add("nether")
    mx, mz = x0 + WIDE, z0 + WIDE
    floor = rng.choice((1, 1, 1, 3, 2, 87, 12, 20))
    c.fill(x0, y0 + 3, z0, x0 + 2 * WIDE, y0 + 3, z0 + 2 * WIDE, floor)
    if floor == 12:
        c.fill(x0, y0 + 2, z0, x0 + 2 * WIDE, y0 + 2, z0 + 2 * WIDE, 1)
    low = y0 + 4
    here = lambda: (mx + rng.randint(-size, size), low + int(rng.random() ** 2 * rng.choice((2, 4, 13))), mz + rng.randint(-size, size))
    subject = rng.choice((ALL, ALL, ALL + CIRCUIT * 4, CIRCUIT * 3 + FLUID + LOOSE, PLANT * 3 + FLUID + ALL, HOT * 3 + PLANT, STORE * 3 + CIRCUIT + FLUID, LOOSE * 5 + ALL))
    # Ice and snow, fire and fluids at the start only by their own neighbour rules.
    quiet = [b for b in subject if b not in STORE and b not in (25, 26, 29, 33, 51, 52, 63, 64, 68, 71, 84, 90)] or [1]
    for _ in range(rng.randrange(size * size * 3)):
        b = rng.choice(quiet)
        c.add("init", *here(), b, meta(rng, b))
    people = rng.random() < 0.4
    c.add("full")
    if not nether and rng.random() < 0.3:
        c.add("storm")
    if people:
        c.add("ent", 0, "player", mx + 0.5, low + rng.choice((1, 5, 9)), mz + 0.5)
    for step in range(rng.randrange(10, 60)):
        roll, at = rng.random(), here()
        if roll < 0.45:
            b = rng.choice(subject)
            c.add("set", *at, b, meta(rng, b))
            if b in SLOTS:
                for _ in range(rng.randrange(4)):
                    c.add("put", *at, rng.randrange(SLOTS[b]), rng.choice((1, 4, 5, 12, 15, 17, 262, 263, 264, 280, 332, 344, 319, 351)), rng.randint(1, 64), 0)
            if b == 52:
                c.add("spawner", *at, rng.choice(SPAWN), rng.randrange(30))
        elif roll < 0.55:
            c.add("place", *at, rng.choice((50, 55, 65, 69, 76, 77, 93, 29, 33, 23, 61, 86, 91, 53, 67, 96, 27, 66)), rng.randrange(6), rng.randrange(-360, 720))
        elif roll < 0.65:
            c.add("use", *at, rng.choice((0, 0, 0, 1, 259, 325)))
        elif roll < 0.69:
            c.add("hit", *at, rng.choice((0, 0, 259)))
        elif roll < 0.75:
            c.add("dig", *at)
        elif roll < 0.82:
            c.add("set", *at, 0, 0)
        elif roll < 0.86:
            kind = rng.choice(("item", "mob", "cart", "none"))
            c.add("ent", 1 + rng.randrange(4), kind, *(() if kind == "none" else (at[0] + rng.random(), at[1] + 0.1, at[2] + rng.random())))
        elif roll < 0.89:
            c.add("display", mx, low + 2, mz)
        elif roll < 0.92:
            ends = [round(v + rng.uniform(-3, 3), rng.choice((0, 1, 6))) for v in at] + [round(v + rng.uniform(-3, 3), 6) for v in here()]
            c.add("ray", *map(float, ends), rng.randrange(2), rng.randrange(2))
        elif roll < 0.95 and not people:
            # One line of the script, so that reducing a case cannot leave a chunk away: near a loaded area Beta never
            # misses one. Either a chunk leaves and comes back at once, or all of them are gone for a while.
            gone = [(at[0] >> 4, at[2] >> 4)] if rng.random() < 0.6 else [(x, z) for x in range(-4, 4) for z in range(-4, 4)]
            rng.shuffle(gone)
            wait = [] if len(gone) == 1 else [f"tick {rng.choice((1, 3, 9))}"]
            c.lines.append("\n".join([f"unload {x} {z}" for x, z in gone] + wait + [f"load {x} {z}" for x, z in gone]))
        else:
            c.add("tick", rng.choice((1, 2, 5, 20, 40)))
        if rng.random() < 0.4:
            c.add("tick", rng.choice((1, 1, 2, 3, 7)))
    return c.add("tick", rng.choice((40, 100, 200)))


if __name__ == "__main__":
    main("anything", fixed, fuzz, 200, batch=20)
