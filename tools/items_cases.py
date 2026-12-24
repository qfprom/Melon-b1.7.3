"""Case generators and the shared runner for the item harnesses (`ItemsOracle.java` vs `items_probe.rs`)."""
import json, os, random, sys
sys.path.insert(0, os.path.dirname(__file__))
from oracle_lib import run_oracle, run_probe

ITEMS = [i for i in range(1, 360) if i not in (34, 36) and not 96 < i < 256] + [2256, 2257]
BLOCKS = [i for i in range(1, 97)]
MAX_DAMAGE = {r["id"]: r["maxDamage"] for r in map(json.loads, run_oracle("ItemTableOracle"))}
MAX_STACK = {r["id"]: r["maxStack"] for r in map(json.loads, run_oracle("ItemTableOracle"))}
SUBTYPES = {6, 17, 18, 35, 44, 263, 351}

def stack(rng, item, damage=None):
    if damage is None:
        damage = rng.randrange(4 if item in (6, 17, 18, 44) else 2 if item == 263 else 16) if item in SUBTYPES else 0
        if MAX_DAMAGE[item] and rng.random() < 0.5:
            damage = rng.choice((1, MAX_DAMAGE[item] - 1, MAX_DAMAGE[item], rng.randint(1, MAX_DAMAGE[item])))
    limit = MAX_STACK[item]
    return f"{item}:{rng.choice((1, 1, 2, limit, rng.randint(1, limit))) if limit > 1 else 1}:{damage}"

def compare(name, cases, detail, minimum, facts=False, normalize=None):
    """Run the cases on both sides, print the result line and exit with the verdict.
    `detail` turns the counts into words; `facts` passes the oracle's "facts" on to the probe;
    `normalize(case, answer)` hides a documented difference from both sides."""
    text = "\n".join(cases) + "\n"
    beta = [json.loads(l) for l in run_oracle("ItemsOracle", text)]
    if facts:
        extra = [json.dumps(b.pop("facts")).replace(" ", "") if isinstance(b, dict) and "facts" in b else "" for b in beta]
        text = "\n".join(f"{c} {e}" for c, e in zip(cases, extra)) + "\n"
    ours = [json.loads(l) for l in run_probe("items_probe", [], text)]
    if normalize:
        beta, ours = ([normalize(c, a) for c, a in zip(cases, side)] for side in (beta, ours))
    bad = []
    if not len(cases) == len(beta) == len(ours):
        bad.append(f"{len(cases)} cases, jar answered {len(beta)}, melon {len(ours)}")
    for case, b, o in zip(cases, beta, ours):
        if b == o:
            continue
        if isinstance(b, list) and isinstance(o, list) and len(b) == len(o):
            at = next(i for i in range(len(b)) if b[i] != o[i])
            bad.append(f"{case[:600]}\n    step {at}:\n    beta  {json.dumps(b[at])[:900]}\n    melon {json.dumps(o[at])[:900]}")
        else:
            bad.append(f"{case[:400]}\n    beta  {json.dumps(b)[:900]}\n    melon {json.dumps(o)[:900]}")
    print(f"{name}: {len(cases)} cases ({detail}), {len(bad)} mismatches")
    for line in bad[:6]:
        print("  " + line)
    sys.exit(1 if bad or len(beta) < minimum else 0)
