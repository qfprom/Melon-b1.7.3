"""Harness: everything entity_render draws, against Beta's own renderers.

The oracle (tools/oracle/models/EntityModelOracle.java) runs the real renderer classes on a recording GL11 and
returns every vertex: position after all transforms, texture coordinate, lit colour, and the draw state (texture,
blending, depth, alpha test, culling). The probe draws the same case with our code. Layers are compared in order,
vertex by vertex. Exit 0 only when every case matches.

Two things are compared less strictly, on purpose:
- Shadow quads: only alpha counts, because the shadow texture is black.
- The TNT flash blends with SRC_ALPHA, DST_ALPHA in Beta. The frame buffer has no alpha channel, so that is the
  same as additive blending, which is what we emit.

Usage: python tools/test_entity_models_parity.py [--rounds N] [--seed N] [--only GROUP] [--verbose]
"""
import argparse, collections, json, os, random, re, subprocess, sys
from urllib.parse import quote

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import entity_oracle
from oracle_lib import ROOT

TABLES = os.path.join(ROOT, "crates", "client", "src", "entity_render", "tables.rs")
POS_TOL, UV_TOL = 3e-4, 1e-5
COLOR_TOL = 1e-3  # Well below a step of 1/255: the tessellator keeps bytes, and so do we.


def looks(name):
    """(id, damage) pairs from the generated tables."""
    text = open(TABLES, encoding="utf-8").read()
    table = text[text.index(f"pub const {name}:"):]
    table = table[:table.index("];")]
    pairs = []
    for i, mask in re.findall(r"id: (\d+), (?:metas|damages): (\w+)", table):
        # Two damage values stand for all sixteen where damage changes nothing.
        pairs += [(int(i), d) for d in ((0, 7) if mask == "0xffff" else range(16)) if int(mask, 0) >> d & 1]
    return pairs


BLOCKS, ITEMS = looks("BLOCKS"), looks("ITEMS")
SOLID = set(BLOCKS)
# Damage that no block has by itself, but a stack from an edited save can.
PAST = [(i, d) for i in sorted({i for i, _ in BLOCKS + ITEMS if i < 256}) for d in (16, 17, 32, 1000)]
STACKS = BLOCKS + [p for p in ITEMS if p not in SOLID]


class Case:
    """One thing to draw. `java` and `rust` hold the same state in each side's own terms."""

    def __init__(self, group, java_kind, rust_kind):
        self.group, self.java_kind, self.rust_kind = group, java_kind, rust_kind
        self.java, self.rust = {}, {}

    def both(self, **kv):
        self.java.update(kv)
        self.rust.update(kv)

    def span(self, name, prev_field, field, prev, cur):
        self.java[f"set.{prev_field}"], self.java[f"set.{field}"] = prev, cur
        self.rust[name] = f"{prev},{cur}"

    @staticmethod
    def line(kind, args):
        return " ".join([kind] + [f"{k}={v}" for k, v in args.items() if v is not None])


