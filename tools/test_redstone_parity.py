"""Harness: redstone in the real Beta 1.7.3 world vs Melon, every cell on every tick.

Usage: python tools/test_redstone_parity.py [--cases N] [--seed N] [--only NAME] [--shrink]
Exits 1 on any difference.
"""
from circuit_harness import Case, main

BOX = (0, 62, 0, 11, 70, 11)
WIRE, TORCH, REPEATER, LEVER, BUTTON = 55, 76, 93, 69, 77


def board(name):
    return Case(name, BOX).fill(0, 63, 0, 11, 63, 11)


def door(c, x, y, z, block, meta):
    """Both halves, the way the door item stores them: quiet first, then the neighbours hear of it."""
    c.add("raw", x, y, z, block, meta).add("raw", x, y + 1, z, block, meta + 8)


def fixed():
    out = []
    c = board("wire_line").add("set", 0, 64, 5, LEVER, 5)
    for x in range(1, 12):
        c.add("set", x, 64, 5, WIRE, 0)
    out.append(c.add("use", 0, 64, 5).add("tick", 3).add("power").add("use", 0, 64, 5).add("tick", 3).add("power"))

    c = board("clock")  # five torches in a ring
    for x in (2, 5, 8):
        c.add("set", x, 64, 5, 1, 0).add("place", x + 1, 64, 5, TORCH, 5, 0).add("set", x + 2, 64, 5, WIRE, 0)
    for x, z in ((11, 5), (11, 6), (11, 7), (10, 7), (9, 7), (8, 7), (7, 7), (6, 7), (5, 7), (4, 7), (3, 7), (2, 7), (1, 7), (1, 6), (1, 5)):
        c.add("set", x, 64, z, WIRE, 0)
    out.append(c.add("tick", 200).add("power"))

    c = board("burnout").add("set", 5, 64, 5, 1, 0).add("place", 5, 65, 5, TORCH, 1, 0).add("set", 6, 65, 5, 1, 0)
    c.add("set", 6, 66, 5, WIRE, 0).add("set", 5, 66, 5, 1, 0).add("set", 6, 64, 5, WIRE, 0).add("set", 4, 64, 5, WIRE, 0)
    out.append(c.add("tick", 300))

    for delay in range(4):
        for yaw in (0, 90, 180, 270):
            c = board(f"repeater{delay}_{yaw}").add("place", 5, 64, 5, REPEATER, 1, yaw)
            for _ in range(delay):
                c.add("use", 5, 64, 5)
            for x, z in ((4, 5), (6, 5), (5, 4), (5, 6)):
                c.add("set", x, 64, z, WIRE, 0)
            dx, dz = {0: (0, -1), 90: (1, 0), 180: (0, 1), 270: (-1, 0)}[yaw]
            c.add("place", 5 + 2 * dx, 64, 5 + 2 * dz, LEVER, 1, 0)
            for wait in (1, 2, 3, 12, 1, 12):
                c.add("use", 5 + 2 * dx, 64, 5 + 2 * dz).add("tick", wait).add("power")
            out.append(c.add("tick", 20))

    for face in range(6):  # levers, buttons and torches on every side of a block
        for block in (LEVER, BUTTON, TORCH, 50):
            dx, dy, dz = ((0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0))[face]
            at = (5 + dx, 66 + dy, 5 + dz)
            c = board(f"mount{block}_{face}").add("set", 5, 66, 5, 1, 0).add("place", *at, block, face, 0).add("power")
            c.add("use", *at).add("tick", 25).add("power").add("use", *at).add("set", 5, 66, 5, 0, 0)
            out.append(c.add("tick", 25).add("power"))

    for plate in (70, 72):
        for kind in ("item", "mob", "cart"):
            c = board(f"plate{plate}_{kind}").add("set", 5, 64, 5, plate, 0).add("ent", 1, kind, 5.5, 64.2, 5.5)
            c.add("touch", 5, 64, 5, 1).add("tick", 30).add("power").add("ent", 1, "none").add("tick", 30)
            out.append(c.add("ent", 1, kind, 5.9, 64.2, 5.95).add("touch", 5, 64, 5, 1).add("tick", 5).add("set", 5, 64, 5, 0, 0).add("tick", 25))

    for block in (64, 71):
        for meta in range(4):
            c = board(f"door{block}_{meta}")
            door(c, 5, 64, 5, block, meta)
            c.add("set", 6, 64, 5, LEVER, 5).add("use", 6, 64, 5).add("tick", 2).add("use", 5, 65, 5).add("use", 6, 64, 5).add("tick", 2)
            c.add("use", 5, 64, 5).add("set", 5, 66, 6, 76, 0).add("tick", 3).add("set", 5, 63, 5, 0, 0)
            out.append(c.add("tick", 3))
    for below in range(97):  # every instrument
        if below in (8, 10, 36):  # flowing fluid ticks on its own, 36 needs its record
            continue
        c = Case(f"note{below}", BOX).add("init", 5, 64, 5, below, 0).add("set", 5, 65, 5, 25, 0)
        out.append(c.add("set", 6, 65, 5, 1, 0).add("set", 7, 65, 5, 69, 1).add("use", 7, 65, 5).add("tick", 2).add("use", 7, 65, 5).add("use", 7, 65, 5).add("tick", 2))
    out.append(board("tnt").add("set", 5, 64, 5, 46, 0).add("set", 7, 64, 5, 76, 5).add("set", 6, 64, 5, WIRE, 0).add("tick", 3)
               .add("set", 5, 64, 5, 46, 0).add("tick", 3))
    out.append(board("dispenser").add("set", 5, 64, 5, 23, 0).add("set", 5, 66, 5, 1, 0).add("place", 5, 67, 5, LEVER, 1, 0)
               .add("set", 5, 65, 6, 1, 0).add("place", 5, 66, 6, LEVER, 1, 0).add("use", 5, 66, 6).add("tick", 6).add("use", 5, 67, 5).add("tick", 6))

    # On a joined client wire keeps the strength the server sent, with no source near it.
    for client in (False, True):
        c = board("strength_sent" + "_joined" * client)
        if client:
            c.add("remote")
        c.add("set", 5, 64, 5, WIRE, 9).add("set", 6, 64, 5, WIRE, 8).add("tick", 3)
        out.append(c.add("set", 4, 64, 5, LEVER, 13).add("tick", 3).add("set", 6, 64, 5, 0, 0).add("tick", 3))
    return out


