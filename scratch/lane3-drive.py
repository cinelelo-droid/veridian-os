#!/usr/bin/env python3
"""Lane 3 runtime driver — the pm door's spawn/exit/kill/reap session.

Owns the QEMU serial TCP channel (the MSYS `-chardev pipe` FIFOs are not
openable by native Windows QEMU, so the wire is a loopback socket):
reads the guest's UART stream into a log file and injects one command at
a time, gating each on the marker the previous one must produce — never
on wall-clock.

Session (the lane's acceptance):
  ls                      -> vfs: namespace header (shell + vfs alive)
  ps                      -> pm door LIST rows (proc table readable)
  run hello               -> spawned hello pid=N state=live / wait running
  run bye                 -> spawned bye pid=N state=live / wait exited code=0
  run bye 7               -> the RUNV+ARG multi-push leg / wait exited code=7
  run filereader          -> spawned + wait running (parks epochs-held)
  ps                      -> rows for the live programs
  kill <hello pid>        -> killed pid=N
  ps                      -> the same pid reads `kill`
"""
import re
import socket
import sys
import threading
import time

HOST = "127.0.0.1"
PORT = int(sys.argv[1])
LOG = sys.argv[2]
BOOT_TIMEOUT = float(sys.argv[3]) if len(sys.argv) > 3 else 300.0
CMD_TIMEOUT = float(sys.argv[4]) if len(sys.argv) > 4 else 90.0

lock = threading.Lock()
buf = bytearray()
done = threading.Event()


def reader(sock):
    with open(LOG, "ab", buffering=0) as out:
        while True:
            try:
                chunk = sock.recv(4096)
            except OSError:
                break
            if not chunk:
                break
            out.write(chunk)
            with lock:
                buf.extend(chunk)
    done.set()


def text():
    with lock:
        return buf.decode("utf-8", "replace")


def wait_for(needle, start, timeout):
    deadline = time.time() + timeout
    while time.time() < deadline:
        if needle in text()[start:]:
            return True
        if done.is_set():
            return False
        time.sleep(0.2)
    return False


def send(sock, cmd):
    sock.sendall((cmd + "\n").encode())
    print(f"[drive] >>> {cmd}", flush=True)


def step(sock, cmd, marker, timeout=CMD_TIMEOUT, extra=None):
    start = len(text())
    send(sock, cmd)
    ok = wait_for(marker, start, timeout)
    print(f"[drive] {'PASS' if ok else 'FAIL'} {cmd!r} -> {marker!r}", flush=True)
    if not ok:
        return False
    if extra:
        return wait_for(extra, start, timeout)
    return True


def main():
    sock = None
    for _ in range(120):
        try:
            sock = socket.create_connection((HOST, PORT), timeout=5)
            break
        except OSError:
            time.sleep(1)
    if sock is None:
        print("[drive] FAIL: no socket", flush=True)
        return 3
    sock.settimeout(None)
    threading.Thread(target=reader, args=(sock,), daemon=True).start()

    results = []
    if not wait_for("veridian> ", 0, BOOT_TIMEOUT):
        print("[drive] FAIL boot: no shell prompt", flush=True)
        results.append(("boot", False))
    else:
        print("[drive] PASS boot: shell prompt", flush=True)
        results.append(("boot", True))

        # 1. the shell's own verbs over registry/vfs
        results.append(("ls", step(sock, "ls", "vfs:")))
        # 2. the pm door's LIST (proc table + band budget)
        start = len(text())
        ok = step(sock, "ps", "processes (pm door LIST):") and wait_for(
            "  pid ", start, CMD_TIMEOUT
        )
        results.append(("ps", ok))

        # 3. spawn a program that parks: run hello
        start = len(text())
        send(sock, "run hello")
        ok = wait_for("spawned hello pid=", start, CMD_TIMEOUT)
        m = re.search(r"spawned hello pid=(\d+) state=live", text()[start:])
        hello_pid = m.group(1) if m else None
        ok = ok and hello_pid is not None
        ok = ok and wait_for(f"wait pid={hello_pid} running", start, CMD_TIMEOUT)
        print(f"[drive] {'PASS' if ok else 'FAIL'} run hello pid={hello_pid}", flush=True)
        results.append(("run-hello", ok))

        # 4. spawn + self-exit + reap: run bye (code 0)
        start = len(text())
        send(sock, "run bye")
        ok = wait_for("spawned bye pid=", start, CMD_TIMEOUT)
        ok = ok and wait_for("wait pid=", start, CMD_TIMEOUT)
        ok = ok and "exited code=0" in text()[start:]
        print(f"[drive] {'PASS' if ok else 'FAIL'} run bye -> exited code=0", flush=True)
        results.append(("run-bye-exit0", ok))

        # 5. the RUNV + staged-ARG leg (F-E2E-SVC-4's gate): run bye 7
        start = len(text())
        send(sock, "run bye 7")
        ok = wait_for("spawned bye pid=", start, CMD_TIMEOUT)
        ok = ok and wait_for("wait pid=", start, CMD_TIMEOUT)
        ok = ok and "exited code=7" in text()[start:]
        print(f"[drive] {'PASS' if ok else 'FAIL'} run bye 7 -> exited code=7", flush=True)
        results.append(("run-bye7-argv", ok))

        # 6. a second live band: run filereader parks holding its epochs
        start = len(text())
        send(sock, "run filereader")
        ok = wait_for("spawned filereader pid=", start, CMD_TIMEOUT)
        ok = ok and (wait_for("[FR] parking epochs-held", start, CMD_TIMEOUT)
                     or wait_for("wait pid=", start, CMD_TIMEOUT))
        print(f"[drive] {'PASS' if ok else 'FAIL'} run filereader (parks)", flush=True)
        results.append(("run-filereader", ok))

        # 7. ps shows the live rows
        start = len(text())
        ok = step(sock, "ps", "processes (pm door LIST):")
        ok = ok and (f"  pid {hello_pid} live hello" in text()[start:]
                     if hello_pid else False)
        print(f"[drive] {'PASS' if ok else 'FAIL'} ps row pid={hello_pid} live hello", flush=True)
        results.append(("ps-live-row", ok))

        # 8. kill -> reap
        start = len(text())
        send(sock, f"kill {hello_pid}")
        ok = wait_for(f"killed pid={hello_pid}", start, CMD_TIMEOUT)
        print(f"[drive] {'PASS' if ok else 'FAIL'} kill {hello_pid}", flush=True)
        results.append(("kill", ok))

        # 9. ps shows the killed row (the reap record)
        start = len(text())
        ok = step(sock, "ps", "processes (pm door LIST):")
        ok = ok and (f"  pid {hello_pid} kill hello" in text()[start:]
                     if hello_pid else False)
        print(f"[drive] {'PASS' if ok else 'FAIL'} ps row pid={hello_pid} kill hello", flush=True)
        results.append(("ps-killed-row", ok))

    try:
        sock.close()
    except OSError:
        pass

    with open(LOG, "a", encoding="utf-8") as f:
        f.write("\n[drive] ==== session verdict ====\n")
        for name, ok in results:
            f.write(f"[drive] {'PASS' if ok else 'FAIL'} {name}\n")
        allok = all(ok for _, ok in results) and results
        f.write(f"[drive] session={'PASS' if allok else 'FAIL'}\n")
    print(f"[drive] session={'PASS' if allok else 'FAIL'}", flush=True)
    return 0 if allok else 2


if __name__ == "__main__":
    sys.exit(main())
