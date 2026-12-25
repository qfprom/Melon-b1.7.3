"""Scripts for tools/test_spawning_parity.py, in the language of tools/game_cases.py: where mobs appear by themselves."""

from game_cases import HALL, lines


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
