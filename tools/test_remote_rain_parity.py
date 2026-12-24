"""Harness: where rain falls (not snow, not in deserts) for a client on a server, which knows only the seed.

Exit 0 when everything matches. Usage: python tools/test_remote_rain_parity.py
"""
import os, random, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from oracle_lib import run_oracle, run_probe

rng = random.Random(3)
ask = [f"{seed} {dimension} {rng.randint(-20000, 20000)} {rng.randint(-20000, 20000)}"
       for seed in (0, 1, -7, 173, rng.getrandbits(63)) for dimension, n in ((0, 1500), (-1, 100)) for _ in range(n)]
text = "\n".join(ask) + "\n"
beta, ours = run_oracle("RemoteRainOracle", text), run_probe("remote_rain_probe", [], text)
if len(beta) != len(ask) or len(ours) != len(ask):
    sys.exit(f"asked {len(ask)}, beta answered {len(beta)}, melon {len(ours)}")
bad = [f"{a}: beta {b}, melon {o}" for a, b, o in zip(ask, beta, ours) if b != o]
wet = beta.count("[true]")
print(f"remote rain: {len(ask) - len(bad)}/{len(ask)} columns match, {wet} of them wet")
for line in bad[:10]:
    print("  " + line)
sys.exit(1 if bad or not 0 < wet < len(ask) else 0)
