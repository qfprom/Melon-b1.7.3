"""Pictures of the real Beta 1.7.3 client next to ours, scene by scene, with the numbers.

    python tools/visual_parity.py                     every scene
    python tools/visual_parity.py --only hud,title    groups, or scenes whose name contains the text
    python tools/visual_parity.py --list
    python tools/visual_parity.py --reuse             take the real client's pictures from an earlier run with the same scenes

No window appears. The real client draws to a pbuffer (tools/oracle/capture) and ours to a texture. Both get
the same script, clock, random numbers, options and saves, below .local/visual/. Nothing else is written, and
the pictures must never be committed: they show Mojang's textures.

Exits with 1 when a scene differs or could not be played."""
import argparse, glob, gzip, hashlib, inspect, io, json, os, queue, re, shutil, socket, struct, subprocess, sys, threading, time, zipfile
from collections import Counter
import numpy as np
from PIL import Image
from oracle_lib import JAR, ROOT
import visual_scenes as scenes

SOURCES = os.path.join(ROOT, "tools", "oracle", "capture")
WORK = os.path.join(ROOT, ".local", "visual")
CLASSES = os.path.join(ROOT, ".local", "capture")
LIBRARIES = os.path.normpath(os.path.join(JAR, "..", "..", "..", "..", ".."))
OURS = os.path.join(ROOT, "target", "release", "melon-client.exe" if os.name == "nt" else "melon-client")
SEED = 1
EYES = 1.6200000047683716  # 1.62 as a 32-bit float, like the game's. With less, the feet are in the floor.
CELL = 32
CLEAR_SHARE = 0.1
ANSWER_TIME = 600  # seconds for one command
# Also below normal priority, so that the PC stays usable.
QUIET = getattr(subprocess, "CREATE_NO_WINDOW", 0) | getattr(subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0)
OPTIONS = {"fpsLimit": 0, "viewDistance": 1, "difficulty": 2, "bobView": "true", "fancyGraphics": "true", "ao": "true", "guiScale": 0}


# --- NBT, as far as level.dat needs it -------------------------------------------------------------

def read_nbt(f, kind):
    n = lambda fmt: struct.unpack(">" + fmt, f.read(struct.calcsize(fmt)))[0]
    if kind in (1, 2, 3, 4, 5, 6):
        return n("bhiqfd"[kind - 1])
    if kind == 7:
        return f.read(n("i"))
    if kind == 8:
        return f.read(n("H")).decode()
    if kind == 9:
        inner = n("b")
        return inner, [read_nbt(f, inner) for _ in range(n("i"))]
    out = {}
    while (inner := n("b")) != 0:
        name = f.read(n("H")).decode()
        out[name] = inner, read_nbt(f, inner)
    return out


def write_nbt(f, kind, v):
    p = lambda fmt, x: f.write(struct.pack(">" + fmt, x))
    if kind in (1, 2, 3, 4, 5, 6):
        p("bhiqfd"[kind - 1], v)
    elif kind == 7:
        p("i", len(v)), f.write(v)
    elif kind == 8:
        p("H", len(v.encode())), f.write(v.encode())
    elif kind == 9:
        p("b", v[0]), p("i", len(v[1]))
        for x in v[1]:
            write_nbt(f, v[0], x)
    else:
        for name, (inner, x) in v.items():
            p("b", inner), write_nbt(f, 8, name), write_nbt(f, inner, x)
        p("b", 0)


def patch_level(folder, at=None, time=None, rain=False, thunder=False, items=(), health=20, fire=-20, hurt=0, air=300):
    path = os.path.join(folder, "level.dat")
    with gzip.open(path) as f:
        f.read(3)  # The outer compound has no name.
        root = read_nbt(f, 10)
    data = root["Data"][1]
    player = data["Player"][1]
    if at:
        x, y, z, yaw, pitch = at
        player["Pos"] = 9, (6, [x, y + EYES, z])
        player["Rotation"] = 9, (5, [yaw, pitch])
    player["Motion"] = 9, (6, [0.0, 0.0, 0.0])
    player["OnGround"] = 1, 1
    player["FallDistance"] = 5, 0.0
    player["Health"], player["Fire"], player["HurtTime"], player["Air"] = (2, health), (2, fire), (2, hurt), (2, air)
    player["Inventory"] = 9, (10, [{"Slot": (1, s), "id": (2, i), "Count": (1, c), "Damage": (2, d)} for s, i, c, d in items])
    if time is not None:
        data["Time"] = 4, time
    data["raining"], data["thundering"] = (1, int(rain)), (1, int(thunder))
    data["rainTime"], data["thunderTime"] = (3, 12000), (3, 12000)
    out = io.BytesIO()
    out.write(b"\x0a\0\0")
    write_nbt(out, 10, root)
    for name in ("level.dat", "level.dat_old"):
        with gzip.open(os.path.join(folder, name), "wb") as f:
            f.write(out.getvalue())


