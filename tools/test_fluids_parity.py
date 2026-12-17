"""Harness: Beta 1.7.3 fluid block properties vs Melon.

Compares tickRate and liquid class for fluid block IDs against the real jar.
TODO: add full fluid tick simulation oracle (scheduled ticks) for flow parity.
Exit 0 when everything matches. Usage: python tools/test_fluids_parity.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

CASES = [0,8,9,10,11]

def main():
    stdin = "\n".join(json.dumps({"id":i}) for i in CASES) + "\n"
    beta = [json.loads(l) for l in run_oracle("FluidsOracle", stdin)]
    ours = [json.loads(l) for l in run_probe("fluids_probe", [], stdin)]
    bad = []
    n = min(len(beta), len(ours))
    for i in range(n):
        if beta[i] != ours[i]:
            bad.append(f"id {beta[i].get('id')}: beta={beta[i]} melon={ours[i]}")
    if len(beta)!=len(ours): bad.append(f"count mismatch beta={len(beta)} melon={len(ours)}")
    print(f"fluids: {n} cases, {len(bad)} mismatches")
    for line in bad[:20]:
        print("  " + line)
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
