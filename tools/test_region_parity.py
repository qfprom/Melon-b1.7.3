"""Harness: chunk data. We build and compress map regions, and the game's packet and client world apply them.
Every block, metadata and light array must match what our own client makes of the same packet.
Exit 0 when everything matches. Usage: python tools/test_region_parity.py [seed] [packets]
"""
import json, sys
from oracle_lib import run_oracle, run_probe

seed, count = (sys.argv[1:] + ["1", "60"][len(sys.argv) - 1:])[:2]
ours = [json.loads(l) for l in run_probe("region_probe", [seed, count])]
beta = [json.loads(l) for l in run_oracle("RegionOracle", "".join(o["hex"] + "\n" for o in ours))]
bad = [i for i, (o, b) in enumerate(zip(ours, beta)) if o["hashes"] != b]
missing = int(count) - min(len(ours), len(beta))
print(f"region: {count} packets, {len(bad)} mismatches, {missing} without an answer")
for i in bad[:10]:
    print(f"  packet {i}: arrays {[k for k in range(100) if ours[i]['hashes'][k] != beta[i][k]]} in={ours[i]['hex'][:36]}")
sys.exit(1 if bad or missing else 0)
