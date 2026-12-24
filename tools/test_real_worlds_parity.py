#!/usr/bin/env python
"""Harness: worlds that were really played. The real client and ours open copies of the same saved world and play the
same script in it.

    python tools/test_real_worlds_parity.py <folder> [-v] [--jobs=N] [part name regex ...]

Every world folder inside <folder> is played; <folder> itself is only read. The worlds belong to whoever made them, so
the output calls them world1, world2 and so on, and neither they nor their names or seeds belong in the repository.

Compared after every tick: all that tools/test_game_parity.py compares. Compared at every quit: the whole world folder,
as in tools/test_session_parity.py.
"""
import os, re, shutil, sys
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import test_game_parity as game
from oracle_lib import ROOT
from test_session_parity import compare

WORK = os.path.join(ROOT, ".local", "real-worlds")


def keys(which, turn, ticks):
    return [f"move {k} 1" for k in which] + [f"turn {turn} 0", f"tick {ticks}"] + [f"move {k} 0" for k in which]


def walk():
    for which, turn, ticks in (("f", 90, 120), ("fj", -300, 120), ("fl", 200, 80), ("j", 0, 40), ("fjr", 500, 120), ("fs", 40, 60), ("fj", -900, 160)):
        yield from keys(which, turn, ticks)


def dig():
    yield from ("revive", "give 0 278 1 0", "select 0", "tick 2")
    for look in ("0 80", "90 30", "200 45", "0 90"):
        yield from ("revive", f"look {look}", "press l", "hold l 1", "tick 90", "hold l 0", "tick 10")
    yield from ("give 1 4 20 0", "select 1", "look 45 70", "tick 2", "press r", "tick 10", "look 135 60", "press r", "tick 10")


def fight():
    yield from ("revive", "give 0 276 1 0", "select 0", "wear 0 313", "wear 1 312", "wear 2 311", "wear 3 310", "health 20")
    for n, mob in enumerate(("Zombie", "Spider", "Skeleton", "Creeper", "Pig", "Slime")):
        yield f"summon {mob} {(2, -2)[n % 2]} 1 {(1, -2, 2)[n % 3]}"
    for n in range(24):
        yield from ("revive", f"look {n * 75 % 360} 15", "press l", "tick 12")
    yield from ("revive", "give 2 261 1 0", "give 3 262 20 0", "select 2")
    for n in range(8):
        yield from ("revive", f"look {n * 100 % 360} 0", "press r", "tick 12")


# Each part starts from the world as it was found.
PARTS = {
    "stand": ("tick 2000", "quit", "open", "tick 200", "quit"),
    "play": ("revive", "tick 100", *walk(), "revive", *walk(), *dig(), *fight(), "tick 200", "quit", "open", "tick 200", "quit"),
    "night": ("revive", "time 14000", "tick 600", *fight(), "quit"),
}


def check(job):
    source, name, part = job
    folder = os.path.join(WORK, f"{name}-{part}")
    shutil.rmtree(folder, ignore_errors=True)
    saves = [os.path.join(folder, side) for side in ("beta", "melon")]

    def fresh():
        for s in saves:
            shutil.rmtree(s, ignore_errors=True)
            shutil.copytree(source, os.path.join(s, "w"))
    fresh()
    script = "\n".join([f"saved {name}-{part} 1", "difficulty 2", *PARTS[part]]) + "\n"
    lines, problem, tick = game.check(script, saves)
    entries, found = 0, []
    for n in range(PARTS[part].count("quit")):
        snaps = [os.path.join(s, f"snap{n}") for s in saves]
        if not all(map(os.path.isdir, snaps)):
            found.append(f"quit {n + 1}: no save to compare")
            break
        size, differs = compare(*snaps)
        entries += size
        found += [f"quit {n + 1}: {d}" for d in differs]
    ticks = sum(int(l.split()[1]) for l in PARTS[part] if l.startswith("tick "))
    return script, saves, fresh, ticks, lines, problem, tick, entries, found


def main():
    verbose = "-v" in sys.argv
    args = [a for a in sys.argv[1:] if not a.startswith("-")]
    if not args:
        sys.exit(__doc__)
    folder, wanted = args[0], args[1:]
    worlds = sorted(d for d in os.listdir(folder) if os.path.exists(os.path.join(folder, d, "level.dat")))
    jobs = [(os.path.join(folder, d), f"world{n + 1}", part) for n, d in enumerate(worlds) for part in PARTS]
    jobs = [j for j in jobs if not wanted or any(re.search(w, f"{j[1]}-{j[2]}") for w in wanted)]
    if not jobs:
        sys.exit("real worlds: nothing to play")
    game.build()
    failed = 0
    with ThreadPoolExecutor(next((int(a.split("=")[1]) for a in sys.argv if a.startswith("--jobs=")), 2)) as pool:
        for (_, name, part), (script, saves, fresh, ticks, lines, problem, tick, entries, found) in zip(jobs, pool.map(check, jobs)):
            failed += bool(problem or found)
            print(f"{'FAIL' if problem or found else 'ok  '} {name}-{part:6} {ticks:5} ticks, {lines:6} lines, {entries} files and chunks saved", flush=True)
            if problem:
                print(f"     {problem}")
            for f in found[:None if verbose else 6]:
                print(f"     {f}")
            if len(found) > 6 and not verbose:
                print(f"     and {len(found) - 6} more in the saves")
            if verbose and tick is not None:
                fresh()
                game.explain(script, tick, saves)
    print(f"real worlds: {len(jobs) - failed}/{len(jobs)} identical")
    sys.exit(bool(failed))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf8", errors="replace")
    main()
