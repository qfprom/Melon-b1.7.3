"""World renderer parity: whole frames, vertex by vertex.

Runs Beta's own world renderer (sky, terrain, particles, water, breaking overlay, outline, weather, clouds, fog and
camera) on a recording OpenGL, plays the same script through our renderer, and compares every draw call: order, state,
fog, eye-space position, texture coordinates and colour. Also compares the clear colour, the projection, the hand's
matrix, sounds, and the animated and uploaded textures byte by byte. A quarter of the scenes use the 3D anaglyph
option, where a frame holds one pass per eye with its own colour channels. Hands, overlays and entities have their own harness.
"""
import argparse, collections, json, os, random, subprocess, sys
import numpy as np
import scene_oracle
from oracle_lib import ROOT

SCRATCH = os.path.join(ROOT, ".local", "scene")
# Eye-space positions come out of single precision matrices, so the allowance grows with distance.
# Colours are compared as the GPU receives them.
POSITION, TEXTURE, COLOR = 3e-5, 2e-6, 2e-6

NOTHING = np.zeros((0, 9), dtype="<f4")
# Script lines that get an answer.
ANSWERED = ("frame", "tick", "texture", "upload")
# Scenes per run, to bound memory.
BATCH = 60

NAMES = ["smoke", "largesmoke", "bubble", "note", "portal", "explode", "flame", "lava", "footstep", "splash", "reddust", "snowballpoof",
         "slime", "snowshovel", "heart"]


class Case:
    def __init__(self, name, seed):
        self.name, self.r, self.lines = name, random.Random(seed), []
        self.glasses = random.Random(seed + " glasses")

    def scene(self, **over):
        """A scene line. The viewer stands in the open unless told otherwise."""
        r = self.r
        bx, bz = r.choice([(0, 0), (0, 0), (-3, 5), (62, -65), (1000, -700)])
        x, z = bx * 16 + 8 + r.uniform(-7, 7), bz * 16 + 8 + r.uniform(-7, 7)
        y = over.pop("y", r.uniform(54, 60))
        step = [r.uniform(-.3, .3) for _ in range(3)]
        self.at = [x, y, z]
        self.v = {
            "seed": r.randrange(1 << 20), "chance": r.randrange(1 << 30), "bx": bx, "bz": bz, "dim": 0, "time": r.randrange(200000),
            "weather": "0,0,0,0", "flash": 0, "dim_sky": r.choice([0, 0, 0, 4, 11]), "climate": f"{r.uniform(0, .95):.4f},{r.uniform(0, .95):.4f},{r.uniform(-3, 3):.4f}",
            "ana": int(self.glasses.random() < .25), "distance": r.randrange(4), "fancy": r.randrange(2), "smooth": r.randrange(2), "bob": 0, "third": 0, "size": r.choice(["640,480", "854,480", "1920,1017"]),
            "pos": ",".join(repr(v) for v in [x - step[0], y - step[1], z - step[2], x, y, z]), "partial": round(r.random(), 3),
            "p.sn.aS": round(r.uniform(-400, 400), 3), "p.sn.aT": round(r.uniform(-90, 90), 3), "p.ls.Y": 20,
        }
        self.v["p.sn.aU"] = round(self.v["p.sn.aS"] + r.uniform(-9, 9), 3)
        self.v["p.sn.aV"] = round(self.v["p.sn.aT"] + r.uniform(-9, 9), 3)
        self.v.update(over)
        self.lines.append("scene " + " ".join(f"{k}={v}" for k, v in self.v.items()))
        return self

    def do(self, *words):
        self.lines.append(" ".join(map(str, words)))
        return self

    def frame(self):
        return self.do("frame")

    def spot(self, spread=4):
        return [repr(self.at[i] + self.r.uniform(-spread, spread)) for i in range(3)]

    def block(self, y=None):
        r = self.r
        return [int(self.at[0]) + r.randrange(-3, 4), y if y is not None else r.randrange(43, 53), int(self.at[2]) + r.randrange(-3, 4)]


