"""Harness: Beta 1.7.3 item table (max stack, max damage) vs Melon.

Runs ItemTableOracle against the real jar and the Rust probe
crates/core/examples/item_table_probe.rs on the same ids, then diffs field by field.
Exit 0 when everything matches. Usage: python tools/test_item_table_parity.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

def main():
    beta = [json.loads(l) for l in run_oracle("ItemTableOracle")]
    ids = [str(b["id"]) for b in beta]
    ours = {o["id"]: o for o in map(json.loads, run_probe("item_table_probe", ids))}
    bad = []
    for b in beta:
        o = ours.get(b["id"])
        if o is None:
            bad.append(f"id {b['id']}: missing in melon")
            continue
        for k in ("maxStack", "maxDamage"):
            if int(b[k]) != int(o.get(k, -999)):
                bad.append(f"id {b['id']} {k}: beta={b[k]} melon={o.get(k)}")
    print(f"item_table: {len(beta)} items, {len(bad)} mismatches")
    for line in bad[:40]:
        print("  " + line)
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
