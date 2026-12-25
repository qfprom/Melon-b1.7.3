"""Scripts for tools/test_spawning_parity.py, in the language of tools/game_cases.py: where mobs appear by themselves."""

from game_cases import HALL
import game_cases


def lines(name, seed, *script):
    return game_cases.lines(name, f"{seed} kinds", *script)


def chance_in_chunk(seed, cx, cz, salt, bound):
    """The first number of the Random that Beta makes for one chunk."""
    int32 = lambda v: (v + 2**31) % 2**32 - 2**31
    s = seed + int32(int32(cx * cx) * 4987142) + int32(cx * 5947611) + int32(cz * cz) * 4392871 + int32(cz * 389711)
    state = ((s ^ salt) ^ 0x5DEECE66D) % 2**48
    while True:
        state = (state * 0x5DEECE66D + 11) % 2**48
        bits = state >> 17
        if bits - bits % bound + bound - 1 < 2**31: return bits % bound


def slime_cellars(seed):
    """Dark rooms under a player at (8, 100, 8): four floors, the last too high for slimes, in chunks with slimes and in a few without."""
    near = sorted(((x, z) for x in range(-7, 8) for z in range(-7, 8)), key=lambda c: c[0] ** 2 + c[1] ** 2)
    slimy = [c for c in near if chance_in_chunk(seed, *c, 987234911, 10) == 0]
    others = [c for c in near if c not in slimy][5:8]
    for cx, cz in slimy + others:
        x, z = cx * 16 - 8, cz * 16 - 8
        for floor in (6, 10, 14, 18):
            yield f"fill {x + 1} {floor - 100} {z + 1} {x + 14} {floor - 98} {z + 14} 0"


def cases():
    # Each difficulty on a bare floor in the air and on the land as it is, by day and by night.
    seed = 120
    for difficulty in (1, 2, 3):
        for place, script in (("bare", HALL), ("land", ())):
            for light, time in (("day", 1000), ("night", 14000)):
                yield lines(f"{place}-{light}-{difficulty}", seed, f"difficulty {difficulty}", f"time {time}", *script, "health 200", "tick 300")
                seed += 1
    # Here a mob is refused because falling sand is in its place (tick 24 and tick 88). The games above never get there.
    for seed in (110, 111):
        yield lines(f"archer-{seed}", seed, "difficulty 2", *HALL, "dog 2 0 0 Player", "give 0 261 1 0", "give 1 262 64 0", "look 0 -90", "health 200",
                    "tick 3", *["press r", "tick 7"] * 16, "tick 160")

    for difficulty in (1, 2, 3):
        yield lines(f"nether-{difficulty}", 140 + difficulty, f"difficulty {difficulty}", "nether", *HALL, "health 200", "tick 400")
    # Beta has the rules for this dimension but no way into it.
    for difficulty in (0, 2):
        yield lines(f"sky-{difficulty}", f"{145 + difficulty} sky", f"difficulty {difficulty}", "health 200", "tick 300")

    # A small seed, a negative one, and two that need all 64 bits.
    for number, seed in enumerate((325, -151, 6148914691236517205, -7046029254386353131)):
        yield lines(f"slimes-{number}", seed, "difficulty 1", "goto 8 101.7 8", "fill -2 -1 -2 2 -1 2 1", "health 200", *slime_cellars(seed), "tick 300")

    # A player far from the start: on foot, in the air and dead. At (72, 2056) and (-1976, 8) the chunks around him come in
    # another order from a set that was used before than from a new one, which holds for one place in 250 that far out.
    fly = ["tp 7 4 3", "tick 2"] * 30
    yield lines("far-walk", 160, "difficulty 2", "time 14000", "tick 20", "goto 72 100 2056", "health 200", "tick 60", "move f 1", "move j 1", "tick 100", "move f 0",
                "move j 0", "hurt 1000", "tick 25", "respawn", "tick 60")
    yield lines("far-flight", 161, "difficulty 3", "tick 5", "goto -1976 100 8", "health 200", "tick 40", *fly, "health 200", "tick 20", "hurt 1000", "tick 5", "respawn",
                "tick 20", "goto 72 100 2056", "health 200", "tick 40")
    yield lines("far-nether", 162, "difficulty 2", "tick 5", "goto 576 100 16448", "tick 10", "nether", *HALL, "health 200", "tick 100", "hurt 1000", "tick 25")
