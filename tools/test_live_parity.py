"""The client that people play against the real one: the games of tools/game_cases.py, and some more, played with key
and mouse events through the client's own frame, tick, interface and single player session, against the tick of the
jar's `Minecraft` (tools/oracle/game/GameOracle.java), and the whole state compared after every tick. Halfway to the
next tick, what the player sees is compared as well: the camera, and all entities, tile entities, the thing in hand,
the tints over the picture and the figure in the inventory, as Beta's own drawing makes them on a recording GL11
(tools/oracle/live/LiveEyes.java). Each layer of vertices is put into a few numbers: how many, and for position,
texture and colour the mean and the spread.

    python tools/test_live_parity.py [-v] [name ...]

tools/test_game_parity.py plays the same games on the core alone, which has an input path of its own. Our side is
crates/client/examples/live_probe.rs. The land, the sky, particles and the sound card are left out on both sides.
"""
import glob, os, re, sys
import test_game_parity as game
from game_cases import cases, live_cases
from oracle_lib import ROOT
import hands_cases, live_goals

KEYS = {**dict(zip("fblrjs", (17, 31, 30, 32, 57, 42))), "drop": 16, "inventory": 18, "escape": 1}


def tap(key):
    return [f"key {key} 1", f"key {key} 0"]


def as_events(script):
    """The script with single key and mouse events instead of what they stand for."""
    out, down = [], set()
    lines = script.splitlines()
    for n, line in enumerate(lines):
        w = line.split()
        if w[0] == "press":
            button = "lrm".index(w[1])
            held = lines[n + 1:n + 2] == [f"hold {w[1]} 1"]
            out += [f"mouse {button} 1"] + ([] if held else [f"mouse {button} 0"])
            down |= {button} if held else set()
        elif w[0] == "hold":
            button, on = "lrm".index(w[1]), w[2] == "1"
            if on != (button in down):
                out.append(f"mouse {button} {w[2]}")
            down ^= {button} if on != (button in down) else set()
        elif w[0] == "move":
            out.append(f"key {KEYS[w[1]]} {w[2]}")
        elif w[0] == "select":
            out += tap(2 + int(w[1]))
        elif w[0] in ("drop", "inventory"):
            out += tap(KEYS[w[0]])
        elif w[0] == "click":
            # The pointer finds the slot when the event is made, and shift counts when the tick reads it.
            click = [f"point slot {w[1]}", f"mouse {w[2]} 1", f"mouse {w[2]} 0", "tick 1"]
            out += ["key 42 1", *click, "key 42 0"] if w[3] == "1" else click
        elif w[0] == "close":
            out += ["escape", "tick 1"]
        elif w[0] in ("button", "done"):
            out += [f"point {line}" if w[0] == "button" else "point button 0", "mouse 0 1", "mouse 0 0", "tick 1"]
        elif line == "tick 0":
            out.append("tick 1")  # The screen of the dead opens in the tick after.
        elif w[0] == "respawn":
            out += ["point button 1", "mouse 0 1", "mouse 0 0", "tick 1"]
        elif w[0] in ("try-respawn", "revive"):
            out += ["if-over point button 1", "if-over mouse 0 1", "if-over mouse 0 0", "tick 1"]
        elif w[0] == "try-click":
            # Without a window this is a click in the world.
            click = [f"point slot {w[1]}", f"mouse {w[2]} 1", f"mouse {w[2]} 0", "tick 1"]
            out += ["key 42 1", *click, "key 42 0"] if w[3] == "1" else click
        elif w[0] == "tap":
            out += tap(w[1])
        elif w[0] == "write":
            # Down to the line, the letters, and up again.
            out += tap(208) * int(w[1]) + [e for c in w[2] for e in (f"key 30 1 {c}", "key 30 0")] + tap(200) * int(w[1])
        elif w[0] == "type":
            out += [e for c in w[1] for e in (f"key 30 1 {c}", f"key 30 0")]  # Only the character counts.
        else:
            out.append(line)
    return "\n".join(out) + "\n"


def java_sources():
    """The game's stand-ins, with the recording GL11 of the entity drawing instead of the empty one."""
    of = lambda pattern: glob.glob(os.path.join(ROOT, "tools/oracle", pattern), recursive=True)
    return [p for p in of("game/*.java") if os.path.basename(p) != "GL11.java"] + of("models/**/*.java") + of("live/**/*.java") + of("trace/*.java")


# Places in the jar whose sounds were the same on both sides, and places that were reached without a sound.
RECEIVED, SILENT = set(), set()

# A known difference, see "whatever was last set on the shared block" in docs/KNOWN_DIFFERENCES.md. The core harness plays it.
LEFT_OUT = {"arrow-at-piston": "Beta's drawing of a moving piston changes the box that arrows hit"}

# In units of 1e-5: a little for f32 against f64, and one step of a colour byte.
PLACE, TEXTURE, COLOR = 60, 3, 420


