"""Compares the player and living-entity rules with the real game, bit for bit, tick by tick.

Used by test_physics_parity.py, test_player_parity.py and test_mining_parity.py, which each take
[-v] [case name regex ...]. MELON_SCALE and MELON_SEED (oracle_lib.py) give more and other random walks.

Both sides run the scripts of player_cases.py. Any difference, crash or missing output fails. The one change to the game's
code besides fixed seeds: Math.sin and Math.cos run as StrictMath, because their last bit depends on the JVM.
"""
import collections, os, re, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from oracle_lib import JAR, OUT, ROOT

# Loading the client class needs LWJGL's classes; nothing of it is started.
LWJGL = os.environ.get("MELON_LWJGL_JAR", os.path.join(JAR.split("com" + os.sep + "mojang")[0], "org/lwjgl/lwjgl/lwjgl/2.9.4-nightly-20150209/lwjgl-2.9.4-nightly-20150209.jar"))
SOURCES = ("Det", "DetLoader", "PlayerOracle")


def split(text):
    """Output lines by case name."""
    out, now = {}, None
    for line in text.splitlines():
        if line.startswith("case "):
            now = out.setdefault(line.split()[1], [])
        elif now is not None:
            now.append(line)
    return out


def describe(beta, ours):
    """The first few fields that differ, each with the label in front of it."""
    b, o = beta.split(), ours.split()
    if len(b) != len(o) or b[:2] != o[:2]:
        return f"{beta[:200]} / {ours[:200]}"
    found, label, offset = [], "", 0
    for x, y in zip(b, o):
        offset += 1
        if x == y and re.fullmatch(r"[a-z]{3,}", x) and not re.fullmatch(r"[a-f0-9]+", x):
            label, offset = x, 0
        elif x != y:
            found.append(f"{label}[{offset}] {x} / {y}")
    return "; ".join(found[:6])


def main(label, *groups):
    """Run the cases of these groups and exit, with 1 on any difference."""
    verbose = "-v" in sys.argv
    wanted = [a for a in sys.argv[1:] if not a.startswith("-")]
    scripts = [c for group in groups for c in group() if not wanted or any(re.search(w, c.split()[1]) for w in wanted)]
    if not scripts:
        sys.exit(f"{label}: no case matches")
    os.makedirs(OUT, exist_ok=True)
    subprocess.run(["javac", "-nowarn", "-cp", JAR, "-d", OUT, *(os.path.join(ROOT, "tools/oracle/src", f"{n}.java") for n in SOURCES)], check=True)
    java = subprocess.run(["java", "--add-opens", "java.base/java.util=ALL-UNNAMED", "-Dstrict=true", "-cp", os.pathsep.join([JAR, LWJGL, OUT]), "DetLoader", "PlayerOracle"],
                          input="".join(scripts), capture_output=True, text=True, timeout=600)
    if java.returncode:
        sys.exit(f"{label}: oracle failed\n{java.stderr[-3000:]}")
    beta = split(java.stdout)

    build = subprocess.run(["cargo", "build", "--release", "-q", "-p", "melon-core", "--example", "player_probe"], cwd=ROOT, capture_output=True, text=True, timeout=900)
    if build.returncode:
        sys.exit(f"{label}: probe does not build\n{build.stderr[-3000:]}")
    probe = os.path.join(ROOT, "target", "release", "examples", "player_probe" + (".exe" if os.name == "nt" else ""))

    # One process for all cases, as in Beta: some things, such as the bounds of ladders, outlive a world.
    run = subprocess.run([probe], input="".join(scripts), capture_output=True, text=True, timeout=1200)
    played = split(run.stdout)
    if run.returncode:
        print(f"  probe crashed in {next(reversed(played), scripts[0].split()[1])}: {run.stderr.strip()[-300:]}")

    failed, compared = collections.Counter(), 0
    for script in scripts:
        name = script.split()[1]
        expect = beta.get(name, [])
        compared += len(expect)
        ours = played.get(name, [])
        n = next((k for k in range(max(len(expect), len(ours))) if expect[k:k + 1] != ours[k:k + 1]), None)
        error = next((l for l in expect if l.startswith("ERROR")), None)
        if n is None and not error and expect:
            continue
        failed[name.split("-")[0]] += 1
        if error or not expect:
            print(f"  {name}: oracle: {error or 'no output'}")
        if n is not None:
            b, o = (side[n] if n < len(side) else "<end>" for side in (expect, ours))
            print(f"  {name}: line {n} of {len(expect)}, beta / melon: {describe(b, o)}")
            if verbose:
                print("    before:", expect[n - 1] if n else "-", "\n    beta:  ", b, "\n    melon: ", o)
    print(f"{label}: {len(scripts) - failed.total()}/{len(scripts)} cases, {compared} lines compared" + (f", failures {dict(failed)}" if failed else ""))
    sys.exit(bool(failed or run.returncode))

