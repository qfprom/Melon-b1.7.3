"""Harness: the game's own client code plays a session against our dedicated server.

The server binds to 127.0.0.1 and stops after a fixed number of ticks. At the end the blocks that the game's client
holds must equal the blocks in the server's save. The server's inner rules have no oracle, because the client jar
holds no server classes. This checks what the client sees of them.
Exit 0 when every check passes. Usage: python tools/test_session_parity.py [-v]
"""
import glob, json, os, shutil, socket, subprocess, sys, tempfile, threading
from oracle_lib import JAR, OUT, ROOT, compile_oracles

TICKS = 6000
# Only for class loading: the game's classes name LWJGL types. Nothing opens a window.
LIBRARIES = JAR.replace("\\", "/").split("/com/mojang/")[0]
LWJGL = sorted(glob.glob(LIBRARIES + "/org/lwjgl/lwjgl/lwjgl*/2.*/*.jar"))


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def world_tool(command, folder):
    exe = os.path.join(ROOT, "target", "debug", "examples", "session_world")
    return subprocess.run([exe, command, folder], capture_output=True, text=True, timeout=120, check=True).stdout


def main():
    verbose = "-v" in sys.argv
    compile_oracles()
    subprocess.run(["cargo", "build", "-q", "-p", "melon-server", "--bins", "--examples"], cwd=ROOT, check=True,
                   timeout=900, stderr=subprocess.DEVNULL)
    folder = tempfile.mkdtemp(prefix="melon_session_")
    port = free_port()
    with open(os.path.join(folder, "server.properties"), "w") as f:
        f.write(f"server-ip=127.0.0.1\nserver-port={port}\nonline-mode=false\nview-distance=3\nspawn-protection=0\n"
                "save-interval=200\nspawn-monsters=false\n")
    for name, text in (("ops.txt", "alice\n"), ("banned-players.txt", "eve\n")):
        with open(os.path.join(folder, name), "w") as f:
            f.write(text)
    world_tool("make", os.path.join(folder, "world"))
    server = subprocess.Popen([os.path.join(ROOT, "target", "debug", "melon-server"), "--dir", folder, "--ticks", str(TICKS)],
                              stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    log, ready = [], threading.Event()

    def read():
        for line in server.stderr:
            log.append(line.rstrip())
            if "Listening on" in line:
                ready.set()
        ready.set()

    threading.Thread(target=read, daemon=True).start()
    checks, hashes, done, java_error = [], {}, False, ""
    try:
        ready.wait(30)
        try:
            java = subprocess.run(["java", "-cp", os.pathsep.join([JAR, OUT] + LWJGL), "SessionOracle", str(port)], capture_output=True,
                                  text=True, timeout=TICKS // 20 + 30)
            output, java_error = java.stdout, java.stderr
        except subprocess.TimeoutExpired as e:
            output, java_error = (e.stdout or b"").decode(errors="replace"), "the client did not finish in time"
        for line in output.splitlines():
            entry = json.loads(line)
            if "check" in entry:
                checks.append(entry)
            elif "hashes" in entry:
                hashes[entry["hashes"]] = entry["chunks"]
            else:
                done = True
        try:
            code = server.wait(20)
        except subprocess.TimeoutExpired:
            code = "still running"
        checks.append({"check": "script ran to its end", "ok": done, "detail": java_error[-300:]})
        checks.append({"check": "server stopped by command", "ok": code == 0, "detail": code})
        saved = dict(l.split(" ", 1) for l in world_tool("hash", os.path.join(folder, "world")).splitlines())
        last = hashes.get("end", {})
        wrong = [c for c, h in last.items() if saved.get(c) != h]
        checks.append({"check": "client and save hold the same blocks", "ok": len(last) >= 25 and not wrong,
                       "detail": f"{len(last)} chunks, different: {wrong}"})
    finally:
        if server.poll() is None:
            server.kill()
        server.wait()
        shutil.rmtree(folder, ignore_errors=True)
    bad = [c for c in checks if not c["ok"]]
    print(f"session: {len(checks)} checks, {len(bad)} failed")
    for c in checks if verbose else bad:
        print(f"  {'ok ' if c['ok'] else 'BAD'} {c['check']}: {str(c['detail'])[:500]}")
    if verbose:
        print("\n".join(log[-60:]))
        print(java_error[-3000:])
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
