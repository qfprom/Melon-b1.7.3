"""Mouse look, movement keys, GUI scale and key names against the real client classes."""
import random
from client_oracle import Report, compile_oracles, run_jar, run_ours

rng = random.Random(7)
compile_oracles()
report = Report()


def part(name, lines, silent=()):
    text = "\n".join(lines) + "\n"
    shown = [l for l in lines if l.split()[0] not in silent]
    report.compare(name, run_jar("ShellOracle", name, script=text), run_ours(name, script=text), lambda i: shown[i])


lines = []
for step in range(201):
    # Each sensitivity the slider can reach in steps of half a percent.
    lines.append(f"start {step / 200} {rng.randrange(2)} {rng.randrange(2)}")
    for _ in range(60):
        size = rng.choice([1, 5, 40, 600])
        lines.append(f"move {rng.randint(-size, size)} {rng.randint(-size, size)}")
part("mouse", lines, {"start"})

lines = [f"{w} {h} {s}" for s in range(5) for w, h in
         [(854, 480), (1, 1), (320, 240), (639, 479), (640, 480), (1920, 1080), (3840, 2160), (1366, 768)]
         + [(rng.randrange(1, 5000), rng.randrange(1, 3000)) for _ in range(500)]]
part("scale", lines)

lines = []
for _ in range(100):
    codes = [rng.randrange(1, 30) for _ in range(10)] if rng.random() < 0.5 else [17, 30, 31, 32, 57, 42, 16, 18, 20, 33]
    lines += [f"bind {i} {c}" for i, c in enumerate(codes)] + ["reset"]
    lines += [f"key {rng.choice(codes + [rng.randrange(60)])} {rng.randrange(2)}" for _ in range(60)]
part("keys", lines, {"bind", "reset"})

jar = {r["code"]: r["name"] for r in run_jar("KeyNamesOracle", stand_ins=False)}
ours = {r["code"]: r["name"] for r in run_ours("key_names")}
report.compare("key names", [jar.get(c) for c in range(256)], [ours.get(c) for c in range(256)], lambda i: f"code {i}")
report.finish()
