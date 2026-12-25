"""Harness: scripted packets and player actions through the client's session on a server and through the game's own.

Unlike test_client_parity.py, which stops at the protocol, this runs the whole session: the world with its block
updates, entities as they are drawn, windows, maps, and when each packet goes out. Compares tick by tick, bit by bit.
Exit 0 on parity. Usage: python tools/test_remote_parity.py [-v] [case ...]
"""
import os, random, struct, subprocess, sys, zlib
from oracle_lib import JAR, OUT, ROOT, compile_oracles
from test_server_session_parity import LWJGL

# Beta drops a guess after this many ticks.
GUESS = 80
PAPER, COMPASS, MAP = 339, 345, 358
STONE, TORCH, LEVER, RED_TORCH, SIGN, LADDER = 1, 50, 69, 76, 63, 65
FLOOR = 60


def text(s):
    return struct.pack(">h", len(s)) + s.encode("utf-16-be")


def stack(item):
    return struct.pack(">h", -1) if item is None else struct.pack(">hbh", *item)


class Script:
    def __init__(self, x=3.3, z=7.7, dimension=0):
        self.lines = []
        self.packet(2, text("-"))
        self.packet(1, struct.pack(">i", 7), text(""), struct.pack(">qb", 99, dimension))
        for cx in (-1, 0):
            for cz in (-1, 0):
                self.packet(50, struct.pack(">iib", cx, cz, 1))
                cells = (bytes([STONE]) * FLOOR + bytes(128 - FLOOR)) * 256
                self.region(cx * 16, 0, cz * 16, 16, 128, 16, cells)
        self.tick()
        self.place(x, 60.0, z)
        self.tick()
        self.window([None] * 45)
        self.tick(3)

    def packet(self, number, *parts):
        self.lines.append("P " + (bytes([number]) + b"".join(parts)).hex())

    def act(self, *words):
        self.lines.append("A " + " ".join(map(str, words)))

    def tick(self, n=1):
        self.lines += ["T"] * n

    def place(self, x, feet, z, yaw=30.0, pitch=10.0):
        self.packet(13, struct.pack(">ddddffb", x, feet + 1.62, feet, z, yaw, pitch, 0))

    def region(self, x, y, z, sx, sy, sz, cells):
        half = (sx * sy * sz + 1) // 2
        data = zlib.compress(cells + bytes(half) + bytes(half) + b"\xff" * half)
        self.packet(51, struct.pack(">ihibbbi", x, y, z, sx - 1, sy - 1, sz - 1, len(data)), data)

    def block(self, x, y, z, block, meta=0):
        self.packet(53, struct.pack(">iBiBB", x, y, z, block, meta))

    def blocks(self, *changes):
        """Several blocks of chunk 0,0 in one packet."""
        self.packet(52, struct.pack(">iih", 0, 0, len(changes)),
                    b"".join(struct.pack(">H", x << 12 | z << 8 | y) for x, y, z, _, _ in changes),
                    bytes(c[3] for c in changes), bytes(c[4] for c in changes))

    def window(self, items, number=0):
        self.packet(104, struct.pack(">bh", number, len(items)), *map(stack, items))


def maps(dimension=0, x=3.3, z=7.7):
    """Two maps from a workbench, laid into the hotbar one after the other."""
    s = Script(x, z, dimension)
    s.packet(100, struct.pack(">bb", 1, 1), struct.pack(">h", 8), b"Crafting", struct.pack(">b", 9))
    s.tick()
    for turn in range(2):
        grid = [(PAPER, 1, 0)] * 9
        grid[4] = (COMPASS, 1, 0)
        s.window([(MAP, 1, 0)] + grid, 1)
        s.tick()
        s.act("click", 0, 0, "false")
        s.tick()
        s.act("click", 37 + turn, 0, "false")
        s.tick(2)
    return s


def guesses():
    """Blocks that turn or fall when they come in are guesses about themselves and their neighbours."""
    s = Script()
    s.block(4, 60, 4, STONE)
    s.block(6, 60, 4, STONE)
    s.tick()
    for send in (s.block, lambda *c: s.blocks(c)):
        # A torch without a direction turns to a wall as soon as it stands.
        send(5, 60, 4, TORCH, 0)
        send(4, 61, 4, RED_TORCH, 0)
        s.tick(GUESS + 5)
        send(5, 60, 4, 0, 0)
        send(4, 61, 4, 0, 0)
        s.tick(5)
    # The wall goes away in the same burst that brings the torch.
    s.blocks((8, 60, 8, STONE, 0), (9, 60, 8, TORCH, 0), (8, 60, 8, 0, 0))
    s.tick(GUESS + 5)
    s.blocks((8, 60, 8, STONE, 0), (9, 60, 8, TORCH, 1), (8, 60, 8, 0, 0), (8, 60, 8, STONE, 0))
    s.tick(GUESS * 2 + 5)
    return s


def bursts(seed):
    """Random blocks in random packets, close together."""
    r = random.Random(seed)
    s = Script()
    kinds = [(0, 0), (STONE, 0), (TORCH, 0), (TORCH, 1), (TORCH, 5), (RED_TORCH, 0), (RED_TORCH, 3), (LEVER, 5), (LADDER, 2),
             (55, 0), (12, 0), (18, 0), (64, 0), (70, 0)]
    for _ in range(12):
        for _ in range(r.randrange(1, 12)):
            some = [(6 + r.randrange(3), 60 + r.randrange(3), 6 + r.randrange(3), *r.choice(kinds)) for _ in range(r.randrange(1, 6))]
            if r.randrange(2):
                s.blocks(*some)
            else:
                for c in some:
                    s.block(*c)
        s.tick(r.choice([1, 2, 30, GUESS - 1, GUESS, GUESS + 1]))
    s.tick(GUESS * 2)
    return s


