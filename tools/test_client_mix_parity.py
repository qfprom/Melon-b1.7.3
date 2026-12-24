"""What the player hears: sounds, records and music go through the real SoundManager and sound library to the
OpenAL that Beta ships with. Its settings are then mixed by OpenAL's loopback device, which needs no sound
card, and compared sample by sample with our mixer. The sounds are noise made here."""
import math, os, random, struct, subprocess, sys, tempfile, wave, zipfile
from pathlib import Path
from client_oracle import JAR, LWJGL, OUT, ROOT, compile_oracles, run_ours
import json

# A little more than one step of a 16-bit sample, 3.1e-5. Only sums that end on the other side of a
# threshold differ that much; the rest agree to about 3e-6.
TOLERANCE = 4e-5
FRAMES = 3000
NATIVES = os.environ.get("MELON_LWJGL_NATIVES", os.path.join(os.path.dirname(LWJGL), "..", "..", "lwjgl-platform",
    "2.9.4-nightly-20150209", "lwjgl-platform-2.9.4-nightly-20150209-natives-windows.jar"))


def oracle(mode, *args, script, env, natives):
    command = ["java", "--enable-native-access=ALL-UNNAMED", f"-Dorg.lwjgl.librarypath={natives}",
               "-cp", os.pathsep.join([OUT, JAR, LWJGL]), "MixOracle", mode, *args]
    r = subprocess.run(command, input=script, capture_output=True, text=True, timeout=300, env=env)
    if r.returncode or "Exception" in r.stderr:
        sys.exit(f"FAIL: MixOracle {mode} exited with {r.returncode}\n{r.stderr[-3000:]}")
    return [json.loads(l) for l in r.stdout.splitlines() if l.startswith("{")]


def make_files(folder, rng):
    files = {}
    for kind, name, channels, rate, seconds in [
            ("sound", "low", 1, 11025, 2), ("sound", "mono", 1, 44100, 2), ("sound", "high", 1, 48000, 2),
            ("sound", "wide", 2, 44100, 2), ("sound", "short", 1, 22050, 0.02),
            ("record", "disc", 1, 44100, 3), ("record", "both", 2, 44100, 3), ("music", "song", 2, 44100, 3)]:
        path = Path(folder) / f"{name}.wav"
        data = b"".join(struct.pack("<h", rng.randint(-32768, 32767)) for _ in range(int(rate * seconds) * channels))
        with wave.open(str(path), "wb") as w:
            w.setnchannels(channels); w.setsampwidth(2); w.setframerate(rate); w.writeframes(data)
        path.with_suffix(".pcm").write_bytes(data)
        # Beta gets the same file with silence behind it, so that a short sound still plays when we look.
        padded = Path(folder) / f"{name}-padded.wav"
        with wave.open(str(padded), "wb") as w:
            w.setnchannels(channels); w.setsampwidth(2); w.setframerate(rate); w.writeframes(data + bytes(4 * rate * channels))
        files[name] = (kind, path, channels, rate, padded)
    return files


def scenes(rng, count):
    """(player, then the sound) as script lines."""
    number = lambda size: repr(round(rng.uniform(-size, size), 3))
    out = []
    for i in range(count):
        ears = [round(rng.uniform(-300, 300), 3) for _ in range(3)]
        if i % 9 == 0:
            ears = [0.0, 0.0, 0.0]
        yaw = rng.choice([0, 90, 180, 270, round(rng.uniform(-720, 720), 2)])
        reach = rng.choice([1, 4, 12])
        near = [round(e + rng.uniform(-reach, reach), 3) for e in ears]
        # Straight above, at the same place, and level with the ears.
        near = rng.choice([near] * 5 + [ears, [ears[0], ears[1] + 3, ears[2]], [near[0], ears[1], near[2]]])
        volume, pitch = rng.choice(["1.0", "0.3", "2.5", repr(round(rng.random(), 3))]), rng.choice(["1.0", "0.2", "3.0", repr(round(rng.uniform(0.5, 2), 3))])
        place = "\t".join(map(str, near))
        sound = rng.choice(["low", "mono", "high", "wide", "short"])
        play = rng.choice([f"world\t{sound}\t{place}\t{volume}\t{pitch}"] * 5
                          + [f"interface\t{sound}\t{volume}\t{pitch}", f"disc\tdisc\t{place}", f"disc\tboth\t{place}", "song"])
        out.append(["listen\t" + "\t".join(map(str, ears)) + f"\t{yaw}", play])
    return out


def crowd(rng, count):
    """Many sounds at once, records and music that replace each other, and volume changes."""
    out, started = [], 0
    for _ in range(count):
        for _ in range(rng.randint(1, 8)):
            if rng.random() < 0.8:
                started += 1
                volume = rng.choice(["1.0", "0.5", "1.0", "0.2", "4.0", "0.0"])
                started -= volume == "0.0"
                out.append(f"world\tlong\t{rng.uniform(-9, 9):.3f}\t0\t0\t{volume}\t1.0" if rng.random() < 0.8 else f"interface\tlong\t{volume}\t1.0")
            else:
                out.append(rng.choice(["song", "song", "disc\tdisc\t1\t2\t3", "disc\tdisc\t9\t9\t9", "disc\t-\t0\t0\t0", "volumes\t0.0\t0.8",
                                       "volumes\t0.7\t0.8", "volumes\t0.7\t0.8", "end\tstreaming", "end\tBgMusic"]))
        for _ in range(rng.randint(0, 5)):
            out.append(f"end\tsound_{max(1, started - rng.randrange(40)) % 256}")
        out.append("playing")
    return out


