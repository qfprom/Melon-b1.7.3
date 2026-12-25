"""Harness: Beta 1.7.3 save format, both directions. The real jar (SaveOracle) against melon-core (nbt_save_probe).

  cases    the jar loads and saves random NBT trees, every entity, every tile entity, the player,
           level data and maps; Melon does the same from the same bytes; output must be byte-equal
  damaged  compressed tags with a cut end, a wrong checksum or a wrong bit, read by both
  region   the same writes through both region file classes; files must be byte-equal but for timestamps
  worlds   a jar-made world read by Melon, Melon's copy of it loaded by the jar, and a live load and
           save, after which the jar must still find every entity and tile entity
  moved    a world whose region files were renamed by hand
  convert  an old-format world converted by both
  menu     world list, rename, delete, folder names, seeds, map ids
  stats    statistics files read and written by both

Exits 1 on any mismatch. Usage: python tools/test_nbt_save_parity.py [--rounds N] [--saves DIR] [--stats DIR]
The folders hold real worlds and statistics files to check as well. Worlds are copied first; nothing in them is written.
"""
import argparse, gzip, os, random, re, shutil, subprocess, sys, zlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from oracle_lib import JAR, OUT, ROOT, SCALE, SEED

WORK = os.path.join(ROOT, ".local", "save-parity")
PROBE = os.path.join(ROOT, "target", "debug", "examples", "nbt_save_probe" + (".exe" if os.name == "nt" else ""))
# The create world screen needs the class files of LWJGL, but starts nothing of it.
LWJGL = os.path.join(JAR.split("com" + os.sep + "mojang")[0], "org", "lwjgl", "lwjgl", "lwjgl", "2.9.4-nightly-20150209", "lwjgl-2.9.4-nightly-20150209.jar")
failures = []
checks = 0


def run(command, args, stdin):
    r = subprocess.run(command + [str(a) for a in args], input=stdin.encode(), capture_output=True, timeout=300)
    if r.returncode != 0:
        raise RuntimeError(f"{args} failed: {r.stderr.decode('utf8', 'replace')[-1500:]}")
    return r.stdout.decode("utf8").splitlines()


def jar(*args, stdin=""):
    return run(["java", "-cp", os.pathsep.join([JAR, LWJGL, OUT]), "SaveOracle"], args, stdin)


def melon(*args, stdin=""):
    return run([PROBE], args, stdin)


def check(name, beta, ours):
    """Compares two lists line by line."""
    global checks
    checks += max(len(beta), len(ours), 1)
    bad = [(i, b, o) for i, (b, o) in enumerate(zip(beta, ours)) if b != o]
    if len(beta) != len(ours):
        bad.append(("length", str(len(beta)), str(len(ours))))
    print(f"{'ok  ' if not bad else 'FAIL'} {name}: {len(beta)} compared, {len(bad)} mismatches")
    for i, b, o in bad[:5]:
        print(f"     {i}: beta  {b[:300]}\n     {' ' * len(str(i))}  melon {o[:300]}")
    if bad:
        failures.append(name)


def folder(name):
    path = os.path.join(WORK, name)
    os.makedirs(path, exist_ok=True)
    return path


def hexed(text):
    return text.encode("utf8").hex() or "-"


def cases(rounds):
    lines = [line.split() for line in jar("cases", folder("cases"), 7 + SEED, rounds)]
    ours = melon("cases", stdin="".join(f"{kind} {given}\n" for kind, given, _ in lines))
    for kind in dict.fromkeys(line[0] for line in lines):
        picked = [i for i, line in enumerate(lines) if line[0] == kind]
        check(f"cases {kind}", [lines[i][2] for i in picked], [ours[i] if i < len(ours) else "" for i in picked])


# Half of a surrogate pair. Java keeps it in a text, Melon has U+FFFD in its place.
HALF = re.compile(rb"(\xed[\xa0-\xaf][\x80-\xbf]\xed[\xb0-\xbf][\x80-\xbf])|\xed[\xa0-\xbf][\x80-\xbf]")


def without_halves(line):
    return line if line == "ERR" else HALF.sub(lambda m: m[1] or b"\xef\xbf\xbd", bytes.fromhex(line)).hex()


