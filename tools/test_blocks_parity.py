"""Blocks against the real jar: fixed properties, shapes, textures, drops, placement and behaviour.

Both sides read the same commands (documented in tools/oracle/src/BlocksOracle.java) and print one line per
answer: changed blocks, the state of the random generator, new items and entities, sounds and particles.
Numbers are compared exactly. MELON_SEED and MELON_SCALE choose other and more cases. Usage: python tools/test_blocks_parity.py [-v] [category ...]
"""
import json, random, sys
from collections import OrderedDict
from oracle_lib import SCALE, rng, run_oracle, run_probe

IDS = range(1, 97)
FLUIDS = {8, 9, 10, 11}
RAILS = {27, 28, 66}
PISTONS = {29, 33, 34, 36}
REDSTONE = {55, 69, 70, 72, 73, 74, 75, 76, 77, 93, 94}
# Rules of these belong to test_fluids/redstone/pistons/rails. Their looks and drops are tested here.
CIRCUITS = FLUIDS | RAILS | PISTONS | REDSTONE
OURS = [i for i in IDS if i not in CIRCUITS]
MOVING = 36  # has no shape or look without its tile entity

# Beta remembers the last box of these blocks and reuses it for metadata that never occurs in play,
# so only metadata that sets a box can be compared.
VALID_META = {65: range(2, 6), 68: range(2, 6), 77: [1, 2, 3, 4, 9, 10, 11, 12], **{i: [0, 1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 13] for i in (29, 33, 34)}}
# Drawn whole by their own model: the game never asks which of their faces are hidden.
NOT_FACED = {50, 65, 75, 76}
SCENERY = [0, 0, 0, 0, 1, 2, 3, 4, 5, 12, 13, 17, 18, 20, 43, 44, 49, 53, 54, 60, 61, 78, 79, 80, 81, 82, 85, 86, 87, 88, 91]


def metas(block):
    return VALID_META.get(block, range(16))


class Cases:
    def __init__(self):
        self.lines, self.where, self.category = [], {}, ""
        self.spot_no = 0

    def __call__(self, line):
        self.lines.append(line)
        self.where[len(self.lines)] = self.category

    def world(self, seed=1):
        self("world %d" % seed)
        self.spot_no = 0

    def spot(self):
        """A place no other case of this world comes near."""
        n = self.spot_no
        self.spot_no += 1
        if n and n % 480 == 0:
            self.world(n)
            return self.spot()
        x, z, y = n % 12, n // 12 % 10, n // 120
        return x * 8 - 44, 20 + y * 25, z * 9 - 40

    def scene(self, rnd, palette, radius=1, floor=None):
        x, y, z = self.spot()
        for dx in range(-radius, radius + 1):
            for dy in range(-radius, radius + 1):
                for dz in range(-radius, radius + 1):
                    block = rnd.choice(palette)
                    if floor and dy == -1 and rnd.random() < 0.7:
                        block = rnd.choice(floor)
                    self("raw %d %d %d %d %d" % (x + dx, y + dy, z + dz, block, scenery_meta(rnd, block)))
        return x, y, z


def scenery_meta(rnd, block):
    if block in (54, 61, 23, 62):
        return rnd.randint(2, 5)
    if block in (53, 67, 86, 91):
        return rnd.randrange(4)
    if block in (17, 6, 18):
        return rnd.randrange(3)
    if block in (43, 44):
        return rnd.randrange(4)
    return 0


def statics(c, rnd):
    for i in range(0, 97):
        c("static %d" % i)


def textures(c, rnd):
    for i in IDS:
        for m in range(16):
            if i == 34 and m & 7 > 5:
                continue  # no such direction: the game crashes
            c("tex %d %d" % (i, m))


def shapes(c, rnd):
    c.world()
    for i in IDS:
        if i == MOVING:
            continue
        for m in metas(i):
            x, y, z = c.spot()
            c("raw %d %d %d %d %d" % (x, y, z, i, m))
            c("shape %d %d %d" % (x, y, z))


def traces(c, rnd):
    c.world()
    for i in IDS:
        if i == MOVING:
            continue
        for m in metas(i):
            x, y, z = c.spot()
            c("raw %d %d %d %d %d" % (x, y, z, i, m))
            for _ in range(6):
                line = [rnd.randint(-12, 28) for _ in range(6)]
                c("trace %d %d %d %s" % (x, y, z, " ".join(map(str, line))))


