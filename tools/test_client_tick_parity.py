"""The client tick: the real Minecraft.k and player controllers against App::tick on random input.

Script lines: `start REMOTE`, input (`button N DOWN`, `wheel AMOUNT`, `key CODE DOWN`), world state
(`pick`, `pick ENTITY`, `pick X Y Z FACE`, `block X Y Z ID`, `item SLOT COUNT ID DAMAGE`, `wear AMOUNT` of
what is in hand while the game is not paused; blocks never wear, so it skips them, `result USE AIR CONSUMED`, `player HEALTH ASLEEP`), focus
(`active ON`, `unfocused MS`), `load HOW KEYS` (a new game by a `button`, by a double click while the list is
`drawn`, or as `joined` server; the keys, code and state, are pressed while it loads), `gap MS` since the last tick, and `tick`, which prints the calls made and
the state after it. Session, renderer and GUI are stand-ins on both sides, but the item on screen and its
height come from the real hand; screens on our side are the stub menus. F3+S makes both sides
read a folder of empty sound files again, which the first line names (`sounds FOLDER`)."""
import atexit, os, random, re, shutil, tempfile
from client_oracle import Report, compile_oracles, run_jar, run_ours

KEYS = [17, 30, 31, 32, 57, 42, 54, 16, 18, 20, 33, 1, 28, 59, 61, 62, 63, 65, 66, 87, 2, 3, 9, 10, 11]
# Walking, sneaking, the menu, the inventory, dropping, F11, a slot.
LOADING_KEYS = [17, 30, 57, 42, 1, 18, 16, 87, 3]
# Instant, fast, unbreakable and clickable blocks.
BLOCKS = [50, 18, 78, 20, 3, 7, 64]
# Few kinds, so that neighbours are often equal, or the same tool in another state.
ITEMS = [(3, 0), (3, 0), (270, 0), (270, 0), (270, 1), (270, 2), (351, 0), (351, 4), (50, 0), (1, 0)]


def item(rng, slot):
    kind, damage = rng.choice(ITEMS)
    return f"item {slot} {rng.choice([0, 1, 1, 5])} {kind} {damage}"


def script(rng, games, ticks):
    out = []
    for game in range(games):
        if game % 4 == 3:
            pressed = rng.sample(LOADING_KEYS, rng.randrange(1, 4))
            pressed = [(k, 1) for k in pressed] + [(k, 0) for k in pressed if rng.random() < 0.3]
            out += [f"load {['button', 'drawn', 'joined'][game // 4 % 3]} " + " ".join(f"{k} {down}" for k, down in pressed)]
            out += ["tick"] * 3 + [f"key {k} 0" for k, down in pressed if down and (k, 0) not in pressed] + ["tick"]
            continue
        out += [f"start {game % 2}", "tick"]
        out += [f"block {x} 64 0 {rng.choice(BLOCKS)}" for x in range(4)]
        out += [item(rng, slot) for slot in range(9)]
        keys, buttons, active = set(), set(), True
        busy = rng.choice([0.05, 0.2, 0.5])
        for _ in range(ticks):
            if active:
                for _ in range(3):
                    if rng.random() < busy:
                        code = rng.choice(KEYS)
                        keys ^= {code}
                        out.append(f"key {code} {int(code in keys)}")
                    if rng.random() < busy:
                        b = rng.choice([0, 0, 0, 1, 2])
                        buttons ^= {b}
                        out.append(f"button {b} {int(b in buttons)}")
                if rng.random() < 0.05:
                    out.append(f"wheel {rng.choice([-240, -120, 120, 1])}")
            if rng.random() < 0.15:
                out.append(rng.choice(["pick", "pick 7"] + [f"pick {rng.randrange(4)} 64 0 {rng.randrange(6)}"] * 4))
            if rng.random() < 0.05:
                out.append(f"block {rng.randrange(4)} 64 0 {rng.choice(BLOCKS)}")
            if rng.random() < 0.05:
                out.append(item(rng, rng.randrange(9)))
            if rng.random() < 0.05:
                out.append(f"wear {rng.choice([1, 1, 2])}")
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
sounds = tempfile.mkdtemp(prefix="melon-sounds-")
atexit.register(shutil.rmtree, sounds, ignore_errors=True)
os.makedirs(os.path.join(sounds, "newsound/step"))
for name in ("stone", "wood", "gravel", "grass", "sand", "cloth"):
    open(os.path.join(sounds, f"newsound/step/{name}1.ogg"), "w").close()
text = "\n".join([f"sounds {sounds}", *lines]) + "\n"
ends = [i for i, l in enumerate(lines) if l == "tick"]


def describe(tick):
    first = ends[max(0, tick - 4)] + 1
    return "after " + ", ".join(lines[first:ends[tick]])


def visible(results):
    """Without the damage of the tool on screen: it has no look, and Melon may be late with it once the tool is gone."""
    for r in results:
        r["log"] = [re.sub(r"^hand 270:\d+", "hand 270", l) for l in r["log"]]
    return results


report = Report()
report.compare("ticks", visible(run_jar("TickOracle", script=text)), visible(run_ours(script=text, example="tick_probe")), describe)
report.finish()
