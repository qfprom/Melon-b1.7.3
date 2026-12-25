#!/usr/bin/env python
"""Harness: play, save and quit to the title, end the program, start it again. The real client and the one that people
play do the same with keys and mouse, as in tools/test_live_parity.py, each in a game folder of its own with the world,
options.txt and the statistics.

    python tools/test_restart_parity.py [name ...]

Compared in each run of the program: all that tools/test_live_parity.py compares, which includes every statistic, and so
what was read back. Compared after each run: the saved world as in tools/test_session_parity.py, options.txt, and the
names and contents of the statistics files. From the second run on, both programs also start once from copies of the
other one's folder, and have to go on the same from there.
"""
import json, os, re, shutil, sys
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import test_game_parity as game
import test_live_parity as live
import test_session_parity as session
from game_cases import HALL
from journey_cases import BACK, INTO, PORTAL
from oracle_lib import ROOT

WORK = os.path.join(ROOT, ".local", "restart-parity")
LEAVE = ("tap 1", "tick 3", "point button 1", "mouse 0 1", "mouse 0 0", "leave")
FOG = 33
# Numbers of the statistics "times mined" and "times made", to which the item is added.
MINED, MADE = 0x1000000, 0x1010000


def cut(slot, id, meta=0):
    """Hit a plant in front with what is in this slot."""
    return (f"block 0 0 2 {id} {meta}", f"select {slot}", "look 0 40", "tick 2", "press l", "tick 6")


def cases():
    """Name, seed, statistics that have to be there in the end, and the script of each run of the program."""
    # Shears, a piston and a trapdoor have no line in the jar's list of statistics, and neither has mined tall grass.
    shears = ("give 0 265 2 0", "inventory", "tick 2", "click 36 0 0", "click 2 1 0", "click 3 1 0", "tick 1", "click 0 0 0", "click 37 0 0", "close", "tick 2")
    yield "shears", 301, {MADE + 359, MINED + 31, MINED + 37}, [
        ("difficulty 0", *HALL, f"tap {FOG}", "tick 5", *shears, *cut(1, 31, 1), *cut(5, 31, 1), *cut(5, 37), "tick 60"),
        ("tick 20", f"tap {FOG}", "tick 2", *cut(1, 31, 2), *cut(5, 38), "tick 20"),
        ("tick 30",),
    ]
    bench = ("block 0 0 2 58 0", "select 3", "look 0 30", "tick 2", "press r", "tick 4")
    trapdoor = ("give 0 5 6 0", "tick 1", "click 37 0 0", *(f"click {n} 1 0" for n in (1, 2, 3, 4, 5, 6)), "tick 1", "click 0 0 0", "click 38 0 0")
    yield "workbench", 302, {MADE + 96}, [
        ("difficulty 2", *HALL, *bench, *trapdoor, "close", "tick 5", "move f 1", "tick 30", "move f 0", "health 20", f"tap {FOG}", "tick 130"),
        ("difficulty 2", "tick 20", "press l", "tick 10", "drop", "tick 20", "health 0", "tick 30", "respawn", "tick 10"),
        ("difficulty 2", "tick 20", f"tap {FOG}", "tick 10"),
    ]
    # Loaded in rain, and in and out of the Nether in rain: Beta works out the darkness of the sky before the rain goes on,
    # so in the first tick mobs appear as under a clear sky.
    rain = ("time 6000", "rain 9000 1", "tick 130")
    yield "thunder", 303, set(), [("difficulty 3", *rain), ("difficulty 3", "health 20", "tick 40"), ("difficulty 3", "health 20", "tick 25")]
    yield "rain-portal", 304, set(), [
        ("difficulty 3", *HALL, *rain, "health 20", *PORTAL, *INTO, "health 20", *BACK, "move f 0", "move b 0", "health 20", "tick 10"),
        ("difficulty 3", "health 20", "tick 40"),
    ]


def statistics(home):
    """The files, and of each who it is for and every number in it. Beta writes the numbers in no particular order.

    Of the older copy only the name counts: Beta writes both files again whenever a screen opens or closes, even if no
    number changed, so its copy is as new as the file itself. See docs/KNOWN_DIFFERENCES.md.
    """
    out = {}
    folder = os.path.join(home, "stats")
    for name in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        if name.endswith(".old"):
            out[name] = "a copy"
            continue
        with open(os.path.join(folder, name), encoding="utf8") as f:
            data = json.load(f)
        out[name] = data.get("user"), sorted((int(k), v) for entry in data["stats-change"] for k, v in entry.items())
    return out


def text(home, name):
    path = os.path.join(home, name)
    return open(path, encoding="utf8", newline="").read() if os.path.exists(path) else None


def compare(beta, melon):
    _, found = session.compare(os.path.join(beta, "w"), os.path.join(melon, "w"))
    a, b = statistics(beta), statistics(melon)
    if a != b:
        names = [n for n in sorted(a.keys() | b.keys()) if a.get(n) != b.get(n)]
        found.append(f"stats/{names[0]}: beta {a.get(names[0])}, melon {b.get(names[0])}")
    if not a:
        found.append("no statistics were saved")
    if (x := text(beta, "options.txt")) != (y := text(melon, "options.txt")):
        found.append(f"options.txt: beta {x!r}, melon {y!r}")
    return found


def check(case):
    name, seed, wanted, runs = case
    folder = os.path.join(WORK, name)
    shutil.rmtree(folder, ignore_errors=True)
    homes = [os.path.join(folder, side) for side in ("beta", "melon")]
    for home in homes:
        os.makedirs(home)
    lines, problems = 0, []
    for n, run in enumerate(runs, 1):
        script = live.as_events("\n".join((f"home {name}-{n} {seed}", *run, *LEAVE)) + "\n")
        starts = [("", homes)]
        if n > 1:
            swapped = [os.path.join(folder, f"{side}-goes-on-{n}") for side in ("beta", "melon")]
            for home, copy in zip(reversed(homes), swapped):
                shutil.copytree(home, copy)
            starts.insert(0, (" in the other's folder", swapped))
        for where, saves in starts:
            count, problem, _ = live.check(script, saves)
            lines += count
            problems += [f"run {n}{where}: {p}" for p in ([problem] if problem else compare(*saves))]
        if problems:
            break
    counted = {n for n, _ in statistics(homes[0]).get("stats_player_unsent.dat", (None, []))[1]}
    if missing := wanted - counted:
        problems.append(f"the script did not do what it is for: Beta has no statistics {sorted(missing)}")
    return lines, problems


def main():
    wanted = [c for c in cases() if not sys.argv[1:] or any(re.search(w, c[0]) for w in sys.argv[1:])]
    if not wanted:
        sys.exit("restart: no case matches")
    live.use_live_probe()
    game.build()
    failed = 0
    with ThreadPoolExecutor(2) as pool:
        for (name, _, _, runs), (lines, problems) in zip(wanted, pool.map(check, wanted)):
            failed += bool(problems)
            print(f"{'FAIL' if problems else 'ok  '} {name:12} {len(runs)} runs of the program, {lines} lines", flush=True)
            for p in problems[:8]:
                print(f"     {p[:1500]}")
    print(f"restart: {len(wanted) - failed}/{len(wanted)} games go on as in Beta")
    sys.exit(failed > 0)


if __name__ == "__main__":
    main()
