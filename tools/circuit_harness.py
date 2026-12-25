"""Shared runner for the fluid, redstone, piston and rail harnesses.

A case is a list of script commands (see tools/oracle/src/CircuitOracle.java). The same script runs in
the real jar and in Melon, and every output line must be equal: all changed cells (ID and metadata) of
every tick, the world's random state, items, sounds and note/piston actions in order, positions of test
entities, power queries and fluid currents.

Options for the test_*.py files: --cases N, --seed N, --only NAME, --shrink N (reduce failures), --batch N,
--remote (the world of a client that joined a server, `World.remote` against Beta's `World.B`), --moved.
"""
import argparse, hashlib, json, os, random, re, subprocess, sys
sys.path.insert(0, os.path.dirname(__file__))
import oracle_lib as lib

STONE, LEVER, BUTTON = 1, 69, 77
# A popped rail, a piston and a furnace waking each other without end, and a chest, furnace, dispenser or jukebox that lost
# its tile entity because its chunk came back within a tick, and then found none or that of the block put there. See docs/KNOWN_DIFFERENCES.md.
BETA_CRASHES = ("NullPointerException < pc.a < vo.<init>", "StackOverflowError",
                *(f"{e} < {store} < lm.a" for e in ("NullPointerException", "ClassCastException") for store in ("e.b", "tc.b", "xq.b", "fo.b_ < fo.b")))


class Case:
    """Collects the script of one case."""
    def __init__(self, name, box):
        self.name, self.lines = name, []
        self.box = box
        self.add("box", *box)

    def add(self, *words):
        self.lines.append(" ".join(str(w) for w in words))
        return self

    def fill(self, x0, y0, z0, x1, y1, z1, block=STONE, meta=0):
        for x in range(x0, x1 + 1):
            for y in range(y0, y1 + 1):
                for z in range(z0, z1 + 1):
                    self.add("init", x, y, z, block, meta)
        return self

    def script(self):
        return "\n".join([f"case {self.name}"] + self.lines) + "\n"


def run_oracle(text):
    """The real jar, through DetLoader, which makes its unseeded randomness repeatable. Cached by source and input."""
    digest = hashlib.sha256(text.encode())
    for name in ("CircuitOracle", "DetLoader", "Det"):
        with open(os.path.join(lib.ROOT, "tools", "oracle", "src", name + ".java"), "rb") as f:
            digest.update(f.read())
    cached = os.path.join(lib.CACHE, f"circuits-{digest.hexdigest()[:20]}.txt")
    if not os.path.exists(cached):
        lib.compile_oracles()
        r = subprocess.run(["java", "-Xmx1g", "-Xss16m", "-XX:-OmitStackTraceInFastThrow", "-Dstrict=true", "-cp", lib.JAR + os.pathsep + lib.OUT, "DetLoader", "CircuitOracle"],
                           input=text, capture_output=True, text=True, timeout=900, check=True)
        os.makedirs(lib.CACHE, exist_ok=True)
        lib._write_atomic(cached, r.stdout)
    with open(cached) as f:
        return [l for l in f.read().splitlines() if l.startswith("{")]


def run_probe(text):
    r = subprocess.run(["cargo", "run", "--release", "-q", "-p", "melon-core", "--example", "circuits_probe"],
                       cwd=lib.ROOT, input=text, capture_output=True, text=True, timeout=900, check=True)
    return [l for l in r.stdout.splitlines() if l.startswith("{")]


def run_both(cases):
    text = "".join(c.script() for c in cases)
    try:
        return run_oracle(text), run_probe(text)
    except subprocess.CalledProcessError as e:
        sys.exit(f"{e.cmd[0]} failed:\n{(e.stderr or '')[-3000:]}")


def split(lines):
    out = {}
    for line in lines:
        d = json.loads(line)
        out.setdefault(d["c"], []).append(d)
    return out