class Gen:
    def __init__(self, seed):
        self.r = random.Random(seed)

    def f(self, lo, hi):
        return round(self.r.uniform(lo, hi), 4)

    def chance(self, p):
        return self.r.random() < p

    def near(self, center, d):
        return [round(c + self.r.uniform(-d, d), 4) for c in center]

    def frame(self, c, still=False, spread=6):
        """View and position shared by all entities."""
        cam = self.near([0, 70, 0], 200) if not still else [0, 70, 0]
        pos = self.near(cam, spread)
        prev = self.near(pos, 0.3)
        c.both(pt=1 if still else self.f(0, 1), vyaw=self.f(-200, 200), vpitch=self.f(-90, 90), cam=",".join(map(str, cam)),
               viewer=",".join(map(str, cam)), shadows=int(self.chance(0.7)), pos=",".join(map(str, prev + pos)))
        return pos

    def stack(self, pool=STACKS):
        return "%d:%d" % self.r.choice(pool)

    # Mobs and players.

    def living(self, mob, cls, still=False):
        c = Case(mob, "entity", "living")
        c.java["class"], c.rust["mob"] = cls, mob
        r, f, chance = self.r, self.f, self.chance
        self.frame(c, still)
        yaw = f(-180, 180)
        c.span("body", "I", "H", yaw, round(yaw + f(-30, 30), 4))
        c.span("head", "aU", "aS", round(yaw + f(-60, 60), 4), round(yaw + f(-60, 60), 4))
        c.span("pitch", "aV", "aT", f(-90, 90), f(-90, 90))
        if still:
            return c
        c.span("speed", "ak", "al", f(0, 1.4), f(0, 1.4))
        c.span("swing", "W", "X", *(r.choice([(0, 0), (f(0, 0.8), f(0, 1)), (0.8333, 0)])))
        for name, field, value in [("limb", "am", f(0, 200)), ("age", "bt", r.randrange(5000)),
                                   ("hurt", "aa", r.choice([0, 0, 5])), ("death", "ad", r.choice([0, 0, 0, r.randint(1, 20)]))]:
            c.java[f"set.{field}"] = c.rust[name] = value
        if chance(0.15):
            c.java["set.bv"], c.rust["burning"] = 100, 1
        return c

    def flags(self, c, riding=False, sneaking=False):
        c.java["w.0"] = "b%d" % (riding * 4 + sneaking * 2)
        c.rust["riding"], c.rust["sneaking"] = int(riding), int(sneaking)

    def mob(self, mob, still=False):
        r, f, chance = self.r, self.f, self.chance
        cls = dict(generic="generic", pig="wh", sheep="dl", cow="bx", wolf="gi", chicken="ww", creeper="gb", skeleton="fr", zombie="uz",
                   pigzombie="ya", giant="nt", spider="cn", slime="uw", ghast="bp", squid="xt")[mob]
        c = self.living(mob, cls, still)
        if mob in ("generic", "zombie", "skeleton", "pigzombie") and chance(0.3):
            self.flags(c, riding=True)
        if mob == "pig":
            c.rust["saddled"] = int(chance(0.5))
            c.java["w.16"] = "b%d" % c.rust["saddled"]
        elif mob == "sheep":
            c.rust["wool"], c.rust["sheared"] = r.randrange(16), int(chance(0.2))
            c.java["w.16"] = "b%d" % (c.rust["wool"] + 16 * c.rust["sheared"])
        elif mob == "wolf":
            s, a, t = (int(chance(0.4)) for _ in range(3))
            c.rust.update(sitting=s, angry=a, tame=t, health=r.randint(1, 20), wet=int(chance(0.4)))
            c.java["w.16"], c.java["w.18"], c.java["set.f"] = "b%d" % (s + 2 * a + 4 * t), "i%d" % c.rust["health"], c.rust["wet"]
            c.span("tilt", "c", "b", f(0, 1), f(0, 1))
            c.span("shake", "i", "h", *(r.choice([(0, 0), (f(0, 2), f(0, 2))])))
        elif mob == "chicken":
            c.span("flap", "g", "b", f(0, 20), f(0, 20))
            c.span("spread", "f", "c", f(0, 1), f(0, 1))
        elif mob == "creeper":
            c.rust["charged"] = int(chance(0.4))
            c.java["w.17"] = "b%d" % c.rust["charged"]
            fuse = r.choice([0, 0, r.randint(1, 29)])
            c.span("fuse", "b", "a", fuse, min(fuse + (fuse > 0), 30))
        elif mob == "slime":
            c.java["size"] = c.rust["size"] = r.choice([1, 2, 4])
            c.span("squish", "b", "a", f(-0.5, 0.6), f(-0.5, 0.6))
        elif mob == "ghast":
            c.rust["firing"] = int(chance(0.5))
            c.java["set.O"] = "/mob/ghast_fire.png" if c.rust["firing"] else "/mob/ghast.png"
            charge = r.randint(-40, 19)
            c.span("charge", "e", "f", charge, charge + 1)
        elif mob == "squid":
            c.span("tilt", "b", "a", f(-90, 90), f(-90, 90))
            c.span("spin", "f", "c", f(0, 360), f(0, 360))
            c.span("tentacles", "j", "i", f(0, 1), f(0, 1))
        elif mob in ("skeleton", "pigzombie"):
            c.rust["held"] = {"skeleton": "261:0", "pigzombie": "283:0"}[mob]
        return c

    def creature(self, mob):
        """The same mob, but our side starts from a real one of the core: `figures::creature` has to find its state."""
        c = self.mob(mob if mob != "monster" else "generic")
        c.group, c.rust_kind = "creature", "creature"
        c.rust["name"] = dict(pigzombie="PigZombie").get(mob, mob.capitalize())
        if mob == "monster":
            c.java["class"] = "gz"
        c.rust.pop("held", None)
        return c

    def player(self, still=False):
        r, f, chance = self.r, self.f, self.chance
        local = chance(0.3)
        c = self.living("player", "dc" if local else "xz", still)
        c.rust["local"] = int(local)
        riding, sneaking, asleep = chance(0.2), chance(0.3), chance(0.12)
        if local:
            c.java["sneak"], sneaking = int(sneaking), sneaking and not asleep
            self.flags(c, riding, False)
            c.rust["sneaking"] = int(sneaking)
        else:
            self.flags(c, riding, sneaking)
            name = r.choice(["Notch", "deadmau5", "a_long_name_16ch", "x"])
            c.both(name=name)
            c.rust["label"] = name
            if chance(0.3):  # Farther away, around the range where tags disappear.
                p = [float(v) for v in c.rust["cam"].split(",")]
                p[r.randrange(3)] += f(20, 80)
                c.both(viewer=",".join(map(str, p)))
        if chance(0.6):
            c.both(held=self.stack())
            if chance(0.3):
                c.both(held="346:0", fishing=int(chance(0.7)))
        for slot in range(4):
            if chance(0.5):
                c.both(**{f"armor{slot}": "%d:0" % (298 + r.randrange(5) * 4 + 3 - slot)})
        if chance(0.2):
            c.both(armor3=r.choice(["86:0", self.stack([p for p in STACKS if p[0] < 256])]))
        if chance(0.4):
            c.java["set.bA"] = c.rust["skin"] = "skin/me"
        if asleep:
            bed = r.randrange(4)
            c.java.update({"set.u": 1, "bed": bed, "yoff": 0.2 if local else 0})
            c.rust["bedyaw"] = [90, 0, 270, 180][bed]
            lying = [f(-1.8, 1.8), f(0, 0.3), f(-1.8, 1.8)]
            c.java.update(zip(["set.w", "set.x", "set.y"], lying))
            c.rust["lying"] = ",".join(map(str, lying))
        if chance(0.4) and not still:
            c.java["set.n"] = c.rust["cape"] = "skin/cape"
            at = [float(v) for v in c.rust["pos"].split(",")][3:]
            prev, cur = self.near(at, 1), self.near(at, 1)
            c.java.update(zip(["set.o", "set.p", "set.q", "set.r", "set.s", "set.t"], prev + cur))
            c.rust["capepos"] = ",".join(map(str, prev + cur))
            c.span("bob", "h", "i", f(0, 0.1), f(0, 0.1))
            c.span("walked", "bi", "bj", f(0, 50), f(0, 50))
        if chance(0.3):  # Another player is drawn first.
            c.both(other=1, otherswing=f"{f(0, 0.8)},{f(0, 1)}", otherriding=int(chance(0.5)))
            for slot in range(4):
                if chance(0.5):
                    c.both(**{f"other{slot}": "%d:0" % (298 + r.randrange(5) * 4 + 3 - slot)})
        return c

    # Objects.

    def body(self, group, cls):
        c = Case(group, "entity", group)
        c.java["class"] = cls
        self.frame(c)
        c.span("yaw", "aU", "aS", self.f(-180, 180), self.f(-180, 180))
        c.span("pitch", "aV", "aT", self.f(-90, 90), self.f(-90, 90))
        if self.chance(0.1):
            c.java["set.bv"], c.rust["burning"] = 100, 1
        return c

    def item(self, stack=None):
        c = self.body("item", "hl")
        c.both(stack=(stack or self.stack()) + ":%d" % self.r.choice([1, 2, 5, 6, 20, 21, 64]))
        c.java["set.b"] = c.rust["age"] = self.r.randrange(6000)
        c.java["set.d"] = c.rust["phase"] = self.f(0, 6.28)
        return c

    def thrown(self):
        item, cls = self.r.choice([(332, "by"), (344, "vv")])
        c = self.body("thrown", cls)
        c.rust["item"] = item
        return c

    def fireball(self):
        return self.body("fireball", "cf")

    def arrow(self):
        c = self.body("arrow", "sl")
        c.java["set.b"] = c.rust["shake"] = self.r.choice([0, 0, self.r.randint(1, 7)])
        if self.chance(0.1):
            c.span("yaw", "aU", "aS", 0, 5)
            c.span("pitch", "aV", "aT", 0, 5)
        return c

    def hook(self):
        f = self.f
        c = self.body("hook", "lx")
        at = [float(v) for v in c.rust["cam"].split(",")]
        c.both(angler=int(self.chance(0.9)), third=int(self.chance(0.4)), apos=",".join(map(str, self.near(at, 1) + self.near(at, 1))),
               ayaw=f"{f(-180, 180)},{f(-180, 180)}", apitch=f"{f(-90, 90)},{f(-90, 90)}", abody=f"{f(-180, 180)},{f(-180, 180)}",
               aswing=self.r.choice(["0,0", f"{f(0, 1)},{f(0, 1)}"]))
        return c

    def tnt(self):
        c = self.body("tnt", "qw")
        c.java["set.a"] = c.rust["fuse"] = self.r.randint(0, 80)
        return c

    def falling(self):
        c = self.body("falling", "ju")
        c.java["fallingBlock"] = c.rust["id"] = self.r.choice([12, 13, 12, 13, 1, 44, 81])
        return c

    def rocking(self, c):
        rock = [self.r.choice([0, self.r.randint(1, 10)]), self.r.randint(0, 40), self.r.choice([-1, 1])]
        c.rust.update(zip(["rock", "damage", "rockdir"], rock))
        c.java.update(zip(["set.b", "set.a", "set.c"], rock))
        return c

    def boat(self):
        return self.rocking(self.body("boat", "fz"))

    def cart(self):
        c = self.rocking(self.body("cart", "cart"))
        c.java["set.d"] = c.rust["kind"] = self.r.randrange(3)
        if self.chance(0.7):
            here = self.near([float(v) for v in c.rust["pos"].split(",")][3:], 0.3)
            step = self.r.choice([[0, 0, 0], [0.3, 0, 0], [0, 0, 0.3], [0, 0.3, 0.3], [-0.3, 0.3, 0], [0.2, 0, -0.2]])
            ends = [round(h + s, 4) for h, s in zip(here, step)] + [round(h - s, 4) for h, s in zip(here, step)]
            c.both(track=",".join(map(str, here + ends)), ahead=int(self.chance(0.85)), behind=int(self.chance(0.85)))
        return c

    def painting(self, art=None):
        c = self.body("painting", "qv")
        d = self.r.randrange(4)
        c.both(painting=self.r.randrange(25) if art is None else art, direction=d)
        c.span("yaw", "aU", "aS", d * 90, d * 90)
        return c

    def lightning(self):
        c = self.body("lightning", "c")
        c.java["set.a"] = c.rust["seed"] = self.r.getrandbits(64) - (1 << 63)
        return c

    # Tile entities.

    def tile(self, group):
        c = Case(group, group, group)
        self.frame(c)
        cam = [float(v) for v in c.rust["cam"].split(",")]
        c.both(tile=",".join(str(int(v)) for v in self.near(cam, 20)))
        return c

    def sign(self):
        c = self.tile("sign")
        post = self.chance(0.5)
        c.both(id=63 if post else 68, meta=self.r.randrange(16) if post else self.r.choice([2, 3, 4, 5]), editing=self.r.choice([-1, -1, 0, 1, 2, 3]))
        c.both(ana=1 if self.chance(0.3) else None)
        for i in range(4):
            c.both(**{f"line{i}": quote(self.r.choice(["", "Hello world", "a!b.c,d;e", "~[MMMMMMMMMMM]~", "\u00a7cred \u00a76gold", "\u00e9\u00fc\u00f1 \u00a7zodd"]))})
        return c

    def spawner(self):
        c = self.tile("spawner")
        mob, cls = self.r.choice([("pig", "Pig"), ("zombie", "Zombie"), ("skeleton", "Skeleton"), ("spider", "Spider")])
        c.java["mob"], c.rust["mob"] = cls, mob
        c.both(spin=f"{self.f(0, 360)},{self.f(0, 360)}", shadows=0)
        c.span("body", "I", "H", 0, 0)
        c.span("head", "aU", "aS", 0, 0)
        c.span("pitch", "aV", "aT", 0, 0)
        if mob == "skeleton":
            c.rust["held"] = "261:0"
        return c

    def piston(self):
        c = self.tile("piston")
        facing = self.r.randrange(6)
        kind = self.r.choice(["block", "head", "piston"])
        extending = self.chance(0.5)
        pid = self.r.choice([29, 33])
        block, meta = {"block": (self.r.choice([1, 4, 5, 35, 45]), 0), "head": (34, facing + 8 * (pid == 29)), "piston": (pid, facing)}[kind]
        c.both(id=block, meta=meta, facing=facing, extending=int(extending), isPiston=int(kind == "piston"))
        c.span("progress", "l", "k", *self.r.choice([(0, 0.5), (0.5, 1), (0, 0), (1, 1)]))
        return c

    # First person and screens.

    def hand(self, held):
        c = self.living("player", "dc")
        c.group = c.java_kind = c.rust_kind = "hand"
        for k in ("set.bv", "set.ad", "set.aa"):
            c.java.pop(k, None)
        c.rust.pop("burning", None)
        prev = self.r.choice([1, self.f(0, 1)])
        c.both(raised=f"{prev},{self.r.choice([1, self.f(0, 1)])}")
        c.both(held=held)
        if held == "346:0":
            c.both(fishing=int(self.chance(0.6)))
        if held == "358:0":
            r = self.r
            marks = ";".join(",".join(map(str, [r.randrange(4), r.randint(-128, 127), r.randint(-128, 127), r.randint(-8, 15)])) for _ in range(r.randrange(4)))
            c.both(mapSeed=r.randrange(1 << 30), mapName="map_7", markers=marks or None, ana=1 if r.random() < 0.4 else None)
        return c

    def figure(self):
        """The player in the inventory. Our side goes through its own inventory screen."""
        c = self.living("player", "dc")
        c.group, c.java_kind, c.rust_kind = "figure", "figure", "figure"
        w, h = self.r.randint(320, 640), self.r.randint(240, 400)
        c.both(w=w, h=h, mx=self.r.randrange(w), my=self.r.randrange(h))
        self.flags(c, riding=self.chance(0.2))
        c.java["sneak"] = c.rust["sneaking"] = int(self.chance(0.3))
        if self.chance(0.7):
            c.both(held=self.stack())
        for slot in range(4):
            if self.chance(0.5):
                c.both(**{f"armor{slot}": "%d:0" % (298 + self.r.randrange(5) * 4 + 3 - slot)})
        return c

    def overlay(self, which):
        c = self.living("player", "dc")
        c.group = c.java_kind = c.rust_kind = "overlay"
        c.both(which=which, id=self.r.choice([1, 2, 3, 12, 49, 45]))
        return c

    def gui(self, stack):
        c = Case("gui", "gui", "gui")
        c.both(stack=stack, x=self.r.randrange(200), y=self.r.randrange(200))
        return c


