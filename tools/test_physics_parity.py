#!/usr/bin/env python
"""Movement, collision, liquids, pushing and the math behind them: scripted walks and random ones.

    python tools/test_physics_parity.py [-v] [case name regex ...]

See player_harness.py.
"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from player_cases import moves, fuzz
from player_harness import main

main("physics", moves, fuzz)
