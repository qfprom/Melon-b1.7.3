"""Harness: whole game ticks, real Beta 1.7.3 vs Melon: circuits, fluids, rails and tile entities together with
light, weather, time, random block ticks and moving entities.

Every tick compares the cells and light of the region, the random state, particles, sounds, spawned things,
the number of entities and where the test entities are.

Usage: python tools/test_circuit_mixed_parity.py [--cases N] [--seed N] [--only NAME] [--shrink]
Exits 1 on any difference.
"""
from circuit_harness import Case, main
from test_tile_order_parity import FUELS, MOBS, SMELTS, furnace, spawner

BOX = (0, 60, 0, 23, 76, 23)
GROWS = [2, 3, 60, 6, 18, 31, 37, 39, 40, 59, 81, 83, 79, 78, 51, 17, 86, 74, 11, 9, 12, 13, 89, 91, 50]


def world(name, floor=1):
    return Case(name, BOX).fill(0, 63, 0, 23, 63, 23, floor)


def fixed():
    out = []
    for block in GROWS + [10, 8, 46, 52, 19, 30, 90, 92, 65, 70, 96, 64]:  # each block on grass, left alone
        c = world(f"alone{block}", 2)
        for x in range(2, 20, 3):
            for z in range(2, 20, 3):
                c.add("init", x, 64, z, block, 0)
        out.append(c.add("full").add("ent", 1, "player", 21.5, 64.0, 21.5).add("tick", 60))
    c = world("cart_loop").add("full").add("ent", 0, "player", 20.5, 64.0, 20.5)
    for x in range(5, 15):
        for z in (5, 14):
            c.add("set", x, 64, z, 66, 0)
    for z in range(6, 14):
        for x in (5, 14):
            c.add("set", x, 64, z, 66, 0)
    out.append(c.add("set", 8, 64, 5, 27, 0).add("set", 8, 64, 6, 76, 5).add("ent", 1, "cart", 8.5, 64.5, 5.5).add("tick", 200))
    c = world("tnt_row").add("full").add("ent", 0, "player", 20.5, 64.0, 20.5)
    for x in range(8, 14):
        c.add("set", x, 64, 10, 46, 0)
    out.append(c.add("hit", 8, 64, 10, 259).add("dig", 8, 64, 10).add("tick", 120))
    # Dropped items hop up out of the plates, and some have left them already when the plate looks.
    c = world("plate_hop").add("full").add("ent", 0, "player", 20.5, 64.0, 20.5)
    spots = [(x, z) for x in range(2, 18, 3) for z in range(2, 18, 3)]
    for x, z in spots:
        c.add("set", x, 64, z, 66, 0).add("set", x, 63, z, 0, 0).add("set", x, 63, z, 1, 0).add("set", x, 64, z, 72, 0)
    out.append(c.add("tick", 40))
    c = world("mill").add("full").add("ent", 1, "player", 12.5, 64.0, 16.5)
    spawner(c, (12, 64, 10), "Pig", 10)
    furnace(c, (8, 64, 8))
    c.add("place", 6, 64, 12, 29, 5, 0).add("set", 7, 64, 12, 12, 0).add("set", 6, 64, 13, 76, 5).add("set", 4, 66, 4, 8, 0)
    out.append(c.add("tick", 100).add("set", 6, 64, 13, 0, 0).add("tick", 100))
    return out


def fuzz(rng, name):
    c = world(name, rng.choice((1, 2, 2, 3, 12))).add("full")
    ox, oz = rng.choice(((3, 3), (11, 11), (12, 5)))
    size, height = rng.choice((5, 7, 9)), rng.choice((1, 2, 3))
    here = lambda: (ox + rng.randrange(size), 64 + rng.randrange(height), oz + rng.randrange(size))

    def build():
        at, roll = here(), rng.random()
        if roll < 0.20:
            c.add("set", *at, rng.choice(GROWS), 0)
        elif roll < 0.32:
            c.add("set", *at, 55, 0)
        elif roll < 0.40:
            c.add("place", *at, rng.choice((76, 76, 50)), rng.randrange(6), 0)
        elif roll < 0.48:
            c.add("place", *at, 69, rng.randrange(6), 0)
        elif roll < 0.52:
            c.add("place", *at, 93, 1, rng.randrange(360))
        elif roll < 0.60:
            c.add("place", *at, rng.choice((29, 33)), rng.randrange(6), 0)
        elif roll < 0.65:
            spawner(c, at, rng.choice(MOBS), rng.randrange(60))
        elif roll < 0.70:
            furnace(c, at, rng.choice(SMELTS), rng.choice(FUELS))
        elif roll < 0.76:
            c.add("set", *at, 23, 0).add("put", *at, rng.randrange(9), rng.choice((262, 344, 332, 1, 264)), 5, 0)
        elif roll < 0.82:
            c.add("set", *at, rng.choice((8, 10)), 0)
        elif roll < 0.90:
            c.add("set", *at, rng.choice((66, 66, 27, 28)), 0)
        elif roll < 0.93:
            c.add("set", *at, rng.choice((46, 25, 54, 70, 72)), 0)
        else:
            c.add("set", *at, rng.choice((1, 1, 20, 4, 5, 35)), 0)

    for _ in range(size * 4):
        build()
    c.add("seed", rng.randrange(1 << 40)).add("ent", 1, "player", ox + size / 2, 64.0 + height, oz + size / 2)
    for i in range(rng.randrange(12, 30)):
        for _ in range(rng.randrange(1, 4)):
            build()
        roll, at = rng.random(), here()
        if roll < 0.4:
            c.add("use", *at).add("use", *here())
        elif roll < 0.5:
            c.add("dig", *at)
        elif roll < 0.6:
            c.add("hit", *at, rng.choice((0, 259)))
        elif roll < 0.7:
            c.add("ent", 2 + i % 3, rng.choice(("item", "mob", "cart")), at[0] + 0.5, at[1] + 0.5, at[2] + 0.5)
        elif roll < 0.8:
            c.add("display", ox + size // 2, 65, oz + size // 2)
        c.add("tick", rng.choice((1, 2, 3, 5, 10)))
    return c.add("tick", 60)


if __name__ == "__main__":
    main("mixed", fixed, fuzz, 100, batch=20)
