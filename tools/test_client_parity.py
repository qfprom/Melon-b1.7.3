"""Harness: a random stream of server packets and player actions through our headless client and the game's own.

Compares, tick by tick, every packet that the client sends and its state: windows, cursor, other players with their
glided position bit by bit, blocks with predictions and reverts, time, health, weather.
The screen that waits for the terrain takes part: it sends keep-alives and reads the connection before the world does.
Exit 0 on parity. Usage: python tools/test_client_parity.py [seed] [ticks]
"""
import os, subprocess, sys
from oracle_lib import JAR, OUT, ROOT, compile_oracles
from test_server_session_parity import LWJGL


def split(lines):
    """Per tick: (sent packets, state)."""
    ticks, sent, state = [], [], None
    for line in lines:
        if line.startswith("O "):
            sent.append(line[2:])
        elif line.startswith("S "):
            state = dict(part.split("=", 1) for part in line[2:].split(" "))
        elif line == "T":
            ticks.append((sent, state))
            sent, state = [], None
        elif line.startswith("X "):
            ticks.append((["crash " + line], None))
    return ticks


def main():
    seed = sys.argv[1] if len(sys.argv) > 1 else "1"
    ticks = sys.argv[2] if len(sys.argv) > 2 else "600"
    compile_oracles()
    probe = subprocess.run(["cargo", "run", "-q", "-p", "melon-core", "--example", "client_probe", "--", seed, ticks],
                           cwd=ROOT, capture_output=True, text=True, timeout=900)
    if probe.returncode:
        sys.exit("the probe failed: " + probe.stderr[-800:])
    probe = probe.stdout.splitlines()
    script = [l for l in probe if l[0] in "BAPNT"]
    # Our results follow the end of the tick in the probe's output, and come before it in the game's.
    ours, current = [], None
    for line in probe:
        if line == "T":
            current = []
            ours.append(current)
        elif line[0] in "OS":
            current.append(line)
    ours = split([l for part in ours for l in part + ["T"]])
    run = subprocess.run(["java", "-cp", os.pathsep.join([JAR, OUT] + LWJGL), "ClientOracle"], input="\n".join(script) + "\n",
                         capture_output=True, text=True, timeout=300)
    game = split(run.stdout.splitlines())
    bad, values = [], 0
    for tick, (a, b) in enumerate(zip(ours, game)):
        if a[0] != b[0]:
            bad.append(f"tick {tick}: sent ours {a[0]} game {b[0]}")
        mine, real = a[1] or {}, b[1] or {}
        values += len(a[0]) + len(real)
        for key in sorted(mine.keys() | real.keys()):
            if mine.get(key) != real.get(key):
                bad.append(f"tick {tick}: {key} ours {mine.get(key)} game {real.get(key)}")
    if len(ours) != len(game) or len(ours) != int(ticks):
        bad.append(f"ticks: ours {len(ours)}, game {len(game)}\n{run.stderr[-1500:]}")
    print(f"client: seed {seed}, {len(game)} ticks, {values} values compared, {len(bad)} mismatches")
    print("\n".join(b[:700] for b in bad[:12]))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
