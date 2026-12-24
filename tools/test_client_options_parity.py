"""options.txt: read, change and write random files with the real GameSettings and with ours."""
import random
from client_oracle import Report, compile_oracles, run_jar, run_ours

KEYS = ["forward", "left", "back", "right", "jump", "sneak", "drop", "inventory", "chat", "fog"]
FLOATS = ["music", "sound", "mouseSensitivity"]
BOOLS = ["invertYMouse", "bobView", "anaglyph3d", "advancedOpengl", "fancyGraphics", "ao"]
RANGES = {"viewDistance": 4, "guiScale": 4, "fpsLimit": 3, "difficulty": 4}
# Values a user or another tool could leave in the file, good and bad.
ODD = ["", "true", "false", "TRUE", "abc", "-1", "7", "+3", "1.5", "1e-5", "1e10", "NaN", "Infinity", "-0.0", " 0.5",
       "0.5 ", "1.0f", "0x1p3", "0x1.8p-2f", "0x.4p1", "0x1", "0xp1", "2147483648", "99999999999", "1:2", ":", "0.1:9", "1_0", ".5", "5.", "1d"]


def value(rng, name):
    if rng.random() < 0.25:
        return rng.choice(ODD)
    if name in FLOATS:
        return rng.choice([repr(rng.random()), str(rng.randrange(101) / 100), "%.3g" % (rng.random() * 10 ** rng.randrange(-9, 12))])
    if name in RANGES:
        return str(rng.randrange(RANGES[name]))
    if name in BOOLS:
        return rng.choice(["true", "false"])
    if name.startswith("key_"):
        return str(rng.randrange(256))
    return rng.choice(["Default", "Pack 1.zip", "localhost", "127.0.0.1:25565", "host_25565", "a:b:c", ""])


def script(rng, cases):
    names = FLOATS + BOOLS + list(RANGES) + ["skin", "lastServer"] + ["key_key." + k for k in KEYS]
    out = []
    for _ in range(cases):
        lines = [f"{n}:{value(rng, n)}" for n in names if rng.random() < 0.7]
        rng.shuffle(lines)
        for extra in ["", "music", "unknown:1", "key_key.none:4", "music:0.3:0.6", " sound:1"]:
            if rng.random() < 0.1:
                lines.insert(rng.randrange(len(lines) + 1), extra)
        eol = rng.choice(["\n", "\r\n", "\r"])
        out.append("file " + (eol.join(lines) + rng.choice(["", eol])).encode().hex())
        for _ in range(rng.randrange(6)):
            if rng.random() < 0.3:
                out.append(f"slide {rng.choice('abd')} {rng.random():.6f}")
            else:
                out.append(f"cycle {rng.choice('cefghijklm')} {rng.choice([1, 1, -1])}")
        out.append("save")
    return "\n".join(["file "] + ["save"] + out) + "\n"


compile_oracles()
text = script(random.Random(173), 3000)
report = Report()
files = [bytes.fromhex(l[5:]) for l in text.splitlines() if l.startswith("file")]
decode = lambda rows: [{"file": bytes.fromhex(r["file"]).decode(), "effects": r["effects"]} for r in rows]
report.compare("read, change, write", decode(run_jar("ShellOracle", "options", script=text)),
               decode(run_ours("options", script=text)), lambda i: repr(files[i].decode()))
report.finish()
