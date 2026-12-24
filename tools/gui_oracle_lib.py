"""Builds and runs the GUI oracle: real Beta GUI classes, recording GL, controllable clock."""
import glob, os, shutil, struct, subprocess, sys, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from oracle_lib import JAR, ROOT

LWJGL = os.environ.get("MELON_LWJGL_JAR", os.path.join(os.path.dirname(JAR), r"..\..\..\..\org\lwjgl\lwjgl\lwjgl\2.9.4-nightly-20150209\lwjgl-2.9.4-nightly-20150209.jar"))
LOCAL = os.path.join(ROOT, ".local", "oracle-gui")
SRC = os.path.join(ROOT, "tools", "oracle", "gui")
PATCHED = os.path.join(LOCAL, "beta-patched.jar")
RENAMES = {b"java/lang/System": b"OracleSys", b"java/lang/Runtime": b"OracleRt", b"()Ljava/lang/Runtime;": b"()LOracleRt;"}

def patch_class(data, renames):
    """Rewrites UTF-8 constants, which redirects static calls to the harness stand-ins."""
    count = struct.unpack(">H", data[8:10])[0]
    out, i, n = bytearray(data[:10]), 10, 1
    size = {3: 5, 4: 5, 5: 9, 6: 9, 7: 3, 8: 3, 9: 5, 10: 5, 11: 5, 12: 5}
    while n < count:
        tag = data[i]
        if tag == 1:
            length = struct.unpack(">H", data[i + 1:i + 3])[0]
            text = data[i + 3:i + 3 + length]
            text = renames.get(text, text)
            out += b"\x01" + struct.pack(">H", len(text)) + text
            i += 3 + length
        else:
            out += data[i:i + size[tag]]
            i += size[tag]
            if tag in (5, 6):
                n += 1
        n += 1
    return bytes(out + data[i:])

def build():
    os.makedirs(LOCAL, exist_ok=True)
    if not os.path.exists(PATCHED) or os.path.getmtime(PATCHED) < os.path.getmtime(__file__):
        with zipfile.ZipFile(JAR) as src, zipfile.ZipFile(PATCHED, "w") as dst:
            for name in dict.fromkeys(src.namelist()):
                if name.startswith("META-INF") or name == "null":
                    continue
                data = src.read(name)
                if name.endswith(".class"):
                    renames = dict(RENAMES)
                    if name == "fu.class":
                        renames[b"java/util/Date"] = b"OracleDate"
                    if name == "vx.class":
                        renames[b"wz"] = b"OracleWz"
                    if name == "da.class":
                        renames[b"java/awt/Toolkit"] = b"OracleToolkit"
                        renames[b"()Ljava/awt/Toolkit;"] = b"()LOracleToolkit;"
                    if name == "fj.class":
                        renames[b"java/util/Random"] = b"OracleRandom"
                    if name == "nb.class":
                        renames.update({b"java/net/Socket": b"OracleSocket", b"java/net/InetAddress": b"OracleInet", b"java/net/URL": b"OracleUrl"})
                    data = patch_class(data, renames)
                dst.writestr(name, data)
    out = os.path.join(LOCAL, "classes")
    srcs = glob.glob(os.path.join(SRC, "**", "*.java"), recursive=True)
    stamp = os.path.join(LOCAL, "stamp")
    newest = max(os.path.getmtime(s) for s in srcs + [PATCHED])
    if not os.path.exists(stamp) or os.path.getmtime(stamp) < newest:
        shutil.rmtree(out, ignore_errors=True)
        os.makedirs(out)
        r = subprocess.run(["javac", "-nowarn", "-Xlint:none", "-cp", PATCHED, "-d", out] + srcs, capture_output=True, text=True)
        if r.returncode:
            sys.exit("javac failed:\n" + r.stderr)
        open(stamp, "w").close()
    return out

def run(cases_path, out_path):
    out = build()
    cmd = ["java", "--enable-native-access=ALL-UNNAMED", "-Djava.awt.headless=true", "-Duser.timezone=UTC", "-Dmelon.lwjgl=" + LWJGL, "-cp", out + os.pathsep + PATCHED,
           "GuiOracle", cases_path, os.path.join(LOCAL, "mc"), out_path]
    subprocess.run(cmd, check=True, timeout=900)

if __name__ == "__main__":
    run(sys.argv[1], sys.argv[2])
