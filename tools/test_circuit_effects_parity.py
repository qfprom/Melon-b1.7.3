"""Harness: what circuits show and what clicks do, real Beta 1.7.3 vs Melon.

Compared: every particle's name, position and motion with the random state after it, screens a click opens,
TNT hit with and without flint and steel, what a dispenser fires for every item, and rays against moving pistons.

Usage: python tools/test_circuit_effects_parity.py [--cases N] [--seed N] [--only NAME] [--shrink]
Exits 1 on any difference.
"""
import test_redstone_parity as redstone
from circuit_harness import Case, main

BOX = (0, 60, 0, 11, 72, 11)
LEVER, DISPENSER, CHEST, TNT, FLINT = 69, 23, 54, 46, 259
# Blocks with something to show, and the metadata worth trying.
SHOWS = {8: range(16), 9: range(16), 10: range(16), 11: range(16), 50: range(1, 6), 75: range(1, 6), 76: range(1, 6), 55: range(16),
         93: range(16), 94: range(16), 73: (0,), 74: (0,), 51: (0, 15), 61: range(2, 6), 62: range(2, 6), 90: (0,), 25: (0,), 69: (5, 13), 77: (1, 9)}
ITEMS = [i for i in range(1, 97) if i not in (34, 36)] + list(range(256, 360)) + [2256, 2257]


def board(name):
    return Case(name, BOX).fill(0, 63, 0, 11, 63, 11)


def show(c, times=6):
    for _ in range(times):
        c.add("display", 5, 65, 5)
    return c.add("tick", 1)


def rays(c, cell, rng=None):
    """Look at a cell from all six sides, and through its corner."""
    x, y, z = (v + 0.5 for v in cell)
    for dx, dy, dz in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1), (0.7, 0.8, 0.6)):
        off = [0.4, 0.1, 0.27] if not rng else [rng.random() - 0.5 for _ in range(3)]
        a = (x + dx * 3 + off[0] * (dx == 0), y + dy * 3 + off[1] * (dy == 0), z + dz * 3 + off[2] * (dz == 0))
        b = (x - dx * 3 + off[0] * (dx == 0), y - dy * 3 + off[1] * (dy == 0), z - dz * 3 + off[2] * (dz == 0))
        c.add("ray", *a, *b, 0, 0)