def rays(c, rnd):
    """Rays through a mix of blocks, as aiming (hits liquids or not) and as arrows (solid blocks only)."""
    c.world()
    whole = [i for i in IDS if i not in PISTONS and i != 77]
    for n in range(260):
        near = [0] * 8 + ([51, 81, 65, 78, 92, 9, 11] if n % 2 else whole)
        x, y, z = c.spot()
        for dx in range(-2, 3):
            for dy in range(-1, 2):
                for dz in range(-2, 3):
                    block = rnd.choice(near)
                    c("raw %d %d %d %d %d" % (x + dx, y + dy, z + dz, block, rnd.choice(list(metas(block)))))
        for _ in range(20):
            ends = [rnd.randint(-40, 56), rnd.randint(-20, 36), rnd.randint(-40, 56), rnd.randint(-40, 56), rnd.randint(-20, 36), rnd.randint(-40, 56)]
            c("ray %d %d %d %s %d %d" % (x, y, z, " ".join(map(str, ends)), rnd.randrange(2), rnd.randrange(2)))


def shared(c, rnd):
    """Ladders of a kind share one box: the one the last collision or outline query was about."""
    c.world()
    spots = []
    for m in [*range(16), 2, 3, 4, 5, 2, 3, 4, 5]:
        x, y, z = c.spot()
        c("raw %d %d %d 65 %d" % (x, y, z, m))
        spots.append((x, y, z))
    for n in range(3000):
        at = "%d %d %d" % rnd.choice(spots)
        ends = " ".join(str(rnd.randint(-12, 28)) for _ in range(6))
        c(rnd.choice(["trace %s %s" % (at, ends), "trace %s %s" % (at, ends), "ray %s %s 0 0" % (at, ends), "ray %s %s 0 1" % (at, ends),
                      "outline " + at, "collide " + at, "canplace %s 65 %d %d" % (at, rnd.randrange(6), rnd.randrange(2))]) if n >= 6 else "trace %s %s" % (at, ends))
    # A player in a shaft one block wide: a ladder fits beside him when the last one touched would not be in his way.
    c.world(1)
    x, y, z = 4, 60, 4
    for dx in range(-1, 2):
        for dz in range(-1, 2):
            for dy in range(-1, 4):
                if dx or dz or dy < 0:
                    c("raw %d %d %d 1 0" % (x + dx, y + dy, z + dz))
    for m in range(2, 6):
        c("raw 8 60 %d 65 %d" % (m, m))
    for n in range(600):
        if n % 5 == 0:
            c("stand %d %d %d %d %d" % (x, y, z, rnd.randint(5, 11), rnd.randint(5, 11)))
        dy = rnd.randrange(3)
        if rnd.random() < 0.2:
            c("raw %d %d %d 0 %d" % (x, y + dy, z, rnd.randrange(6)))
        if rnd.random() < 0.6:
            c("%s 8 60 %d" % (rnd.choice(["outline", "collide"]), rnd.randint(2, 5)))
        c("canplace %d %d %d 65 %d %d" % (x, y + dy, z, rnd.randrange(6), rnd.random() < 0.1))


def heard(c, rnd):
    """The client's renderer listens: its sounds and smoke draw from the world's random."""
    c.world()
    c("heard")
    c("motion 1")
    for kind in (1000, 1001, 1002, 1003, 1004, 1005, 2000):
        for data in range(9) if kind == 2000 else (0, 2256, 2257) if kind == 1005 else range(4):
            x, y, z = c.spot()
            c("base")
            c("seed %d" % rnd.getrandbits(40))
            c("effect %d %d %d %d %d" % (x, y, z, kind, data))
    c("motion 0")  # what comes off a wall flies with unseeded random numbers
    for _ in range(60):
        x, y, z = c.spot()
        block, m = rnd.choice([(64, rnd.randrange(8)), (96, rnd.randrange(8)), (71, rnd.randrange(8)), (23, rnd.randint(2, 5))])
        for q in ((x, y - 1, z), (x + 1, y, z), (x - 1, y, z), (x, y, z + 1), (x, y, z - 1)):
            c("raw %d %d %d 1 0" % q)
        c("set %d %d %d %d 0" % (x, y, z, block))
        c("meta %d %d %d %d" % (x, y, z, m))
        if block in (64, 71):
            c("raw %d %d %d %d %d" % (x, y + 1, z, block, m + 8))
        if block == 23 and rnd.random() < 0.8:
            c("slot %d %d %d 2 %d 9 0" % (x, y, z, rnd.choice([1, 262, 344, 332])))
            c("privaterand %d %d %d %d" % (x, y, z, rnd.getrandbits(40)))
        c("raw %d %d %d 76 5" % (x + 1, y, z))
        c("base")
        c("seed %d" % rnd.getrandbits(40))
        if block == 23:
            c("tick %d %d %d" % (x, y, z))
        else:
            c("use %d %d %d" % (x, y, z))
            c("notify %d %d %d 76" % (x, y, z))
            c("set %d %d %d 0 0" % (x + 1, y, z))
            c("notify %d %d %d 76" % (x, y, z))


