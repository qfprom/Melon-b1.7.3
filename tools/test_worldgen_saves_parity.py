#!/usr/bin/env python
"""Harness: the land of real saved worlds, against the jar's and Melon's land for the same seeds.

    python tools/test_worldgen_saves_parity.py SAVES_DIR [world name regex]

SAVES_DIR is a copy: work on one under .local/, never on the folder the game uses, and never commit it.

A saved world has been played in, so it differs from new land for good reasons. The jar decides which chunks
are untouched: those it makes again exactly as saved, in one of several load orders (the real order is not
recorded). Melon must make every chunk exactly as the jar does in each order, touched or not. The rest of the
report says what kinds of cells differ in the other chunks.

Exit 0 only when Melon and the jar agree on every chunk in every order.
"""
import base64, collections, glob, gzip, json, os, re, struct, subprocess, sys, zlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from oracle_lib import JAR, OUT, ROOT, compile_oracles

FIELDS = ("blocks", "meta", "heightmap", "sky", "light", "tiles", "populated")
AIR, STONE, WATERS, LAVAS, LEAVES = 0, 1, (8, 9, 79), (10, 11), 18
PLANTS = (6, 18, 31, 32, 37, 38, 39, 40, 59, 78, 81, 83)


def nbt(data):
    """The unnamed value of an NBT file, as dicts and lists."""
    at = 0

    def take(fmt):
        nonlocal at
        size = struct.calcsize(fmt)
        value = struct.unpack_from(fmt, data, at)[0]
        at += size
        return value

    def raw(size):
        nonlocal at
        at += size
        return data[at - size:at]

    def value(kind):
        if kind in (1, 2, 3, 4, 5, 6):
            return take(" >b >h >i >q >f >d".split()[kind - 1])
        if kind == 7:
            return raw(take(">i"))
        if kind == 8:
            return raw(take(">H")).decode()
        if kind == 9:
            inner = take(">b")
            return [value(inner) for _ in range(take(">i"))]
        out = {}
        while (inner := take(">b")) != 0:
            name = raw(take(">H")).decode()
            out[name] = value(inner)
        return out

    kind = take(">b")
    raw(take(">H"))
    return value(kind)


def saved_chunks(world):
    out = {}
    for path in glob.glob(os.path.join(glob.escape(world), "region", "*.mcr")):
        data = open(path, "rb").read()
        for n in range(1024):
            place = struct.unpack_from(">I", data, n * 4)[0]
            if place == 0:
                continue
            start = (place >> 8) * 4096
            size, packing = struct.unpack_from(">IB", data, start)
            body = data[start + 5:start + 4 + size]
            level = nbt(gzip.decompress(body) if packing == 1 else zlib.decompress(body))["Level"]
            out[level["xPos"], level["zPos"]] = level
    return out


def land(command, case):
    """The chunks one side makes, in the order asked for, then the end of the world. Too much to keep in the cache."""
    run = subprocess.run(command, cwd=ROOT, input=case, capture_output=True, text=True, timeout=600)
    if run.returncode:
        sys.exit(f"worldgen-saves: {command[0]} exited with {run.returncode}\n{run.stderr[-2000:]}")
    out = [json.loads(line) for line in run.stdout.splitlines() if line.startswith("{")]
    for chunk in out[:-1]:
        chunk["tiles"].sort()
    return out


def orders(chunks, spawn):
    """Ways the chunks may have been loaded. A world starts with a square around its spawn, row by row."""
    sx, sz = spawn
    first = [(sx + x, sz + z) for x in range(-8, 9) for z in range(-8, 9)]
    rest = set(chunks) - set(first)
    near = sorted(rest, key=lambda c: ((c[0] - sx) ** 2 + (c[1] - sz) ** 2, c))
    yield "nearest first", first + near
    yield "rows", first + sorted(rest)
    yield "rows backwards", first + sorted(rest, reverse=True)
    yield "columns", first + sorted(rest, key=lambda c: (c[1], c[0]))


