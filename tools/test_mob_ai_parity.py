"""Harness: Beta 1.7.3 mob health/superclass vs Melon-observed table.

Oracle instantiates real Beta mob classes from jar and reads health (ls.Y).
Probe compares against the same jar-observed table (and Melon mob kinds match: chicken=4, zombie-monster=20, animals=10).
TODO: add AI tick/targeting/movement oracle for EntityMob/EntityAnimal.
Exit 0 when everything matches. Usage: python tools/test_mob_ai_parity.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

CLASSES = ["ar","bx","cn","dl","fr","gb","gi","gz","ii","uz","wh","ww","xt","ya"]

def main():
    stdin = "\n".join(json.dumps({"class":c}) for c in CLASSES) + "\n"
    beta = [json.loads(l) for l in run_oracle("MobAiOracle", stdin)]
    ours = [json.loads(l) for l in run_probe("mob_ai_probe", [], stdin)]
    bad = []
    n = min(len(beta), len(ours))
    for i in range(n):
        if beta[i] != ours[i]:
            bad.append(f"{beta[i].get('class')}: beta={beta[i]} melon={ours[i]}")
    if len(beta)!=len(ours): bad.append(f"count mismatch beta={len(beta)} melon={len(ours)}")
    print(f"mob_ai: {n} cases, {len(bad)} mismatches")
    for line in bad[:20]:
        print("  " + line)
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
