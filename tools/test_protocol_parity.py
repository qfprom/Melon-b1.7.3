"""Harness: Beta 1.7.3 protocol packet encoding vs Melon.

Compares encoded bytes for supported packet types with fuzzed fields.
Exit 0 when everything matches. Usage: python tools/test_protocol_parity.py
"""
import json, os, random, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import SCALE, rng, run_oracle, run_probe

def gen_cases(rng):
    cases = []
    cases.append({"type":"keepalive"})
    for s in ["", "Steve", "a", "A"*16, "hello world", "x_y-z"]:
        cases.append({"type":"handshake","username":s})
        cases.append({"type":"chat","message":s})
        cases.append({"type":"disconnect","reason":s})
    for t in [0, 1, -1, 123456789, -999999999, 24000, 20*60*20]:
        cases.append({"type":"time","time":t})
    for _ in range(50 * SCALE):
        cases.append({"type":"time","time":rng.randint(-10**9,10**9)})
    for x in [0,1,-1,100,-100,999999]:
        cases.append({"type":"spawn","x":x,"y":64,"z":-x})
    for _ in range(30 * SCALE):
        cases.append({"type":"spawn","x":rng.randint(-10**6,10**6),"y":rng.randint(0,128),"z":rng.randint(-10**6,10**6)})
    for h in [0,1,10,20,-1]:
        cases.append({"type":"health","health":h})
    for d in [-1,0,1]:
        cases.append({"type":"respawn","dimension":d})
    return cases

def main():
    cases = gen_cases(rng(0x50524F54))
    stdin = "\n".join(json.dumps(c, separators=(',',':')) for c in cases) + "\n"
    beta = [json.loads(l) for l in run_oracle("ProtocolOracle", stdin)]
    ours = [json.loads(l) for l in run_probe("protocol_probe", [], stdin)]
    bad = []
    n = min(len(beta), len(ours))
    for i in range(n):
        if beta[i].get("hex") != ours[i].get("hex"):
            bad.append(f"case {i} {beta[i].get('type')}: beta={beta[i].get('hex')} melon={ours[i].get('hex')} case={cases[i]}")
    if len(beta)!=len(ours): bad.append(f"count mismatch beta={len(beta)} melon={len(ours)}")
    print(f"protocol: {len(cases)} cases, {len(bad)} mismatches")
    for line in bad[:20]:
        print("  " + line)
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