BLOCKS = [1, 1, 1, 1, 4, 20, 88, 22, 5, 89, 44, 43, 12, 13, 18, 2, 60, 79]
MACHINES = [25, 23, 46, 64, 71, 96, 73]


def fuzz(rng, name, extra=(), box=BOX, wait=(1, 1, 2, 3, 5, 12)):
    c = Case(name, box).fill(0, 63, 0, 11, 63, 11)
    c.add("seed", rng.randrange(1 << 40))
    size = rng.choice((4, 6, 10))
    levels = rng.choice(((64,), (64, 64, 65), (64, 65, 66, 67)))
    here = lambda: (1 + rng.randrange(size), rng.choice(levels), 1 + rng.randrange(size))
    for _ in range(rng.randrange(size * 2)):
        c.add("init", *here(), rng.choice(BLOCKS), 0)
    if extra:
        extra(c, rng, here)
    people = 0
    for _ in range(rng.randrange(20, 30 + size * size * 2)):
        roll, at = rng.random(), here()
        if roll < 0.40:
            c.add("set", *at, WIRE, 0)
        elif roll < 0.50:
            c.add("place", *at, TORCH, rng.randrange(6), 0)
        elif roll < 0.58:
            c.add("place", *at, REPEATER, 1, rng.randrange(360))
        elif roll < 0.68:
            c.add("place", *at, rng.choice((LEVER, LEVER, BUTTON)), rng.randrange(6), 0)
        elif roll < 0.74:
            c.add("set", *at, rng.choice(BLOCKS), 0)
        elif roll < 0.78:
            c.add("set", *at, 0, 0)
        elif roll < 0.82:
            c.add("set", *at, rng.choice((70, 72)), 0)
        elif roll < 0.86 and extra:
            extra(c, rng, here, 1)
        elif roll < 0.88:
            people = (people + 1) % 4
            c.add("ent", people, rng.choice(("item", "mob", "cart", "none")), at[0] + rng.random(), at[1] + 0.1, at[2] + rng.random())
            c.add("touch", *at, people)
        elif roll < 0.91:
            block = rng.choice(MACHINES)
            if block in (64, 71):
                door(c, *at, block, rng.randrange(4))
            elif block == 96:
                c.add("set", *at, block, rng.randrange(4))
            else:
                c.add("set", *at, block, 0)
        else:
            for _ in range(rng.randrange(1, 5)):
                c.add(rng.choice(("use", "use", "use", "hit")), *here())
        if rng.random() < 0.3:
            c.add("tick", rng.choice(wait))
    for x in range(1, size + 1):  # click everything once, so every lever and repeater moves
        for z in range(1, size + 1):
            for y in sorted(set(levels)):
                if rng.random() < 0.3:
                    c.add("use", x, y, z)
        c.add("tick", rng.choice(wait))
    return c.add("power").add("tick", 60).add("power")


if __name__ == "__main__":
    main("redstone", fixed, fuzz, 300)
