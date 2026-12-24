"""Scenes for tools/test_objects_parity.py in which the local player uses things. They need these commands:

    e me x y z ...           the player joins (see `e` in ObjectsOracle.java)
    give SLOT ID COUNT DAMAGE, wear SLOT ID DAMAGE, select SLOT
    look YAW PITCH
    click l|r                one mouse click at whatever is under the crosshair; nothing while a window is open
    drop                     the drop key
    slot N BUTTON SHIFT      a click in the open window, if it has that slot
    set X Y Z ID META        set a block as the game does, with its tile entity
    close                    close the window or the sign
"""
import math

EYE = 65.62
SPADES, PICKS, AXES = [256, 269, 273, 277, 284], [257, 270, 274, 278, 285], [258, 271, 275, 279, 286]
SWORDS, HOES = [267, 268, 272, 276, 283], [290, 291, 292, 293, 294]
WEAR = {**{i: 60 for i in SPADES + PICKS + AXES + SWORDS + HOES}, 259: 64, 346: 64, 359: 238}
DYE = 351
BLOCKS = [i for i in range(1, 97) if i not in (34, 36, 52)]
STORES = (23, 25, 54, 61, 84)
ITEMS = list(range(256, 360)) + [2256, 2257]


def hand(s, slot, item):
    """Give the player one thing. Tools are often one use from breaking."""
    full = WEAR.get(item)
    damage = s.r.choice([0, full - 2, full - 1, full]) if full else s.r.randrange(16) if item in (DYE, 35) else s.r.randrange(4) if item in (6, 17, 18, 44) else 0
    s.add("give", slot, item, 1 if full else s.r.choice([1, 1, 2, 5]), damage)


def look_at(s, x, y, z, eye=(0.5, EYE, 0.5)):
    dx, dy, dz = x - eye[0], y - eye[1], z - eye[2]
    s.add("look", math.degrees(math.atan2(-dx, dz)), -math.degrees(math.atan2(dy, math.hypot(dx, dz))))


def join(s, x=0.5, z=0.5):
    who = s.entity("me", (x, EYE + 0.01, z), yaw=0.0)
    s.run(3)
    return who


def rummage(s):
    """Click around in whatever window opened, then close it."""
    for _ in range(s.r.randint(0, 5)):
        s.add("slot", s.r.choice([-999, s.r.randrange(63)]), s.r.randrange(2), s.r.randrange(2))
    s.run(1)
    s.add("close")


def use_on_blocks(s):
    """Every item on every sort of block."""
    s.fill(-8, 60, -8, 8, 63, 8, 1)
    stores = []
    for x in range(-4, 5):
        for z in range(-4, 5):
            if abs(x) + abs(z) < 2:
                continue
            ground = s.r.choice([1, 2, 2, 2, 3, 12, 60, 60, 13, 88, 5, 9, 11, 20])
            s.block(x, 63, z, ground)
            on = s.r.choice([0, 0, 0, 1, 5, 20, 85, 44, 53, 17, 49, 58, 61, 54, 23, 84, 25, 66, 27, 28, 78, 92, 69, 77, 96, 93, 51, 26])
            if ground == 2: on = s.r.choice([on, 6, 31, 37, 0])
            if ground == 60: on = s.r.choice([59, 59, 0])
            if ground in (9, 11): on = 0
            if on in STORES: stores.append((x, z, on))
            elif on: s.block(x, 64, z, on, 1 if on == 77 else 0)
            if on in (1, 5, 17) and s.r.random() < 0.5: s.block(x, 65, z, on)
    s.add("ready")
    for x, z, on in stores: s.add("set", x, 64, z, on, 0 if on in (25, 84) else s.r.randint(2, 5))
    join(s)
    for _ in range(14):
        hand(s, 0, s.r.choice(ITEMS + BLOCKS + [323, 351, 324, 355, 331, 259, 2256] * 4 + HOES))
        near = [(x, z) for x in range(-4, 5) for z in range(-4, 5) if 1 < abs(x) + abs(z)]
        x, z = s.r.choice(near)
        look_at(s, x + s.r.random(), 64 + s.r.uniform(-0.1, 1.2), z + s.r.random())
        s.add("click", "r" if s.r.random() < 0.85 else "l")
        rummage(s)
        s.run(s.r.randint(0, 3))


