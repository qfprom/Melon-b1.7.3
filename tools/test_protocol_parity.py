"""Harness: every protocol 14 packet, Beta 1.7.3 classes against melon-core, in both directions.

packet cases: the game writes random fields. We must read the same values, use the same number of bytes, estimate
              the same size, and write the same bytes. The game reads those bytes back, so both directions are covered.
raw cases:    damaged bytes. We must accept and reject the same input and read the same values.

Exit 0 when everything matches. Usage: python tools/test_protocol_parity.py [seed] [cases] [damaged]
"""
import collections, json, sys
from oracle_lib import SCALE, SEED, run_oracle, run_probe


def main():
    seed, cases, damaged = (sys.argv[1:] + [str(1 + SEED), str(60 * SCALE), str(60 * SCALE)][len(sys.argv) - 1:])[:3]
    beta = [json.loads(l) for l in run_oracle("ProtocolOracle", f"{seed} {cases} {damaged}\n")]
    registry, beta = beta[0], beta[1:]
    bad = []
    if json.loads(run_probe("protocol_probe", ["registry"])[0])["ids"] != registry["ids"]:
        bad.append(("registry", "IDs or directions differ"))
    ours = [json.loads(l) for l in run_probe("protocol_probe", [], "".join(f"{b['to']} {b['hex']}\n" for b in beta))]
    if len(ours) != len(beta) or len(beta) < len(registry["ids"]) * int(cases):
        print(f"protocol: {len(beta)} cases but {len(ours)} answers")
        return 1
    verdicts = collections.Counter()
    for b, o in zip(beta, ours):
        name = f"{b['kind']} {b['id']} to {b['to']}"
        verdicts[b["kind"], b["r"]] += 1
        if b["kind"] == "packet":
            wrong = [k for k in ("r", "used", "size", "v", "hex") if b.get(k) != o.get(k)]
            if b["r"] != "ok":
                wrong.append("the game cannot read its own packet")
        elif b["r"] == "eof":
            # We refuse absurd lengths at once. The game waits for bytes that never come.
            wrong = [] if o["r"] in ("eof", "bad") else ["r"]
        else:
            wrong = [k for k in ("r", "used", "v") if b.get(k) != o.get(k)]
        if wrong:
            bad.append((name, f"{wrong} beta={[b.get(k) for k in wrong]} ours={[o.get(k) for k in wrong]} in={b['hex'][:80]}"))
    print(f"protocol: {len(beta)} cases over {len(registry['ids'])} packets, {len(bad)} mismatches")
    print("  " + ", ".join(f"{k} {r}: {n}" for (k, r), n in sorted(verdicts.items())))
    for name, text in bad[:25]:
        print(f"  {name}: {text[:600]}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
