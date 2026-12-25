"""Harness: the dates in the world list in every region, against Java's short form.

Beta leaves the form to Java. Java 8 has its own table, which later versions replaced, and the launcher runs Beta with
Java 8. So this needs one: the launcher's own, or the program that MELON_JAVA8 names. All regions that Java 8 knows are
compared, but for the two whose tags name another calendar or other digits (ja_JP_JP, th_TH_TH), which Windows never
reports. Exit 0 only when all match.

Usage: python tools/test_date_format_parity.py
"""
import os, subprocess, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from oracle_lib import ROOT

# Midnight, morning, noon, evening, one digit and two, and another century.
MOMENTS = [0, 1_236_213_000_000, 1_293_839_940_000, 1_309_521_600_000, 1_324_758_300_000, 4_102_491_600_000]
SKIPPED = {"ja_JP_JP", "th_TH_TH"}
# Java 8 still has the old names of these languages.
RENAMED = {"iw": "he", "in": "id"}
JAVA = """import java.text.*;
import java.util.*;

public class Dates {
    public static void main(String[] a) throws Exception {
        java.io.PrintStream out = new java.io.PrintStream(System.out, true, "UTF-8");
        out.println(System.getProperty("java.version"));
        TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
        for (Locale region : DateFormat.getAvailableLocales()) {
            Locale.setDefault(region);
            DateFormat form = new SimpleDateFormat();
            String name = region.getLanguage() + (region.getScript().isEmpty() ? "" : "_" + region.getScript())
                + (region.getCountry().isEmpty() ? "" : "_" + region.getCountry()) + (region.getVariant().isEmpty() ? "" : "_" + region.getVariant());
            for (String t : a) out.println(name + "\\t" + t + "\\t" + form.format(new Date(Long.parseLong(t))));
        }
    }
}
"""


def java8():
    given = os.environ.get("MELON_JAVA8") or os.path.join(os.environ.get("APPDATA", ""), "PrismLauncher/java/jre-legacy/bin/java.exe")
    if not os.path.exists(given):
        raise SystemExit("No Java 8 found. Set MELON_JAVA8 to its java program.")
    return given


def main():
    with tempfile.TemporaryDirectory() as folder:
        source = os.path.join(folder, "Dates.java")
        with open(source, "w") as f:
            f.write(JAVA)
        subprocess.run(["javac", "--release", "8", "-nowarn", source], capture_output=True, timeout=120, check=True)
        java = subprocess.run([java8(), "-cp", folder, "Dates", *map(str, MOMENTS)], capture_output=True, timeout=120, check=True).stdout.decode().splitlines()
    if not java[0].startswith("1.8."):
        raise SystemExit(f"That is Java {java[0]}, not 8.")
    cases = [(RENAMED.get(region[:2], region[:2]) + region[2:], *rest) for region, *rest in (line.split("\t") for line in java[1:]) if region not in SKIPPED]
    run = subprocess.run(["cargo", "run", "--release", "-q", "-p", "melon-client", "--example", "local_time_probe", "--", "dates"], cwd=ROOT,
                         input="\n".join(f"{region} {t}" for region, t, _ in cases).encode(), capture_output=True, timeout=1800)
    if run.returncode:
        raise SystemExit("probe failed:\n" + run.stderr.decode()[-600:])
    ours = run.stdout.decode().splitlines()
    wrong = [(region, t, beta, mine) for (region, t, beta), mine in zip(cases, ours) if beta != mine]
    for region, t, beta, mine in wrong[:10]:
        print(f"FAIL {region or '(none)'} {t}: Java {beta!a}, ours {mine!a}")
    print(f"{len({c[0] for c in cases})} regions: {len(cases) - len(wrong)}/{len(cases)} dates equal")
    sys.exit(1 if wrong or not len(ours) == len(cases) else 0)


if __name__ == "__main__":
    main()