def use_in_air(s):
    """Every item with nothing but far things in view."""
    s.fill(-9, 60, -9, 9, 63, 9, 1)
    s.add("ready")
    who = join(s)
    for _ in range(14):
        s.add("health", who, s.r.randint(1, 20))
        if s.r.random() < 0.7: s.add("give", s.r.randint(1, 35), 262, s.r.randint(1, 3), 0)
        hand(s, 0, s.r.choice(ITEMS + [261, 261, 332, 344] * 8))
        s.add("look", s.r.uniform(-180, 180), s.r.uniform(-90, 30))
        s.add("click", "r")
        s.run(s.r.randint(1, 6))
        if s.r.random() < 0.3: s.add("drop")
    s.run(30)


def use_rod(s):
    s.fill(-9, 58, -9, 9, 63, 9, 1)
    for x in range(-6, 7):
        for z in range(3, 9):
            for y in (61, 62, 63): s.block(x, y, z, 9)
    s.add("ready")
    join(s)
    for _ in range(3): s.entity("mob:" + s.r.choice(["Pig", "Zombie", "Chicken"]), (s.r.uniform(-3, 3), 64.0, s.r.uniform(2, 4)))
    for _ in range(4):
        hand(s, 0, 346)
        s.add("look", s.r.uniform(-30, 30), s.r.uniform(-20, 30))
        s.add("click", "r")
        s.run(s.r.choice([3, 20, 90]))
        s.add("click", "r")
        s.run(s.r.choice([1, 15]))


def use_painting(s):
    """Walls with holes, so that often no picture fits."""
    s.fill(-9, 60, -9, 9, 63, 9, 1)
    d = s.r.choice([-3, -2, 2, 3])
    along_x = s.r.random() < 0.5
    for a in range(-4, 5):
        for y in range(64, 68):
            if s.r.random() < 0.72:
                s.block(*((a, y, d) if along_x else (d, y, a)), 4)
    s.add("ready")
    who = join(s)
    s.add("give", 0, 321, 5, 0)
    for _ in range(9):
        a, y = s.r.uniform(-3, 4), s.r.uniform(64, 68)
        face = d if d > 0 else d + 1
        look_at(s, *((a, y, face) if along_x else (face, y, a)))
        s.add("click", s.r.choice("rrrl"))
        s.run(s.r.randint(0, 2))
    s.run(25)


def use_vehicles(s):
    s.fill(-9, 58, -9, 9, 63, 9, 1)
    for x in range(-7, 8):
        for z in range(2, 8):
            for y in (61, 62, 63): s.block(x, y, z, 9)
    for x in range(-7, 8): s.block(x, 64, -2, s.r.choice([66, 66, 27, 28]), 1)
    if s.r.random() < 0.3: s.block(1, 64, 3, 78)
    s.add("ready")
    join(s)
    things = [328, 342, 343, 333, 333, 263, 280, 276, 342]
    for _ in range(16):
        s.add("give", 0, s.r.choice(things), s.r.choice([1, 2]), 0)
        for n in s.r.sample(range(1, 36), 2): s.add("give", n, s.r.choice([4, 17, 263]), s.r.randint(1, 64), 0)
        x = s.r.uniform(-1.5, 2.5)
        look_at(s, x, 64.0 + s.r.uniform(0, 0.6), s.r.choice([-1.5, 2.5, 3.5]))
        s.add("click", s.r.choice("rrrl"))
        rummage(s)
        s.run(s.r.randint(0, 6))
    s.run(20)


def use_bucket(s):
    s.fill(-9, 60, -9, 9, 63, 9, 1)
    for x in range(-4, 5):
        for z in range(-4, 5):
            if abs(x) + abs(z) > 1 and s.r.random() < 0.5:
                s.block(x, 63, z, s.r.choice([9, 11, 8, 10]), s.r.choice([0, 0, 0, 3]))
            elif abs(x) + abs(z) > 1 and s.r.random() < 0.2:
                s.block(x, 64, z, s.r.choice([1, 78, 31, 50, 66]))
    s.add("ready")
    join(s)
    for _ in range(2): s.entity("mob:Cow", (s.r.uniform(-2, 3), 64.0, s.r.uniform(1.5, 3)))
    for _ in range(14):
        s.add("give", 0, s.r.choice([325, 325, 326, 327, 335]), s.r.choice([1, 1, 3]), 0)
        look_at(s, s.r.uniform(-4, 4), s.r.uniform(63.5, 65), s.r.uniform(-4, 4))
        s.add("click", "r")
        s.run(s.r.randint(0, 2))


