"""Scripts for tools/test_game_parity.py: whole games, played the same way in the real client and in Melon.

A script starts with `case <name> <seed> [sky] [kinds] [name=<player>]`, which makes a new world with that seed and enters it:
in the Sky dimension with `sky`, which Beta can make but never leads to. With `kinds` the mobs of each kind are counted after every tick.
Then:

    tick <n>                      let the game run; the state is compared after every tick
    press l|r|m                   click the left, right or middle button in the next tick
    hold l|r 0|1                  keep a button down
    wheel <d>, select <0..8>      choose a hotbar slot
    move f|b|l|r|j|s 0|1          press or release a movement key
    turn <dx> <dy>                move the mouse
    drop, inventory               the Q and E keys
    click <slot> <button> <shift> click in the open window
    try-click <slot> <button> <shift>, try-respawn    the same, but only with such a slot or the death screen in view
    close, done                   close the window, or be done with a sign
    write <line> <text>           type into the sign that is being edited
    respawn                       the button of the game over screen
    revive                        the same, if the player is dead

    look <yaw> <pitch>, tp <dx> <dy> <dz>, health <n>, hurt <n>
    goto <x> <y> <z>              an absolute place
    view <n>                      make all chunks up to n away, nearest first, as drawing them would
    fancy 0|1                     the graphics option, 1 once a world is open
    to <x> <z>                    the same without a height
    give <slot> <id> <count> <damage>, wear <0 boots..3 helmet> <id>
    block <dx> <dy> <dz> <id> <meta>, fill <dx> <dy> <dz> <dx> <dy> <dz> <id>
    summon <mob> <dx> <dy> <dz>, dog <dx> <dy> <dz> <owner>, bolt <dx> <dy> <dz>
    stock <dx> <dy> <dz> <slot> <id> <count> <damage>, a stack in a container
    bare <dx> <dy> <dz>           take the tile entity of a block away, as in a damaged save
    nether                        go to the Nether, without looking for a portal there
    settle                        forget the block ticks that wait. A new world has more than 100,000, and 1000 run in a tick,
                                  so without this redstone, fluids and fire near the player stand still for minutes.
    time <t>, rain <ticks> <thunder 0|1>, difficulty <0..3>

Places are relative to the block the player's feet are in.
"""

from game_cases_random import random_games
from game_cases_things import things


def lines(name, seed, *script, same_tick=False):
    """A script. A tick looks at the mouse before the keyboard, so a click in the tick in which the slot changes still uses
    the old item. Unless that is wanted (`same_tick`), a tick goes in between."""
    out = [f"case {name} {seed}"]
    for word in script:
        since = [w for w in out[-4:] if w.startswith(("select", "tick"))]
        if not same_tick and word.startswith(("press", "hold")) and since and since[-1].startswith("select"):
            out.append("tick 1")
        out.append(word)
    return "\n".join(out) + "\n"


# A cleared stone floor above the ground: little of the landscape matters on it.
HALL = ("fill -9 20 -9 9 26 9 0", "fill -9 19 -9 9 19 9 1", "tp 0 20 0", "tick 5", "settle")
# A portal in the hall, some blocks in front of the player, with a wall behind it, and the way into it.
PORTAL = ("fill -1 0 4 2 4 4 1", "fill -1 0 3 2 4 3 49", "fill 0 1 3 1 3 3 0", "block 0 1 3 51 0")
STEP = ("fill -1 0 2 2 0 2 1", "look 0 0")
THROUGH = ("move f 1", "move j 1", "tick 30", "move j 0", "tick 110", "move f 0")


# Two single logs, or all five in one place of the grid. What else is on the cursor falls out once.
SPLIT, WHOLE = ("click 37 0 0", "click 1 1 0", "click 2 1 0"), ("click 37 0 0", "click 1 0 0")
# Pockets with room for two logs.
FULL = ("give 0 17 62 0", *(f"give {n} 1 64 0" for n in range(1, 36)))
# Back and forth over what lies on the floor.
PACE = ("move b 1", "tick 6", "move b 0", "tick 5", "move f 1", "tick 6", "move f 0", "tick 40")


