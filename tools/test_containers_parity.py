"""Harness: container windows and the player inventory, jar vs `melon_core::container`.

Fuzzed sequences of left, right, shift and outside clicks in all six windows, with every slot, the cursor,
the dropped stacks, statistics and achievements compared after each click, also with full stacks everywhere. Then fuzzed inventory operations:
pick-up merging, using up, armour wear and value, hotbar choice, dig speed and attack damage.
Exit 0 when everything matches. Usage: python tools/test_containers_parity.py
"""
import json, random
from items_cases import ITEMS, MAX_STACK, compare, stack
from oracle_lib import SCALE, rng, run_oracle

rng = rng(0xC71C)
RECIPES = [json.loads(l) for l in run_oracle("RecipeListOracle") if '"shape' in l]
OWN = {"player": 9, "workbench": 10, "chest": 27, "double": 54, "furnace": 3, "dispenser": 9}
ARMOR = list(range(298, 318)) + [86]

def click_case(kind):
    slots = OWN[kind] + 36
    # A small pool makes stacks meet their own kind.
    pool = rng.sample(ITEMS, 4) + rng.sample([1, 4, 5, 35, 263, 264, 265, 280, 332, 344, 351, 357], 3)
    if kind == "player":
        pool += rng.sample(ARMOR, 4)
    if kind == "furnace":
        pool += [265, 263, 350]
    content = {}
    for slot in range(slots):
        if rng.random() < rng.choice((0.2, 0.5, 0.95)):
            content[slot] = stack(rng, rng.choice(pool))
    size = {"player": 2, "workbench": 3}.get(kind)
    if size:
        for i in range(size * size + 1):
            content.pop(i, None)
        for i in range(5, 9) if kind == "player" else ():
            content.pop(i, None)
            if rng.random() < 0.4:
                item = rng.choice(ARMOR)
                content[i] = f"{item}:1:0"
        if rng.random() < 0.85:
            fits = [r for r in RECIPES if (r["w"] <= size and r["h"] <= size if r["kind"] == "shaped" else len(r["in"]) <= size * size)]
            if rng.random() < 0.4:
                # Recipes with an achievement, a container item or a map.
                fits = [r for r in fits if r["out"][0] in (58, 270, 61, 290, 297, 354, 274, 268, 358, 280)] or fits
            r = rng.choice(fits)
            w = r.get("w", size)
            for i, part in enumerate(r["in"]):
                if part:
                    count = 1 if part[0] in (335,) else rng.choice((1, 2, 5))
                    content[1 + i // w * size + i % w] = f"{part[0]}:{count}:{max(part[2], 0)}"
    actions = []
    hot = [s for s in range(OWN[kind])] + [OWN[kind], OWN[kind] + 27]
    for _ in range(rng.randint(8, 40)):
        roll = rng.random()
        slot = -999 if roll < 0.07 else 0 if roll < 0.3 and size else rng.choice(hot) if roll < 0.6 else rng.randrange(slots)
        actions.append(f"{slot}:{rng.choice((0, 0, 0, 1, 1, 2))}:{int(rng.random() < 0.3)}")
        # The jar leaves the grid of a closed workbench window filled, but throws the window away. We empty it,
        # so a workbench is only closed at the end, and `blank_grid` ignores what its grid holds then.
        if rng.random() < 0.01 and kind != "workbench":
            actions.append("close")
    actions.append("close")
    held = stack(rng, rng.choice(pool)) if rng.random() < 0.3 else "-"
    return f"click {kind} {held} {','.join(f'{s}={v}' for s, v in content.items()) or '-'} {','.join(actions)}"

def full_case(kind):
    """Few kinds of item in stacks that are full, nearly full, or empty but still there, and a full cursor."""
    slots, pool = OWN[kind] + 36, rng.sample([1, 4, 263, 265, 266, 280, 332, 344, 357, 298, 267], 3)
    def pile(item):
        limit = MAX_STACK[item]
        return f"{item}:{rng.choice((limit, limit, limit, max(limit - 1, 1), limit // 2 + 1, 0))}:0"
    # The grid stays out of it, except that the result of one recipe meets full stacks.
    first = {"player": 9, "workbench": 10}.get(kind, 0)
    content = {slot: pile(rng.choice(pool)) for slot in range(first, slots) if rng.random() < 0.9}
    if first:
        content[1] = "17:64:0"
        for slot in rng.sample(range(first, slots), 6):
            content[slot] = f"5:{rng.choice((60, 61, 64))}:0"
    # One stack beyond the limit, as an edited save can hold. A cursor that takes some of it stays below 128.
    big = [s for s in content if s >= first and content[s].split(":")[1] == "64"]
    if big and rng.random() < 0.5:
        slot = rng.choice(big)
        content[slot] = content[slot].replace(":64:", ":127:")
    own = [s for s in range(OWN[kind])]
    actions = []
    for _ in range(rng.randint(8, 40)):
        slot = rng.choice((rng.choice(own), rng.randrange(slots), rng.choice((0, 2)), rng.choice(big or own)))
        actions.append(f"{slot}:{rng.choice((0, 0, 1))}:{int(rng.random() < 0.15)}")
    held = pile(rng.choice(pool)).replace(":0:0", ":1:0") if rng.random() < 0.8 else "-"
    return f"click {kind} {held} {','.join(f'{s}={v}' for s, v in content.items())} {','.join(actions)},close"

def inventory_case():
    pool = rng.sample(ITEMS, 5) + [3, 351, 332, 267, 278]
    fill = rng.choice((0.1, 0.5, 0.97, 1.0))
    slots = [stack(rng, rng.choice(pool)) if rng.random() < fill else "-" for _ in range(36)]
    slots += [stack(rng, 298 + rng.randrange(5) * 4 + 3 - i) if rng.random() < 0.7 else "-" for i in range(4)]
    ops = []
    for _ in range(rng.randint(5, 25)):
        op = rng.choice(("add", "add", "add", "consume", "wear", "scroll", "pick", "take", "block"))
        ops.append({
            "add": lambda: f"add={stack(rng, rng.choice(pool))}",
            "consume": lambda: f"consume={rng.choice(pool)}",
            "wear": lambda: f"wear={rng.choice((1, 3, 40, 400))}",
            "scroll": lambda: f"scroll={rng.choice((-120, -1, 1, 3, 0))}",
            "pick": lambda: f"pick={rng.choice(pool)}",
            "take": lambda: f"take={rng.randrange(40)}={rng.choice((1, 2, 64))}",
            # Rock, iron, snow and web: the materials that need a tool.
            "block": lambda: f"block={rng.choice((1, 4, 7, 14, 15, 16, 21, 22, 24, 30, 41, 42, 44, 49, 56, 57, 61, 71, 73, 78, 80, 87, 89))}",
        }[op]())
    return f"inv {','.join(slots)} {' '.join(ops)}"

def blank_grid(case, steps):
    if case.startswith("click workbench"):
        steps[-1][2][:10] = [None] * 10
    return steps

clicks = [click_case(kind) for kind in OWN for _ in range(400 * SCALE)]
full = [full_case(kind) for kind in OWN for _ in range(300 * SCALE)]
compare("containers", clicks + [inventory_case() for _ in range(600 * SCALE)] + full,
        f"{sum(c.split(' ')[4].count(',') + 1 for c in clicks + full)} clicks in 6 windows, {600 * SCALE} inventory runs", 3000, normalize=blank_grid)
