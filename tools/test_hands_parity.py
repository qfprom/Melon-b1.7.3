#!/usr/bin/env python
"""Harness: what a player does with windows and the item in hand, in whole games of the real client and of Melon.

    python tools/test_hands_parity.py [-v] [case name regex ...]

Runs the scripts of tools/hands_cases.py the way tools/test_game_parity.py does, so the code under test is the one
the game itself runs, from the mouse button on. The player, his things, windows and
statistics, and entities, blocks and stores near him are compared after every tick, up to the one that kills him:
the death screen takes the keys away, and the rest of a script would only revive him by force.
"""
import re
import test_game_parity
from hands_cases import cases

test_game_parity.cases = cases
play = test_game_parity.play


def play_until_death(*args, **options):
    beta, melon, *runs = play(*args, **options)
    dies = next((l for l in range(len(beta)) if re.match(r"  me (0|-\d+) ", beta[l])), len(beta))
    end = next((l for l in range(dies, len(beta)) if beta[l].startswith("t ")), len(beta))
    ticks = sum(l.startswith("t ") for l in beta[:end])
    starts = [l for l, line in enumerate(melon) if line.startswith("t ")]
    return beta[:end], melon if end == len(beta) else melon[:starts[ticks]] if ticks < len(starts) else melon, *runs


test_game_parity.play = play_until_death
if __name__ == "__main__":
    test_game_parity.main("hands")