def cases(seed, rounds):
    out = []

    def case(name, i):
        c = Case(name, f"{seed} {name} {i}")
        out.append(c)
        return c

    for i in range(rounds):
        c = case("sky", i)
        c.scene(time=[0, 5900, 11500, 12300, 13000, 13800, 18000, 22400, 23100, 23900][i % 10] + 24000 * c.r.randrange(9), distance=c.r.randrange(2), y=90).frame()
        c = case("dimension", i)
        c.scene(dim=[-1, 1][i % 2]).frame()
        c = case("weather", i)
        w = [round(c.r.random(), 3) for _ in range(4)]
        c.scene(weather=",".join(map(str, w)), flash=c.r.choice([0, 0, 1, 2])).do("tick").do("tick").frame()
        c = case("splash", i)
        c.scene(weather="1,1,0,0", fancy=c.r.choice([0, 1, 1]), climate=".8,.8,0")
        for _ in range(12):
            c.do("tick")
        c.frame()
        c = case("terrain", i)
        c.scene()
        for _ in range(3):
            c.do("set", *c.block(), *c.r.choice([(0, 0), (1, 0), (20, 0), (9, 0), (89, 0)]))
        c.do("tick").frame().do("set", *c.block(), 0, 0).frame()
        c = case("underwater", i)
        c.scene(y=c.r.uniform(45, 50))
        c.do("target", *c.block(), c.r.choice([0, .35])).do("tick").frame()
        c = case("target", i)
        c.scene(y=c.r.uniform(50, 54))
        c.do("target", *c.block(), c.r.choice([0, 0, .05, .3, .61, .99])).frame()
        c = case("camera", i)
        r = c.r
        c.scene(bob=1, third=r.choice([0, 0, 1]), **{"p.sn.bj": r.uniform(0, 90), "p.sn.bi": r.uniform(0, 90), "p.gs.i": r.uniform(0, .1), "p.gs.h": r.uniform(0, .1),
                "p.ls.ag": r.uniform(-9, 9), "p.ls.af": r.uniform(-9, 9), "p.ls.aa": r.choice([0, 3, 9]), "p.ls.ab": 10, "p.ls.ac": r.uniform(-180, 180)})
        c.do("tick").do("tick").frame()
        c = case("dizzy", i)
        c.scene(**{"p.gs.B": r.random(), "p.gs.C": r.random()}).do("tick").frame()
        c = case("dead", i)
        c.scene(**{"p.ls.Y": 0, "p.ls.ad": r.randrange(20)}).frame()
        c = case("asleep", i)
        c.scene(**{"p.gs.u": 1}).do("set", *[int(np.floor(v)) for v in c.at], 26, c.r.randrange(4) | 8).frame()
        c = case("third", i)
        c.scene(third=1, y=c.r.uniform(50.5, 53)).frame()
        for name in NAMES:
            c = case("particle " + name, i)
            c.scene(weather=c.r.choice(["0,0,0,0", "1,1,0,0"]), climate=".8,.8,0", y=c.r.uniform(50, 54))
            for _ in range(6):
                speed = [repr(round(c.r.uniform(-.4, .4), 4)) for _ in range(3)]
                if name == "note":
                    speed[0] = c.r.randrange(25) / 24
                if name == "splash" and c.r.random() < .5:
                    speed[1] = 0
                c.do("spawn", name, *c.spot(), *speed)
            c.frame()
            for ticks in (1, 3, 7, 30):
                for _ in range(ticks):
                    c.do("tick")
                c.frame()
        c = case("crumbs", i)
        c.scene(y=c.r.uniform(50, 54))
        for _ in range(3):
            c.do("break", *c.block(), *c.r.choice([(2, 0), (18, 0), (18, 1), (18, 2), (31, 1), (1, 0), (55, 0), (35, 14), (44, 2), (17, 2), (20, 0)]))
            c.do("hit", *c.block(), c.r.randrange(6))
            c.do("tick")
        c.frame()
        for _ in range(8):
            c.do("tick")
        c.frame()
        c = case("glasses", i)
        c.scene(ana=i % 2, bob=1, y=c.r.uniform(48, 56), weather=c.r.choice(["0,0,0,0", "1,1,0,0"]), **{"p.ls.aa": c.r.choice([0, 5]), "p.ls.ab": 10})
        c.do("target", *c.block(), c.r.choice([0, .4])).do("spawn", "footstep", *c.spot(), 0, 0, 0).do("tick").frame()
        # finished terrain keeps its tints when the option changes; only what is built anew follows it
        for on in (1 - i % 2, i % 2):
            c.do("anaglyph", on).do("set", *c.block(), *c.r.choice([(2, 0), (18, 0), (31, 1)])).do("tick").frame()
        c = case("uploads", i)
        c.scene(ana=1 - i % 2)
        for name in ("terrain.png", "gui/items.png", "font/default.png", "misc/water.png", "environment/clouds.png"):
            c.do("upload", name)
        c = case("textures", i)
        c.scene(dim=c.r.choice([0, 0, -1])).do("textures")
        for _ in range(40):
            c.do("texture")
    return out