def looks(c, rnd):
    c.world()
    whole = [i for i in range(1, 97) if i not in PISTONS]
    for i in IDS:
        if i in PISTONS or i in NOT_FACED:
            continue
        for _ in range(60 if i in (54, 95, 90, 2, 23, 61, 62) else 12):
            near = [0, 0, 1, 20, 78, 80, 18, i, i, i] if rnd.random() < 0.6 else whole + [0] * 40
            x, y, z = c.scene(rnd, near, 2 if i == 90 else 1)
            c("raw %d %d %d %d %d" % (x, y, z, i, rnd.choice(list(metas(i)))))
            c("look %d %d %d" % (x, y, z))
            c("tint %d %d %d" % (x, y, z))


def drops(c, rnd):
    c.world()
    for i in IDS:
        if i in (MOVING, 34):
            continue
        for m in range(16):
            for _ in range(3):
                x, y, z = c.spot()
                c("seed %d" % rnd.getrandbits(40))
                c("dropid %d %d %d %d %d %s" % (x, y, z, i, m, rnd.choice(["1.0", "1.0", "0.3"])))
    for i in OURS:
        for held in (0, 359):
            for below in (0, 1, 9):
                x, y, z = c.spot()
                m = rnd.randrange(16)
                c("raw %d %d %d %d 0" % (x, y - 1, z, below))
                c("raw %d %d %d %d %d" % (x, y, z, 78 if i == 78 else 0, m if i == 78 else 0))
                c("base")
                c("seed %d" % rnd.getrandbits(40))
                c("harvest %d %d %d %d %d %d" % (x, y, z, i, m, held))


def placement(c, rnd):
    c.world()
    for i in OURS:
        for _ in range(40):
            x, y, z = c.scene(rnd, SCENERY + [i, i, 9, 50], floor=[2, 3, 12, 60, 1, i, 9])
            c("raw %d %d %d %d 0" % (x, y, z, rnd.choice([0, 0, 0, 78, 51, 9, 1])))
            for face in range(6):
                c("canplace %d %d %d %d %d 1" % (x, y, z, i, face))


def placing(c, rnd):
    c.world()
    for i in OURS:
        if i in (26, 90):  # beds and portals are placed by items and by fire
            continue
        for _ in range(30):
            x, y, z = c.scene(rnd, SCENERY + [i], floor=[1, 5, 2])
            c("raw %d %d %d 0 0" % (x, y, z))
            c("base")
            c("seed %d" % rnd.getrandbits(40))
            c("place %d %d %d %d %d %s %d" % (x, y, z, i, rnd.randrange(6), rnd.uniform(-720, 720), rnd.randrange(3) if i in (6, 17, 18, 44, 35) else 0))
            c("tile %d %d %d" % (x, y, z))


def neighbors(c, rnd):
    """A neighbour changed: plants uproot, torches fall, doors and TNT answer to power."""
    c.world()
    for i in OURS:
        powered = i in (64, 71, 96, 46, 25, 23)
        for _ in range(60 if powered or i in (90, 50, 26) else 25):
            near = SCENERY + [i, i, 9] + ([76, 76, 76] if powered else [])
            x, y, z = c.scene(rnd, near, floor=[1, 2, 12, 60])
            c("raw %d %d %d %d %d" % (x, y, z, i, rnd.choice(list(metas(i)))))
            if i in (64, 71):
                m = rnd.randrange(8)
                c("raw %d %d %d %d %d" % (x, y, z, i, m))
                if rnd.random() < 0.8:
                    c("raw %d %d %d %d %d" % (x, y + 1, z, i, m + 8))
            if i == 25:
                c("set %d %d %d 25 0" % (x, y, z))
                c("set %d %d %d 0 0" % (x, y, z))
                c("set %d %d %d 25 0" % (x, y, z))
                c("note %d %d %d %d %d" % (x, y, z, rnd.randrange(25), rnd.randrange(2)))
            c("base")
            c("seed %d" % rnd.getrandbits(40))
            c("notify %d %d %d %d" % (x, y, z, rnd.choice([76, 76, 55, 1, 0]) if powered else rnd.choice([0, 1])))


