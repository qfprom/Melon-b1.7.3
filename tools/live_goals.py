"""What each game of tools/test_live_parity.py is for, checked against what happened in the real client.

A game can be equal because nothing happened in it. So each script has goals here, by name and seed, and a game that misses
one fails. A goal is a pattern for facts, with the least number of times in front (1 if there is none). The facts come from
tools/oracle/live/Facts.java and from Beta's own output:

    worn <id>                       a tool or piece of armour the player has gets more damage
    came|went|died <entity>, hurt <entity>, caught-fire [<entity>]    <entity> is Player, a name of the save format, `Item <id>`, or null for an egg or a hook
    changed <entity> <old>><new>    of pigs, sheep and wolves the flags of a save, of wolves the owner too
    got|lost <id>:<damage>          items the player has more or less of
    screen <name>|none              a window opens or closes
    block <id>><id>, turned <id>:<meta>><meta>    near the player
    tile <kind> <what is in it>
    slept, slept-long, woke, got-on <entity>, got-off, into-water, new-player, world <n>, bolt, rain
    mined|made|used|broke <id>, walked, swam, fell, climbed, dived, by-cart, by-boat, by-pig (in cm), jumped, dropped, ...
    heard <sound>                   as the sound card gets it
"""
import re
from collections import Counter

STATS = {2000: "walked", 2001: "swam", 2002: "fell", 2003: "climbed", 2005: "dived", 2006: "by-cart", 2007: "by-boat", 2008: "by-pig", 2010: "jumped", 2011: "dropped",
         2020: "dealt", 2021: "taken", 2022: "deaths", 2023: "mob-kills", 2025: "fish-caught"}
ITEM_STATS = {0x100: "mined", 0x101: "made", 0x102: "used", 0x103: "broke"}

SHOT = "came Arrow"
FOE = "came (Zombie|Skeleton|Creeper|Spider|Slime)"
BOOM = "heard random.explode"