# --- the two games ----------------------------------------------------------------------------------

class Failed(Exception):
    pass


class Process:
    def __init__(self, name, command, folder, limit):
        os.makedirs(folder, exist_ok=True)
        self.name, self.lines = name, queue.Queue()
        self.log_path = os.path.join(folder, f"{name}.log")
        self.log = open(self.log_path, "w", encoding="utf-8")
        self.process = subprocess.Popen(command, cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log, text=True,
                                        encoding="utf-8", bufsize=1, creationflags=QUIET)
        threading.Thread(target=self._read, daemon=True).start()
        self.timer = threading.Timer(limit, self.process.kill)
        self.timer.daemon = True
        self.timer.start()

    def _read(self):
        for line in self.process.stdout:
            self.lines.put(line.rstrip("\n"))
        self.lines.put(None)

    def line(self, seconds=ANSWER_TIME):
        try:
            line = self.lines.get(timeout=seconds)
        except queue.Empty:
            line = None
        if line is None:
            self.process.kill()
            with open(self.log_path, encoding="utf-8", errors="replace") as f:
                raise Failed(f"{self.name} stopped or gave no answer: {f.read()[-600:]}")
        return line

    def end(self):
        try:
            self.process.wait(20)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
        self.timer.cancel()
        self.log.close()


def checked(command, answer):
    if not answer.startswith("ok"):
        raise Failed(f"{command}: {answer}")
    return answer[3:]


class RealGame:
    """The jar, without its window."""
    name = "jar"

    def __init__(self, home, size, limit, settings=()):
        lwjgl = os.path.join(LIBRARIES, "org", "lwjgl", "lwjgl")
        jars = [glob.glob(os.path.join(lwjgl, part, "2.9.4*", "*.jar"))[0] for part in ("lwjgl", "lwjgl_util")]
        # Nothing should go online; the dead proxy makes sure of it.
        offline = [f"-D{p}.{k}" for p in ("http", "https") for k in ("proxyHost=127.0.0.1", "proxyPort=9")]
        self.p = Process(self.name, ["java", "-Xmx900m", "-Xss4m", "-Djava.awt.headless=true", *offline, *settings, "--enable-native-access=ALL-UNNAMED",
                                     "-Djava.library.path=" + natives(), "-cp", os.pathsep.join([CLASSES, JAR, *jars]), "CaptureLoader", "Capture",
                                     home, str(size[0]), str(size[1]), str(SEED)], os.path.dirname(home), limit)
        self.about = self.p.line()

    def run(self, command):
        self.p.process.stdin.write(command + "\n")
        self.p.process.stdin.flush()
        return checked(command, self.p.line())

    def quit(self):
        if self.p.process.poll() is None:
            self.p.process.stdin.write("quit\n")
            self.p.process.stdin.flush()
        self.p.end()


class OurGame:
    name = "ours"

    def __init__(self, home, size, limit):
        self.p = Process(self.name, [OURS, "--username", "Player", "--dir", home, "--size", f"{size[0]}x{size[1]}", "--no-audio", "--offscreen",
                                     "--control", "0", "--stepped", str(SEED), "--deadline", str(int(limit))], os.path.dirname(home), limit + 15)
        self.about = self.p.line()
        self.socket = socket.create_connection(("127.0.0.1", int(self.about.split()[1])), timeout=ANSWER_TIME)
        self.stream = self.socket.makefile("rw", encoding="utf-8", newline="\n")

    def run(self, command):
        for part in [command, "wait_world"] if command.startswith("start ") else [command]:
            self.stream.write(part + "\n")
            self.stream.flush()
            answer = checked(part, self.stream.readline().strip() or "no answer") if part != "state" else self.stream.readline().strip()
        return answer

    def quit(self):
        try:
            self.run("quit")
        except (OSError, Failed):
            pass
        self.socket.close()
        self.p.end()


