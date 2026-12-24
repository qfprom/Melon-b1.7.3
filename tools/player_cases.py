"""Scripts for tools/player_harness.py, read by both PlayerOracle.java and player_probe.rs.

Each case is a list of commands, one per line, starting with "case <name> <seed> <difficulty>". The ground is
stone up to y=59 around the origin; see PlayerOracle.java for the commands. The first entity is the player.
"""
import random
from oracle_lib import SCALE, SEED

# More seeds for a deeper search: MELON_SCALE=10 runs ten times as many random walks, MELON_SEED=1 runs others.
FUZZ = SCALE
FIRST = SEED * 100000

GROUND = [1, 1, 1, 79, 88, 60, 44, 18, 12]
CLUTTER = [(1, 0), (44, 0), (44, 0), (53, 0), (53, 1), (67, 2), (67, 3), (88, 0), (81, 0), (30, 0), (30, 0), (65, 2), (65, 3),
           (65, 4), (65, 5), (79, 0), (85, 0), (78, 0), (78, 3), (78, 6), (9, 0), (9, 3), (8, 1), (8, 5), (8, 8), (9, 0), (10, 0),
           (51, 0), (20, 0), (18, 0), (37, 0), (90, 0), (26, 8), (60, 0), (93, 0)]
KEYS = ["", "f", "f", "f", "fj", "fj", "fl", "fr", "b", "bj", "l", "r", "s", "fs", "bs", "lrs", "j", "fjs", "flj"]
TOOLS = list(range(256, 260)) + list(range(267, 280)) + list(range(283, 287)) + list(range(290, 295)) + [359, 0, 3, 280]


def case(name, body, seed=1, difficulty=2):
    return f"case {name} {seed} {difficulty}\n" + "\n".join(body) + "\n"


def terrain(r, radius=7, density=0.22, palette=CLUTTER):
    out = []
    for x in range(-radius, radius + 1):
        for z in range(-radius, radius + 1):
            if r.random() < 0.35:
                out.append(f"{x},59,{z},{r.choice(GROUND)},0")
            for y in range(60, 64):
                if (x, z) != (0, 0) and r.random() < density:
                    b, m = r.choice(palette)
                    out.append(f"{x},{y},{z},{b},{m}")
    return "blocks " + " ".join(out)


def wander(r, ticks):
    out = []
    while ticks > 0:
        n = min(ticks, r.randint(1, 12))
        out += [f"keys {r.choice(KEYS)}", f"turn {r.uniform(-400, 400):.3f} {r.uniform(-150, 150):.3f}", f"tick {n}"]
        ticks -= n
    return out


def fuzz():
    for n in range(FIRST, FIRST + 60 * FUZZ):
        r = random.Random(1000000 + n)
        yield case(f"walk-{n}", [terrain(r), f"player 0.5 60 0.5 {r.uniform(-180, 180):.2f}", *wander(r, 160), "stats"], n, n % 4)
    for n in range(FIRST, FIRST + 30 * FUZZ):
        r = random.Random(2000000 + n)
        mobs = [f"mob {r.uniform(-3, 3):.3f} {r.uniform(60, 66):.3f} {r.uniform(-3, 3):.3f} {r.uniform(-180, 180):.2f}" for _ in range(4)]
        yield case(f"crowd-{n}", [terrain(r, density=0.1), "player 0.5 60 0.5 0", *mobs, *wander(r, 160)], n, n % 4)
    deep = [(9, 0)] * 6 + [(8, 1), (8, 2), (8, 4), (8, 6), (8, 7), (8, 8), (8, 9), (1, 0), (44, 0), (0, 0), (65, 3)]
    for n in range(FIRST, FIRST + 20 * FUZZ):
        r = random.Random(3000000 + n)
        yield case(f"water-{n}", [terrain(r, density=0.8, palette=deep), "player 0.5 60 0.5 0", "mob 2.5 61 1.5 0", *wander(r, 200), "stats"], n)
    hot = [(11, 0)] * 6 + [(10, 2), (10, 6), (1, 0), (51, 0), (9, 0), (0, 0)]
    for n in range(FIRST, FIRST + 12 * FUZZ):
        r = random.Random(4000000 + n)
        yield case(f"lava-{n}", [terrain(r, density=0.6, palette=hot), "player 0.5 60 0.5 0", "mob 2.5 61 1.5 0", "set 1 immune=1", *wander(r, 120)], n, 1 + n % 3)


