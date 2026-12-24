#!/usr/bin/env python
"""Harness: what a player does with windows and the item in hand, in whole games of the real client and of Melon.

    python tools/test_hands_parity.py [-v] [case name regex ...]

Runs the scripts of tools/hands_cases.py the way tools/test_game_parity.py does, so the code under test is the one
the game itself runs, from the mouse button on. The player, his things, windows and
statistics, and entities, blocks and stores near him are compared after every tick.
"""
import test_game_parity
from hands_cases import cases

test_game_parity.cases = cases
if __name__ == "__main__":
    test_game_parity.main("hands")
