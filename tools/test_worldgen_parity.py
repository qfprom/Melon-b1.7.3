"""Harness: overworld generation, Melon against the real Beta 1.7.3 jar.

Cases:
  random  java.util.Random, including sums that overflow.
  noise   one gradient octave, including y steps that skip whole lattice periods.
  stages  one unpopulated chunk: climate, shape, surface and caves compared one after another.
  world   a set of chunks loaded in a given order through the real chunk cache on one side and Melon's
          live World on the other, populated when Beta would populate them, in the overworld and the
          Sky dimension, with fancy and fast graphics (snow lies on leaves only with fast graphics).
          Block IDs, metadata, height map, sky light, block light, chests and spawners of every loaded
          chunk are compared, including chunks still waiting for neighbours. So are the scheduled
          ticks and the world's random afterwards.
  game    the chunk that game::finished_chunk makes for the old server, against the centre of a 3x3 jar world.

The first differing stage is reported first. Exit code 0 only when every byte matches.
Usage: python tools/test_worldgen_parity.py [--quick] [--world-size N] [--seed EXTRA_FUZZ_SEED]
"""
import argparse, base64, collections, json, os, random, struct, subprocess, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import SCALE, SEED, run_oracle, run_probe

STAGES = ["temps", "hums", "biomes", "snow_temps", "shape", "surface", "caves"]
CHUNK = ["blocks", "meta", "heightmap", "sky", "light"]
END = ["loaded", "rand", "ticks"]
WORLD = ["populated", "blocks", "meta", "heightmap", "sky", "light", "tiles"]
FIXED_SEEDS = [404, 1337, 0, -1, 3365863294776449022, -4172144997902289642]

# Corners of areas that lie in one biome: seed, chunk x, chunk z.
BIOME_AREAS = {
    "Desert": [(404, -600, -96), (99, -600, -300)],
    "Forest": [(1337, -600, -432), (-77, -600, -552)],
    "Plains": [(404, -534, -312), (-77, -534, 588)],
    "Rainforest": [(404, -552, 438), (1337, -600, 60)],
    "Savanna": [(404, -600, -240), (99, -600, -84)],
    "Seasonal Forest": [(404, -600, 6), (-77, -582, -24)],
    "Shrubland": [(1337, -582, 510), (-77, -594, -270)],
    "Swampland": [(404, -510, 282), (1337, -582, 198)],
    "Taiga": [(404, -582, 282), (99, -588, -42)],
    "Tundra": [(1337, -600, -384), (-77, -600, -210)],
}
# Block IDs that only population places, plus the ices, sand and snow. All must appear.
REQUIRED_BLOCKS = [2, 4, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 21, 24, 31, 32, 37, 38, 39, 40, 48, 49, 52, 54, 56, 73, 78, 79, 81, 82, 83, 86]


def square(cx, cz, size):
    return [(cx + x, cz + z) for x in range(size) for z in range(size)]


def overflow_seed():
    """Seed whose first nextLong adds a negative low half to the smallest high half."""
    a, mask = 0x5DEECE66D, 2**48 - 1
    for low in range(65536):
        state = 0x80000000 << 16 | low
        if (state * a + 11 & mask) >> 47:
            return ((state - 11) * pow(a, -1, 2**48) & mask) ^ a


def base_cases(rng):
    """(name, input line, output fields) of the random and noise cases."""
    seeds = [overflow_seed(), 0, -1] + [rng.randrange(-2**63, 2**63) for _ in range(5)]
    cases = [f"random {s} {bound} 200" for s in seeds for bound in (1, 3, 128, 1000, 2**30 + 1, 2**31 - 1)]
    noises = ["5 0 0 0 1 4 1 1 256.25 1 1", "5 0 0 0 2 5 2 1 -256.25 1 1", "7 3 0 -9 5 17 5 684.412 684.412 684.412 1",
              "7 -40 10 77 5 1 5 200 1 200 0.5", "9 12550800 0 -12550824 3 17 3 684.412 2053.236 684.412 0.25"]
    noises += [f"{rng.randrange(2**40)} {rng.randint(-9999, 9999)} 0 {rng.randint(-9999, 9999)} 3 9 3 "
               f"{rng.uniform(.01, 900)} {rng.uniform(.01, 3000)} {rng.uniform(.01, 900)} 0.125" for _ in range(20)]
    return [(c, c, ["longs", "ints"]) for c in cases] + [(f"noise {n}", f"noise {n}", ["values"]) for n in noises]


def make_cases(args):
    rng = random.Random(173 + args.seed)
    seeds = FIXED_SEEDS + [rng.randrange(-2**63, 2**63) for _ in range(2 if args.quick else 6 * SCALE)]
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
        worlds.append((s, 0, 0 if i % 5 == 4 else 1, 1, order))
        worlds.append((s, 1, 1, 1, order))
    if not args.quick:
        for areas in BIOME_AREAS.values():
            for s, cx, cz in areas:
                stages.append((s, cx + 2, cz + 2))
                worlds.append((s, 0, 1, 1, square(cx, cz, 7)))
        for biome in ("Taiga", "Tundra"):
            for s, cx, cz in BIOME_AREAS[biome]:
                worlds.append((s, 0, 1, 0, square(cx, cz, 9)))
        # Large areas for rare features such as dungeons, pumpkins and clay.
        worlds.append((404, 0, 1, 1, square(0, 0, 24)))
        worlds.append((-77, 0, 1, 1, square(-12, -12, 24)))
        worlds.append((99, 1, 1, 0, square(-8, -8, 16)))
    return stages, worlds


