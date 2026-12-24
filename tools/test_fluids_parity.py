"""Harness: water and lava in the real Beta 1.7.3 world vs Melon, every cell on every tick.

Usage: python tools/test_fluids_parity.py [--cases N] [--seed N] [--only NAME] [--shrink]
Exits 1 on any difference.
"""
from circuit_harness import Case, main

BOX = (0, 58, 0, 15, 68, 15)


def pool(name):
    return Case(name, BOX).fill(0, 60, 0, 15, 60, 15)


def fixed():
    out = []
    for kind, block, ticks in (("water", 8, 60), ("lava", 10, 330)):
        out.append(pool(f"{kind}_spread").add("set", 8, 61, 8, block, 0).add("tick", ticks).add("flow")
                   .add("set", 8, 61, 8, 0, 0).add("tick", ticks * 2).add("flow"))
        c = pool(f"{kind}_two_sources")
        for x in (6, 8):
            c.add("set", x, 61, 8, block, 0)
        out.append(c.add("tick", ticks).add("flow"))
        out.append(pool(f"{kind}_fall").add("set", 8, 66, 8, block, 0).add("tick", ticks * 2).add("flow"))
        out.append(pool(f"{kind}_hole").add("init", 11, 60, 8, 0, 0).add("set", 8, 61, 8, block, 0).add("tick", ticks).add("flow"))
    c = pool("lava_nether").add("nether").add("set", 8, 61, 8, 10, 0).add("tick", 330).add("flow")
    out.append(c.add("set", 8, 61, 8, 0, 0).add("tick", 400).add("flow"))
    c = pool("sources_over_water").add("init", 7, 60, 8, 9, 0).add("set", 6, 61, 8, 8, 0).add("set", 8, 61, 8, 8, 0)
    out.append(c.add("tick", 60).add("flow"))
    out.append(pool("lava_meets_water").add("set", 4, 61, 8, 10, 0).add("tick", 100).add("set", 11, 61, 8, 8, 0).add("tick", 150))
    out.append(pool("water_on_lava").add("init", 8, 61, 8, 11, 0).add("set", 8, 63, 8, 8, 0).add("tick", 60))
    # Still lava next to things that burn: only its own tick runs, the fire's does not.
    for i in range(24):
        c = pool(f"ignite{i}").add("seed", i * 77).fill(4, 61, 4, 12, 63, 12, 0).add("init", 8, 61, 8, 11, 0)
        for n, b in enumerate((5, 17, 35, 25, 18, 1, 47, 85)):
            c.add("init", 6 + (n * 5 + i) % 5, 61 + n % 3, 6 + (n * 3 + i) % 5, b, 0)
        for _ in range(12):
            c.add("btick", 8, 61, 8)
        out.append(c.add("tick", 0))
    return out


SOLID = [1, 1, 4, 20, 17, 44, 53, 85, 96, 30]
WASHED_AWAY = [50, 55, 66, 69, 75, 76, 77, 93]


def fuzz(rng, name):
    c = Case(name, BOX)
    c.add("seed", rng.randrange(1 << 40))
    if rng.random() < 0.2:
        c.add("nether")
    holes = rng.random() * 0.25
    for x in range(16):
        for z in range(16):
            if rng.random() >= holes:
                c.add("init", x, 60, z, 1, 0)
            if rng.random() < 0.6:
                c.add("init", x, 59, z, 1, 0)
    for _ in range(rng.randrange(70)):
        x, y, z = rng.randrange(16), rng.choice((61, 61, 61, 62, 63)), rng.randrange(16)
        if rng.random() < 0.7:
            c.add("init", x, y, z, rng.choice(SOLID), 0)
        else:
            c.add("set", x, 61, z, rng.choice(WASHED_AWAY), 0)
    kinds = rng.choice(((8,), (10,), (8, 10), (8, 8, 9, 10, 11)))
    placed = []
    for _ in range(rng.randrange(2, 9)):
        roll = rng.random()
        if placed and roll < 0.25:
            c.add("set", *rng.choice(placed), 0, 0)
        elif placed and roll < 0.35:
            c.add("set", *rng.choice(placed), 1, 0)
        else:
            at = (rng.randrange(2, 14), rng.choice((61, 61, 62, 64, 66)), rng.randrange(2, 14))
            placed.append(at)
            c.add("set", *at, rng.choice(kinds), 0 if rng.random() < 0.8 else rng.randrange(16))
        c.add("tick", rng.choice((1, 3, 7, 20, 45)) * (1 if 8 in kinds else 3))
    return c.add("tick", 80 if 10 not in kinds else 250).add("flow")


if __name__ == "__main__":
    main("fluids", fixed, fuzz, 200)
