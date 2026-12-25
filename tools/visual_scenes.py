"""The scenes that tools/visual_parity.py plays on both games, and the worlds they happen in.

A world is built once by the real client. A scene opens a copy of it, with changes to level.dat, and runs the
same commands on both games (listed in tools/oracle/capture/Capture.java). No world tick passes unless a scene
asks for it with `step`, so mobs stand still."""


def click(x, y, button=0, scale=2):
    """Press and release at a place in GUI units. The default window has two pixels per unit."""
    return [f"pointer {x * scale} {y * scale}", f"down {button}", "step 1 1", f"up {button}", "step 1 1"]


def key(name):
    return [f"keydown {name}", "step 1 1", f"keyup {name}", "step 1 1"]


# The game drops clicks in the first tick of a world.
USE = ["step 1 1", "down 1", "step 1 1", "up 1", "step 1 1"]
# The figure in the inventory follows the pointer one frame late.
AWAY = ["pointer 4 4", "frames 2 1"]
# Into a cart, then a look at oneself in the inventory.
CART = USE + ["step 20 0.5", "snap"] + key("E") + key("E") + ["step 10 0.5", "snap"]


def film(pictures, ticks=1, partial=0.5):
    """Several pictures of something that moves, this many ticks apart. The scene's name gets a number for each."""
    return [f"step {ticks} {partial}", "snap"] * pictures

# ---------------------------------------------------------------------------------------------- worlds

FLOOR = 100
WALL = "35 8"
MOBS = [  # scene, entity, tags for Capture's `summon`
    ("pig", "Pig", ""), ("pig_saddled", "Pig", "Saddle=1b"), ("sheep", "Sheep", "Color=0b"), ("sheep_red", "Sheep", "Color=14b"),
    ("sheep_sheared", "Sheep", "Color=0b Sheared=1b"), ("cow", "Cow", ""), ("chicken", "Chicken", ""), ("squid", "Squid", ""),
    ("wolf", "Wolf", ""), ("wolf_angry", "Wolf", "Angry=1b"), ("wolf_tame", "Wolf", "Owner=Player_ Sitting=1b"),
    ("creeper", "Creeper", ""), ("creeper_charged", "Creeper", "powered=1b"), ("skeleton", "Skeleton", ""), ("spider", "Spider", ""),
    ("zombie", "Zombie", ""), ("zombie_hurt", "Zombie", "HurtTime=8s"), ("zombie_dying", "Zombie", "Health=0s DeathTime=10s"),
    ("pig_zombie", "PigZombie", ""), ("slime_small", "Slime", "Size=0i"), ("slime_big", "Slime", "Size=3i"),
    ("giant", "Giant", ""), ("ghast", "Ghast", ""), ("monster", "Monster", ""),
    ("boat", "Boat", ""), ("minecart", "Minecart", "Type=0i"), ("minecart_chest", "Minecart", "Type=1i"),
    ("minecart_furnace", "Minecart", "Type=2i"), ("tnt_primed", "PrimedTnt", "Fuse=40b"), ("falling_sand", "FallingSand", "Tile=12b"),
    ("arrow", "Arrow", ""), ("snowball", "Snowball", ""), ("item_tool", "Item", "Item=257,1,0"), ("item_block", "Item", "Item=1,1,0"),
    ("item_stack", "Item", "Item=4,40,0"), ("item_flat", "Item", "Item=37,3,0"), ("zombie_burning", "Zombie", "Fire=100s"),
]
LARGE = ["slime_big", "giant", "ghast"]
LIFT = {"Arrow": 1.0, "Snowball": 1.0, "Boat": 0.6, "Minecart": 0.4, "FallingSand": 1.0, "PrimedTnt": 0.5}
PAINTINGS = ["Kebab", "Pool", "Graham", "Match", "Fighters", "Skeleton", "Pigscene"]
DAMAGES = {  # Damage values that change how a block looks.
    6: [0, 1, 2], 17: [0, 1, 2], 18: [0, 1, 2], 26: [0, 8], 27: [0, 8], 29: [1, 4], 31: [0, 1, 2], 33: [1, 3], 35: list(range(16)), 43: [0, 3],
    44: [0, 1, 2, 3], 50: [5, 1], 53: [0, 1, 2, 3], 55: [0, 15], 59: [0, 3, 7], 60: [0, 7], 61: [3, 2], 62: [3], 63: [0, 6], 64: [0, 8], 65: [3],
    66: [0, 1, 2, 6], 68: [3], 69: [5, 13], 71: [0, 8], 77: [4], 78: [0, 3, 7], 86: [0, 2], 91: [2], 92: [0, 3], 93: [0, 5], 94: [3], 96: [0, 4],
}
# Air, the parts of a moving piston, flowing fluids, and the chest of April 2011 that rots away.
UNSHOWN = {0, 8, 10, 34, 36, 95}
SHOWN = [(b, d) for b in range(1, 97) if b not in UNSHOWN for d in DAMAGES.get(b, [0])]
PER_ROOM = 25

