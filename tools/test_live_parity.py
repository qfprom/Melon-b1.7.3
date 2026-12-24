"""The client that people play against the real one: the games of tools/game_cases.py, and some more, played with key
and mouse events through the client's own frame, tick, interface and single player session, against the tick of the
jar's `Minecraft` (tools/oracle/game/GameOracle.java), and the whole state compared after every tick.

    python tools/test_live_parity.py [-v] [name ...]

tools/test_game_parity.py plays the same games on the core alone, which has an input path of its own. Our side is
crates/client/examples/live_probe.rs. Drawing and the sound card are left out on both sides.
"""
import os, re, sys
import test_game_parity as game
from game_cases import cases, live_cases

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
            out += tap(KEYS["escape"]) + ["tick 1"]
        elif w[0] == "button":
            out += [f"point {line}", "mouse 0 1", "mouse 0 0", "tick 1"]
        elif w[0] == "respawn":
            out += ["point button 1", "mouse 0 1", "mouse 0 0", "tick 1"]
        elif w[0] == "tap":
            out += tap(w[1])
        else:
            out.append(line)
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    game.PROBE = os.path.join(os.path.dirname(game.PROBE), "live_probe" + (".exe" if os.name == "nt" else ""))
    game.EXAMPLE = ("melon-client", "live_probe")
    game.JAVA_FLAGS = ["-Dlive=true"]
    game.cases = lambda: [as_events(c) for c in [*cases(), *live_cases()]]
    game.main("live")
