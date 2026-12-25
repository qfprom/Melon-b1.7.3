#!/usr/bin/env python
"""Harness: whole games. The real client's tick and ours, same seed, same script, compared after every tick.

    python tools/test_game_parity.py [-v] [--seeds=N] [--jobs=N] [case name regex ...]

The oracle runs Beta's own Minecraft.k(): mouse, keyboard, windows, digging, the real terrain, world, mobs and
player. Only drawing, sound and the hardware are left out. Compared as raw bits: time, weather, both world
randoms, scheduled ticks, all entities, tile entities, the player with inventory and statistics, and every 20
ticks each block, metadata, light and height of every loaded chunk. Reading a chunk Beta would have made but
we have not is a failure as well.

With --seeds=N each game is also played on N more worlds.

With -v the first tick that differs is run again and its differing lines are printed.

Unseeded randomness (`new Random()`, `Math.random()`) starts from a known seed in every tick on both sides,
and Math.sin and Math.cos run as StrictMath. Nothing else in the game's code changes.
"""
import glob, os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import game_cases, journey_cases
from oracle_lib import JAR, ROOT
from player_harness import LWJGL, describe

CLASSES = os.path.join(ROOT, ".local", "oracle-game")
# tools/test_live_parity.py changes these to run another probe.
EXAMPLE, JAVA_FLAGS = ("melon-core", "game_probe"), []
PROBE = os.path.join(ROOT, "target", "release", "examples", "game_probe" + (".exe" if os.name == "nt" else ""))


def java_sources():
    return glob.glob(os.path.join(ROOT, "tools/oracle/game/*.java"))


def build():
    os.makedirs(CLASSES, exist_ok=True)
    sources = java_sources() + [os.path.join(ROOT, "tools/oracle/src", f"{n}.java") for n in ("Det", "DetLoader")]
    subprocess.run(["javac", "-nowarn", "-XDignore.symbol.file", "-cp", JAR, "-d", CLASSES, *sources], check=True)
    run = subprocess.run(["cargo", "build", "--release", "-q", "--offline", "-p", EXAMPLE[0], "--example", EXAMPLE[1]], cwd=ROOT, capture_output=True, text=True, timeout=1200)
    if run.returncode:
        sys.exit(f"{EXAMPLE[1]} does not build\n{run.stderr[-3000:]}")


def play(script, detail="0-0", saves=(".", ".")):
    """Output lines and complaints of both sides. `saves`: where each side keeps the worlds of a `saved` script."""
    java = subprocess.run(["java", "-Xmx1g", "--add-opens", "java.base/java.util=ALL-UNNAMED", "-Dstrict=true", *JAVA_FLAGS, f"-Ddetail={detail}", f"-Dsaves={saves[0]}",
                           "-cp", os.pathsep.join([CLASSES, JAR, LWJGL]), "DetLoader", "GameOracle"],
                          input=script, capture_output=True, text=True, timeout=3000)
    ours = subprocess.run([PROBE], input=script, capture_output=True, text=True, timeout=3000, env={**os.environ, "MELON_DETAIL": detail, "MELON_SAVES": saves[1]})
    return java.stdout.splitlines(), ours.stdout.splitlines(), java, ours


def check(script, saves=(".", ".")):
    beta, melon, java, ours = play(script, saves=saves)
    if java.returncode or any(l.startswith("ERROR") for l in beta):
        return len(beta), "oracle failed: " + " ".join(l for l in beta if l.startswith("ERROR")) + java.stderr[-1500:], None
    if ours.returncode:
        return len(beta), "probe crashed: " + ours.stderr.strip()[-600:], None
    n = next((k for k in range(max(len(beta), len(melon))) if beta[k:k + 1] != melon[k:k + 1]), None)
    # The first read of a chunk that Beta would have made. It is a failure even if nothing differs yet.
    missed = next((l for l in ours.stderr.splitlines() if "outside loaded chunks" in l), None)
    if n is None:
        return len(beta), missed, None
    tick = next((l.split()[1] for l in reversed(beta[:n + 1]) if l.startswith("t ")), "0")
    b, m = (side[n] if n < len(side) else "<end>" for side in (beta, melon))
    return len(beta), f"tick {tick}, beta / melon: {describe(b, m)}" + (f"; {missed}" if missed else ""), int(tick)


def explain(script, tick, saves=(".", ".")):
    beta, melon, *_ = play(script, f"{tick}-{tick}", saves)
    for name, side, other in (("beta", beta, set(melon)), ("melon", melon, set(beta))):
        side = [l for l in side if l not in other and l.startswith("  ")]
        print(*(f"    {name:5} {l[:1200]}" for l in side[:12]), sep="\n")


def other_worlds(script, more):
    """The script itself, then the same in `more` other worlds."""
    head, body = script.split("\n", 1)
    kind, name, seed, *rest = head.split()
    return [script] + [" ".join([kind, f"{name}+{n}", str(int(seed) + 1000003 * n), *rest]) + f"\n{body}" for n in range(1, more + 1)]


def cases():
    return [*game_cases.cases(), *journey_cases.cases()]


def options(scripts):
    """The scripts that the command line asks for."""
    wanted = [a for a in sys.argv[1:] if not a.startswith("-")]
    more = next((int(a.split("=")[1]) for a in sys.argv if a.startswith("--seeds=")), 0)
    return [w for s in scripts if not wanted or any(re.search(w, s.split()[1]) for w in wanted) for w in other_worlds(s, more)]


def remark(script):
    """More to say about a game that was played. Other harnesses replace this."""
    return ""


def main(name="game"):
    verbose = "-v" in sys.argv
    scripts = options(cases())
    if not scripts:
        sys.exit(f"{name}: no case matches")
    build()
    jobs = next((int(a.split("=")[1]) for a in sys.argv if a.startswith("--jobs=")), 2)
    failed = total = 0
    with ThreadPoolExecutor(jobs) as pool:
        for script, (lines, problem, tick) in zip(scripts, pool.map(check, scripts)):
            failed += bool(problem)
            total += lines
            print(f"{'FAIL' if problem else 'ok  '} {script.split()[1]:22} {lines:6} lines" + remark(script) + (f"  {problem}" if problem else ""), flush=True)
            if verbose and tick is not None:
                explain(script, tick)
    print(f"{name}: {len(scripts) - failed}/{len(scripts)} games identical, {total} lines compared")
    sys.exit(bool(failed))


if __name__ == "__main__":
    main()
