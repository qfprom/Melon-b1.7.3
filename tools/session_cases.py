"""Scripts for tools/test_session_parity.py: play, quit and reopen a saved world at awkward moments.

The commands are those of tools/game_cases.py, and:

    saved <name> <seed>   instead of case: makes the world in a real saves folder
    quit                  save and quit to the title; both world folders are then compared
    open                  open the world again from the title
"""
from game_cases import HALL


def lines(name, seed, *script):
    return "\n".join([f"saved {name} {seed}", *script]) + "\n"


QUIT = ("quit", "open")
# A portal in the hall, two blocks in front of the player.
PORTAL = ("fill -1 0 3 2 4 3 49", "fill 0 1 3 1 3 3 0", "block 0 1 3 51 0")


def cases():
    yield lines("new-world", 1, "quit", "open", "tick 50", "quit", "open", "tick 100", "quit")
    yield lines("things-gone", 2, "difficulty 0", *HALL, "give 0 4 10 0", "look 0 40", "tick 40", "drop", "tick 60", "summon Pig 6 0 6", "tick 45",
                "move f 1", "tick 40", "move f 0", "tick 45", *QUIT, "tick 60", *QUIT, "tick 20", "quit")
    yield lines("smelt", 3, "difficulty 0", *HALL, "block 0 0 2 61 0", "look 0 30", "give 0 15 3 0", "give 1 263 2 0", "tick 5",
                "press r", "tick 3", "click 30 0 1", "click 30 0 0", "click 0 0 0", "click 31 0 0", "click 1 0 0", "tick 3", "close", "tick 90",
                *QUIT, "tick 70", *QUIT, "tick 130", *QUIT, "tick 41", "quit")
    yield lines("dead", 4, "difficulty 0", *HALL, "give 0 4 10 0", "give 3 264 2 0", "tick 41", "health 0", "tick 5", *QUIT, "tick 4", *QUIT,
                "tick 40", *QUIT, "tick 30", "respawn", "tick 30", *QUIT, "tick 10", "quit")
