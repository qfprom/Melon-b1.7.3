"""Sounds: what the real SoundManager and RenderGlobal ask the sound library to do, with the same seeds,
files and calls; plus .mus files, distance gain, pitch limits and the sounds of every block."""
import os, random, tempfile
from pathlib import Path
from client_oracle import OUT, Report, compile_oracles, run_jar, run_ours
from oracle_lib import run_oracle

FILES = [f"newsound/step/{m}{i}.ogg" for m in ["grass", "stone", "wood", "gravel", "sand", "cloth"] for i in range(1, 5)] \
    + [f"newsound/random/{n}.ogg" for n in ["click", "bow", "fizz", "door_open", "door_close", "glass1", "glass2", "glass3", "explode"]] \
    + ["sound/step/grass5.ogg", "Sound/mob/pig1.ogg", "newsound/mob/pig2.ogg", "newsound/ambient/cave/cave12.ogg",
       "newsound/a/b/c10.wav", "newsound/two.dots.ogg", "sound3/step/grass9.ogg", "streaming/13.mus", "streaming/cat.mus",
       "streaming/where are we now1.mus", "music/calm1.ogg", "music/calm2.ogg", "newmusic/hal1.ogg", "NewMusic/piano1.ogg", "other/x1.ogg",
       "music/1.ogg", "music/.DS_Store", "newsound/7.ogg", "newsound/step/3.ogg", "streaming/.DS_Store"]
NAMES = ["step.grass", "step.stone", "step.sand", "random.click", "random.glass", "random.explode", "mob.pig", "ambient.cave.cave",
         "a.b.c", "two", "missing.sound", "step.grass1"]


def script(rng, games):
    out = []
    number = lambda size: f"{rng.uniform(-size, size):.4f}"
    volume = lambda: rng.choice(["0.0", "0.15", "0.5", "1.0", "1.0001", "4.0", f"{rng.random() * 3:.4f}"])
    pitch = lambda: rng.choice(["1.0", "0.1", "3.0", f"{rng.random() * 2:.4f}"])
    for _ in range(games):
        out.append("start " + " ".join(str(rng.randrange(-2 ** 63, 2 ** 63)) for _ in range(4)))
        # The jar splits our script at blanks, so the file with blanks in its name stays out.
        files = [f for f in FILES if " " not in f and ("door" in f or rng.random() < 0.9)]
        rng.shuffle(files)
        out += [f"file {f}" for f in files]
        for _ in range(60):
            place = f"{number(30)} {number(30)} {number(30)}"
            out.append(rng.choice([
                lambda: f"at {rng.choice(NAMES)} {place} {volume()} {pitch()}",
                lambda: f"world {rng.choice(NAMES)} {place} {volume()} {pitch()}",
                lambda: f"interface {rng.choice(NAMES)} {volume()} {pitch()}",
                lambda: f"record {rng.choice(['13', 'cat', '-', 'missing'])} {place} {rng.choice(['1.0', '1.0', '0.0'])}",
                lambda: f"music {rng.choice([1, 100, 5000, 13000, 24000])}",
                lambda: f"finish {rng.choice(['BgMusic', 'streaming'])}",
                lambda: f"volumes {rng.choice(['0.0', '1.0', '0.35'])} {rng.choice(['0.0', '1.0', '0.7'])}",
                lambda: f"player {number(20)} {number(20)} {number(20)} {number(20)} {number(20)} {number(20)} {number(720)} {number(720)}",
                lambda: f"listen {rng.random():.4f}",
                lambda: f"effect {rng.choice([1000, 1001, 1002, 1003, 1004, 2000])} {rng.randint(-12, 12)} {rng.randint(-12, 12)} {rng.randint(-12, 12)} {rng.randrange(9)}",
                lambda: f"effect 2001 {rng.randint(-12, 12)} {rng.randint(-12, 12)} {rng.randint(-12, 12)} {rng.randrange(97) + 256 * rng.randrange(16)}",
            ])())
    return out


def same_door(rows):
    """Beta picks the door sound with the unseeded Math.random, so either sound is right. Both door files
    are always loaded, or one side would sometimes find none."""
    text = lambda l: l.replace("door_close", "door_open")
    return [{"log": [text(l) for l in r["log"]]} for r in rows]


compile_oracles()
rng = random.Random(1005)
report = Report()
lines = script(rng, 150)
text = "\n".join(lines) + "\n"
report.compare("sound calls", same_door(run_jar("ShellOracle", "sounds", script=text)), same_door(run_ours("sounds", script=text)), lambda i: lines[i])

lines = [f"{rng.choice(['13', 'cat', 'a_b', 'long-name.x'])}.mus {rng.randbytes(rng.randrange(1, 400)).hex()}" for _ in range(200)]
text = "\n".join(lines) + "\n"
report.compare(".mus files", run_jar("ShellOracle", "mus", script=text), run_ours("mus", script=text), lambda i: lines[i][:60])

lines = [f"{d} {r} {p}" for d, r, p in [(0, 16, 1), (16, 16, 0.5), (15.99, 16, 2), (17, 16, 0.49), (3, 64, 2.01)]
         + [(rng.random() * 40, rng.choice([16, 64, rng.random() * 100 + 1]), rng.random() * 3) for _ in range(2000)]]
text = "\n".join(lines) + "\n"
report.compare("distance gain and pitch limits", run_jar("ShellOracle", "gain", script=text), run_ours("gain", script=text), lambda i: lines[i])

import json, struct
bits = lambda v: struct.unpack("i", struct.pack("f", v))[0]
jar = [json.loads(l) for l in run_oracle("BlockSoundsOracle")]
jar = [{**r, "volume": bits(r["volume"]), "pitch": bits(r["pitch"])} for r in jar]
ours = {r["id"]: r for r in run_ours("blocks")}
report.compare("block sounds", jar, [ours.get(r["id"]) for r in jar], lambda i: f"block {jar[i]['id']}")

# Every short sound of the user's own resources folder, two records and a piece of music. Decoded copies stay
# in the ignored output folder and are removed again.
root = Path(os.environ.get("MELON_BETA_RESOURCES") or Path(os.environ["APPDATA"]) / "PrismLauncher/instances/b1.7.3/minecraft/resources")
files = [f for d in ("sound", "newsound") for f in sorted((root / d).rglob("*.ogg"))]
files += [f for f in (root / "streaming/13.mus", root / "streaming/cat.mus", root / "music/calm1.ogg") if f.exists()]
if not files:
    print(f"SKIPPED decoded files: no sounds in {root}")
else:
    with tempfile.TemporaryDirectory(dir=OUT) as raw:
        text = "".join(f"{f}\t{Path(raw) / str(i)}\n" for i, f in enumerate(files))
        jar, ours = run_jar("ShellOracle", "decode", script=text), run_ours("decode", script=text)
    # Two decoders round some samples differently; one step of 65536 is the most allowed.
    jar = [{"rate": j["rate"], "channels": j["channels"], "samples": o.get("expected"), "close": True} for j, o in zip(jar, ours)]
    ours = [{**{k: o.get(k) for k in ("rate", "channels", "samples")}, "close": o.get("worst", 99) <= 1} for o in ours]
    report.compare("decoded files", jar, ours, lambda i: str(files[i].relative_to(root)))
report.finish()
