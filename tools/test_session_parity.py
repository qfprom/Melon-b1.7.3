#!/usr/bin/env python
"""Harness: long sessions with quits and reloads. The real client and ours play the same script, each in a saves folder
of its own.

    python tools/test_session_parity.py [-v] [--seeds=n] [case name regex ...]

Compared after every tick: all that tools/test_game_parity.py compares. Compared at every quit: the whole world folder,
which is every tag of level.dat, map and chunk files in their order, which chunks are there, and when each was last saved.
Only the clock (LastPlayed) is left out. Compression decides SizeOnDisk, so it may be a twentieth off. The reader below
is the harness's own.
"""
import gzip, os, re, shutil, struct, sys, zlib
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import test_game_parity as game
from oracle_lib import ROOT
import journey_cases, session_cases

WORK = os.path.join(ROOT, ".local", "session-parity")


# --- reading saves ---

def nbt(data):
    """Nested lists of (name, type, value), so that order counts and numbers keep their bits."""
    at = 0

    def take(n):
        nonlocal at
        at += n
        return data[at - n:at]

    def number(size):
        return int.from_bytes(take(size), "big", signed=True)

    def value(kind):
        if kind in (1, 2, 3, 4):
            return number((1, 2, 4, 8)[kind - 1])
        if kind == 5:
            return ("float", take(4).hex())
        if kind == 6:
            return ("double", take(8).hex())
        if kind == 7:
            return bytes(take(number(4)))
        if kind == 8:
            return take(number(2)).decode("utf8", "replace")
        if kind == 9:
            element = number(1)
            return [(str(n), element, value(element)) for n in range(number(4))]
        tags = []
        while kind := number(1):
            name = take(number(2)).decode("utf8", "replace")
            tags.append((name, kind, value(kind)))
        return tags

    kind = number(1)
    take(number(2))
    return value(kind)


def chunks(path):
    data = open(path, "rb").read()
    _, rx, rz, _ = os.path.basename(path).split(".")
    for n in range(1024):
        where = int.from_bytes(data[n * 4:n * 4 + 3], "big") * 4096
        if where:
            size = int.from_bytes(data[where:where + 4], "big")
            yield (int(rx) * 32 + n % 32, int(rz) * 32 + n // 32), nbt(zlib.decompress(data[where + 5:where + 4 + size]))


def read(world):
    """Every saved thing of a world folder: name to NBT."""
    found = {}
    for folder, _, files in os.walk(world):
        for f in files:
            path = os.path.join(folder, f)
            name = os.path.relpath(path, world).replace("\\", "/")
            if f.endswith(".mcr"):
                for at, tags in chunks(path):
                    found[f"{os.path.dirname(name)} chunk {at[0]} {at[1]}"] = tags
            elif f == "idcounts.dat":
                found[name] = nbt(open(path, "rb").read())
            elif f == "session.lock":
                found[name] = os.path.getsize(path)
            else:
                try:
                    found[name] = nbt(gzip.open(path).read())
                except gzip.BadGzipFile:
                    found[name] = open(path, "rb").read()
    return found


# --- comparing ---

IGNORED = {"LastPlayed"}


def show(v):
    if isinstance(v, tuple):
        return repr(struct.unpack(">f" if v[0] == "float" else ">d", bytes.fromhex(v[1]))[0])
    if isinstance(v, bytes):
        return f"{len(v)} bytes"
    if isinstance(v, list):
        return "{" + ", ".join(f"{n}: {show(x)}" for n, _, x in v)[:400] + "}"
    return repr(v)


def differences(path, a, b):
    if isinstance(a, list) and isinstance(b, list):
        if [t[:2] for t in a] != [t[:2] for t in b]:
            yield f"{path}: beta has {show(a)}, melon has {show(b)}"
            return
        for (name, _, x), (_, _, y) in zip(a, b):
            if name == "SizeOnDisk" and abs(x - y) * 20 <= x:
                continue
            if name not in IGNORED:
                yield from differences(f"{path}/{name}", x, y)
    elif a != b:
        if isinstance(a, bytes) and isinstance(b, bytes) and len(a) == len(b):
            where = [n for n in range(len(a)) if a[n] != b[n]]
            yield f"{path}: {len(where)} bytes differ, the first at {where[0]}: beta {a[where[0]]}, melon {b[where[0]]}"
        else:
            yield f"{path}: beta {show(a)}, melon {show(b)}"


def compare(beta, melon):
    a, b = read(beta), read(melon)
    found = [f"only {side} has {len(extra)}: {', '.join(extra[:4])}" for side, extra in (("beta", sorted(a.keys() - b.keys())), ("melon", sorted(b.keys() - a.keys()))) if extra]
    for name in sorted(a.keys() & b.keys()):
        found += differences(name, a[name], b[name])
    return len(a), found


def check(script):
    name = script.split()[1]
    folder = os.path.join(WORK, name)
    shutil.rmtree(folder, ignore_errors=True)
    saves = [os.path.join(folder, side) for side in ("beta", "melon")]
    for s in saves:
        os.makedirs(s)
    count, problem, tick = game.check(script, saves)
    entries, found = 0, []
    for n in range(script.split().count("quit")):
        snaps = [os.path.join(s, f"snap{n}") for s in saves]
        if not all(map(os.path.isdir, snaps)):
            found.append(f"quit {n + 1}: no save to compare")
            break
        size, differs = compare(*snaps)
        entries += size
        found += [f"quit {n + 1}: {d}" for d in differs]
    return count, problem, tick, entries, found, saves


def main():
    verbose = "-v" in sys.argv
    scripts = game.options([*session_cases.cases(), *journey_cases.sessions()])
    if not scripts:
        sys.exit("session: no case matches")
    game.build()
    failed = 0
    with ThreadPoolExecutor(2) as pool:
        for script, (count, problem, tick, entries, found, saves) in zip(scripts, pool.map(check, scripts)):
            bad = bool(problem or found)
            failed += bad
            print(f"{'FAIL' if bad else 'ok  '} {script.split()[1]:16} {count:6} lines, {script.split().count('quit')} saves with {entries} files and chunks", flush=True)
            if problem:
                print(f"     {problem}")
            for f in found[:None if verbose else 6]:
                print(f"     {f}")
            if len(found) > 6 and not verbose:
                print(f"     and {len(found) - 6} more in the saves")
            if verbose and tick is not None:
                for s in saves:
                    shutil.rmtree(s)
                    os.makedirs(s)
                game.explain(script, tick, saves)
    print(f"session: {len(scripts) - failed}/{len(scripts)} sessions identical")
    sys.exit(bool(failed))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf8", errors="replace")
    main()