def natives():
    folder = os.path.join(ROOT, ".local", "lwjgl")
    if not os.path.exists(os.path.join(folder, "lwjgl64.dll")):
        os.makedirs(folder, exist_ok=True)
        with zipfile.ZipFile(glob.glob(os.path.join(LIBRARIES, "org", "lwjgl", "lwjgl", "lwjgl-platform", "2.9.4*", "*natives-windows.jar"))[0]) as z:
            z.extract("lwjgl64.dll", folder)
    return folder


def digest(*texts):
    h = hashlib.sha256()
    for path in sorted(glob.glob(os.path.join(SOURCES, "*.java"))):
        with open(path, "rb") as f:
            h.update(f.read())
    for text in texts:
        h.update(text.encode())
    return h.hexdigest()


def build():
    stamp = os.path.join(CLASSES, "stamp")
    if not os.path.exists(stamp) or open(stamp).read() != digest():
        lwjgl = glob.glob(os.path.join(LIBRARIES, "org", "lwjgl", "lwjgl", "lwjgl", "2.9.4*", "*.jar"))[0]
        os.makedirs(CLASSES, exist_ok=True)
        subprocess.run(["javac", "-nowarn", "-cp", os.pathsep.join([JAR, lwjgl]), "-d", CLASSES, *glob.glob(os.path.join(SOURCES, "*.java"))], check=True, timeout=120)
        with open(stamp, "w") as f:
            f.write(digest())
    env = dict(os.environ)
    env.setdefault("CARGO_BUILD_JOBS", "3")
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "melon-client"], cwd=ROOT, env=env, check=True, timeout=3600, creationflags=QUIET)


# --- worlds -----------------------------------------------------------------------------------------

def fresh_home(home, options):
    shutil.rmtree(home, ignore_errors=True)
    os.makedirs(os.path.join(home, "saves"))
    with open(os.path.join(home, "options.txt"), "w", newline="\n") as f:
        f.writelines(f"{k}:{v}\n" for k, v in (OPTIONS | options).items())


SILENT, LOUD = {"music": 0.0, "sound": 0.0}, {"music": 1.0, "sound": 1.0}


BROKEN = {}


def build_world(name):
    """Returns the folder of the world and the places it keeps for scenes. A world that fails is tried once."""
    if name in BROKEN:
        raise Failed(f"the world {name!r} could not be built: {BROKEN[name]}")
    try:
        return build_world_once(name)
    except Failed as e:
        BROKEN[name] = str(e)
        raise


def build_world_once(name):
    script = scenes.WORLDS[name]
    folder = os.path.join(WORK, "worlds", name)
    places_file, stamp = os.path.join(folder, "places.json"), digest(json.dumps(script))
    if os.path.exists(places_file):
        with open(places_file) as f:
            kept = json.load(f)
        if kept["stamp"] == stamp:
            return os.path.join(folder, "save"), kept["places"]
    print(f"building the world {name!r}", flush=True)
    shutil.rmtree(folder, ignore_errors=True)
    home, places = os.path.join(folder, "home"), {}
    fresh_home(home, SILENT)
    game = RealGame(home, (320, 240), 1800)
    try:
        for line in script:
            keep, line = line[1:].split(" ", 1) if line.startswith("=") else (None, line)
            answer = game.run(re.sub(r"\$([a-z]+)(\d)", lambda m: str(int(float(places[m[1]][int(m[2])]))), line))
            if keep:
                places[keep] = [float(x) for x in answer.split()]
    finally:
        game.quit()
    shutil.move(os.path.join(home, "saves", name), os.path.join(folder, "save"))
    shutil.rmtree(home, ignore_errors=True)
    with open(places_file, "w") as f:
        json.dump({"stamp": stamp, "places": places}, f)
    return os.path.join(folder, "save"), places


def standing(at, places):
    """Turns a place such as ("top", 12, yaw, pitch) into numbers."""
    if not isinstance(at[0], str):
        return at
    place, up, yaw, pitch = at
    x, y, z = places[place]
    centre = lambda v: v + 0.5 if v == int(v) else v
    return centre(x), y + up, centre(z), float(yaw), float(pitch)


# --- playing ----------------------------------------------------------------------------------------

def pictures(scene):
    """The names of a scene's pictures."""
    taken = scene.commands.count("snap")
    return [f"{scene.name}.{n + 1}" for n in range(taken)] or [scene.name]