def setting(c, rnd):
    """Blocks set and removed one after another, with every neighbour reacting."""
    c.world()
    palette = [i for i in OURS if i not in (12, 13, 51, 95, 26)] + [0] * 20
    for _ in range(300):
        x, y, z = c.scene(rnd, SCENERY, floor=[1, 2, 3])
        c("base")
        c("seed %d" % rnd.getrandbits(40))
        for _ in range(6):
            at = (x + rnd.randint(-1, 1), y + rnd.randint(-1, 1), z + rnd.randint(-1, 1))
            block = rnd.choice(palette)
            c("set %d %d %d %d %d" % (*at, block, scenery_meta(rnd, block)))


def setters(c, rnd):
    """Items and blocks that change the world, also without a sky and on a joined client: Beta's two setters
    differ there in heights and in which block is told."""
    items = [(331, 0), (295, 0), (290, 0), (293, 0), (259, 0), (338, 0), (354, 0), (356, 0), (326, 0), (327, 0),
             (351, 15), (6, 1), (35, 5), (44, 2), (44, 3), (54, 0), (23, 0), (61, 0), (55, 0), (76, 0), (69, 0),
             (324, 0), (330, 0), (355, 0), (46, 0), (81, 0), (65, 0), (50, 0), (12, 0), (89, 0)]
    ground = [1, 2, 3, 60, 12, 20, 78, 88, 2, 3]
    clutter = [1, 78, 31, 6, 59, 20, 9, 76, 55]
    for nether, remote in ((0, 0), (1, 0), (0, 1), (1, 1)):
        c.world(5 + nether * 2 + remote)
        if nether:
            c("nether")
        for _ in range(450):
            x, y, z = c.spot()
            c("remote 0")
            for dx in range(-1, 2):
                for dz in range(-1, 2):
                    c("raw %d %d %d %d 0" % (x + dx, y - 1, z + dz, rnd.choice(ground)))
                    if rnd.random() < 0.25:
                        c("raw %d %d %d %d 0" % (x + dx, y + rnd.randint(0, 1), z + dz, rnd.choice(clutter)))
            c("base")
            c("seed %d" % rnd.getrandbits(40))
            c("remote %d" % remote)
            for _ in range(3):
                item, damage = rnd.choice(items)
                at = (x + rnd.randint(-1, 1), y - rnd.randint(0, 1), z + rnd.randint(-1, 1))
                c("item %d %d %d %d %d %d %d" % (*at, item, damage, rnd.choice([1, 1, 1, 0, 2, 3, 4, 5]), rnd.randrange(0, 360, 45) + 5))
                c("heights %d %d %d" % at)
                c("%s %d %d %d" % (rnd.choice(["use", "tick"]), *at))
                c("heights %d %d %d" % at)


def using(c, rnd):
    c.world()
    for i in OURS:
        if i == 26:  # sleeping belongs to the player
            continue
        for m in range(16) if i in (92, 64, 71, 96) else [2, 0]:
            for action in ("use", "click"):
                x, y, z = c.spot()
                for q in ((x, y - 1, z), (x + 1, y, z), (x - 1, y, z), (x, y, z + 1), (x, y, z - 1)):
                    c("raw %d %d %d 1 0" % q)
                c("set %d %d %d %d %d" % (x, y, z, i, m))
                if i in (64, 71):
                    c("raw %d %d %d %d %d" % (x, y + (1 if m < 8 else -1), z, i, m ^ 8))
                c("base")
                c("seed %d" % rnd.getrandbits(40))
                c("%s %d %d %d" % (action, x, y, z))
    for below in (1, 12, 20, 5, 0, 2):
        for note in (0, 7, 24):
            x, y, z = c.spot()
            c("raw %d %d %d %d 0" % (x, y - 1, z, below))
            c("set %d %d %d 25 0" % (x, y, z))
            c("note %d %d %d %d 0" % (x, y, z, note))
            c("use %d %d %d" % (x, y, z))
            c("tile %d %d %d" % (x, y, z))
    for held in (0, 259):
        x, y, z = c.spot()
        c("set %d %d %d 46 0" % (x, y, z))
        c("hold %d" % held)
        c("click %d %d %d" % (x, y, z))
        c("hold 0")
        c("broken %d %d %d" % (x, y, z))
    for _ in range(40):
        x, y, z = c.scene(rnd, [0, 0, 0, 1, 20])
        c("raw %d %d %d 54 0" % (x, y, z))
        dx, dz = rnd.choice([(1, 0), (-1, 0), (0, 1), (0, -1)])  # a chest never has two partners
        c("raw %d %d %d 54 0" % (x + dx, y, z + dz))
        c("base")
        c("use %d %d %d" % (x, y, z))


