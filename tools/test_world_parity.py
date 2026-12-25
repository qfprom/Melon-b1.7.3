"""Harness: the Beta 1.7.3 world itself vs Melon's, on made-up terrain with real rules.

Runs the jar's World class and ours through the same script and compares every checkpoint: light in
every cell and heights after fuzzed edits (settled or not, across chunk borders), callback order,
scheduled tick order, random tick positions, the full world tick in a storm, weather timing, sky
brightness and colours by time, rays and box queries, spawn search, entity lookup order, and real
Nether chunks generated, populated and lit through the world.

Exit 0 only when every line matches. Usage: python tools/test_world_parity.py [mode ...]
To see the block calls behind a mismatch, set MELON_TRACE=1 and run one command by hand.
"""
import json, os, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, os.path.dirname(__file__))
import oracle_lib
from oracle_lib import ROOT, run_oracle

S = oracle_lib.SEED * 1000
MORE = range(oracle_lib.SCALE)
COMMANDS = (
    ["tables"]
    + [f"light {seed + S + 100 * k} 0 12" for k in MORE for seed in range(1, 9)]          # overworld
    + [f"light {seed + S + 100 * k} -1 9" for k in MORE for seed in (11, 12)]             # no sky
    + [f"ticks {seed + S + 100 * k} {count} 60" for k in MORE for seed, count in ((21, 400), (22, 2000), (23, 6000), (24, 9000))]
    + [f"play {seed + S + 100 * k} 0 1500" for k in MORE for seed in (31, 32, 33)] + [f"play {34 + S} -1 600"]
    + [f"weather {41 + S} 0 600000", f"weather {42 + S} 0 600000", f"weather {43 + S} -1 20000"]
    + ["sky 0", "sky -1", "sky 1"]
    + [f"trace {seed + S + 100 * k} 20000" for k in MORE for seed in (51, 52)]
    + [f"spawn {seed + S + 100 * k}" for k in MORE for seed in (61, 62, 63)]
    + [f"entities {seed + S + 100 * k} 200" for k in MORE for seed in (71, 72)]
    + [f"nether {seed + S} {size}" for seed, size in ((81, 5), (82, 5), (83, 6))]          # odd seeds use worker threads
)

def ours(command):
    r = subprocess.run(["cargo", "run", "-q", "--release", "-p", "melon-core", "--example", "world_probe"],
                       cwd=ROOT, input=command + "\n", capture_output=True, text=True, timeout=600)
    if r.returncode != 0:
        raise RuntimeError(f"probe failed on '{command}': {r.stderr[-800:]}")
    return [l for l in r.stdout.splitlines() if l.startswith("{")]

def compare(command):
    """Return (checkpoints compared, description of the first difference or None)."""
    try:
        beta, melon = run_oracle("WorldOracle", command + "\n"), ours(command)
    except subprocess.CalledProcessError as e:
        return 0, f"oracle failed: {(e.stderr or '')[-800:]}"
    except Exception as e:
        return 0, str(e)
    if not beta:
        return 0, "oracle printed nothing"
    wrong = [i for i, (b, m) in enumerate(zip(beta, melon)) if json.loads(b) != json.loads(m)]
    if wrong:
        b, m = json.loads(beta[wrong[0]]), json.loads(melon[wrong[0]])
        keys = [k for k in b if b[k] != m.get(k)]
        where = " ".join(f"{k}={v}" for k, v in list(b.items())[:1])
        return len(beta), f"{len(wrong)} of {len(beta)} differ, first at {where}: " + "; ".join(f"{k} beta={b[k][:60]} melon={m.get(k, '')[:60]}" for k in keys)
    if len(beta) != len(melon):
        return len(beta), f"beta has {len(beta)} checkpoints, melon {len(melon)}"
    return len(beta), None

def main():
    wanted = sys.argv[1:]
    commands = [c for c in COMMANDS if not wanted or c.split()[0] in wanted]
    if not commands:
        sys.exit(f"no such mode: {wanted}")
    # Build each side once, before several runs share it.
    oracle_lib.compile_oracles()
    oracle_lib.compile_oracles = lambda: None
    ours("tables")
    with ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(compare, commands))
    failed = 0
    for command, (checked, problem) in zip(commands, results):
        failed += problem is not None
        print(f"{'FAIL' if problem else 'ok  '} {command:22} {checked:4} checkpoints" + (f"  {problem}" if problem else ""))
    print(f"world: {len(commands)} runs, {sum(c for c, _ in results)} checkpoints, {failed} runs failed")
    sys.exit(1 if failed else 0)

if __name__ == "__main__":
    main()