def arrivals():
    """Everything that a server can bring in, as it is drawn from its first tick on. Primed TNT hops at random."""
    s = Script()
    s.packet(20, struct.pack(">i", 100), text("bob"), struct.pack(">iiibbh", 200, 1930, 210, 40, 9, 0))
    for i, kind in enumerate([*range(50, 58), *range(90, 96), 49]):
        # They push each other. A slime has a random size, so it stands alone.
        z = 460 if kind == 55 else 300
        s.packet(24, struct.pack(">ibiiibb", 110 + i, kind, 60 + 16 * i, 2100, z, 32, 5), b"\x7f")
    for i, kind in enumerate([1, 10, 11, 12, 60, 61, 62, 63, 70, 71, 90]):
        s.packet(23, struct.pack(">ibiiii", 150 + i, kind, 70 + 30 * i, 2300, 100, 0))
    s.packet(21, struct.pack(">ihbhiiibbb", 180, 1, 3, 0, 400, 2200, 400, 5, 10, -5))
    # These two go on in the tick that brought them.
    for new, step in ((101, 33), (102, 34)):
        s.packet(20, struct.pack(">i", new), text("eve"), struct.pack(">iiibbh", 80, 1925, 30, 0, 0, 0))
        if step == 33:
            s.packet(33, struct.pack(">ibbbbb", new, 20, 0, -12, 64, 3))
        else:
            s.packet(34, struct.pack(">iiiibb", new, 120, 1925, 60, 32, 0))
    s.tick(4)
    s.packet(34, struct.pack(">iiiibb", 100, 260, 1940, 230, 60, 0))
    s.tick(5)
    return s


def moves():
    """The server puts the player elsewhere."""
    s = Script()
    s.tick(20)
    for x, y, z in ((10.5, 60.0, 3.5), (2.5, 65.0, 12.5), (-6.5, 60.0, -2.5)):
        s.place(x, y, z)
        s.tick(4)
    s.packet(11, struct.pack(">ddddb", 5.5, 63.62, 62.0, 5.5, 0))
    s.tick(3)
    s.packet(12, struct.pack(">ffb", 90.0, 20.0, 1))
    s.tick(3)
    return s


def slots():
    """When the server hears about the slot in hand."""
    s = Script()
    for slot in (3, 3, 0, 8):
        s.act("slot", slot)
        s.act("swing")
        s.tick(2)
    s.act("slot", 5)
    s.tick()
    s.act("slot", 8)
    s.act("swing")
    s.tick(3)
    return s


CASES = {
    "maps": maps, "maps_nether": lambda: maps(-1, -4.25, -9.5), "guesses": guesses, "arrivals": arrivals, "moves": moves, "slots": slots,
    **{f"bursts{n}": lambda n=n: bursts(n) for n in range(1, 21)},
}


def ticks(lines):
    """Per tick: what was sent, and the state by name."""
    out, sent, state = [], [], {}
    for line in lines:
        if line.startswith("O "):
            sent.append(line[2:])
        elif line.startswith("S "):
            state = dict(part.split("=", 1) for part in line[2:].split(" "))
            # A dropped item faces a random way.
            state = {k: v.rsplit(",", 2)[0] if v.startswith("Item,") else v for k, v in state.items()}
        elif line == "T":
            out.append((sent, state))
            sent, state = [], {}
        elif line.startswith("X "):
            out.append((["crash " + line], {}))
    return out


def plain(key, value):
    """Floating point bits as numbers, for messages."""
    if value is None or not (key == "me" or key[0] == "e"):
        return value
    parts = value.split(",")
    return ",".join(p if len(p) < 9 or not all(c in "0123456789abcdef" for c in p)
                    else f"{struct.unpack('>d', bytes.fromhex(p.zfill(16)))[0]:.4f}" for p in parts)


def run(name, exe):
    text = "\n".join(CASES[name]().lines) + "\n"
    ours = subprocess.run([exe], input=text, capture_output=True, text=True, timeout=300)
    game = subprocess.run(["java", "-cp", os.pathsep.join([JAR, OUT] + LWJGL), "RemoteOracle"], input=text,
                          capture_output=True, text=True, timeout=300)
    a, b = ticks(ours.stdout.splitlines()), ticks(game.stdout.splitlines())
    bad, values = [], 0
    for n, ((sent, mine), (real_sent, real)) in enumerate(zip(a, b)):
        values += len(real) + len(real_sent)
        if sent != real_sent:
            bad.append(f"tick {n}: sent ours {sent} game {real_sent}")
        for key in sorted(mine.keys() | real.keys()):
            if mine.get(key) != real.get(key):
                bad.append(f"tick {n}: {key} ours {plain(key, mine.get(key))} game {plain(key, real.get(key))}")
    if ours.returncode or len(a) != len(b) or text.count("\nT") != len(b):
        bad.append(f"ticks: ours {len(a)}, game {len(b)}, script {text.count(chr(10) + 'T')}\n{ours.stderr[-800:]}{game.stderr[-800:]}")
    return values, bad


def main():
    args = [a for a in sys.argv[1:] if a != "-v"]
    compile_oracles()
    subprocess.run(["cargo", "build", "-q", "-p", "melon-client", "--example", "remote_probe"], cwd=ROOT, check=True)
    exe = os.path.join(ROOT, "target", "debug", "examples", "remote_probe")
    failed = 0
    for name in args or CASES:
        values, bad = run(name, exe)
        failed += bool(bad)
        print(f"{name}: {values} values compared, {len(bad)} mismatches")
        print("".join(f"  {line[:400]}\n" for line in bad[:200 if "-v" in sys.argv else 6]), end="", flush=True)
    print(f"remote: {len(args or CASES) - failed}/{len(args or CASES)} cases equal")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
