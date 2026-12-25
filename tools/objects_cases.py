"""Random scenes for tools/test_objects_parity.py. Each function yields the command lines of one case."""
import math

SOLID = [1, 3, 4, 5, 12, 13, 17, 24, 35, 45, 49]
ODD = [44, 53, 60, 67, 78, 79, 81, 85, 88, 30, 20, 18]


def num(v):
    return repr(round(v, 6))


# Which arguments of a command are a position.
PLACES = {"b": (1,), "set": (1,), "fill": (1, 4), "e": (2,), "bolt": (1,), "boom": (1,), "painting": (1,), "moveto": (2,)}
# Places to move whole scenes to, in chunks: about the middle, where the terrain breaks, and near the edge of the world.
FAR = [0, 0, 1, -1, -3, 77, -4097, 62500, -784426, 784426, 1874000, -1874000]


class Scene:
    """`where` picks another place for the scene, now and then: off the chunk grid, far out, low or high."""
    def __init__(self, r, where=None):
        self.r, self.lines, self.count, self.ticks, self.shift = r, [], 0, 0, (0, 0, 0)
        if where and where.random() < 0.6:
            x, z = where.choice(FAR), where.choice(FAR)
            self.lines.append(f"origin {x} {z}")
            self.shift = x * 16 + where.randint(-8, 8), where.choice([0, 0, -57, 48]), z * 16 + where.randint(-8, 8)

    def add(self, *parts):
        if any(self.shift) and parts[0] in PLACES:
            parts = list(parts)
            for first in PLACES[parts[0]]:
                for axis in range(3):
                    parts[first + axis] += self.shift[axis]
        self.lines.append(" ".join(num(p) if isinstance(p, float) else str(p) for p in parts))

    def block(self, x, y, z, id, meta=0):
        self.add("b", x, y, z, id, meta)

    def fill(self, x0, y0, z0, x1, y1, z1, id, meta=0):
        self.add("fill", x0, y0, z0, x1, y1, z1, id, meta)

    def entity(self, kind, pos, motion=(0.0, 0.0, 0.0), yaw=None, pitch=0.0, extra=()):
        yaw = self.r.uniform(-180, 180) if yaw is None else yaw
        self.add("e", kind, *map(float, pos), *map(float, motion), float(yaw), float(pitch), self.r.getrandbits(40), *extra)
        self.count += 1
        return self.count - 1

    def track(self):
        """Count an entity that another command creates."""
        self.count += 1
        return self.count - 1

    def run(self, n):
        self.ticks += n
        self.add("run", n)


def terrain(s, density=0.12, blocks=SOLID, floor=1, size=10):
    s.fill(-size, 60, -size, size, 63, size, floor)
    for x in range(-size, size + 1):
        for z in range(-size, size + 1):
            if s.r.random() < density:
                for y in range(64, 64 + s.r.randint(1, 3)):
                    s.block(x, y, z, s.r.choice(blocks))


def pool(s, liquid=9, size=5, depth=2):
    for x in range(-size, size + 1):
        for z in range(-size, size + 1):
            for y in range(64 - depth, 64):
                s.block(x, y, z, liquid)


def spot(s, reach=6.0, low=65.0, high=70.0):
    return s.r.uniform(-reach, reach), s.r.uniform(low, high), s.r.uniform(-reach, reach)


def push(s, flat=0.5, up=0.5):
    return s.r.uniform(-flat, flat), s.r.uniform(-up, up), s.r.uniform(-flat, flat)


def rider(s, vehicle, pos):
    who = s.entity("player", pos)
    s.add("ride", who, vehicle)
    return who


def items(s):
    terrain(s, blocks=SOLID + ODD, floor=s.r.choice([1, 79, 88]))
    if s.r.random() < 0.5:
        pool(s, s.r.choice([9, 9, 11]), 4)
    s.add("ready")
    for _ in range(6):
        s.entity("item", spot(s, low=62.0), push(s), extra=(s.r.choice([1, 4, 263, 264, 280]), s.r.randint(1, 64), 0))
    s.run(60)