def kind(old, new):
    """What may have turned a new cell into the saved one."""
    if old == new:
        return "metadata only"
    if {old, new} <= {2, 3}:
        return "grass spread or died"
    if old in WATERS + LAVAS + (AIR,) and new in WATERS + LAVAS + (AIR,):
        return "fluid moved, froze or thawed"
    if old in PLANTS + (AIR,) and new in PLANTS + (AIR,):
        return "plant, leaf or snow came or went"
    return "block added" if old == AIR else "block removed" if new == AIR else "block replaced"


def compare(name, world):
    level = nbt(gzip.decompress(open(os.path.join(world, "level.dat"), "rb").read()))["Data"]
    seed, spawn = level["RandomSeed"], (level["SpawnX"] >> 4, level["SpawnZ"] >> 4)
    saved = saved_chunks(world)
    if not saved:
        print(f"{name}: no chunks")
        return 0
    wrong, exact, best, seen = 0, set(), {}, 0
    for title, order in orders(saved, spawn):
        case = f"world {seed} 0 1 1 " + " ".join(f"{x},{z}" for x, z in order) + "\n"
        beta = land(["java", "-Xmx1500m", "-cp", JAR + os.pathsep + OUT, "WorldgenOracle"], case)
        melon = land(["cargo", "run", "--release", "-q", "-p", "melon-core", "--example", "worldgen_probe"], case)
        if len(beta) != len(order) + 1 or len(melon) != len(beta):
            sys.exit(f"worldgen-saves: {name}: {len(beta)} and {len(melon)} results for {len(order)} chunks")
        bad = [(b["cx"], b["cz"], [f for f in FIELDS if b[f] != m[f]]) for b, m in zip(beta[:-1], melon) if any(b[f] != m[f] for f in FIELDS)]
        wrong += len(bad) + (beta[-1] != melon[-1])
        seen += len(order)
        for x, z, fields in bad[:5]:
            print(f"  DIFF {name}, {title}, chunk {x},{z}: {fields}")
        for b in beta[:-1]:
            at = (b["cx"], b["cz"])
            if at not in saved:
                continue
            s = saved[at]
            blocks, meta = base64.b64decode(b["blocks"]), base64.b64decode(b["meta"])
            if (s["Blocks"], s["Data"]) == (blocks, meta) and s["TerrainPopulated"] == b["populated"]:
                exact.add(at)
                continue
            data = s["Data"]
            cells = [(blocks[n], s["Blocks"][n]) for n in range(32768)
                     if blocks[n] != s["Blocks"][n] or (meta[n >> 1] ^ data[n >> 1]) >> (n % 2 * 4) & 15]
            if at not in best or len(cells) < len(best[at]):
                best[at] = cells
    touched = {at: cells for at, cells in best.items() if at not in exact}
    sizes = sorted(len(c) for c in touched.values())
    kinds = collections.Counter(kind(old, new) for cells in touched.values() for old, new in cells)
    print(f"{name}: {len(saved)} saved chunks, Melon differs from the jar in {wrong} of {seen}")
    print(f"  untouched: {len(exact)} saved chunks come out exactly as saved")
    if touched:
        print(f"  changed: {len(touched)}, {sum(sizes)} cells of {len(touched) * 32768}, median {sizes[len(sizes) // 2]} per chunk, most {sizes[-1]}")
        for what, count in kinds.most_common():
            print(f"    {count:7} {what}")
    return wrong


def main():
    if len(sys.argv) < 2 or not os.path.isdir(sys.argv[1]):
        sys.exit(__doc__)
    pattern = sys.argv[2] if len(sys.argv) > 2 else ""
    worlds = [w for w in sorted(glob.glob(os.path.join(sys.argv[1], "*"))) if os.path.exists(os.path.join(w, "level.dat")) and re.search(pattern, os.path.basename(w))]
    if not worlds:
        sys.exit("worldgen-saves: no worlds there")
    compile_oracles()
    wrong = sum(compare(os.path.basename(w), w) for w in worlds)
    print(f"worldgen-saves: {'FAIL' if wrong else 'PASS'}, {len(worlds)} worlds, {wrong} differences between Melon and the jar")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