def first_difference(beta, ours):
    """Index and description of the first line that differs, or None."""
    if beta and "crash" in beta[-1]:
        if not beta[-1]["crash"].startswith(BETA_CRASHES):
            return len(beta) - 1, f"the oracle failed in a way Beta is not known to: {beta[-1]['crash']}"
        # Beta itself died here, so there is nothing to compare with from this point on.
        beta = beta[:-1]
        ours = ours[:len(beta)]
    for i, (b, m) in enumerate(zip(beta, ours)):
        if b != m:
            parts = []
            for key in b:
                if b[key] == m.get(key):
                    continue
                if isinstance(b[key], list):
                    only_b = [v for v in b[key] if v not in m[key]]
                    only_m = [v for v in m[key] if v not in b[key]]
                    parts.append(f"{key}: beta {only_b[:6]} melon {only_m[:6]}" if only_b or only_m else f"{key}: order differs {b[key][:6]} / {m[key][:6]}")
                else:
                    pairs = list(enumerate(zip(str(b[key]).split(), str(m.get(key)).split())))
                    parts.append(f"{key}: (index, (beta, melon)) {[p for p in pairs if p[1][0] != p[1][1]][:6]}")
            return i, f"tick {b['t']}: " + "; ".join(parts)
    if len(beta) != len(ours):
        return min(len(beta), len(ours)), f"line count beta {len(beta)} melon {len(ours)}"
    return None


def until(lines, last):
    """The script up to tick `last`."""
    out, tick = [], 0
    for line in lines:
        ticks = sum(int(l[5:]) for l in line.split("\n") if l.startswith("tick "))
        if tick + ticks > last and "\n" not in line and ticks:
            return out + [f"tick {last - tick}"] * (last > tick)
        out.append(line)
        tick += ticks
    return out