compile_oracles()
rng = random.Random(2009)
with tempfile.TemporaryDirectory(dir=OUT) as folder:
    natives = os.path.join(folder, "natives")
    zipfile.ZipFile(NATIVES).extractall(natives)
    # Only the file writer is allowed, so no sound card is opened and nothing is heard.
    Path(folder, "soft.ini").write_text(f"[wave]\nfile = {folder}\\unused.wav\n")
    env = {**os.environ, "ALSOFT_DRIVERS": "wave", "ALSOFT_CONF": os.path.join(folder, "soft.ini")}
    files = make_files(folder, rng)
    register = [f"{kind}\t{name}.wav\t{path}" for name, (kind, path, *_) in files.items()]
    padded = [f"{kind}\t{name}.wav\t{path}" for name, (kind, *_, path) in files.items()]
    plan = scenes(rng, 400)
    settings = oracle("calls", script="\n".join(padded + ["volumes\t0.7\t0.8"] + [l for s in plan for l in ["stop", *s, "show"]]) + "\n",
                      env=env, natives=natives)
    render, ours, played = [], register + ["volumes\t0.7\t0.8"], []
    problems = []
    for i, (scene, state) in enumerate(zip(plan, settings)):
        rate = rng.choice([44100, 48000])
        if len(state["sources"]) != 1:
            problems.append(f"#{i} {scene}: OpenAL plays {len(state['sources'])} sources")
            continue
        s = state["sources"][0]
        if s["rolloff"] != [0] or s["relative"] or s["looping"] or s["velocity"] != [0, 0, 0]:
            problems.append(f"#{i} {scene}: a setting this harness does not expect: {s}")
        _, path, channels, source_rate, _ = files[Path(s["file"]).stem]
        raw = Path(folder, f"{i}.raw")
        numbers = s["gain"] + s["pitch"] + s["pos"] + s["rolloff"] + [0] + state["ears"] + state["facing"] + state["master"]
        render.append("\t".join(map(str, [rate, FRAMES, raw, channels, source_rate, path.with_suffix(".pcm"), *numbers])))
        ours += ["stop", *scene, f"check\t{rate}\t{FRAMES}\t{raw}"]
        played.append((i, scene, rate))
    oracle("render", os.path.join(natives, "OpenAL64.dll"), script="\n".join(render) + "\n", env=env, natives=natives)
    results = run_ours(script="\n".join(ours) + "\n", example="mix_probe")

    # Nothing may end by itself here, however slow the machine is.
    hush = Path(folder, "long.wav")
    with wave.open(str(hush), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(8000); w.writeframes(bytes(8000 * 2 * 240))
    script = [f"{k}\t{n}.wav\t{hush}" for k, n in [("sound", "long"), ("record", "disc"), ("music", "song")]] + ["volumes\t0.7\t0.8"]
    script += crowd(rng, 250)
    theirs = oracle("calls", script="\n".join(script) + "\n", env=env, natives=natives)
    mine = run_ours(script="\n".join(script[:3] + ["stop"] + script[3:]) + "\n", example="mix_probe")

bad = [(p, r) for p, r in zip(played, results) if not r["same_length"] or r["off"] > TOLERANCE]
silent = sum(r["loudest"] == 0 for r in results)
if len(settings) != len(plan) or len(results) != len(played):
    problems.append(f"result count: {len(plan)} scenes, {len(settings)} settings, {len(results)} of {len(played)} mixes")
wrong = [i for i, (a, b) in enumerate(zip(theirs, mine)) if a != b]
if len(theirs) != 250 or len(mine) != 250:
    problems.append(f"crowd: {len(theirs)} and {len(mine)} of 250 answers")
failed = bool(wrong or bad or problems or silent > len(results) // 2)
print(f"{'FAILED' if failed else 'all equal'}, {len(results)} mixes of {FRAMES} stereo frames compared with OpenAL")
print(f"{'FAIL' if bad else 'ok  '} mixes: {len(results) - len(bad)}/{len(results)} within {TOLERANCE}, {silent} of them silent, "
      f"largest difference {max(r['off'] for r in results):.1e}")
print(f"{'FAIL' if wrong else 'ok  '} which sources play in a crowd: {len(theirs) - len(wrong)}/{len(theirs)} equal")
for i in wrong[:3]:
    print(f"     #{i}\n       jar  {theirs[i]['playing']}\n       ours {mine[i]['playing']}")
for p in problems[:5] + [f"#{p} {r}" for p, r in bad[:8]]:
    print("    ", p)
sys.exit(failed)
