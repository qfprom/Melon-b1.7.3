"""Mobs, pathfinding and spawning: Melon against the real Beta 1.7.3 jar, tick by tick and bit by bit.

Usage: python tools/test_mobs_parity.py [name filter ...] [-v] [--shrink]
--shrink cuts the first four failing cases down. MELON_SEED and MELON_SCALE choose other and more cases.
Exits nonzero when any case differs.
"""
import collections, os, pathlib, re, subprocess, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import JAR, OUT, ROOT as ROOT_DIR
from mobs_cases import cases

ROOT = pathlib.Path(ROOT_DIR)


def split(text):
    """Output lines per case."""
    found, lines = {}, []
    for line in text.splitlines():
        if line.startswith("case "):
            lines = found.setdefault(line[5:], [])
        else:
            lines.append(line)
    return found


def difference(beta, ours):
    for n in range(max(len(beta), len(ours))):
        b = beta[n] if n < len(beta) else "<end>"
        o = ours[n] if n < len(ours) else "<end>"
        if b != o:
            return n, b, o
    return None


def describe(b, o):
    bw, ow = b.split(), o.split()
    names = ["", "#", "kind", "x", "y", "z", "mx", "my", "mz", "yaw", "pitch"]
    if bw[:1] == ow[:1] == ["e"] and len(bw) == len(ow):
        return "; ".join(f"{names[i] if i < len(names) else ''} {x} / {y}".strip() for i, (x, y) in enumerate(zip(bw, ow)) if x != y)[:400]
    return f"{b[:200]} / {o[:200]}"


def oracle(scripts):
    run = subprocess.run(["java", "-Xmx1g", "--add-opens", "java.base/java.util=ALL-UNNAMED", "-cp", os.pathsep.join([JAR, OUT]), "DetLoader", "MobsOracle"],
                         input="".join(scripts), capture_output=True, text=True, timeout=1500)
    if run.returncode:
        sys.exit(f"mobs: oracle failed\n{run.stderr[-3000:]}")
    return split(run.stdout)


def probe(script):
    exe = next((ROOT / "target/release/examples").glob("mobs_probe.exe"), ROOT / "target/release/examples/mobs_probe")
    run = subprocess.run([str(exe)], input=script, capture_output=True, text=True, timeout=300)
    return split(run.stdout).get(script.split("\n", 1)[0][5:], []), run


def shrink(script):
    """Remove commands while both sides still run and still differ, and print what is left."""
    head, *lines = script.strip().split("\n")
    def fails(tries):
        texts = ["\n".join([f"case try{n}", *t]) + "\n" for n, t in enumerate(tries)]
        beta, found = oracle(texts), []
        for n, text in enumerate(texts):
            expect, (ours, run) = beta.get(f"try{n}", []), probe(text)
            sound = expect and not any(l.startswith("ERROR") for l in expect) and not run.returncode
            found.append(difference(expect, ours) if sound else None)
        return found
    fixed = ("world", "go")
    size = max(1, len(lines) // 2)
    while True:
        tries = []
        for i in range(0, len(lines), size):
            shorter = [l for k, l in enumerate(lines) if not i <= k < i + size or l.startswith(fixed)]
            if len(shorter) < len(lines):
                tries.append(shorter)
        for i, l in enumerate(lines):  # shorter waits
            if size == 1 and l.startswith("tick ") and int(l[5:]) > 1:
                tries += [lines[:i] + [f"tick {n}"] + lines[i + 1:] for n in {int(l[5:]) // 2, int(l[5:]) - 1}]
        hit = next((t for start in range(0, len(tries), 16) for t, f in zip(tries[start:], fails(tries[start:start + 16])) if f), None)
        if hit:
            lines = hit
        elif size == 1:
            break
        else:
            size //= 2
    n, b, o = fails([lines])[0] if lines else (0, "", "")
    print("smallest failing script of", head[5:])
    print("\n".join("    " + l for l in lines))
    print(f"  line {n}: beta / melon: {describe(b, o)}")


def main():
    verbose = "-v" in sys.argv
    wanted = [a for a in sys.argv[1:] if not a.startswith("-")]
    scripts = [c for c in cases() if not wanted or any(re.search(w, c.split("\n", 1)[0][5:]) for w in wanted)]
    os.makedirs(OUT, exist_ok=True)
    sources = [str(ROOT / "tools/oracle/src" / f"{n}.java") for n in ("Det", "DetLoader", "MobsOracle")]
    subprocess.run(["javac", "-nowarn", "-cp", JAR, "-d", OUT, *sources], check=True)
    beta = oracle(scripts)

    build = subprocess.run(["cargo", "build", "--release", "-q", "-p", "melon-core", "--example", "mobs_probe"], cwd=ROOT, capture_output=True, text=True, timeout=900)
    if build.returncode:
        sys.exit(f"mobs: probe does not build\n{build.stderr[-3000:]}")

    failed, kinds, lines = [], collections.Counter(), 0
    for script in scripts:
        name = script.split("\n", 1)[0][5:]
        expect = beta.get(name, [])
        lines += len(expect)
        errors = [l for l in expect if l.startswith("ERROR")]
        ours, run = probe(script)
        diff = difference(expect, ours)
        if run.returncode and diff:
            print(f"  {name}: probe crashed: {run.stderr.strip()[-300:]}")
        if errors or diff or run.returncode or not expect:
            failed.append(script)
            kinds[name.split("-")[0]] += 1
            n, b, o = diff or (0, errors[0] if errors else "no output", "")
            tick = next((l.split()[1] for l in reversed(expect[:n + 1]) if l.startswith("t ")), "-")
            print(f"  {name}: tick {tick} line {n}: beta / melon: {describe(b, o)}")
            if verbose:
                print("    beta :", b, "\n    melon:", o)
    print(f"mobs: {len(scripts)} cases, {lines} lines, {len(failed)} differ" + (f" {dict(kinds)}" if failed else ""))
    if "--shrink" in sys.argv:
        for script in failed[:4]:
            shrink(script)
    sys.exit(1 if failed or not scripts else 0)


if __name__ == "__main__":
    main()