def damaged(rounds):
    """Compressed tags with a cut end, a wrong checksum or a wrong bit. The game keeps what it reads before the damage."""
    r = random.Random(3)
    given = [bytes.fromhex(line.split()[1]) for line in jar("cases", folder("damaged"), 11, 12) if line.split()[1] != "-"]
    lines = []
    for i in range(rounds * 20):
        # A long and random text, so that the end falls anywhere in the pieces that Java hands to its decoder.
        name, text = b"\x08\x00\x03pad", bytes(r.randrange(32, 127) for _ in range(r.randrange(2000)))
        data = r.choice(given)
        data = data[:3] + name + len(text).to_bytes(2, "big") + text + data[3:] if data[:3] == b"\x0a\0\0" else data
        kind, tail = (("zlib", 4), ("gzip", 8))[i % 2]
        packed = bytearray(zlib.compress(data) if kind == "zlib" else gzip.compress(data))
        how = i // 2 % 3
        if how == 0:
            del packed[len(packed) - r.randrange(1, tail + 6):]
        elif how == 1:
            packed[-r.randrange(1, tail + 1)] ^= 1 << r.randrange(8)
        else:
            packed[-r.randrange(1, min(len(packed), 600))] ^= 1 << r.randrange(8)
        lines.append(f"{kind} {packed.hex()}")
    text = "\n".join(lines) + "\n"
    beta = jar("damaged", stdin=text)
    ours = melon("cases", stdin=text)
    check("damaged streams", [o if o == without_halves(b) else b for b, o in zip(beta, ours, strict=True)], ours)
    kept = [sum(b != "ERR" for b in beta[i::6]) for i in range(6)]
    check("damaged streams: some are kept and some are not", ["True"], [str(kept[0] > 0 and kept[1] > 0 and "ERR" in beta)])


def region(seed):
    r = random.Random(seed)
    ops = []
    for _ in range(400):
        if r.random() < 0.03:
            ops.append("reopen")
        size = r.choice([r.randrange(1, 9000), r.randrange(1, 60000), 4091, 4092, 4087, 8187, 8188])
        if r.random() < 0.02:
            size = r.choice([255 * 4096 - 5, 255 * 4096 - 6, 256 * 4096, 1200000])
        ops.append(f"{r.randrange(6)},{r.randrange(26, 32)},{size}")
    path = folder("region")
    script = os.path.join(path, f"ops{seed}.txt")
    open(script, "w").write("\n".join(ops) + "\n")
    files = [os.path.join(path, f"{side}{seed}.mcr") for side in ("beta", "melon")]
    check(f"region growth {seed}", jar("region", files[0], script), melon("region", files[1], script))
    beta, ours = (open(f, "rb").read() for f in files)
    mask = lambda b: b[:4096] + bytes(4096) + b[8192:]
    check(f"region bytes {seed}", [str(len(beta))], [str(len(ours))])
    first = next((i for i, (a, b) in enumerate(zip(mask(beta), mask(ours))) if a != b), None)
    check(f"region content {seed}", ["equal"], ["equal" if first is None else f"differs at byte {first}"])
    stamped = lambda b: [str(any(b[4096 + i:4100 + i])) for i in range(0, 4096, 4)]
    check(f"region timestamps set {seed}", stamped(beta), stamped(ours))


def dumps(name, saves, world):
    """Both read the same folder. Returns the jar's view."""
    beta = sorted(jar("dump", saves, world))
    check(f"{name}: melon reads it", beta, sorted(melon("dump", saves, world)))
    return beta


def without_save_time(lines):
    return [re.sub(r" saved -?\d+$", "", line) for line in lines]


def resaved(name, saves, world):
    """Melon's own copies, as the jar reads them."""
    beta = dumps(name, saves, world)
    if len(beta) < 2:
        check(f"{name}: has chunks", ["yes"], ["no"])
    melon("rewrite", saves, world, world + ".melon")
    check(f"{name}: jar reads melon's copy", beta, sorted(jar("dump", saves, world + ".melon")))
    live = world + ".live"
    shutil.copytree(os.path.join(saves, world), os.path.join(saves, live))
    melon("live-resave", saves, live)
    chunks = lambda lines: [l for l in without_save_time(lines) if l.startswith("chunk")]
    check(f"{name}: nothing lost by a live load and save", chunks(beta), chunks(sorted(jar("dump", saves, live))))
    # Both open copies the way the game does. The jar must get the world, not make a new one.
    twin = world + ".twin"
    shutil.copytree(os.path.join(saves, world + ".melon"), os.path.join(saves, twin))
    opened = jar("open", saves, world + ".melon")
    check(f"{name}: jar opens melon's copy", opened, melon("open", saves, twin))
    check(f"{name}: jar sees no new world", ["new false"], [opened[0][:9]])


def worlds(count):
    saves = folder("worlds")
    for i in range(count):
        jar("make-world", saves, f"jar{i}", i + SEED * 100, "false")
        resaved(f"world {i}", saves, f"jar{i}")


