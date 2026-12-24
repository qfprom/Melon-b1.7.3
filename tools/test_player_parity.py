#!/usr/bin/env python
"""Damage, armour, death, fighting, riding, throwing, aiming and sleeping.

    python tools/test_player_parity.py [-v] [case name regex ...]

See player_harness.py.
"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from player_cases import harm, deeds
from player_harness import main

main("player", harm, deeds)