def moves():
    yield case("math", ["math 20000 7"])
    yield case("stand", ["player 0.5 60 0.5 0", "tick 40"])
    yield case("run-jump", ["player 0.5 60 0.5 0", "keys f", "tick 20", "keys fj", "tick 40", "keys", "tick 20", "stats"])
    yield case("sneak-edge", ["blocks 0,60,0,1,0 0,61,0,1,0", "player 0.5 62 0.5 0", "tick 5", "keys fs", "tick 40", "keys fls", "tick 40", "keys rs", "tick 40", "keys f", "tick 30"])
    yield case("sneak-jump", ["blocks 0,60,0,1,0", "player 0.5 61 0.5 0", "keys fjs", "tick 40"])
    yield case("ice", ["fill -8 59 -8 8 59 8 79 0", "player 0.5 60 0.5 30", "keys f", "tick 20", "keys", "tick 40"])
    yield case("soul-sand-ice", ["fill -8 58 -8 8 58 8 79 0", "fill -8 59 -8 8 59 8 88 0", "player 0.5 60 0.5 30", "keys f", "tick 40", "keys fj", "tick 40"])
    yield case("ladder", ["fill 0 60 1 0 66 1 1 0", "fill 0 60 0 0 66 0 65 2", "player 0.5 60 0.5 0", "keys f", "tick 30", "keys", "tick 6", "keys s", "tick 10", "keys", "tick 60", "keys fj", "tick 80", "stats"])
    yield case("web", ["fill -1 60 1 1 62 2 30 0", "player 0.5 60 0.5 0", "keys f", "tick 60", "keys fj", "tick 30"])
    yield case("web-fall", ["fill 0 62 0 0 63 0 30 0", "player 0.5 75 0.5 0", "tick 90"])
    yield case("steps", ["blocks " + " ".join(f"{x},60,{z},{b},{m}" for z, (b, m) in enumerate([(0, 0), (44, 0), (1, 0), (53, 2), (0, 0), (67, 3), (44, 0), (88, 0)]) for x in range(-1, 2)), "player 0.5 60 0.5 0", "keys f", "tick 60", "keys b", "tick 60"])
    yield case("cactus", ["blocks 0,60,1,81,0", "player 0.5 60 0.5 0", "keys f", "tick 40"])
    yield case("portal", ["fill 0 60 0 0 62 0 90 0", "player 0.5 60 0.5 0", "tick 130", "keys f", "tick 30"])
    yield case("portal-travel", ["fill -1 60 3 1 62 3 90 0", "player 0.5 60 0.5 0", "tick 25", "keys f", "tick 12", "keys", "tick 100", "keys f", "tick 30"])
    yield case("wall", ["fill -3 60 2 3 62 2 1 0", "player 0.5 60 0.5 20", "keys f", "tick 40", "keys fl", "tick 20"])
    yield case("squeeze", ["blocks 0,60,0,1,0 0,61,0,1,0 1,60,0,1,0", "player 0.4 60 0.6 0", "tick 40"])
    yield case("stop-dead", ["blocks 0,60,2,1,0", "player 0.5 60 0.5 10", "set 0 slides=0", "keys f", "tick 20", "keys fj", "tick 20"])
    yield case("bed-walk", ["blocks 0,60,1,26,0 0,60,2,26,8", "player 0.5 60 -0.5 0", "keys fj", "tick 40"])


