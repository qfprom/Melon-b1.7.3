"""Run every tools/test_*_parity.py harness and print a pass/fail table.
Usage: python tools/parity.py [name ...]"""
import glob, os, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__))
names = sys.argv[1:]
fails = 0
for path in sorted(glob.glob(os.path.join(here, "test_*_parity.py"))):
    name = os.path.basename(path)[5:-10]
    if names and name not in names:
        continue
    r = subprocess.run([sys.executable, path], capture_output=True, text=True)
    first = (r.stdout.strip().splitlines() or [r.stderr.strip()[-200:]])[0]
    print(f"{'PASS' if r.returncode == 0 else 'FAIL'}  {name:20s} {first}")
    fails += r.returncode != 0
sys.exit(1 if fails else 0)
