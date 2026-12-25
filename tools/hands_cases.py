"""Scripts for tools/test_hands_parity.py, in the language of tools/game_cases.py: windows and items in hand."""
import random
from game_cases import lines

# "hands" after the seed: the world's random numbers start anew each tick as well, and only the player and what is
# near him is compared. Nothing else of the world is on trial here.
SEED = "7 hands"
# A lit stone hall high above the ground, but below the height limit, and time to land on its floor. Under the floor is bedrock.
HALL = ("fill -9 44 -9 9 44 9 7", "fill -9 45 -9 9 45 9 1", "tp 0 46 0", "tick 12", "settle")


def windows():
    """A container breaks while its window is open, and the player clicks on before the game notices."""
    filled = ("give 0 4 40 0", "give 1 264 9 0", "give 2 351 7 4", "give 3 267 1 5", "tick 5", "press r", "tick 3")
    for side, name in enumerate(("first", "second")):
        # Rows 1 to 3 are the half at x = 0, rows 4 to 6 the one at x = 1. The hotbar starts at 81.
        yield lines(f"chest-{name}-half-gone", SEED, "difficulty 0", *HALL, "block 0 0 2 54 0", "block 1 0 2 54 0", "look 0 30", *filled,
                    "click 81 0 1", "click 82 0 0", "click 30 0 0", "click 83 0 0", "click 53 1 0", "click 2 0 0", "tick 2",
                    f"block {side} 0 2 0 0", "click 0 1 0", "click 30 1 0", "click 5 0 0", "click 40 0 0", "click 2 0 0", "click 84 0 1", "click 53 0 1", "tick 40")
    for name, block, slots in (("chest", 54, 27), ("furnace", 61, 3), ("dispenser", 23, 9)):
        hotbar = slots + 27
        yield lines(f"{name}-gone", SEED, "difficulty 0", *HALL, f"block 0 0 2 {block} 0", "look 0 30", *filled,
                    f"click {hotbar} 0 0", "click 0 0 0", f"click {hotbar + 1} 0 0", "click 1 1 0", "tick 2", "block 0 0 2 0 0",
                    "click 1 0 0", "click 0 0 0", "click 0 0 0", f"click {hotbar + 2} 0 1", f"click {hotbar + 3} 0 0", "click 2 0 0", "tick 40")
    # Lava eats a chest minecart. Which tick it dies in is the game's business, so a click goes into each.
    yield lines("chest-cart-gone", SEED, "difficulty 0", *HALL, "block 0 0 2 66 0", "look 0 40", "give 5 342 1 0", "select 5", "tick 2", "press r", "tick 6",
                "look 0 30", *filled, "click 54 0 1", "click 55 0 0", "click 8 1 0", "tick 2", "block 0 0 2 11 0",
                *("click 0 1 0", "click 8 0 0", "tick 1") * 12, "tick 30")
    for seed in range(8):
        r = random.Random(seed)
        block, slots, breaks = r.choice(((54, 90, "block 0 0 2 0 0"), (54, 90, "block 1 0 2 0 0"), (54, 63, "block 0 0 2 0 0"), (61, 39, "block 0 0 2 0 0"), (23, 45, "block 0 0 2 0 0")))
        click = lambda: f"click {r.choice((-999, r.randrange(slots), r.randrange(slots), r.randrange(min(slots - 36, 12)), slots - 9 + r.randrange(9)))} {r.randrange(2)} {r.choice((0, 0, 1))}"
        script = []
        for _ in range(3):
            script += [f"give {n} {r.choice((4, 4, 263, 264, 351, 267, 357, 86))} {r.choice((1, 3))} 0" for n in range(6)]
            script += ["block 0 0 2 0 0", "block 1 0 2 0 0", f"block 0 0 2 {block} 0", f"block 1 0 2 {block if slots == 90 else 0} 0", "tick 2", "press r", "tick 2"]
            script += [click() for _ in range(25)] + ["tick 1", breaks] + [click() for _ in range(10)] + ["tick 12"]
        yield lines(f"broken-window-{seed}", SEED, "difficulty 0", *HALL, "look 0 30", *script)


