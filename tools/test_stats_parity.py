"""Harness: statistics and achievements of the jar vs `melon_core::stats`.

Compares every statistic ID per block and item, the pages of the statistics screen, the achievement map,
translation keys and the number formats on fuzzed values. Then the statistics files: what the game knows after it read
`stats_<user>_unsent.dat` and `stats_<user>.dat` (some damaged) and counted on, and what it saves.
Exit 0 when everything matches. Usage: python tools/test_stats_parity.py
"""
import json, os, random, shutil, sys, zipfile
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import JAR, ROOT, SCALE, rng, run_oracle, run_probe

rng = rng(7)
ask = [json.loads(l)[0] for l in run_probe("stats_probe", ["keys"])]
values = [0, 1, 49, 50, 51, 99, 100, 12345, 49999, 50000, 50001, 600, 601, 36000, 36001, 2**31 - 1, -1, -(2**31), -200000000, -250000001]
values += [rng.randrange(10 ** rng.randint(1, 9)) for _ in range(1500 * SCALE)]
ask += [f"fmt {stat} {v}" for stat in (1000, 1100, 2000) for v in values]
COUNTED = [1000, 1004, 1100, 2000, 2010, 2023, 16777217, 16908548]
GOALS = [5242880 + i for i in range(16)]
WORK = os.path.join(ROOT, ".local", "stats-files")
shutil.rmtree(WORK, ignore_errors=True)
os.makedirs(WORK)
with zipfile.ZipFile(JAR) as jar, open(os.path.join(WORK, "map.txt"), "wb") as f:
    f.write(jar.read("achievement/map.txt"))


def some(ids):
    picked = rng.sample(ids, rng.randint(0, len(ids) // 2))
    return ",".join(f"{i}:{rng.choice([1, 1, rng.randrange(1000), 2**31 - 1])}" for i in picked) or "-"


FILES = 60 * SCALE
for i in range(FILES):
    damaged = rng.choice(["-", "-", "-", "0", "1", "01"])
    ask.append(f"records {os.path.join(WORK, str(i))} {some(COUNTED + GOALS)} {some(COUNTED + GOALS)} {some(COUNTED)} {damaged}")
text = "\n".join(ask) + "\n"
beta = run_oracle("StatsOracle", text)
ours = run_probe("stats_probe", [os.path.join(WORK, "map.txt")], text)
bad = [f"beta={b} melon={o}" for b, o in zip(beta, ours) if json.loads(b) != json.loads(o)]
if len(beta) != len(ours) or len(beta) < len(ask):
    bad.append(f"line counts: asked {len(ask)}, beta {len(beta)}, melon {len(ours)}")
print(f"stats: {len(beta) - len(ask)} tables, {len(ask) - FILES} names and formatted values, {FILES} pairs of files, {len(bad)} mismatches")
for line in bad[:30]:
    print("  " + line[:300])
sys.exit(1 if bad else 0)
