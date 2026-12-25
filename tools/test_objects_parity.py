"""Non-living entities and explosions: our code against the real jar, bit for bit.

Runs random scenes in both and compares, after every tick, each entity's position, motion, angles, timers and
riders, all sounds and particles in order, and all changed blocks. Exits nonzero on any difference.

usage: python tools/test_objects_parity.py [kind ...] [--cases N] [--seed S] [--show N]
"""
import argparse, hashlib, json, os, random, struct, subprocess, sys

import oracle_lib as lib
from player_harness import LWJGL
from objects_cases import ALL, Scene
from using_cases import USING

ALL = {**ALL, **USING}

SOURCES = ("ObjectsOracle", "UsingOracle", "DetLoader", "Det")
FIELDS = ["ref", "dead", "x", "y", "z", "motion_x", "motion_y", "motion_z", "yaw", "pitch", "on_ground", "collided_h",
          "fire", "fall_distance", "vehicle", "rider"]


def run_oracle(text):
    """The oracle through DetLoader, which pins down Beta's unseeded random numbers. Cached by input and source."""
    h = hashlib.sha256(text.encode())
    for name in SOURCES:
        h.update(open(os.path.join(lib.ROOT, "tools", "oracle", "src", name + ".java"), "rb").read())
    cached = os.path.join(lib.CACHE, f"objects-{h.hexdigest()[:20]}.txt")
    if not os.path.exists(cached):
        sources = [os.path.join(lib.ROOT, "tools", "oracle", "src", n + ".java") for n in SOURCES]
        subprocess.run(["javac", "-nowarn", "-cp", lib.JAR, "-d", lib.OUT, *sources], check=True, timeout=120)
        r = subprocess.run(["java", "--add-opens", "java.base/java.util=ALL-UNNAMED", "-Dstrict=true", "-cp", os.pathsep.join([lib.JAR, LWJGL, lib.OUT]), "DetLoader", "ObjectsOracle"],
                           input=text, capture_output=True, text=True, timeout=900)
        if r.returncode:
            sys.exit("oracle failed:\n" + r.stderr[-3000:])
        os.makedirs(lib.CACHE, exist_ok=True)
        open(cached, "w").write(r.stdout)
    return [l for l in open(cached).read().splitlines() if l.startswith("{")]


def run_ours(text):
    build = ["cargo", "build", "--release", "-q", "-p", "melon-core", "--example", "objects_probe"]
    subprocess.run(build, cwd=lib.ROOT, check=True, timeout=900, stderr=subprocess.DEVNULL)
    target = os.environ.get("CARGO_TARGET_DIR", os.path.join(lib.ROOT, "target"))
    r = subprocess.run([os.path.join(target, "release", "examples", "objects_probe")],
                       input=text, capture_output=True, text=True, timeout=900)
    if r.returncode:
        print("our probe crashed:\n" + r.stderr[-3000:])
    return [l for l in r.stdout.splitlines() if l.startswith("{")], r.returncode


def value(v):
    if isinstance(v, str):
        try:
            if v.startswith("f"):
                return struct.unpack(">f", bytes.fromhex(v[1:].zfill(8)))[0]
            return struct.unpack(">d", bytes.fromhex(v.zfill(16)))[0]
        except (ValueError, struct.error):
            pass
    return v


def explain(want, got):
    """The first differences between two reports, in words."""
    out = []
    if "painting" in want:
        return [f"painting: jar {want}, ours {got}"]
    for key in want:
        a, b = want[key], got.get(key)
        if a == b:
            continue
        if key == "particles" and len(a) > 2:
            for i, (x, y) in enumerate(zip(a[2:], b[2:])):
                if x != y:
                    out.append(f"particle {i}: jar {[value(v) for v in x]}\n{'':12}ours {[value(v) for v in y]}")
                    break
            continue
        if key == "me" and a and b:
            out += [f"player's {k}: jar {a[k]}\n{'':12}ours {b[k]}" for k in a if a[k] != b[k]]
            continue
        if key != "ents":
            out.append(f"{key}: jar {str(a)[:300]}\n{'':12}ours {str(b)[:300]}")
            continue
        if len(a) != len(b):
            out.append(f"entity count: jar {[e[0] for e in a]}, ours {[e[0] for e in b]}")
        for i, (x, y) in enumerate(zip(a, b)):
            if x == y:
                continue
            names = [f"data{n}" for n in range(len(x) - len(FIELDS))] + FIELDS
            diffs = [f"{n} {value(p)!r} != {value(q)!r}" for n, p, q in zip(names, x, y) if p != q]
            out.append(f"entity {i} ({x[0]}): " + ", ".join(diffs))
    return out


def same(want, got):
    if want == got:
        return True
    w, g = json.loads(want), json.loads(got)
    # When no picture fits, Beta leaves a half-made painting behind that never enters the world.
    return "painting" in w and w["ok"] is False and g.get("ok") is False


def main():
    p = argparse.ArgumentParser()
    p.add_argument("kinds", nargs="*")
    p.add_argument("--cases", type=int, default=12, help="scenes per kind")
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--show", type=int, default=2, help="differences to print per kind")
    p.add_argument("--particles", action="store_true", help="list every particle instead of comparing hashes")
    a = p.parse_args()
    unknown = set(a.kinds) - set(ALL)
    if unknown:
        sys.exit(f"unknown kinds {sorted(unknown)}; there are {', '.join(ALL)}")

    bad = 0
    for kind in a.kinds or ALL:
        lines, ticks = [], 0
        for n in range(a.cases):
            r = random.Random(f"{kind} {n} {a.seed}")
            s = Scene(r, random.Random(f"where {kind} {n} {a.seed}"))
            ALL[kind](s)
            ticks += s.ticks
            lines += [f"case {kind}-{n} {r.getrandbits(40)}"] + ["particles"] * a.particles + s.lines
        text = "\n".join(lines) + "\n"
        want, (got, crash) = run_oracle(text), run_ours(text)
        failed, shown = set(), 0
        by_case = {}
        for l in want:
            by_case.setdefault(json.loads(l)["case"], ([], []))[0].append(l)
        for l in got:
            by_case.setdefault(json.loads(l)["case"], ([], []))[1].append(l)
        for name, (w, g) in by_case.items():
            first = next((i for i, (x, y) in enumerate(zip(w, g)) if not same(x, y)), None)
            if first is None and len(w) == len(g):
                continue
            failed.add(name)
            if shown < a.show:
                shown += 1
                if first is None:
                    print(f"  {name}: {len(w)} reports from the jar, {len(g)} from us")
                else:
                    print(f"  {name}, report {first}:")
                    for d in explain(json.loads(w[first]), json.loads(g[first]))[:6]:
                        print("    " + d)
        ok = not failed and not crash and len(by_case) == a.cases
        print(f"{'PASS' if ok else 'FAIL'} {kind}: {a.cases - len(failed)}/{a.cases} scenes identical, {ticks} ticks, {len(want)} reports")
        bad += not ok
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
