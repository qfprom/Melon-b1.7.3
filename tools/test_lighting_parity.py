"""Harness: Beta 1.7.3 lighting tables (emission/opacity) vs Melon.

Compares block light emission and opacity for IDs 0-96 against real jar fields.
TODO: add sky/block light propagation oracle on a small world.
Exit 0 when everything matches. Usage: python tools/test_lighting_parity.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

CASES = list(range(0, 97))

def main():
    stdin = "\n".join(json.dumps({"id":i}) for i in CASES) + "\n"
    beta = [json.loads(l) for l in run_oracle("LightingOracle", stdin)]
    ours = [json.loads(l) for l in run_probe("lighting_probe", [], stdin)]
    bad = []
    n = min(len(beta), len(ours))
    for i in range(n):
        if beta[i] != ours[i]:
            bad.append(f"id {beta[i].get('id')}: beta={beta[i]} melon={ours[i]}")
    if len(beta)!=len(ours): bad.append(f"count mismatch beta={len(beta)} melon={len(ours)}")
    print(f"lighting: {n} cases, {len(bad)} mismatches")
    for line in bad[:20]:
        print("  " + line)
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
