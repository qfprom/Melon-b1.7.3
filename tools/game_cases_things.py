"""More scripts for tools/test_game_parity.py: things a player uses, rides, tames, builds and dies of.

The words of a script are explained in tools/game_cases.py.
"""

# The cleared stone floor of game_cases.HALL. The player stands on it, facing +z (yaw 0); -90 is +x, 90 is -x.
HALL = ("fill -9 20 -9 9 26 9 0", "fill -9 19 -9 9 19 9 1", "tp 0 20 0", "tick 5", "settle")
CALM = "difficulty 0"


def again(n, *script):
    return [*script] * n


def use(slot, wait=5):
    return [f"select {slot}", "press r", f"tick {wait}"]


# A hill of rails that ends in 9 blocks on the flat. The player stands next to it, and has a cart in front of him to jump into: a
# player cannot start a cart by himself, so it has to roll.
HILL = ("fill -9 0 -9 9 4 9 0", "fill -8 0 1 -8 2 1 1", "fill -7 0 1 -7 1 1 1", "block -6 0 1 1 0", "block -8 3 1 66 0", "block -7 2 1 66 0", "block -6 1 1 66 0", "fill -5 0 1 8 0 1 66", "block 9 0 1 1 0")
RIDE = ("tp -5 0 -1", "summon Minecart -1 1 2", "look 27 2", "tick 1", "press r", "tick 120", "look 0 80", "press r", "tick 20")