def shut_workbench(*clicks):
    """A portal shuts a workbench with a worn pickaxe and logs in it: the grid falls out twice, and both items share one stack."""
    return ("difficulty 0", *HALL, "fill -1 -1 1 2 3 1 49", "fill 0 0 1 1 2 1 0", "block 0 0 1 51 0", "block 0 0 -2 58 0", "give 0 17 5 0", "give 1 257 1 30",
            "look 180 30", "tick 20", "press r", "tick 3", "click 38 0 0", "click 5 0 0", *clicks, "tick 2", "look 180 80", "tp 0 0 1", "tick 3", "tp 0 0 -1",
            "tick 2")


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
    yield lines("click-timing", 12, "difficulty 0", *HALL, "look 0 50", "give 0 3 64 0", "press r", "tick 1", "hold r 1", "tick 23", "hold r 0",
                "look 0 -90", "tick 3", "press l", "tick 3", "look 0 60", "press l", "hold l 1", "tick 40", "hold l 0", "tick 2",
                "press l", "press l", "tick 4", "press l", "tick 30")
    yield lines("tools", 13, "difficulty 0", *HALL, "fill 0 0 1 0 1 3 1", "look 0 20", "give 0 278 1 0", "give 1 270 1 58", "tick 10",
                "press l", "hold l 1", "tick 60", "hold l 0", "fill 0 0 1 0 1 3 1", "wheel -1", "tick 5", "press l", "hold l 1", "tick 120", "hold l 0", "tick 40")
    yield lines("windows", 14, "difficulty 0", *HALL, "block 0 0 2 58 0", "block 1 0 2 54 0", "block -1 0 2 61 0", "look 0 30",
                "give 0 17 5 0", "give 1 263 8 0", "give 2 15 3 0", "tick 5", "inventory", "tick 3", "click 36 0 0", "click 1 1 0", "tick 2", "click 0 0 1", "tick 2",
                "close", "tick 5", "press r", "tick 3", "click 37 0 0", "click 5 1 0", "tick 3", "close", "tick 30",
                "look 27 30", "tick 3", "press r", "tick 3", "click 30 0 1", "click 31 0 0", "click 1 0 0", "click 32 0 0", "click 0 0 0", "tick 40", "close", "tick 10",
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

    # Harm that a player does to himself, or that reaches him while he does something else.
    yield lines("bed-explodes", 103, "difficulty 2", "nether", *HALL, "health 200", "block 0 0 2 26 0", "block 0 0 3 26 8", "look 0 40", "tick 5",
                "press r", "tick 60")
    yield lines("bed-kills", 105, "difficulty 2", "nether", *HALL, "summon PigZombie 2 0 2", "give 3 4 7 0", "block 0 0 2 26 0", "block 0 0 3 26 8",
                "look 0 40", "tick 5", "press r", "tick 40")
    yield lines("tnt-underfoot", 106, "difficulty 0", *HALL, "health 200", "block 0 0 0 46 0", "tp 0 1 0", "look 0 90", "give 0 259 1 0", "tick 5",
                "press l", "tick 120")
    yield lines("lightning", 108, "difficulty 2", *HALL, "health 200", "summon Pig 0 0 1", "summon Creeper 1 0 0", "bolt 0 0 0", "tick 60",
                "bolt 0 0 0", "tick 2", "bolt 1 0 0", "tick 100")
    yield lines("cactus", 110, "difficulty 0", *HALL, "block 0 -1 2 12 0", "block 0 0 2 81 0", "wear 2 299", "look 0 0", "health 60", "move f 1", "tick 120", "move f 0", "tick 20")
    yield lines("own-arrow", 110, "difficulty 0", *HALL, "dog 2 0 0 Player", "give 0 261 1 0", "give 1 262 64 0", "look 0 -90", "health 200", "tick 3",
                *["press r", "tick 7"] * 16, "tick 160")
    # A new world has a backlog of block ticks. The dispensers wait until it is worked off.
    yield lines("dispenser", 103, "difficulty 2", *HALL, "block 0 0 -4 23 3", "block 0 1 -4 23 3", "stock 0 0 -4 0 262 9 0", "stock 0 1 -4 3 344 9 0",
                "health 60", "tick 160", *["block 1 0 -4 76 5", "tick 6", "block 1 0 -4 0 0", "tick 6"] * 9, "tick 40")
    yield lines("burning", 105, "difficulty 2", *HALL, "block 0 0 0 10 0", "health 90", "tick 30", "block 0 0 0 8 0", "tick 60")
    yield lines("cart-crash", 106, "difficulty 0", *HALL, "give 0 328 1 0", "block 0 0 2 66 0", "look 0 32", "tick 5", "press r", "tick 5", "look 0 27", "press r",
                "tick 10", "give 0 276 1 0", "look 0 80", "tick 2", *["press l", "tick 12"] * 3, "tick 30")
    # Whose dog is it? One obeys and follows, the other belongs to someone else.
    yield lines("dogs", "105 name=Steve", "difficulty 0", *HALL, "dog 0 0 2 Steve", "dog 2 0 0 Player", "tick 2", "look 0 40", "press r", "tick 20",
                "look -90 40", "press r", "tick 20", "press l", "tick 3", "hurt 1", "summon Pig -1 0 0", "tick 2", "look 90 40", "press l", "tick 60")
    # A piston in front of a wall with a picture on it.
    for sticky in (29, 33):
        yield lines(f"painting-{sticky}", 108, "difficulty 0", *HALL, "fill 0 0 2 1 2 2 1", "give 0 321 3 0", "look 0 0", "tick 5", "press r", "tick 5",
                    "tp 0 0 -3", "block -1 1 4 " + f"{sticky} 5", "tick 5", "block -1 1 5 76 2", "tick 10", "block -1 1 5 0 0", "tick 30")

    for mob in ("Zombie", "Skeleton", "Creeper"):
        yield lines(f"killed-by-{mob.lower()}", 20 + len(mob), "time 14000", "difficulty 2", *HALL, "give 0 4 10 0", "give 9 280 3 0", "health 4",
                    f"summon {mob} 4 0 1", f"summon {mob} -4 0 2", "tick 400", "respawn", "tick 60")
    yield lines("posthumous", 30, "difficulty 0", *HALL, "give 0 261 1 0", "give 1 262 5 0", "summon Chicken 0 0 7", "summon Chicken 1 0 7", "summon Chicken -1 0 7",
                "look 0 8", "tick 1", "press r",
                "tick 1", "hurt 100", "tick 1", "respawn", "tick 40")
    yield lines("armour", 31, "time 14000", *HALL, "wear 0 301", "wear 1 300", "wear 2 299", "wear 3 298", "give 0 276 1 0",
                "summon Zombie 3 0 0", "summon Spider -3 0 0", "look -90 10", "press l", "tick 6", "press l", "tick 6", "press l", "tick 200")
    yield lines("farm", 32, "difficulty 0", *HALL, "summon Pig 2 0 0", "summon Cow -2 0 0", "summon Sheep 0 0 3", "summon Chicken 3 0 3", "tick 400")
    yield lines("explosion", 33, "difficulty 0", "settle", "block 2 0 0 46 0", "block 3 0 0 46 0", "block 2 1 0 51 0", "tick 200")
    yield lines("fluids", 34, "difficulty 0", *HALL, "block 2 0 0 8 0", "block -5 0 0 10 0", "tick 250")

    yield from things(lines)

    # Things with sounds and smoke whose random numbers come from the world, and shapes shared by all blocks of a kind.
    toggle = ("press r", "tick 4", "press l", "tick 4", "press r", "tick 12")
    yield lines("doors", 41, "difficulty 0", *HALL, "block 0 0 2 64 1", "block 0 1 2 64 9", "block 2 0 2 71 1", "block 2 1 2 71 9", "look -11 30",
                *toggle, "look -11 5", *toggle, *("block 3 0 2 76 5", "tick 10", "block 3 0 2 0 0", "tick 10") * 3,
                "look 0 0", "move f 1", "tick 20", "press r", "tick 20", "move f 0")
    yield lines("trapdoors", 42, "difficulty 0", *HALL, "block 0 1 3 1 0", "block 0 1 2 96 0", "look 0 14", *toggle, *toggle,
                *("block 1 1 2 76 5", "tick 10", "block 1 1 2 0 0", "tick 10") * 2, "move f 1", "tick 30", "move f 0")
    yield lines("fire-put-out", 43, "difficulty 0", *HALL, "block 0 -1 2 87 0", "look 0 39",
                *("block 0 0 2 51 0", "tick 7", "press l", "tick 6") * 4, "block 2 -1 0 87 0", "block 2 0 0 51 0", "look -90 39", "tick 2",
                "press l", "hold l 1", "tick 50", "hold l 0", "tick 5")
    # Making a world leaves far more scheduled ticks than the 1000 a tick runs, so the dispenser has to wait its turn.
    yield lines("dispenser", 44, "difficulty 0", *HALL[:-1], "tick 250", "block 0 0 3 23 0", "give 0 262 3 0", "give 1 4 2 0", "give 2 344 2 0",
                "look 0 20", "tick 3", "press r", "tick 3", *(f"click {a} 0 0" for n in range(3) for a in (36 + n, n)), "close", "tick 5",
                *("block 1 0 3 76 5", "tick 8", "block 1 0 3 0 0", "tick 6") * 9, "tick 40")
    # Two walls with ladders of different facing. The crosshair and arrows use the shape of the ladder that was touched last.
    yield lines("ladders", 45, "difficulty 0", *HALL, "fill -1 0 3 1 5 3 1", *(f"block 0 {y} 2 65 2" for y in range(5)),
                "fill 2 0 -1 2 4 0 1", *(f"block 1 {y} 0 65 4" for y in range(4)), "give 0 65 9 0", "give 1 4 9 0", "give 2 261 1 0", "give 3 262 9 0",
                "look -90 20", "tick 1", "press l", "hold l 1", "tick 16", "hold l 0", "tick 2", "press r", "tick 5", "select 1", "look 180 60", "press r", "tick 5",
                "look 0 20", "press l", "hold l 1", "tick 3", "hold l 0", "look 0 0", "move f 1", "tick 50", "move s 1", "tick 20", "move f 0",
                "tick 10", "move s 0", "tick 30", "look -90 20", "tick 1", "press l", "hold l 1", "tick 12", "hold l 0", "tick 2",
                "select 1", "look -80 10", "press r", "tick 5", "look -20 10", "press r", "tick 5", "select 2", "look -5 10", "press r", "tick 8",
                "look -90 30", "press r", "tick 8", "select 0", "look 25 30", "press r", "tick 5", "look 40 10", "press r", "tick 5",
                "look -90 20", "move f 1", "tick 40", "move f 0", "move b 1", "tick 40")

    # The second time only a part of what fell out fits.
    yield lines("portal-workbench", 56, *shut_workbench(*SPLIT), "tick 45", *PACE)
    yield lines("portal-workbench-full", 57, *shut_workbench(*WHOLE), *FULL, "tick 45", *PACE)
    yield lines("portal-inventory", 58, "difficulty 0", *HALL, "fill -1 -1 1 2 3 1 49", "fill 0 0 1 1 2 1 0", "block 0 0 1 51 0", "give 0 17 5 0", "tick 20",
                "inventory", "tick 3", "click 36 0 0", "click 1 1 0", "tick 2", "tp 0 0 1", "tick 3", "tp 0 0 -1", "tick 60")
    yield from random_games(lines, HALL)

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
                "give 1 321 1 0", "block 1 1 2 1 0", "block 1 2 2 1 0", "select 1", "look -27 -10", "press r", "tick 60", "look 0 20", "tick 40")
    yield lines("dispenser", 48, "difficulty 0", *HALL, "block 0 0 2 23 3", "look 0 30", "give 0 262 3 0", "give 1 344 3 0", "give 2 332 3 0", "give 3 4 2 0",
                "tick 3", "press r", "tick 3", *(f"click {slot} 0 0" for k in range(4) for slot in (36 + k, 2 * k)), "close", "tp 2 0 -1", "tick 2",
                *[l for _ in range(12) for l in ("block -1 0 3 76 5", "tick 6", "block -1 0 3 0 0", "tick 6")], "tick 20")
    yield lines("rain-on-roof", 5, "difficulty 0", *HALL, "time 6000", "fill -2 4 -2 2 4 2 1", "rain 600 0", "tick 300", "tp 4 0 4", "block 0 0 0 10 0", "tick 3", "block 0 0 0 0 0", "tick 20")
    yield lines("sign", 45, "difficulty 0", *HALL, "look 0 60", "give 0 323 2 0", "tick 5", "press r", "tick 5", "type melon", "tick 3", "tap 200", "tap 28",
                "type two", "tick 12", "button 0", "tick 10", "look 90 60", "tick 2", "press r", "tick 3", "type x", "tap 1", "tick 10")
    # The screen that is open when a tick starts gets all input of that tick, even what comes after it has closed.
    press = ("mouse 0 1", "mouse 0 0")
    sign = ("difficulty 0", *HALL, "look 0 60", "give 0 323 2 0", "tick 5", "press r", "tick 5", "type melon", "tick 3", "point button 0")
    yield lines("late-sign", 70, *sign, *press, "tap 28", "type xy", "tick 11")
    yield lines("late-sign-twice", 71, *sign, *press, *press, "tap 14", "tick 11", "look 90 60", "tick 2", "press r", "tick 3", "type x", "button 0", "tick 5")
    yield lines("late-options", 72, "difficulty 0", *HALL, "tick 5", "tap 1", "tick 3", "point button 0", *press, *press, "tick 6", "point button 200", *press, *press,
                "tick 6", "point button 0", *press, "tap 1", "tick 6", "tap 1", "tick 10")
    yield lines("late-escape", 73, "difficulty 0", *HALL, "tick 5", "tap 1", "tick 3", "tap 1", "tap 1", "tick 11", "tap 1", "tick 2", "tap 1", "key 17 1", "tick 11",
                "key 17 0", "tick 5")
    yield lines("late-inventory", 74, "difficulty 0", *HALL, "give 0 1 5 0", "tick 5", "tap 18", "tick 5", "tap 18", "tap 18", "tick 11", "tap 18", "tick 3",
                "point slot 36", *press, "tap 1", "tap 1", "tick 11")
    yield lines("late-statistics", 75, "difficulty 0", *HALL, "tick 5", "tap 1", "tick 2", "point button 4", *press, *press, "tick 11", "tap 1", "tick 2", "point button 5",
                *press, *press, "tick 4", "tap 1", "tap 1", "tick 9")
    yield lines("animals", 46, "difficulty 0", *HALL, "summon Pig 0 0 2", "look 0 25", "give 0 329 1 0", "give 1 4 9 0", "give 2 359 1 0", "tick 5", "press r", "tick 5",
                "press r", "tick 40", "tap 42", "look 0 85", "press r", "tick 10", "look 0 25", "summon Sheep 0 0 2", "select 2", "tick 3", "press r", "tick 20", "press l", "tick 20")
    yield lines("blocks", 47, "difficulty 0", *HALL, "look 0 50", "give 0 4 3 0", "give 1 50 5 0", "give 2 5 9 0", "give 3 326 1 0", "tick 5", "press r", "tick 6", "press m",
                "tick 4", "wheel -120", "tick 2", "look 60 50", "press r", "tick 6", "press m", "tick 2", "wheel 120", "tick 2", "select 3", "look 120 50", "tick 3",
                "press r", "tick 30", "press r", "tick 10", "drop", "tick 30")
    yield lines("hurting", 48, "difficulty 0", *HALL, "hurt 3", "tick 25", "block 0 0 0 51 0", "tick 40", "block 0 0 0 9 0", "block 0 1 0 9 0", "tick 40",
                "block 0 0 0 0 0", "block 0 1 0 12 0", "tick 30")
    yield lines("riding", 49, "difficulty 0", *HALL, "fill 0 0 1 0 0 8 66", "block 0 0 0 66 0", "summon Minecart 0 0 1", "look 0 40", "tick 5", "press r", "tick 5",
                "move f 1", "tick 40", "press r", "tick 20", "move f 0", "tick 10")
    yield lines("map", 50, "difficulty 0", "give 0 358 1 0", "look 0 50", "tick 30", "move f 1", "tick 40", "move f 0", "look 0 0", "tick 10", "press l", "tick 10")
    yield lines("fishing-line", 51, "difficulty 0", *HALL, "give 0 346 1 0", "look 0 10", "tick 10", "press r", "tick 40", f"tap {f5}", "tick 5", "press r", "tick 20")
    yield lines("portal", 52, "difficulty 0", *HALL, *PORTAL, *STEP, *THROUGH, "tick 20")
    # Into land that is not there yet: by a jump, by a respawn far from the bed, and through a portal. The way back needs a save: see
    # tools/test_restart_parity.py.
    yield lines("jump-far", 53, "difficulty 0", "tick 5", "look 40 20", "goto 700 70 -520", "tick 6", "turn 900 0", "goto 1200 64 300", "tick 20")
    yield lines("respawn-far", 54, "difficulty 0", "tick 5", "goto 900 90 -700", "tick 10", "look 200 10", "health 0", "tick 30", "respawn", "tick 3", "turn 700 0", "tick 20")
    yield lines("portal-far", 55, "difficulty 0", "tick 5", "goto 640 100 640", "tick 2", *HALL, *PORTAL, *STEP, *THROUGH, "tick 20")

    # Sounds that no other game makes: water boils away in the Nether, a ghast shoots, pigmen get angry, a torch switches itself off and
    # on until it burns out, a trapdoor obeys a lever, and big slimes attack.
    yield lines("nether-noises", 59, "difficulty 2", "nether", *HALL, "health 200", "give 0 326 1 0", "give 1 276 1 0", "look 0 45", "tick 2", "press r", "tick 5",
                "select 1", "look 0 15", "summon PigZombie 0 0 2", "summon PigZombie 3 0 3", "tick 2", "press l", "tick 60", "summon Ghast 0 2 14", "look 0 0", *["health 200", "tick 40"] * 5)
    yield lines("torch-burns-out", 60, "difficulty 0", *HALL, "block 0 0 3 1 0", "block 1 1 3 1 0", "block 0 1 3 55 0", "block 1 0 3 76 1", "tick 150")
    yield lines("trapdoor-by-lever", 61, "difficulty 0", *HALL, "block 0 1 4 1 0", "block 0 1 3 96 0", "block 1 0 3 1 0", "block 1 1 3 69 5", "look -18.4 5.8", "tick 2",
                "press r", "tick 10", "press r", "tick 10")
    yield lines("slimes", 62, "difficulty 2", *HALL, "summon Slime 0 0 2", "summon Slime 2 0 0", "summon Slime -2 0 0", "summon Slime 0 0 -2", *["health 20", "tick 40"] * 4)

    yield lines("pause", 40, "difficulty 0", "move f 1", "tick 20", "tap 1", "tick 30", "button 4", "tick 10", "move f 0", "move f 1", "tick 20",
                "hold l 1", "tick 5", "tap 1", "tick 5", "tap 1", "tick 20", "hold l 0", "tick 5")
