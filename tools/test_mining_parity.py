#!/usr/bin/env python
"""Digging strength of every block with every tool, dry, wet, standing and airborne, and exact ticks to break.

    python tools/test_mining_parity.py [-v] [case name regex ...]

See player_harness.py.
"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from player_cases import digging
from player_harness import main

main("mining", digging)
