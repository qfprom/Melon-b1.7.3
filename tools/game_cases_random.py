"""Random scripts for tools/test_game_parity.py: a player who does anything at all, with anything at all.

The words of a script are explained in tools/game_cases.py.
"""
import random

ITEMS = [n for n in range(1, 97) if n not in (8, 9, 10, 11, 26, 34, 36, 51, 55, 59, 60, 62, 63, 64, 68, 71, 74, 75, 83, 90, 92, 93, 94, 95)] + [*(n for n in range(256, 360) if n != 355), 2256, 2257]
# What stands around on the floor, as (block, metadata).
BLOCKS = [(1, 0), (3, 0), (4, 0), (12, 0), (13, 0), (17, 1), (18, 0), (20, 0), (23, 2), (25, 0), (27, 0), (28, 0), (29, 1), (30, 0), (33, 1), (35, 5), (44, 0), (46, 0), (47, 0), (50, 5), (53, 1),
          (54, 0), (58, 0), (61, 2), (66, 0), (69, 5), (70, 0), (72, 0), (76, 5), (78, 0), (79, 0), (80, 0), (81, 0), (84, 0), (85, 0), (86, 0), (87, 0), (88, 0), (89, 0), (96, 0), (9, 0), (11, 0), (2, 0),
          (55, 0), (55, 0), (93, 0), (93, 5), (64, 0), (52, 0), (92, 0), (51, 0), (39, 0), (31, 1), (6, 0), (22, 0), (49, 0), (8, 0), (10, 0)]
MOBS = ("Zombie", "Skeleton", "Creeper", "Spider", "Pig", "Sheep", "Cow", "Chicken", "Wolf", "Slime", "PigZombie", "Squid")
# Games about one subject: what the player has, what stands around, who comes.
THEMES = {
    "riding": ([328, 328, 342, 343, 333, 333, 329, 66, 27, 28, 263, 326, 325, 268, 1], [(9, 0), (9, 0), (66, 0), (27, 0), (28, 0), (76, 5), (3, 0), (44, 0), (53, 1), (88, 0), (79, 0), (65, 2), (30, 0)],
               ("Pig", "Pig", "Zombie", "Squid", "Chicken")),
    "wiring": ([331, 331, 356, 76, 69, 77, 70, 72, 29, 33, 23, 25, 46, 330, 324, 96, 4, 55, 262, 344, 259, 341, 12, 50],
               [(55, 0), (55, 0), (55, 0), (76, 5), (93, 0), (93, 1), (93, 6), (94, 2), (69, 5), (69, 6), (70, 0), (72, 0), (29, 1), (29, 5), (33, 1), (33, 4), (23, 2), (25, 0), (46, 0), (12, 0), (1, 0), (64, 0), (96, 0), (28, 0)],
               ("Chicken", "Pig", "Creeper")),
    "fighting": ([267, 268, 272, 276, 283, 261, 261, 262, 262, 332, 344, 320, 297, 322, 298, 303, 307, 311, 314, 259, 327, 46, 30, 352], [(1, 0), (30, 0), (85, 0), (44, 0), (52, 0), (81, 0), (88, 0), (9, 0), (11, 0), (46, 0), (53, 0), (65, 2)],
                 ("Zombie", "Skeleton", "Creeper", "Spider", "Wolf", "Slime", "PigZombie", "Ghast", "Giant")),
    "farming": ([290, 291, 295, 295, 351, 351, 296, 326, 325, 335, 6, 338, 81, 39, 40, 359, 344, 354, 3, 2, 86, 91, 37, 352, 353, 280, 297], [(2, 0), (3, 0), (60, 7), (60, 0), (59, 7), (59, 3), (9, 0), (83, 0), (12, 0), (81, 0), (6, 0), (6, 1), (31, 1), (92, 0), (86, 0), (78, 0), (18, 0)],
                ("Pig", "Sheep", "Cow", "Chicken", "Wolf")),
    "storing": ([54, 54, 61, 58, 23, 342, 263, 15, 14, 12, 4, 17, 319, 280, 265, 266, 264, 331, 5, 325, 327, 346], [(54, 0), (54, 0), (61, 2), (62, 2), (58, 0), (23, 2), (1, 0), (12, 0), (66, 0)], ("Creeper", "Pig")),
}


def things(r, slots, items=ITEMS):
    """Something random in each of these slots."""
    out = []
    for slot in slots:
        id = r.choice(items)
        out.append(f"give {slot} {id} {r.choice((1, 2, 5, 64)) if id < 256 or id in (262, 263, 264, 265, 280, 287, 288, 295, 331, 332, 341, 344, 348, 351, 352) else 1} {r.randrange(16) if id in (35, 351) else 0}")
    return out


