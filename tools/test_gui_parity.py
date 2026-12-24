"""GUI parity: runs the jar's own screen classes at fuzzed sizes, options, contents and input, then compares every quad,
texture coordinate, colour, string and resulting action with crates/client/src/gui. Exits nonzero on any mismatch.
Usage: python tools/test_gui_parity.py [--cases N per screen] [--seed S] [--only screen,...] [--png DIR]"""
import argparse, os, random, subprocess, sys
from urllib.parse import quote
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gui_oracle_lib as lib

CHARS = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 .,!?-_'()[]#$%&*+<>"
WORDS = ["the", "creeper", "a", "Notch", "diamonds", "in", "World", "at", "iiiii", "WWWWW", "stairs", "to", "&e", "100%"]
NOW = 1300000000000
# Items that no crafting recipe takes, so the result slot stays empty.
INERT = [7, 18, 19, 26, 51, 52, 60, 81, 90, 256, 267, 276, 283, 298, 302, 310, 319, 325, 329, 332, 344, 349, 356]

def esc(s):
    return quote(s, safe="")

class Gen:
    def __init__(self, seed, tables):
        self.r = random.Random(seed)
        self.items = tables["items"]
        self.stats = tables["stats"]
        self.keys = tables["keys"]

    def words(self, lo, hi):
        r = self.r
        if r.random() < .3:
            return "".join(r.choice(CHARS) for _ in range(r.randint(lo * 3, hi * 4)))
        s = " ".join(r.choice(WORDS) for _ in range(r.randint(lo, hi)))
        if s and r.random() < .15:
            i = r.randrange(len(s))
            s = s[:i] + "\u00a7" + r.choice("0123456789abcdefgx") + s[i:]
        return s

    def name(self, n):
        return "".join(self.r.choice("abcXYZ019 -_") for _ in range(self.r.randint(1, n)))

    def stack(self, ids=None):
        r = self.r
        i, top = r.choice(self.items)
        if ids:
            i, top = r.choice(ids), 0
        damage = r.randint(0, top) if top else r.choice([0, 0, 0, 1, 2, 3, 7, 14, 15])
        if i == 44:
            damage &= 3  # Beta itself crashes on the name of any other slab.
        return "%d_%d_%d" % (i, r.choice([1, 1, 2, 9, 10, 63, 64, 127]), damage)

    def slots(self, n, density, ids=None, pop=False):
        out = []
        for i in range(n):
            if self.r.random() < density:
                out.append("%d_%s%s" % (i, self.stack(ids), "_%d" % self.r.randint(0, 5) if pop and self.r.random() < .4 else ""))
        return "+".join(out)

    def base(self):
        r = self.r
        p = {"pw": r.choice([320, 427, 640, 854, 1280, 1920, r.randint(200, 2600)]), "ph": r.choice([240, 480, 720, 1080, r.randint(150, 1500)]),
             "gs": r.randint(0, 3), "t": NOW + r.randint(0, 40000000000), "ana": int(r.random() < .15), "fancy": r.randint(0, 1),
             "music": r.choice([0, 1, round(r.random(), 3)]), "sound": r.choice([0, 1, round(r.random(), 3)]), "sens": r.choice([0, 1, round(r.random(), 3)]),
             "invert": r.randint(0, 1), "dist": r.randint(0, 3), "bob": r.randint(0, 1), "agl": r.randint(0, 1), "fps": r.randint(0, 2), "ao": r.randint(0, 1),
             "diff": r.randint(0, 3), "nosession": int(r.random() < .2), "splash": esc(self.words(1, 6)), "seedless": 1}
        # Menus also run over a world: pause leads to the options.
        p["world"] = r.randint(0, 1)
        if r.random() < .3:
            p["keys"] = "_".join(str(r.choice(self.keys)) for _ in range(10))
        return p

    def size(self, p):
        w, h = p["pw"], p["ph"]
        s, limit = 1, p["gs"] or 1000
        while s < limit and w // (s + 1) >= 320 and h // (s + 1) >= 240:
            s += 1
        return -(-w // s), -(-h // s)

    def worlds(self):
        r = self.r
        n = r.choice([0, 1, 2, 5, 12])
        names = set()
        while len(names) < n:
            names.add(r.choice(["World%d" % r.randint(1, 9), self.name(9)]))
        return "!".join("%s~%s~%d~%d~%d" % (esc(f), r.choice(["*", esc(self.words(1, 3))]), r.randint(0, 2 * NOW), r.choice([0, 1000, r.randint(0, 10**9)]), int(r.random() < .3)) for f in sorted(names))

    def spots(self, screen, w, h):
        """Places worth clicking, per screen."""
        x, r = w // 2, self.r
        b = {"title": [(x, h // 4 + 48 + d) for d in (5, 30, 54, 78)] + [(x - 60, h // 4 + 138), (x + 60, h // 4 + 138)],
             "options": [(x + d, h // 6 + 24 * k + 8) for d in (-100, 60) for k in range(3)] + [(x, h // 6 + d) for d in (115, 140, 175)],
             "video": [(x + d, h // 6 + 24 * k + 8) for d in (-100, 60) for k in range(4)] + [(x, h // 6 + 175)],
             "controls": [(x + d, h // 6 + 24 * k + 8) for d in (-130, 30) for k in range(5)] + [(x, h // 6 + 175)],
             "pause": [(x + d, h // 4 - 16 + k) for d in (-60, 60) for k in (30, 54, 102, 126)],
             "death": [(x, h // 4 + 80), (x, h // 4 + 104)],
             "worlds": [(x + d, 32 + 36 * k + 10) for d in (-50, 50) for k in range(5)] + [(x + d, h - k) for d in (-120, -40, 60) for k in (45, 20)],
             "packs": [(x, 32 + 36 * k + 10) for k in range(5)] + [(x - 80, h - 40), (x + 80, h - 40)],
             "stats": [(x + d, h - 45) for d in (-120, 0, 100)] + [(x + 60, h - 20)] + [(x - 108 + d, 40 + k) for d in (50, 90, 105, 140, 155, 190, 205) for k in (0, 20, 40)],
             "create": [(x, h // 4 + 115), (x, h // 4 + 140), (x, 70), (x, 125)], "rename": [(x, h // 4 + 115), (x, h // 4 + 140), (x, 70)],
             "multiplayer": [(x, h // 4 + 115), (x, h // 4 + 140), (x, h // 4 + 65)], "confirm": [(x - 60, h // 6 + 100), (x + 60, h // 6 + 100)],
             "sleep": [(x, h - 30)], "sign": [(x, h // 4 + 128)], "achievements": [(x + 50, h // 2 + 80)] + [(x + r.randint(-110, 110), h // 2 + r.randint(-80, 70)) for _ in range(6)]}
        out = b.get(screen, [(x, h // 4 + 140)])
        if screen in ("inventory", "workbench", "chest", "furnace", "dispenser"):
            out = [(x + r.randint(-95, 95), h // 2 + r.randint(-90, 90)) for _ in range(8)]
        return out

    def draw(self, screen, w, h, time=None):
        mx, my = self.r.choice(self.spots(screen, w, h) + [(self.r.randint(-5, w + 5), self.r.randint(-5, h + 5))])
        return "D:%d:%d:%.3f%s" % (mx, my, self.r.random(), ":%d" % time if time else "")

    def events(self, screen, p):
        r = self.r
        w, h = self.size(p)
        now = p["t"]
        ev = [self.draw(screen, w, h)]
        lists = screen in ("worlds", "packs", "stats", "achievements")
        typing = screen in ("create", "rename", "multiplayer", "chat", "sleep", "sign", "controls")
        for _ in range(r.randint(0, 7)):
            now += r.randint(1, 400)
            kind = r.random()
            if lists and kind < .55 or kind < .3:
                x, y = r.choice(self.spots(screen, w, h))
                if lists and r.random() < .3:
                    x, y = r.choice([(w // 2 + 127, r.randint(30, max(31, h - 60))), (w // 2 - r.randint(-90, 90), r.randint(30, max(31, h - 60)))])
                button = 0 if r.random() < .85 else r.choice([1, 2])
                # The game delivers the press, then draws with the button held.
                if button == 0:
                    ev.append("B:1")
                ev.append("M:%d:%d:%d" % (x, y, button))
                if button == 0:
                    ev.append("D:%d:%d:0.5:%d" % (x, y, now))
                    for _ in range(r.randint(0, 3)):
                        x += r.randint(-30, 30)
                        y += r.randint(-40, 40)
                        ev.append("D:%d:%d:%.2f:%d" % (x, y, r.random(), now))
                    ev += ["B:0", "R:%d:%d:0" % (x, y), "D:%d:%d:0.5:%d" % (x, y, now)]
                    if screen in ("worlds", "packs") and r.random() < .3:
                        ev += ["B:1", "D:%d:%d:0.5:%d" % (x, y, now + r.choice([100, 249, 250, 400])), "B:0"]
            elif lists and kind < .6:
                ev += ["K:27:1", self.draw(screen, w, h, now)]
            elif kind < .8 and typing or kind < .4:
                for _ in range(r.randint(1, 12)):
                    c = r.choice(CHARS)
                    ev.append(r.choice(["K:%d:30" % ord(c)] * 9 + ["K:8:14", "K:0:42", "K:9:15", "K:0:200", "K:0:208", "K:13:28", "K:13:28", "K:27:1", "K:%d:%d" % (ord("e"), 18)]))
                    if ev[-1] in ("K:13:28", "K:27:1"):
                        break
                ev.append(self.draw(screen, w, h, now))
            else:
                ev += ["T:%d" % r.choice([1, 3, 6, 19, 25]), self.draw(screen, w, h, now)]
        if r.random() < .3:
            ev.insert(1, "S:1")
        return ev

    def world_state(self, p):
        r = self.r
        p.update(world=1, remote=int(r.random() < .3), hp=r.choice([20, 20, r.randint(0, 20)]), php=r.randint(0, 20), hurt=r.choice([0, r.randint(0, 20)]), air=r.choice([300, r.randint(-20, 300)]),
                 water=r.randint(0, 1), armor=r.choice([0, r.randint(0, 20)]), sel=r.randint(0, 8), score=r.choice([0, r.randint(0, 9999)]), saving=r.randint(0, 1),
                 inv=self.slots(36, r.choice([0, .3, .9]), pop=True))

    def case(self, screen):
        r, p = self.r, self.base()
        text = lambda lo, hi: esc(self.words(lo, hi))
        menu = screen in ("title", "worlds", "create", "rename", "multiplayer", "connecting", "conflict")
        if menu:
            p["world"] = 0
        if screen in ("title", "worlds", "create", "rename"):
            p["worlds"] = self.worlds()
        if screen == "title":
            p.update(applet=int(r.random() < .2))
            if r.random() < .3:
                p["t"] = r.choice([1320796800000, 1306886400000, 1324684800000, 1293840000000]) + r.randint(-3600000, 90000000)
        if screen in ("title", "packs"):
            p["packs"] = "!".join("%s~%s~%s" % (text(1, 3), text(1, 4), text(0, 4)) for _ in range(r.choice([0, 1, 3, 9])))
        if screen == "packs":
            p["pack"] = r.randint(0, len([x for x in p["packs"].split("!") if x]))
        if screen in ("title", "multiplayer"):
            p["server"] = esc(r.choice(["", "localhost", "example.org_25566", "192.168.0.1_x", self.name(20)]))
        if screen == "rename":
            p["worlds"] = "home~%s~5~6~0" % text(1, 3)
            p["folder"] = "home"
        if screen == "confirm":
            p.update(l1=text(1, 6), l2=text(1, 8), b1=text(1, 2), b2=text(1, 2), n=r.randint(0, 9))
        if screen == "connecting" and r.random() < .5:
            p["status"] = text(1, 5)
        if screen == "disconnected":
            p.update(k1=r.choice(["disconnect.lost", "connect.failed", text(1, 3)]), k2=r.choice(["disconnect.endOfStream", "disconnect.closed", "disconnect.genericReason"]))
            if p["k2"] == "disconnect.genericReason" or r.random() < .2:
                p["arg"] = text(1, 4)
        if screen in ("pause", "chat", "sleep", "death", "sign", "achievements", "stats", "inventory", "workbench", "chest", "furnace", "dispenser", "downloading", "hud"):
            self.world_state(p)
        if screen in ("pause", "achievements", "stats"):
            p["stats"] = "+".join("%d_%d" % (s, r.choice([1, r.randint(1, 99), r.randint(1, 10**r.randint(2, 9))])) for s in self.stats if r.random() < r.choice([0, .1, .6]))
        if screen == "sign":
            p.update(wall=r.randint(0, 1), s0=text(0, 1)[:9].rstrip("%"), s2="abc")
            p["signmeta"] = r.randint(2, 5) if p["wall"] else r.randint(0, 15)
            p["s0"] = esc(self.name(15))
        if screen in ("inventory", "workbench"):
            n = 4 if screen == "inventory" else 9
            if r.random() < .3:
                p.update(grid="%d_17_%d_0" % (r.randrange(n), r.randint(1, 64)), result="0_5_4_0")
            else:
                p["grid"] = self.slots(n, r.random(), INERT)
        if screen == "inventory":
            p["worn"] = "+".join("%d_%d_1_%d" % (i, k, r.randint(0, 3 if k == 86 else 40)) for i, k in ((0, 301), (1, 304), (2, 311), (3, r.choice([86, 298]))) if r.random() < .5)
        if screen in ("chest", "furnace", "dispenser"):
            rows = r.choice([3, 6])
            p.update(rows=rows, title=esc(r.choice(["Chest", "Large chest"])), box=self.slots({"chest": rows * 9, "furnace": 3, "dispenser": 9}[screen], r.random()))
        if screen == "furnace":
            p.update(burn=r.choice([0, r.randint(0, 1600)]), cook=r.randint(0, 199))
            p["burnmax"] = r.choice([0, 200, 1600]) if p["burn"] <= 200 else 1600
        if screen in ("inventory", "workbench", "chest", "furnace", "dispenser") and r.random() < .4:
            p["cursor"] = self.stack()
        if screen == "error":
            p.update(l1=text(1, 6), l2=text(1, 6))
        ev = None
        if screen == "hud":
            coord = lambda: r.choice([0, 0.5, -1e-05, 1.25e8, r.uniform(-1000, 1000), r.randint(-50, 50)])
            p.update(f3=r.randint(0, 1), third=int(r.random() < .3), creative=int(r.random() < .15), sleep=r.choice([0, 0, r.randint(1, 110)]), bright=round(r.random(), 3),
                     portal=r.choice([0, 1, round(r.random(), 3)]), pportal=r.choice([0, round(r.random(), 3)]), x=repr(coord()), y=repr(coord()), z=repr(coord()), yaw=round(r.uniform(-400, 400), 2),
                     fps_text=esc("%d fps, %d chunk updates" % (r.randint(1, 999), r.randint(0, 99))), dbg1=text(1, 5), dbg2=text(1, 5), dbg3=text(1, 5), dbg4=text(1, 5),
                     chatopen=int(r.random() < .3), demo=int(r.random() < .1), mmax=r.randint(2**28, 2**32))
            p["mtotal"] = r.randint(2**27, p["mmax"])
            p["mfree"] = r.randint(0, p["mtotal"])
            if r.random() < .2:
                p["worn"] = "3_%d_1_0" % r.choice([86, 298])
            ev = []
            for _ in range(r.randint(1, 5)):
                ev += r.choice([["C:" + text(1, 5)], ["C:" + text(12, 40)], ["J:" + text(1, 3)], ["T:%d" % r.choice([1, 5, 40, 170])], []])
                ev.append("D:0:0:%.3f" % r.random())
        if screen == "toast":
            p["demo"] = int(r.random() < .2)
            ev = []
            for _ in range(r.randint(1, 3)):
                k = r.random() < .3
                ev.append("%s:%d:%d" % ("N" if k else "A", r.randrange(16), p["t"]))
                ev += ["D:0:0:0.5:%d" % (p["t"] + r.choice([0, 1, 100, 300, 375, 1500, 2700, 2999, 3000, 3001, 9000])) for _ in range(3)]
        if screen == "loading":
            ev = ["L:%s:%s:%d" % (text(1, 4), text(1, 4), r.choice([-1, 0, 100, r.randint(0, 100)])) for _ in range(2)]
        ev = ev or self.events(screen, p)
        return "%s|%s|%s" % (screen, ",".join("%s=%s" % kv for kv in p.items()), ";".join(ev))

SCREENS = ("title worlds create rename confirm multiplayer connecting downloading disconnected options video controls packs pause chat sleep death sign "
           "achievements stats inventory workbench chest furnace dispenser conflict memory error hud toast loading").split()

def tables():
    path = os.path.join(lib.LOCAL, "tables.txt")
    if not os.path.exists(path):
        lib.run("tables", path)
    out = {"items": [], "stats": [], "keys": []}
    for line in open(path, encoding="utf-8"):
        f = line.split()
        if f[0] == "item":
            out["items"].append((int(f[1]), int(dict(x.split("=", 1) for x in f[2:] if "=" in x)["max"])))
        elif f[0] in ("general", "ach"):
            out["stats"].append(int(f[1]))
        elif f[0] == "map":
            out["stats"].append(int(f[3]))
        elif f[0] == "key" and f[2] != "null":
            out["keys"].append(int(f[1]))
    out["stats"] = sorted(set(out["stats"]))
    return out

def main():
    a = argparse.ArgumentParser()
    a.add_argument("--cases", type=int, default=40)
    a.add_argument("--seed", type=int, default=1)
    a.add_argument("--only", default="")
    a.add_argument("--png", default="")
    a = a.parse_args()
    gen = Gen(a.seed, tables())
    only = a.only.split(",") if a.only else SCREENS
    lines = [gen.case(s) for _ in range(a.cases) for s in only]
    cases, result = os.path.join(lib.LOCAL, "cases.txt"), os.path.join(lib.LOCAL, "oracle.bin")
    with open(cases, "w", encoding="utf-8", newline="\n") as f:
        f.writelines("%d|%s\n" % (i, l) for i, l in enumerate(lines))
    build = subprocess.run(["cargo", "build", "-q", "--release", "-p", "melon-client", "--example", "gui_probe"], cwd=lib.ROOT, capture_output=True, text=True, timeout=1800)
    if build.returncode:
        sys.exit(build.stderr[-4000:])
    probe = os.path.join(lib.ROOT, "target", "release", "examples", "gui_probe.exe" if os.name == "nt" else "gui_probe")
    if a.png:
        os.makedirs(a.png, exist_ok=True)
        sys.exit(subprocess.run([probe, "png", cases, a.png], timeout=900).returncode)
    lib.run(cases, result)
    sys.exit(subprocess.run([probe, "check", cases, result], timeout=900).returncode)

if __name__ == "__main__":
    main()