def moved():
    """Region files renamed by hand, so that every chunk in them claims another place."""
    saves = folder("moved")
    jar("make-world", saves, "moved", 5, "false")
    region = os.path.join(saves, "moved", "region")
    old = sorted(os.listdir(region))
    for name in old:
        _, x, z, end = name.split(".")
        os.rename(os.path.join(region, name), os.path.join(region, f"r.{int(x) + 7}.{int(z) - 5}.{end}"))
    new = sorted(os.listdir(region))
    resaved("moved chunks", saves, "moved")
    check("moved chunks: melon saves them in their new place", new, sorted(os.listdir(os.path.join(saves, "moved.live", "region"))))
    # Beta writes them back to the old place, over whatever is there.
    jar("resave", saves, "moved")
    check("moved chunks: the jar does not", sorted(old + new), sorted(os.listdir(region)))


def real_worlds(source):
    saves = folder("real")
    for i, world in enumerate(sorted(os.listdir(source))):
        if os.path.exists(os.path.join(source, world, "level.dat")):
            shutil.copytree(os.path.join(source, world), os.path.join(saves, f"real{i}"))
            resaved(f"real world {i}", saves, f"real{i}")


def tree(path):
    # Region sizes depend on the deflate implementation.
    return sorted(os.path.relpath(os.path.join(d, f), path) for d, _, files in os.walk(path) for f in files)


def convert():
    beta, ours = folder("convert-beta"), folder("convert-melon")
    jar("make-world", beta, "old", 77, "true")
    old_files = tree(os.path.join(beta, "old"))
    check("convert: starts in the old format", ["True"], [str(any(re.search(r"c\.[-\w]+\.[-\w]+\.dat$", f) for f in old_files))])
    shutil.copytree(os.path.join(beta, "old"), os.path.join(ours, "old"))
    check("convert: progress", jar("convert", beta, "old"), melon("convert", ours, "old"))
    check("convert: files left", tree(os.path.join(beta, "old")), tree(os.path.join(ours, "old")))
    want = sorted(jar("dump", beta, "old"))
    check("convert: has chunks", ["True"], [str(len(want) > 20)])
    check("convert: jar reads melon's result", want, sorted(jar("dump", ours, "old")))


def menu():
    saves = folder("menu")
    for i, name in enumerate(["World", "World-", "a_b", "beta", "Beta", "Zed"] if os.name != "nt" else ["World", "World-", "a_b", "beta", "Zed"]):
        jar("make-world", saves, name, 100 + i, "true" if i == 3 else "false")
    os.makedirs(os.path.join(saves, "empty"))
    os.makedirs(os.path.join(saves, "broken"))
    open(os.path.join(saves, "broken", "level.dat"), "wb").write(b"not a level")
    # Only level.dat_old is left here.
    shutil.copytree(os.path.join(saves, "Zed"), os.path.join(saves, "fallback"))
    os.replace(os.path.join(saves, "fallback", "level.dat"), os.path.join(saves, "fallback", "level.dat_old"))
    check("list", jar("list", saves), melon("list", saves))
    for name in ["  spaced\t", "", "\u00e9\u4e16\U0001F600"]:
        # The rename screen trims the name before it calls the renaming code.
        jar("rename", saves, "World", hexed(name.strip()))
        beta = jar("list", saves)
        melon("rename", saves, "a_b", hexed(name))
        names = {line.split()[0]: line.split()[1] for line in jar("list", saves)}
        want = {line.split()[0]: line.split()[1] for line in beta}[hexed("World")]
        check(f"rename {name!r}", [want if name else hexed("a_b")], [names[hexed("a_b")]])
        check("list after rename", jar("list", saves), melon("list", saves))
    melon("delete", saves, "Zed")
    check("delete", ["False"], [str(os.path.exists(os.path.join(saves, "Zed")))])

    names = ["World", "", "   ", " World ", "a/b", 'x"y:z*?<>|\\`', "tab\tin", "\x01ctl\x02", "nul\0", "\f", "beta", "fallback", "broken", "empty", "h\u00e9",
             "\u00a0nbsp\u00a0", "dots..", "New World"]
    seeds = ["12", "-5", "+7", "9223372036854775807", "9223372036854775808", "-9223372036854775808", "abc", " 12", "12 ", "1.5", "0x10", "-", "+",
             "\u00e9\u4e16\U0001F600", "Glacier", "\u0663", "007", "-0x1"]
    asked = [(n, "12") for n in names] + [("World", s) for s in seeds]
    stdin = "".join(f"{hexed(n)} {hexed(s)}\n" for n, s in asked)
    check("folder names and seeds", jar("names", saves, stdin=stdin), melon("names", saves, stdin=stdin))
    # An empty box and a zero mean a random seed, which the probe reports as this number.
    marker = str(-2**63 + 1)
    stdin = "".join(f"{hexed('x')} {hexed(s)}\n" for s in ["", "0", "-0", "00"])
    check("random seeds", ["random"] * 4, ["random" if l.split()[2] == marker else l for l in melon("names", saves, stdin=stdin)])
    twice = [jar("names", saves, stdin=stdin) for _ in range(2)]
    check("random seeds in the jar", ["True"] * 4, [str(a != b) for a, b in zip(*twice)])

    kinds = "map,map,other,map,other"
    first = jar("ids", saves, "ids", kinds)
    check("map ids", first, melon("ids", saves, "ids2", kinds))
    ids = [open(os.path.join(saves, w, "data", "idcounts.dat"), "rb").read().hex() for w in ("ids", "ids2")]
    check("idcounts bytes", ids[:1], ids[1:])
    check("map ids continue", jar("ids", saves, "ids2", kinds), melon("ids", saves, "ids", kinds))


