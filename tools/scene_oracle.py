"""Builds and runs the world renderer oracle (tools/oracle/scene) against the real Beta jar."""
import glob, os, shutil, struct, subprocess, zipfile
from oracle_lib import JAR, ROOT

LIBS = os.path.normpath(os.path.join(JAR, "..", "..", "..", "..", ".."))
LWJGL = glob.glob(os.path.join(LIBS, "org", "lwjgl", "lwjgl", "lwjgl", "2.9.4*", "*.jar"))
SRC = os.path.join(ROOT, "tools", "oracle", "scene")
OUT = os.path.join(ROOT, ".local", "oracle-scene")
# Classes that call `new Random()`: every entity and the particle manager.
RESEEDED = ("sn.class", "dn.class")


def patch(data, old, new):
    """Replaces one text constant of a class file."""
    count = struct.unpack(">H", data[8:10])[0]
    out, i, n = bytearray(data[:10]), 10, 1
    size = {3: 5, 4: 5, 5: 9, 6: 9, 7: 3, 8: 3, 9: 5, 10: 5, 11: 5, 12: 5}
    while n < count:
        tag = data[i]
        if tag == 1:
            length = struct.unpack(">H", data[i + 1:i + 3])[0]
            text = data[i + 3:i + 3 + length]
            text = new if text == old else text
            out += b"\x01" + struct.pack(">H", len(text)) + text
            i += 3 + length
        else:
            out += data[i:i + size[tag]]
            i += size[tag]
            n += tag in (5, 6)
        n += 1
    return bytes(out + data[i:])


def build():
    srcs = glob.glob(os.path.join(SRC, "**", "*.java"), recursive=True)
    stamp = os.path.join(OUT, "stamp")
    if os.path.exists(stamp) and os.path.getmtime(stamp) > max(map(os.path.getmtime, srcs + [__file__])):
        return
    shutil.rmtree(OUT, ignore_errors=True)
    os.makedirs(OUT)
    subprocess.run(["javac", "-nowarn", "-Xlint:none", "-XDignore.symbol.file", "-cp", JAR, "-d", OUT] + srcs, check=True, timeout=120)
    with zipfile.ZipFile(JAR) as jar:
        for name in RESEEDED:
            with open(os.path.join(OUT, name), "wb") as f:
                f.write(patch(jar.read(name), b"java/util/Random", b"OracleRandom"))
    open(stamp, "w").close()


def run(stdin, draws, timeout=900):
    """Runs the scene script; draws go to a file, one JSON line per answer comes back."""
    build()
    cp = os.pathsep.join([OUT, JAR] + LWJGL)
    cmd = ["java", "-Xss8m", "-Xmx3g", "-XX:+UnlockDiagnosticVMOptions", "-XX:-BytecodeVerificationRemote", "-Djava.awt.headless=true", "--add-opens", "java.base/java.lang=ALL-UNNAMED",
           "-cp", cp, "SceneOracle", draws]
    r = subprocess.run(cmd, input=stdin, capture_output=True, text=True, encoding="utf-8", timeout=timeout)
    if r.returncode:
        raise SystemExit(f"SceneOracle failed:\n{r.stderr[-4000:]}")
    return [l for l in r.stdout.splitlines() if l.startswith("{")], r.stderr
