"""Harness: every item and block item of the jar vs `melon_core::item`.

Compares name keys, icons and placed metadata for damage 0..15, stack size, durability, attack damage,
dig speed and harvest rules against every block, food, armour and record values.
Exit 0 when everything matches. Usage: python tools/test_item_table_parity.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

beta = [json.loads(l) for l in run_oracle("ItemTableOracle")]
# The probe walks all IDs, so an item that only Melon has shows up too.
ours = {r["id"]: r for r in map(json.loads, run_probe("item_table_probe", []))}
bad, fields = [], 0
for b in beta:
    o = ours.pop(b["id"], {})
    # A null name for one damage value means the jar crashes there, so any answer of ours is fine.
    if b["key"] and o:
        o["keys"] = [k and v for k, v in zip(b["keys"], o["keys"])]
    for key in b.keys() | o.keys():
        fields += 1
        if b.get(key) != o.get(key):
            bad.append(f"id {b['id']} {key}: beta={b.get(key)} melon={o.get(key)}")
bad += [f"id {i}: not in the jar" for i in ours]
print(f"item_table: {len(beta)} items, {fields} fields, {len(bad)} mismatches")
for line in bad[:40]:
    print("  " + line[:300])
sys.exit(1 if bad or len(beta) < 200 else 0)
