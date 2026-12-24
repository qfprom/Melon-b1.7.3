"""Harness: Beta 1.7.3 dimensions vs crates/core/src/dimension, on identical inputs.

Compares, byte for byte or bit for bit: Nether chunks before and after populate (with metadata, height map,
scheduled ticks and the state of the world's generator), portal ignition and breaking, the teleporter's search
and creation on fuzzed terrain, the client's own dimension switch, time in portal, compass and clock needles,
portal block effects, bed explosions, colours, brightness tables and block classes. Sky terrain is compared before populate here,
and after it in test_worldgen_parity.py.

Not covered: light. The oracle's light queue is not drained, so mushrooms always see light 0.

Exit 0 only when every case ran and matched.
Usage: python tools/test_dimension_parity.py [--quick] [--only KIND]
"""
import argparse, glob, json, os, random, subprocess, sys
from collections import defaultdict

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "tools"))
from oracle_lib import JAR, SCALE, SEED, rng

OUT = os.path.join(ROOT, ".local", "dim-oracle")
SEEDS = [0, 1, -8274619234, 1234567890123456789, -9223372036854775808]


def cases(quick):
    r = rng(173)
    scale = lambda n: max(4, n // 10) if quick else n * SCALE
    seeds = SEEDS if not SEED else [r.randrange(-2**63, 2**63) for _ in SEEDS]
    out = ["tables", "materials"]
    for seed in seeds:
        near = [(x, z) for x in range(-3, 4) for z in range(-3, 4)]
        far = [(r.randint(-2000, 2000), r.randint(-2000, 2000)) for _ in range(12 * SCALE)]
        edge = [(1874999, -1874999), (-1875000, 1875000), (-134217728, 134217727)]
        for x, z in (near + far + edge)[:: 8 if quick else 1]:
            out.append(f"raw -1 {seed} {x} {z}")
        for _ in range(scale(20)):
            out.append(f"raw 1 {seed} {r.randint(-300, 300)} {r.randint(-300, 300)}")
        # Whole areas in different load orders. Populate depends on the order.
        n = 3 if quick else 8
        for order in range(1 if quick else 3 * SCALE):
            ox, oz = [(-4, -4), (r.randint(-900, 900), r.randint(-900, 900)), (r.randint(-900, 900), -4)][order % 3]
            area = [(ox + x, oz + z) for x in range(n) for z in range(n)]
            if order:
                r.shuffle(area)
            out.append(f"pop {seed} {r.randint(-9999, 9999)} " + " ".join(f"{x} {z}" for x, z in area))
    for kind, n in [("ignite", 3000), ("broken", 3000), ("travel", 200), ("switch", 60), ("timer", 60),
                    ("needle", 60), ("bed", 80), ("effects", 200)]:
        out += [f"{kind} {SEED * 100000 + i}" for i in range(scale(n))]
    for _ in range(scale(3000)):
        wet = r.random() < 0.5
        rain, thunder = (round(r.random(), 3), round(r.random(), 3)) if wet else (0, 0)
        time = r.choice([r.randint(0, 23999), r.randint(0, 10**9), 0, 6000, 12000, 13000, 18000, 23999])
        out.append(f"sky {r.choice([-1, 0, 0, 1])} {time} {round(r.random(), 3)} {rain} {thunder} "
                   f"{round(r.uniform(-1, 2), 3)} {r.choice([0, 0, 1, 2])}")
    return out


def classpath():
    libs = os.path.join(JAR.split("libraries")[0], "libraries")
    lwjgl = [j for j in glob.glob(os.path.join(libs, "org", "lwjgl", "**", "*.jar"), recursive=True) if "natives" not in j]
    return os.pathsep.join([JAR, OUT] + lwjgl)


def build(cmd, timeout):
    p = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, timeout=timeout)
    if p.returncode:
        sys.exit(f"{cmd[0]} failed\n{p.stderr[-3000:]}")


def run(cmd, lines, timeout):
    p = subprocess.run(cmd, cwd=ROOT, input="\n".join(lines) + "\n", capture_output=True, text=True, timeout=timeout)
    out = [json.loads(l) for l in p.stdout.splitlines() if l.startswith("{")]
    if p.returncode or len(out) != len(lines):
        sys.exit(f"{cmd[0]} exit {p.returncode}: {len(out)} of {len(lines)} answers\n{p.stderr[-3000:]}")
    return out


def unpack(s):
    return [int(v) for run in s.split(",") if run for v, n in [run.split("*")] for _ in range(int(n))]


def difference(a, b, path=""):
    """First place where two answers differ."""
    if type(a) is type(b) and isinstance(a, dict):
        for k in sorted(set(a) | set(b)):
            if a.get(k) != b.get(k):
                return difference(a.get(k), b.get(k), f"{path}.{k}")
    if type(a) is type(b) and isinstance(a, list):
        if len(a) != len(b):
            return f"{path}: length {len(a)} vs {len(b)}"
        for i, (x, y) in enumerate(zip(a, b)):
            if x != y:
                return difference(x, y, f"{path}[{i}]")
    if isinstance(a, str) and isinstance(b, str) and "*" in a and "*" in b:
        x, y = unpack(a), unpack(b)
        bad = [i for i, (p, q) in enumerate(zip(x, y)) if p != q]
        if bad:
            i = bad[0]
            return f"{path}: {len(bad)} of {len(x)} differ, first at {i}: beta {x[i]} ours {y[i]}"
    return f"{path}: beta {str(a)[:80]} ours {str(b)[:80]}"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--quick", action="store_true")
    ap.add_argument("--only")
    args = ap.parse_args()
    todo = [c for c in cases(args.quick) if not args.only or c.split()[0] == args.only]
    if not todo:
        sys.exit("no cases")

    os.makedirs(OUT, exist_ok=True)
    src = os.path.join(ROOT, "tools", "oracle", "src", "DimensionOracle.java")
    build(["javac", "-nowarn", "-cp", JAR, "-d", OUT, src], 120)
    build(["cargo", "build", "-q", "--release", "-p", "melon-core", "--example", "dimension_probe"], 900)

    beta = run(["java", "-Xmx3g", "-cp", classpath(), "DimensionOracle"], todo, 1500)
    asked = list(todo)
    for i, b in enumerate(beta):
        if b["case"] == "materials" and "ids" in b:
            asked[i] = "materials " + " ".join(str(row[0]) for row in b["ids"])
    target = os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target"))
    ours = run([os.path.join(target, "release", "examples", "dimension_probe" + (".exe" if os.name == "nt" else ""))], asked, 600)

    total, bad = defaultdict(int), defaultdict(list)
    for b, o in zip(beta, ours):
        kind = " ".join(b["case"].split()[:2 if b["case"].startswith("raw") else 1])
        total[kind] += 1
        # An oracle error is a failure too: nothing was compared.
        if "error" in b or b != o:
            bad[kind].append(f"{b['case'][:70]}: " + (f"oracle error {b['error']}" if "error" in b else difference(b, o)))
    for kind in total:
        print(f"{kind}: {total[kind]} cases, {len(bad[kind])} mismatches")
        for line in bad[kind][:8]:
            print("  " + line)
    failed = sum(map(len, bad.values()))
    print(f"dimension: {sum(total.values())} cases, {failed} mismatches")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
