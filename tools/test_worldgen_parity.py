"""Harness: overworld generation, Melon against the real Beta 1.7.3 jar.

Two kinds of cases run on both sides:
  stages  one unpopulated chunk: climate, shape, surface and caves compared one after another.
  world   a set of chunks loaded in a given order through the real chunk cache, populated when Beta
          would populate them. Block IDs, metadata, height map, sky light, block light, chests and
          spawners of every loaded chunk are compared, including chunks still waiting for neighbours.

The first differing stage is reported first. Exit code 0 only when every byte matches.
Usage: python tools/test_worldgen_parity.py [--quick] [--world-size N] [--seed EXTRA_FUZZ_SEED]
"""
import argparse, base64, collections, json, os, random, struct, subprocess, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

STAGES = ["temps", "hums", "biomes", "snow_temps", "shape", "surface", "caves"]
WORLD = ["loaded", "populated", "blocks", "meta", "heightmap", "sky", "light", "tiles"]
FIXED_SEEDS = [404, 1337, 0, -1, 3365863294776449022, -4172144997902289642]


def square(cx, cz, size):
    return [(cx + x, cz + z) for x in range(size) for z in range(size)]


def make_cases(args):
    rng = random.Random(173 + args.seed)
    seeds = FIXED_SEEDS + [rng.randrange(-2**63, 2**63) for _ in range(2 if args.quick else 6)]
    stages = [(s, cx, cz) for s in seeds for cx, cz in [(0, 0), (-1, -1)]]
    for s in seeds:
        for reach in (40, 4000, 500000):
            stages.append((s, rng.randint(-reach, reach), rng.randint(-reach, reach)))
    worlds = []
    for i, s in enumerate(seeds):
        reach = [0, 60, 2000][i % 3]
        half = args.world_size // 2
        order = square(rng.randint(-reach, reach) - half, rng.randint(-reach, reach) - half, args.world_size)
        if i % 4 == 1:
            rng.shuffle(order)
        elif i % 4 == 3:
            order.reverse()
        worlds.append((s, 0 if i % 5 == 4 else 1, order))
    return stages, worlds


def describe(field, beta, melon):
    """Human-readable summary of how one field differs."""
    if field in ("temps", "hums", "snow_temps"):
        a, b = (struct.unpack("<256d", base64.b64decode(v)) for v in (beta, melon))
        i = next(i for i in range(256) if a[i] != b[i])
        return f"{sum(x != y for x, y in zip(a, b))}/256 differ, first at x={i >> 4} z={i & 15}: beta={a[i]!r} melon={b[i]!r}"
    if field == "biomes":
        a, b = beta.split(","), melon.split(",")
        i = next(i for i in range(256) if a[i] != b[i])
        return f"{sum(x != y for x, y in zip(a, b))}/256 differ, first at x={i >> 4} z={i & 15}: beta={a[i]} melon={b[i]}"
    if field in ("loaded", "populated"):
        return f"beta={beta} melon={melon}"
    if field == "tiles":
        return f"only beta={sorted(set(beta) - set(melon))} only melon={sorted(set(melon) - set(beta))}"
    a, b = base64.b64decode(beta), base64.b64decode(melon)
    if len(a) != len(b):
        return f"length beta={len(a)} melon={len(b)}"
    if len(a) == 16384:
        a, b = (bytes(n for v in d for n in (v & 15, v >> 4)) for d in (a, b))
    bad = [i for i in range(len(a)) if a[i] != b[i]]
    i = bad[0]
    where = f"x={i & 15} z={i >> 4}" if len(a) == 256 else f"x={i >> 11} y={i & 127} z={i >> 7 & 15}"
    common = collections.Counter((a[i], b[i]) for i in bad).most_common(6)
    pairs = " ".join(f"{x}->{y}:{n}" for (x, y), n in common)
    return f"{len(bad)}/{len(a)} differ, first at {where}: beta={a[i]} melon={b[i]}; beta->melon {pairs}"


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--quick", action="store_true", help="fewer seeds")
    p.add_argument("--world-size", type=int, default=6, help="side of each loaded square, in chunks")
    p.add_argument("--seed", type=int, default=0, help="varies the fuzzed cases")
    args = p.parse_args()

    stages, worlds = make_cases(args)
    lines = [f"stages {s} {cx} {cz}" for s, cx, cz in stages]
    lines += [f"world {s} {d} " + " ".join(f"{x},{z}" for x, z in order) for s, d, order in worlds]
    labels = [("stage", STAGES, f"seed={s} chunk={cx},{cz}") for s, cx, cz in stages]
    labels += [("world", WORLD, f"seed={s} drain={d} chunk={x},{z}") for s, d, order in worlds for x, z in order]
    text = "\n".join(lines) + "\n"
    try:
        beta = [json.loads(l) for l in run_oracle("WorldgenOracle", text)]
        melon = [json.loads(l) for l in run_probe("worldgen_probe", [], text)]
    except subprocess.CalledProcessError as e:
        print(f"worldgen: FAIL, {e.cmd[0]} exited with {e.returncode}\n{(e.stderr or '')[-3000:]}")
        return 1
    if len(beta) != len(labels) or len(melon) != len(labels):
        print(f"worldgen: FAIL, expected {len(labels)} results, got beta={len(beta)} melon={len(melon)}")
        return 1

    failures = []
    per_field = collections.Counter()
    for (kind, fields, label), b, m in zip(labels, beta, melon):
        wrong = [f for f in fields if (sorted(b[f]) != sorted(m[f]) if f == "tiles" else b[f] != m[f])]
        per_field.update(f"{kind}:{f}" for f in wrong)
        if wrong:
            failures.append((fields.index(wrong[0]) if kind == "stage" else 100, f"{label} {wrong[0]}: {describe(wrong[0], b[wrong[0]], m[wrong[0]])}"
                             + (f" (also {', '.join(wrong[1:])})" if wrong[1:] else "")))

    chunks = beta[len(stages):]
    populated = sum(c["populated"] for c in chunks)
    tiles = [t for c in chunks for t in c["tiles"]]
    seen = set()
    for c in chunks:
        seen.update(base64.b64decode(c["blocks"]))
    print(f"worldgen: {'FAIL' if failures else 'PASS'}, {len(failures)} of {len(labels)} chunks differ "
          f"({len(stages)} staged, {len(chunks)} in {len(worlds)} worlds, {populated} populated)")
    print(f"  coverage: {len(set(s for s, _, _ in worlds))} seeds, {sum(' spawner' in t for t in tiles)} spawners, "
          f"{sum(' chest' in t for t in tiles)} chests, block IDs {sorted(seen)}")
    biomes = collections.Counter(n for b in beta[:len(stages)] for n in b["biomes"].split(","))
    print(f"  biomes in staged columns: {dict(biomes)}")
    if failures:
        print(f"  mismatches by field: {dict(per_field)}")
    for _, line in sorted(failures)[:25]:
        print("  " + line)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
