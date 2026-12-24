"""Harness: statistics and achievements of the jar vs `melon_core::stats`.

Compares every statistic ID per block and item, the pages of the statistics screen, the achievement map,
translation keys and the number formats on fuzzed values.
Exit 0 when everything matches. Usage: python tools/test_stats_parity.py
"""
import json, os, random, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import SCALE, rng, run_oracle, run_probe

rng = rng(7)
ask = [json.loads(l)[0] for l in run_probe("stats_probe", ["keys"])]
values = [0, 1, 49, 50, 51, 99, 100, 12345, 49999, 50000, 50001, 600, 601, 36000, 36001, 2**31 - 1, -1, -(2**31), -200000000, -250000001]
values += [rng.randrange(10 ** rng.randint(1, 9)) for _ in range(1500 * SCALE)]
ask += [f"fmt {stat} {v}" for stat in (1000, 1100, 2000) for v in values]
text = "\n".join(ask) + "\n"
beta = run_oracle("StatsOracle", text)
ours = run_probe("stats_probe", [], text)
bad = [f"beta={b} melon={o}" for b, o in zip(beta, ours) if json.loads(b) != json.loads(o)]
if len(beta) != len(ours) or len(beta) < len(ask):
    bad.append(f"line counts: asked {len(ask)}, beta {len(beta)}, melon {len(ours)}")
print(f"stats: {len(beta) - len(ask)} tables, {len(ask)} names and formatted values, {len(bad)} mismatches")
for line in bad[:30]:
    print("  " + line[:300])
sys.exit(1 if bad else 0)
