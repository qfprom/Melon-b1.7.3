"""Every block and metadata, drawn by the jar's block renderer and by ours, compared vertex by vertex.

Usage: python tools/test_block_render_parity.py [--only ID[,ID...]] [--rounds N] [--show N]
Colours must be equal. Texture coordinates may differ by UV_EPS. Positions may differ by POS_EPS plus one float
step at the block's world coordinate: the jar rounds ladders and wall fire to absolute floats, we do not.
"""
import argparse, json, os, random, subprocess, sys
from collections import Counter, defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import oracle_lib
from oracle_lib import ROOT, run_oracle

# the game's main class refers to LWJGL, which lies next to the jar in the same library folder
LIBRARIES = os.path.abspath(os.path.join(os.path.dirname(oracle_lib.JAR), *[".."] * 4))
oracle_lib.JAR += os.pathsep + os.path.join(LIBRARIES, "org", "lwjgl", "lwjgl", "lwjgl", "2.9.4-nightly-20150209",
                                            "lwjgl-2.9.4-nightly-20150209.jar")

POS_EPS = 2e-6
UV_EPS = 1e-6
ALL16 = range(16)
# metadata a block can have in a real world, where not all of 0..15
METAS = {
    6: [0, 1, 2, 8, 9, 10], 17: range(3), 18: [0, 1, 2, 8, 9, 10], 23: range(2, 6), 26: [0, 1, 2, 3, 8, 9, 10, 11],
    27: [0, 1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 13], 28: [0, 1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 13],
    29: [0, 1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 13], 33: [0, 1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 13],
    34: [0, 1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 13], 31: range(3), 43: range(4), 44: range(4), 50: range(1, 6),
    53: range(4), 59: range(8), 60: range(9), 61: range(2, 6), 62: range(2, 6), 65: range(2, 6), 66: range(10),
    67: range(4), 69: [1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14], 70: range(2), 72: range(2), 75: range(1, 6),
    76: range(1, 6), 77: [1, 2, 3, 4, 9, 10, 11, 12], 78: range(8), 86: range(4), 91: range(4), 92: range(6),
    96: range(8), 8: ALL16, 9: [0, *range(1, 16)], 10: ALL16, 11: ALL16, 35: ALL16, 51: ALL16, 55: ALL16,
    64: ALL16, 71: ALL16, 81: ALL16, 83: ALL16, 93: ALL16, 94: ALL16,
}
IDS = [i for i in range(1, 97) if i != 36]
# neighbours that change how blocks look, per block
FRIENDS = {
    2: [78, 80], 8: [9, 79, 10], 9: [8, 79], 10: [11], 11: [10], 20: [79], 51: [5, 17, 18, 35, 47, 85, 87],
    54: [54, 1, 1], 55: [55, 55, 93, 94, 76, 69, 20], 79: [8, 9], 85: [85], 90: [90, 49], 43: [44], 44: [43],
}


def metas(block):
    return METAS.get(block, [0])


def cell(rng, block, dark):
    sky = rng.choice([0, 0, 15, 15, rng.randrange(16)]) if not dark else 0
    return "%02x%x%x%x" % (block, rng.choice(list(metas(block))) if block else 0, sky, rng.choice([0, 0, rng.randrange(16)]))


def case(rng, block, meta, mode=0, arg=0):
    friends = FRIENDS.get(block, []) + [block]
    if block == 54:
        friends = [1, 20, 0]
    air, near = rng.random(), rng.random()
    cells = []
    for i in range(343):
        if i == 171:
            cells.append("%02x%x%x%x" % (block, meta, rng.randrange(16), rng.randrange(16)))
            continue
        r = rng.random()
        if r < air:
            b = 0
        elif rng.random() < near:
            b = rng.choice(friends)
        else:
            b = rng.choice([1, 1, 3, *IDS])
        cells.append(cell(rng, b, False))
    if block == 54 and rng.random() < 0.7:  # at most one partner, as in real worlds
        cells[171 + rng.choice([-1, 1, -7, 7])] = "360f0"
    x, z = rng.choice([(rng.randrange(-300, 300), rng.randrange(-300, 300)), (rng.randrange(-90000, 90000), rng.randrange(90000))])
    y = rng.choice([0, 127, rng.randrange(1, 127), rng.randrange(1, 127), rng.randrange(1, 127)])
    fixed = (rng.randrange(2), rng.randrange(2), rng.randrange(2), rng.choice([0, 0, 4, 11]), mode, arg, x, y, z)
    return " ".join(map(str, fixed)) + " " + "".join(cells)