def script(r, hall, length, theme=None):
    """On the cleared floor or, one time in three, wherever the player starts."""
    items, blocks, mobs = THEMES[theme] if theme else (ITEMS, BLOCKS, MOBS)
    # Large chests have 90 slots.
    slots = 90 if theme else 39
    out = [f"difficulty {r.randrange(4)}", *(hall if theme or r.random() < .67 else ()), f"time {r.choice((1000, 6000, 12500, 14000, 18000))}"]
    out += [f"block {r.randint(-5, 5)} {r.choice((0, 0, 0, 1))} {r.choice((-4, -3, -2, 2, 3, 4))} {id} {meta}" for id, meta in r.sample(blocks * 2 if theme else blocks, 18)]
    if r.random() < .5:
        x, z = r.randint(-3, 0), r.choice((-2, -1, 1, 2))
        end = x + r.randint(2, 6)
        # Beta crashes when a rail takes the place of some blocks, which no player can make happen.
        out += [f"fill {x} -1 {z} {end} -1 {z} 1", f"fill {x} 0 {z} {end} 0 {z} 0", f"fill {x} 0 {z} {end} 0 {z} 66"]
    out += things(r, range(20), items)
    held = {}
    for n in range(length):
        if n % 20 == 19: out += things(r, r.sample(range(9), 5), items)
        # Chance alone hardly ever finds the seat or the lid.
        if theme == "riding" and n % 10 == 5:
            out += [f"summon {r.choice(('Minecart', 'Boat'))} 0 0 1", "look 0 40", "tick 1", "press r", f"tick {r.randint(5, 40)}", *(("press r", "tick 3") if r.random() < .5 else ())]
        if theme == "storing" and n % 6 == 3:
            out += [f"block 0 1 2 0 0", f"block 0 0 2 {r.choice((54, 61, 23, 58))} 2", "look 0 30", "tick 1", "press r", "tick 2",
                    *(w for _ in range(r.randint(2, 6)) for w in (f"try-click {r.randrange(60)} {r.randrange(2)} 0", f"try-click {r.randrange(9)} {r.randrange(2)} 0")), "tick 1", "close"]
        if theme == "farming" and n % 6 == 3:
            out += [f"block 0 -1 2 {r.choice((2, 3, 60, 60, 60))} 7", "block 0 0 2 0 0", "look 0 45", *(w for _ in range(4) for w in (f"select {r.randrange(9)}", "tick 1", "press r", "tick 2"))]
        k = r.random()
        if theme == "fighting" and r.random() < .15: k = .77
        if theme == "storing" and r.random() < .3: k = .86
        if k < .25: out += [f"look {r.randrange(-180, 180)} {r.choice((-60, -20, 0, 10, 20, 30, 40, 45, 50, 60, 80, 90))}", f"tick {r.randint(0, 2)}"]
        elif k < .45: out += [f"select {r.randrange(9)}", *["press r", f"tick {r.randint(1, 6)}"] * r.randint(1, 3)]
        elif k < .55: out += ["press l", f"tick {r.randint(1, 12)}"]
        elif k < .63: out += ["press l", "hold l 1", f"tick {r.randint(4, 40)}", "hold l 0"]
        elif k < .75:
            key = r.choice("ffffblrjjs")
            held[key] = 1 - held.get(key, 0)
            out += [f"move {key} {held[key]}", f"tick {r.randint(1, 12)}"]
        elif k < .79: out += [f"summon {r.choice(mobs)} {r.randint(-5, 5)} 0 {r.randint(-5, 5)}", f"tick {r.randint(1, 10)}"]
        elif k < .84: out += ["inventory", "tick 2", *[f"try-click {r.randrange(slots)} {r.randrange(2)} {int(r.random() < .3)}" for _ in range(r.randint(1, 8))], "tick 1", "close"]
        elif k < .88: out += [f"try-click {r.choice((-999, r.randrange(slots)))} {r.randrange(2)} {int(r.random() < .3)}", "tick 1"]
        elif k < .90: out += ["drop", "tick 2"]
        elif k < .92: out += [f"wheel {r.choice((-1, 1))}", "tick 1"]
        elif k < .94:
            id, meta = r.choice(blocks)
            out += [f"block {r.randint(-4, 4)} {r.choice((0, 1, 2))} {r.randint(-4, 4)} {id} {meta}", "tick 3"]
        elif k < .95: out += [f"hurt {r.randint(1, 6)}", "tick 2"]
        elif k < .97: out += ["hold r 1", f"tick {r.randint(4, 20)}", "hold r 0"]
        elif k < .98: out += [f"rain {r.randint(50, 400)} {r.randrange(2)}", "tick 5"]
        else: out += [f"tick {r.randint(20, 60)}"]
        if r.random() < .25: out += ["close"]
        # The dead come back first: health alone does not close the death screen.
        out += ["try-respawn"]
        if r.random() < .15: out += ["health 20"]
    return out + ["tick 40"]


def random_games(lines, hall, count=8, length=60):
    for n in range(count):
        yield lines(f"random-{n}", 200 + n, *script(random.Random(n), hall, length))
    for n, theme in enumerate(THEMES):
        yield lines(f"random-{theme}", 300 + n, *script(random.Random(theme), hall, length, theme))
