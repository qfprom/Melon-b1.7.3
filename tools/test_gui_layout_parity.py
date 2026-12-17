"""Harness: Beta 1.7.3 GUI layout (main menu) vs Melon.

Compares main-menu button rects for fuzzed window sizes.
TODO: replace formula oracle with real Beta GuiScreen class introspection (stub GL/tessellator) per HARNESS_METHOD.md.
Exit 0 when everything matches. Usage: python tools/test_gui_layout_parity.py
"""
import json, os, random, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

def main():
    rng = random.Random(0x601)
    cases = [(854,480),(640,480),(1280,720),(320,240),(1920,1080)]
    for _ in range(50):
        cases.append((rng.randint(200,2000), rng.randint(200,1200)))
    stdin = "\n".join(f"{w} {h}" for w,h in cases) + "\n"
    beta = [json.loads(l) for l in run_oracle("GuiLayoutOracle", stdin)]
    ours = [json.loads(l) for l in run_probe("gui_layout_probe", [], stdin)]
    bad = []
    n = min(len(beta), len(ours))
    for i in range(n):
        if beta[i] != ours[i]:
            bad.append(f"case {i}: beta={beta[i]} melon={ours[i]}")
    if len(beta)!=len(ours): bad.append(f"count mismatch beta={len(beta)} melon={len(ours)}")
    print(f"gui_layout: {n} cases, {len(bad)} mismatches")
    for line in bad[:20]:
        print("  " + line)
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
