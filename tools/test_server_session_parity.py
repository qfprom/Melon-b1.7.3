"""Harness: the game's own client code plays a session against our dedicated server.

The server binds to 127.0.0.1, stops after a fixed number of ticks and runs in step with the client. At the end the blocks that the game's client
holds must equal the blocks in the server's save. The server's inner rules have no oracle, because the client jar
holds no server classes. This checks what the client sees of them.
Exit 0 when every check passes. Usage: python tools/test_server_session_parity.py [-v] [play|zoo|gate ...]
"""
import glob, json, os, shutil, signal, subprocess, sys, tempfile, threading
from oracle_lib import JAR, OUT, ROOT, compile_oracles

TICKS = 8000
# Seconds for one script. An idle machine needs less than one minute.
LIMIT = 500
# Only for class loading: the game's classes name LWJGL types. Nothing opens a window.
LIBRARIES = JAR.replace("\\", "/").split("/com/mojang/")[0]
LWJGL = sorted(glob.glob(LIBRARIES + "/org/lwjgl/lwjgl/lwjgl*/2.*/*.jar"))


def world_tool(command, folder):
    exe = os.path.join(ROOT, "target", "debug", "examples", "session_world")
    return subprocess.run([exe, command, folder], capture_output=True, text=True, timeout=120, check=True).stdout


def compare_entities(seen, saved):
    """Every entity that the client sees must lie in the save close to that place, one for one, the closest pairs first."""
    saved = [(n, [float(v) for v in p]) for n, *p in (line.split() for line in saved.splitlines())]
    pairs = []
    for a, (name, x, y, z) in enumerate(seen):
        for b, (other, at) in enumerate(saved):
            # Clients put some entities at their middle and the save lists the bottom. They also show where an entity was
            # up to six ticks ago, in which it can walk more than a block and fall further.
            # The game's client rolls the size of a slime anew and lifts the big ones out of walls that they do not touch
            # on the server. It also lets squids drift on by themselves. So the height of these two says nothing.
            flat, high = abs(at[0] - x) + abs(at[2] - z), abs(at[1] - y)
            if other == name and flat < 1.5 and (name in ("Slime", "Squid") or high < 2.5):
                pairs.append((flat + high, a, b))
    left, right = set(range(len(seen))), set(range(len(saved)))
    for _, a, b in sorted(pairs):
        if a in left and b in right:
            left.remove(a)
            right.remove(b)
    return [[*seen[a], "left in the save:", *(saved[b][1] for b in right if saved[b][0] == seen[a][0])] for a in left]


def light_differences(chunk, client, save):
    """Cells of a chunk with different light, from two half-byte arrays in hex."""
    cx, cz = map(int, chunk.split(","))
    for n in range(0, len(client), 2):
        # In hex the high half, which is the upper cell, comes first.
        for up in (0, 1):
            seen, saved = client[n + 1 - up], save[n + 1 - up]
            if seen != saved:
                yield cx * 16 + (n >> 11), (n & 127) + up, cz * 16 + (n >> 7 & 15), int(seen, 16), int(saved, 16)