THINGS = [  # Rooms of the workshop. x, z: in front of the player; 0, 1: to the sides; a, b, d: above, higher, below; zb: behind.
    ("empty", []),
    ("chest", ["block {x} {y} {z} 54 0", "put {x} {y} {z} 0 264 12 0", "put {x} {y} {z} 1 276 1 700", "put {x} {y} {z} 13 35 64 5", "put {x} {y} {z} 26 322 1 0"]),
    ("double_chest", ["block {x} {y} {z} 54 0", "block {x1} {y} {z} 54 0", "put {x} {y} {z} 3 4 64 0", "put {x1} {y} {z} 20 45 33 0"]),
    ("furnace", ["block {x} {y} {z} 62 2", "tile {x} {y} {z}", "put {x} {y} {z} 0 15 9 0", "put {x} {y} {z} 1 263 5 0", "put {x} {y} {z} 2 265 3 0", "burn {x} {y} {z} 900 1600 120"]),
    ("workbench", ["block {x} {y} {z} 58 0"]),
    ("dispenser", ["block {x} {y} {z} 23 2", "put {x} {y} {z} 4 262 16 0"]),
    ("sign", ["block {x} {y} {z} 63 8", "sign {x} {y} {z} Melon|side by side|with Beta|1.7.3"]),
    ("wall_sign", ["block {x} {y} {zb} 1 0", "block {x} {y} {z} 68 2", "sign {x} {y} {z} On a wall||third line|"]),
    ("spawner", ["block {x} {y} {z} 52 0", "spawner {x} {y} {z} Pig"]),
    ("piston", ["block {x} {y} {z} 33 9", "block {x} {ya} {z} 34 1", "block {x1} {y} {z} 29 1"]),
    ("fire", ["block {x} {yd} {z} 87 0", "block {x} {y} {z} 51 0"]),
    ("redstone", ["fill {x0} {y} {z} {x1} {y} {z} 55 12", "block {x0} {y} {zb} 76 5", "block {x1} {y} {zb} 75 5", "block {x} {y} {zb} 94 2"]),
    ("rails", ["block {x0} {y} {z} 66 9", "block {x} {y} {z} 66 1", "block {x1} {y} {z} 27 9", "block {x} {y} {zb} 28 0"]),
    ("fluids", ["block {x0} {y} {z} 9 0", "block {x} {y} {z} 9 3", "block {x1} {y} {z} 11 0", "block {x} {y} {zb} 11 4"]),
    ("portal", ["fill {x0} {y} {z} {x1} {yb} {z} 90 0"]),
]
BLOCK_ROOMS = (len(SHOWN) + PER_ROOM - 1) // PER_ROOM
ROOMS = [name for name, _ in THINGS] + [f"blocks_{n + 1}" for n in range(BLOCK_ROOMS)]


