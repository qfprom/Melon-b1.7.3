"""Run every tools/**/test_*_parity.py harness and print one line per harness.

Usage: python tools/parity.py [-j N] [--timeout SECONDS] [-v] [--list] [name ...]

Exit code: 0 only if every selected harness is PASS, 1 if any is not, 2 for bad arguments.
Statuses:
  PASS  exit code 0, printed a result, and nothing below applies
  FAIL  nonzero exit code, or exit code 0 with no output
  TODO  the harness prints TODO or known-stuck, or its docstring says TODO: it does not check
        everything it is named for. Counts as a failure.
  TIME  ran longer than --timeout. Counts as a failure.
New harnesses are found by file name, so there is no list to maintain.
"""
import argparse, ast, glob, os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
INCOMPLETE = re.compile(r"\bTODO\b|KNOWN[-_ ]STUCK", re.I)


def discover():
    found = {}
    for path in sorted(glob.glob(os.path.join(HERE, "**", "test_*_parity.py"), recursive=True)):
        found[os.path.basename(path)[len("test_"):-len("_parity.py")]] = path
    return found


def docstring(path):
    try:
        with open(path, encoding="utf-8-sig") as f:
            return ast.get_docstring(ast.parse(f.read())) or ""
    except (SyntaxError, UnicodeDecodeError):
        return ""


def kill_tree(proc):
    # Harnesses start java and cargo; killing only the Python parent leaves those running.
    if os.name == "nt":
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(proc.pid)], capture_output=True)
    else:
        proc.kill()


def run(path, timeout):
    """Return (status, output)."""
    proc = subprocess.Popen([sys.executable, path], cwd=ROOT, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
    try:
        out = proc.communicate(timeout=timeout)[0].strip()
    except subprocess.TimeoutExpired:
        kill_tree(proc)
        out = proc.communicate()[0].strip()
        return "TIME", f"no result after {timeout}s\n{out}"
    if proc.returncode != 0:
        return "FAIL", out or f"exit code {proc.returncode}, no output"
    if not out:
        return "FAIL", "exit code 0 but printed no result"
    if INCOMPLETE.search(out):
        return "TODO", out
    if INCOMPLETE.search(docstring(path)):
        return "TODO", out.splitlines()[0] + "  [docstring declares a TODO]\n" + out
    return "PASS", out


def summary_line(status, out):
    lines = out.splitlines()
    # A crashed harness ends with the exception, not with a summary.
    if status == "FAIL" and any(l.startswith("Traceback") for l in lines):
        return lines[-1]
    return lines[0]


def main():
    ap = argparse.ArgumentParser(description="Run the parity harnesses.")
    ap.add_argument("names", nargs="*", help="harness names, for example: worldgen recipes")
    ap.add_argument("-j", "--jobs", type=int, default=max(1, min(8, (os.cpu_count() or 2) // 2)))
    ap.add_argument("--timeout", type=float, default=900, help="seconds per harness (default 900)")
    ap.add_argument("-v", "--verbose", action="store_true", help="print full output of harnesses that are not PASS")
    ap.add_argument("--list", action="store_true", help="list harness names and exit")
    args = ap.parse_args()

    found = discover()
    if args.list:
        print("\n".join(found))
        return 0
    unknown = [n for n in args.names if n not in found]
    if unknown:
        print(f"unknown harness: {', '.join(unknown)} (known: {', '.join(found)})", file=sys.stderr)
        return 2
    names = args.names or list(found)
    if not names:
        print("no harnesses found", file=sys.stderr)
        return 2
    if args.jobs < 1:
        ap.error("--jobs must be at least 1")

    counts = {}
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        jobs = [(n, pool.submit(run, found[n], args.timeout)) for n in names]
        for name, job in jobs:
            status, out = job.result()
            counts[status] = counts.get(status, 0) + 1
            print(f"{status:4s}  {name:20s} {summary_line(status, out)}", flush=True)
            if args.verbose and status != "PASS":
                print("\n".join("      " + l for l in out.splitlines()), flush=True)
    passed = counts.get("PASS", 0)
    rest = ", ".join(f"{n} {s}" for s, n in sorted(counts.items()) if s != "PASS")
    print(f"{passed}/{len(names)} PASS" + (f" ({rest})" if rest else ""))
    return 0 if passed == len(names) else 1


if __name__ == "__main__":
    sys.exit(main())
