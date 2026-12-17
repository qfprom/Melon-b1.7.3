"""Harness: Beta 1.7.3 MathHelper/physics primitives vs Melon.

Compares MathHelper sin/cos/sqrt/floor/abs outputs for fuzzed inputs.
Exit 0 when everything matches. Usage: python tools/test_physics_parity.py
"""
import json, os, random, sys, math
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

def gen_cases():
    rng = random.Random(0xF15)
    cases = []
    for op in ["sin","cos","sqrtf","absf","floorf"]:
        for v in [0.0,1.0,-1.0,0.5,-0.5,3.1415927,-3.1415927,100.0,-100.0,0.0001]:
            cases.append(f"{op} {v}")
        for _ in range(200):
            cases.append(f"{op} {rng.uniform(-1000,1000)}")
    for op in ["sqrtd","floord"]:
        for v in [0.0,1.0,-1.0,0.5,-0.5,3.141592653589793,-3.141592653589793,100.0,-100.0]:
            cases.append(f"{op} {v}")
        for _ in range(200):
            cases.append(f"{op} {rng.uniform(-100000,100000)}")
    return cases

def fnum(x):
    try: return float(x)
    except: return None

def main():
    cases = gen_cases()
    stdin = "\n".join(cases) + "\n"
    beta = [json.loads(l) for l in run_oracle("PhysicsOracle", stdin)]
    ours = [json.loads(l) for l in run_probe("physics_probe", [], stdin)]
    bad = []
    n = min(len(beta), len(ours))
    for i in range(n):
        b,o = beta[i], ours[i]
        bv, ov = b.get("out"), o.get("out")
        # numeric compare
        bfn, ofn = fnum(bv), fnum(ov)
        ok = False
        if bfn is not None and ofn is not None:
            if math.isnan(bfn) and math.isnan(ofn): ok=True
            elif abs(bfn-ofn) <= 1e-5: ok=True
            else: ok=False
        else:
            ok = bv == ov
        if not ok:
            bad.append(f"case {i} {b['op']} in={b['in']}: beta={bv} melon={ov}")
    if len(beta)!=len(ours): bad.append(f"count mismatch beta={len(beta)} melon={len(ours)}")
    print(f"physics: {len(cases)} cases, {len(bad)} mismatches")
    for line in bad[:20]:
        print("  " + line)
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
