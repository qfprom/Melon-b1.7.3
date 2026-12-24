"""Harness: using items on air, blocks and entities, jar vs `melon_core::item`.

Every item is used on fuzzed blocks and on air. Both sides log each call the item makes (block changes,
sounds with exact position and pitch, rays, spawns, statistics) and the logs must be equal in order.
Block placement rules and painting space are taken from the jar's answers: they are not the items' business.
Exit 0 when everything matches. Usage: python tools/test_item_use_parity.py
"""
from items_cases import BLOCKS, ITEMS, compare, stack
from oracle_lib import SCALE, rng

rng = rng(0x17E3)
# Blocks some item treats specially, so that the fuzz hits those paths often.
SPECIAL = [2, 3, 6, 8, 9, 10, 11, 27, 28, 59, 60, 64, 66, 71, 78, 84]

def use(kind, held, clicked=None, side=None):
    y = rng.choice((0, 5, 64, 64, 64, 126, 127))
    x, z = rng.randrange(-40, 40), rng.randrange(-40, 40)
    clicked = clicked if clicked is not None else rng.choice(SPECIAL if rng.random() < 0.6 else BLOCKS)
    side = side if side is not None else rng.choice((0, 1, 1, 1, 2, 3, 4, 5))
    cells = {(x, y, z): (clicked, rng.choice((0, 0, 1, 7)))}
    for _ in range(rng.choice((0, 0, 6, 25))):
        at = (x + rng.randint(-2, 2), y + rng.randint(-1, 2), z + rng.randint(-2, 2))
        cells.setdefault(at, (rng.choice([0, 1, 1, 64, 71] + SPECIAL + [rng.choice(BLOCKS)]), rng.choice((0, 0, 3))))
    pos = [round(rng.uniform(-300, 300), rng.choice((0, 2, 9))) for _ in range(6)]
    yaw, pitch = rng.uniform(-900, 900), rng.uniform(-90, 90)
    angles = [f"{a:.4f}" for a in (yaw, pitch, yaw + rng.uniform(-20, 20), pitch + rng.uniform(-9, 9))]
    ray = f"{x},{y},{z},{rng.randrange(6)}" if rng.random() < 0.85 else "-"
    fields = [
        "use", kind, held, rng.choice(("-", "262:1:0", "262:9:0")), rng.choice("0001"), rng.choice("001"),
        rng.randrange(1 << 40), rng.randrange(1 << 40), rng.choice("1110"), ray, rng.choice(("-", 0, 1, 3, 5)),
        *pos, *angles, rng.choice(("0.0", "1.62")), x, y, z, side, rng.choice((0, 1, 2, 2)),
        ";".join(",".join(map(str, k + v)) for k, v in cells.items()),
    ]
    return " ".join(map(str, fields))

cases = ["blocks"]
for item in ITEMS:
    for _ in range(30 * SCALE):
        cases.append(use("block", stack(rng, item)))
    for _ in range(8 * SCALE):
        cases.append(use("air", stack(rng, item)))
# The items with their own rules get more.
for item in [259, 295, 323, 324, 330, 331, 338, 354, 355, 356, 321, 328, 342, 343, 2256, 2257, 290, 294]:
    for _ in range(250 * SCALE):
        cases.append(use("block", stack(rng, item)))
for clicked in (2, 6, 59):
    for _ in range(150 * SCALE):
        cases.append(use("block", stack(rng, 351, 15), clicked, 1))
for item in (261, 325, 326, 327, 332, 333, 335, 344, 346):
    for _ in range(250 * SCALE):
        cases.append(use("air", stack(rng, item)))
for item in ITEMS:
    for action in ("use", "hit", "dig"):
        for target in ("pig", "sheep", "other"):
            block = rng.choice((1, 3, 18, 30, 35))
            cases.append(f"strike {action} {stack(rng, item)} {target} {rng.randrange(2)} {rng.randrange(16)} {block}")
for damage in range(16):
    for color in range(16):
        cases.append(f"strike use 351:5:{damage} sheep 0 {color} 0")
for item in (359, 267, 278):
    for block in BLOCKS:
        cases.append(f"strike dig {stack(rng, item)} other 0 0 {block}")
compare("item_use", cases, f"all {len(ITEMS)} items on blocks, air and entities", 10000, facts=True)
