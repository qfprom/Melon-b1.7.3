"""Shared helpers for the client shell harnesses (tools/test_client_*_parity.py).

The oracle side lives in tools/oracle/app: small stand-ins for LWJGL's window, mouse and keyboard, and
programs that run the real jar on top of them. Our side is the `shell_probe` example. Both read the
same script and print one JSON line per result."""
import glob, json, os, subprocess, sys
from oracle_lib import JAR, ROOT

LWJGL = os.environ.get("MELON_LWJGL_JAR", os.path.join(
    os.environ.get("APPDATA", ""), "PrismLauncher", "libraries", "org", "lwjgl", "lwjgl", "lwjgl",
    "2.9.4-nightly-20150209", "lwjgl-2.9.4-nightly-20150209.jar"))
SOURCES = os.path.join(ROOT, "tools", "oracle", "app")
OUT = os.path.join(ROOT, ".local", "oracle-app")


def _results(command, script, timeout):
    r = subprocess.run(command, cwd=ROOT, input=script, capture_output=True, text=True, timeout=timeout)
    if r.returncode != 0:
        sys.exit(f"FAIL: {' '.join(command[:1] + command[-2:])} exited with {r.returncode}\n{r.stderr[-3000:]}")
    return [json.loads(line) for line in r.stdout.splitlines() if line.startswith("{")], r


def compile_oracles():
    os.makedirs(OUT, exist_ok=True)
    files = glob.glob(os.path.join(SOURCES, "**", "*.java"), recursive=True)
    path = os.pathsep.join([SOURCES, JAR, LWJGL])
    r = subprocess.run(["javac", "-nowarn", "-cp", path, "-d", OUT] + files, capture_output=True, text=True, timeout=300)
    if r.returncode != 0:
        sys.exit("FAIL: javac\n" + r.stderr[-3000:])


def run_jar(main, *args, script="", stand_ins=True):
    """Without `stand_ins` the real LWJGL classes win over ours."""
    path = [OUT, JAR, LWJGL] if stand_ins else [LWJGL, OUT, JAR]
    results, r = _results(["java", "-cp", os.pathsep.join(path), main, *args], script, 300)
    if "Exception" in r.stderr:
        sys.exit("FAIL: the oracle printed an exception\n" + r.stderr[-3000:])
    return results


def run_ours(*args, script="", example="shell_probe"):
    command = ["cargo", "run", "-q", "--release", "-p", "melon-client", "--example", example, "--", *args]
    return _results(command, script, 900)[0]


class Report:
    def __init__(self):
        self.lines, self.failed, self.total = [], 0, 0

    def compare(self, name, jar, ours, describe=lambda i: ""):
        """Every result must be equal, and there must be as many on both sides."""
        bad = [i for i, (a, b) in enumerate(zip(jar, ours)) if a != b]
        ok = not bad and len(jar) == len(ours) and len(jar) > 0
        self.total += len(jar)
        self.failed += not ok
        self.lines.append(f"{'ok  ' if ok else 'FAIL'} {name}: {len(jar) - len(bad)}/{len(jar)} equal")
        if len(jar) != len(ours):
            self.lines.append(f"     result count differs: jar {len(jar)}, ours {len(ours)}")
        for i in bad[:5]:
            self.lines += [f"     #{i} {describe(i)}", f"       jar  {jar[i]}", f"       ours {ours[i]}"]

    def finish(self):
        verdict = f"{self.failed} FAILED parts" if self.failed else "all equal"
        print(f"{verdict}, {self.total} results compared with the jar")
        print("\n".join(self.lines))
        sys.exit(1 if self.failed else 0)
