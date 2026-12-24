"""Harness: Beta 1.7.3 crafting vs Melon.

1. The recipe table must equal the jar's registry, entry by entry and in order.
2. Every recipe is laid out in every position of the 2x2 and 3x3 grid, normal and mirrored, with every
   ingredient variant it takes, and crafted by the real matcher and by ours.
3. Near misses of each layout: one cell emptied, filled, swapped for another item or given another damage value.
4. Random grids of common ingredients.
Fails too when some recipe's output never came out of the jar. Usage: python tools/test_recipes_parity.py
"""
import json, os, random, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import SCALE, rng, run_oracle, run_probe

rng = rng(0xC0A7)

def layouts(recipe):
    """(grid size, cells) for every placement; cells are (id, damage) or None."""
    for size in (2, 3):
        if recipe["kind"] == "shaped":
            w, h = recipe["w"], recipe["h"]
            if w > size or h > size:
                continue
            for mirror in (False, True):
                for ox in range(size - w + 1):
                    for oy in range(size - h + 1):
                        cells = [None] * (size * size)
                        for i, part in enumerate(recipe["in"]):
                            if part:
                                x, y = i % w, i // w
                                cells[(oy + y) * size + ox + (w - 1 - x if mirror else x)] = (part[0], part[2])
                        yield size, cells
        elif len(recipe["in"]) <= size * size:
            for _ in range(12 * SCALE):
                cells = [(p[0], p[2]) for p in recipe["in"]] + [None] * (size * size - len(recipe["in"]))
                rng.shuffle(cells)
                yield size, cells

def concrete(cells):
    # Damage -1 in the registry means any variant.
    return [c and (c[0], rng.randrange(16) if c[1] == -1 else c[1]) for c in cells]

def near_misses(size, cells, pool):
    for i, cell in enumerate(cells):
        for new in ([None, (cell[0], cell[1] + 1), (cell[0], (cell[1] + 7) % 16)] if cell else []) + [rng.choice(pool)]:
            changed = list(cells)
            changed[i] = new
            yield size, changed

def main():
    book = [l for l in run_oracle("RecipeListOracle") if '"shape' in l]
    ours = [json.loads(l) for l in run_probe("recipes_probe", ["list"])]
    beta = [json.loads(l) for l in book]
    for r in beta:
        # A few recipes are registered with 9 items per cell; the matcher never looks at that count.
        for part in filter(None, r["in"]):
            part[1] = 1
    bad = [f"table entry {i}: beta={b} melon={o}" for i, (b, o) in enumerate(zip(beta, ours)) if b != o]
    if len(beta) != len(ours):
        bad.append(f"table length: beta={len(beta)} melon={len(ours)}")

    pool = sorted({(p[0], max(p[2], 0)) for r in beta for p in r["in"] if p})
    grids, direct = [], 0
    for r in beta:
        for size, cells in layouts(r):
            for _ in range(3 if any(c and c[1] == -1 for c in cells) else 1):
                g = concrete(cells)
                grids.append((size, g))
                direct += 1
            grids += near_misses(size, g, pool)
    for _ in range(4000 * SCALE):
        size = rng.choice((2, 3))
        few = rng.sample(pool, rng.randint(1, 3))
        grids.append((size, [rng.choice(few) if rng.random() < 0.7 else None for _ in range(size * size)]))
    text = "\n".join(f"{s} {s} " + " ".join(f"{c[0]}:{c[1]}" if c else "-" for c in g) for s, g in grids) + "\n"
    want, got = run_oracle("RecipesOracle", text), run_probe("recipes_probe", [], text)
    if len(want) != len(grids) or len(got) != len(grids):
        bad.append(f"{len(grids)} grids sent, jar answered {len(want)}, melon {len(got)}")
    bad += [f"{s}x{s} {g}: beta={b} melon={o}" for (s, g), b, o in zip(grids, want, got) if json.loads(b) != json.loads(o)]
    made = {l.replace(" ", "") for l in want}
    missing = [r["out"] for r in beta if json.dumps(r["out"]).replace(" ", "") not in made]
    bad += [f"output {m} never crafted by the jar" for m in missing]
    print(f"recipes: {len(beta)} table entries, {direct} direct layouts of all {len(beta) - len(missing)} recipes, {len(grids)} grids, {len(bad)} mismatches")
    for line in bad[:40]:
        print("  " + line[:300])
    sys.exit(1 if bad or len(beta) < 140 else 0)

if __name__ == "__main__":
    main()
