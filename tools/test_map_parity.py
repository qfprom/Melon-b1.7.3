"""Harness: the map item, jar vs `melon_core::item::MapStore`.

Maps are crafted, found without data or given with any scale, then carried by up to three players over
made-up land. After each tick the centre, scale, markers, unsent rows per player and all pixels are compared.
Further cases send map packets to a client and draw maps there, known or not, and compare its numbering and maps.
Exit 0 when everything matches. Usage: python tools/test_map_parity.py
"""
from items_cases import compare
from oracle_lib import SCALE, rng

rng = rng(0x3A9)

def map_case(kind):
    dimension = rng.choice((0, 0, 0, -1))
    scale = rng.choice((0, 1, 2, 3, 3, 4))
    center = [rng.randrange(-2000, 2000) for _ in range(2)]
    if kind == "craft":
        center = [round(c + rng.random(), 5) for c in center]
    if kind == "make":
        center = [-37, 81]
    map_dimension = dimension if rng.random() < 0.9 else rng.choice((0, -1))
    count = rng.randint(1, 3)
    reach = 64 << (scale if kind == "have" else 3)
    pos = [[center[a] + rng.uniform(-reach, reach) * 1.05 for a in (0, 1)] for _ in range(count)]
    carries, dead, yaw = [1] * count, [0] * count, [rng.uniform(-720, 720) for _ in range(count)]
    steps, land = [], rng.randrange(1000)
    for _ in range(rng.choice((20, 40))):
        states = []
        for i in range(count):
            pos[i] = [v + rng.uniform(-3, 3) for v in pos[i]]
            yaw[i] += rng.uniform(-40, 40)
            if rng.random() < 0.06: carries[i] ^= 1
            if rng.random() < 0.02: dead[i] ^= 1
            states.append(f"{pos[i][0]!r}/{pos[i][1]!r}/{yaw[i]:.3f}/{dimension if rng.random() < 0.97 else 1}/{carries[i]}/{dead[i]}")
        steps.append(f"{rng.randrange(count)}:{int(rng.random() < 0.85)}:{'+'.join(states)}")
    return f"map {kind} {center[0]} {center[1]} {scale} {map_dimension} {dimension} {land} {count} {','.join(steps)}"

def packet_case():
    """Few numbers, so that some packets hit a map that the client has made by then."""
    def step():
        number = rng.randrange(8)
        if rng.random() < 0.25:
            return f"d{number}"
        if rng.random() < 0.3:
            data = [1] + [rng.randrange(256) for _ in range(3 * rng.randrange(4))]
        else:
            start = rng.randrange(128)
            data = [0, rng.randrange(128), start] + [rng.randrange(56) for _ in range(rng.randint(1, 128 - start))]
        return f"p{number}.{bytes(data).hex()}"
    return f"mapnet {rng.choice((0, -1))} {','.join(step() for _ in range(rng.randint(5, 25)))}"

cases = [map_case(kind) for kind in (["have"] * 100 + ["craft"] * 30 + ["make"] * 20) * SCALE] + [packet_case() for _ in range(60 * SCALE)]
compare("map", cases, f"{sum(c.count(',') + 1 for c in cases)} steps", 210)
