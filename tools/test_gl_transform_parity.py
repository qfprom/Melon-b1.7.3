"""Harness: our matrix functions against the graphics driver's own, bit by bit.

Which of two touching faces shows depends on the last bit of a depth, so the harnesses that compare corners with a
tolerance cannot find a difference here. This one takes random calls of the kinds Beta makes to the real driver, in a
hidden buffer. Translating, scaling, the perspective and the place of a point must be equal in every bit. The driver's
sine was found by fitting its answers, and about one angle in a thousand is off in the last bit, so that much is allowed.

Usage: python tools/test_gl_transform_parity.py
"""
import collections, glob, os, struct, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from oracle_lib import ROOT
from visual_parity import LIBRARIES, QUIET, natives

ANSWER = {"perspective": 16, "translate": 16, "scale": 16, "rotate": 16, "point": 4}
ROTATION_ERROR, ROTATIONS_EQUAL = 4e-7, 0.999


def number(word):
    return struct.unpack("<f", struct.pack("<I", int(word, 16)))[0]


def main():
    out = os.path.join(ROOT, ".local", "gl")
    os.makedirs(out, exist_ok=True)
    jars = [glob.glob(os.path.join(LIBRARIES, "org", "lwjgl", "lwjgl", part, "2.9.4*", "*.jar"))[0] for part in ("lwjgl", "lwjgl_util")]
    source = os.path.join(ROOT, "tools", "oracle", "gl", "GlTransforms.java")
    subprocess.run(["javac", "-nowarn", "-cp", os.pathsep.join(jars), "-d", out, source], check=True, timeout=120)
    run = subprocess.run(["java", "-Xmx200m", "--enable-native-access=ALL-UNNAMED", "-Djava.library.path=" + natives(), "-cp", os.pathsep.join([out, *jars]), "GlTransforms"],
                         capture_output=True, text=True, timeout=120, creationflags=QUIET)
    if run.returncode:
        raise SystemExit("the driver gave no answers:\n" + run.stderr[-2000:])
    about, *lines = run.stdout.splitlines()
    print(about)
    cases = [line.split() for line in lines]
    questions = "\n".join(" ".join(c[:-ANSWER[c[0]]]) for c in cases)
    probe = subprocess.run(["cargo", "run", "--release", "-q", "-p", "melon-client", "--example", "matrix_probe"], cwd=ROOT, input=questions,
                           capture_output=True, text=True, timeout=1800)
    if probe.returncode:
        raise SystemExit("probe failed:\n" + probe.stderr[-2000:])
    ours = probe.stdout.splitlines()
    if len(ours) != len(cases):
        raise SystemExit(f"{len(ours)} answers for {len(cases)} questions")
    total, equal, bad = collections.Counter(), collections.Counter(), 0
    for case, answer in zip(cases, ours):
        kind, want = case[0], [number(w) for w in case[-ANSWER[case[0]]:]]
        got = [number(w) for w in answer.split()]
        total[kind] += 1
        equal[kind] += want == got
        # A rotation moves a length around within a row, so that is what its error is measured by.
        size = max(1.0, *map(abs, want))
        if want != got and (kind != "rotate" or max(abs(a - b) for a, b in zip(want, got)) > ROTATION_ERROR * size):
            bad += 1
            if bad <= 5:
                print(f"FAIL {' '.join(case[:4])}\n  driver {want}\n  ours   {got}")
    print("equal in every bit: " + ", ".join(f"{k} {equal[k]}/{total[k]}" for k in total))
    few = equal["rotate"] < ROTATIONS_EQUAL * total["rotate"]
    if few:
        print("FAIL too few rotations are equal")
    sys.exit(1 if bad or few else 0)


if __name__ == "__main__":
    main()