MOBS = "generic pig sheep cow wolf chicken creeper skeleton zombie pigzombie giant spider slime ghast squid".split()


def cases(seed, rounds):
    g = Gen(seed)
    out = []
    # The boxes themselves: a few plain poses. The rest of the rounds go to animation and layers.
    for mob in MOBS:
        out += [g.mob(mob, still=True) for _ in range(2)]
        out += [g.mob(mob) for _ in range(rounds)]
    out += [g.player(still=True) for _ in range(2)] + [g.player() for _ in range(rounds * 6)]
    for make in (g.item, g.thrown, g.fireball, g.arrow, g.hook, g.tnt, g.falling, g.boat, g.cart, g.lightning, g.sign, g.spawner, g.piston):
        out += [make() for _ in range(rounds)]
    out += [g.painting(art) for art in range(25)]
    for mob in MOBS[1:] + ["monster"]:
        out += [g.creature(mob) for _ in range(rounds // 4)]
    out += [g.figure() for _ in range(rounds * 2)]
    # Every block and item once in each item form.
    for i, d in STACKS + PAST:
        stack = f"{i}:{d}"
        out += [g.item(stack), g.gui(stack)]
        if i != 358:
            out.append(g.hand(stack))
    for held in [None, "346:0", "358:0"]:
        out += [g.hand(held) for _ in range(rounds)]
    for which in ("fire", "water", "block"):
        out += [g.overlay(which) for _ in range(5)]
    for c in out:
        if g.chance(0.3):  # Drawn after a slime.
            c.both(norm=1)
    return out


# Comparison.

def merge(draws):
    """Joins neighbouring draws with the same state. Returns ([(state, vertices)], [line strips])."""
    layers, lines = [], []
    for state, mode, flat in draws:
        verts = [flat[i:i + 9] for i in range(0, len(flat), 9)]
        if mode == 3:
            lines.append([v[:3] + v[5:] for v in verts])
            continue
        if mode == 5:
            # Strips are walked two vertices at a time; each step is one quad.
            a, b = verts[::2], verts[1::2]
            verts = [v for i in range(len(a) - 1) for v in (b[i], b[i + 1], a[i + 1], b[i], a[i + 1], a[i])]
        elif mode != 4:
            raise ValueError(f"draw mode {mode}")
        state = state.replace("|770,772|", "|770,1|")
        if layers and layers[-1][0] == state:
            layers[-1][1].extend(verts)
        else:
            layers.append((state, list(verts)))
    return layers, lines


def vertex_error(state, want, got):
    for k, name in enumerate("xyzuvrgba"):
        if name in "xyz":
            tol = POS_TOL + abs(want[k]) * 1e-5
        elif name in "uv":
            tol = UV_TOL
        else:
            tol = COLOR_TOL
        if "misc/shadow.png" in state and name in "rgb":
            continue
        if state.startswith("|") and name in "uv":
            continue  # Untextured.
        if not abs(want[k] - got[k]) <= tol:
            return f"{name}: beta {want[k]:.6g}, ours {got[k]:.6g}"
    return None


def compare(beta, ours):
    """First difference as text, or None."""
    (want, want_lines), (got, got_lines) = merge(beta["draws"]), merge(ours["draws"])
    ws, gs = [s for s, _ in want], [s for s, _ in got]
    if ws != gs:
        i = next((i for i, (a, b) in enumerate(zip(ws, gs)) if a != b), min(len(ws), len(gs)))
        return f"layers differ at {i}: beta {ws[i:i + 2]}, ours {gs[i:i + 2]} ({len(ws)} vs {len(gs)})"
    for i, ((state, a), (_, b)) in enumerate(zip(want, got)):
        if len(a) != len(b):
            return f"layer {i} {state}: beta {len(a)} vertices, ours {len(b)}"
        for n, (p, q) in enumerate(zip(a, b)):
            err = vertex_error(state, p, q)
            if err:
                return f"layer {i} {state} vertex {n}/{len(a)} {err}"
    if [len(l) for l in want_lines] != [len(l) for l in got_lines]:
        return f"lines: beta {len(want_lines)}, ours {len(got_lines)}"
    for a, b in zip(want_lines, got_lines):
        for n, (p, q) in enumerate(zip(a, b)):
            if any(abs(x - y) > POS_TOL * 2 for x, y in zip(p, q)):
                return f"line point {n}: beta {p}, ours {q}"
    if "mapOut" in beta:
        want_px = [c >> s & 255 for c in beta["mapOut"] for s in (16, 8, 0, 24)]
        if want_px != ours.get("mapOut"):
            return "map pixels differ"
    return None


def compare_piston(beta, ours, case):
    """Ours lists shapes and offsets; Beta's meshes at rest, moved there, must equal what Beta drew."""
    want, _ = merge(beta["draws"])
    marks, _ = merge(ours["draws"])
    if not want or not marks:
        return None if not want and not marks else f"beta drew {len(want)} layers, ours {len(marks)}"
    if [s for s, _ in want] != [s for s, _ in marks]:
        return f"state: beta {[s for s, _ in want]}, ours {[s for s, _ in marks]}"
    built = []
    for m in marks[0][1]:
        shape = ["block", "long", "short", "open"][int(m[3])]
        if shape in ("long", "short") and case.java["id"] in (29, 33, 34):
            sticky = case.java["id"] == 29 or (case.java["id"] == 34 and case.java["meta"] >= 8)
            if sticky != bool(m[4]):
                return f"sticky: beta {sticky}, ours {bool(m[4])}"
        for _, verts in merge(beta[shape])[0]:
            built += [[v[0] + m[0], v[1] + m[1], v[2] + m[2]] + v[3:] for v in verts]
    if len(built) != len(want[0][1]):
        return f"beta {len(want[0][1])} vertices, ours {len(built)}"
    for n, (p, q) in enumerate(zip(want[0][1], built)):
        err = vertex_error("", p, q)
        if err:
            return f"vertex {n} {err}"
    return None


def self_check(beta):
    """The comparison must notice a small change to any kind of value, or a green run means nothing."""
    base = {"draws": [d for d in beta["draws"] if d[1] == 4 and "shadow" not in d[0]]}
    for k, delta in ((0, 0.01), (3, 0.001), (5, 0.02)):
        bent = json.loads(json.dumps(base))
        bent["draws"][0][2][k] += delta
        if not compare(base, bent):
            raise SystemExit(f"self check failed: change to value {k} not noticed")
    if not compare(base, {"draws": base["draws"][:-1]}):
        raise SystemExit("self check failed: missing draw not noticed")


FROM_BETA = ["light", "width", "height", "yoff", "feet", "worldLight", "tileLight", "tex", "age"]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--rounds", type=int, default=60)
    ap.add_argument("--seed", type=int, default=173)
    ap.add_argument("--only")
    ap.add_argument("--verbose", action="store_true")
    opt = ap.parse_args()

    stale = subprocess.run([sys.executable, os.path.join(ROOT, "tools", "gen_entity_tables.py"), "--check"], timeout=300).returncode
    todo = [c for c in cases(opt.seed, opt.rounds) if opt.only in (None, c.group)]
    if not todo:
        raise SystemExit("no cases")
    lines, stderr = entity_oracle.run("EntityModelOracle", "\n".join(c.line(c.java_kind, c.java) for c in todo) + "\n", timeout=600)
    beta = [json.loads(l) for l in lines]
    if len(beta) != len(todo):
        raise SystemExit(f"oracle answered {len(beta)} of {len(todo)} cases\n{stderr[-2000:]}")
    if "Exception" in stderr:
        raise SystemExit("a Beta renderer threw:\n" + stderr[-3000:])
    for c, b in zip(todo, beta):
        # Sizes and brightness come from the entity itself.
        c.rust.update({k: b[k] for k in FROM_BETA if k in b})
        if "mapIn" in b:
            c.rust["mapIn"] = ",".join(map(str, b["mapIn"]))
    probe = subprocess.run(["cargo", "run", "-q", "-p", "melon-client", "--example", "entity_models_probe"], cwd=ROOT, capture_output=True,
                           input="\n".join(c.line(c.rust_kind, c.rust) for c in todo) + "\n", text=True, encoding="utf-8", timeout=900)
    if probe.returncode:
        raise SystemExit("probe failed:\n" + probe.stderr[-600:])
    ours = [json.loads(l) for l in probe.stdout.splitlines() if l.startswith("{")]
    if len(ours) != len(todo):
        raise SystemExit(f"probe answered {len(ours)} of {len(todo)} cases")
    if not opt.only:
        self_check(next(b for c, b in zip(todo, beta) if c.group == "cow"))

    total, failed, vertices = collections.Counter(), collections.defaultdict(list), 0
    for n, (c, b, o) in enumerate(zip(todo, beta, ours)):
        total[c.group] += 1
        vertices += sum(len(d[2]) // 9 for d in b["draws"])
        err = compare_piston(b, o, c) if c.group == "piston" else compare(b, o)
        if err:
            failed[c.group].append((n, err, c))
    for group in total:
        bad = failed[group]
        print(f"{'FAIL' if bad else 'ok  '} {group:10} {total[group] - len(bad)}/{total[group]}")
        for n, err, c in bad[:None if opt.verbose else 3]:
            print(f"       case {n}: {err}")
            if opt.verbose:
                print("         ", c.line(c.java_kind, c.java))
    bad = sum(map(len, failed.values()))
    print(f"entity models: {len(todo) - bad}/{len(todo)} cases match, {vertices} Beta vertices" + (", tables stale" if stale else ""))
    sys.exit(1 if bad or stale else 0)


if __name__ == "__main__":
    main()
