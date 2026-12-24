"""Scripts for tools/test_game_parity.py: whole games, played the same way in the real client and in Melon.

A script starts with `case <name> <seed>`, which makes a new world with that seed and enters it. Then:

    tick <n>                      let the game run; the state is compared after every tick
    press l|r|m                   click the left, right or middle button in the next tick
    hold l|r 0|1                  keep a button down
    wheel <d>, select <0..8>      choose a hotbar slot
    move f|b|l|r|j|s 0|1          press or release a movement key
    turn <dx> <dy>                move the mouse
    drop, inventory               the Q and E keys
    click <slot> <button> <shift> click in the open window
    close                         close the window
    respawn                       the button of the game over screen

    look <yaw> <pitch>, tp <dx> <dy> <dz>, health <n>, hurt <n>
    give <slot> <id> <count> <damage>, wear <0 boots..3 helmet> <id>
    block <dx> <dy> <dz> <id> <meta>, fill <dx> <dy> <dz> <dx> <dy> <dz> <id>
    summon <mob> <dx> <dy> <dz>, time <t>, rain <ticks> <thunder 0|1>, difficulty <0..3>

Places are relative to the block the player's feet are in.
"""


def lines(name, seed, *script):
    return "\n".join([f"case {name} {seed}", *script]) + "\n"


# A cleared stone floor above the ground: little of the landscape matters on it.
HALL = ("fill -9 20 -9 9 26 9 0", "fill -9 19 -9 9 19 9 1", "tp 0 20 0", "tick 5")


def cases():
    walk = []
    for keys, turn, ticks in (("f", 90, 80), ("fj", -300, 80), ("fl", 200, 60), ("j", 0, 40), ("fjr", 500, 100), ("fs", 40, 60), ("fj", -900, 160)):
        walk += [f"move {k} 1" for k in keys] + [f"turn {turn} 0", f"tick {ticks}"] + [f"move {k} 0" for k in keys]

    yield lines("quiet-day", 7, "difficulty 0", "tick 600")
    yield lines("walk", 42, "difficulty 0", *walk)
    yield lines("walk-far", 1234, "difficulty 1", "turn 1000 0", *walk, *walk)
    yield lines("night", 99, "time 14000", "tick 900")
    yield lines("storm", 5, "time 6000", "rain 600 1", "tick 700")

    yield lines("dig-down", 11, "difficulty 0", "look 0 90", "tick 5", "press l", "hold l 1", "tick 300", "hold l 0", "tick 60")
    yield lines("click-timing", 12, "difficulty 0", *HALL, "look 0 90", "give 0 1 64 0", "press r", "tick 1", "hold r 1", "tick 23", "hold r 0",
                "look 0 -90", "tick 3", "press l", "tick 3", "look 0 60", "press l", "hold l 1", "tick 40", "hold l 0", "tick 2",
                "press l", "press l", "tick 4", "press l", "tick 30")
    yield lines("tools", 13, "difficulty 0", *HALL, "fill 0 0 1 0 1 3 1", "look 0 20", "give 0 278 1 0", "give 1 270 1 58", "tick 10",
                "press l", "hold l 1", "tick 60", "hold l 0", "wheel -1", "tick 5", "press l", "hold l 1", "tick 120", "hold l 0", "tick 40")
    yield lines("windows", 14, "difficulty 0", *HALL, "block 0 0 2 58 0", "block 1 0 2 54 0", "block -1 0 2 61 0", "look 0 30",
                "give 0 17 5 0", "give 1 263 8 0", "tick 5", "inventory", "tick 3", "click 36 0 0", "click 1 1 0", "tick 2", "click 0 0 1", "tick 2",
                "close", "tick 5", "press r", "tick 3", "click 37 0 0", "click 5 1 0", "tick 3", "close", "tick 30",
                "look 27 30", "tick 3", "press r", "tick 3", "click 31 0 1", "click 32 0 1", "tick 40", "close", "tick 10",
                "look -27 30", "tick 3", "press r", "tick 3", "click 54 0 1", "tick 3", "close", "drop", "tick 40")
    yield lines("bed", 15, "difficulty 0", *HALL, "block 0 0 2 26 0", "block 0 0 3 26 8", "time 13500", "look 0 40", "tick 5", "press r", "tick 160",
                "health 0", "tick 30", "respawn", "tick 40")

    # Dead for every time from 0 to 40 ticks, alone in the day and at night among things that remember the dead.
    for first, seed in enumerate((103, 105, 106, 108)):
        script = ["difficulty 0", "tick 5"]
        for dead in range(first, 41, 4):
            script += ["give 0 1 5 0", "summon Pig 2 0 0", "move f 1", "tick 6", "hurt 40", f"tick {dead}", "respawn", "tick 14", "move f 0"]
        yield lines(f"respawn-{first}", seed, *script)
    for first, seed in enumerate((103, 110)):
        script = ["time 14000", "difficulty 2", "tick 5"]
        for dead in range(first, 41, 2):
            script += ["give 0 262 9 0", "summon Zombie 3 0 0", "summon Skeleton -4 0 2", "tick 9", "hurt 40", f"tick {dead}", "respawn", "tick 9"]
        yield lines(f"respawn-hunted-{first}", seed, *script)

    for mob in ("Zombie", "Skeleton", "Creeper"):
        yield lines(f"killed-by-{mob.lower()}", 20 + len(mob), "time 14000", "difficulty 2", *HALL, "give 0 4 10 0", "give 9 280 3 0", "health 4",
                    f"summon {mob} 4 0 1", f"summon {mob} -4 0 2", "tick 400", "respawn", "tick 60")
    yield lines("posthumous", 30, "difficulty 0", *HALL, "give 0 261 1 0", "give 1 262 5 0", "summon Chicken 0 0 7", "summon Chicken 1 0 7", "summon Chicken -1 0 7",
                "look 0 8", "tick 1", "press r",
                "tick 1", "hurt 100", "tick 1", "respawn", "tick 40")
    yield lines("armour", 31, "time 14000", *HALL, "wear 0 301", "wear 1 300", "wear 2 299", "wear 3 298", "give 0 276 1 0",
                "summon Zombie 3 0 0", "summon Spider -3 0 0", "look -90 10", "press l", "tick 6", "press l", "tick 6", "press l", "tick 200")
    yield lines("farm", 32, "difficulty 0", *HALL, "summon Pig 2 0 0", "summon Cow -2 0 0", "summon Sheep 0 0 3", "summon Chicken 3 0 3", "tick 400")
    yield lines("explosion", 33, "difficulty 0", "block 2 0 0 46 0", "block 3 0 0 46 0", "block 2 1 0 51 0", "tick 200")
    yield lines("fluids", 34, "difficulty 0", *HALL, "block 2 0 0 8 0", "block -5 0 0 10 0", "tick 250")