def harm():
    for n, h in enumerate([2.9, 3.1, 4, 6, 10, 17, 22.9, 23.5, 40]):
        yield case(f"fall-{h}", [f"player 0.5 {60 + h} 0.5 0", f"mob 3.5 {60 + h} 3.5 0", "tick 90", "stats"], n)
    yield case("fall-water", ["blocks 0,60,0,9,0 0,61,0,9,0", "player 0.5 90 0.5 0", "tick 120", "stats"])
    yield case("fall-steer", ["player 0.5 70 0.5 0", "keys f", "tick 40", "keys fj", "tick 20", "stats"])
    yield case("drown", ["fill -1 60 -1 1 66 1 9 0", "fill -1 67 -1 1 67 1 1 0", "player 0.5 60 0.5 0", "mob 1.5 60 0.5 0", "tick 700"])
    yield case("breathe", ["fill -1 60 -1 1 63 1 9 0", "player 0.5 60 0.5 0", "tick 200", "keys j", "tick 60", "keys", "tick 100"])
    yield case("suffocate", ["player 0.5 60 0.5 0", "mob 3.5 60 0.5 0", "tick 3", "fill -1 60 -1 4 62 1 1 0", "tick 260"])
    yield case("void", ["fill 0 0 0 0 59 0 0 0", "player 0.5 20 0.5 0", "tick 160"])
    yield case("burn", ["player 0.5 60 0.5 0", "mob 3.5 60 0.5 0", "set 0 fire=300", "set 1 fire=300", "tick 320"])
    yield case("fire-touch", ["blocks 0,60,0,51,0 3,60,0,51,0", "player 0.5 60 0.5 0", "mob 3.5 60 0.5 0", "tick 60", "keys f", "tick 60"])
    yield case("fire-water", ["blocks 0,60,3,9,0 0,60,4,9,0", "player 0.5 60 0.5 0", "set 0 fire=300", "keys f", "tick 40"])
    yield case("lava-bath", ["fill -1 60 -1 1 61 1 11 0", "player 0.5 60 0.5 0", "mob 1.5 60 0.5 0", "tick 160"])
    yield case("peaceful", ["player 0.5 60 0.5 0", "set 0 health=3", "tick 420", "hit 0 monster 2 2 6", "hit 0 none 0 0 6"], 1, 0)
    for difficulty in range(4):
        for kind in ["none", "mob", "monster", "arrow", "arrowof", "player"]:
            r = random.Random(f"{difficulty}{kind}")
            body = ["player 0.5 60 0.5 40", "mob 3.5 60 0.5 90", "tick 2"]
            for n in range(12):
                who = n % 3 == 2
                body += [f"hit {int(who)} {kind} {r.uniform(-2, 3):.3f} {r.uniform(-2, 3):.3f} {r.randint(0, 7)}", f"tick {r.choice([0, 1, 5, 9, 11, 14, 25])}"]
            yield case(f"hit-{kind}-{difficulty}", body + ["tick 40", "stats"], difficulty + 5, difficulty)
    yield case("hit-inside", ["player 0.5 60 0.5 40", "tick 1", "hit 0 mob 0.5 0.5 1", "tick 30"], 3)
    for n, first in enumerate([298, 302, 306, 310, 314]):
        body = ["player 0.5 60 0.5 0", *[f"slot {100 + k} {first + 3 - k} 1 {7 * k}" for k in range(4)], "tick 1"]
        for k in range(14):
            body += [f"hit 0 mob 2 1 {1 + k % 6}", "inventory", "tick 21"]
        yield case(f"armour-{n}", body, n)
    yield case("armour-breaks", ["player 0.5 60 0.5 0", "slot 102 299 1 47", "slot 101 316 1 90", "tick 1", *["hit 0 mob 2 1 4", "tick 21", "inventory"] * 5])
    items = ["slot 0 268 1 5", "slot 3 1 64 0", "slot 9 297 3 0", "slot 35 263 7 1", "slot 100 301 1 3"]
    yield case("death", ["player 0.5 60 0.5 70", *items, "tick 2", "hit 0 monster 2 0.2 40", "inventory", "tick 30", "stats"], 9)
    yield case("death-notch", ["player 0.5 60 0.5 70 Notch", "tick 2", "hit 0 none 0 0 40", "tick 5"], 9)
    yield case("death-mob", ["player 0.5 60 0.5 70", "mob 2.5 60 0.5 0", "tick 2", "hit 1 player 2 0.2 40", "tick 30"], 9)
    yield case("heal", ["player 0.5 60 0.5 0", "set 0 health=5", "heal 0 4", "heal 0 30", "tick 3"])