GOALS = {
    "quiet-day 7": ["came (Pig|Cow|Sheep|Chicken|Squid)"],
    "walk 42": ["1000 walked", "3 jumped"],
    "walk-far 1234": ["4000 walked", "5 jumped"],
    "night 99": ["3 " + FOE],
    "storm 5": ["rain", "bolt", "heard ambient.weather.rain"],
    "dig-down 11": ["3 mined .*", "3 block .*>0"],
    "click-timing 12": ["2 used 3", "mined 3"],
    "tools 13": ["mined 1", "broke 270"],
    "windows 14": ["screen Inventory", "screen Workbench", "screen Chest", "screen Furnace", "4 got 5:0", "tile Furnace burning .*", "tile Chest .*", "dropped"],
    "bed 15": ["slept", "slept-long", "died Player", "new-player"],
    "bed-explodes 103": ["2 block 26>0", BOOM, "hurt Player", "10 block .*>(0|51)"],
    "bed-kills 105": [BOOM, "died Player", "came Item 4"],
    "tnt-underfoot 106": ["came PrimedTnt", BOOM, "hurt Player"],
    "lightning 108": ["came PigZombie", "hurt Player", "caught-fire", "hurt Creeper"],
    "cactus 110": ["3 hurt Player", "lost 299:0"],
    "own-arrow 110": ["10 " + SHOT, "hurt Player"],
    "dispenser 103": [SHOT, "hurt Player"],
    "burning 105": ["caught-fire", "hurt Player", "into-water"],
    "cart-crash 106": ["came Minecart", "got-on Minecart", "went Minecart"],
    "dogs 105": ["2 changed Wolf .*", "hurt Pig"],
    "painting-29 108": ["came Painting", "went Painting", "came Item 321"],
    "painting-33 108": ["came Painting", "went Painting", "came Item 321"],
    "posthumous 30": ["died Player", SHOT, "hurt Chicken", "new-player"],
    "armour 31": ["hurt Player", "hurt (Zombie|Spider)", "worn (298|299|300|301)"],
    "farm 32": ["heard mob.(pig|cow|sheep|chicken)"],
    "explosion 33": ["2 came PrimedTnt", BOOM, "20 block .*>0"],
    "fluids 34": ["10 block 0>(8|9)", "block 0>(10|11)", "block 10>49", "heard random.fizz"],

    "buckets 41": ["got 326:0", "got 327:0", "2 lost 326:0", "2 lost 327:0", "2 got 325:0"],
    "water-and-lava 42": ["block .*>49", "heard random.fizz"],
    "milk-and-wool 43": ["got 335:0", "changed Sheep .*", "came Item 35", "died Cow"],
    "saddle 44": ["changed Pig 0>1", "got-on Pig", "100 by-pig", "got-off"],
    "wolf 45": ["changed Wolf .*,>.*,Player", "3 changed Wolf .*", "hurt Zombie", "hurt Skeleton"],
    "wild-wolves 46": ["hurt Sheep", "hurt Player", "hurt Wolf"],
    "paintings 47": ["4 came Painting", "4 went Painting", "came Item 321"],
    "signs 48": ["screen Sign", r"tile Sign Hello\|\|a\+b=3\|", r"tile Sign \|\|\|x", "got 323:0"],
    "maps 49": ["lost 358:.*|map-steps", "died Player", "new-player", "1000 walked"],
    "compass-and-clock 50": ["200 walked"],
    "fishing 51": ["fish-caught", "came null", "rain"],
    "hooked 52": ["hurt Cow|heard .*"],
    "farm-to-bread 53": ["4 used 293", "block .*>59", "2 block 59>0", "got 296:0", "got 297:0", "lost 297:0"],
    "bonemeal 54": ["block 6>17", "10 block 0>18", "block 0>(31|37|38)", "2 lost 351:15"],
    "food 55": ["10 healed Player", "lost 260:0", "lost 297:0", "lost 282:0", "got 281:0", "turned 92:.*"],
    "boat 56": ["came Boat", "got-on Boat", "500 by-boat", "got-off"],
    "boat-broken 156": ["2 came Boat", "2 went Boat", "came Item (5|280|333)"],
    "minecart 58": ["got-on Minecart", "got-off"],
    "minecart-ride 92": ["got-on Minecart", "500 by-cart", "got-off"],
    "minecart-booster 93": ["got-on Minecart", "500 by-cart", "2 turned 28:.*"],
    "minecart-furnace 94": ["2 came Minecart", "changed Minecart >driven", "screen Chest"],
    "minecart-powered 59": ["came Minecart", "got-on Minecart", "got-off"],
    "minecart-hill 60": ["2 came Minecart"],
    "tnt-chain 61": ["5 came PrimedTnt", BOOM, "came FallingSand"],
    "explosions-near 62": ["hurt Player", BOOM, "20 block .*>0", "worn (310|311|312|313)"],
    "redstone-clock 63": ["10 (turned|block) (93|94).*", "3 heard random.click", "heard note.*"],
    "dispenser-fires 64": ["3 " + SHOT, "came null", "came Snowball", "came Item 1"],
    "throwing 65": ["6 came Snowball", "came Chicken", "5 " + SHOT, "hurt Pig", "got 262:0"],
    "tools-break 71": ["broke 285", "broke 290", "broke 268", "broke 359", "2 block 2>60"],
    "hurt-in-armour 80": ["broke (302|303|304|305)|3 lost (302|303|304|305):.*", "10 worn (302|303|304|305)"],
    "falls 85": ["15 hurt Player", "10000 fell", "died Player"],
    "soft-landings 86": ["into-water", "fell", "hurt Player"],
    "ladder-fall 95": ["100 climbed"],
    "hazards 87": ["caught-fire", "5 hurt Player", "died Player", "new-player", "heard random.fizz"],
    "void 88": ["died Player", "new-player"],
    "doors-and-switches 89": ["block 0>64", "block 0>71", "block 0>96", "block 0>69", "block 0>77", "block 0>70", "turned 64:.*", "turned 71:.*", "turned 96:.*", "turned 69:.*", "turned 77:.*", "turned 70:.*"],
    "jukebox-and-notes 90": ["2 tile Jukebox .*", "3 tile Note .*", "heard record .*", "4 heard note.*"],
    "chests 91": ["2 block 0>54", "screen Chest", "mined 54", "came Item 54", "came Item 17"],

    "doors 41": ["4 turned 64:.*", r"4 sound le\.a\(Lfd;IIIZ\)V#0", "10 heard random.door"],
    "trapdoors 42": ["6 turned 96:.*", "heard random.door"],
    "fire-put-out 43": ["4 block 51>0", "heard random.fizz", "4 heard random.fizz", "block 87>0"],
    "dispenser 44": ["screen Dispenser", SHOT, "came Item 4", "heard random.bow"],
    "ladders 45": ["100 climbed", "used 65", "used 4", SHOT, "mined 65"],

    "dead-for-long 41": ["died Player", "new-player"],
    "lineup 42": ["heard mob.*"],
    "dressed 43": ["screen Inventory", "walked"],
    "furniture 44": ["came Painting", "tile Spawner .*"],
    "dispenser 48": ["screen Dispenser", SHOT, "came Snowball", "came Item 4", "heard random.bow"],
    "rain-on-roof 5": ["rain", "2 heard ambient.weather.rain", "hurt Player", "heard random.fizz"],
    "sign 45": ["2 screen Sign", r"tile Sign .*melon.*", "tile Sign .*two.*", "tile Sign .*x.*"],
    "last-slice 94": ["6 block 92>0", "23 healed Player", "heard step.cloth"],
    "fish-on-land 95": ["came null", "went null", "went Item 349", "got 349:0", "fish-caught"],
    "squashed-stacks 98": ["12 got 4:0", "got 270:5", "screen Inventory"],
    "tree-over-torches 96": ["7 block 6>17", "8 block 76>18", "8 turned 71:4>0", "8 turned 71:12>8"],
    "bare-blocks 99": ["screen Furnace", "screen Dispenser", "screen Chest"],
    "late-sign 70": ["screen Sign", "screen none", r"tile Sign melon\|xy\|\|"],
    "late-sign-twice 71": ["2 screen Sign", "3 heard random.click", r"tile Sign melo\|\|\|"],
    "late-options 72": ["3 screen Pause", "screen co", "5 heard random.click"],
    "late-escape 73": ["2 screen Pause", "2 screen none"],
    "late-inventory 74": ["2 screen Inventory", "2 screen none", "dropped"],
    "late-statistics 75": ["2 screen Pause", "2 screen none", "4 heard random.click"],
    "animals 46": ["got-on Pig", "got-off", "changed Sheep .*", "came Item 35"],
    "blocks 47": ["used 4", "used 50", "got 8:0|lost 326:0|used 326", "dropped"],
    "hurting 48": ["hurt Player", "caught-fire", "into-water"],
    "riding 49": ["got-on Minecart", "got-off"],
    "map 50": ["map"],
    "fishing-line 51": ["came null"],
    "portal 52": ["world -1", "heard portal.travel"],
    "jump-far 53": ["new-land"],
    "respawn-far 54": ["died Player", "new-player", "new-land"],
    "portal-far 55": ["world -1", "heard portal.travel", "new-land"],
    "pause 40": ["2 screen Pause", "2 screen none", "100 walked"],

    "maps-of-the-top 93": ["map"],
    "plate-behind 97": ["5 block 0>72", "3 turned 72:.*"],
    "death-at-window-0 94": ["screen Inventory", "died Player", "new-player"],
    "death-at-window-1 95": ["screen Workbench", "died Player", "new-player"],
    "death-at-window-2 96": ["screen Chest", "died Player", "new-player"],
    "window-from-held-button 92": ["screen Chest", "screen none"],
    "portal-workbench 56": ["screen Workbench", "screen none", "2 heard portal.trigger"],
    "portal-workbench-full 57": ["screen Workbench", "screen none", "heard portal.trigger"],
    "portal-inventory 58": ["screen Inventory", "screen none", "heard portal.trigger"],
    "random-riding 300": ["got-on (Boat|Minecart|Pig)", "20 (got|lost|block|turned) .*"],
    "random-wiring 301": ["10 (block|turned) .*"],
    "random-fighting 302": ["3 hurt (Zombie|Skeleton|Creeper|Spider|Pig|Sheep|Cow|Chicken|Wolf|Slime|PigZombie|Squid)", "hurt Player"],
    "random-farming 303": ["10 (block|turned) .*", "10 (got|lost) .*"],
    "random-storing 304": ["3 screen (Chest|Furnace|Dispenser|Workbench|Inventory)", "20 (got|lost) .*"],
    "nether-noises 59": ["heard random.fizz", "came Fireball|came null", "hurt PigZombie", "heard mob.ghast.charge", "heard mob.ghast.fireball", "heard mob.zombiepig.zpigangry"],
    "torch-burns-out 60": ["8 block 76>75", "heard random.fizz"],
    "trapdoor-by-lever 61": ["2 turned 96:.*", "2 turned 69:.*", "2 heard random.door"],
    "slimes 62": ["hurt Player", "heard mob.slimeattack"],

    # tools/hands_cases.py. Everything there has the seed 7.
    "chest-first-half-gone 7": ["screen Chest", "screen none", "came Item .*"],
    "chest-second-half-gone 7": ["screen Chest", "came Item .*"],
    "chest-gone 7": ["screen Chest", "screen none", "lost 4:0"],
    "furnace-gone 7": ["screen Furnace", "screen none", "lost 4:0"],
    "dispenser-gone 7": ["screen Dispenser", "screen none", "lost 4:0"],
    "chest-cart-gone 7": ["came Minecart", "screen Chest", "went Minecart", "screen none"],
    "hand-dips 7": ["used 1", "lost 260:0", "lost 332:0", "used 259", "screen Workbench"],
    "piston-painting 7": ["came Painting", "went Painting", "came Item 321", "block .*>36|heard tile.piston.out"],
    "build-into-333 7": ["came Boat", "used (12|354)"],
    "build-into-328 7": ["came Minecart", "got-on Minecart"],
    "furnace-lights 7": ["screen Furnace", "tile Furnace burning .*", "tile Furnace cold makes 265.*", "got 265:0"],
    "dig-with-359-0 7": ["block 18>0", "mined 30", "got 359:.*"],
    "dig-with-359-238 7": ["block 18>0", "broke 359|lost 359:238"],
    "dig-with-267-250 7": ["block 18>0", "broke 267"],
    "dig-with-278-1561 7": ["block 18>0", "broke 278"],
    "dig-with-258-0 7": ["block 18>0", "mined 5", "used 258"],
    "dig-with-329-0 7": ["block 18>0", "mined 5"],
    "dig-with-0-0 7": ["block 18>0", "mined 5"],
    "meet-with-359-0 7": ["changed Sheep .*", "came Item 35"],
    "meet-with-359-238 7": ["changed Sheep .*", "broke 359|lost 359:238"],
    "meet-with-329-0 7": ["changed Pig 0>1", "lost 329:0", "got-on Pig"],
    "meet-with-351-1 7": ["changed Sheep .*", "lost 351:1"],
    "meet-with-351-15 7": ["hurt (Sheep|Pig|Cow)"],
    "meet-with-267-250 7": ["broke 267", "died (Sheep|Pig|Cow)"],
    "meet-with-277-1561 7": ["broke 277"],
    "meet-with-290-5 7": ["hurt (Sheep|Pig|Cow)"],
    "meet-with-325-0 7": ["hurt Cow"],
    "meet-with-264-0 7": ["hurt (Sheep|Pig|Cow)"],
}
for n in range(4):
    GOALS[f"respawn-{n} {(103, 105, 106, 108)[n]}"] = ["10 died Player", "10 new-player"]
    GOALS[f"death-in-fall-{n} {81 + n}"] = ["10 died Player", "10 new-player", "fell"]
