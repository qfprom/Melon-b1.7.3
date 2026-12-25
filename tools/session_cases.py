"""Scripts for tools/test_session_parity.py: play, quit and reopen a saved world at awkward moments.

The commands are those of tools/game_cases.py, and:

    saved <name> <seed>   instead of case: makes the world in a real saves folder
    quit                  save and quit to the title; both world folders are then compared
    open                  open the world again from the title
    spoil <file>          put something that is no save data into a file of the world, between quit and open
"""
from game_cases import FULL, HALL, PACE, PORTAL, SPLIT, STEP, THROUGH, WHOLE, shut_workbench


def lines(name, seed, *script):
    return "\n".join([f"saved {name} {seed}", *script]) + "\n"


QUIT = ("quit", "open")


def cases():
    yield lines("new-world", 1, "quit", "open", "tick 50", "quit", "open", "tick 100", "quit")
    yield lines("things-gone", 2, "difficulty 0", *HALL, "give 0 4 10 0", "look 0 40", "tick 40", "drop", "tick 60", "summon Pig 6 0 6", "tick 45",
                "move f 1", "tick 40", "move f 0", "tick 45", *QUIT, "tick 60", *QUIT, "tick 20", "quit")
    # The clock goes back between two saves.
    yield lines("clock-back", 2, "difficulty 0", "time 5000", "tick 45", *QUIT, "time 3000", "tick 10", *QUIT, "tick 5", "quit")
    yield lines("smelt", 3, "difficulty 0", *HALL, "block 0 0 2 61 0", "look 0 30", "give 0 15 3 0", "give 1 263 2 0", "tick 5",
                "press r", "tick 3", "click 30 0 0", "click 0 0 0", "click 31 0 0", "click 1 0 0", "tick 3", "close", "tick 90",
                *QUIT, "tick 70", *QUIT, "tick 130", *QUIT, "tick 41", "quit")
    # The furnace stands in the next chunk, where nothing lives and nothing else changes, and burns on through
    # the saves. Only its own changes can make the game write that chunk.
    yield lines("smelt-far", 3, "difficulty 0", *HALL, "tp 0 0 4", "tick 2", "block 0 0 2 61 0", "look 0 30", "give 0 15 5 0", "give 1 263 2 0",
                "tick 5", "press r", "tick 3", "click 30 0 0", "click 0 0 0", "click 31 0 0", "click 1 0 0", "tick 3", "close",
                "tick 45", *QUIT, "tick 43", *QUIT, "tick 250", *QUIT, "tick 90", *QUIT, "tick 5", "quit")
    yield lines("containers-far", 3, "difficulty 0", *HALL, "tp 0 0 4", "tick 2", "block 0 0 2 25 0", "block 2 0 2 23 5", "block -2 0 2 54 0",
                "tick 45", *QUIT, "look 0 30", "give 0 4 20 0", "tick 5", "press r", "tick 45", *QUIT,
                "look 38 30", "tick 3", "press r", "tick 3", "click 54 0 0", "click 3 0 0", "tick 2", "close", "tick 45", *QUIT,
                "look -38 30", "give 0 4 5 0", "tick 3", "press r", "tick 3", "click 36 0 0", "click 4 0 0", "tick 2", "close", "tick 45", *QUIT,
                # A click on an empty slot changes nothing, but Beta saves the chunk for it.
                "look 38 30", "tick 3", "press r", "tick 3", "click 9 0 0", "close", "tick 45", *QUIT,
                "block 2 0 1 76 5", "tick 10", "block 2 0 1 0 0", "tick 45", *QUIT, "tick 5", "quit")
    yield lines("dead", 4, "difficulty 0", *HALL, "give 0 4 10 0", "give 3 264 2 0", "tick 41", "health 0", "tick 5", *QUIT, "tick 4", *QUIT,
                "tick 40", *QUIT, "tick 30", "respawn", "tick 30", *QUIT, "tick 10", "quit")
    # The body is gone after a second, but its place still counts for mobs, random ticks and chunks.
    yield lines("dead-at-night", 5, "time 14000", "difficulty 2", *HALL, "give 0 4 10 0", "tick 20", "health 0", "tick 300", *QUIT, "tick 60",
                "respawn", "tick 60", "quit")
    yield lines("nether", 6, "difficulty 0", *HALL, "give 0 4 10 0", *PORTAL, *STEP, *THROUGH, "tick 60", *QUIT, "tick 50",
                "move b 1", "tick 40", "move b 0", "move f 1", "tick 130", "move f 0", "tick 60", *QUIT, "tick 20", "quit")
    yield lines("dead-in-nether", 7, "difficulty 0", *HALL, *PORTAL, *STEP, *THROUGH, "tick 10", "health 0", "tick 40", *QUIT, "tick 10",
                "respawn", "tick 60", "quit")
    # Between -8 and 0 the position is rounded one way for loading chunks and another for finding the portal.
    yield lines("nether-edge", 4, "difficulty 0", "tp -267 0 12", *HALL, *PORTAL, *STEP, *THROUGH, "tick 45", "quit")
    yield lines("riding", 8, "difficulty 0", *HALL, "fill -6 0 2 6 0 2 66", "give 0 328 1 0", "look 0 50", "tick 3", "press r", "tick 5",
                "select 1", "press r", "tick 20", *QUIT, "tick 30", "move f 1", "look 90 0", "tick 60", *QUIT, "tick 30", "quit")
    # Yaw is saved with every turn in it. Drawing starts from there, while the player looks where he did.
    yield lines("turned", 16, "difficulty 0", "tick 20", "turn 4300 100", "tick 5", *QUIT, "tick 5", "turn -9000 0", "tick 3", *QUIT, "tick 5", "quit")
    yield lines("containers", 9, "difficulty 0", *HALL, "block 0 0 2 54 0", "look 0 30", "give 0 4 20 0", "tick 45", *QUIT, "tick 5",
                "press r", "tick 3", "click 36 0 0", "click 3 0 0", "tick 2", "close", "tick 45", *QUIT, "tick 5",
                "block 0 0 2 25 0", "tick 45", *QUIT, "tick 5", "press r", "tick 5", "press r", "tick 45", *QUIT, "tick 5",
                "block 0 0 2 23 2", "tick 45", *QUIT, "tick 5", "press r", "tick 3", "click 36 0 0", "click 4 0 0", "close", "tick 45", *QUIT,
                "tick 5", "block -1 0 2 76 5", "tick 10", "block -1 0 2 0 0", "tick 45", *QUIT, "tick 5", "quit")
    yield lines("crossing", 10, "difficulty 2", "time 14000", *HALL, "summon Zombie 6 0 6", "summon Spider -7 0 3", "summon Pig 5 0 -6", "tick 30",
                *QUIT, "tick 37", *QUIT, "tick 90", *QUIT, "tick 200", "quit")

    # Beta works out the darkness of the sky before the weather goes on, so mobs see a clear sky for one tick.
    yield lines("storm-reload", 31, "difficulty 2", "time 5000", *HALL, "tick 130", "rain 6000 1", "tick 120", *(*QUIT, "tick 7") * 6, "quit")

    # Fishing lines left behind in the other dimension: on the ground, in the air, in a pig and in water.
    wind_in = ("press r", "tick 5", "press r", "tick 20", "press r", "tick 20")
    for name, seed, *cast in (("ground", 21, "look 180 40", "press r", "tick 30"), ("air", 22, "look 180 -80"),
                              ("pig", 23, "fill -1 0 -4 1 1 -2 20", "fill 0 0 -3 0 1 -3 0", "summon Pig 0 0 -3", "fill 0 0 -2 0 1 -2 0", "look 180 20", "press r", "tick 12"),
                              ("water", 24, "fill -4 0 -8 4 2 -4 20", "fill -3 0 -7 3 2 -5 9", "look 180 -5", "press r", "tick 60")):
        # The line in the air is cast from inside the portal, just before it takes the player away.
        through = ("move f 1", "move j 1", "tick 30", "move j 0", "tick 52", "look 0 -80", "press r", "tick 28", "move f 0") if name == "air" else THROUGH
        yield lines(f"line-{name}", seed, "difficulty 0", *HALL, "give 0 346 1 0", *PORTAL, "fill -1 0 2 2 0 2 1", *cast, "look 0 0", *through, *wind_in, "quit")
    # Close to the middle of the world both places are near each other, and the line stays out.
    yield lines("line-near-origin", 26, "difficulty 0", "to 0 0", *HALL, "give 0 346 1 0", *PORTAL, "fill -1 0 2 2 0 2 1", "look 180 40", "press r", "tick 30",
                "look 0 0", *THROUGH, *wind_in, "quit")

    # Maps whose files are damaged keep their numbers and start empty. The one in hand is drawn again around 0, 0.
    yield lines("damaged-maps", 27, "difficulty 0", "to 0 0", *HALL, "give 0 358 1 0", "tick 5", "give 1 358 1 1", "tick 45", "quit",
                "spoil data/map_0.dat", "spoil data/map_1.dat", "open", "tick 60", "give 2 358 1 7", "tick 20", *QUIT, "tick 20", "quit")

    # A new world has a backlog of block ticks at first, so the sand has to wait. Quit while it is in the air, once from a block that fell and once from what the save made of it.
    yield lines("falling-sand", 11, "difficulty 0", *HALL, "tick 130", "block 0 20 2 12 0", "block 1 19 2 13 0", "block -1 12 2 12 0", "tick 12", *QUIT, "tick 3",
                *QUIT, "tick 60", "quit")

    # Two items that share one stack part when they are saved: each keeps what was left. Saved untouched, with a part
    # picked up, and with only empty stacks left; the rest is picked up afterwards, where there is room.
    yield lines("shared-whole", 61, *shut_workbench(*SPLIT), *QUIT, "tick 5", *PACE, *QUIT, "tick 5", "quit")
    yield lines("shared-part", 62, *shut_workbench(*WHOLE), *FULL, "tick 45", *PACE, *QUIT, "tick 5", "give 1 17 60 0", "tick 5", *PACE, *QUIT, "tick 5",
                "give 2 17 1 0", "give 3 17 1 0", *PACE, "quit")
    yield lines("shared-taken", 63, *shut_workbench(*SPLIT), "tick 45", *PACE, *QUIT, "tick 5", *PACE, *QUIT, "tick 5", "quit")
