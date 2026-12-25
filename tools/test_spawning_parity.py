#!/usr/bin/env python
"""Harness: natural spawning, played in the real client and in Melon.

    python tools/test_spawning_parity.py [-v] [--seeds=N] [--jobs=N] [case name regex ...]

The games of tools/spawning_cases.py, run and compared as tools/test_game_parity.py does: the world's random number
and every entity after every tick, so the first mob that is missing, extra or elsewhere shows at once.

Each game is followed by the mobs that appeared in it, counted in the real client as rises in the number of a kind
from one tick to the next (a slime that splits counts too). A run of all games fails if a kind never appeared.
"""
import collections, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import spawning_cases, test_game_parity as games

KINDS = "Spider Zombie Skeleton Creeper Slime Ghast PigZombie Sheep Pig Chicken Cow Wolf Squid rider".split()
appeared = {}
play = games.play


def play_and_count(script, *args, **options):
    result = play(script, *args, **options)
    last, new = {}, collections.Counter()
    for line in result[0]:
        if line.startswith("  kinds"):
            words = line.split()[1:]
            now = dict(zip(words[::2], map(int, words[1::2])))
            new.update({kind: number - last.get(kind, 0) for kind, number in now.items() if number > last.get(kind, 0)})
            last = now
    appeared[script] = new
    return result


def remark(script):
    return "  " + " ".join(f"{kind} {appeared[script][kind]}" for kind in KINDS if appeared.get(script, {}).get(kind)).ljust(110)


if __name__ == "__main__":
    games.cases, games.play, games.remark = lambda: [*spawning_cases.cases()], play_and_count, remark
    try:
        games.main("spawning")
    finally:
        total = sum(appeared.values(), collections.Counter())
        print("appeared in all:", *(f"{kind} {total[kind]}" for kind in KINDS))
        missing = [kind for kind in KINDS if not total[kind]]
        if missing and len(appeared) >= len([*spawning_cases.cases()]):
            sys.exit(f"spawning: never appeared: {' '.join(missing)}")