def live_cases():
    """Games only for tools/test_live_parity.py: screens and keys that the core alone knows nothing about. More words:

        tap <key>        press and let go of a key, by its LWJGL number
        button <number>  click a button of the open screen
        type <letters>   write on the open sign
    """
    f1, f3, f5, sneak = 59, 61, 63, 42
    night = ("difficulty 2", "time 18000")
    yield lines("dead-for-long", 41, "difficulty 0", *HALL, "give 0 1 5 0", "summon Pig 3 0 0", "summon Cow -3 0 2", "move f 1", "tick 8", "hurt 40",
                "tick 90", "respawn", "move f 0", "tick 30")
    # What mobs carry, wear and look like, by day and at night, from the eyes and from behind.
    yield lines("lineup", 42, "time 18000", "difficulty 1", *HALL, "summon Skeleton 0 0 6", "summon PigZombie 3 0 6", "summon Slime -3 0 6",
                "tick 20", f"tap {f5}", "tick 20", f"tap {f3}", "tick 10", f"tap {f1}", "tick 10", f"tap {f1}", f"tap {f3}", "time 6000", "tick 20",
                f"tap {f5}", "tick 5")
    yield lines("dressed", 43, "time 18000", "difficulty 0", *HALL, "wear 0 301", "wear 1 304", "wear 2 311", "wear 3 86", "give 0 276 1 0", "give 1 1 9 0",
                "give 2 50 9 0", "give 3 261 1 0", "give 4 346 1 0", "tick 5", "inventory", "tick 12", "click 36 0 0", "tick 3", "click 36 0 0", "close", "tick 3",
                f"tap {f5}", *[l for n in range(6) for l in (f"select {n}", "tick 12")], f"key {sneak} 1", "move f 1", "tick 15", "move f 0", f"key {sneak} 0",
                f"tap {f5}", *[l for n in range(6) for l in (f"select {n}", "tick 12")], "press l", "tick 10")
    yield lines("furniture", 44, "difficulty 0", *HALL, "block 0 0 4 63 8", "block 2 0 4 52 0", "block -2 0 4 54 0", "summon Minecart 3 0 3", "summon Boat -3 0 3", "block 5 0 5 46 0", "give 0 259 1 0",
                "give 1 321 1 0", "block 1 1 2 1 0", "block 1 2 2 1 0", "tick 60", "look 0 20", "tick 5", "select 1", "look -27 -10", "press r", "tick 40")
    yield lines("dispenser", 48, "difficulty 0", *HALL, "block 0 0 2 23 3", "look 0 30", "give 0 262 3 0", "give 1 344 3 0", "give 2 332 3 0", "give 3 4 2 0",
                "tick 3", "press r", "tick 3", *(f"click {slot} 0 1" for slot in range(36, 40)), "close", "tp 2 0 -1", "tick 2",
                *[l for _ in range(12) for l in ("block 1 0 2 76 5", "tick 6", "block 1 0 2 0 0", "tick 6")], "tick 20")
    yield lines("rain-on-roof", 47, "difficulty 0", "time 6000", "fill -4 4 -4 4 4 4 1", "rain 600 0", "tick 300")
    yield lines("sign", 45, "difficulty 0", *HALL, "look 0 60", "give 0 323 2 0", "tick 5", "press r", "tick 5", "type melon", "tick 3", "tap 200", "tap 28",
                "type two", "tick 12", "button 0", "tick 10", "look 90 60", "tick 2", "press r", "tick 3", "type x", "tap 1", "tick 10")
    yield lines("animals", 46, "difficulty 0", *HALL, "summon Pig 0 0 2", "look 0 25", "give 0 329 1 0", "give 1 4 9 0", "give 2 359 1 0", "tick 5", "press r", "tick 5",
                "press r", "tick 40", "tap 42", "press r", "tick 10", "summon Sheep 0 0 2", "select 2", "tick 3", "press r", "tick 20", "press l", "tick 20")
    yield lines("blocks", 47, "difficulty 0", *HALL, "look 0 50", "give 0 4 3 0", "give 1 50 5 0", "give 2 5 9 0", "give 3 326 1 0", "tick 5", "press r", "tick 6", "press m",
                "tick 4", "wheel -120", "tick 2", "look 60 50", "press r", "tick 6", "press m", "tick 2", "wheel 120", "tick 2", "select 3", "look 120 50", "tick 3",
                "press r", "tick 30", "press r", "tick 10", "drop", "tick 30")
    yield lines("hurting", 48, "difficulty 0", *HALL, "hurt 3", "tick 25", "block 0 0 0 51 0", "tick 40", "block 0 0 0 9 0", "block 0 1 0 9 0", "tick 40",
                "block 0 0 0 0 0", "block 0 1 0 12 0", "tick 30")
    yield lines("riding", 49, "difficulty 0", *HALL, "fill 0 0 1 0 0 8 66", "block 0 0 0 66 0", "summon Minecart 0 0 1", "look 0 40", "tick 5", "press r", "tick 5",
                "move f 1", "tick 40", "press r", "tick 20", "move f 0", "tick 10")
    yield lines("map", 50, "difficulty 0", "give 0 358 1 0", "look 0 50", "tick 30", "move f 1", "tick 40", "move f 0", "look 0 0", "tick 10", "press l", "tick 10")
    yield lines("fishing", 51, "difficulty 0", *HALL, "give 0 346 1 0", "look 0 10", "tick 10", "press r", "tick 40", f"tap {f5}", "tick 5", "press r", "tick 20")
    yield lines("portal", 52, "difficulty 0", *HALL, "fill -1 -1 1 2 3 1 49", "fill 0 0 1 1 2 1 0", "block 0 0 1 51 0", "tick 5", "tp 0 0 1", "tick 100", "tick 60")

    yield lines("pause", 40, "difficulty 0", "move f 1", "tick 20", "tap 1", "tick 30", "button 4", "tick 10", "move f 0", "move f 1", "tick 20",
                "hold l 1", "tick 5", "tap 1", "tick 5", "tap 1", "tick 20", "hold l 0", "tick 5")
