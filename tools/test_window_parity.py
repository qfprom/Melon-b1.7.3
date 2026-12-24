"""Harness: window clicks. Random clicks on every window type, on the game's containers and on ours.
After each click the returned stack, the cursor, the thrown stacks and all slots must match.
Exit 0 when everything matches. Usage: python tools/test_window_parity.py [seed] [windows]
"""
import json, random, sys
from oracle_lib import run_oracle, run_probe

# Blocks, kinds, tools, armor, small stacks, buckets and crafting ingredients.
ITEMS = [(17, 0), (17, 2), (5, 0), (280, 0), (4, 0), (35, 3), (35, 14), (263, 0), (263, 1), (351, 15), (344, 0), (332, 0),
         (257, 0), (257, 20), (302, 0), (303, 0), (308, 5), (313, 0), (86, 0), (325, 0), (335, 0), (353, 0), (296, 0),
         (20, 0), (297, 0), (357, 0), (354, 0), (44, 1), (287, 0), (264, 0)]
SINGLE = {257, 302, 303, 308, 313, 325, 335, 354, 297}
MAX = {344: 16, 332: 16, 357: 8}
SIZES = {0: 45, 1: 46, 2: 63, 3: 39, 4: 45}
CLICKS = 60


def script(rnd, windows):
    lines, clicks = [], []
    for w in range(windows):
        kind, rows = rnd.randrange(5), rnd.choice([3, 6])
        size = 36 + rows * 9 if kind == 2 else SIZES[kind]
        lines.append(f"open {kind} {rows}")
        pool = rnd.sample(ITEMS, 6)
        for slot in range(size):
            if (kind < 2 and slot == 0) or (kind == 0 and 5 <= slot < 9) or rnd.random() < 0.4:
                continue
            item, damage = rnd.choice(pool)
            top = 1 if item in SINGLE else MAX.get(item, 64)
            lines.append(f"put {slot} {item} {rnd.choice([n for n in (1, 3, 8, 16, 40, 63, 64) if n <= top])} {damage}")
        for _ in range(CLICKS):
            slot = -999 if rnd.random() < 0.05 else rnd.randrange(size if rnd.random() < 0.6 else 10)
            lines.append(f"click {slot} {rnd.randrange(2)} {int(rnd.random() < 0.3)}")
            clicks.append((w, kind, lines[-1]))
    return "".join(l + "\n" for l in lines), clicks


def main():
    seed, windows = (sys.argv[1:] + ["1", "150"][len(sys.argv) - 1:])[:2]
    text, clicks = script(random.Random(int(seed)), int(windows))
    beta = [json.loads(l) for l in run_oracle("WindowOracle", text)]
    ours = [json.loads(l) for l in run_probe("window_probe", [], text)]
    if not len(beta) == len(ours) == len(clicks):
        print(f"window: {len(clicks)} clicks, {len(beta)} answers from the game, {len(ours)} from us")
        return 1
    # A window that went wrong once stays wrong, so only its first difference counts.
    bad = {}
    for (w, kind, line), b, o in zip(clicks, beta, ours):
        if b != o and w not in bad:
            bad[w] = (kind, line, b, o)
    print(f"window: {len(clicks)} clicks in {windows} windows, {len(bad)} windows with mismatches")
    for w, (kind, line, b, o) in list(bad.items())[:10]:
        diff = [f"{k}: beta={b[k]} ours={o[k]}" for k in ("back", "cursor", "dropped") if b[k] != o[k]]
        diff += [f"slot {i}: beta={x} ours={y}" for i, (x, y) in enumerate(zip(b["slots"], o["slots"])) if x != y]
        print(f"  window {w} kind {kind}, {line}: {'; '.join(diff)[:400]}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