for n, seed in enumerate((103, 110)):
    GOALS[f"respawn-hunted-{n} {seed}"] = ["19 died Player", "19 new-player"]
for mob in ("Zombie", "Skeleton", "Creeper"):
    GOALS[f"killed-by-{mob.lower()} {20 + len(mob)}"] = ["hurt Player", "died Player", "new-player"]
for n, (kind, some) in enumerate({"wood": (270, 271, 269), "stone": (274, 275, 273), "iron": (257, 258, 256), "gold": (285, 286, 284), "diamond": (278, 279, 277)}.items()):
    GOALS[f"mining-{kind} {66 + n}"] = ["6 mined .*"] + [f"used {id}" for id in some]
for name, ids in (("leather", "298|299|300|301"), ("gold", "314|315|316|317")):
    GOALS[f"armour-wears-{name} {72 + len(name)}"] = ["10 hurt Player", f"5 worn ({ids})"]
# A random game has no plan. It has to be lively.
for n in range(8):
    GOALS[f"random-{n} {200 + n}"] = ["came .*", "2 screen .*", "20 (got|lost|block|turned) .*"]
    GOALS[f"broken-window-{n} 7"] = ["screen (Chest|Furnace|Dispenser)", "screen none", "5 (got|lost) .*"]
for n in range(24):
    GOALS[f"hands-{n} 7"] = ["2 used .*", "20 (got|lost|block|turned) .*"]


