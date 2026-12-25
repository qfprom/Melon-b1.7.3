"""Harness: furnace ticks and dispenser choice, jar vs `melon_core`.

Every tick compares fire, fuel total, cook time, the lit block, the saved flag, all slots and the two gauges,
while slots are changed at random moments. Dispensers are emptied with the same seed on both sides.
Exit 0 when everything matches. Usage: python tools/test_furnace_parity.py
"""
from items_cases import ITEMS, compare, stack
from oracle_lib import SCALE, rng

rng = rng(0xF1)
INPUTS = [4, 12, 14, 15, 17, 56, 81, 319, 337, 349]
FUELS = [5, 6, 17, 47, 58, 263, 280, 327, 54, 96]
OUTPUTS = ["-", "-", "1:63:0", "1:64:0", "265:5:0", "263:3:0", "263:3:1", "320:1:0", "351:64:2", "20:62:0"]

def some(rng, usual):
    roll = rng.random()
    return "-" if roll < 0.12 else stack(rng, rng.choice(usual if roll < 0.92 else ITEMS))

def furnace_case(ticks):
    edits = []
    for _ in range(rng.choice((0, 2, 8))):
        slot = rng.randrange(3)
        edits.append(f"{rng.randrange(ticks)}:{slot}={rng.choice(OUTPUTS) if slot == 2 else some(rng, INPUTS if slot == 0 else FUELS)}")
    return f"furnace {int(rng.random() < 0.06)} {ticks} {some(rng, INPUTS)} {some(rng, FUELS)} {rng.choice(OUTPUTS)} {','.join(edits)}".strip()

furnaces = [furnace_case(rng.choice((250, 700, 1900))) for _ in range(150 * SCALE)]
# Each fuel burns to its end, and each input smelts.
furnaces += [f"furnace 0 {21000 if fuel == 327 else 1700} 4:64:0 {fuel}:1:0 -" for fuel in FUELS]
furnaces += [f"furnace 0 450 {i}:2:{d} 263:1:0 -" for i in INPUTS for d in (0, 1)]
dispensers = []
for _ in range(400 * SCALE):
    slots = [stack(rng, rng.choice(ITEMS)) if rng.random() < rng.choice((0.2, 0.6, 1)) else "-" for _ in range(9)]
    dispensers.append(f"dispense {rng.randrange(-(1 << 40), 1 << 40)} {rng.randint(1, 40)} {','.join(slots)}")
ticks = sum(int(f.split(" ")[2]) for f in furnaces)
compare("furnace", furnaces + dispensers, f"{ticks} furnace ticks, {len(dispensers)} dispensers", 500)
