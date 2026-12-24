"""Harness: rails in the real Beta 1.7.3 world vs Melon, every cell on every tick.

Usage: python tools/test_rails_parity.py [--cases N] [--seed N] [--only NAME] [--shrink]
Exits 1 on any difference.
"""
from itertools import product
from circuit_harness import Case, main
import test_redstone_parity as redstone

POWERED, DETECTOR, RAIL, LEVER, WIRE = 27, 28, 66, 69, 55
BOX = (0, 62, 0, 23, 72, 11)
AROUND = ((0, -1), (0, 1), (-1, 0), (1, 0))


def ground(name):
    return Case(name, BOX).fill(0, 63, 0, 23, 63, 11)


def fixed():
    out = []
    # A rail put down last, with every mix of neighbours at every height, with and without power.
    for block in (RAIL, POWERED, DETECTOR):
        for shape in product((None, 0, 1, -1), repeat=4):
            if shape.count(None) == 4:
                continue
            c = ground("join%d_%s" % (block, "".join("n" if s is None else "dfu"[s + 1] for s in shape)))
            c.add("init", 5, 64, 5, 1, 0)
            for (dx, dz), h in zip(AROUND, shape):
                if h is not None:
                    c.add("init", 5 + dx, 64, 5 + dz, 0 if h < 0 else 1, 0)
                    if h > 0:
                        c.add("init", 5 + dx, 65, 5 + dz, 1, 0)
                    c.add("set", 5 + dx, 65 + h, 5 + dz, RAIL, 0)
            c.add("set", 5, 65, 5, block, 0)
            # a lever on the ground below powers the cube the rail lies on: a switch
            if None in shape:
                dx, dz = AROUND[shape.index(None)]
                c.add("init", 5 + dx, 64, 5 + dz, 1, 0).add("set", 5 + dx, 65, 5 + dz, LEVER, 5)
                c.add("use", 5 + dx, 65, 5 + dz).add("tick", 1).add("use", 5 + dx, 65, 5 + dz)
            out.append(c.add("tick", 1))
    # Lines of powered rail longer than the reach, flat and over a hill, fed from different places.
    for hill in (None, 8, 14):
        for feed in (1, 9, 18):
            c = ground(f"line_{hill}_{feed}")
            y = lambda x: 64 if hill is None else 64 + max(0, 4 - abs(x - hill))
            for x in range(1, 22):
                if y(x) > 64:
                    c.fill(x, 64, 5, x, y(x) - 1, 5)
            for x in range(1, 22):
                c.add("set", x, y(x), 5, POWERED, 0)
            c.fill(feed, 64, 6, feed, max(64, y(feed) - 1), 6)
            top = max(64, y(feed) - 1) + 1
            c.add("set", feed, top, 6, LEVER, 5).add("use", feed, top, 6).add("tick", 2).add("power")
            c.add("set", 6, y(6), 5, 0, 0).add("tick", 1).add("set", 6, y(6), 5, POWERED, 0).add("use", feed, top, 6)
            out.append(c.add("tick", 2))
    for thing in ("item", "mob", "cart"):
        c = ground(f"detector_{thing}").add("set", 5, 64, 5, DETECTOR, 0).add("set", 6, 64, 5, WIRE, 0)
        c.add("ent", 1, thing, 5.5, 64.35, 5.5).add("touch", 5, 64, 5, 1).add("tick", 45).add("power")
        out.append(c.add("ent", 1, "none").add("tick", 25).add("power"))
    for lost in ((5, 63, 5), (6, 64, 5)):  # losing the ground, and the block a slope leans on
        c = ground(f"lost_{lost[0]}").add("set", 6, 64, 5, 1, 0).add("set", 6, 65, 5, RAIL, 0).add("set", 5, 64, 5, RAIL, 0)
        out.append(c.add("tick", 1).add("set", *lost, 0, 0).add("tick", 1))

    # On a joined client a rail keeps the shape the server gave it, and does not bend the track beside it.
    for client in (False, True):
        c = ground("booster_beside_track" + "_joined" * client)
        if client:
            c.add("remote")
        c.add("set", 7, 64, 5, RAIL, 1).add("set", 6, 64, 5, RAIL, 1).add("set", 5, 64, 5, POWERED, 0).add("tick", 2)
        out.append(c.add("set", 5, 64, 4, LEVER, 13).add("tick", 2))
    return out


def fuzz(rng, name):
    def rails(c, rng, here, count=None):
        for _ in range(count or rng.randrange(8, 40)):
            c.add("set", *here(), rng.choice((RAIL, RAIL, POWERED, DETECTOR)), 0)
            if rng.random() < 0.1:
                at = here()
                c.add("ent", 9, "cart", at[0] + rng.random(), at[1] + 0.35, at[2] + rng.random()).add("touch", *at, 9)
    return redstone.fuzz(rng, name, rails)


if __name__ == "__main__":
    main("rails", fixed, fuzz, 300)
