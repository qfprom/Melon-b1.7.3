"""20 TPS timer: ticks per frame and partial ticks of the real Timer class on a scripted clock."""
import random
from client_oracle import Report, compile_oracles, run_jar, run_ours

rng = random.Random(20)
lines = []
for _ in range(200):
    wall, mono = rng.randrange(10 ** 12, 2 * 10 ** 12), rng.randrange(10 ** 15)
    drift = rng.choice([1.0, 1.0, 0.98, 1.05])
    frame = rng.choice([4, 16, 33, 60, 400, 900])
    lines.append(f"start {wall} {mono}")
    exact = float(wall)
    for _ in range(250):
        ms = rng.random() * 2 * frame
        event = rng.random()
        if event < 0.01:
            ms = rng.choice([999, 1000, 1001, 5000])
        exact += ms * drift
        if event > 0.995:
            exact += rng.choice([-3600000, -5, 3600000])  # someone sets the clock
        mono += int(ms * 1e6)
        lines.append(f"frame {int(exact)} {mono}")
compile_oracles()
text = "\n".join(lines) + "\n"
frames = [l for l in lines if l.startswith("frame")]
report = Report()
report.compare("ticks and partial per frame", run_jar("ShellOracle", "timer", script=text), run_ours("timer", script=text), lambda i: frames[i])
report.finish()