def play(script, world, properties, lists, verbose):
    """Run one script of the oracle against a fresh server. Returns the checks."""
    folder = tempfile.mkdtemp(prefix="melon_session_")
    with open(os.path.join(folder, "server.properties"), "w") as f:
        f.write(f"server-ip=127.0.0.1\nserver-port=0\nonline-mode=false\nview-distance=3\nspawn-protection=0\n{properties}")
    for name, text in lists.items():
        with open(os.path.join(folder, name), "w") as f:
            f.write(text)
    world_tool(world, os.path.join(folder, "world"))
    server = subprocess.Popen([os.path.join(ROOT, "target", "debug", "examples", "lockstep_server"), folder, str(TICKS)],
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8")
    log = []
    threading.Thread(target=lambda: log.extend(line.rstrip() for line in server.stderr), daemon=True).start()
    checks, found, done, java_error = [], {}, False, ""
    try:
        port, control = server.stdout.readline().split()
        try:
            java = subprocess.run(["java", "-cp", os.pathsep.join([JAR, OUT] + LWJGL), "SessionOracle", port, script, control],
                                  capture_output=True, text=True, timeout=LIMIT)
            output, java_error = java.stdout, java.stderr
        except subprocess.TimeoutExpired as e:
            output, java_error = (e.stdout or b"").decode(errors="replace"), "the client did not finish in time"
        for line in output.splitlines():
            entry = json.loads(line)
            if "check" in entry:
                checks.append(entry)
            elif "done" in entry:
                done = True
            elif entry.get("hashes") != "start":
                found.update(entry)
        try:
            code = server.wait(20)
        except subprocess.TimeoutExpired:
            code = "still running"
        checks.append({"check": "script ran to its end", "ok": done, "detail": java_error[-300:]})
        checks.append({"check": "server stopped by command", "ok": code == 0, "detail": code})
        saved = os.path.join(folder, "world")
        if "chunks" in found:
            ours = {c: h for c, *h in (line.split() for line in world_tool("hash", saved).splitlines())}
            theirs = {c: h.split() for c, h in found["chunks"].items()}
            wrong = [c for c in theirs if c not in ours or ours[c][:2] != theirs[c][:2]]
            checks.append({"check": "client and save hold the same blocks", "ok": len(theirs) >= 25 and not wrong,
                           "detail": f"{len(theirs)} chunks, different: {wrong}"})
            for name, part in ("sky light", 2), ("block light", 3):
                cells = [cell for c in theirs if c in ours for cell in light_differences(c, theirs[c][part], ours[c][part])]
                checks.append({"check": f"client and save hold the same {name}", "ok": not cells,
                               "detail": f"{len(cells)} cells (x, y, z, client, save): {cells[:40]}"})
        if "map" in found:
            colors = world_tool("map", saved).split()
            checks.append({"check": "client and save hold the same map", "ok": int(colors[0]) == found["map"] and int(colors[1]) > 500,
                           "detail": f"{found['map']} / {colors}"})
        if "entities" in found:
            lost = compare_entities(found["entities"], world_tool("entities", saved))
            checks.append({"check": "client and save hold the same entities", "ok": len(found["entities"]) >= 12 and not lost,
                           "detail": f"{len(found['entities'])} entities, not in the save: {lost}"})
    finally:
        if server.poll() is None:
            server.kill()
        server.wait()
        shutil.rmtree(folder, ignore_errors=True)
    bad = [c for c in checks if not c["ok"]]
    print(f"session {script}: {len(checks)} checks, {len(bad)} failed", flush=True)
    for c in checks if verbose else bad:
        print(f"  {'ok ' if c['ok'] else 'BAD'} {c['check']}: {str(c['detail'])[:1500]}")
    if verbose or bad:
        print("\n".join(log[-60:]))
        print(java_error[-3000:])
    return bad


SESSIONS = {
    # Monsters would wake whoever sleeps in the open.
    "play": ("make", "save-interval=200\nspawn-monsters=false\n", {"ops.txt": "alice\n", "banned-players.txt": "eve\n"}),
    "zoo": ("zoo", "save-interval=6000\n", {"ops.txt": "alice\n"}),
    "gate": ("storm", "spawn-monsters=false\nwhite-list=true\n", {"ops.txt": "alice\n", "white-list.txt": "bob\ncarol\n"}),
}


def program():
    """The server program itself: it saves and stops on the command and on Ctrl+C (Ctrl+Break, which can go to one program)."""
    failed = 0
    for way in ("command", "interrupt"):
        folder = tempfile.mkdtemp(prefix="melon_session_")
        try:
            with open(os.path.join(folder, "server.properties"), "w") as f:
                f.write("server-ip=127.0.0.1\nserver-port=0\nonline-mode=false\n")
            server = subprocess.Popen([os.path.join(ROOT, "target", "debug", "melon-server"), "--dir", folder, "--ticks", "6000"],
                                      stdin=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8",
                                      creationflags=getattr(subprocess, "CREATE_NEW_PROCESS_GROUP", 0))
            log = ""
            while "Listening on 127.0.0.1" not in log and (line := server.stderr.readline()):
                log += line
            if way == "interrupt":
                server.send_signal(getattr(signal, "CTRL_BREAK_EVENT", signal.SIGINT))
            try:
                log += server.communicate("stop\n" if way == "command" else None, timeout=LIMIT)[1]
            except subprocess.TimeoutExpired:
                server.kill()
                log += server.communicate()[1]
            saved = os.path.exists(os.path.join(folder, "world", "level.dat"))
            if server.returncode != 0 or "Listening on" not in log or "Stopped" not in log or not saved:
                failed += 1
                print(f"  BAD stop by {way}: exit {server.returncode}, saved {saved}: {log[-500:]}")
        finally:
            shutil.rmtree(folder, ignore_errors=True)
    print(f"server program: 2 checks, {failed} failed", flush=True)
    return not failed


def main():
    verbose = "-v" in sys.argv
    wanted = [a for a in sys.argv[1:] if a != "-v"] or list(SESSIONS)
    compile_oracles()
    subprocess.run(["cargo", "build", "-q", "-p", "melon-server", "--bins", "--examples"], cwd=ROOT, check=True,
                   timeout=900, stderr=subprocess.DEVNULL)
    bad = [c for script in wanted for c in play(script, *SESSIONS[script], verbose)]
    works = program()
    return 1 if bad or not works else 0


if __name__ == "__main__":
    sys.exit(main())
