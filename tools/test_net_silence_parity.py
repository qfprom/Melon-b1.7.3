"""Harness: a server that stops talking. When and with which words does Beta's connection end, and when does ours?
Also how many waiting packets one tick handles.

Both sides use real sockets and the real clock, so a run takes about 45 seconds the first time; Beta's answer is kept.
Exit 0 when everything matches. Usage: python tools/test_net_silence_parity.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from oracle_lib import run_oracle, run_probe

# Seconds at which a packet arrives.
CASES = ["-", "0", "5", "2,4,6,8", "10,12", "burst350", "burst101", "burst102"]
SLACK = 1.0
beta = [json.loads(l) for l in run_oracle("SilenceOracle", "\n".join(CASES) + "\n")]
ours = [json.loads(l) for l in run_probe("silence_probe", CASES)]
bad = 0
for case, b, o in zip(CASES, beta, ours, strict=True):
    if "ticks" in b:
        same = b == o
    else:
        same = b["why"] == o["why"] and None not in (b["seconds"], o["seconds"]) and abs(b["seconds"] - o["seconds"]) < SLACK
    bad += not same
    print(f"{'ok  ' if same else 'FAIL'} {case}: beta {b}, melon {o}")
print(f"silence: {len(CASES) - bad}/{len(CASES)} connections alike")
sys.exit(1 if bad else 0)
