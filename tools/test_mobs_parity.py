"""Mobs, pathfinding and spawning: Melon against the real Beta 1.7.3 jar, tick by tick and bit by bit.

Usage: python tools/test_mobs_parity.py [name filter ...] [-v]
Exits nonzero when any case differs.
"""
import collections, os, pathlib, re, subprocess, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import JAR, OUT, ROOT as ROOT_DIR
from mobs_cases import cases

ROOT = pathlib.Path(ROOT_DIR)
SAVED_BY_ALL = {"AttackTime", "DeathTime", "HurtTime", "Health", "Pos", "Motion", "Rotation", "FallDistance", "Fire", "Air", "OnGround", "id"}


def split(text):
    """Output lines per case."""
    found, lines = {}, []
    for line in text.splitlines():
        if line.startswith("case "):
            lines = found.setdefault(line[5:], [])
        else:
            lines.append(line)
    return found


def own_fields(line):
    """Keep only the save fields that belong to one kind of mob; the rest is tested with saves."""
    line = re.sub(r"(Pos|Motion|Rotation):\[[^\]]*\],?", "", line)
    fields = [f for f in line[line.index("{") + 1:-1].split(",") if f and f.split(":")[0] not in SAVED_BY_ALL]
    return "save true {" + ",".join(fields) + "}"


def difference(beta, ours):
    for n in range(max(len(beta), len(ours))):
        b = beta[n] if n < len(beta) else "<end>"
        o = ours[n] if n < len(ours) else "<end>"
        if b.startswith("save "):
            b = own_fields(b)
        if b != o:
            return n, b, o
    return None


def describe(b, o):
    bw, ow = b.split(), o.split()
    names = ["", "#", "kind", "x", "y", "z", "mx", "my", "mz", "yaw", "pitch"]
    if bw[:1] == ow[:1] == ["e"] and len(bw) == len(ow):
        return "; ".join(f"{names[i] if i < len(names) else ''} {x} / {y}".strip() for i, (x, y) in enumerate(zip(bw, ow)) if x != y)[:400]
    return f"{b[:200]} / {o[:200]}"


def main():
    verbose = "-v" in sys.argv
    wanted = [a for a in sys.argv[1:] if not a.startswith("-")]
    scripts = [c for c in cases() if not wanted or any(re.search(w, c.split("\n", 1)[0][5:]) for w in wanted)]
    os.makedirs(OUT, exist_ok=True)
    sources = [str(ROOT / "tools/oracle/src" / f"{n}.java") for n in ("Det", "DetLoader", "MobsOracle")]
    subprocess.run(["javac", "-nowarn", "-cp", JAR, "-d", OUT, *sources], check=True)
    beta = subprocess.run(["java", "--add-opens", "java.base/java.util=ALL-UNNAMED", "-cp", os.pathsep.join([JAR, OUT]), "DetLoader", "MobsOracle"],
                          input="".join(scripts), capture_output=True, text=True, timeout=1500)
    if beta.returncode:
        sys.exit(f"mobs: oracle failed\n{beta.stderr[-3000:]}")
    beta = split(beta.stdout)

    build = subprocess.run(["cargo", "build", "--release", "-q", "-p", "melon-core", "--example", "mobs_probe"], cwd=ROOT, capture_output=True, text=True, timeout=900)
    if build.returncode:
        sys.exit(f"mobs: probe does not build\n{build.stderr[-3000:]}")
    probe = next((ROOT / "target/release/examples").glob("mobs_probe.exe"), ROOT / "target/release/examples/mobs_probe")

    failed, kinds, lines = [], collections.Counter(), 0
    for script in scripts:
        name = script.split("\n", 1)[0][5:]
        expect = beta.get(name, [])
        lines += len(expect)
        biomes = next((l for l in expect if l.startswith("biomes ")), None)
        if biomes:
            script = script.replace("\nbiomes\n", f"\n{biomes}\n")
        errors = [l for l in expect if l.startswith("ERROR")]
        run = subprocess.run([str(probe)], input=script, capture_output=True, text=True, timeout=300)
        ours = split(run.stdout).get(name, [])
        diff = difference(expect, ours)
        if run.returncode and diff:
            print(f"  {name}: probe crashed: {run.stderr.strip()[-300:]}")
        if errors or diff or run.returncode or not expect:
            failed.append(name)
            kinds[name.split("-")[0]] += 1
            n, b, o = diff or (0, errors[0] if errors else "no output", "")
            tick = next((l.split()[1] for l in reversed(expect[:n + 1]) if l.startswith("t ")), "-")
            print(f"  {name}: tick {tick} line {n}: beta / melon: {describe(b, o)}")
            if verbose:
                print("    beta :", b, "\n    melon:", o)
    print(f"mobs: {len(scripts)} cases, {lines} lines, {len(failed)} differ" + (f" {dict(kinds)}" if failed else ""))
    sys.exit(1 if failed or not scripts else 0)


if __name__ == "__main__":
    main()
