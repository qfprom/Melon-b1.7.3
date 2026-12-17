"""Harness: Beta 1.7.3 mining break ticks vs Melon.

Compares break ticks for block x tool x onGround x inWater.
Uses tool items (not bare hand) so canHarvest is observable from the item.
Exit 0 when everything matches. Usage: python tools/test_mining_parity.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

# Representative tools: wood/stone/iron/diamond/gold pickaxe/shovel/axe, plus shears
TOOLS = [269,270,271, 273,274,275, 256,257,258, 277,278,279, 284,285,286, 359]

def main():
    # get block ids from block table oracle (known non-null blocks)
    blocks = [json.loads(l)["id"] for l in run_oracle("BlockTableOracle")]
    cases = []
    for b in blocks:
        for t in TOOLS:
            for on_ground in (0,1):
                for in_water in (0,1):
                    cases.append(f"{b} {t} {on_ground} {in_water}")
    stdin = "\n".join(cases) + "\n"
    beta = [json.loads(l) for l in run_oracle("MiningOracle", stdin)]
    ours = [json.loads(l) for l in run_probe("mining_probe", [], stdin)]
    bad = []
    n = min(len(beta), len(ours))
    for i in range(n):
        b, o = beta[i], ours[i]
        # compare ticks primarily
        if b.get("ticks") != o.get("ticks"):
            bad.append(f"block={b['block']} tool={b['tool']} ground={b['onGround']} water={b['inWater']}: beta={b.get('ticks')} melon={o.get('ticks')} (b.hard={b.get('hardness')} b.str={b.get('strength')} b.harv={b.get('canHarvest')})")
    if len(beta) != len(ours):
        bad.append(f"count mismatch: beta={len(beta)} melon={len(ours)}")
    print(f"mining: {len(cases)} cases, {len(bad)} mismatches")
    for line in bad[:40]:
        print("  " + line)
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