def stats():
    guids = os.path.join(folder("stats"), "guids.txt")
    open(guids, "w").write("\n".join(jar("guids")) + "\n")
    rows = [line.split() for line in jar("stats", 5 + SEED, 200)]
    ours = [line.split() for line in melon("stats", guids, stdin="".join(f"{u} {t}\n" for u, t, _ in rows))]
    check("stats: values", [r[2] for r in rows], [o[0] for o in ours])
    # Melon keeps the order it read, so writing gives the same file again.
    check("stats: file text", [r[1] for r in rows], [o[1] if len(o) > 1 else "" for o in ours])
    check("stats: jar reads melon's", [r[2] for r in rows], jar("stats-check", stdin="".join((o[1] if len(o) > 1 else "00") + "\n" for o in ours)))
    # Damage: another value, or an unknown id.
    changed = [re.sub(r'":(-?\d+)\}', r'":1\1}' if i % 2 else r'0":\1}', bytes.fromhex(r[1]).decode(), count=1).encode().hex() for i, r in enumerate(rows[:60])]
    changed = [c for c in changed if b'":1-' not in bytes.fromhex(c)]
    beta = jar("stats-check", stdin="".join(c + "\n" for c in changed))
    check("stats: damaged files", beta, [l.split()[0] for l in melon("stats", guids, stdin="".join(f"x {c}\n" for c in changed))])


def real_stats(source):
    guids = os.path.join(folder("stats"), "guids.txt")
    files = [open(os.path.join(source, f), "rb").read() for f in sorted(os.listdir(source)) if f.startswith("stats_")]
    beta = jar("stats-check", stdin="".join(f.hex() + "\n" for f in files))
    user = lambda f: re.search(rb'"name":"([^"]*)"', f).group(1).decode()
    ours = [line.split() for line in melon("stats", guids, stdin="".join(f"{user(f)} {f.hex()}\n" for f in files))]
    check("real stats: values", beta, [o[0] for o in ours])
    check("real stats: file text", [f.hex() for f in files], [o[1] if len(o) > 1 else "" for o in ours])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--rounds", type=int, default=150 * SCALE)
    parser.add_argument("--saves")
    parser.add_argument("--stats")
    options = parser.parse_args()
    shutil.rmtree(WORK, ignore_errors=True)
    os.makedirs(OUT, exist_ok=True)
    subprocess.run(["javac", "-nowarn", "-cp", JAR, "-d", OUT, os.path.join(ROOT, "tools", "oracle", "src", "SaveOracle.java")],
                   check=True, capture_output=True, timeout=120)
    subprocess.run(["cargo", "build", "-q", "-p", "melon-core", "--example", "nbt_save_probe"], cwd=ROOT, check=True, capture_output=True, timeout=900)
    steps = [("cases", lambda: cases(options.rounds)), ("damaged", lambda: damaged(options.rounds)), ("region", lambda: [region(seed) for seed in range(SEED * 100, SEED * 100 + 3 * SCALE)]), ("worlds", lambda: worlds(3)),
             ("moved", moved), ("convert", convert), ("menu", menu), ("stats", stats)]
    if options.saves:
        steps.append(("real worlds", lambda: real_worlds(options.saves)))
    if options.stats:
        steps.append(("real stats", lambda: real_stats(options.stats)))
    for name, step in steps:
        try:
            step()
        except (RuntimeError, subprocess.TimeoutExpired, OSError, KeyError, IndexError) as e:
            print(f"FAIL {name}: {e}")
            failures.append(name)
    print(f"nbt_save: {checks} checks, {len(failures)} failed: {', '.join(failures) or 'none'}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf8", errors="replace")
    sys.exit(main())