def room(x, z, width=11, depth=11, height=4):
    """An open box with a grass floor. x and z are its low corner inside."""
    y, w, d = FLOOR, x + width, z + depth
    return [
        f"fill {x - 1} {y} {z - 1} {w} {y} {d} 2 0",
        f"fill {x - 1} {y + 1} {z - 1} {w} {y + height} {z - 1} {WALL}",
        f"fill {x - 1} {y + 1} {d} {w} {y + height} {d} {WALL}",
        f"fill {x - 1} {y + 1} {z - 1} {x - 1} {y + height} {d} {WALL}",
        f"fill {w} {y + 1} {z - 1} {w} {y + height} {d} {WALL}",
    ]


def corner(n):
    """Of the n-th room, in a grid of eight per row."""
    return 13 * (n % 8), 13 * (n // 8)


def in_room(n, back=1.5, pitch=8.0, up=0.0):
    """Feet, yaw and pitch of a player at the north wall, looking south."""
    x, z = corner(n)
    return x + 5.5, FLOOR + 1 + up, z + back, 0.0, pitch


def studio():
    """Mobs, objects and paintings, one per room."""
    out = ["create studio 404", "load 48 16 16", "clear"]
    for n, (name, kind, tags) in enumerate(MOBS):
        if name in LARGE:
            x, z = 26 * LARGE.index(name), -40
            out += room(x, z, 24, 24, 14) + [f"summon {kind} {x + 12.5} {FLOOR + 1} {z + 14.5} 150 0 {tags}".strip()]
        else:
            x, z = corner(n)
            out += room(x, z) + [f"summon {kind} {x + 5.5} {FLOOR + 1 + LIFT.get(kind, 0)} {z + 5.5} 150 0 {tags}".strip()]
    for n, motive in enumerate(PAINTINGS, len(MOBS)):
        x, z = corner(n)
        # Direction 0 hangs on the wall to the south and faces the player.
        out += room(x, z) + [f"summon Painting {x + 5.5} {FLOOR + 2.5} {z + 10.9} 180 0 Dir=0b Motive={motive}_ TileX={x + 5}i TileY={FLOOR + 2}i TileZ={z + 11}i"]
    return out + ["light", "leave"]


def workshop():
    """Containers and other things in rooms of their own, then rooms full of blocks."""
    y = FLOOR + 1
    out = ["create workshop 404", "load 48 16 16", "clear"]
    for n, (_, build) in enumerate(THINGS):
        x, z = corner(n)
        places = dict(x=x + 5, y=y, z=z + 4, x0=x + 4, x1=x + 6, ya=y + 1, yb=y + 2, yd=y - 1, zb=z + 5)
        out += room(x, z) + [line.format(**places) for line in build]
    for r in range(BLOCK_ROOMS):
        x, z = corner(len(THINGS) + r)
        out += room(x, z)
        for i, (block, damage) in enumerate(SHOWN[r * PER_ROOM:(r + 1) * PER_ROOM]):
            out.append(f"block {x + 1 + i % 5 * 2} {y} {z + 1 + i // 5 * 2} {block} {damage}")
    return out + ["light", "leave"]


# `=name command` keeps the answer, three numbers, for scenes; $name0 to $name2 use them right away.
# More land than any scene loads, so that no game makes land, and animals on it, during a scene.
WORLDS = {
    "studio": studio(),
    "workshop": workshop(),
    "land": ["create land 404", "=cave cave 0 0 40", "=sea sea 0 0 150", "load 0 0 14", "load $cave0 $cave2 14", "load $sea0 $sea2 14", "clear", "=top top 0 0", "leave"],
    "winter": ["create winter 7", "=snow snow 40", "load $snow0 $snow1 14", "clear", "=top top $snow0 $snow1", "leave"],
    "norway": ["create norway -1039736194", "load -28 -214 16", "clear", "leave"],
    "nether": ["create nether 404", "nether", "=arrival where", "load $arrival0 $arrival2 14", "=cave cave $arrival0 $arrival2 60", "clear", "leave"],
}

# ---------------------------------------------------------------------------------------------- scenes


class Scene:
    """`at` is feet, yaw, pitch; or a kept place of the world, how far above it, yaw, pitch.
    `first` runs before the view settles. `after` undoes what outlives the world, so that every scene can also be played alone.
    Everything else in `level` goes to level.dat (see `patch_level` in visual_parity.py)."""

    def __init__(self, name, commands=(), world=None, at=None, settle=60, goals=(0,), first=(), after=(), **level):
        self.name, self.commands, self.world, self.at = name, list(commands), world, at
        self.settle, self.goals, self.first, self.after, self.level = settle, goals, list(first), list(after), level


class Group:
    """Scenes that share one run of each game. `options` go to options.txt."""

    def __init__(self, name, scenes, options=None, size=(854, 480), worlds=()):
        self.name, self.scenes, self.options, self.size, self.worlds = name, scenes, options or {}, size, worlds


NOON = 6000
BAG = [  # slot, item, count, damage
    (0, 276, 1, 0), (1, 257, 1, 120), (2, 4, 64, 0), (3, 50, 33, 0), (4, 35, 12, 14), (5, 261, 1, 0), (6, 262, 64, 0), (7, 354, 1, 0), (8, 345, 1, 0),
    (9, 1, 64, 0), (10, 5, 5, 0), (17, 17, 9, 1), (18, 326, 1, 0), (20, 359, 1, 100), (30, 264, 3, 0), (35, 2, 1, 0)]
IRON = [(100, 309, 1, 0), (101, 308, 1, 0), (102, 307, 1, 0), (103, 306, 1, 0)]


def menus():
    title = ["open title", "step 1 1"]
    single, options = title + click(213, 118), title + click(163, 201)
    return [
        Scene("title", ["step 5 1"]),
        Scene("title_hover", ["pointer 426 236", "frames 1 1"]),
        Scene("worlds", single + AWAY),
        Scene("worlds_selected", single + click(213, 80) + AWAY),
        Scene("world_rename", single + click(213, 80) + click(95, 218) + AWAY),
        Scene("world_delete", single + click(213, 80) + click(172, 218) + AWAY),
        Scene("world_create", single + click(290, 194) + AWAY),
        Scene("world_create_typed", single + click(290, 194) + ["type -two", "step 1 1"] + AWAY),
        Scene("multiplayer", title + click(213, 142) + AWAY),
        Scene("multiplayer_typed", title + click(213, 142) + ["type localhost:25565", "step 8 1"] + AWAY),
        Scene("texture_packs", title + click(213, 166) + AWAY),
        Scene("options", options + AWAY),
        Scene("video_settings", options + click(213, 142) + AWAY),
        Scene("controls", options + click(213, 166) + AWAY),
        Scene("controls_waiting", options + click(213, 166) + click(80, 46) + AWAY),
        Scene("disconnected", ["open disconnected Server closed", "step 1 1"] + AWAY),
    ]


def hud():
    n = ROOMS.index("empty")
    x, z = corner(n)
    base = dict(world="workshop", at=in_room(n, pitch=20), time=NOON)
    return [
        # First, because goals are kept for all worlds, and the hint is for players without any.
        Scene("hud_hint", ["step 6 1"], goals=(), **base),
        Scene("hud_plain", **base),
        Scene("hud_items", items=BAG, **base),
        Scene("hud_armour", items=IRON, health=13, **base),
        Scene("hud_leather", items=[(100, 301, 1, 20), (103, 298, 1, 5)], health=7, **base),
        Scene("hud_low_health", ["step 3 1"], health=3, **base),
        Scene("hud_pumpkin", items=[(103, 86, 1, 0)], **base),
        Scene("hud_chat", ["chat <Player> Hello there", "chat \u00a7eSomebody joined the game.",
                           "chat A longer line that has to be broken somewhere because it is wider than the chat", "step 2 1"], **base),
        Scene("hud_chat_old", ["chat <Player> Fading", "step 190 1"], **base),
        Scene("chat_open", ["chat <Player> Before", "open chat", "type hello", "step 3 1"], **base),
        Scene("hud_record", ["record C418 - 13", "step 5 0.5"], **base),
        Scene("hud_toast", ["toast 3", "step 6 1"], **base),
        Scene("hud_debug", key("F3"), after=key("F3"), **base),
        Scene("hud_hidden", key("F1"), after=key("F1"), **base),
        Scene("pause", key("ESCAPE") + AWAY, **base),
        Scene("achievements", key("ESCAPE") + click(163, 102) + AWAY, goals=(0, 1, 2, 3), **base),
        Scene("statistics", key("ESCAPE") + click(264, 102) + AWAY, **base),
        Scene("dead", ["step 3 1"] + AWAY, health=0, **base),
        Scene("sleeping", ["open sleep"] + AWAY, **base),
        Scene("on_fire", fire=100, **base),
        Scene("hurt", hurt=8, **base),
        Scene("in_block", world="workshop", at=(x + 5.5, FLOOR - 0.9, z + 5.5, 0, 0), time=NOON),
    ]


def containers():
    def at(name):
        return dict(world="workshop", at=in_room(ROOMS.index(name), back=1.9, pitch=33), time=NOON, items=BAG + IRON)
    over = ["pointer 300 340", "frames 2 1"]
    return [
        Scene("inventory", key("E") + AWAY, **at("empty")),
        Scene("inventory_tooltip", key("E") + ["pointer 278 398", "frames 2 1"], **at("empty")),
        Scene("inventory_carrying", key("E") + click(139, 199) + ["pointer 420 200", "frames 2 1"], **at("empty")),
        Scene("chest", USE + over, **at("chest")),
        Scene("double_chest", USE + over, **at("double_chest")),
        Scene("furnace", USE + AWAY, **at("furnace")),
        Scene("workbench", USE + AWAY, **at("workbench")),
        Scene("dispenser", USE + AWAY, **at("dispenser")),
    ]


def things():
    out = []
    for n, name in enumerate(ROOMS):
        if name.startswith("blocks_"):
            out.append(Scene(name, world="workshop", at=in_room(n, back=0.4, pitch=42, up=3.6), time=NOON))
        elif name != "empty":
            out.append(Scene(f"thing_{name}", world="workshop", at=in_room(n, back=1.2, pitch=25), time=NOON))
    out.append(Scene("cracks", ["down 0", "step 12 0.5", "up 0"], world="workshop", at=in_room(ROOMS.index("workbench"), back=1.9, pitch=33), time=NOON))
    out.append(Scene("blocks_at_night", world="workshop", at=in_room(ROOMS.index("blocks_2"), back=0.4, pitch=42, up=3.6), time=18000))
    return out


def mobs():
    out, night = [], None
    for n, (name, _, _) in enumerate(MOBS):
        at = in_room(n, back=2.4, pitch=20)
        if name in LARGE:
            at = 26 * LARGE.index(name) + 12.5, FLOOR + 1, -39, 0.0, -6.0
        out.append(Scene(f"mob_{name}", world="studio", at=at, time=NOON))
        night = at if name == "zombie" else night
    out.append(Scene("mob_zombie_at_night", world="studio", at=night, time=18000))
    for n, motive in enumerate(PAINTINGS, len(MOBS)):
        out.append(Scene(f"painting_{motive.lower()}", world="studio", at=in_room(n, back=6, pitch=-5), time=NOON))
    return out


HELD = [("sword", 276, 0), ("pickaxe", 257, 0), ("stone", 1, 0), ("grass", 2, 0), ("torch", 50, 0), ("flower", 37, 0), ("bow", 261, 0), ("compass", 345, 0),
        ("clock", 347, 0), ("fence", 85, 0), ("stairs", 53, 0), ("glass", 20, 0), ("wool", 35, 11), ("leaves", 18, 1), ("bucket", 326, 0), ("rod", 346, 0),
        ("chest", 54, 0), ("cactus", 81, 0), ("slab", 44, 0), ("plate", 70, 0), ("lever", 69, 0), ("cake", 354, 0), ("map", 358, 0)]


def hands():
    base = dict(world="workshop", at=in_room(ROOMS.index("empty"), pitch=5), time=NOON)
    return [Scene(f"held_{name}", items=[(0, item, 1, damage)], **base) for name, item, damage in HELD] + [
        Scene("hand_empty", **base),
        Scene("hand_swing", ["down 0", "step 3 0.5", "up 0"], **base),
        Scene("hand_at_night", items=[(0, 276, 1, 0)], **{**base, "time": 18000}),
        Scene("third_person", key("F5"), after=key("F5"), items=[(0, 276, 1, 0)] + IRON, **base),
    ]


PARTICLES = ["bubble", "smoke", "note", "portal", "explode", "flame", "lava", "footstep", "splash", "largesmoke", "reddust", "snowballpoof",
             "snowshovel", "slime", "heart"]


def particles():
    n = ROOMS.index("empty")
    x, z = corner(n)
    base = dict(world="workshop", at=in_room(n, pitch=10), time=NOON)
    out = [Scene(f"particle_{name}", [f"particle {name} 25 {x + 5.5} {FLOOR + 2.2} {z + 4.5} 0.1 0.1 0.1", "step 3 0.5"], **base) for name in PARTICLES]
    out += [Scene(f"crumbs_{name}", [f"crumbs {x + 5} {FLOOR + 1} {z + 4} {block} 0", "step 3 0.5"], **base) for name, block in (("stone", 1), ("grass", 2))]
    return out


# Rain darkens the land in the first tick of a world.
DARKEN = {"first": ["step 1 0.5"]}


def terrain():
    def land(place="top", up=0.0, yaw=0.0, pitch=5.0, **level):
        return dict(world="land", at=(place, up, yaw, pitch), time=NOON) | (DARKEN if "rain" in level else {}) | level
    day = [("sunrise", 0, 270.0), ("morning", 1500, 150.0), ("noon", NOON, 0.0), ("sunset", 12800, 90.0), ("dusk", 13400, 90.0), ("night", 18000, 0.0), ("dawn", 22800, 270.0)]
    return [Scene(f"land_{name}", **land(up=12, yaw=yaw, time=time)) for name, time, yaw in day] + [
        Scene("land_ground", **land(yaw=200, pitch=10, time=2000)),
        Scene("land_high", **land(up=45, yaw=45, pitch=40)),
        Scene("land_sky", **land(up=12, pitch=-60, time=3000)),
        Scene("land_stars", **land(up=12, pitch=-60, time=18000)),
        Scene("land_above_clouds", **land(up=55, yaw=20, pitch=15)),
        Scene("land_rain", ["step 4 0.5"], **land(yaw=200, rain=True)),
        Scene("land_storm", **land(up=12, yaw=200, rain=True, thunder=True)),
        Scene("underwater", **land("sea", -3.5, pitch=10)),
        Scene("water_surface", **land("sea", 3, pitch=25)),
        Scene("cave", **land("cave", yaw=180)),
        Scene("snow", world="winter", at=("top", 6, 30, 10), time=NOON),
        # The real client rebuilds two distant sections a frame. In four frames it does not finish, and ours does.
        Scene("snowfall", ["step 4 0.5", "settle 0"], world="winter", at=("top", 0, 30, 5), time=NOON, rain=True, **DARKEN),
        Scene("nether", world="nether", at=("cave", 0, 180, 5)),
        Scene("nether_other_way", world="nether", at=("cave", 0, 60, -5)),
    ]


def again(prefix, *names):
    """Terrain scenes for a group with other options."""
    return [Scene(f"{prefix}_{s.name}", s.commands, s.world, s.at, s.settle, s.goals, s.first, s.after, **s.level) for s in terrain() if s.name in names]


def moving():
    def at(name, **level):
        place = {k: level.pop(k) for k in ("back", "pitch", "up") if k in level}
        return dict(world="workshop", at=in_room(ROOMS.index(name), **place), time=NOON) | level
    def land(place, up, yaw, pitch, **level):
        return dict(world="land", at=(place, up, yaw, pitch), time=NOON) | level
    cart = dict(world="studio", at=in_room([m[0] for m in MOBS].index("minecart"), back=3.2, pitch=28), time=NOON)
    fuse = dict(world="studio", at=in_room([m[0] for m in MOBS].index("tnt_primed"), back=0.6, pitch=15), time=NOON)
    return [
        Scene("walk", ["step 1 0.5", "keydown W"] + film(8, 2), after=["keyup W"], **at("empty", pitch=20)),
        Scene("walk_seen", ["keydown W"] + film(5, 3), first=key("F5"), after=["keyup W"] + key("F5"), items=IRON, **at("empty", pitch=20)),
        Scene("jump", ["step 1 0.5", "keydown SPACE"] + film(8, 2), after=["keyup SPACE"], **at("empty", pitch=20)),
        Scene("swing", ["step 1 0.5", "down 0"] + film(7), after=["up 0"], items=[(0, 276, 1, 0)], **at("empty", pitch=-20)),
        Scene("dig", ["step 1 0.5", "down 0"] + film(10, 3), after=["up 0"], **at("empty", pitch=60)),
        Scene("place", USE + film(6), items=[(0, 1, 5, 0)], **at("empty", pitch=50)),
        Scene("shoot", USE + film(6), items=[(0, 261, 1, 0), (9, 262, 5, 0)], **at("empty", pitch=-5)),
        Scene("throw", USE + film(6), items=[(0, 332, 5, 0)], **at("empty", pitch=-5)),
        Scene("water_and_lava", film(8, 4), **at("fluids", back=1.2, pitch=25)),
        Scene("fire", film(6, 2), **at("fire", back=1.2, pitch=25)),
        Scene("portal", film(6, 3), **at("portal", back=1.2, pitch=10)),
        Scene("in_portal", film(8, 5), **at("portal", back=4.5, pitch=10)),
        Scene("machines", film(5, 5), **at("redstone", back=1.2, pitch=25)),
        Scene("spawner", film(5, 3), **at("spawner", back=1.2, pitch=25)),
        Scene("pain", film(8), hurt=9, **at("empty", pitch=20)),
        Scene("explosion", ["step 36 0.5"] + film(12), **fuse),
        Scene("rain", film(6, 2), first=DARKEN["first"], rain=True, **land("top", 0, 200, 5)),
        Scene("dive", film(12, 2), **land("sea", 1.5, 0, 30)),
        Scene("clouds_drift", film(4, 20), **land("top", 45, 45, -10)),
        # The distance changes, and the pig is gone for two pictures. The first of them shows no land either in the real
        # client, which draws it before it has made it anew. Ours has it at once.
        Scene("land_anew", ["step 1 0.5", "keydown F", "step 1 0.5"] + film(3), after=["keyup F"] + key("F") * 3, world="studio", at=in_room(0, back=2.4, pitch=20), time=NOON),
        # Once a rider has seen himself, his arm stays as he holds it in the cart, also in the next world. So these are last.
        Scene("cart_arm", CART, **cart),
        Scene("cart_map", CART, items=[(0, 358, 1, 0)], **cart),
    ]


def riders():
    """On a vehicle in first person, seen by oneself with F5, and seen by others. In a group of its own because of the arm, see `cart_arm`."""
    def by(name, back=3.2, pitch=28, **level):
        return dict(world="studio", at=in_room([m[0] for m in MOBS].index(name), back=back, pitch=pitch), time=NOON) | level
    def other(name, vehicle, up, item=0):
        x, z = corner([m[0] for m in MOBS].index(name))
        return ["step 1 1", f"stranger Somebody {x + 5.5} {FLOOR + 1 + up} {z + 5.5} 150 {item}", f"ride stranger {vehicle}"]
    out = []
    # The first pictures are from the seat, the next from behind, and the last while W pushes the vehicle.
    for name in ("minecart", "boat", "pig_saddled"):
        out.append(Scene(f"ride_{name}", USE + ["step 10 0.5", "riding me", "snap"] + key("F5") + film(2, 3) + ["keydown W"] + film(3, 3) + ["riding me"],
                         after=["keyup W"] + key("F5"), items=IRON + [(0, 276, 1, 0)], **by(name)))
    out.append(Scene("ride_jockey", ["step 1 1", "ride Skeleton Spider"] + film(4, 3) + ["riding Skeleton"], **by("spider", back=1.4, pitch=20)))
    for name, vehicle, item in (("minecart", "Minecart", 0), ("boat", "Boat", 276), ("pig_saddled", "Pig", 358)):
        out.append(Scene(f"stranger_{name}", other(name, vehicle, 0.5, item) + film(4, 3) + ["riding stranger"], **by(name, back=1.8, pitch=20)))
    x, z = corner(ROOMS.index("empty"))
    out.append(Scene("stranger", ["step 1 1", f"stranger Somebody {x + 5.5} {FLOOR + 1} {z + 5.5} 150 0"] + film(2, 3), world="workshop", at=in_room(ROOMS.index("empty"), back=2.4, pitch=20), time=NOON))
    return out


def sizes(prefix):
    """A few scenes for other windows and GUI scales."""
    hand = dict(world="workshop", at=in_room(ROOMS.index("empty"), pitch=20), time=NOON, items=BAG + IRON)
    chat = ["chat <Player> Hello there", "step 2 1"]
    return [
        Scene(f"{prefix}_title", ["open title", "step 1 1"] + AWAY),
        Scene(f"{prefix}_hud", chat, **hand),
        Scene(f"{prefix}_inventory", key("E") + AWAY, **hand),
        Scene(f"{prefix}_pause", key("ESCAPE") + AWAY, **hand),
        Scene(f"{prefix}_debug", key("F3"), after=key("F3"), **hand),
        Scene(f"{prefix}_land", world="land", at=("top", 0, 200, 10), time=2000),
    ]


NORMAL, SHORT = {"viewDistance": 1}, {"viewDistance": 2}
GROUPS = [
    Group("menus", menus(), worlds=("land", "winter")),
    Group("menus_small", [Scene("small_title", ["step 1 1"]), Scene("small_options", click(110, 173, scale=1) + ["pointer 1 1", "frames 1 1"])], size=(320, 240)),
    Group("menus_large", [Scene("large_title", ["step 1 1"])], size=(1280, 720)),
    Group("hud", hud(), SHORT),
    Group("containers", containers(), SHORT),
    Group("things", things(), SHORT),
    Group("mobs", mobs(), SHORT),
    Group("hands", hands(), SHORT),
    Group("particles", particles(), SHORT),
    Group("terrain", terrain(), NORMAL),
    Group("moving", moving(), SHORT),
    Group("riders", riders(), SHORT),
    Group("full_hd", sizes("full_hd"), SHORT, size=(1920, 1080)),
    *(Group(f"scale_{n}", sizes(f"scale_{n}"), SHORT | {"guiScale": n}) for n in (1, 2, 3)),
    *(Group(f"full_hd_scale_{n}", sizes(f"full_hd_scale_{n}"), SHORT | {"guiScale": n}, size=(1920, 1080)) for n in (1, 2, 3)),
    # Flat snow seen from afar: dots at the corners of blocks would be gaps between faces.
    Group("full_hd_far", [Scene("snow_slope", world="norway", at=(-28.5, 96.0, -214.5, 240.0, 3.0), time=NOON)], {"viewDistance": 0}, size=(1920, 1080)),
    Group("far", again("far", "land_noon", "land_sunset"), {"viewDistance": 0}),
    Group("tiny", again("tiny", "land_noon", "land_sunset"), {"viewDistance": 3}),
    Group("fast", again("fast", "land_noon", "land_rain", "water_surface"), {"viewDistance": 1, "fancyGraphics": "false"}),
    Group("no_ao", again("no_ao", "land_ground"), {"viewDistance": 1, "ao": "false"}),
    Group("anaglyph", again("anaglyph", "land_ground"), {"viewDistance": 2, "anaglyph3d": "true"}),
]
