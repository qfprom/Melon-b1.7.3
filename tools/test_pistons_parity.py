"""Harness: pistons in the real Beta 1.7.3 world vs Melon, every cell on every tick.

Usage: python tools/test_pistons_parity.py [--cases N] [--seed N] [--only NAME] [--shrink]
Exits 1 on any difference.
"""
from circuit_harness import Case, main
import test_redstone_parity as redstone

STICKY, PISTON, LEVER = 29, 33, 69
SIDES = ((0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0))
BIG = (0, 60, 0, 31, 82, 31)
SMALL = (0, 62, 0, 11, 74, 11)
# Blocks whose own rules belong to other harnesses: they fall, wither, grow or attach.
OTHERS = {6, 12, 13, 18, 26, 31, 32, 37, 38, 39, 40, 51, 59, 60, 61, 62, 63, 65, 68, 78, 81, 83, 84, 90, 92, 54, 52, 36, 34, 95}


def rig(name, block, facing, box=BIG, at=(16, 70, 16)):
    """A piston in mid-air with a lever on its back or side."""
    c = Case(name, box)
    x, y, z = at
    c.add("place", x, y, z, block, facing, 0)
    dx, dy, dz = SIDES[facing ^ 1]
    if facing == 0:  # no lever hangs under a block: stand it on the piston
        c.add("set", x + 1, y, z, 1, 0).add("place", x + 1, y + 1, z, LEVER, 1, 0)
        return c, (x + 1, y + 1, z)
    lever = (x + dx, y + dy, z + dz)
    # A piston is no solid cube, so the lever hangs on a stone behind it.
    if facing == 1:
        c.add("set", x + 1, y - 1, z, 1, 0)
        c.add("place", *lever, LEVER, 4, 0)
        return c, lever
    c.add("set", x + dx, y - 1, z + dz, 1, 0).add("place", *lever, LEVER, 1, 0)
    return c, lever


def fixed():
    out = []
    for block in (PISTON, STICKY):
        for facing in range(6):
            dx, dy, dz = SIDES[facing]
            for count in (0, 1, 2, 11, 12, 13):  # twelve is the limit
                c, lever = rig(f"push{block}_{facing}_{count}", block, facing, at=(16, 71, 16))
                for i in range(1, count + 1):
                    c.add("init", 16 + dx * i, 71 + dy * i, 16 + dz * i, 5 if i % 2 else 35, 0 if i % 2 else i)
                for wait in (6, 6, 1, 1, 2, 2, 3, 3, 1, 8):
                    c.add("use", *lever).add("tick", wait)
                out.append(c)
            for thing in ("item", "mob", "cart"):
                c, lever = rig(f"shove{block}_{facing}_{thing}", block, facing)
                c.add("init", 16 + dx, 70 + dy, 16 + dz, 1, 0)
                for n, (ex, ey, ez) in enumerate(((.5, .4, .5), (.1, .9, .2), (.9, .05, .95))):
                    c.add("ent", n, thing, 16 + 2 * dx + ex, 70 + 2 * dy + ey, 16 + 2 * dz + ez)
                for wait in (5, 5, 1, 6):
                    c.add("use", *lever).add("tick", wait)
                out.append(c)
        for target in range(1, 97):  # what every block does in front of a piston
            if target in OTHERS:
                continue
            for meta in (0, 3) if target in (29, 33, 27, 28, 66, 44, 96, 64, 71, 35, 17) else (0,):
                c, lever = rig(f"target{block}_{target}_{meta}", block, 5)
                c.fill(16, 69, 16, 20, 69, 16)
                # blocks with a tile entity need it from the start: Beta makes a missing one at first sight
                c.add("raw" if target in (23, 25) else "init", 17, 70, 16, target, meta)
                for wait in (6, 6, 1, 1, 6):
                    c.add("use", *lever).add("boxes")
                    for _ in range(wait):
                        c.add("tick", 1).add("boxes")
                out.append(c)
        for top in (125, 126, 127):
            c, lever = rig(f"ceiling{block}_{top}", block, 1, (14, 118, 14, 18, 127, 18), (16, 122, 16))
            for y in range(123, top + 1):
                c.add("init", 16, y, 16, 1, 0)
            out.append(c.add("use", *lever).add("tick", 5).add("use", *lever).add("tick", 5))
        c, lever = rig(f"floor{block}", block, 0, (14, 0, 14, 18, 10, 18), (16, 4, 16))
        c.add("init", 16, 3, 16, 1, 0).add("init", 16, 2, 16, 1, 0)
        out.append(c.add("use", *lever).add("tick", 5).add("use", *lever).add("tick", 5))
        # Power aimed at the block above also counts, but only once something makes the piston look.
        c = Case(f"above{block}", SMALL).fill(0, 63, 0, 11, 63, 11).add("place", 5, 64, 5, block, 5, 0)
        c.add("set", 5, 66, 5, 1, 0).add("place", 5, 67, 5, LEVER, 1, 0).add("use", 5, 67, 5).add("tick", 4)
        c.add("set", 5, 64, 6, 1, 0).add("tick", 4).add("use", 5, 67, 5).add("tick", 4).add("set", 5, 64, 6, 0, 0)
        out.append(c.add("tick", 4))
        for piece in ((17, 70, 16), (16, 70, 16)):  # breaking the head, then the base
            for wait in (0, 1, 2, 3, 6):
                c, lever = rig(f"break{block}_{piece[0]}_{wait}", block, 5)
                c.add("init", 17, 70, 16, 5, 0).add("use", *lever)
                if wait:
                    c.add("tick", wait)
                out.append(c.add("set", *piece, 0, 0).add("tick", 6))
    # A piston whose head was stored while it is off, metadata 7 and other leftovers.
    c = Case("leftovers", SMALL).fill(0, 63, 0, 11, 63, 11).add("init", 5, 64, 5, 33, 7).add("init", 7, 64, 5, 36, 0)
    c.add("set", 5, 65, 5, 76, 5).add("use", 7, 64, 5).add("init", 3, 64, 3, 34, 5).add("set", 3, 65, 3, 1, 0)
    out.append(c.add("init", 8, 64, 8, 33, 13).add("set", 8, 65, 8, 1, 0).add("tick", 4))
    return out


def fuzz(rng, name):
    def pistons(c, rng, here, count=None):
        for _ in range(count or rng.randrange(2, 12)):
            c.add("place", *here(), rng.choice((STICKY, PISTON)), rng.randrange(6), 0)
            if rng.random() < 0.2:
                c.add("set", *here(), rng.choice((STICKY, PISTON, 49, 7, 20, 35, 85, 53, 88)), 0)
    return redstone.fuzz(rng, name, pistons, SMALL, (1, 1, 1, 2, 2, 3, 6))


if __name__ == "__main__":
    main("pistons", fixed, fuzz, 300)