def contents(c, rnd):
    """Containers spill, dispensers fire, jukeboxes eject."""
    c.world()
    c("motion 1")
    for block, slots in ((54, 27), (61, 3), (62, 3), (23, 9)):
        for _ in range(8):
            x, y, z = c.spot()
            c("set %d %d %d %d 0" % (x, y, z, block))
            for _ in range(4):
                c("slot %d %d %d %d %d %d %d" % (x, y, z, rnd.randrange(slots), rnd.choice([1, 264, 280]), rnd.randint(1, 64), 0))
            c("tile %d %d %d" % (x, y, z))
            c("privaterand %d %d %d %d" % (x, y, z, rnd.getrandbits(40)))
            c("set %d %d %d 0 0" % (x, y, z))
            c("tile %d %d %d" % (x, y, z))
    for item in (1, 264, 280, 0):
        for facing in range(2, 6):
            x, y, z = c.spot()
            c("set %d %d %d 23 0" % (x, y, z))
            c("meta %d %d %d %d" % (x, y, z, facing))
            if item:
                c("slot %d %d %d 2 %d 9 0" % (x, y, z, item))
                c("slot %d %d %d 5 4 3 0" % (x, y, z))
            c("raw %d %d %d 1 0" % (x + 1, y, z))
            c("raw %d %d %d 76 1" % (x + 1, y - 1, z))
            c("base")
            c("privaterand %d %d %d %d" % (x, y, z, rnd.getrandbits(40)))
            c("seed %d" % rnd.getrandbits(40))
            c("tick %d %d %d" % (x, y, z))
            c("tick %d %d %d" % (x, y, z))
            c("tile %d %d %d" % (x, y, z))
    c("motion 0")
    for how in ("use", "set"):
        for record in (2256, 2257, 0):
            x, y, z = c.spot()
            c("set %d %d %d 84 0" % (x, y, z))
            c("record %d %d %d %d" % (x, y, z, record))
            c("meta %d %d %d %d" % (x, y, z, record and 1))
            c("seed %d" % rnd.getrandbits(40))
            c("%s %d %d %d%s" % (how, x, y, z, " 0 0" if how == "set" else ""))
            c("tile %d %d %d" % (x, y, z))


def entities(c, rnd):
    c.world()
    for i in OURS:
        for _ in range(12 if i == 60 else 2):
            x, y, z = c.spot()
            c("raw %d %d %d %d 0" % (x, y, z, i))
            c("base")
            c("seed %d" % rnd.getrandbits(40))
            c("inside %d %d %d" % (x, y, z))
            c("walk %d %d %d" % (x, y, z))
    for _ in range(20):
        x, y, z = c.spot()
        c("raw %d %d %d 46 0" % (x, y, z))
        c("seed %d" % rnd.getrandbits(40))
        c("exploded %d %d %d" % (x, y, z))


def display(c, rnd):
    c.world()
    for i in OURS:
        for _ in range(40 if i in (51, 90) else 6):
            x, y, z = c.scene(rnd, [0, 0, 0, 0, 5, 90, 1] if i in (51, 90) else [0])
            c("raw %d %d %d %d %d" % (x, y, z, i, rnd.choice(list(metas(i)))))
            c("base")
            c("seed %d" % rnd.getrandbits(40))
            c("display %d %d %d" % (x, y, z))
    # The order in which small numbers are added shows in the last bit, and most often around 0, 0.
    for i in (50, 55, 74, 76, 94):
        for _ in range(100):
            at = (rnd.randint(-1, 0), 100, rnd.randint(-1, 0))
            c("raw %d %d %d %d %d" % (*at, i, rnd.choice(list(metas(i)))))
            c("base")
            c("seed %d" % rnd.getrandbits(40))
            c("display %d %d %d" % at)