def split_state(state):
    """State text without fog, and the fog as (kind, numbers)."""
    head, _, fog = state.partition(" fog=")
    kind, *values = fog.split(" ")  # empty for a clear
    return head, kind, [float(v) for v in values if v != "flat"] + ([-1.0] if "flat" in values else [])


def off_screen(v, projection):
    """Which triangles lie wholly behind one side of the view and so cannot touch a pixel."""
    p = np.array(projection, dtype=np.float64).reshape(4, 4)
    x, y, _, w = (np.c_[v[:, :3], np.ones(len(v))] @ p).T
    out = np.zeros(len(v) // 3, dtype=bool)
    for side in (x + w, w - x, y + w, w - y):
        out |= (side.reshape(-1, 3) < 0).all(axis=1)
    return out


def errors(beta, ours):
    """How far each vertex is off, 1 being the most allowed."""
    far = POSITION * (1 + np.abs(beta[:, :3]).max(axis=1, keepdims=True))
    off = np.abs(beta - ours) / np.concatenate([np.repeat(far, 3, 1), np.full((len(beta), 2), TEXTURE), np.full((len(beta), 4), COLOR)], axis=1)
    return np.nan_to_num(off.max(axis=1), nan=np.inf)


def drop_hidden(beta, ours, projection):
    """Beta's terrain without the sections that ours leaves out, as long as they cannot be seen.

    Beta looks at whether a visible section left the view only every 16th frame and until then keeps submitting it.
    Ours has to be the same list in the same order; every triangle it lacks must be off screen.
    """
    beta, ours = beta.reshape(-1, 27), ours.reshape(-1, 27)
    keep, hidden, at, done = [], None, 0, 0
    while done < len(ours) and at < len(beta):
        n = min(len(beta) - at, len(ours) - done)
        bad = (errors(beta[at:at + n].reshape(-1, 9), ours[done:done + n].reshape(-1, 9)) > 1).reshape(-1, 3).any(axis=1)
        same = int(np.argmax(bad)) if bad.any() else n
        keep.append(beta[at:at + same])
        at, done = at + same, done + same
        if done == len(ours) or at == len(beta):
            break
        if hidden is None:
            hidden = off_screen(beta.reshape(-1, 9), projection)
        # go on where Beta has our next triangle, unless something visible comes first
        near = np.flatnonzero(np.abs(beta[at:, :9] - ours[done, :9]).max(axis=1) < 1e-2)
        skip = next((int(i) for i in near if (errors(beta[at + i].reshape(3, 9), ours[done].reshape(3, 9)) <= 1).all()), None)
        if not skip or not hidden[at:at + skip].all():
            keep.append(beta[at:])
            return np.concatenate(keep).reshape(-1, 9)
        at += skip
    rest = beta[at:]
    if len(rest) and off_screen(rest.reshape(-1, 9), projection).all():
        rest = rest[:0]
    return np.concatenate(keep + [rest]).reshape(-1, 9) if keep else rest.reshape(-1, 9)


def match_terrain(beta, ours):
    """Applies `drop_hidden` to every terrain draw of a frame, and drops Beta's draws of hidden sections only."""
    out, clears, theirs = [], 0, iter(ours["draws"])
    own = next(theirs, None)
    for state, v in beta["draws"]:
        clears += state == "clear"
        if state.startswith("triangles tex=terrain.png"):
            projection = beta["projection"][clears // 2 * 16:][:16]
            if own and split_state(own[0])[:2] == split_state(state)[:2]:
                v = drop_hidden(v, own[1], projection)
            elif off_screen(v, projection).all():
                continue
        out.append((state, v))
        own = next(theirs, None)
    beta["draws"] = out


def read_frames(answers, path):
    """Attaches the vertex arrays to the frames and joins neighbouring draws with equal state."""
    with open(path, "rb") as f:
        f.seek(-4, os.SEEK_END)
        if f.read() != b"done":
            raise SystemExit(f"{path}: damaged on its way through the disk, run again")
    data, at = np.fromfile(path, dtype="<f4")[:-1], 0
    for a in answers:
        if "draws" not in a:
            continue
        joined = []
        for state, size in a["draws"]:
            if state == "clear":
                joined.append((state, []))
                continue
            v = data[at:at + size].reshape(-1, 9)
            at += size
            if joined and joined[-1][0] == state:
                joined[-1][1].append(v)
            else:
                joined.append((state, [v]))
        a["draws"] = [(s, np.concatenate(v) if v else NOTHING) for s, v in joined if s == "clear" or sum(map(len, v))]
    if at != len(data):
        raise SystemExit(f"{path}: {len(data) - at} numbers left over")


def close(a, b, tolerance):
    return (a is None) == (b is None) and (a is None or len(a) == len(b) and np.allclose(a, b, rtol=0, atol=tolerance))


def compare_frame(beta, ours):
    match_terrain(beta, ours)
    for key, tolerance in (("clear", 2e-6), ("projection", 1e-5), ("hand", 1e-5), ("particles", None)):
        same = beta[key] == str(ours[key]) if tolerance is None else close(beta[key], ours[key], tolerance)
        if not same:
            return f"{key}: Beta {beta[key]}, ours {ours[key]}"
    for i, ((bs, bv), (os_, ov)) in enumerate(zip(beta["draws"], ours["draws"])):
        (bh, bk, bf), (oh, ok, of) = split_state(bs), split_state(os_)
        if bh != oh or bk != ok or not close(bf, of, 2e-5 + 1e-5 * max(map(abs, bf), default=0)):
            return f"draw {i} state:\n         Beta {bs}\n         ours {os_}"
        if bh == "clear":
            continue
        if len(bv) != len(ov):
            return f"draw {i} ({bh}): Beta {len(bv)} vertices, ours {len(ov)}"
        worst = errors(bv, ov)
        if (worst > 1).any():
            n = int(np.argmax(worst > 1))
            return f"draw {i} ({bh}): {int((worst > 1).sum())}/{len(bv)} vertices differ, first {n}:\n         Beta {bv[n].tolist()}\n         ours {ov[n].tolist()}"
    if len(beta["draws"]) != len(ours["draws"]):
        n = min(len(beta["draws"]), len(ours["draws"]))
        extra = max(beta["draws"], ours["draws"], key=len)[n][0]
        return f"Beta makes {len(beta['draws'])} draws, ours {len(ours['draws'])}; first extra: {extra}"
    return None


def compare(beta, ours):
    if "draws" in beta:
        return compare_frame(beta, ours)
    if "sounds" in beta:
        same = len(beta["sounds"]) == len(ours["sounds"]) and all(a[0] == b[0] and close(a[1:], b[1:], 1e-5) for a, b in zip(beta["sounds"], ours["sounds"]))
        return None if same else f"sounds: Beta {beta['sounds']}, ours {ours['sounds']}"
    if "upload" in beta:
        return None if beta["upload"] == ours["upload"] else f"upload: Beta {beta['upload']}, ours {ours['upload']}"
    for a, b in zip(beta["textures"], ours["textures"]):
        if a != b:
            wrong = sum(a[3][i:i + 2] != b[3][i:i + 2] for i in range(0, 2048, 2))
            return f"texture {a[:3]} vs {b[:3]}: {wrong}/1024 bytes differ"
    return None if len(beta["textures"]) == len(ours["textures"]) else "texture count"


def play(todo, pictures):
    """Runs the scripts through both renderers. Returns the answers of Beta and ours."""
    script = "\n".join(l for c in todo for l in c.lines) + "\n"
    want, got = os.path.join(SCRATCH, "beta.bin"), os.path.join(SCRATCH, "ours.bin")
    lines, stderr = scene_oracle.run(script, want)
    if "Exception" in stderr:
        raise SystemExit("Beta's renderer threw:\n" + stderr[-3000:])
    cmd = ["cargo", "run", "--release", "--offline", "-q", "-p", "melon-client", "--example", "scene_probe", "--", got]
    if pictures:
        os.makedirs(pictures, exist_ok=True)
        cmd.append(pictures)
    probe = subprocess.run(cmd, cwd=ROOT, input=script, capture_output=True, text=True, encoding="utf-8", timeout=1800)
    if probe.returncode:
        raise SystemExit("probe failed:\n" + probe.stderr[-1500:])
    beta, ours = [json.loads(l) for l in lines], [json.loads(l) for l in probe.stdout.splitlines() if l.startswith("{")]
    asked = sum(l.split()[0] in ANSWERED for c in todo for l in c.lines)
    if not asked == len(beta) == len(ours):
        raise SystemExit(f"{asked} answers expected, Beta gave {len(beta)}, ours {len(ours)}")
    read_frames(beta, want)
    read_frames(ours, got)
    return beta, ours


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--rounds", type=int, default=10)
    ap.add_argument("--seed", type=int, default=173)
    ap.add_argument("--only", help="group name, or its start")
    ap.add_argument("--show", type=int, default=2, help="failures printed per group")
    ap.add_argument("--pictures", help="folder for PNGs of every frame")
    opt = ap.parse_args()
    todo = [c for c in cases(opt.seed, opt.rounds) if not opt.only or c.name.startswith(opt.only)]
    if not todo:
        raise SystemExit("no cases")
    os.makedirs(SCRATCH, exist_ok=True)
    total, bad, vertices, frames = collections.Counter(), collections.defaultdict(list), 0, 0
    if opt.pictures and len(todo) > BATCH:
        raise SystemExit(f"pictures: choose at most {BATCH} scenes with --only and --rounds")
    for start in range(0, len(todo), BATCH):
        part = todo[start:start + BATCH]
        beta, ours = play(part, opt.pictures)
        at = 0
        for c in part:
            total[c.name] += 1
            error, n = None, 0
            for line in c.lines:
                if line.split()[0] not in ANSWERED:
                    continue
                b, o = beta[at], ours[at]
                at += 1
                n += 1
                if "draws" in b:
                    frames += 1
                    vertices += sum(len(v) for _, v in b["draws"])
                problem = compare(b, o)
                if problem and not error:
                    error = f"answer {n}: {problem}"
            if error:
                bad[c.name].append((c, error))
    for name in total:
        print(f"{'FAIL' if bad[name] else 'ok  '} {name:22} {total[name] - len(bad[name])}/{total[name]}")
        for c, error in bad[name][:opt.show]:
            print("       " + error)
    failed = sum(map(len, bad.values()))
    print(f"scenes: {len(todo) - failed}/{len(todo)} match, {frames} frames, {vertices} Beta vertices")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