def play(kind, group, wanted):
    """Plays a group on one game. Returns {scene: error or None}."""
    base = os.path.join(WORK, "run", kind.name)
    home, result = os.path.join(base, "home"), {}
    fresh_home(home, group.options | (SILENT if kind is RealGame else LOUD))
    for name in group.worlds:
        shutil.copytree(build_world(name)[0], os.path.join(home, "saves", name))
    game = None
    for scene in wanted:
        picture = os.path.join(WORK, kind.name, scene.name + ".png")
        for old in pictures(scene):
            if os.path.exists(old := os.path.join(WORK, kind.name, old + ".png")):
                os.remove(old)
        try:
            if game is None:
                game = kind(home, group.size, 600 + 120 * len(wanted))
            if scene.world:
                source, places = build_world(scene.world)
                save = os.path.join(home, "saves", scene.name)
                shutil.copytree(source, save)
                patch_level(save, at=scene.at and standing(scene.at, places), **scene.level)
                game.run(f"start {scene.name}")
                game.run("land 12")
                if scene.goals:
                    game.run("award " + " ".join(map(str, scene.goals)))
                for command in scene.first:
                    game.run(command)
                game.run(f"settle {scene.settle}")
                game.run("hover 1")
            os.makedirs(os.path.dirname(picture), exist_ok=True)
            taken = 0
            for command in scene.commands:
                if command == "snap":
                    taken += 1
                    game.run("shot " + os.path.join(WORK, kind.name, f"{scene.name}.{taken}.png"))
                else:
                    game.run(command)
            if not taken:
                game.run(f"shot {picture}")
            if scene.world:
                with open(os.path.join(WORK, kind.name, scene.name + ".things"), "w") as f:
                    f.write(game.run("entities") + "\n" + game.run("chunks") + "\n")
            for command in scene.after:
                game.run(command)
            if scene.world:
                game.run("leave")
                # Toasts and record titles last three seconds, and go on in the next world.
                game.run("step 61 1")
                shutil.rmtree(save, ignore_errors=True)
            result[scene.name] = None
        except (Failed, OSError, subprocess.SubprocessError) as e:
            result[scene.name] = f"{kind.name}: {str(e)[-700:]}"
            if game:
                game.p.process.kill()
                game.quit()
            # The next scene gets a new game, so one crash does not hide the rest.
            game = None
    if game:
        game.quit()
    return result


# --- comparing --------------------------------------------------------------------------------------

def plan_of(group, wanted):
    """Names everything a group's pictures depend on. Earlier scenes count too: the dark edges of the view adapt slowly."""
    plays = [[s.name, s.world, s.at, s.settle, s.goals, s.first, s.commands, s.after, s.level, s.world and scenes.WORLDS[s.world]] for s in wanted]
    code = [inspect.getsource(part) for part in (RealGame, patch_level, standing, build_world_once, play)]
    return digest(*code, json.dumps([OPTIONS | group.options, group.size, group.worlds, plays]))


def strangers(name):
    """What lives and which land is loaded in one of the two games only. A thing is its name, its exact place and what it rides."""
    sides = []
    for side in ("jar", "ours"):
        with open(os.path.join(WORK, side, name + ".things")) as f:
            entities, chunks = (line.strip().split(";")[:-1] for line in f)
        things = Counter()
        for entity in entities:
            kind, x, y, z, *seat = entity.split()
            things[" ".join([kind, *(repr(float(v)) for v in (x, y, z)), *seat])] += 1
        sides.append((things, set(chunks)))
    (things_a, land_a), (things_b, land_b) = sides
    lonely = [f"{side}: {t}" for side, d in (("jar", things_a - things_b), ("ours", things_b - things_a)) for t in sorted(d.elements())]
    return {"entities": things_a.total(), "strangers": lonely, "land": [len(land_a), len(land_b), len(land_a ^ land_b)]}


