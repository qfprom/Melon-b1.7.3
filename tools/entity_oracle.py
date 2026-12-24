"""Builds and runs the entity renderer oracles (tools/oracle/models) against the real Beta jar."""
import glob, os, subprocess
from oracle_lib import JAR, ROOT

LIBS = os.path.normpath(os.path.join(JAR, "..", "..", "..", "..", ".."))
LWJGL = glob.glob(os.path.join(LIBS, "org", "lwjgl", "lwjgl", "lwjgl", "2.9.4*", "*.jar"))
SRC = os.path.join(ROOT, "tools", "oracle", "models")
OUT = os.path.join(ROOT, ".local", "oracle-models")


def build():
    srcs = glob.glob(os.path.join(SRC, "**", "*.java"), recursive=True)
    stamp = os.path.join(OUT, "stamp")
    if os.path.exists(stamp) and os.path.getmtime(stamp) > max(map(os.path.getmtime, srcs)):
        return
    os.makedirs(OUT, exist_ok=True)
    subprocess.run(["javac", "-nowarn", "-XDignore.symbol.file", "-cp", JAR, "-d", OUT] + srcs, check=True, timeout=120)
    open(stamp, "w").close()


def run(cls, stdin="", timeout=300):
    """Runs an oracle class with the recording GL11 ahead of the jar; returns stdout lines."""
    build()
    cp = os.pathsep.join([OUT, JAR] + LWJGL)
    r = subprocess.run(["java", "-Xss8m", "-cp", cp, cls], input=stdin, capture_output=True, text=True, encoding="utf-8", timeout=timeout)
    if r.returncode:
        raise SystemExit(f"{cls} failed:\n{r.stderr[-4000:]}")
    return [l for l in r.stdout.splitlines() if l.startswith("{")], r.stderr