def use_on_mobs(s):
    s.fill(-9, 60, -9, 9, 63, 9, 1)
    s.add("ready")
    who = join(s)
    herd = []
    for a in range(6):
        x, z = 0.5 + 2.2 * math.cos(a * 1.047), 0.5 + 2.2 * math.sin(a * 1.047)
        kind = s.r.choice(["Pig", "Sheep", "Cow", "Wolf", "Pig", "Sheep", "Zombie", "Chicken", "Squid", "Slime"])
        s.entity("mob:" + kind, (x, 64.0, z))
        herd.append((x, z))
    s.add("health", who, 1000)
    for _ in range(18):
        hand(s, 0, s.r.choice([329, 329, DYE, DYE, 359, 359, 325, 352, 352, 319, 320, 296, 280, 1] + SWORDS + PICKS + HOES))
        x, z = s.r.choice(herd)
        look_at(s, x, s.r.uniform(64.1, 65.0), z)
        s.add("click", s.r.choice("rrl"))
        s.run(s.r.randint(0, 5))


def use_pickup(s):
    """Items and arrows on the ground, and an inventory that is nearly full."""
    s.fill(-9, 60, -9, 9, 63, 9, 1)
    s.add("ready")
    who = join(s)
    full = s.r.random() < 0.6
    loot = [17, 334, 4, 262, 276, 332, 6, 35]
    for n in range(36):
        if full and s.r.random() < 0.95: s.add("give", n, *s.r.choice([(1, 64, 0), (4, 63, 0), (17, 60, 0), (262, 62, 0), (332, 15, 0), (276, 1, 9), (334, 64, 0)]))
    for _ in range(12):
        item = s.r.choice(loot)
        s.entity("item", (s.r.uniform(-1.5, 2.5), 64.5, s.r.uniform(-1.5, 2.5)), push_small(s), extra=(item, 1 if item == 276 else s.r.randint(1, 9), s.r.randrange(3) if item in (17, 6, 35) else 0))
    s.run(5)
    s.add("select", 1)
    for _ in range(4):
        s.add("give", 1, 261, 1, 0)
        s.add("give", 2, 262, s.r.randint(1, 2), 0)
        s.add("look", s.r.uniform(-180, 180), s.r.uniform(-90, -86) if s.r.random() < 0.6 else s.r.uniform(70, 90))
        s.add("click", "r")
        s.run(4)
        if s.r.random() < 0.4: s.add("drop")
    s.run(140)


def use_line_left_out(s):
    """A line that lies on the ground for a minute is gone, yet the next click still winds it in."""
    s.fill(-9, 60, -9, 9, 63, 9, 1)
    s.add("ready")
    join(s)
    hand(s, 0, 346)
    s.add("look", s.r.uniform(-180, 180), s.r.uniform(10, 80))
    s.add("click", "r")
    s.run(s.r.choice([1190, 1215, 1230, 1300]))
    for _ in range(3):
        s.add("click", "r")
        s.run(s.r.choice([1, 2, 30]))


def use_to_kill(s):
    """Weak mobs, shot and struck, for the kill statistics. The last shots land after the player died."""
    s.fill(-9, 60, -9, 9, 63, 9, 1)
    s.add("ready")
    who = join(s)
    herd = []
    for a in range(7):
        x, z = 0.5 + 3.0 * math.cos(a * 0.898), 0.5 + 3.0 * math.sin(a * 0.898)
        mob = s.entity("mob:" + s.r.choice(["Pig", "Zombie", "Creeper", "Skeleton", "Spider", "Slime", "Wolf", "PigZombie", "Sheep", "Ghast"]), (x, 64.0, z))
        s.add("health", mob, s.r.randint(1, 5))
        herd.append((x, z))
    s.add("health", who, s.r.choice([1000, 1000, 6]))
    for _ in range(16):
        x, z = s.r.choice(herd)
        shoot = s.r.random() < 0.7
        s.add("give", 0, 261 if shoot else s.r.choice([276, 268, 1]), 1, 0)
        s.add("give", 1, s.r.choice([262, 262, 262, 332, 344]), 8, 0)
        look_at(s, x, s.r.uniform(64.3, 65.0), z)
        s.add("click", "r" if shoot else "l")
        s.run(s.r.randint(1, 6))
    s.run(20)
    # A last volley; the archer is dead before it arrives.
    x, z = s.r.choice(herd)
    for _ in range(4):
        s.add("give", 0, 261, 1, 0)
        s.add("give", 1, 262, 8, 0)
        look_at(s, x, s.r.uniform(64.3, 65.0), z)
        s.add("click", "r")
    s.add("health", who, 0)
    s.run(40)


def push_small(s):
    return s.r.uniform(-0.1, 0.1), 0.0, s.r.uniform(-0.1, 0.1)


USING = {f.__name__: f for f in (use_on_blocks, use_in_air, use_rod, use_painting, use_vehicles, use_bucket, use_on_mobs, use_pickup,
                                  use_line_left_out, use_to_kill)}