def facts(beta):
    """How often each thing happened, from the output of the real client."""
    all, stats, chunks, me = Counter(), {}, [], None
    for line in beta:
        if line.startswith("  did "):
            _, _, _, n, fact = line.split(" ", 4)
            all[fact] += int(n)
        elif line.startswith("  sound "):
            words = line.split()
            all["heard " + (" ".join(words[1:3]) if words[1] in ("interface", "record") else words[1])] += 1
        elif line.startswith("  me "):
            stats = dict(pair.split(":") for pair in line.split(" stats", 1)[1].split())
            # The script itself may kill or hurt the player, between two ticks.
            last, me = me, line.split()
            if last:
                all["died Player"] += int(me[1]) <= 0 < int(last[1])
                for a, b in zip(last[7:47], me[7:47]):
                    a, b = a.split(","), b.split(",")
                    all[f"worn {b[0]}"] += len(a) == len(b) == 3 and a[0] == b[0] and int(a[2]) < int(b[2])
        elif line.startswith("  map "):
            all["map"] += 1
        elif line.startswith("t ") and " weather " in line:
            words = line.split()
            all["rain"] += words[words.index("weather") + 1] == "1"
            chunks.append(int(words[words.index("chunks") + 1]))
    for id, value in stats.items():
        id = int(id)
        all[f"{ITEM_STATS[id >> 16]} {id & 0xffff}" if id >> 16 in ITEM_STATS else STATS.get(id, f"stat {id}")] += int(value)
    # Making the land where a script puts the player takes many chunks in one tick.
    all["new-land"] += sum(b - a > 20 for a, b in zip(chunks[1:], chunks[2:]))
    return all


def missed(script, beta):
    """The goals that a game has not reached, or a word about a script that has none."""
    name, seed = script.split("\n", 1)[0].split()[1:3]
    if "+" in name:
        return []  # The same script in another world (--seeds=), where it need not work out.
    goals = GOALS.get(f"{name} {seed}")
    if goals is None:
        return ["no goals in tools/live_goals.py"]
    happened, out = facts(beta), []
    for goal in goals:
        least, what = re.fullmatch(r"(?:(\d+) )?(.*)", goal).groups()
        found = sum(n for fact, n in happened.items() if re.fullmatch(what, fact.replace("interface ", "")))
        if found < int(least or 1):
            out.append(f"{goal} ({found})")
    return out