def sees_same(a, b):
    """Two `view` lines, number by number."""
    a, b = a.split(), b.split()
    names = 4 if a[1] in ("entities", "hand", "overlays", "figure") and len(a) > 18 else 2
    # With F3 on, a number floats over each mob: how many entities the program had made before. Beta counts
    # particles as well, so the digits, how many there are, and the width of the plates behind them differ.
    # Only how they are drawn and their height and colour are compared.
    is_number = a[1] == "entities" and a[2].startswith(("font/default.png|770,771", "|770,771|off|nowrite"))
    if is_number:
        a[3:4] = b[3:4] = ["any"]
    if len(a) != len(b) or a[:names] != b[:names]:
        return False
    for k, (x, y) in enumerate(zip(map(int, a[names:]), map(int, b[names:]))):
        if is_number and (k < 2 or 3 < k < 10):
            continue
        limit = PLACE + abs(x) * 2e-5 if names == 2 or k < 6 else TEXTURE if k < 10 else COLOR
        if abs(x - y) > limit:
            return False
    return True


def check(script, saves=(".", ".")):
    """The state and what is seen, each with its first difference, because a wrong picture does not spoil the game."""
    beta, melon, java, ours = game.play(script, saves=saves)
    if java.returncode or any(l.startswith("ERROR") for l in beta):
        return len(beta), "oracle failed: " + " ".join(l for l in beta if l.startswith("ERROR")) + java.stderr[-1500:], None
    if ours.returncode:
        return len(beta), "probe crashed: " + ours.stderr.strip()[-600:], None
    facts, all_of_beta = [l.split(" ", 4)[4] for l in beta if l.startswith("  did ")], beta
    beta = [l for l in beta if not l.startswith("  did ")]
    problems, ticks = [], []
    sides = [by_tick(side) for side in (beta, melon)]
    for what, same in (("state", str.__eq__), ("sound", str.__eq__), ("view", sees_same)):
        wrong = []
        for tick in range(max(map(len, sides))):
            a, b = (side[tick][what] if tick < len(side) else [] for side in sides)
            # We collect fishing lines apart from the triangles; both are solid, so the order does not show.
            if what == "view":
                a, b = (sorted(s, key=lambda l: (l.split()[1] != "entities", l.startswith("  view entities line"))) for s in (a, b))
            if len(a) != len(b) or not all(x == y or same(x, y) for x, y in zip(a, b)):
                k = next((k for k in range(min(len(a), len(b))) if a[k] != b[k] and not same(a[k], b[k])), min(len(a), len(b)))
                wrong.append((tick, *(side[k] if k < len(side) else "<none>" for side in (a, b))))
        if wrong:
            tick, a, b = wrong[0]
            told = game.describe(a, b) if what == "state" else f"{a.strip()} / {b.strip()}"
            problems.append(f"\n     {what} in {len(wrong)} ticks, first {tick}: {told}")
            ticks.append(tick)
        elif what == "sound":
            RECEIVED.update(fact[6:] for fact in facts if fact.startswith("sound "))
            SILENT.update(fact[7:] for fact in facts if fact.startswith("silent "))
    if script.startswith("case ") and (short := live_goals.missed(script, all_of_beta)):
        problems.append("\n     Beta did not do what the script is for: " + ", ".join(short))
    missed = [l for l in ours.stderr.splitlines() if "outside loaded chunks" in l]
    return len(beta), "".join(problems) or (missed and missed[0]), min(ticks, default=None)


def never_received():
    """Places of tools/sound_events.tsv whose sound no game of this run let our client hear in the same tick as Beta."""
    with open(os.path.join(ROOT, "tools", "sound_events.tsv"), encoding="utf8") as f:
        rows = [line.rstrip("\n").split("\t") for line in f if not line.startswith("#")][1:]
    return [f"{place} ({'reached, but it makes no sound' if place in SILENT else sound})" for place, sound, *_ in rows if place not in RECEIVED]


def by_tick(side):
    """Lines of each tick, by what they are about."""
    ticks = [dict(state=[], sound=[], view=[])]
    for line in side:
        if line.startswith("t ") and not line.startswith("t 0 "):
            ticks.append(dict(state=[], sound=[], view=[]))
        kind = line[2:7].strip()
        ticks[-1][kind if line.startswith("  ") and kind in ("sound", "view") else "state"].append(line)
    return ticks


def use_live_probe():
    game.PROBE = os.path.join(os.path.dirname(game.PROBE), "live_probe" + (".exe" if os.name == "nt" else ""))
    game.EXAMPLE = ("melon-client", "live_probe")
    game.JAVA_FLAGS = ["-Dlive=true"]
    game.CLASSES = os.path.join(ROOT, ".local", "oracle-live")
    game.java_sources = java_sources


if __name__ == "__main__":
    use_live_probe()
    game.check = check
    game.cases = lambda: [as_events(c) for c in [*cases(), *live_cases(), *hands_cases.cases()] if c.split()[1] not in LEFT_OUT]
    print(*(f"left out  {name}: {why}" for name, why in LEFT_OUT.items()), sep="\n")
    try:
        game.main("live")
    finally:
        print("live: places of tools/sound_events.tsv that no game compares:", "; ".join(never_received()) or "none")