def leaves(c, rnd):
    """Every leaf of a tangle of leaves and logs decides whether it is still fed."""
    for n in range(12):
        c.world(n)
        r = 5
        density = rnd.choice([0.4, 0.6, 0.8])
        for x in range(-r, r + 1):
            for y in range(-r, r + 1):
                for z in range(-r, r + 1):
                    block = 18 if rnd.random() < density else 17 if rnd.random() < 0.02 else 0
                    if block:
                        c("raw %d %d %d %d %d" % (x, 60 + y, z, block, rnd.randrange(3) + (8 if block == 18 and rnd.random() < 0.7 else 0)))
        c("base")
        for _ in range(4):
            c("set %d %d %d 17 0" % tuple(v + o for v, o in zip((rnd.randint(-4, 4), rnd.randint(-4, 4), rnd.randint(-4, 4)), (0, 60, 0))))
            c("set %d %d %d 0 0" % tuple(v + o for v, o in zip((rnd.randint(-4, 4), rnd.randint(-4, 4), rnd.randint(-4, 4)), (0, 60, 0))))
        for _ in range(250):
            c("tick %d %d %d" % (rnd.randint(-r, r), 60 + rnd.randint(-r, r), rnd.randint(-r, r)))
    # Next to missing chunks a leaf shares the fate of the leaf that was looked at before it.
    for n in range(4):
        c.world(n + 50)
        spots = []
        for k in range(60):
            x, z = rnd.choice([-48, -46, -44, -20, 0, 30, 43, 45, 47]), rnd.randint(-48, 47)
            spots.append((x, 60 + k % 3 * 12, z))
            c("raw %d %d %d 18 %d" % (*spots[-1], 8 + rnd.randrange(3)))
            if rnd.random() < 0.5:
                c("raw %d %d %d 17 0" % (x, 61 + k % 3 * 12, z))
        c("base")
        for _ in range(150):
            at = rnd.choice(spots)
            c("tick %d %d %d" % at)
            if rnd.random() < 0.3:
                c("raw %d %d %d 18 9" % at)
                c("base")


def fires(c, rnd):
    """Whole fires in small wooden scenes, run by scheduled ticks until they are out."""
    for n in range(14):
        c.world(n * 7 + 3)
        c("fill -6 59 -6 6 59 6 %d 0" % rnd.choice([1, 3, 87, 5]))
        for _ in range(130):
            c("raw %d %d %d %d 0" % (rnd.randint(-5, 5), rnd.randint(60, 65), rnd.randint(-5, 5), rnd.choice([5, 5, 17, 18, 35, 47, 85, 53, 31, 46, 1, 87, 0, 20])))
        c("raw 0 60 0 0 0")
        c("base")
        c("set 0 60 0 51 0")
        c("run 500")


def raining(c, rnd):
    """Rain puts out fires and waters farmland, but only under the open sky and where it can rain."""
    for n in range(10):
        c.world(n * 11 + 5)
        ox, oz = rnd.randint(-30, 30), rnd.randint(-30, 30)
        c("fill %d 59 %d %d 59 %d %d 0" % (ox - 6, oz - 6, ox + 6, oz + 6, rnd.choice([1, 3, 87])))
        for _ in range(90):
            c("raw %d %d %d %d 0" % (ox + rnd.randint(-5, 5), rnd.randint(60, 65), oz + rnd.randint(-5, 5), rnd.choice([5, 17, 18, 35, 47, 85, 1, 87, 20, 0])))
        for x in range(-6, 7):
            c("raw %d 60 %d 60 %d" % (ox + x, oz + 6, rnd.randrange(8)))
            c("raw %d %d %d 5 0" % (ox + x, 64, oz + 6) if x % 3 == 0 else "raw %d 61 %d 59 3" % (ox + x, oz + 6))
        c("raw %d 60 %d 0 0" % (ox, oz))
        c("light")
        c("rain 1")
        c("base")
        c("set %d 60 %d 51 0" % (ox, oz))
        c("run 200")
        for _ in range(3):
            c("set %d %d %d 51 0" % (ox + rnd.randint(-5, 5), rnd.randint(61, 66), oz + rnd.randint(-5, 5)))
            c("run 60")
        for _ in range(60):
            c("tick %d 60 %d" % (ox + rnd.randint(-6, 6), oz + 6))


def portals(c, rnd):
    for n in range(120):
        if n % 60 == 0:
            c.world(n)
        x, y, z = c.spot()
        along_x = rnd.random() < 0.5
        put = lambda a, u, b, m=0: c("raw %d %d %d %d %d" % (x + (a if along_x else 0), y + u, z + (0 if along_x else a), b, m))
        for a in range(-1, 3):
            for u in range(-1, 4):
                edge = a in (-1, 2) or u in (-1, 3)
                if edge and not (rnd.random() < 0.03):
                    put(a, u, 49)
                elif not edge and rnd.random() < 0.02:
                    put(a, u, rnd.choice([1, 51]))
        c("base")
        at = rnd.choice([0, 0, 1])
        c("set %d %d %d 51 0" % (x + (at if along_x else 0), y, z + (0 if along_x else at)))
        a, u = rnd.randint(-1, 2), rnd.randint(-1, 3)
        c("set %d %d %d 0 0" % (x + (a if along_x else 0), y + u, z + (0 if along_x else a)))