def fixed():
    out = []
    for block, metas in SHOWS.items():
        for meta in metas:
            for under in ((63, "floor"), (66, "high")) if block in (8, 9, 10, 11) else ((63, "floor"),):
                c = board(f"show{block}_{meta}_{under[1]}")
                for x in range(3, 9):
                    for z in range(3, 9):
                        c.add("init", x, under[0] + 1, z, block, meta)
                        if under[0] != 63:
                            c.add("init", x, under[0], z, 1, 0)
                out.append(show(c))
    # Water beside water at another height roars, lava under air pops, lava meeting water fizzes.
    for a, b in ((8, 10), (10, 8), (9, 11), (11, 9)):
        c = board(f"meet{a}_{b}").add("set", 3, 64, 5, a, 0).add("set", 8, 64, 5, b, 0)
        out.append(show(c.add("tick", 60)))
    c = board("ore")  # clicked, walked on, and fading
    c.add("set", 5, 64, 5, 73, 0).add("hit", 5, 64, 5).add("tick", 1).add("use", 5, 64, 5).add("hit", 5, 64, 5)
    out.append(show(c))
    c = board("burnout").add("set", 5, 64, 5, 1, 0).add("place", 5, 65, 5, 76, 1, 0).add("set", 6, 65, 5, 1, 0)
    c.add("set", 6, 66, 5, 55, 0).add("set", 5, 66, 5, 1, 0).add("set", 6, 64, 5, 55, 0).add("set", 4, 64, 5, 55, 0)
    out.append(c.add("tick", 100))
    for pitch in range(25):
        c = board(f"note{pitch}").add("set", 5, 64, 5, 25, 0)
        for _ in range(pitch):
            c.add("use", 5, 64, 5)
        out.append(c.add("tick", 1).add("hit", 5, 64, 5).add("tick", 1))

    for block in list(range(1, 97)):  # every block, clicked with an empty hand and with a few tools
        if block in (34, 36):
            continue
        for item in (0, FLINT, 331, 356):
            c = board(f"click{block}_{item}")
            c.add("raw", 5, 64, 5, block, 0).add("use", 5, 64, 5, item).add("hit", 5, 64, 5, item).add("tick", 1)
            out.append(c.add("dig", 5, 64, 5).add("tick", 3))
    for dx, dz in ((0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)):  # single and double chests, free and blocked
        for lid in dict.fromkeys((None, (5, 65, 5), (5 + dx, 65, 5 + dz))):
            c = board(f"chest{dx}_{dz}_{lid and lid[0]}_{lid and lid[2]}").add("set", 5, 64, 5, CHEST, 0)
            if dx or dz:
                c.add("set", 5 + dx, 64, 5 + dz, CHEST, 0)
            if lid:
                c.add("set", *lid, 1, 0)
            c.add("put", 5, 64, 5, 4, 264, 20, 0).add("use", 5, 64, 5).add("use", 5 + dx, 64, 5 + dz)
            c.add("tick", 1).add("dig", 5, 64, 5).add("tick", 1)
            out.append(c)
    for held in (0, FLINT, 1):
        c = board(f"tnt_{held}").add("set", 5, 64, 5, TNT, 0).add("hit", 5, 64, 5, held).add("tick", 1)
        out.append(c.add("dig", 5, 64, 5).add("tick", 3))

    for item in ITEMS:  # what each item does in a dispenser, facing a different way each time
        c = board(f"fire{item}").add("set", 5, 64, 5, DISPENSER, 0).add("init", 5, 64, 5, DISPENSER, 2 + item % 4)
        c.add("put", 5, 64, 5, 4, item, 2, 0).add("set", 5, 65, 5, 1, 0).add("place", 5, 66, 5, LEVER, 1, 0)
        for _ in range(6):  # the third shot finds it empty
            c.add("use", 5, 66, 5).add("tick", 5)
        out.append(c)
    for face in range(2, 6):
        c = board(f"fire_mix{face}").add("set", 5, 64, 5, DISPENSER, 0).add("init", 5, 64, 5, DISPENSER, face)
        for slot, item in enumerate((262, 344, 332, 1, 259, 35, 351, 264, 46)):
            c.add("put", 5, 64, 5, slot, item, 3, 5 if item in (35, 351) else 0)
        c.add("set", 5, 65, 5, 1, 0).add("place", 5, 66, 5, LEVER, 1, 0)
        for _ in range(60):
            c.add("use", 5, 66, 5).add("tick", 4)
        out.append(c.add("dig", 5, 64, 5).add("tick", 1))

    for block in (29, 33):  # rays between, before and after everything that sets a piston's bounds
        for facing in range(6):
            for wait in (0, 1, 2, 3):
                dx, dy, dz = ((0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0))[facing]
                at, head = (5, 67, 5), (5 + dx, 67 + dy, 5 + dz)
                c = board(f"look{block}_{facing}_{wait}").add("place", *at, block, facing, 0)
                c.add("place", 2, 67, 2, 33, (facing + 2) % 6, 0).add("set", 2, 66, 1, 76, 5)
                power = next(p for p in ((6, 67, 5), (5, 67, 6)) if p != head)
                c.add("ent", 1, "item", head[0] + 0.5, head[1] + 0.3, head[2] + 0.5)
                for go in (1, 0):
                    c.add("set", *power, 76 if go else 0, 5 if go else 0)
                    if wait:
                        c.add("tick", wait)
                    c.add("boxes")
                    rays(c, head)
                    c.add("boxes")
                    rays(c, at)
                    c.add("boxes")
                    rays(c, (2, 67, 2))
                    c.add("boxes").add("tick", 5)
                out.append(c)
    return out


def fuzz(rng, name):
    def extras(c, rng, here, count=None):
        for _ in range(count or 8):
            at, roll = here(), rng.random()
            if roll < 0.35:
                c.add("place", *at, rng.choice((29, 33)), rng.randrange(6), 0)
            elif roll < 0.6:
                c.add("set", *at, DISPENSER, 0).add("init", *at, DISPENSER, rng.randrange(2, 6))
                for _ in range(rng.randrange(4)):
                    c.add("put", *at, rng.randrange(9), rng.choice(ITEMS), rng.randrange(1, 5), 0)
            elif roll < 0.7:
                c.add("set", *at, rng.choice((8, 10)), 0)
            elif roll < 0.8:
                c.add("display", 5, 65, 5)
            elif roll < 0.86:
                c.add("dig", *at)
            else:
                rays(c, at, rng)
                c.add("boxes")
    return redstone.fuzz(rng, name, extras, BOX, (1, 1, 1, 2, 3, 5))


if __name__ == "__main__":
    main("circuit effects", fixed, fuzz, 200)
