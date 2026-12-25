"""Shared helpers for tools/test_*_parity.py harnesses.

MELON_SEED=<n> gives every harness other random cases, MELON_SCALE=<n> gives it n times as many.
"""
import glob, hashlib, json, os, random, subprocess, tempfile, time

SEED = int(os.environ.get("MELON_SEED", "0"))
SCALE = int(os.environ.get("MELON_SCALE", "1"))

def rng(base):
    """A generator of cases. Seed 0 is the usual run."""
    return random.Random(f"{base} {SEED}" if SEED else base)

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JAR = os.environ.get("MELON_BETA_JAR") or os.path.join(
    os.environ.get("APPDATA", ""), "PrismLauncher", "libraries", "com", "mojang", "minecraft", "b1.7.3", "minecraft-b1.7.3-client.jar")
OUT = os.path.join(ROOT, ".local", "oracle")
CACHE = os.path.join(ROOT, ".local", "oracle-cache")

def _write_atomic(path, text):
    """Harnesses run in parallel, so a reader must never see a half-written file."""
    fd, tmp = tempfile.mkstemp(dir=os.path.dirname(path))
    with os.fdopen(fd, "w") as f:
        f.write(text)
    os.replace(tmp, path)

def compile_oracles():
    """Compile the oracles, once per change to their sources, with one process at a time."""
    os.makedirs(OUT, exist_ok=True)
    srcs = sorted(glob.glob(os.path.join(ROOT, "tools", "oracle", "src", "*.java")))
    digest = hashlib.sha256()
    for src in srcs:
        with open(src, "rb") as f:
            digest.update(os.path.basename(src).encode() + b"\0" + f.read())
    want = digest.hexdigest()
    stamp = os.path.join(OUT, ".stamp")
    lock = os.path.join(OUT, ".lock")
    deadline = time.time() + 300
    while True:
        try:
            os.close(os.open(lock, os.O_CREAT | os.O_EXCL))
            break
        except (FileExistsError, PermissionError):  # Windows reports a lock being deleted as PermissionError
            if time.time() > deadline:
                raise RuntimeError(f"another harness has held {lock} for 5 minutes; delete it if none is running")
            time.sleep(0.1)
    try:
        if os.path.exists(stamp):
            with open(stamp) as f:
                if f.read() == want:
                    return
        subprocess.run(["javac", "-nowarn", "-cp", JAR, "-d", OUT] + srcs, check=True)
        _write_atomic(stamp, want)
    finally:
        os.remove(lock)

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
    _write_atomic(cached, r.stdout)
    return _json_lines(r.stdout)

def run_probe(example, args, stdin_text=""):
    r = subprocess.run(["cargo", "run", "-q", "-p", "melon-core", "--example", example, "--"] + list(args),
                       cwd=ROOT, input=stdin_text, capture_output=True, text=True, timeout=900, check=True)
    # Warnings go to stderr; keep stdout lines that are JSON.
    return _json_lines(r.stdout)
