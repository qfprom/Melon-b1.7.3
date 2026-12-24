"""Harness: the time zone's offset at any date, against Java's, which Beta uses for the dates in the world list.

The GUI harness runs in UTC, where a wrong offset cannot show. This one uses the time zone of this PC and one moment
every nine hours from 2007 to 2030, so it crosses each change to and from summer time. Exit 0 only when all match.

Usage: python tools/test_local_time_parity.py
"""
import os, subprocess, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from oracle_lib import ROOT

FIRST, LAST, STEP = 1_167_609_600_000, 1_893_456_000_000, 9 * 3_600_000 + 60_123
JAVA = """public class Offsets {
    public static void main(String[] a) {
        java.util.TimeZone zone = java.util.TimeZone.getDefault();
        System.out.println(zone.getID() + " " + zone.useDaylightTime());
        StringBuilder out = new StringBuilder();
        for (long t = Long.parseLong(a[0]); t < Long.parseLong(a[1]); t += Long.parseLong(a[2])) out.append(zone.getOffset(t)).append('\\n');
        System.out.print(out);
    }
}
"""


def main():
    with tempfile.TemporaryDirectory() as folder:
        source = os.path.join(folder, "Offsets.java")
        with open(source, "w") as f:
            f.write(JAVA)
        java = subprocess.run(["java", source, str(FIRST), str(LAST), str(STEP)], capture_output=True, text=True, timeout=120, check=True).stdout.splitlines()
    moments = range(FIRST, LAST, STEP)
    run = subprocess.run(["cargo", "run", "--release", "-q", "-p", "melon-client", "--example", "local_time_probe"], cwd=ROOT, input="\n".join(map(str, moments)),
                         capture_output=True, text=True, timeout=1800)
    if run.returncode:
        raise SystemExit("probe failed:\n" + run.stderr[-600:])
    ours, beta = run.stdout.split(), java[1:]
    wrong = [(t, b, o) for t, b, o in zip(moments, beta, ours) if b != o]
    for t, b, o in wrong[:5]:
        print(f"FAIL {t}: Java {b}, ours {o}")
    print(f"offsets in {java[0].split()[0]} (summer time: {java[0].split()[1]}): {len(beta) - len(wrong)}/{len(beta)} equal")
    sys.exit(1 if wrong or not len(ours) == len(beta) == len(moments) else 0)


if __name__ == "__main__":
    main()
