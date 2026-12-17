"""Harness: Beta 1.7.3 block table (hardness, light opacity, light emission) vs Melon.

Runs tools/oracle BlockTableOracle against the real jar and the Rust probe
crates/core/examples/block_table_probe.rs on the same ids, then diffs field by field.
Exit 0 when everything matches. Usage: python tools/test_block_table_parity.py
"""
import json, os, subprocess, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

def main():
    beta = [json.loads(l) for l in run_oracle("BlockTableOracle")]
    ids = [str(b["id"]) for b in beta]
    ours = {o["id"]: o for o in map(json.loads, run_probe("block_table_probe", ids))}
    bad = []
    for b in beta:
        o = ours.get(b["id"], {})
        for k in ("hardness", "opacity", "light"):
            if abs(float(b[k]) - float(o.get(k, -999))) > 1e-6:
                bad.append(f"id {b['id']} {k}: beta={b[k]} melon={o.get(k)}")
    print(f"block_table: {len(beta)} blocks, {len(bad)} mismatches")
    for line in bad[:40]:
        print("  " + line)
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
