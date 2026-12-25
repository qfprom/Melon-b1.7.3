"""Longer scripts for tools/test_game_parity.py (`cases`) and tools/test_session_parity.py (`sessions`): through portals,
through nights and storms, across the land, and quits at awkward moments. The commands are explained in game_cases.py.
"""
from game_cases import HALL, lines
from session_cases import PORTAL, QUIT, STEP, THROUGH
from session_cases import lines as saved

# Up the step and through the portal, with the keys still down on arrival.
INTO = (*STEP, *THROUGH[:-1])
# A new portal next to the one of the arrival, which may break by that, and through it.
BACK = ("move f 0", "tick 25", "fill -5 0 2 5 5 9 0", "fill -5 -1 2 5 -1 9 1", "tp 0 0 3", *PORTAL, "tick 3", *INTO)


def cases():
    yield lines("sleep", 211, "difficulty 0", *HALL, "block 0 0 2 26 0", "block 0 0 3 26 8", "time 13500", "look 0 40", "tick 5", "press r",
                "tick 130", "press r", "tick 40")
    # A wide dark floor, so something finds its way to the bed.
    yield lines("sleep-disturbed", 212, "difficulty 2", *HALL, "fill -24 0 -24 24 5 24 0", "fill -24 -1 -24 24 -1 24 1", "block 0 0 2 26 0", "block 0 0 3 26 8", "time 13500", "look 0 40", "tick 5", "press r",
                "tick 130", "look 0 40", "press r", "tick 130")

    yield lines("thunderstorm", 221, "difficulty 2", "rain 3000 1", "time 1000", "tick 1500")
    yield lines("thunderstorm-woods", 222, "difficulty 3", "rain 3000 1", "time 13000", *HALL, "fill -8 0 -8 8 0 8 17", "fill -8 1 -8 8 1 8 18", "tp 0 3 0",
                "tick 1500")

    trek = ["move f 1", "move j 1"]
    for turn in (0, 300, -200, 500, -700, 100, 0, 400):
        trek += [f"turn {turn} 0", "tick 180"]
    yield lines("trek", 231, "difficulty 1", *trek)
    # 3,200 blocks through the air, faster than the land behind can settle.
    flight = ["difficulty 1", "tp 0 30 0"]
    for n in range(40):
        flight += [f"tp 80 3 {n % 3 * 7}", "health 20", "tick 5"]
    yield lines("flight", 232, *flight, "tick 20")


def sessions():
    # Beta only finds the land it left again in a save.
    yield saved("nether-both-ways", 201, "difficulty 0", *HALL, *PORTAL, *INTO, *BACK, "move f 0", "tick 60", *QUIT, "tick 30", *PORTAL, *INTO, "move f 0", "quit")
    yield saved("nether-hunted", 202, "difficulty 2", "time 14000", *HALL, "wear 2 311", "summon Zombie 6 0 6", "summon Skeleton -7 0 6",
                "summon Pig 5 0 -6", *PORTAL, *INTO, "move f 0", "health 20", "summon PigZombie 2 0 2", "summon Ghast 9 6 9", "tick 90", "health 20", *BACK,
                "move f 0", "health 20", "tick 100", "quit")
    # Back in the storm, mobs see a clear sky for one tick, see storm-reload.
    yield saved("storm-nether", 206, "difficulty 2", "time 3000", *HALL, "tick 30", "rain 9000 1", "tick 120", *PORTAL, *INTO, *BACK, "move f 0", "tick 30", "quit")
    # Mobs of both dimensions: killed in the Nether, back to a night full of monsters, and there again.
    yield saved("nether-killed", 208, "difficulty 2", "time 14000", "tick 20", "nether", *HALL, "tick 60", "hurt 1000", "tick 25", "respawn", "health 200", "tick 60",
                *QUIT, "health 200", "tick 40", "nether", *HALL, "tick 40", "quit")
    # The place across is often rock, lava or the edge of the roof.
    for n, (x, z) in enumerate(((-267, 12), (900, -700), (-1500, 1500))):
        yield saved(f"nether-far-{n}", 203 + n, "difficulty 1", f"tp {x} 0 {z}", "health 20", *HALL, "health 20", *PORTAL, *INTO, *BACK, "move f 0", "tick 40", "quit")

    # The block next to a sticky piston is powered and let go; the quits fall into each stage of the movement.
    push = []
    for wait in range(1, 5):
        push += ["block 3 0 2 76 5", f"tick {wait}", *QUIT, "tick 12", "block 3 0 2 0 0", f"tick {wait}", *QUIT, "tick 12"]
    yield saved("piston", 241, "difficulty 0", *HALL, "block 4 0 2 29 5", "block 5 0 2 1 0", "block 6 0 2 3 0", "tick 45", *push, "quit")
    smelt = []
    for wait in (1, 7, 199, 3, 50):
        smelt += [f"tick {wait}", *QUIT]
    yield saved("smelting", 242, "difficulty 0", *HALL, "block 0 0 2 61 0", "look 0 30", "give 0 15 4 0", "give 1 5 3 0", "tick 5", "press r", "tick 3",
                "click 30 0 0", "click 0 0 0", "click 31 0 0", "click 1 0 0", "tick 3", "close", *smelt, "tick 100", "quit")
    yield saved("falling", 243, "difficulty 0", "tp 0 50 0", "tick 9", *QUIT, "tick 7", *QUIT, "tick 60", *QUIT, "tick 10", "quit")
    yield saved("falling-things", 244, "difficulty 0", *HALL, "give 0 4 9 0", "block 2 9 2 12 0", "block -2 9 2 13 0", "summon Chicken 3 6 -3",
                "summon Pig -3 6 -3", "drop", "tick 6", *QUIT, "tick 5", *QUIT, "tick 60", "quit")
    yield saved("pig-ride", 245, "difficulty 0", *HALL, "summon Pig 0 0 2", "give 0 329 1 0", "look 0 30", "tick 3", "press r", "tick 3",
                "press r", "tick 20", *QUIT, "tick 30", *QUIT, "tick 60", "quit")
    yield saved("cart-ride", 246, "difficulty 0", *HALL, "fill 0 0 2 0 0 8 66", "give 0 328 1 0", "look 0 50", "tick 3", "press r", "tick 5",
                "select 1", "press r", "tick 5", "move f 1", "tick 20", *QUIT, "tick 30", *QUIT, "tick 60", "quit")
    yield saved("asleep", 247, "difficulty 0", *HALL, "block 0 0 2 26 0", "block 0 0 3 26 8", "time 13500", "look 0 40", "tick 5", "press r",
                "tick 40", *QUIT, "tick 40", "press r", "tick 130", *QUIT, "tick 20", "quit")