def shrink(case, batch):
    """Remove commands and shorten waits while the case still fails. Tries many changes in a single run."""
    def failures(scripts):
        found = []
        for i in range(0, len(scripts), batch):
            tries = []
            for n, lines in enumerate(scripts[i:i + batch]):
                c = Case(f"try{n}", case.box)
                c.lines = lines
                tries.append(c)
            beta, ours = (split(o) for o in run_both(tries))
            for c in tries:
                b = beta.get(c.name, [])
                # Where the game breaks down there is nothing left to learn, so do not go looking for that.
                found.append(None if not b or "crash" in b[-1] else first_difference(b, ours.get(c.name, [])))
        return found
    kept = os.path.join(lib.ROOT, ".local", f"shrink-{case.name}-{hashlib.sha256(case.script().encode()).hexdigest()[:8]}.txt")
    lines = case.lines
    if os.path.exists(kept):  # go on where a run that was cut short left off
        with open(kept) as f:
            smaller = f.read().split("\n\n")
        if failures([smaller])[0]:
            lines = smaller
    why = failures([lines])[0]
    found = re.match(r"tick (\d+):", why[1]) if why else None
    if found:
        early = until(lines, int(found[1]))
        if failures([early])[0]:
            lines = early
    size = max(1, len(lines) // 2)
    keep = ("box", "full", "nether", "origin")
    without = lambda gone: [l for k, l in enumerate(lines) if k not in gone or l.startswith(keep)]
    while True:
        print(f"  {case.name}: down to {len(lines)} lines, kept in {kept}", flush=True)
        with open(kept, "w") as f:
            f.write("\n\n".join(lines))
        spans = [range(i, i + size) for i in range(1, len(lines), size)]
        spans = [s for s in spans if len(without(s)) < len(lines)]
        dropped = [s for s, f in zip(spans, failures([without(s) for s in spans])) if f]
        if not dropped:
            if size == 1:
                break
            size //= 2
            continue
        # Drop as many of them together as still fails, or else just the first.
        for share in (1, 2, 4, len(dropped)):
            picked = dropped[:max(1, len(dropped) // share)]
            shorter = without({k for s in picked for k in s})
            if len(picked) == 1 or failures([shorter])[0]:
                lines = shorter
                break
    while True:
        tries = [lines[:i] + [f"tick {n}"] + lines[i + 1:] for i, l in enumerate(lines) if l.startswith("tick ") and "\n" not in l
                 for n in sorted({int(l[5:]) // 2, int(l[5:]) - 1} - {0, int(l[5:])})]
        lines, before = next((t for t, f in zip(tries, failures(tries)) if f), lines), lines
        if lines == before:
            break
    print(f"smallest failing script of {case.name}:")
    print("\n".join("  " + l.replace("\n", "; ") for l in lines))
    print("  -> " + failures([lines])[0][1])


def joined(case, when, at):
    """The case with the world turned into a joined client's before line `at`."""
    c = Case(f"{case.name}_{when}", case.box)
    c.lines = case.lines[:at] + ["remote"] + case.lines[at:]
    return c


# Where a command's position starts, and how many of them it has.
PLACES = {**dict.fromkeys(("init", "raw", "set", "place", "use", "hit", "dig", "btick", "put", "spawner", "display", "touch"), (1, 1)),
          "box": (1, 2), "ray": (1, 2), "ent": (3, 1)}


def moved(case, rng):
    """The case far out, across other chunk borders, or against the bottom or the top of the world."""
    low, high = case.box[1], case.box[4]
    chunks = any("unload" in l for l in case.lines)
    away = lambda: rng.choice((0, 0, 1, -1, 77, -4097, 62500, -784426, 1874000, -1874000)) * 16 + (0 if chunks else rng.randint(0, 15))
    # Floors lie one or two above the box's bottom: at 0, 1 or 2, or with only a few cells left above them.
    by = (away(), rng.choice((0, -low, -low - 1, 127 - high, 122 - low, 125 - low)), away())
    c = Case(f"{case.name}_at_{by[0]}_{by[1]}_{by[2]}", case.box)
    c.lines = [f"origin {by[0] >> 4} {by[2] >> 4}"]
    for line in "\n".join(case.lines).split("\n"):
        p = line.split()
        if p[0] in ("load", "unload"):
            p[1:] = int(p[1]) + (by[0] >> 4), int(p[2]) + (by[2] >> 4)
        first, count = PLACES.get(p[0], (0, 0))
        if p[0] == "ent" and p[2] == "none":
            count = 0
        for n in range(count * 3):
            old = p[first + n]
            p[first + n] = repr(float(old) + by[n % 3]) if "." in old else str(int(old) + by[n % 3])
        # `init` writes to memory without asking whether there is such a cell.
        if p[0] != "init" or 0 <= int(p[2]) < 128:
            c.lines.append(" ".join(map(str, p)))
    return c


def main(title, fixed, fuzz, count, batch=100):
    """`fixed()` returns hand-made cases, `fuzz(rng, name)` one random case. `batch` cases share one run."""
    p = argparse.ArgumentParser()
    p.add_argument("--cases", type=int, default=count)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--batch", type=int, default=batch, help="cases per process; the smaller, the less memory")
    p.add_argument("--only", action="append", help="case name; may be repeated")
    p.add_argument("--shrink", type=int, nargs="?", const=1, default=0, metavar="N", help="cut the N shortest failing cases down")
    p.add_argument("--remote", action="store_true", help="every case in a client's world: joined at the start, and halfway")
    p.add_argument("--moved", action="store_true", help="every case far out, across chunk borders, or at the bottom or top of the world")
    a = p.parse_args()
    cases = fixed() + [fuzz(random.Random(f"{title}-{a.seed}-{i}"), f"fuzz{i}") for i in range(a.cases)]
    if a.moved:
        cases = [moved(c, random.Random(f"{a.seed} {c.name}")) for c in cases]
    if a.remote:
        cases = [v for c in cases for v in (joined(c, "start", 1), joined(c, "halfway", len(c.lines) // 2))]
    if a.only:
        cases = [c for c in cases if c.name in a.only]
    assert cases and len({c.name for c in cases}) == len(cases)
    bad, ticks, cells, crashes = [], 0, 0, []
    for i in range(0, len(cases), a.batch):
        batch = cases[i:i + a.batch]
        beta, ours = (split(o) for o in run_both(batch))
        for c in batch:
            b, m = beta.get(c.name, []), ours.get(c.name, [])
            ticks += len(b)
            if b and "crash" in b[-1]:
                crashes.append(c.name)
            cells += sum(len(l.get("d", [])) for l in b)
            # A case with no output has compared nothing, so it counts as a failure.
            diff = first_difference(b, m) if b else (0, "no output")
            if diff:
                bad.append(c)
                if len(bad) <= 15:  # at once, so that a long run cut short still tells what it found
                    print(f"  {c.name}: {diff[1]}", flush=True)
    print(f"{title}: {len(cases)} cases, {ticks} reports, {cells} cell changes compared, {len(bad)} cases differ")
    if crashes:
        print(f"  Beta itself crashed in {len(crashes)} cases, compared up to there: {crashes[:20]}")
    if a.shrink and bad:
        for c in sorted(bad, key=lambda c: len(c.lines))[:a.shrink]:
            shrink(c, a.batch)
    sys.exit(1 if bad else 0)