def falling(c, rnd):
    for n in range(6):
        c.world(n)
        for _ in range(40):
            x, z = rnd.randint(-14, 14), rnd.randint(-14, 14)
            c("raw %d 40 %d %d 0" % (x, z, rnd.choice([1, 9, 51])))
            c("set %d %d %d %d 0" % (x, rnd.randint(41, 60), z, rnd.choice([12, 13])))
        c("run 8")


def growing(c, rnd):
    """Random ticks on a lit garden: crops, saplings, grass, mushrooms, cactus, reeds, farmland, snow and ice."""
    for n in range(16):
        c.world(n + 100)
        c("fill -12 59 -12 12 59 12 3 0")
        for x in range(-9, 10):
            for z in range(-9, 10):
                ground = rnd.choice([2, 3, 60, 60, 12, 9, 2, 1, 44])
                c("raw %d 60 %d %d %d" % (x, z, ground, rnd.randrange(8) if ground == 60 else 0))
                top = {2: [6, 31, 37, 38, 83, 0, 0, 78, 3], 60: [59, 59, 59, 0, 1], 12: [81, 32, 0, 83], 3: [0, 39, 40, 6, 1, 83],
                       1: [39, 40, 78, 79, 80, 50, 89], 9: [0], 44: [0]}[ground]
                block = rnd.choice(top)
                c("raw %d 61 %d %d %d" % (x, z, block, {59: rnd.randrange(8), 6: rnd.choice([0, 1, 2, 8, 9, 10]), 81: rnd.choice([0, 14, 15]),
                                                       83: rnd.choice([0, 14, 15]), 50: 5, 31: 1}.get(block, 0)))
        if n % 3 == 0:
            c("fill -10 66 -10 4 66 4 1 0")
        c("light")
        c("lit %d 62 %d" % (rnd.randint(-9, 9), rnd.randint(-9, 9)))
        c("seed %d" % rnd.getrandbits(40))
        for _ in range(900):
            c("tick %d %d %d" % (rnd.randint(-9, 9), rnd.choice([60, 61, 61, 61, 62]), rnd.randint(-9, 9)))
        for _ in range(100):
            c("canstay %d 61 %d" % (rnd.randint(-9, 9), rnd.randint(-9, 9)))


def trees(c, rnd):
    for kind in range(4):
        for n in range(12):
            c.world(n)
            c("fill -8 59 -8 8 59 8 2 0")
            c("raw 0 60 0 6 %d" % (kind + 8))
            if n % 4 == 3:
                c("raw %d %d %d 1 0" % (rnd.randint(-1, 1), rnd.randint(62, 66), rnd.randint(-1, 1)))
            c("light")
            c("seed %d" % rnd.getrandbits(40))
            for _ in range(60):
                c("tick 0 60 0")


def edges(c, rnd):
    """Any block with any metadata it can hold, at the bottom and the top of the world and in the middle."""
    c.world()
    whole = [i for i in OURS if i not in (26, 90, 52)]
    for i in whole:
        for n in range(16):
            x, _, z = c.spot()
            y = rnd.choice([0, 0, 1, 126, 127, 127, 64])
            near = rnd.choice([SCENERY, whole, whole + [0] * 60, [i, 0, 1]])
            for dx in range(-1, 2):
                for dy in range(-1, 2):
                    for dz in range(-1, 2):
                        if 0 <= y + dy < 128:
                            block = rnd.choice(near)
                            # A block whose tile entity is missing or a half of a pair is no scene the game makes.
                            c("raw %d %d %d %d %d" % (x + dx, y + dy, z + dz, block, rnd.choice(list(metas(block))) if block not in (54, 61, 62, 23) else rnd.randint(2, 5)))
            c("raw %d %d %d %d %d" % (x, y, z, i, rnd.choice(list(metas(i)))))
            c("shape %d %d %d" % (x, y, z))
            c("base")
            c("seed %d" % rnd.getrandbits(40))
            for face in range(6):
                c("canplace %d %d %d %d %d %d" % (x, y, z, rnd.choice(whole), face, rnd.randrange(2)))
            for _ in range(4):
                at = x + rnd.randint(-1, 1), y + rnd.randint(-1, 1), z + rnd.randint(-1, 1)
                act = rnd.choice(["tick", "notify", "set", "place", "use", "click", "display", "canstay"])
                if at[1] < 0 or at[1] > 127:
                    act = rnd.choice(["set", "place"])
                c("%s %d %d %d%s" % (act, *at, {"notify": " %d" % rnd.choice([0, 1, 76]), "set": " %d %d" % (rnd.choice(whole + [0] * 30), rnd.choice([0, 0, 1, 5])),
                                                "place": " %d %d %s 0" % (rnd.choice(whole), rnd.randrange(6), rnd.uniform(-720, 720))}.get(act, "")))