def describe(field, beta, melon):
    """Human-readable summary of how one field differs."""
    if field in ("longs", "ints", "values"):
        if field == "values":
            beta, melon = (struct.unpack(f"<{len(base64.b64decode(v)) // 8}d", base64.b64decode(v)) for v in (beta, melon))
        else:
            beta, melon = beta.split(), melon.split()
        i = next(i for i in range(len(beta)) if beta[i] != melon[i])
        return f"{sum(x != y for x, y in zip(beta, melon))}/{len(beta)} differ, first at {i}: beta={beta[i]} melon={melon[i]}"
    if field in ("temps", "hums", "snow_temps"):
        a, b = (struct.unpack("<256d", base64.b64decode(v)) for v in (beta, melon))
        i = next(i for i in range(256) if a[i] != b[i])
        return f"{sum(x != y for x, y in zip(a, b))}/256 differ, first at x={i >> 4} z={i & 15}: beta={a[i]!r} melon={b[i]!r}"
    if field == "biomes":
        a, b = beta.split(","), melon.split(",")
        i = next(i for i in range(256) if a[i] != b[i])
        return f"{sum(x != y for x, y in zip(a, b))}/256 differ, first at x={i >> 4} z={i & 15}: beta={a[i]} melon={b[i]}"
    if field == "ticks":
        a, b = beta.split(","), melon.split(",")
        i = next(i for i in range(max(len(a), len(b))) if a[i:i + 1] != b[i:i + 1])
        return f"beta has {len(a)}, melon {len(b)}, first difference at {i}: beta={a[i:i + 1]} melon={b[i:i + 1]}"
    if field in ("loaded", "populated", "rand"):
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
    p.add_argument("--seed", type=int, default=SEED, help="varies the fuzzed cases")
    args = p.parse_args()

    stages, worlds = make_cases(args)
    lines = [f"stages {s} {cx} {cz}" for s, cx, cz in stages]
    lines += [f"world {s} {dim} {d} {fancy} " + " ".join(f"{x},{z}" for x, z in order) for s, dim, d, fancy, order in worlds]
    labels = [("stage", STAGES, f"seed={s} chunk={cx},{cz}") for s, cx, cz in stages]
    for s, dim, d, fancy, order in worlds:
        name = f"seed={s} dim={dim} drain={d} fancy={fancy}"
        labels += [("world", WORLD, f"{name} chunk={x},{z}") for x, z in order] + [("end", END, name)]
    base = base_cases(random.Random(1 + args.seed))
    lines += [line for _, line, _ in base]
    labels += [("base", fields, name) for name, _, fields in base]
    # The shipped entry point loads each 3x3 in this order. It keeps chunks between requests, so areas
    # that share chunks would legitimately depend on earlier requests: keep only separate ones.
    game = []
    for s, cx, cz in stages:
        if all(s != t or max(abs(cx - x), abs(cz - z)) > 3 for t, x, z in game):
            game.append((s, cx, cz))
    labels += [("game", CHUNK, f"seed={s} chunk={x},{z}") for s, x, z in game]
    oracle_text = "\n".join(lines + [f"world {s} 0 1 1 " + " ".join(f"{a},{b}" for a, b in square(x - 1, z - 1, 3)) for s, x, z in game]) + "\n"
    probe_text = "\n".join(lines + [f"game {s} {x} {z}" for s, x, z in game]) + "\n"
    try:
        beta = [json.loads(l) for l in run_oracle("WorldgenOracle", oracle_text)]
        first = len(labels) - len(game)
        beta = beta[:first] + beta[first + 4::10]  # centre of each 3x3
        melon = [json.loads(l) for l in run_probe("worldgen_probe", [], probe_text)]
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
            failures.append(({"base": 0, "stage": 1 + fields.index(wrong[0])}.get(kind, 100), f"{label} {wrong[0]}: {describe(wrong[0], b[wrong[0]], m[wrong[0]])}"
                             + (f" (also {', '.join(wrong[1:])})" if wrong[1:] else "")))

    chunks = [b for (kind, _, _), b in zip(labels, beta) if kind == "world"]
    ends = [b for (kind, _, _), b in zip(labels, beta) if kind == "end"]
    populated = sum(c["populated"] for c in chunks)
    tiles = [t for c in chunks for t in c["tiles"]]
    seen = set()
    woods = set()
    for c in chunks:
        blocks, meta = base64.b64decode(c["blocks"]), base64.b64decode(c["meta"])
        seen.update(blocks)
        woods.update(meta[i >> 1] >> (i & 1) * 4 & 3 for i, b in enumerate(blocks) if b == 17)
    uncovered = [] if args.quick else [b for b in REQUIRED_BLOCKS if b not in seen]
    print(f"worldgen: {'FAIL' if failures or uncovered else 'PASS'}, {len(failures)} of {len(labels)} cases differ "
          f"({len(base)} random and noise, {len(stages)} staged, {len(game)} shipped, {len(chunks)} in {len(worlds)} worlds ({sum(w[1] for w in worlds)} of them Sky, {sum(not w[3] for w in worlds)} with fast graphics), {populated} populated)")
    print(f"  coverage: {len(set(w[0] for w in worlds))} seeds, {sum(' spawner' in t for t in tiles)} spawners, "
          f"{sum(' chest' in t for t in tiles)} chests, "
          f"{sum(len(e['ticks'].split(',')) for e in ends)} scheduled ticks, "
          f"wood types {sorted(woods)}, block IDs {sorted(seen)}")
    biomes = collections.Counter(n for b in beta[:len(stages)] for n in b["biomes"].split(","))
    print(f"  biomes in staged columns: {dict(biomes)}")
    if uncovered:
        print(f"  the cases no longer produce block IDs {uncovered}")
    if failures:
        print(f"  mismatches by field: {dict(per_field)}")
    for _, line in sorted(failures)[:25]:
        print("  " + line)
    return 1 if failures or uncovered else 0


if __name__ == "__main__":
    sys.exit(main())
