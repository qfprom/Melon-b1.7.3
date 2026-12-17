"""Harness: Beta 1.7.3 crafting recipes vs Melon.

Generates fuzzed 2x2 and 3x3 grids, runs them through the real jar's
CraftingManager and through Melon's craft(), then diffs results.
Exit 0 when everything matches. Usage: python tools/test_recipes_parity.py
"""
import json, os, random, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

def gen_cases():
    rng = random.Random(0xC0A7)
    # common item/block ids used in Beta recipes
    common = [None,1,4,5,17,20,35,50,61,263,264,265,266,280,287,288,296,318,331,280,5,4,1,3,12,13]
    # also include all item ids we know exist (a sample range)
    any_ids = list(range(1, 100)) + list(range(256, 360))
    cases = []
    def add(w,h,grid):
        cases.append((w,h,grid))
    # explicit smoke cases
    add(1,1,[17])
    add(2,2,[5,5,5,5])
    add(1,2,[5,5])
    add(3,3,[4,4,4,None,280,None,None,280,None])
    add(3,3,[5,5,5,None,280,None,None,280,None])
    add(3,3,[1,1,1,1,None,1,1,1,1])
    add(2,3,[5,5,5,5,5,5])
    # fuzz 2x2 and 3x3
    for (w,h) in [(2,2),(3,3)]:
        for _ in range(400):
            grid = []
            for _i in range(w*h):
                if rng.random() < 0.45:
                    grid.append(None)
                elif rng.random() < 0.7:
                    grid.append(rng.choice(common))
                else:
                    grid.append(rng.choice(any_ids))
            add(w,h,grid)
    # also some 1xN and Nx1
    for (w,h) in [(1,1),(1,2),(2,1),(1,3),(3,1),(2,3),(3,2)]:
        for _ in range(40):
            grid = []
            for _i in range(w*h):
                grid.append(None if rng.random() < 0.5 else rng.choice(common))
            add(w,h,grid)
    return cases

def fmt_case(w,h,grid):
    parts = [str(w), str(h)] + [("-1" if v is None else str(int(v))) for v in grid]
    return " ".join(parts)

def main():
    cases = gen_cases()
    stdin = "\n".join(fmt_case(w,h,g) for (w,h,g) in cases) + "\n"
    beta = [json.loads(l) for l in run_oracle("RecipesOracle", stdin)]
    ours = [json.loads(l) for l in run_probe("recipes_probe", [], stdin)]
    bad = []
    n = min(len(beta), len(ours))
    for i in range(n):
        b, o = beta[i], ours[i]
        if b.get("out") != o.get("out"):
            bad.append(f"case {i} grid={b['grid']} w={b['w']} h={b['h']}: beta={b.get('out')} melon={o.get('out')}")
    if len(beta) != len(ours):
        bad.append(f"count mismatch: beta={len(beta)} melon={len(ours)}")
    print(f"recipes: {len(cases)} cases, {len(bad)} mismatches")
    for line in bad[:40]:
        print("  " + line)
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
