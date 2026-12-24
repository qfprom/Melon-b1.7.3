"""Harness: how the graphics driver of this PC lights a face, against what our drawing code assumes.

Beta gives its normals as signed bytes and leaves the conversion to the driver. Drivers disagree on it, so the
harnesses that replace OpenGL cannot find it out: this one asks the real driver, in a hidden buffer. The rules here
are the ones in `packed_normal` and `listed_normal` (entity_render/canvas.rs), gui/icon.rs, and `byteNormal` of the
two GL11 stand-ins. Exit 0 only when all answers match. A driver of another maker may well differ.

Usage: python tools/test_gl_lighting.py
"""
import glob, os, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from oracle_lib import ROOT
from visual_parity import LIBRARIES, QUIET, natives

TOLERANCE = 1e-6


def array_normal(b):
    """Vertex arrays: the byte is doubled to 16 bits."""
    n = (b & 255) * 257
    return (n - 65536 if n > 32767 else n) / 32767


def list_normal(b):
    """Display lists: the rule of OpenGL before 4.2."""
    return (2 * b + 1) / 255


def expected(kind, given, mode):
    if kind == "scale":
        x, z = array_normal(80), array_normal(60)
        length, rescale, normalize = 1 / float(given), int(mode) & 1, int(mode) & 2
        if normalize:
            return z / (x * x + z * z) ** 0.5
        return min(1, z if rescale else z * length)
    n = (array_normal if kind == "array" else list_normal)(int(given))
    return min(1, max(0, n * int(mode)))


def main():
    out = os.path.join(ROOT, ".local", "gl")
    os.makedirs(out, exist_ok=True)
    jars = [glob.glob(os.path.join(LIBRARIES, "org", "lwjgl", "lwjgl", part, "2.9.4*", "*.jar"))[0] for part in ("lwjgl", "lwjgl_util")]
    source = os.path.join(ROOT, "tools", "oracle", "gl", "GlLighting.java")
    subprocess.run(["javac", "-nowarn", "-cp", os.pathsep.join(jars), "-d", out, source], check=True, timeout=120)
    run = subprocess.run(["java", "-Xmx200m", "--enable-native-access=ALL-UNNAMED", "-Djava.library.path=" + natives(), "-cp", os.pathsep.join([out, *jars]), "GlLighting"],
                         capture_output=True, text=True, timeout=120, creationflags=QUIET)
    if run.returncode:
        raise SystemExit("the driver gave no answers:\n" + run.stderr[-2000:])
    lines = run.stdout.splitlines()
    print(lines[0])
    bad = 0
    for line in lines[1:]:
        kind, given, mode, light = line.split()
        want = expected(kind, given, mode)
        if abs(float(light) - want) > TOLERANCE:
            bad += 1
            if bad <= 10:
                print(f"FAIL {kind} {given} {mode}: driver {light}, ours {want:.7f}")
    total = len(lines) - 1
    print(f"driver lighting: {total - bad}/{total} answers match")
    sys.exit(1 if bad or total != 4 * 256 + 12 else 0)


if __name__ == "__main__":
    main()
