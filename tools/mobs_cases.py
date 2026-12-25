"""Scripts for the mob harness. The same text drives the real jar (MobsOracle) and Melon (mobs_probe).

Commands, one per line (see MobsOracle.run for the authority):
  case <name>                                   start afresh
  world <seed> <time> <difficulty> <chunk radius> <ground height> <nether>
  fill x0 y0 z0 x1 y1 z1 id meta                blocks, before `go` only
  go <seed> [keep]                              light the world, seed every random source; keep the spawner's set
  player x y z [name] / mob Kind x y z yaw [option=value ...]
  tick n / state / quiet 0|1                    run, dump, drop sounds and particles from the output
  hit mob damage attacker|-1 / use mob item count damage / ride a b|-1 / move mob x y z / bolt mob
  path mob x y z range / pathto a b range / canspawn mob
  remote / status mob n                         the world of a client on a server, and its packets
  storm / spawn hostile peaceful rounds / ambush / spawner x y z Kind delay / clear / order / visit x z ...
  save mob / reload mob
Entities are numbered in the order they appear.
"""
from oracle_lib import SCALE, SEED, rng as seeded

NIGHT, NOON = 18000, 6000
WALKERS = ["Pig", "Sheep", "Cow", "Chicken", "Wolf", "Zombie", "Skeleton", "Spider", "Creeper", "PigZombie"]
ALL = WALKERS + ["Giant", "Slime", "Ghast", "Squid", "Monster"]
STONE, GRASS, WATER, LAVA, GLOW = 1, 2, 9, 11, 89


def case(name, *lines, seed=1, time=NIGHT, difficulty=2, radius=3, height=20, build=(), nether=0):
    seed += SEED * 1000003
    return "\n".join([f"case {name}", f"world {seed} {time} {difficulty} {radius} {height} {nether}", *build, f"go {seed * 31 + 7}", *lines]) + "\n"


def rough(rng, y=20, span=12, n=60, extra=()):
    """Steps, walls, pits and puddles around the origin. The middle stays free."""
    out = []
    for _ in range(n):
        x, z = rng.randint(-span, span), rng.randint(-span, span)
        if abs(x) < 2 and abs(z) < 2:
            continue
        kind = rng.choice(["bump", "wall", "pit", "pool", "roof", *extra])
        w, d = rng.randint(0, 2), rng.randint(0, 2)
        if kind == "bump":
            out.append(f"fill {x} {y} {z} {x + w} {y} {z + d} {STONE} 0")
        elif kind == "wall":
            out.append(f"fill {x} {y} {z} {x + w} {y + rng.randint(1, 3)} {z} {STONE} 0")
        elif kind == "pit":
            out.append(f"fill {x} {y - rng.randint(1, 5)} {z} {x + w} {y - 1} {z + d} 0 0")
        elif kind == "pool":
            out.append(f"fill {x} {y - 1} {z} {x + w} {y - 1} {z + d} {WATER} 0")
        elif kind == "lava":
            out.append(f"fill {x} {y - 1} {z} {x + w} {y - 1} {z + d} {LAVA} 0")
        elif kind == "roof":
            out.append(f"fill {x} {y + 2} {z} {x + w} {y + 2} {z + d} {STONE} 0")
    return out


# Blocks that treat what stands in or on them in some way of their own, or have an odd shape.
CLUTTER = [(1, 0), (2, 0), (12, 0), (18, 0), (20, 0), (26, 0), (30, 0), (39, 0), (44, 0), (50, 5), (51, 0), (53, 0), (53, 3), (59, 7), (60, 7), (64, 0), (64, 4), (65, 2),
           (66, 1), (70, 0), (72, 0), (78, 0), (78, 5), (79, 0), (81, 0), (83, 0), (85, 0), (87, 0), (88, 0), (89, 0), (90, 0), (92, 0), (96, 0), (96, 4), (8, 3), (9, 0), (10, 2), (11, 0)]
