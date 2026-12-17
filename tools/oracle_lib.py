"""Shared helpers for tools/test_*_parity.py harnesses."""
import glob, hashlib, json, os, subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JAR = os.environ.get("MELON_BETA_JAR", r"C:\Users\liqui\AppData\Roaming\PrismLauncher\libraries\com\mojang\minecraft\b1.7.3\minecraft-b1.7.3-client.jar")
OUT = os.path.join(ROOT, ".local", "oracle")
CACHE = os.path.join(ROOT, ".local", "oracle-cache")

def compile_oracles():
    os.makedirs(OUT, exist_ok=True)
    srcs = glob.glob(os.path.join(ROOT, "tools", "oracle", "src", "*.java"))
    subprocess.run(["javac", "-nowarn", "-cp", JAR, "-d", OUT] + srcs, check=True)

def _json_lines(text):
    out = []
    for line in text.splitlines():
        line = line.strip()
        if not line:
            continue
        if line[:1] not in "{[":
            continue
        try:
            json.loads(line)
        except Exception:
            continue
        out.append(line)
    return out

def run_oracle(name, stdin_text=""):
    """Run an oracle class against the real jar; cached by source + input hash."""
    src = open(os.path.join(ROOT, "tools", "oracle", "src", name + ".java"), "rb").read()
    key = hashlib.sha256(src + stdin_text.encode()).hexdigest()[:16]
    cached = os.path.join(CACHE, f"{name}-{key}.txt")
    if os.path.exists(cached):
        return _json_lines(open(cached).read())
    compile_oracles()
    r = subprocess.run(["java", "-cp", JAR + os.pathsep + OUT, name], input=stdin_text,
                       capture_output=True, text=True, timeout=300, check=True)
    os.makedirs(CACHE, exist_ok=True)
    open(cached, "w").write(r.stdout)
    return _json_lines(r.stdout)

def run_probe(example, args, stdin_text=""):
    r = subprocess.run(["cargo", "run", "-q", "-p", "melon-core", "--example", example, "--"] + list(args),
                       cwd=ROOT, input=stdin_text, capture_output=True, text=True, timeout=900, check=True)
    # Warnings go to stderr; keep stdout lines that are JSON.
    return _json_lines(r.stdout)