def deeds():
    for n, item in enumerate([0, 268, 272, 267, 276, 283, 270, 271, 269, 278, 290, 280]):
        yield case(f"attack-{item}", ["player 0.5 60 0.5 0", f"slot 0 {item} 1 0" if item else "slot 0 0 0 0", "mob 0.5 60 2.5 0", "tick 3", "attack 1", "inventory", "tick 12", "keys j", "tick 9", "attack 1", "inventory", "tick 40", *["attack 1", "tick 15"] * 6, "inventory", "stats"], n)
    yield case("attack-breaks", ["player 0.5 60 0.5 0", "slot 0 268 1 58", "mob 0.5 60 2.5 0", "tick 3", "attack 1", "inventory", "tick 12", "attack 1", "inventory"])
    yield case("ride", ["player 0.5 60 0.5 0", "mob 0.5 60 2.5 50", "tick 3", "mount 1", "keys f", "tick 20", "turn 100 20", "set 1 yaw=-120 my=0.8", "tick 30", "mount 1", "tick 20", "mount 1", "tick 3", "mount -1", "tick 10", "stats"])
    yield case("ride-death", ["player 0.5 60 0.5 0", "mob 0.5 60 2.5 50", "tick 3", "mount 1", "tick 3", "hit 1 none 0 0 50", "tick 40"])
    yield case("ride-fall", ["player 0.5 71.62 0.5 0", "mob 0.5 75 0.5 50", "mount 1", "tick 60"])
    yield case("throw", ["player 0.5 60 0.5 0", "slot 0 263 2 1", "tick 2", "throw", "inventory", "turn 200 -100", "throw", "throw", "inventory"], 4)

    aims = random.Random(5)
    for n in range(12):
        body = [terrain(aims, 4, 0.15, [(1, 0), (20, 0), (18, 0), (17, 0)]), "player 0.5 60 0.5 0", *[f"mob {aims.uniform(-4, 4):.3f} {aims.uniform(60, 62):.3f} {aims.uniform(-4, 4):.3f} 0" for _ in range(5)], "tick 2"]
        for _ in range(40):
            body += [f"turn {aims.uniform(-600, 600):.3f} {aims.uniform(-300, 300):.3f}", "aim 1", f"aim {aims.random():.3f}"]
        yield case(f"aim-{n}", ["quiet 0", *body], n)

    for side, (dx, dz) in enumerate([(0, 1), (-1, 0), (0, -1), (1, 0)]):
        bed = f"blocks 0,60,0,26,{side} {dx},60,{dz},26,{side + 8}"
        at = "player 1.5 60 1.5 0"
        yield case(f"bed-{side}", [bed, at, "tick 2", "bed 0 60 0", "dark 11", "bed 0 60 0", "tick 50", "slept", "tick 60", "slept", "wakeall", "slept", f"block {dx} 60 {dz}", "tick 20"], side)
        yield case(f"bed-morning-{side}", [bed, at, "dark 11", "tick 2", f"bed {dx} 60 {dz}", "tick 30", "dark 0", "tick 20"], side)
        yield case(f"bed-hit-{side}", [bed, at, "dark 11", "tick 2", "bed 0 60 0", "tick 30", "hit 0 monster 2 2 3", "tick 20"], side)
        yield case(f"bed-gone-{side}", [bed, at, "dark 11", "tick 2", "bed 0 60 0", "tick 30", f"blocks {dx},60,{dz},0,0", "tick 20"], side)
        yield case(f"bed-beside-{side}", [bed, "blocks 1,60,1,1,0 -1,59,0,0,0 0,61,-1,20,0", at, *[f"beside 0 60 0 {k}" for k in range(16)]], side)
        yield case(f"bed-stale-{side}", [f"blocks 0,60,0,26,{side} {dx},60,{dz},26,{side + 12}", at, "dark 11", "tick 2", "bed 0 60 0", "tick 5"], side)
        yield case(f"bed-walled-{side}", [bed, "fill -3 62 -3 3 62 3 1 0", "fill -3 61 -3 3 61 3 1 0", at, "dark 11", "tick 2", "bed 0 60 0", "tick 5", "wakeall", "tick 5"], side)
    yield case("bed-again", ["blocks 0,60,0,26,0 0,60,1,26,8", "player 1.5 60 1.5 0", "dark 11", "tick 2", "bed 0 60 0", "tick 5", "bed 0 60 0", "tick 5"])
    yield case("bed-far", ["blocks 0,60,0,26,0 0,60,1,26,8", "player 4.5 60 0.5 0", "dark 11", "tick 2", "bed 0 60 0", "tick 2"])
    yield case("bed-half", ["blocks 0,60,0,26,0", "player 1.5 60 0.5 0", "dark 11", "tick 2", "bed 0 60 0", "tick 2"])


def digging():
    for item in TOOLS:
        hold = [f"slot 0 {item} 1 0"] if item else []
        yield case(f"strength-{item}", ["player 0.5 60 0.5 0", *hold, "strength", "tick 20", "strength", "fill 0 60 0 0 62 0 9 0", "tick 1", "strength", "keys j", "tick 14", "strength"])
    blocks = [1, 2, 3, 4, 12, 17, 18, 20, 30, 35, 42, 48, 50, 73, 82, 89]
    for item in [0, 269, 270, 271, 268, 274, 257, 278, 285, 359, 290]:
        body = ["player 0.5 60 0.5 0", *([f"slot 0 {item} 1 0"] if item else []), "tick 20", "quiet 1"]
        for b in blocks:
            body += [f"blocks 2,60,0,{b},0", "release", "dig 2 60 0 4 900", "inventory"]
        yield case(f"dig-{item}", body)
    yield case("dig-steps", ["player 0.5 60 0.5 0", "tick 20", "blocks 2,60,0,3,0 2,60,1,3,0", "dig 2 60 0 4 40", "dig 2 60 1 4 40", "release", "blocks 2,60,2,12,0", "dig 2 60 2 1 10", "dig 2 60 2 1 40"])
    yield case("dig-fire", ["player 0.5 60 0.5 0", "tick 20", "blocks 2,60,0,1,0 2,61,0,51,0", "dig 2 60 0 1 3", "block 2 61 0"])