def currents(s):
    """Water running down a channel, carrying items and boats."""
    s.fill(-10, 60, -10, 10, 63, 10, 1)
    for x in range(-8, 9):
        for z in range(-3, 4):
            level = min(abs(x), 7) if s.r.random() < 0.9 else s.r.randint(0, 15)
            s.block(x, 64, z, 9, level)
    s.add("ready")
    for _ in range(4):
        s.entity("item", spot(s, 3.0, 64.2, 66.0), push(s, 0.1, 0.1), extra=(1, 1, 0))
    s.entity("boat", spot(s, 3.0, 65.0, 66.0), push(s, 0.1, 0.1))
    s.run(50)


def flights(s):
    terrain(s, 0.15, SOLID + ODD)
    if s.r.random() < 0.4:
        pool(s, 9, 4)
    s.add("ready")
    for _ in range(3):
        kind = s.r.choice(["cart", "boat", "tnt", "falling"])
        s.entity(kind, spot(s, 5.0, 64.5, 66.0), extra={"cart": (s.r.randint(0, 2), 0, 0.0, 0.0), "tnt": (300,), "falling": (12,)}.get(kind, ()))
    for _ in range(6):
        kind = s.r.choice(["arrow", "snowball", "fireball"])
        extra = push(s, 2.0, 2.0) if kind == "fireball" else ()
        s.entity(kind, spot(s, 7.0, 65.0, 69.0), push(s, 1.5, 1.0), yaw=0.0, extra=tuple(map(float, extra)))
    s.run(50)


def shots(s):
    terrain(s, 0.05)
    s.add("ready")
    who = [s.entity("player", spot(s, 6.0, 66.0, 68.0), pitch=s.r.uniform(-60, 60)) for _ in range(2)]
    for kind in s.r.sample(["arrow", "snowball", "egg", "fireball", "arrow"], 4):
        s.add("shoot", kind, s.r.choice(who), *(map(float, push(s, 10.0, 5.0)) if kind == "fireball" else ()))
        s.track()
    s.run(45)


def hooks(s):
    terrain(s, 0.05)
    pool(s, 9, 6, 3)
    s.add("ready")
    who = s.entity("player", (s.r.uniform(-7, 7), 66.0, 7.5), yaw=180.0 + s.r.uniform(-30, 30), pitch=s.r.uniform(-20, 40))
    s.add("hold", who, 346)
    if s.r.random() < 0.3:
        s.entity("cart", (s.r.uniform(-3, 3), 65.0, 3.0), extra=(0, 0, 0.0, 0.0))
    s.add("shoot", "hook", who)
    hook = s.track()
    s.run(s.r.choice([15, 60, 600]))
    s.add("reel", hook)
    s.run(20)


def falling(s):
    terrain(s, 0.2, SOLID + ODD + [50, 6])
    if s.r.random() < 0.5:
        pool(s, 9, 4)
    s.add("ready")
    for _ in range(6):
        x, y, z = spot(s, 7.0, 66.0, 74.0)
        s.entity("falling", (math.floor(x) + 0.5, y, math.floor(z) + 0.5), extra=(s.r.choice([12, 13]),))
    s.run(50)


def tnt(s):
    terrain(s, 0.3, SOLID)
    s.add("ready")
    for _ in range(3):
        s.entity("tnt", spot(s, 5.0, 64.5, 68.0), push(s, 0.2, 0.2), extra=(s.r.randint(0, 25),))
    for _ in range(3):
        s.entity("item", spot(s, 5.0), extra=(4, 5, 0))
    s.run(35)


def booms(s):
    terrain(s, 0.4, SOLID + ODD + [46, 14, 16, 21, 56, 73, 82, 89])
    s.add("ready")
    for _ in range(4):
        kind = s.r.choice(["cart", "boat", "item", "tnt", "falling"])
        extra = {"cart": (0, 0, 0.0, 0.0), "item": (1, 3, 0), "tnt": (99,), "falling": (12,)}.get(kind, ())
        s.entity(kind, spot(s, 6.0, 64.5, 68.0), extra=extra)
    for _ in range(2):
        s.add("boom", *spot(s, 5.0, 62.0, 67.0), s.r.choice([1.0, 3.0, 4.0, 5.0, 6.0]), s.r.randint(0, 1))
        s.add("report")
    s.run(5)


