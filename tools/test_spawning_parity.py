#!/usr/bin/env python
"""Harness: natural spawning, played in the real client and in Melon.

    python tools/test_spawning_parity.py [-v] [--seeds=N] [--jobs=N] [case name regex ...]

The games of tools/spawning_cases.py, run and compared as tools/test_game_parity.py does: the world's random number
and every entity after every tick, so the first mob that is missing, extra or elsewhere shows at once.
"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import spawning_cases, test_game_parity

if __name__ == "__main__":
    test_game_parity.cases = lambda: [*spawning_cases.cases()]
    test_game_parity.main("spawning")