def compare(name):
    jar, ours = (np.asarray(Image.open(os.path.join(WORK, side, name + ".png")).convert("RGB")).astype(np.int16) for side in ("jar", "ours"))
    if jar.shape != ours.shape:
        raise Failed(f"sizes differ: {jar.shape} and {ours.shape}")
    diff = np.abs(jar - ours).max(axis=2)
    h, w = diff.shape
    cells = [(float(diff[y:y + CELL, x:x + CELL].mean()), x, y) for y in range(0, h, CELL) for x in range(0, w, CELL)]
    mean, x, y = max(cells, key=lambda c: c[0])
    for folder in ("side", "diff"):
        os.makedirs(os.path.join(WORK, folder), exist_ok=True)
    gap = np.zeros((h, 6, 3), np.int16)
    Image.fromarray(np.concatenate([jar, gap, ours], axis=1).astype(np.uint8)).save(os.path.join(WORK, "side", name + ".png"))
    # Any difference is visible: 1 becomes 64 of 255.
    Image.fromarray(np.where(diff > 0, np.minimum(diff * 4 + 60, 255), 0).astype(np.uint8)).save(os.path.join(WORK, "diff", name + ".png"))
    return {"differ": 100 * float((diff > 0).mean()), "clear": 100 * float((diff > 8).mean()), "largest": int(diff.max()),
            "worst": [x, y, min(CELL, w - x), min(CELL, h - y)], "worst_mean": mean}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--only", default="", help="comma separated groups or parts of scene names")
    ap.add_argument("--list", action="store_true")
    ap.add_argument("--reuse", action="store_true")
    ap.add_argument("--no-build", action="store_true")
    args = ap.parse_args()
    words = [w for w in args.only.split(",") if w]
    plan = []
    for g in scenes.GROUPS:
        wanted = [s for s in g.scenes if not words or g.name in words or any(w in s.name for w in words)]
        if wanted:
            plan.append((g, wanted))
    names = [s.name for g in scenes.GROUPS for s in g.scenes]
    assert len(names) == len(set(names)), "two scenes have the same name"
    total = sum(len(w) for _, w in plan)
    if args.list:
        for g, wanted in plan:
            print(f"{g.name}: {' '.join(s.name for s in wanted)}")
        print(f"{total} scenes")
        return 0
    if not total:
        sys.exit("no scene matches")
    if not args.no_build:
        build()
    results, started = {}, time.time()
    print(f"{'scene':28} {'differ %':>9} {'over 8 %':>9} {'largest':>7}  worst region (x y w h, mean)")
    for group, wanted in plan:
        stamp, plan_now = os.path.join(WORK, "jar", group.name + ".plan"), plan_of(group, wanted)
        jar = {}
        if not (args.reuse and os.path.exists(stamp) and open(stamp).read() == plan_now):
            if os.path.exists(stamp):
                os.remove(stamp)
            jar = play(RealGame, group, wanted)
            if not any(jar.values()):
                with open(stamp, "w") as f:
                    f.write(plan_now)
        ours = play(OurGame, group, wanted)
        for s in wanted:
            error = jar.get(s.name) or ours.get(s.name)
            for name in pictures(s):
                try:
                    r = {"error": error} if error else compare(name) | (strangers(s.name) if s.world else {})
                except (Failed, OSError) as e:
                    r = {"error": str(e)}
                results[name] = {"group": group.name, **r}
                if "error" in r:
                    print(f"{name:28} FAILED {r['error']}", flush=True)
                else:
                    print(f"{name:28} {r['differ']:9.3f} {r['clear']:9.3f} {r['largest']:7}  {' '.join(map(str, r['worst']))}, {r['worst_mean']:.1f}"
                          + (f"  {len(r['strangers'])} entities differ: {', '.join(r['strangers'][:3])}" if r.get("strangers") else ""), flush=True)
    with open(os.path.join(WORK, "report.json"), "w") as f:
        json.dump(results, f, indent=1)
    same = sum(r.get("largest") == 0 for r in results.values())
    failed = sum("error" in r for r in results.values())
    clear = sorted((r for r in results.items() if r[1].get("clear", 0) > CLEAR_SHARE), key=lambda r: -r[1]["clear"])
    print(f"over {CLEAR_SHARE} % of pixels off by more than 8: {', '.join(f'{name} {r['clear']:.2f}' for name, r in clear) or 'none'}")
    alone = [name for name, r in results.items() if r.get("strangers")]
    apart = [name for name, r in results.items() if r.get("land", [0, 0, 0])[2]]
    print(f"other entities: {', '.join(alone) or 'none'}\nother land: {', '.join(apart) or 'none'}")
    print(f"{total} scenes, {len(results)} pictures: {same} equal in every pixel, {len(results) - same - failed} differ, {failed} failed, "
          f"{time.time() - started:.0f} s. Pictures in {WORK}")
    return 0 if same == len(results) and not alone and not apart else 1


if __name__ == "__main__":
    sys.exit(main())
