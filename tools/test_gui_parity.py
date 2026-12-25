"""GUI parity: runs the jar's own screen classes at fuzzed sizes, options, contents and input, then compares every quad,
texture coordinate, colour, string and resulting action with crates/client/src/gui. Exits nonzero on any mismatch.
Usage: python tools/test_gui_parity.py [--cases N per screen] [--seed S] [--only screen-or-sweep,...] [--sweeps] [--png DIR]"""
import argparse, itertools, os, random, struct, subprocess, sys
from urllib.parse import quote
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gui_oracle_lib as lib

CHARS = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 .,!?-_'()[]#$%&*+<>"
WORDS = ["the", "creeper", "a", "Notch", "diamonds", "in", "World", "at", "iiiii", "WWWWW", "stairs", "to", "&e", "100%"]
NOW = 1300000000000
CONTAINERS = ("inventory", "workbench", "chest", "furnace", "dispenser")

def esc(s):
    return quote(s, safe="")

class Gen:
    def __init__(self, seed, tables):
        self.r = random.Random(seed)
        self.items = tables["items"]
        self.stats = tables["stats"]
        self.keys = tables["keys"]
        self.recipes = tables["recipes"]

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

    def stack(self):
        r = self.r
        i, top = r.choice(self.items)
        damage = r.randint(0, top) if top else r.choice([0, 0, 0, 1, 2, 3, 7, 14, 15])
        if i == 44:
            damage &= 3  # Beta itself crashes on the name of any other slab.
        return "%d_%d_%d" % (i, r.choice([1, 1, 2, 9, 10, 63, 64, 127]), damage)

    def slots(self, n, density, pop=False):
        out = []
        for i in range(n):
            if self.r.random() < density:
                out.append("%d_%s%s" % (i, self.stack(), "_%d" % self.r.randint(0, 5) if pop and self.r.random() < .4 else ""))
        return "+".join(out)

    def grid(self, width):
        """A real recipe somewhere in the grid, sometimes with one cell wrong, or random items."""
        r = self.r
        if r.random() < .15:
            return self.slots(width * width, r.random())
        while True:
            w, parts = r.choice(self.recipes)
            h = -(-len(parts) // w) if w else 0
            if w <= width and h <= width and len(parts) <= width * width:
                break
        cells = [None] * (width * width)
        if w:
            x, y, flip = r.randint(0, width - w), r.randint(0, width - h), r.random() < .3
            for i, part in enumerate(parts):
                cells[(y + i // w) * width + x + (w - 1 - i % w if flip else i % w)] = part
        else:
            for at, part in zip(r.sample(range(width * width), len(parts)), parts):
                cells[at] = part
        if r.random() < .2:
            cells[r.randrange(len(cells))] = r.choice([None, (r.choice(self.items)[0], r.randint(0, 3))])
        any_damage = r.randint(0, 3)
        return "+".join("%d_%d_%d_%d" % (i, c[0], r.choice([1, 1, 5, 64]), any_damage if c[1] < 0 else c[1]) for i, c in enumerate(cells) if c)

    def base(self):
        r = self.r
        p = {"pw": r.choice([320, 427, 640, 854, 1280, 1920, r.randint(200, 2600)]), "ph": r.choice([240, 480, 720, 1080, r.randint(150, 1500)]),
             "gs": r.randint(0, 3), "t": NOW + r.randint(0, 40000000000), "ana": int(r.random() < .15), "fancy": r.randint(0, 1),
             "music": r.choice([0, 1, round(r.random(), 3)]), "sound": r.choice([0, 1, round(r.random(), 3)]), "sens": r.choice([0, 1, round(r.random(), 3)]),
             "invert": r.randint(0, 1), "dist": r.randint(0, 3), "bob": r.randint(0, 1), "agl": r.randint(0, 1), "fps": r.randint(0, 2), "ao": r.randint(0, 1),
             "diff": r.randint(0, 3), "nosession": int(r.random() < .2), "splash": esc(self.words(1, 6))}
        # Menus also run over a world: pause leads to the options.
        p["world"] = r.randint(0, 1)
        if r.random() < .7:
            p["clip"] = esc(r.choice([self.words(0, 6), self.words(5, 20), "example.org:25566", "-81234567", "two\nlines", "caf\u00e9 \u4e16", "\U0001f600" * r.randint(1, 20)]))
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
             "create": [(x, h // 4 + 115), (x, h // 4 + 140), (x, 70), (x, 125), (x, 125), (x, 125)], "rename": [(x, h // 4 + 115), (x, h // 4 + 140), (x, 70)],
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
            if screen == "sign" and r.random() < .3:
                # The server writes on it.
                ev += ["Q:" + ":".join(esc(r.choice(["", self.name(15)])) for _ in range(4)), self.draw(screen, w, h, now)]
            if lists and kind < .55 or kind < .3:
                x, y = r.choice(self.spots(screen, w, h))
                if lists and r.random() < .3:
                    x, y = r.choice([(w // 2 + 127, r.randint(30, max(31, h - 60))), (w // 2 - r.randint(-90, 90), r.randint(30, max(31, h - 60)))])
                button = 0 if r.random() < .85 else r.choice([1, 2])
                if r.random() < .3:
                    # As the window reports it: physical pixels through the event queue.
                    at = [(v * p[k] + p[k] // 2) // n for v, k, n in ((x, "pw", w), (y, "ph", h))]
                    ev += ["V:%d:%d:%d:1" % (*at, button), "D:%d:%d:0.5:%d" % (x, y, now), "V:%d:%d:%d:0" % (*at, button), "D:%d:%d:0.5:%d" % (x, y, now)]
                    continue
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
                if r.random() < .25:
                    ev += ["K:22:47"] * r.choice([1, 1, 2])
                if r.random() < .15:
                    # A held key.
                    ev += [r.choice(["K:8:14", "K:120:45", "K:0:208"])] * r.randint(5, 40)
                digits = screen == "create" and r.random() < .5
                for _ in range(r.randint(1, 12)):
                    c = r.choice("0123456789-" if digits else CHARS)
                    ev.append(r.choice(["K:%d:30" % ord(c)] * 9 + ["G:%d:30" % ord(c)] + ["K:8:14", "K:0:42", "K:9:15", "K:0:200", "K:0:208", "K:13:28", "K:13:28", "K:27:1", "K:%d:%d" % (ord("e"), 18)]))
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
            if r.random() < .1:
                # A world without a name of its own goes by its folder in the list.
                p["worlds"] = "home~home~5~6~0~"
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
            p["grid"] = self.grid(2 if screen == "inventory" else 3)
        if screen == "inventory":
            p["worn"] = "+".join("%d_%d_1_%d" % (i, k, r.randint(0, 40)) for i, k in ((0, 301), (1, 304), (2, 311), (3, r.choice([86, 298]))) if r.random() < .5)
        if screen in ("chest", "furnace", "dispenser"):
            rows = r.choice([3, 6])
            p.update(rows=rows, title=esc(r.choice(["Chest", "Large chest"])), box=self.slots({"chest": rows * 9, "furnace": 3, "dispenser": 9}[screen], r.random()))
        if screen == "furnace":
            p.update(burn=r.choice([0, r.randint(0, 1600)]), cook=r.randint(0, 199))
            p["burnmax"] = r.choice([0, 200, 1600]) if p["burn"] <= 200 else 1600
        if screen in ("inventory", "workbench", "chest", "furnace", "dispenser") and r.random() < .4:
            p["cursor"] = self.stack()
        if screen == "join":
            return self.join(p)
        if screen == "error":
            p.update(l1=text(1, 6), l2=text(1, 6))
        ev = None
        if screen == "create" and r.random() < .1:
            # Java reads the digits of every script. They can only be pasted, because the font has none of them.
            zero = r.choice([0x660, 0x966, 0xe50, 0xff10])
            p["clip"] = esc("".join(chr(zero + int(c)) for c in str(r.choice([0, 7, r.getrandbits(40), r.getrandbits(66)]))))
            ev = ["K:9:15", "K:22:47", "D:0:0:1", "K:13:28", "D:0:0:1"]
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
        return self.line(screen, p, ev or self.events(screen, p))

    def join(self, p):
        """Joining a server: every state and every message, sent by a scripted server."""
        r = self.r
        w, h = self.size(p)
        p.update(world=0, nosession=0, net=r.choice(["ok"] * 6 + ["refused", "unknown", "timeout"]), host=esc(r.choice(["no such host", "bad host name", "a b"])))
        draw = lambda: self.draw("join", w, h)
        cancel = ["M:%d:%d:0" % (w // 2, h // 4 + 140), draw()]
        ev = [draw(), "T:%d" % r.randint(1, 5), draw()]
        if r.random() < .1:
            return self.line("join", p, ev + cancel + ["W", draw()])
        ev += ["K:27:1", "W", draw()]
        text = lambda s: struct.pack(">h", len(s.encode("utf-16-be")) // 2) + s.encode("utf-16-be")
        send = lambda b: ["P:" + b.hex()]
        message = r.choice([self.words(1, 6), "disconnect.timeout", "Outdated client!", "Took too long to log in", "100% %s \u00a7cred", "The server is full!", ""])[:100]
        kick = send(b"\xff" + text(message))
        endings = [kick, kick, ["E"], send(bytes([r.choice([2 ** 7 + 25, 254, 40 + 5, 26])])), send(b"\xff" + text("x" * r.randint(101, 300))), send(b"\xff\xff\xff"), send(b"\x03" + text("y" * 120)), send(b"\xff\x00") + ["E"], kick + ["E"]]
        stages = [send(b"\x02" + text("-")), send(b"\x01" + struct.pack(">i", 77) + text("") + struct.pack(">qb", r.getrandbits(62), 0)),
                  send(b"\x0d" + struct.pack(">ddddff?", 8.5, 65.62, 64, 8.5, 0, 0, False))]
        if p["net"] == "ok":
            for stage in stages[:r.randint(0, 3)]:
                ev += stage + ["T:%d" % r.randint(1, 3), draw()]
            if "P:0d" not in " ".join(ev):
                if r.random() < .15:
                    ev += cancel
                else:
                    ev += r.choice(endings) + ["T:2", draw()]
        if r.random() < .3:
            ev += cancel
        return self.line("join", p, ev)

    @staticmethod
    def line(screen, p, ev):
        return "%s|%s|%s" % (screen, ",".join("%s=%s" % kv for kv in p.items()), ";".join(ev))

    # Sweeps: small ranges covered completely instead of by chance.

    def sweep_names(self):
        """Icon, durability bar and tooltip of every item with every damage value (0..15 where damage is not wear)."""
        stacks = [(i, d) for i, top in self.items for d in range(top + 1 if top else 4 if i == 44 else 16)]
        # Damage beyond the usual range, which commands and old worlds can produce. Slabs and dye crash Beta there.
        stacks += [(i, d) for i, top in self.items if not top and i not in (44, 351) for d in (16, 17, 31, 255, 1000)]
        for k in range(0, len(stacks), 54):
            part = stacks[k:k + 54]
            p = {"pw": 640, "ph": 480, "rows": 6, "box": "+".join("%d_%d_%d_%d" % (n, i, 1 + n % 2, d) for n, (i, d) in enumerate(part))}
            ev = ["D:%d:%d:1" % (160 - 88 + 8 + n % 9 * 18 + 5, 120 - 111 + 18 + n // 9 * 18 + 5) for n in range(len(part))]
            yield self.line("chest", p, ev)

    def sweep_recipes(self):
        """Every recipe in the workbench, and in the inventory where it fits."""
        for w, parts in self.recipes:
            for screen, width in (("workbench", 3), ("inventory", 2)):
                rows = -(-len(parts) // w) if w else 0
                if w > width or rows > width or len(parts) > width * width:
                    continue
                at = lambda i: i // w * width + i % w if w else i
                p = {"pw": 640, "ph": 480, "grid": "+".join("%d_%d_1_%d" % (at(i), c[0], max(c[1], 0)) for i, c in enumerate(parts) if c)}
                x, y = (124, 35) if width == 3 else (144, 36)
                yield self.line(screen, p, ["D:%d:%d:1" % (72 + x + 8, 37 + y + 8)])

    def sweep_settings(self):
        """Every combination of the video options, of the two switches in the options, and every slider position."""
        for dist, fancy, ao, fps, bob, agl, ana, gs in itertools.product(range(4), range(2), range(2), range(3), range(2), range(2), range(2), range(4)):
            p = {"pw": 1280, "ph": 960, "dist": dist, "fancy": fancy, "ao": ao, "fps": fps, "bob": bob, "agl": agl, "ana": ana, "gs": gs, "splash": "x"}
            w, h = self.size(p)
            spots = [(w // 2 + (-100 if i % 2 == 0 else 60), h // 6 + 24 * (i // 2) + 8) for i in range(8)]
            x, y = spots[(dist + fancy * 3 + fps * 5 + bob + ana * 2 + gs) % 8]
            yield self.line("video", p, ["D:0:0:1", "M:%d:%d:0" % (x, y), "D:%d:%d:1" % (x, y)])
        for diff, invert in itertools.product(range(4), range(2)):
            yield self.line("options", {"pw": 640, "ph": 480, "diff": diff, "invert": invert}, ["D:0:0:1", "M:80:90:0", "D:80:90:1", "M:80:114:0", "D:80:114:1"])
        for x0, y in ((5, 48), (165, 48), (165, 72)):
            for start in range(0, 156, 26):
                ev = ["B:1", "M:%d:%d:0" % (x0 + max(start, 1), y)] + ["D:%d:%d:1" % (x0 + dx, y) for dx in range(start, start + 26)] + ["B:0", "R:0:0:0", "D:0:0:1"]
                yield self.line("options", {"pw": 640, "ph": 480}, ev)
        for a, b in itertools.product(range(10), (1, 2, 14, 28, 42, 57, 87, 199, 211)):
            x, y = (30 if a % 2 == 0 else 190), 40 + 24 * (a // 2) + 8
            yield self.line("controls", {"pw": 640, "ph": 480}, ["M:%d:%d:0" % (x, y), "D:0:0:1", "K:0:%d" % b, "D:0:0:1"])

    def sweep_progress(self):
        """Every statistic with values around each unit change, and every achievement with its neighbours done or not."""
        r = self.r
        for value in (0, 1, 9, 10, 49, 50, 51, 99, 100, 999, 1000, 1199, 1200, 1201, 49999, 50000, 50001, 71999, 72000, 72001, 99999, 100000, 1727999, 1728000, 1728001, 630719999, 630720000, 2 ** 31 - 1, -1, -100000):
            p = {"pw": 640, "ph": 2000, "gs": 1, "world": 1, "stats": "+".join("%d_%d" % (s, value) for s in self.stats)}
            tabs = [(320 - 110, 2000 - 45), (320, 2000 - 45), (320 + 100, 2000 - 45)]
            yield self.line("stats", p, [e for x, y in tabs for e in ("M:%d:%d:0" % (x, y), "D:%d:200:1" % (320 - 100))])
        for _ in range(60):
            done = [a for a in range(16) if r.random() < r.choice([.2, .5, .8])]
            p = {"pw": 640, "ph": 480, "t": NOW + r.randrange(2000), "world": 1, "stats": "+".join("%d_1" % (5242880 + a) for a in done)}
            ev = ["D:0:0:1"]
            for _ in range(4):
                x, y = r.randint(90, 230), r.randint(50, 180)
                ev += ["B:1", "D:%d:%d:1" % (x, y), "D:%d:%d:1" % (r.randint(60, 260), r.randint(30, 200)), "T:9", "D:%d:%d:1" % (x, y), "B:0"]
                ev += ["D:%d:%d:1" % (x, y) for x in range(52, 270, 22) for y in range(40, 200, 22)]
            yield self.line("achievements", p, ev)

    def sweep_figure(self):
        """The player in the inventory for mouse positions all over the window."""
        for pw, ph, gs in ((640, 480, 0), (427, 240, 0), (1280, 721, 1), (1921, 1081, 0)):
            p = {"pw": pw, "ph": ph, "gs": gs}
            w, h = self.size(p)
            spots = [(x, y) for y in range(-3, h + 4, max(1, h // 23)) for x in range(-3, w + 4, max(1, w // 31))]
            for k in range(0, len(spots), 100):
                yield self.line("inventory", p, ["D:%d:%d:1" % s for s in spots[k:k + 100]])

    def sweep_timeout(self):
        """A server that never says a word is left after 30 seconds, and any byte starts them again.
        Takes more than a minute, because the client counts real time, with 0.2 seconds more for each event."""
        p = {"pw": 640, "ph": 480, "world": 0, "net": "ok", "splash": "x"}
        for wait in (["T:580", "D:0:0:1", "T:30"], ["T:380", "P:00", "T:380"]):
            yield self.line("join", p, ["D:0:0:1", "W", "D:0:0:1", *wait, "D:0:0:1", "T:20", "D:0:0:1"])

SWEEPS = "names recipes settings progress figure timeout".split()
SCREENS = ("title worlds create rename confirm multiplayer connecting downloading disconnected options video controls packs pause chat sleep death sign "
           "achievements stats inventory workbench chest furnace dispenser conflict memory error hud toast loading join").split()

def tables():
    path = os.path.join(lib.LOCAL, "tables.txt")
    source = os.path.join(lib.SRC, "GuiTables.java")
    if not os.path.exists(path) or os.path.getmtime(path) < os.path.getmtime(source):
        lib.run("tables", path)
    out = {"items": [], "stats": [], "keys": [], "recipes": []}
    for line in open(path, encoding="utf-8"):
        f = line.split()
        if f[0] == "item":
            out["items"].append((int(f[1]), int(dict(x.split("=", 1) for x in f[2:] if "=" in x)["max"])))
        elif f[0] in ("general", "ach"):
            out["stats"].append(int(f[1]))
        elif f[0] == "map":
            out["stats"].append(int(f[3]))
        elif f[0] == "recipe":
            out["recipes"].append((int(f[1]), [None if c == "-" else tuple(map(int, c.split("_"))) for c in f[2:]]))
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
    a.add_argument("--sweeps", action="store_true", help="also cover the small ranges completely: " + ", ".join(SWEEPS))
    a = a.parse_args()
    gen = Gen(a.seed, tables())
    only = a.only.split(",") if a.only else SCREENS + (SWEEPS if a.sweeps else [])
    lines = [gen.case(s) for i in range(a.cases) for s in only if s in SCREENS and (s != "join" or i % 4 == 0)]
    lines += [line for s in only if s in SWEEPS for line in getattr(gen, "sweep_" + s)()]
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
    wrong = subprocess.run([probe, "check", cases, result], timeout=1800).returncode
    # The numbers the screens draw with are generated, so a full run also looks for edits by hand.
    stale = not a.only and subprocess.run([sys.executable, os.path.join(lib.ROOT, "tools", "gen_gui_tables.py"), "--check"], timeout=300).returncode
    sys.exit(wrong or stale)

if __name__ == "__main__":
    main()