HANDS = [0, 0, 280, 268, 276, 319, 325, 329, 351, 352, 359, 297]


def wild(name, r):
    """Any mobs, anywhere, among any blocks, by day, at night, in storms and in the Nether, being hit, fed, ridden and moved."""
    y, nether, players = r.choice((5, 20, 20, 62, 110, 124)), int(r.random() < 0.2), r.choice((1, 1, 2))
    ox, oz = (0, 0) if r.random() < 0.5 else (r.randint(-24, 24), r.randint(-24, 24))
    top = min(127, y + 3)
    build = []
    for _ in range(r.choice((0, 30, 90))):
        x, z, (block, meta) = ox + r.randint(-11, 11), oz + r.randint(-11, 11), r.choice(CLUTTER)
        at = min(top, y + r.choice((-1, 0, 0, 0, 1, 2)))
        build.append(f"fill {x} {at} {z} {x + r.choice((0, 0, 1, 3))} {at} {z + r.choice((0, 0, 1, 3))} {block} {meta}")
    place = lambda up=0: f"{ox + r.uniform(-9, 9):.3f} {y + up} {oz + r.uniform(-9, 9):.3f}"
    lines = [f"player {place(r.choice((0, 1)))} Steve"] + [f"player {place()} Alex"] * (players - 1)
    mobs = r.randint(1, 14)
    for _ in range(mobs):
        kind = r.choice(ALL)
        options = {"Wolf": ["", "tame=Steve health=20", "tame=Alex sit=1", "angry=1"], "Slime": ["size=1", "size=2", "size=4"], "Creeper": ["", "powered=1"],
                   "Pig": ["", "saddle=1"], "Sheep": [f"color={r.randrange(16)}"], "Chicken": ["", "egg=30"]}.get(kind, [""])
        lines.append(f"mob {kind} {place(r.choice((0, 0, 0, 1, 4)))} {r.uniform(-180, 180):.2f} {r.choice(options)}".rstrip())
    lines.append("state")  # numbers everybody, before a peaceful tick removes the monsters
    if r.random() < 0.3:
        lines.append("storm")
    for _ in range(r.randint(2, 9)):
        lines.append(f"tick {r.choice((1, 5, 20, 60))}")
        who = players + r.randrange(mobs)
        lines.append(r.choice((f"hit {who} {r.randint(0, 9)} {r.randrange(players + mobs)}", f"hit {who} {r.randint(1, 30)} -1", f"use {who} {r.choice(HANDS)} 1 0",
                               f"move {r.randrange(players)} {place()}", f"bolt {who}", f"ride {who} {r.choice((-1, 0))}")))
    return case(name, *lines, f"tick {r.choice((40, 150))}", seed=r.randrange(1 << 30), time=r.choice((NOON, NIGHT, 12500, 23500)), difficulty=r.randrange(4),
                radius=5, height=y, nether=nether, build=build)


