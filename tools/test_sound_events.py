"""Harness: the table of all sounds, against the jar and against our sources.

tools/sound_events.tsv lists every place in the jar that starts a sound, a record or a numbered effect, with name,
volume, pitch, position and trigger, and the place in our code that does the same. This checks that

- the table has exactly the places that tools/oracle/trace/SoundTrace.java finds in the jar,
- each emitter it names is still in our sources (`file|text in it`), and
- which places are never reached here is stated openly: they are printed.

Whether the values are right is up to the harness named in the last column. "reading only" means none runs it.

    python tools/test_sound_events.py
"""
import os, subprocess, sys
from oracle_lib import JAR, ROOT

OUT = os.path.join(ROOT, ".local", "oracle-trace-classes")


def places():
    os.makedirs(OUT, exist_ok=True)
    subprocess.run(["javac", "-nowarn", "-d", OUT, os.path.join(ROOT, "tools/oracle/trace/SoundTrace.java")], check=True, timeout=120)
    run = subprocess.run(["java", "-Xmx200m", "-cp", OUT, "trace.SoundTrace", JAR], check=True, capture_output=True, text=True, timeout=120)
    return [l.split("\t")[0] for l in run.stdout.splitlines()]


def main():
    lines = [l for l in open(os.path.join(ROOT, "tools/sound_events.tsv"), encoding="utf-8").read().splitlines() if not l.startswith("#")]
    names, *rows = [l.split("\t") for l in lines]
    table = [dict(zip(names, r)) for r in rows if len(r) == len(names)]
    wrong = [f"wrong number of columns: {r[0]}" for r in rows if len(r) != len(names)]
    want, have = places(), [r["place"] for r in table]
    wrong += [f"not in the table: {p}" for p in want if p not in have] + [f"not in the jar: {p}" for p in have if p not in want]
    wrong += [f"twice in the table: {p}" for p in {p for p in have if have.count(p) > 1}]
    for r in table:
        if r["ours"] in ("never", "missing"):
            continue
        file, text = r["ours"].split("|", 1)
        path = os.path.join(ROOT, "crates", file)
        if not os.path.exists(path) or text not in open(path, encoding="utf-8").read():
            wrong.append(f"{r['place']}: no `{text}` in {file}")
    missing = [r for r in table if r["ours"] == "missing"]
    for r in missing:
        print(f"nothing emits {r['sound']} ({r['trigger']})")
    unproven = [r["place"] for r in table if r["harness"] == "reading only"]
    for w in wrong:
        print("FAIL", w)
    print(f"sound events: {len(want)} places in the jar, {len(table)} in the table, {len(missing)} missing here, "
          f"{sum(r['ours'] == 'never' for r in table)} that Beta itself never reaches, {len(unproven)} that no harness runs: {', '.join(unproven)}")
    sys.exit(bool(wrong or missing))


if __name__ == "__main__":
    main()