def build(only, rounds):
    cases = []
    for block in only:
        for meta in metas(block):
            for i in range(rounds):
                rng = random.Random(f"{block}/{meta}/{i}")
                cases.append(((block, meta, "world"), case(rng, block, meta)))
            rng = random.Random(f"{block}/{meta}/break")
            cases.append(((block, meta, "break"), case(rng, block, meta, 1, 240 + rng.randrange(10))))
            if block in (29, 33):
                cases.append(((block, meta, "moving"), case(rng, block, meta, 2)))
            if block == 34:
                cases += [((block, meta, "moving"), case(rng, block, meta, 3, arm)) for arm in (0, 1)]
    return cases


def difference(want, got, coordinate):
    pos_eps = POS_EPS + 2 * coordinate * 2**-23
    if want and isinstance(want[0], str):
        return "jar threw " + want[0]
    if len(want) != len(got):
        return f"vertex count {len(want)} vs {len(got)}"
    for i, (w, g) in enumerate(zip(want, got)):
        if any(abs(a - b) > pos_eps for a, b in zip(w[:3], g[:3])):
            return f"position of vertex {i}: {w[:3]} vs {g[:3]}"
        if any(abs(a - b) > UV_EPS for a, b in zip(w[3:5], g[3:5])):
            return f"uv of vertex {i}: {[v * 256 for v in w[3:5]]} vs {[v * 256 for v in g[3:5]]} (texels)"
        if w[5] != g[5]:
            return f"colour of vertex {i}: {w[5]:08x} vs {g[5]:08x}"
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--only")
    ap.add_argument("--rounds", type=int, default=12)
    ap.add_argument("--show", type=int, default=2)
    a = ap.parse_args()
    only = [int(v) for v in a.only.split(",")] if a.only else IDS
    cases = build(only, a.rounds)
    text = "\n".join(line for _, line in cases) + "\n"
    want = run_oracle("BlockRenderOracle", text)
    probe = subprocess.run(["cargo", "run", "--offline", "-q", "-p", "melon-client", "--example", "block_render_probe"],
                           cwd=ROOT, input=text, capture_output=True, text=True, timeout=900)
    if probe.returncode:
        sys.exit("probe failed:\n" + probe.stderr[-3000:])
    got = probe.stdout.splitlines()
    if not len(want) == len(got) == len(cases):
        sys.exit(f"line counts differ: {len(cases)} cases, {len(want)} from the jar, {len(got)} from us")
    failures, vertices, drawn = defaultdict(list), 0, Counter()
    for (key, line), w, g in zip(cases, want, got):
        w = json.loads(w)
        problem = difference(w, json.loads(g), max(abs(int(v)) for v in line.split(" ")[6:9]))
        vertices += len(w)
        drawn[key[0]] += len(w)
        if problem:
            failures[key[0]].append((key, line.split(" ")[:9], problem))
    bad = sum(map(len, failures.values()))
    for block, items in sorted(failures.items()):
        print(f"block {block}: {len(items)} failing")
        for key, head, problem in items[:a.show]:
            print(f"  meta {key[1]} {key[2]} [{' '.join(head)}]: {problem}")
    silent = [b for b in only if not drawn[b] and b not in (63, 68)]
    if silent:
        print("blocks that never drew anything, so nothing was compared:", silent)
    print(f"block render: {len(cases) - bad}/{len(cases)} cases match, {vertices} vertices compared")
    sys.exit(1 if bad or silent else 0)


if __name__ == "__main__":
    main()
