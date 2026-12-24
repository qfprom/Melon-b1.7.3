"""The client tick: the real Minecraft.k and player controllers against App::tick on random input.

Script lines: `start REMOTE`, input (`button N DOWN`, `wheel AMOUNT`, `key CODE DOWN`), world state
(`pick`, `pick ENTITY`, `pick X Y Z FACE`, `block X Y Z ID`, `item SLOT COUNT`, `result USE AIR CONSUMED`,
`player HEALTH ASLEEP`), focus (`active ON`, `unfocused MS`), `gap MS` since the last tick, and `tick`,
which prints the calls made and the state after it. Session, renderer and GUI are stand-ins on both
sides; screens on our side are the stub menus. F3+S is left out: it starts a download thread in the jar."""
import random
from client_oracle import Report, compile_oracles, run_jar, run_ours

KEYS = [17, 30, 31, 32, 57, 42, 54, 16, 18, 20, 33, 1, 28, 59, 61, 62, 63, 65, 66, 87, 2, 3, 9, 10, 11]
# Instant, fast, unbreakable and clickable blocks.
BLOCKS = [50, 18, 78, 20, 3, 7, 64]


def script(rng, games, ticks):
    out = []
    for game in range(games):
        out += [f"start {game % 2}", "tick"]
        out += [f"block {x} 64 0 {rng.choice(BLOCKS)}" for x in range(4)]
        out += [f"item {slot} {rng.choice([0, 1, 5])}" for slot in range(9)]
        keys, buttons, active = set(), set(), True
        busy = rng.choice([0.05, 0.2, 0.5])
        for _ in range(ticks):
            if active:
                for _ in range(3):
                    if rng.random() < busy:
                        code = rng.choice(KEYS)
                        if code == 31 and 61 in keys or code == 61 and 31 in keys:
                            continue
                        keys ^= {code}
                        out.append(f"key {code} {int(code in keys)}")
                    if rng.random() < busy:
                        b = rng.choice([0, 0, 0, 1])
                        buttons ^= {b}
                        out.append(f"button {b} {int(b in buttons)}")
                if rng.random() < 0.05:
                    out.append(f"wheel {rng.choice([-240, -120, 120, 1])}")
            if rng.random() < 0.15:
                out.append(rng.choice(["pick", "pick 7"] + [f"pick {rng.randrange(4)} 64 0 {rng.randrange(6)}"] * 4))
            if rng.random() < 0.05:
                out.append(f"block {rng.randrange(4)} 64 0 {rng.choice(BLOCKS)}")
            if rng.random() < 0.05:
                out.append(f"item {rng.randrange(9)} {rng.choice([0, 1, 5])}")
            if rng.random() < 0.05:
                out.append(f"result {rng.randrange(2)} {rng.randrange(2)} {rng.randrange(2)}")
            if rng.random() < 0.02:
                out.append(f"player {rng.choice([20, 20, 20, 0])} {rng.choice([0, 0, 1])}")
            if rng.random() < 0.05:
                out.append(f"gap {rng.choice([100, 300])}")
            if rng.random() < 0.02:
                # Losing focus releases everything that is held.
                out += [f"key {c} 0" for c in sorted(keys)] + [f"button {b} 0" for b in sorted(buttons)]
                keys, buttons = set(), set()
                if active and rng.random() < 0.5:
                    out.append(f"unfocused {rng.choice([300, 700])}")
                else:
                    active = not active
                    out.append(f"active {int(active)}")
            out.append("tick")
    return out


compile_oracles()
lines = script(random.Random(64), 200, 200)
text = "\n".join(lines) + "\n"
ends = [i for i, l in enumerate(lines) if l == "tick"]


def describe(tick):
    first = ends[max(0, tick - 4)] + 1
    return "after " + ", ".join(lines[first:ends[tick]])


report = Report()
report.compare("ticks", run_jar("TickOracle", script=text), run_ours(script=text, example="tick_probe"), describe)
report.finish()