def things(lines):
    yield lines("buckets", 41, CALM, *HALL, "give 0 326 1 0", "give 1 327 1 0", "give 2 325 1 0", "look 0 45", "tick 2", "look 90 45", *use(1, 3), *use(1, 3), "look 0 45", *use(0, 3), *use(0, 40),
                *use(0, 40), "look 90 45", *use(1, 60), "look 70 40", *use(0, 60), "look 90 45", *use(1, 30), "look 180 50", *use(2, 5), *use(0, 30), *use(1, 60),
                "health 20", "select 0", "look 0 80", "press r", "tick 60", "press r", "tick 40")
    yield lines("water-and-lava", 42, CALM, *HALL, "fill -9 20 -9 9 20 9 0", "block 4 0 0 8 0", "tick 30", "block -4 0 0 10 0", "tick 100", "block -4 0 3 10 0",
                "tick 60", "fill 1 0 -3 1 0 3 0", "tick 60", "block 4 0 0 0 0", "tick 200")
    # Beta uses the bucket again in the same click, and drinks the milk if it sees a block less than 5 away. So look up a little.
    yield lines("milk-and-wool", 43, CALM, *HALL, "give 0 325 1 0", "give 1 359 1 0", "give 2 351 9 1", "give 3 296 5 0", "give 4 335 1 0", "give 5 276 1 0", "block -1 0 2 20 0", "block 1 0 2 20 0", "summon Cow 0 0 2", "look 0 15", "tick 1",
                *use(0, 3), *use(4, 3), "select 5", "tick 1", "press l", "tick 12", "press l", "tick 12", "press l", "tick 12", "press l", "tick 30", *use(0, 5),
                "summon Sheep 1 0 1", "look -45 25", "tick 1", *use(2, 2), *use(1, 3), *use(1, 30), "press l", "tick 60")
    yield lines("saddle", 44, CALM, *HALL, "give 0 329 2 0", "summon Pig 1 0 0", "look -90 35", "tick 1", *use(0, 2), *use(1, 100), "move f 1", "tick 40", "move f 0", "turn 600 0",
                "press l", "tick 5", "look -90 80", "press r", "tick 40", "move j 1", "tick 10", "move j 0", "tick 60")
    yield lines("wolf", 45, "difficulty 2", "time 1000", *HALL, "give 0 352 30 0", "give 1 319 10 0", "give 2 268 1 0", "fill 1 0 1 2 1 1 20", "fill 1 0 -1 2 1 -1 20", "fill 3 0 0 3 1 0 20",
                "summon Wolf 2 0 0", "look -90 40", "tick 1", *again(12, *use(0, 4)), *use(3, 30), *use(3, 10), *use(1, 10), "fill 1 0 -1 3 1 1 0",
                "summon Zombie -3 0 3", "tick 5", "look 45 10", "select 2", *again(6, "press l", "tick 12"), "tick 60", "tp 14 0 0", "tick 60", "tp -14 0 0", "tick 100",
                "summon Skeleton 4 0 4", "tick 200")
    yield lines("wild-wolves", 46, "difficulty 1", *HALL, *(f"summon Wolf {x} 0 5" for x in (-2, 0, 2)), "summon Sheep 5 0 5", "summon Sheep -5 0 -5", "tick 200",
                "summon Wolf 0 0 2", "look 0 30", "tick 1", "press l", *again(8, "health 20", "tick 25"), "give 0 352 30 0", *again(6, *use(0, 10)), "tick 60")

    wall = ("fill -6 0 3 6 5 3 1", "tick 2")
    pictures = []
    for yaw, pitch in ((0, 0), (40, 0), (-40, 0), (0, -40), (55, -20), (-55, -20), (20, 10), (-20, 10)):
        pictures += [f"look {yaw} {pitch}", "press r", "tick 3"]
    yield lines("paintings", 47, CALM, *HALL, *wall, "give 0 321 64 0", *pictures, "look 0 0", "press l", "tick 110", *pictures, "fill -6 0 3 0 5 3 0", "tick 130",
                "block 3 2 2 1 0", "tick 110")
    yield lines("signs", 48, CALM, *HALL, "give 0 323 9 0", "look 30 45", "press r", "tick 3", "write 0 Hello", "write 2 a+b=3", "tick 2", "done", "tick 5", *wall, "look 0 0",
                "press r", "tick 2", "write 3 x", "tick 1", "done", "tick 2", "look -30 0", "press r", "tick 20", "done", "tick 2", "fill -6 0 3 6 5 3 0", "tick 40", "block 1 -1 2 0 0", "tick 20")
    yield lines("maps", 49, CALM, "give 0 358 1 0", "give 1 358 1 5", "tick 60", "move f 1", "tick 60", "turn 500 0", "tick 60", "select 1", "tick 60", "turn 800 0", "move f 0", "tp 200 40 100", "tick 40",
                "select 0", "tick 40", "health 0", "tick 30", "respawn", "tick 20")
    # Blocks right under the top of the world show as the bottom of the world.
    yield lines("maps-of-the-top", 93, CALM, "give 0 358 1 0", "goto 0 100 0", "tick 1", "goto 0 126 0", "fill -20 1 -20 20 1 20 5", "goto 0 128 0", "tick 40")
    yield lines("compass-and-clock", 50, CALM, "give 0 345 1 0", "give 1 347 1 0", "give 9 347 1 0", "move f 1", "tick 40", "select 1", "time 11800", "tick 200", "press r", "tick 5")

    pond = ("fill -4 -3 2 4 -2 9 1", "fill -3 -2 3 3 -1 8 9", "tick 10")
    yield lines("fishing", 51, CALM, "time 1000", *HALL, *pond, "give 0 346 1 0", "look 0 25", *again(6, "press r", "tick 130", "press r", "tick 12"), "rain 2000 0",
                *again(4, "press r", "tick 90", "press r", "tick 12"), "press r", "tick 20", "select 1", "tick 20")
    yield lines("hooked", 52, CALM, *HALL, "give 0 346 1 0", "summon Cow 0 0 4", "look 0 12", "tick 1", *again(5, "press r", "tick 12", "press r", "tick 15"), "press r", "tick 10", "tp 0 0 -8", "tick 5",
                "tp 0 0 -40", "tick 20", "press r", "tick 20")

    field = ("fill -4 -1 1 4 -1 6 2", "fill 0 -1 1 0 -1 6 9", "tick 5")
    sow = [w for yaw, pitch in ((-35, 50), (35, 50), (-25, 38), (25, 38), (-50, 45), (50, 45)) for w in (f"look {yaw} {pitch}", *use(0, 2), *use(1, 2))]
    yield lines("farm-to-bread", 53, CALM, "time 1000", *HALL, *field, "give 0 293 1 0", "give 1 295 30 0", "give 2 351 64 15", "tick 2", *sow, "tick 400",
                *[w for yaw, pitch in ((-35, 48), (35, 48), (-25, 36), (25, 36)) for w in (f"look {yaw} {pitch}", *use(2, 3), "press l", "tick 6")],
                "give 5 296 9 0", "block 0 1 2 58 0", "look 0 0", "select 4", "press r", "tick 3", "click 42 0 0", "click 1 1 0", "click 2 1 0", "click 3 1 0", "click 0 0 1", "tick 3",
                "close", "health 10", "tick 5", "look 0 -60", "select 8", "press r", "tick 5", "move f 1", "move j 1", "tick 60")
    yield lines("bonemeal", 54, CALM, "time 1000", *HALL, "fill -9 -1 -9 9 -1 9 2", "give 0 351 64 15", "give 1 6 5 0", "give 2 6 5 1", "give 3 6 5 2", "look 0 45", "press r", "tick 3",
                "look 90 40", *use(1, 3), *use(0, 3), *use(0, 3), *use(0, 20), "look -90 40", *use(2, 3), *use(0, 3), *use(0, 3), "look 180 40", *use(3, 3), *use(0, 3), *use(0, 60))
    yield lines("food", 55, CALM, *HALL, *(f"give {n} {id} 3 0" for n, id in enumerate((260, 282, 297, 319, 320, 322, 349, 350, 357))), "health 1", *[w for n in range(9) for w in use(n, 12)],
                "health 1", "block 0 0 1 92 0", "look 0 50", *again(7, "press r", "tick 6"), "tick 20")

    lake = ("fill -8 -3 -8 8 -2 8 1", "fill -8 -1 -8 8 -1 8 9", "tp 0 2 0", "fill 0 1 0 0 1 0 20", "tick 5")
    yield lines("boat", 56, CALM, *HALL, "fill -8 -2 -8 8 -2 8 1", "fill -8 -1 1 8 -1 8 9", "tick 5", "give 0 333 1 0", "look 0 40", "press r", "tick 30", "press r", "tick 5", "look 0 0", "move f 1", "tick 50",
                "turn 600 0", "tick 60", "turn 600 0", "tick 60", "move f 0", "look 0 80", "press r", "tick 40")
    # A boat breaks on a wall only with speed left along the wall, so this one comes in at an angle.
    yield lines("boat-broken", 156, CALM, *HALL, *lake, "give 0 333 1 0", "look 0 60", "press r", "tick 20", *again(3, "press l", "tick 7"), "tick 30", "tp -7 0 -7", "look -45 60", "block 0 -1 0 1 0", "tick 5", "give 1 333 1 0", "select 1", "press r", "tick 10",
                "press r", "tick 3", "fill -1 -1 14 15 1 14 1", "move f 1", *again(30, "look -45 0", "tick 5"), "move f 0", "tick 20")
    track = ("fill -6 0 6 6 0 6 66", "fill -6 0 1 6 0 1 66", "fill -6 0 1 -6 0 6 66", "fill 6 0 1 6 0 6 66", "tick 3")
    yield lines("minecart", 58, CALM, *HALL, *track, "give 0 328 1 0", "look 0 50", "press r", "tick 10", "press r", "tick 5", "look -90 0", "move f 1", "tick 200", "press l", "move f 0", "tick 100",
                "look 0 80", "press r", "tick 60")
    yield lines("minecart-powered", 59, CALM, *HALL, *track, *(f"block {x} 0 1 27 0" for x in range(-4, 5, 2)), *(f"block {x} 0 0 76 5" for x in (-4, 4)), "block 3 0 6 28 0", "block 0 0 5 23 0", "give 0 328 3 0", "give 1 342 1 0",
                "give 2 343 1 0", "give 3 263 9 0", "look 45 45", "tick 2", *use(0, 5), "look 40 20", "press r", "tick 200", "look 0 60", "press r", "tick 40", "look -30 45", *use(1, 5), "press l", "tick 40",
                "look 0 45", *use(2, 5), *use(3, 200))
    yield lines("minecart-ride", 92, CALM, *HALL, *HILL, "tick 5", *RIDE)
    yield lines("minecart-booster", 93, CALM, *HALL, *HILL, *(w for x in (-3, 1, 5) for w in (f"block {x} 0 1 27 0", f"block {x} 0 0 76 5")), "block -1 0 1 28 0", "block 3 0 1 28 0", "tick 5", *RIDE)
    # A cart with a furnace, and one with a chest in its way.
    yield lines("minecart-furnace", 94, CALM, *HALL, "fill 0 0 1 0 0 8 66", "give 0 343 1 0", "give 1 263 9 0", "give 2 342 1 0", "look 0 25", "tick 2", *use(2, 5), "press r", "tick 10", "close", "tick 2", "look 0 45", *use(0, 5), *use(1, 200))
    yield lines("minecart-hill", 60, CALM, *HALL, *(f"fill {x} 0 1 {x} {6 - x} 1 1" for x in range(1, 7)), *(f"block {x} {7 - x} 1 66 0" for x in range(6, 0, -1)), "fill -7 0 1 0 0 1 66", "tick 5",
                "give 0 328 2 0", "tp 6 1 0", "tick 5", "look 0 40", "press r", "tick 3", "press r", "tick 100", "press r", "tick 40")

    yield lines("tnt-chain", 61, CALM, *HALL, *(f"block {2 + 2 * n} 0 {n % 3 - 1} 46 0" for n in range(4)), "block -5 0 0 46 0", "fill 5 0 3 8 2 6 12", "give 0 259 1 0", "wear 2 307", "look -90 30", "press r", "tick 5",
                "tp -3 0 -3", "tick 140", "block 1 0 1 76 5", "block 1 0 2 46 0", "tick 100")
    yield lines("explosions-near", 62, "difficulty 2", "time 14000", *HALL, "wear 0 313", "wear 1 312", "wear 2 311", "wear 3 310", *again(4, "health 20", "summon Creeper 2 0 0", "tick 90"), "tick 40")
    # A ring of repeaters that turns a dispenser on and off.
    clock = ("block 3 0 5 1 0", "block 4 0 5 76 1", "block 5 0 5 55 0", "block 5 0 6 94 2", "block 5 0 7 55 0", "block 4 0 7 93 7", "block 3 0 7 55 0", "block 3 0 6 93 4")
    yield lines("redstone-clock", 63, CALM, *HALL, *clock, "tick 200", "block 6 0 5 93 1", "block 7 0 5 55 0", "block 8 0 5 23 2", "tick 100", "block 5 0 4 93 0", "block 5 0 3 25 0", "tick 100", "block 4 0 5 0 0", "tick 40")
    # Plates laid behind the heels of somebody who just steps off their place.
    steps = []
    for n in range(12):
        steps += ["to 0 0", "tick 2", "move f 1", "tick 4", "move f 0", "move b 1", f"tick {n}", "press r", "tick 1", "move b 0", "tick 25", "block 0 0 -1 0 0", "block 0 0 0 0 0", "tick 1"]
    yield lines("plate-behind", 97, CALM, *HALL, "goto 0 100 0", "fill -2 -1 -3 2 -1 3 1", "tick 5", "give 0 72 64 0", "look 180 58", *steps)
    # A window stays open for one more tick when its owner dies, and may still be clicked.
    for n, (block, slot) in enumerate(((None, 36), (58, 37), (54, 54))):
        opening = ("inventory",) if block is None else (f"block 0 0 2 {block} 0", "look 0 30", "tick 1", "press r")
        yield lines(f"death-at-window-{n}", 94 + n, CALM, *HALL, "give 0 4 9 0", "give 1 5 9 0", *opening, "tick 2", f"click {slot} 0 0", "click 1 1 0", "click 2 1 0", "hurt 30",
                    f"click {slot + 1} 1 0", "tick 1", "tick 1", "respawn", "tick 20")
    # The held button repeats and opens the window while he walks and sneaks.
    yield lines("window-from-held-button", 92, CALM, *HALL, "block 0 0 6 54 0", "give 0 280 1 0", "look 0 30", "press r", "hold r 1", "move s 1", "move f 1", *again(12, "tick 5", "close"), "hold r 0", "tick 5")
    yield lines("dispenser-fires", 64, CALM, *HALL, "block 0 1 4 23 2", "block 0 0 4 1 0", "give 0 262 30 0", "give 1 344 9 0", "give 2 332 9 0", "give 3 1 9 0", "look 0 0", "tick 2", "press r", "tick 2",
                "click 36 0 0", "click 0 0 0", "click 37 0 0", "click 4 0 0", "click 38 0 0", "click 8 0 0", "click 39 0 0", "click 2 0 0", "tick 2", "close",
                "block 1 0 4 1 0", *again(14, "block 1 1 4 76 5", "tick 9", "block 1 1 4 0 0", "health 20", "tick 9"))
    yield lines("throwing", 65, CALM, *HALL, "block -1 0 3 20 0", "block 1 0 3 20 0", "block 0 0 4 20 0", "summon Pig 0 0 3", "give 0 332 16 0", "give 1 344 16 0", "give 2 261 1 0", "give 3 262 20 0", "look 0 20", *again(6, *use(0, 4)), *again(12, *use(1, 4)), *again(5, *use(2, 6)),
                "look 180 -90", *again(4, *use(2, 6)), "tick 160", "move b 1", "tick 40")

    tools = {"wood": (270, 271, 269, 268, 290), "stone": (274, 275, 273, 272, 291), "iron": (257, 258, 256, 267, 292), "gold": (285, 286, 284, 283, 294), "diamond": (278, 279, 277, 276, 293)}
    blocks = (1, 3, 5, 12, 14, 16, 17, 18, 20, 30, 35, 49, 53, 56, 58, 61, 73, 78, 79, 80, 82, 87, 89, 96)
    for k, (kind, items) in enumerate(tools.items()):
        dig = []
        for n, id in enumerate(blocks[k % 2::2] if kind != "iron" else blocks):
            dig += [f"select {(n + k) % 5}", f"block 0 1 1 {id} 0", "tick 1", "press l", "hold l 1", f"tick {14 + 6 * (n % 5)}", "hold l 0", "tick 2"]
        # Now each tool on what it is for, until it is through.
        for n, id in enumerate((1, 5, 3, 30, 12)):
            dig += [f"select {n}", f"block 0 1 1 {id} 0", "tick 1", "press l", "hold l 1", "tick 45", "hold l 0", "tick 2"]
        yield lines(f"mining-{kind}", 66 + k, CALM, *HALL, "block 0 0 1 1 0", *(f"give {n} {id} 1 0" for n, id in enumerate(items)), "give 5 359 1 0", "look 0 10", *dig, "tick 20")
    yield lines("tools-break", 71, CALM, *HALL, "block 0 0 1 1 0", "give 0 285 1 30", "give 1 290 1 58", "give 2 268 1 57", "give 3 359 1 237", "give 4 346 1 63", "look 0 10",
                *again(4, "block 0 1 1 3 0", "tick 1", "press l", "hold l 1", "tick 16", "hold l 0", "tick 2"), "fill -2 -1 -4 2 -1 -2 2", "look 180 35", *use(1, 3), "look 155 35", *use(1, 3), "look 205 35", *use(1, 3),
                "block -1 0 -2 20 0", "block 1 0 -2 20 0", "block 0 0 -3 20 0", "summon Pig 0 0 -2", "look 180 20", "tick 1", "select 2", *again(5, "press l", "tick 11"), "block 0 0 1 0 0", "look 0 10", "select 3", *again(3, "block 0 1 2 18 0", "tick 1", "press l", "hold l 1", "tick 8", "hold l 0", "tick 2"), "tick 20")

    for name, pieces in (("leather", (301, 300, 299, 298)), ("gold", (317, 316, 315, 314))):
        yield lines(f"armour-wears-{name}", 72 + len(name), "difficulty 3", "time 14000", *HALL, *(f"wear {n} {id}" for n, id in enumerate(pieces)), "summon Zombie 3 0 0", "summon Zombie -3 0 1",
                    *again(30, "health 20", "tick 20"))
    yield lines("hurt-in-armour", 80, CALM, *HALL, *(f"wear {n} {id}" for n, id in enumerate((305, 304, 303, 302))), *again(45, "health 20", "hurt 7", "tick 11"))

    # A long fall, ended by death after every possible number of ticks, and then a new life.
    for first in range(4):
        script = []
        for fallen in range(first, 44, 4):
            script += ["give 0 4 3 0", "tp 0 30 0", f"tick {fallen}", "hurt 40", "tick 25", "respawn", "tick 3"]
        yield lines(f"death-in-fall-{first}", 81 + first, CALM, *HALL, *script)
    yield lines("falls", 85, CALM, *HALL, *[w for n in range(1, 25) for w in ("health 20", f"tp 0 {n} 0", "tick 30")])
    yield lines("soft-landings", 86, CALM, *HALL, "fill -1 -1 -1 1 -1 1 9", "tp 0 12 0", "tick 40", "tp 0 6 0", "move s 1", "tick 40", "move s 0", "fill 0 0 0 0 9 0 65", "health 20", "tp 0 12 0", "tick 60", "health 20", "move f 1", "tick 40", "move f 0", "health 20",
                "fill -1 -1 -1 1 9 1 0", "fill -1 -2 -1 1 -2 1 30", "tp 0 9 0", "tick 40", "health 20", "tick 30")
    yield lines("ladder-fall", 95, CALM, *HALL, "fill 0 0 1 0 9 1 1", *(f"block 0 {y} 0 65 2" for y in range(10)), "look 0 0", "tp 0 14 0", "tick 60", "health 20", "move f 1", "tick 40", "move f 0", "tick 20", "move s 1", "tick 20")
    yield lines("hazards", 87, CALM, *HALL, "block 0 0 0 51 0", "tick 40", "health 20", "block 1 0 0 81 0", "block 1 -1 0 12 0", "move r 1", "move l 1", "tick 30", "move r 0", "tick 20", "move l 0", "health 20",
                "tp 0 0 0", "fill 0 0 0 0 2 0 12", "tick 80", "health 20", "fill -1 0 -1 1 3 1 9", "fill -1 2 -1 1 2 1 20", "tick 340", "health 20", "fill -1 0 -1 1 3 1 0", "tick 15", "fill -1 0 -1 1 3 1 0", "fill -1 0 -1 1 1 1 1", "fill 0 0 0 0 1 0 0", "health 6", "block 0 0 0 11 0", "tick 60", "tick 40", "respawn", "tick 20")
    yield lines("void", 88, CALM, "tp 0 -100 0", "tick 120", "respawn", "tick 30")
    yield lines("doors-and-switches", 89, CALM, *HALL, "give 0 324 1 0", "give 1 330 1 0", "give 2 96 3 0", "give 3 69 3 0", "give 4 77 3 0", "give 5 70 3 0", "look 0 45", *use(0, 5), *use(8, 5), *use(8, 5), "press l", "tick 5",
                "look 90 45", *use(1, 5), *use(8, 5), "block -2 0 1 69 5", "look 63.4 30.5", "press r", "tick 5", "press r", "tick 5", "fill -5 0 3 5 3 3 1", "look 20 0", *use(4, 30), "press r", "tick 30", "look -20 0", *use(3, 5),
                "press r", "tick 5", "look 0 -10", *use(2, 5), "press r", "tick 5", "look 180 45", *use(5, 3), "move f 1", "tick 12", "move f 0", "tick 40")
    yield lines("jukebox-and-notes", 90, CALM, *HALL, "block 0 1 2 84 0", "give 0 2256 1 0", "give 1 2257 1 0", "look 0 0", "tick 1", *use(0, 20), *use(1, 10), *use(1, 10), "block 0 1 2 0 0", "tick 10", "block 0 0 2 25 0", "look 0 30", *again(3, *use(5, 3)),
                "press l", "tick 5", "block 1 0 2 76 5", "tick 5")
    yield lines("chests", 91, CALM, *HALL, "give 0 54 5 0", "give 1 17 40 1", "look 0 45", *use(0, 5), "look -25 45", *use(0, 5), "look 0 40", *use(3, 3), "click 55 0 0", "click 0 1 0", "click 30 0 0", "click 1 0 1", "tick 3", "close", "tick 3", "look 0 40", "press l", "hold l 1",
                "tick 80", "hold l 0", "tick 40")
    # The last bite removes the cake under the click, and the tool in the hand has nothing to break.
    slice = ("health 10", "block 0 1 2 92 5", "tick 1", "press l", "tick 6")
    yield lines("last-slice", 94, CALM, *HALL, "block 0 0 2 1 0", "look -9 10", *(f"give {n} {id} 1 0" for n, id in enumerate((270, 268, 290, 359, 261))),
                *(w for n in range(5) for w in (f"select {n}", *slice)), "block 0 1 2 92 0", "health 10", "press l", "hold l 1", "tick 60", "hold l 0", "tick 10")
    # A fish bites, the pond runs dry, and the hook lies on the ground until it is gone. Then the player winds the line in.
    yield lines("fish-on-land", 95, CALM, "time 1000", *HALL, *pond, "rain 20000 0", "give 0 346 1 0", "look 0 25", "press r", "tick 500", "fill -3 -2 3 3 -1 8 0", "tick 1230", "press r", "tick 40")
    # Stacks that were just picked up squash in the hotbar for five ticks, wherever the player puts them meanwhile.
    juggle = [w for n in range(9) for w in ("click 36 0 0", f"click {37 + n % 2} 0 0", "tick 1", f"click {37 + n % 2} {n % 2} 0", "tick 1", "click 36 0 0", "click 38 0 1", "click 9 0 1", "tick 1")]
    yield lines("squashed-stacks", 98, CALM, *HALL, "give 0 4 20 0", "give 1 270 1 5", "look 0 -90", *again(12, "drop", "tick 1"), "select 1", "drop", "inventory", "tick 27", *juggle, "close", "tick 9")
    # Leaves push out redstone torches. The doors beside them close, which draws from the world between two draws for the tree.
    doors = ["fill -3 1 3 -2 1 5 1", "fill 2 1 3 3 1 5 1"]
    doors += [w for side in (1, -1) for z in (3, 5) for w in (f"block {3 * side} 2 {z} 71 0", f"block {3 * side} 3 {z} 71 8", f"block {2 * side} 2 {z} 76 5")]
    grove = [w for kind in (0, 2, 0, 1, 0, 0, 2, 0) for w in ("fill -5 0 1 5 14 9 0", "tick 1", *doors, "block 0 -1 4 3 0", f"block 0 0 4 6 {kind}", "tick 5", "press r", "tick 5", "press r", "tick 12")]
    yield lines("tree-over-torches", 96, CALM, *HALL, "give 0 351 64 15", "look 0 18", *grove)
    # Arrows stick to the side of a piston where the head will be. It goes out, and they fall through the gap it leaves.
    yield lines("arrow-at-piston", 97, CALM, *HALL, "give 0 261 1 0", "give 1 262 64 0", "block 0 0 3 33 4", "tick 5",
                *(w for n in range(12) for w in (f"tp {-0.3 + n % 4 * 0.06:.2f} 0 0", f"look 0 {15 + n % 5}", "press r", "tick 12", "block 1 0 3 76 5", "tick 15", "block 1 0 3 0 0", "tick 10")))
    # Blocks whose tile entity is missing get one when they are used.
    row = ((61, -4), (23, -2), (54, 0), (84, 2), (25, 4), (54, 6), (54, 7), (52, -6))
    yield lines("bare-blocks", 99, CALM, *HALL, "give 0 4 30 0", "give 1 2256 1 0", *(f"block {x} 0 2 {id} 0" for id, x in row), "tick 2", *(f"bare {x} 0 2" for _, x in row), "tick 5",
                *(w for x in (-4, -2, 0, 4, 6) for w in (f"tp {x} 0 0", "look 0 40", "tick 1", "press r", "tick 2", "try-click 0 0 0", "tick 1", "close", "tick 3", f"tp {-x} 0 0")),
                "tp 2 0 0", "select 1", "tick 1", "press r", "tick 5", "press r", "tick 20", "tp -2 0 0", *(f"bare {x} 0 2" for _, x in row), "tick 100",
                *(w for _, x in row for w in (f"block {x} 0 3 76 5", "tick 6", f"block {x} 0 3 0 0", "tick 6")), "tick 20")
