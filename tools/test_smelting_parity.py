"""Harness: every smelting recipe and fuel value of the jar vs `melon_core::furnace`, over all item IDs.
Exit 0 when everything matches. Usage: python tools/test_smelting_parity.py
"""
import os, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

beta = {l for l in run_oracle("RecipeListOracle") if '"smelt"' in l or '"fuel"' in l}
ours = set(run_probe("smelting_probe", []))
bad = [f"beta only {l}" for l in beta - ours] + [f"melon only {l}" for l in ours - beta]
print(f"smelting: {len(beta)} smelting and fuel entries, {len(bad)} mismatches")
for line in bad[:40]:
    print("  " + line)
sys.exit(1 if bad or len(beta) < 25 else 0)
