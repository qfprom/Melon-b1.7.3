"""Harness: Beta 1.7.3 smelting recipes vs Melon.

Compares smelting outputs for every smeltable input from the real jar.
Exit 0 when everything matches. Usage: python tools/test_smelting_parity.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

def main():
    beta = [json.loads(l) for l in run_oracle("SmeltingOracle")]
    # test every smeltable input, plus some that should not smelt
    ids = [b["in"] for b in beta]
    # add non-smeltable samples
    for x in [0,1,2,3,5,6,7,8,9,10,11,256,257,263,280,331,999]:
        if x not in ids:
            ids.append(x)
    ids = sorted(set(ids))
    ours = {o["in"]: o.get("out") for o in map(json.loads, run_probe("smelting_probe", [str(i) for i in ids]))}
    beta_map = {b["in"]: b["out"] for b in beta}
    bad = []
    for i in ids:
        b = beta_map.get(i)
        o = ours.get(i)
        if b != o:
            bad.append(f"in {i}: beta={b} melon={o}")
    print(f"smelting: {len(ids)} inputs checked, {len(bad)} mismatches")
    for line in bad[:40]:
        print("  " + line)
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