def hands():
    """What the item in hand does to the world, to itself and to the statistics, and when the hand dips."""
    yield lines("hand-dips", SEED, "difficulty 0", *HALL, "look 0 60", "give 0 1 3 0", "give 1 259 1 0", "give 2 260 2 0", "give 3 332 5 0", "give 4 326 1 0",
                "give 5 346 1 0", "give 6 345 1 0", "give 7 324 1 0", "health 9", "tick 3",
                *(w for slot in range(9) for w in (f"select {slot}", "tick 2", "press r", "tick 6", "press r", "tick 6")),
                "block 0 0 2 58 0", "look 0 20", "select 0", "give 0 1 3 0", "tick 2", "press r", "tick 3", "close", "tick 5")
    # Shears wear on leaves and webs without counting as used; other tools count.
    for n, (item, damage) in enumerate(((359, 0), (359, 238), (267, 250), (278, 1561), (258, 0), (329, 0), (0, 0))):
        dig = [w for block in (18, 30, 5) for w in (f"block 0 1 1 {block} 0", "tick 7", "press l", "hold l 1", "tick 70", "hold l 0", "tick 2")]
        yield lines(f"dig-with-{item}-{damage}", SEED, "difficulty 0", *HALL, "look 0 0", *([f"give 0 {item} 1 {damage}"] if item else []), "tick 2", *dig, "tick 20")
    for n, (item, damage) in enumerate(((359, 0), (359, 238), (329, 0), (351, 1), (351, 15), (267, 250), (277, 1561), (290, 5), (325, 0), (264, 0))):
        meet = [w for mob in ("Sheep", "Pig", "Cow") for button in "rl" for w in (f"summon {mob} 0 0 1", "tick 1", f"press {button}", "tick 12", f"press {button}", "tick 12", "tp 0 0 -1", "tick 1")]
        yield lines(f"meet-with-{item}-{damage}", SEED, "difficulty 0", *HALL, "tp 0 0 5", "look 0 30", f"give 0 {item} {1 if item in (359, 267, 277, 290, 325, 329) else 4} {damage}", "tick 2", *meet, "tick 20")
    # A block that a piston moves through a painting takes it off the wall.
    yield lines("piston-painting", SEED, "difficulty 0", *HALL, "fill -3 0 2 3 4 2 1", "look 0 0", "give 0 321 1 0", "tick 2", "press r", "tick 5",
                "block 3 0 1 1 0", "block 2 1 1 33 4", "block 1 1 1 1 0", "tick 2", "block 3 1 1 76 5", "tick 30")
    # Blocks do not go where a boat or a minecart stands.
    for item, floor in ((333, 1), (328, 66)):
        yield lines(f"build-into-{item}", SEED, "difficulty 0", *HALL, f"block 0 0 1 {0 if floor == 1 else floor} 0", f"give 0 {item} 1 0", "give 1 12 4 0", "give 2 354 1 0",
                    "look 0 50", "tick 2", "press r", "tick 20", *(w for yaw in (0, 30, -30, 60) for w in (f"look {yaw} 75", "select 1", "tick 2", "press r", "tick 6",
                    "select 2", "tick 2", "press r", "tick 6")))
    # A furnace that lights and goes out while its window is open keeps the window and what is in it.
    yield lines("furnace-lights", SEED, "difficulty 0", *HALL, "block 0 0 2 61 0", "look 0 30", "give 0 15 3 0", "give 1 5 2 0", "tick 2", "press r", "tick 2",
                "click 30 0 0", "click 0 0 0", "click 31 0 0", "click 1 0 0", "tick 150", "click 1 1 0", "tick 100", "click 2 0 0", "tick 200", "click 0 0 1",
                "tick 250", "click 2 0 1", "tick 5")


# Things to hold, and blocks and mobs to use them on. Signs are left out: their screen takes the mouse away.
# So is TNT: a dead player is not on trial, and the scripts cannot give him anything.
HELD = (0, 1, 3, 6, 12, 18, 23, 26, 27, 30, 44, 50, 54, 58, 61, 66, 69, 78, 81, 85, 86, 92, 256, 257, 258, 259, 260, 261, 262, 263, 267, 270, 280, 282, 290, 293, 295,
        297, 298, 306, 319, 321, 324, 325, 326, 327, 328, 329, 330, 331, 332, 333, 335, 338, 342, 343, 344, 345, 346, 350, 351, 354, 355, 356, 357, 359, 2256)
TARGETS = (0, 1, 2, 3, 6, 8, 12, 18, 23, 26, 30, 31, 35, 44, 50, 54, 58, 60, 61, 64, 66, 69, 77, 78, 80, 81, 84, 85, 89, 92, 93)
SINGLE = {26, 256, 257, 258, 259, 261, 267, 270, 290, 293, 298, 306, 324, 325, 326, 327, 328, 329, 330, 333, 335, 342, 343, 346, 355, 359, 2256}


def fuzz(seed):
    r = random.Random(seed)
    script = ["difficulty 0", *HALL, f"time {r.choice((1000, 6000, 14000))}"]
    for _ in range(40):
        item = r.choice(HELD)
        slot = r.randrange(9)
        script.append(f"tp {-r.randrange(2)} 0 0" if r.random() < 0.1 else "tick 1")
        script += ["fill -3 -2 -3 3 -2 4 7", f"fill -2 -1 -2 2 -1 3 {r.choice((1, 1, 2, 3, 60))}", "fill -2 0 -2 2 3 3 0"] if r.random() < 0.6 else []
        target = r.choice(TARGETS)
        if r.random() < 0.7:
            script.append(f"block 0 {r.choice((0, 0, 1))} {r.choice((1, 2, 2))} {target} 0")
        if r.random() < 0.25:
            script.append(f"summon {r.choice(('Sheep', 'Pig', 'Cow', 'Wolf', 'Chicken'))} 0 0 1")
        if item:
            count = 1 if item in SINGLE else r.choice((1, 2, 12))
            script.append(f"give {slot} {item} {count} {r.choice((0, 0, 15, 3, 30)) if item == 351 else 0}")
        if r.random() < 0.3:
            script.append("give 9 262 5 0")
        script.append(f"health {r.randint(9, 20)}")
        script += [f"select {slot}", f"look {r.choice((0, 0, 0, 90, 180, -90, r.randint(-20, 20)))} {r.choice((0, 20, 30, 45, 60, 80, 90))}", "tick 1"]
        for _ in range(r.randint(1, 3)):
            script += [f"press {r.choice('rrrl')}", f"tick {r.randint(1, 8)}"]
        if r.random() < 0.3:
            script += ["press l", "hold l 1", f"tick {r.randint(5, 40)}", "hold l 0", "tick 1"]
        script += ["close", "tick 1"]
    return lines(f"hands-{seed}", SEED, *script)


def cases():
    yield from windows()
    yield from hands()
    for seed in range(24):
        yield fuzz(seed)