def paintings(s):
    s.fill(-8, 60, -8, 8, 63, 8, 1)
    for _ in range(3):
        x, z, w, h = s.r.randint(-6, 4), s.r.randint(-6, 4), s.r.randint(0, 5), s.r.randint(0, 5)
        along = s.r.random() < 0.5
        s.fill(x, 64, z, x + (w if along else 0), 64 + h, z + (0 if along else w), s.r.choice([1, 5, 20]))
        walls = [(x + (w // 2 if along else 0), 64 + h // 2, z + (0 if along else w // 2), along)]
        s.walls = getattr(s, "walls", []) + walls
    s.add("ready")
    for x, y, z, along in s.walls:
        for _ in range(2):
            s.add("painting", x, y, z, s.r.choice([0, 2] if along else [1, 3]))
            s.track()
    s.run(3)
    s.fill(-8, 64, -8, 0, 70, 0, 0)
    s.run(100)


def boats(s):
    s.fill(-10, 58, -10, 10, 63, 10, 1)
    pool(s, 9, s.r.randint(4, 9), 3)
    for _ in range(6):
        s.block(s.r.randint(-8, 8), 64, s.r.randint(-8, 8), s.r.choice([78, 1, 78]))
    s.add("ready")
    fleet = [s.entity("boat", spot(s, 5.0, 63.0, 66.0), push(s, 0.4, 0.2)) for _ in range(3)]
    if s.r.random() < 0.6:
        rider(s, fleet[0], (0.0, 66.0, 0.0))
    s.run(40)
    s.add("hit", fleet[1], s.r.randint(1, 5))
    s.run(20)


def rails(s, kinds, metas, density=0.8):
    s.fill(-10, 60, -10, 10, 63, 10, 1)
    for x in range(-8, 9):
        for z in range(-8, 9):
            q = s.r.random()
            if q < density:
                id = s.r.choice(kinds)
                meta = s.r.choice(metas if id == 66 else [0, 1, 0, 1, 2, 3, 4, 5])
                s.block(x, 64, z, id, meta + (8 if id == 27 and s.r.random() < 0.7 else 0))
            elif q > 0.96:
                s.block(x, 64, z, 1)


def carts(s, types=(0,), riders=False, n=3):
    fleet = []
    for _ in range(n):
        kind = s.r.choice(types)
        fuel = (s.r.choice([5, 400]), *map(float, (s.r.uniform(-1, 1), s.r.uniform(-1, 1)))) if kind == 2 else (0, 0.0, 0.0)
        fleet.append(s.entity("cart", spot(s, 6.0, 64.0, 65.0), push(s, 0.6, 0.1), extra=(kind, *fuel)))
    if riders:
        rider(s, fleet[0], (0.0, 66.0, 0.0))
    return fleet


def carts_plain(s):
    rails(s, [66], list(range(10)))
    s.add("ready")
    carts(s, riders=s.r.random() < 0.4)
    s.run(60)


def carts_powered(s):
    rails(s, [66, 27, 27], list(range(6)))
    s.add("ready")
    carts(s, riders=s.r.random() < 0.4)
    s.run(60)


def carts_furnace(s):
    rails(s, [66, 66, 27], [0, 1, 0, 1, 6, 7, 8, 9])
    s.add("ready")
    carts(s, (2, 2, 0, 1))
    s.run(80)


def carts_line(s):
    """A long straight track with hills, and carts running into each other."""
    s.fill(-20, 60, -2, 20, 63, 2, 1)
    y = 64
    for x in range(-20, 21):
        step = s.r.choice([0, 0, 0, 1, -1]) if -18 < x < 18 else 0
        rail = s.r.choice([66, 66, 66, 27])
        power = 8 if rail == 27 and s.r.random() < 0.8 else 0
        if step == 1:
            s.fill(x, 63, 0, x, y - 1, 0, 1)
            s.block(x, y, 0, rail, 2 + power)
            y += 1
        elif step == -1 and y > 64:
            y -= 1
            s.fill(x, 63, 0, x, y - 1, 0, 1)
            s.block(x, y, 0, rail, 3 + power)
        else:
            s.fill(x, 63, 0, x, y - 1, 0, 1)
            s.block(x, y, 0, rail, 1 + power)
    s.block(-20, 65, 0, 1)
    s.add("ready")
    fleet = []
    for _ in range(4):
        kind = s.r.choice([0, 0, 1, 2])
        fuel = (100, s.r.choice([-1.0, 1.0]), 0.0) if kind == 2 else (0, 0.0, 0.0)
        fleet.append(s.entity("cart", (s.r.uniform(-15, 15), 70.0, 0.5), (s.r.uniform(-0.5, 0.5), 0.0, 0.0), extra=(kind, *fuel)))
    rider(s, fleet[0], (0.0, 70.0, 0.5))
    s.run(100)
    s.add("hit", fleet[1], 5)
    s.run(10)


def carts_loose(s):
    terrain(s, 0.1, SOLID + ODD)
    s.add("ready")
    fleet = carts(s, (0, 1, 2), n=4)
    who = s.entity("player", (0.0, 66.0, 0.0))
    s.run(20)
    s.add("hold", who, 263)
    for cart in fleet[:2]:
        s.add("use", cart, who)
    s.run(20)
    s.add("hit", fleet[2], 5)
    s.run(10)


def bolts(s):
    terrain(s, 0.1, SOLID + [5, 17, 35])
    s.add("ready")
    s.entity("item", (0.5, 65.0, 0.5), extra=(1, 1, 0))
    s.entity("cart", (1.5, 65.0, 0.5), extra=(0, 0, 0.0, 0.0))
    s.add("bolt", *(float(math.floor(v)) for v in (s.r.uniform(-2, 2), 64, s.r.uniform(-2, 2))))
    s.track()
    s.run(30)


def pickup(s):
    s.fill(-5, 60, -5, 5, 63, 5, 1)
    s.add("ready")
    who = s.entity("player", (0.0, 66.0, 0.0))
    things = [s.entity("item", spot(s, 2.0), extra=(s.r.choice([1, 4, 276]), s.r.randint(1, 3), 0)) for _ in range(3)]
    s.add("shoot", "arrow", who)
    things.append(s.track())
    for _ in range(3):
        s.run(15)
        for t in things:
            s.add("touch", t, who)
    s.run(2)


ANIMALS = ["Pig", "Sheep", "Cow", "Chicken", "Zombie", "Skeleton", "Spider", "Creeper"]


def mob(s, pos):
    return s.entity("mob:" + s.r.choice(ANIMALS), pos)


def fighter(s, pos, **kw):
    """A player who may outlast every blow. The others die: mobs go on looking at them until they respawn."""
    who = s.entity("player", pos, **kw)
    if s.r.random() < 0.5: s.add("health", who, 1000)
    return who


def fights(s):
    """Projectiles, blasts and blows against things that can be hurt."""
    terrain(s, 0.05)
    s.add("ready")
    who = [fighter(s, spot(s, 5.0, 66.0, 66.5), pitch=s.r.uniform(-10, 20)) for _ in range(2)]
    crowd = [mob(s, spot(s, 5.0, 65.0, 66.0)) for _ in range(4)]
    shots = []
    for _ in range(4):
        for kind in s.r.sample(["arrow", "snowball", "egg", "fireball"], 3):
            s.add("shoot", kind, s.r.choice(who + crowd), *(map(float, push(s, 10.0, 3.0)) if kind == "fireball" else ()))
            shots.append(s.track())
        s.run(2)
        for target in s.r.sample(shots, 2):
            s.add("strike", target, 1, s.r.choice(who))
        s.run(8)
    s.add("boom", *spot(s, 5.0, 64.0, 66.0), s.r.choice([2.0, 3.0]), s.r.randint(0, 1))
    s.run(25)


def hatching(s):
    s.fill(-6, 60, -6, 6, 63, 6, 1)
    s.add("ready")
    for _ in range(25):
        s.entity("egg", spot(s, 4.0, 64.5, 66.0), push(s, 0.2, 0.2))
    s.run(30)


def carts_mobs(s):
    """Rolling carts scoop up mobs and carry them over every kind of rail."""
    rails(s, [66, 27, 28], list(range(6)))
    s.add("ready")
    carts(s, (0, 0, 1, 2), n=4)
    for _ in range(4):
        mob(s, spot(s, 5.0, 64.5, 65.0))
    s.run(80)


def boats_mobs(s):
    s.fill(-10, 58, -10, 10, 63, 10, 1)
    pool(s, 9, 8, 3)
    s.add("ready")
    fleet = [s.entity("boat", spot(s, 5.0, 63.5, 65.0), push(s, 0.4, 0.2)) for _ in range(3)]
    for _ in range(3):
        mob(s, spot(s, 5.0, 64.5, 66.0))
    s.entity("cart", spot(s, 5.0, 64.5, 66.0), extra=(0, 0, 0.0, 0.0))
    who = rider(s, fleet[0], (0.0, 66.0, 0.0))
    s.run(40)
    s.add("use", fleet[0], who)
    s.add("use", fleet[1], who)
    s.add("strike", fleet[2], 5, who)
    s.run(20)


def hooks_mobs(s):
    terrain(s, 0.03)
    s.add("ready")
    who = s.entity("player", (0.5, 66.0, 7.5), yaw=180.0 + s.r.uniform(-15, 15), pitch=s.r.uniform(0, 30))
    s.add("hold", who, 346)
    for _ in range(5):
        mob(s, (s.r.uniform(-3, 4), 64.5, s.r.uniform(-4, 4)))
    s.add("shoot", "hook", who)
    hook = s.track()
    s.run(s.r.choice([10, 25]))
    s.add("reel", hook)
    s.run(20)


def booms_near(s):
    """Damage and knockback behind partial cover."""
    terrain(s, 0.25, SOLID + [20, 44, 53, 85])
    s.add("ready")
    for _ in range(2):
        fighter(s, spot(s, 6.0, 66.0, 67.0))
    for _ in range(5):
        mob(s, spot(s, 6.0, 64.5, 66.0))
    for _ in range(2):
        s.add("boom", *spot(s, 5.0, 64.0, 67.0), s.r.choice([1.0, 3.0, 4.0]), s.r.randint(0, 1))
        s.run(12)


def client(s):
    """A client that only follows what a server tells it."""
    terrain(s, 0.05)
    pool(s, 9, 4)
    for x in range(-8, 9):
        s.block(x, 64, 6, 66, 1)
    s.add("remote")
    s.add("ready")
    who = s.entity("player", (0.0, 66.0, 0.0))
    fleet = [s.entity(k, spot(s, 5.0, 64.0, 66.0), extra=x) for k, x in
             (("boat", ()), ("cart", (0, 0, 0.0, 0.0)), ("cart", (2, 0, 0.0, 0.0)), ("item", (1, 1, 0)), ("tnt", (10,)), ("falling", (12,)))]
    for kind in ("arrow", "snowball", "egg", "hook"):
        s.add("shoot", kind, who)
        fleet.append(s.track())
    for _ in range(8):
        for i in s.r.sample(fleet, 5):
            s.add("moveto", i, *map(float, (*spot(s, 6.0, 64.0, 66.0), s.r.uniform(-180, 360), s.r.uniform(-20, 20))), s.r.randint(1, 5))
        for i in s.r.sample(fleet, 4):
            s.add("motion", i, *map(float, push(s)))
        s.run(6)


ALL = {f.__name__: f for f in (
    items, currents, flights, shots, hooks, falling, tnt, booms, paintings, boats, carts_plain, carts_powered,
    carts_furnace, carts_line, carts_loose, bolts, pickup, fights, hatching,
    carts_mobs, boats_mobs, hooks_mobs, booms_near, client)}