def cases():
    out = []
    add = lambda *a, **k: out.append(case(*a, **k))

    # Angles and logarithms down to the last bit: all headings and all particle speeds rest on them.
    add("math", *[f"math {s} 200000" for s in range(5)])

    # Alone on a plain, and chasing or ignoring a player.
    for i, kind in enumerate(ALL):
        add(f"idle-{kind}", f"player 40 20 0", f"mob {kind} 0.5 20 0.5 30", "tick 400", seed=i + 1)
        add(f"near-{kind}", f"player 6.5 20 3.5", f"mob {kind} 0.5 20 0.5 30", "tick 300", seed=i + 101)
        add(f"day-{kind}", f"player 9.5 20 3.5", f"mob {kind} 0.5 20 0.5 30", "tick 300", seed=i + 201, time=NOON)
        rng = seeded(i)
        add(f"rough-{kind}", f"player 8.5 24 -7.5", f"mob {kind} 0.5 20 0.5 30", "tick 400", seed=i + 301, build=rough(rng))
        add(f"far-{kind}", "player 100 20 0", f"mob {kind} 0.5 20 0.5 0 age=590", "tick 1500", seed=i + 401)
        add(f"gone-{kind}", "player 140 20 0", f"mob {kind} 0.5 20 0.5 0", "tick 3", seed=i + 501, radius=9)

    # Falling, drowning, burning, choking, dying.
    for i, kind in enumerate(ALL):
        add(f"fall-{kind}", "player 30 20 0", f"mob {kind} 0.5 32 0.5 0", "tick 60", seed=i + 601)
        add(f"drown-{kind}", "player 30 20 0", f"mob {kind} 0.5 10 0.5 0", "tick 500", seed=i + 701,
            build=[f"fill -4 8 -4 4 18 4 {WATER} 0", "fill -4 19 -4 4 19 4 1 0"])
        add(f"burn-{kind}", "player 30 20 0", f"mob {kind} 0.5 20 0.5 0 fire=300", "tick 200", seed=i + 801)
        add(f"lava-{kind}", "player 30 20 0", f"mob {kind} 0.5 20 0.5 0", "tick 120", seed=i + 901, build=[f"fill -4 18 -4 4 19 4 {LAVA} 0"])
        add(f"choke-{kind}", "player 30 20 0", f"mob {kind} 0.5 15 0.5 0", "tick 150", seed=i + 1001)
        add(f"kill-{kind}", "player 2.5 20 0.5", f"mob {kind} 0.5 20 0.5 0", "tick 5", "hit 1 3 0", "tick 4", "hit 1 5 0", "tick 12",
            "hit 1 4 0", "tick 12", "hit 1 9 0", "tick 12", "hit 1 40 0", "tick 40", seed=i + 1101)
        add(f"bolt-{kind}", "player 30 20 0", f"mob {kind} 0.5 20 0.5 0", "tick 2", "bolt 1", "tick 30", seed=i + 1201)
        add(f"save-{kind}", "player 30 20 0", f"mob {kind} 0.5 20 0.5 0", "tick 9", "save 1", "reload 1", "tick 20", seed=i + 1301)
        add(f"peace-{kind}", "player 9 20 0", f"mob {kind} 0.5 20 0.5 0", "tick 40", seed=i + 1401, difficulty=0)

    # Special interactions.
    add("saddle", "player 1.5 20 1.5", "mob Pig 0.5 20 0.5 0", "use 1 0 0 0", "opt 1 saddle=1", "use 1 0 0 0", "tick 60", "save 1", "use 1 0 0 0", "tick 20")
    for i in range(6):
        add(f"shear-{i}", "player 1.5 20 1.5", f"mob Sheep 0.5 20 0.5 0 color={i * 3}", "use 1 359 1 236", "tick 3", "use 1 359 1 238", "save 1", "tick 30", "hit 1 50 0", "tick 25", seed=i + 2)
    add("milk", "player 1.5 20 1.5", "mob Cow 0.5 20 0.5 0", "use 1 325 1 0", "use 1 280 1 0", "use 1 0 0 0", "tick 10")
    add("egg", "player 5.5 20 1.5", "mob Chicken 0.5 20 0.5 0 egg=20", "tick 60")
    for i in range(6):
        add(f"tame-{i}", "player 1.5 20 1.5 Steve", "mob Wolf 0.5 20 0.5 0", *["use 1 352 3 0", "tick 7"] * 6, "save 1", "tick 100", "use 1 0 0 0", "tick 200", "save 1", seed=i + 11)
    add("wolf-food", "player 1.5 20 1.5 Steve", "mob Wolf 0.5 20 0.5 0 tame=Steve health=9", "tick 3", "use 1 319 2 0", "tick 2", "use 1 320 1 0", "tick 2", "use 1 297 1 0", "tick 40")
    add("wolf-sit", "player 1.5 20 1.5 Steve", "mob Wolf 0.5 20 0.5 0 tame=Steve health=20 sit=1", "tick 100", "move 0 9 20 1", "tick 60", "use 1 0 0 0", "tick 100")
    for i in range(4):
        add(f"wolf-follow-{i}", "player 1.5 20 1.5 Steve", "mob Wolf 0.5 20 0.5 0 tame=Steve health=20", "tick 30", "move 0 14.5 20 6.5", "tick 100",
            "move 0 -30.5 20 -30.5", "tick 100", seed=i + 21, radius=5)
    for i in range(4):
        add(f"wolf-pack-{i}", "player 5.5 20 1.5 Steve", "mob Wolf 0.5 20 0.5 0", "mob Wolf 3.5 20 -4.5 0", "mob Wolf -6.5 20 2.5 0 tame=Alex", "tick 10", "hit 1 1 0", "tick 200", seed=i + 31)
        add(f"wolf-hunt-{i}", "player 20.5 20 1.5 Steve", "mob Wolf 0.5 20 0.5 0", "mob Sheep 6.5 20 -4.5 0", "tick 500", seed=i + 41)
        add(f"wolf-defend-{i}", "player 4.5 20 1.5 Steve", "mob Wolf 0.5 20 0.5 0 tame=Steve health=20", "mob Wolf 0.5 20 3.5 0 tame=Steve health=20 sit=1",
            "mob Zombie 9.5 20 1.5 0", "tick 300", seed=i + 51)
        add(f"wolf-wet-{i}", "player 9.5 20 1.5 Steve", "mob Wolf 0.5 20 0.5 0 tame=Steve health=20", "tick 200", seed=i + 61, build=[f"fill -2 19 -2 2 19 2 {WATER} 0"])
        add(f"pigzombies-{i}", "player 5.5 20 1.5", "mob PigZombie 0.5 20 0.5 0", "mob PigZombie -9.5 20 5.5 0", "mob PigZombie 12.5 20 -8.5 0", "tick 40", "hit 1 2 0", "tick 900", "save 1", seed=i + 71)
        add(f"slime-{i}", "player 7.5 20 1.5", f"mob Slime 0.5 20 0.5 0 size={1 << i % 3}", "tick 300", seed=i + 81)
        add(f"slime-split-{i}", "player 7.5 20 1.5", "mob Slime 0.5 20 0.5 0 size=4", "tick 3", f"hit 1 {16 if i % 2 else 17} 0", "tick 80", seed=i + 91)
        add(f"creeper-{i}", "player 5.5 20 1.5", "mob Creeper 0.5 20 0.5 0", "tick 45", f"move 0 {[20, 12, 9, 6][i]} 20 1", "tick 60", seed=i + 95)
        add(f"creeper-record-{i}", "player 30.5 20 1.5", "mob Creeper 0.5 20 0.5 0", "mob Skeleton 15.5 20 0.5 0", "tick 2", "hit 1 40 2", "tick 25", seed=i + 99)
        add(f"spider-day-{i}", "player 5.5 20 1.5", "mob Spider 0.5 20 0.5 0", "tick 50", "hit 1 1 0", "tick 300", seed=i + 103, time=NOON)
        add(f"spider-climb-{i}", "player 5.5 26 1.5", "mob Spider 0.5 20 0.5 0", "tick 200", seed=i + 107, build=["fill 3 20 -9 9 25 9 1 0"])
        add(f"shade-{i}", "player 9.5 20 1.5", "mob Zombie 0.5 20 0.5 0", "mob Skeleton 2.5 20 -3.5 0", "tick 300", seed=i + 111, time=NOON, build=["fill -5 23 -5 5 23 5 1 0"])
        add(f"jockey-{i}", "player 9.5 20 1.5", "mob Spider 0.5 20 0.5 0", "mob Skeleton 0.5 20 0.5 0", "ride 2 1", "tick 200", "hit 1 40 0", "tick 60", seed=i + 115)
        add(f"feud-{i}", "player 30.5 20 1.5", "mob Zombie 0.5 20 0.5 0", "mob Skeleton 5.5 20 0.5 0", "hit 1 1 2", "tick 200", seed=i + 119)
        add(f"ghast-{i}", "player 9.5 20 1.5", "mob Ghast 0.5 30 0.5 0", "tick 200", seed=i + 123)
        add(f"squid-{i}", "player 9.5 20 1.5", "mob Squid 0.5 14 0.5 0", "tick 400", seed=i + 127, build=[f"fill -9 8 -9 9 18 9 {WATER} 0"])
        add(f"crowd-{i}", "player 9.5 20 1.5", *[f"mob {ALL[(i * 4 + k) % 10]} {k * 0.4} 20 {k * 0.3} {k * 40}" for k in range(8)], "tick 200", seed=i + 131)
        add(f"hard-{i}", "player 3.5 20 1.5", "mob Zombie 0.5 20 0.5 0", "tick 200", seed=i + 135, difficulty=i)

    # What a server says about mobs: hurt, dead, and for wolves not tamed, tamed and shaking.
    for i, kind in enumerate(ALL):
        add(f"status-{kind}", "player 5.5 20 1.5", f"mob {kind} 0.5 20 0.5 30", "remote", "tick 3", "status 1 2", "tick 15", "status 1 6", "status 1 7", "tick 2",
            "status 1 8", "tick 60", "status 1 3", "tick 25", seed=i + 221)
    for i in range(4):
        add(f"status-wolf-wet-{i}", "player 5.5 20 1.5", f"mob Wolf 0.5 20 0.5 30 tame=Steve health={5 * i + 3}", "remote", "tick 5", "move 1 6.5 20 0.5", "tick 5",
            "status 1 8", "tick 9", "status 1 8", "tick 50", "status 1 7", "tick 4", seed=i + 241, build=[f"fill -1 19 -1 1 20 1 {WATER} 0"])

    # Paths over fuzzed terrain, without letting time pass.
    for i in range(80):
        rng = seeded(1000 + i)
        kind = ALL[i % len(ALL)]
        lines = ["player 30 20 0", f"mob {kind} 0.5 20 0.5 0 ground=1", f"mob Pig {rng.randint(-10, 10) + 0.5} 21 {rng.randint(-10, 10) + 0.5} 0"]
        lines += [f"path 1 {rng.randint(-14, 14)} {rng.randint(17, 24)} {rng.randint(-14, 14)} {rng.choice([10, 16, 32])}" for _ in range(20)]
        lines += ["pathto 1 2 16", "pathto 2 1 32", "pathto 1 0 64"]
        out.append(case(f"path-{i}", *lines, seed=i + 1, build=rough(rng, n=40 + i * 2, extra=["lava"])))

    # Spawning.
    for i in range(12):
        rng = seeded(2000 + i)
        build = [f"fill {x} {y} {z} {x + 9} {y + 2} {z + 9} 0 0" for x, y, z in ((rng.randint(-150, 140), rng.randint(5, 50), rng.randint(-150, 140)) for _ in range(250))]
        build += [f"fill {x} {50} {z} {x + 20} {62} {z + 20} {WATER} 0" for x, z in ((rng.randint(-150, 130), rng.randint(-150, 130)) for _ in range(12))]
        out.append(case(f"spawn-{i}", "player 3 64 3", *(["player 40 64 -30 Alex"] if i % 3 == 2 else []), f"spawn 1 {i % 2} 25", "clear", "spawn 1 1 10",
                        seed=i * 977 + 5, radius=12, height=63, difficulty=i % 4, time=NIGHT if i % 4 else NOON, build=build))
    for i in range(4):
        rng = seeded(2500 + i)
        build = [f"fill {x} {y} {z} {x + 14} {y + 6} {z + 14} 0 0" for x, y, z in ((rng.randint(-150, 135), rng.randint(5, 50), rng.randint(-150, 135)) for _ in range(200))]
        out.append(case(f"spawn-nether-{i}", "player 3 64 3", "spawn 1 1 30", "clear", "spawn 1 0 10", seed=i * 977 + 7, radius=12, height=63, difficulty=i, build=build, nether=1))
        out.append(case(f"spawn-storm-{i}", "player 3 64 3", "storm", "spawn 1 1 30", seed=i * 977 + 9, radius=12, height=63, time=NOON, build=build))
    # The spawner's set of chunks lives as long as the program. A crowd stretches its table for all later worlds.
    for i in range(6):
        crowd = [f"player {x} 64 {z} P{k}" for k, (x, z) in enumerate(((3, 3), (54, 50), (-44, 51), (52, -44), (-46, -45))[:1 if i == 0 else 5])]
        holes = [f"fill {x} {y} {z} {x + 9} {y + 2} {z + 9} 0 0" for x in range(-150, 140, 25) for z in range(-150, 140, 25) for y in (12, 34)]
        out.append(case(f"spawn-next-world-{i}", *crowd, "spawn 1 1 1", "order", "spawn 1 1 2", "order", f"world {i + 5} {NIGHT} 2 12 63 {i % 2}", *holes, f"go {i + 77} keep",
                        "player 3 64 3", "spawn 1 1 1", "order", "spawn 1 1 25", "order", seed=i * 977 + 11, radius=12, height=63, difficulty=2, build=holes))
    # Where the size of the table matters: far out, and after more players than before.
    for i in range(4):
        rng = random.Random(3900 + i)
        lines = []
        for n in range(30):
            places = [(rng.choice([0, 8192, -8192, 16384, 40000, 1000000]) + rng.randint(-300, 300), rng.choice([0, 0, 8192, -30000]) + rng.randint(-300, 300))
                      for _ in range(rng.choice([1, 1, 1, 2, 1 + n // 3]))]
            lines.append("visit " + " ".join(f"{x} {z}" for x, z in places))
        out.append(case(f"spawn-order-{i}", "player 3 64 3", *lines, seed=i + 5))
    for i in range(20):
        rng = seeded(3000 + i)
        out.append(case(f"ambush-{i}", "player 0.5 20 0.5", *["ambush"] * 5, "tick 20", seed=i + 1, build=rough(rng, n=25) + ["fill -1 20 0 -1 20 0 26 0"]))
    # What a spawner counts as its own kind: pigmen are zombies, and most hostiles are monsters.
    for kind, other in [("Zombie", "PigZombie"), ("PigZombie", "Zombie"), ("Monster", "Spider"), ("Monster", "Slime"), ("Mob", "Pig")]:
        add(f"spawner-full-{kind}-{other}", "player 5.5 20 1.5", f"spawner 0 21 0 {kind} 5", *[f"mob {other} {k}.5 20 3.5 0" for k in range(-3, 3)], "tick 12", build=["fill 0 21 0 0 21 0 52 0"])
    for i, kind in enumerate(ALL):
        add(f"spawner-{kind}", "player 5.5 20 1.5", f"spawner 0 21 0 {kind} 5", "tick 30", seed=i + 141, build=["fill 0 21 0 0 21 0 52 0"])
        add(f"storm-{kind}", "player 9.5 20 3.5", f"mob {kind} 0.5 20 0.5 30 fire=60", "storm", "tick 200", seed=i + 181, time=NOON)
        add(f"nether-{kind}", "player 6.5 20 3.5", f"mob {kind} 0.5 20 0.5 30", "tick 200", seed=i + 201, nether=1)
        add(f"canspawn-{kind}", "player 40 20 0", *[f"mob {kind} {x}.5 {y} 0.5 0" for x in range(-12, 13, 6) for y in (3, 10, 20)], *[f"canspawn {k}" for k in range(1, 16)],
            seed=i + 161, time=NIGHT if i % 2 else NOON, build=["fill -14 10 -3 14 12 3 0 0", f"fill -14 3 -3 14 3 3 {WATER} 0", f"fill 6 13 0 6 13 0 {GLOW} 0"])
    out += [wild(f"wild-{i}", seeded(5000 + i)) for i in range(80 * SCALE)]
    return out