def borders(c, rnd):
    """At the edge of the loaded land, blocks look over it. Beta makes the chunks they look into; which, and in
    what order, must be the same."""
    c.world()
    for i in IDS:
        if i in (34, MOVING):
            continue
        powered = i in PISTONS | REDSTONE | {64, 71, 96, 46, 25, 23}
        # Lava hardening beside water smokes with unseeded numbers, so the two do not meet.
        near = SCENERY + [i, i] + ([] if i in (10, 11) else [9]) + ([76, 75, 55, 69] if powered else [])
        for _ in range(24):
            x, z = rnd.choice([-48, 47]), rnd.choice([-48, 47, rnd.randint(-46, 45)])
            if rnd.random() < 0.5:
                x, z = z, x
            y = rnd.randint(4, 120)
            for dx in range(-1, 2):
                for dy in range(-1, 2):
                    for dz in range(-1, 2):
                        if -48 <= x + dx < 48 and -48 <= z + dz < 48:
                            block = rnd.choice(near) if dy != -1 or rnd.random() < 0.3 else rnd.choice([1, 2, 12, 60, 81, 87])
                            c("raw %d %d %d %d %d" % (x + dx, y + dy, z + dz, block, rnd.choice(list(metas(block))) if block in REDSTONE else scenery_meta(rnd, block)))
            c("raw %d %d %d %d %d" % (x, y, z, i, rnd.choice(list(metas(i)))))
            c("base")
            act = rnd.choice(["notify", "notify", "tick", "tick", "place", "set", "clear", "use", "display"])
            c("grow")
            c("seed %d" % rnd.getrandbits(40))
            for _ in range(8 if act in ("tick", "display") else 1):
                c("%s %d %d %d%s" % ({"clear": "set"}.get(act, act), x, y, z, {
                    "notify": " %d" % rnd.choice([0, 1, 76]), "set": " %d %d" % (i, rnd.choice([0, 1, 2, 5])), "clear": " 0 0",
                    "place": " %d %d %s 0" % (i, rnd.randrange(6), rnd.uniform(-720, 720))}.get(act, "")))


CATEGORIES = OrderedDict((f.__name__, f) for f in (
    statics, textures, shapes, traces, rays, shared, heard, looks, drops, placement, placing, neighbors, setting, setters, using, contents, entities,
    display, leaves, fires, raining, portals, falling, growing, trees, edges, borders))


def token(t):
    try:
        return float(t)
    except ValueError:
        return t


def tokens(text):
    for mark in "=,[];|:x":
        text = text.replace(mark, " %s " % mark)
    return [token(t) for t in text.split()]


def main():
    verbose = "-v" in sys.argv
    chosen = [a for a in sys.argv[1:] if a != "-v"] or list(CATEGORIES)
    failed = False
    for name, again in [(name, again) for name in chosen for again in range(1 if name in ("statics", "textures", "shapes") else SCALE)]:
        c = Cases()
        c.category = name
        CATEGORIES[name](c, rng(f"{name} {again}" if again else name))
        text = "\n".join(c.lines) + "\n"
        want = dict(json.loads(line) for line in run_oracle("BlocksOracle", text))
        got = dict(json.loads(line) for line in run_probe("blocks_probe", [], text))
        wrong = [n for n in sorted(want.keys() | got.keys())
                 if want.get(n) != got.get(n) and tokens(want.get(n, "")) != tokens(got.get(n, ""))]
        crashed = [n for n, r in want.items() if r.startswith("threw") or r.startswith("?")]
        ok = not wrong and not crashed and want
        failed |= not ok
        print("%s %-10s %d/%d answers equal" % ("PASS" if ok else "FAIL", name, len(want) - len(wrong), len(want)))
        if crashed:
            print("  the game threw on %d lines, first %r: %s" % (len(crashed), c.lines[crashed[0] - 1], want[crashed[0]]))
        for n in wrong[:60 if verbose else 4]:
            print("  line %d  %s\n    beta  %s\n    melon %s" % (n, c.lines[n - 1], want.get(n, "")[:700], got.get(n, "")[:700]))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
