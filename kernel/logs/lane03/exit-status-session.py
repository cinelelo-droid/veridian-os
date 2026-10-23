# Lane-03 round-5 — REAL EXIT CODES end-to-end evidence driver.
# Boots the lane03 ESP image in QEMU (serial over TCP socket, same as
# tools/ci-boot-smoke.ps1's chardev), waits for the interactive shell
# prompt, then drives the round-5 sequence — each step asserts a
# literal response substring before continuing.
#
# Round-5 semantics under test (the "real exit codes" seam):
#   * spawn_exit parses the LAST argv word as a u32 exit code (default
#     7 — the lane's signature) and delivers it to SYS_PROCESS_EXIT in
#     RDI (shared/src/syscall_abi.rs footnote-e, u32-bounded, fail-
#     closed above u32::MAX).
#   * The kernel records the word on the generation's pending-exit
#     record; the post-switch reaper stamps it onto the TCB object
#     before the binding tombstones; the spawn-srv sweep reads it back
#     via SYS_TCB_GET_EXIT_STATUS on the supervisor cap (251+row*10).
#   * WAIT reply word0: low byte stays the SPAWN_REPLY_* code (wire
#     codes unchanged); bit 8 flags an EXITED reply carrying the u32
#     status at bits 16..=47 (dynrows::WAIT_REPLY_STATUS_FLAG /
#     decode_wait_reply — the shell unmasks the same layout by hand).
#   * `wait N` prints 'wait: task N exited (status M)'; bare `wait`
#     prints one verdict line per closed row, status on EXITED only;
#     a KILLED row never grows a status; `tasks` epitaphs render
#     'last: <name> exited status=M' vs bare 'killed'.
#
# Cost model: identical to wait-all-storm-session.py — each post-exit
# row drain pays one ORPHAN-sweep registry revolution inside the first
# cnode_revoke (~2min TCG, ~15-25s WHPX). Join steps carry 600s
# budgets; instant steps 300s (WHPX boot alone can take ~1-3min under
# host contention). Deterministic srv-side anchor: '[spawn-srv] wait
# row N -> exited status=M' logs once per flagged terminal verdict.
import socket, subprocess, sys, time, os
QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
OVMF = r"C:\Users\leo1l\Haze\repos\veridian-wt\lane03\target\ovmf\OVMF.fd"
ESP  = r"C:\Users\leo1l\AppData\Local\Temp\esp-lane03-wait"
LOG  = r"C:\Users\leo1l\Haze\repos\veridian-wt\lane03\kernel\logs\lane03\exit-status.session.serial.log"
PORT = 60450

def accel_args():
    # WHPX when the host has it — same rationale as
    # wait-all-storm-session.py (qemu64, not max). LANE03_NO_WHPX=1
    # falls back to TCG.
    if os.environ.get("LANE03_NO_WHPX") != "1":
        return ["-accel", "whpx,kernel-irqchip=off", "-cpu", "qemu64,+nx"]
    return ["-cpu", "qemu64,+nx"]


def main():
    if os.path.exists(LOG): os.remove(LOG)
    qemu = subprocess.Popen([
        QEMU, "-m", "256M", "-monitor", "none", "-no-reboot", "-no-shutdown",
        "-chardev", f"socket,id=ci_serial,host=127.0.0.1,port={PORT},server=on,wait=on,logfile={LOG}",
        "-serial", "chardev:ci_serial",
        "-bios", OVMF,
        "-drive", f"format=raw,file=fat:rw:{ESP}",
        "-display", "none", "-smp", "1",
    ] + accel_args())
    try:
        s = socket.create_connection(("127.0.0.1", PORT), timeout=600)
        s.settimeout(0.5)
        buf = b""
        def pump(sec):
            nonlocal buf, s
            end = time.time() + sec
            while time.time() < end:
                try:
                    d = s.recv(65536)
                    if not d:
                        raise ConnectionResetError("closed")
                    buf += d
                except socket.timeout:
                    pass
                except (ConnectionResetError, ConnectionAbortedError, OSError):
                    # QEMU server=on re-listens after a client drop —
                    # reconnect and keep the accumulated buffer.
                    try:
                        s.close()
                    except Exception:
                        pass
                    s = socket.create_connection(("127.0.0.1", PORT), timeout=30)
                    s.settimeout(0.5)
        def find_tolerant(view, needle):
            # Serial-mux tears glue printk records INSIDE shell
            # responses, so a contiguous match is not guaranteed
            # (same bisection trick as wait-all-storm-session.py).
            b = needle.encode()
            i = view.find(b)
            if i >= 0:
                return True
            if len(b) < 6:
                return False
            for cut in range(3, len(b) - 3):
                p, s = b[:cut], b[cut:]
                pi = view.find(p)
                if pi >= 0 and view.find(s, pi + len(p)) >= 0:
                    return True
            return False
        def until(needle, cap, label, mark=0):
            end = time.time() + cap
            while time.time() < end:
                if find_tolerant(buf[mark:], needle): return True
                pump(0.5)
            print(f"TIMEOUT waiting for {needle!r} ({label})", flush=True)
            return False
        if not until("veridian> ", 900, "boot->shell"): return 2
        steps = [
            # Row layout: `run` hands out the LOWEST free row — hello
            # holds row0 LIVE (parks forever) so spawn_exit lands row1
            # and an exited epitaph survives alongside the kill.
            ("run hello\n",      "component spawned",         "spawn row0 hello", 300),
            # THE CORE PROOF: `run spawn_exit` (no argv -> default 7)
            # self-exits; `wait 1` joins and prints the delivered word.
            # '[SX] exiting status=7' is the component-side anchor,
            # '[spawn-srv] wait row 1 -> exited status=7' the srv one.
            ("run spawn_exit\n", "component spawned",         "spawn row1 spawn_exit", 300),
            ("wait 1\n",         "wait: task 1 exited (status 7)", "join row1 -> status 7", 600),
            # Epitaph render: the freed row names the status in `tasks`.
            ("tasks\n",          "last: spawn_exit exited status=7", "epitaph carries status", 300),
            # ARGV-DRIVEN CODE: `run spawn_exit 3` — the last argv word
            # parses as u32 -> the SAME row's next generation exits 3.
            ("run spawn_exit 3\n", "component spawned",       "respawn row1 argv=3", 300),
            ("wait 1\n",         "wait: task 1 exited (status 3)", "join row1 -> status 3", 600),
            # KILLED STAYS BARE: kill the parked hello, join — the
            # verdict line carries no status field (no fabricated code).
            ("kill 0\n",         "kill: task 0 terminated",   "kill row0", 60, b"RESEND_ON_REFUSED"),
            ("wait 0\n",         "wait: task 0 killed",       "killed verdict bare", 300),
            # BARE WAIT ALL-ROWS: per-row verdicts in row order — row0
            # killed bare, row1 exited with its status. Rows 2/3 idle.
            ("wait\n",           "wait: task 0 killed",       "all-rows killed row0", 300),
            ("wait\n",           "wait: task 1 exited (status 3)", "all-rows status row1", 300),
            # Epitaph audit: status on the EXITED epitaph only.
            ("tasks\n",          "last: hello killed",        "killed epitaph bare", 300),
            ("tasks\n",          "last: spawn_exit exited status=3", "exited epitaph status=3", 300),
            # Idempotent re-read: the recorded word survives — a second
            # wait returns instantly with the same epitaph.
            ("wait 1\n",         "wait: task 1 exited (status 3)", "idempotent re-wait", 300),
        ]
        for spec in steps:
            cmd, expect, label = spec[0], spec[1], spec[2]
            budget = spec[3] if len(spec) > 3 else 8
            follow = spec[4] if len(spec) > 4 else None
            if follow == b"RESEND_ON_REFUSED":
                # Kill-resend (same rationale as wait-session.py): a
                # yield-parked hello owns a core switch slot nearly
                # continuously — SYS_TCB_DELETE refuses outside a
                # narrow descheduled window; resend samples it again.
                ok = False
                for attempt in range(20):
                    mark = len(buf)
                    s.sendall(cmd.encode())
                    end = time.time() + budget
                    while time.time() < end:
                        win = buf[mark:]
                        if expect.encode() in win or \
                           b"is not running" in win or \
                           b"is draining" in win:
                            ok = True
                            break
                        if b"refused - thread busy" in win:
                            break
                        pump(0.5)
                    if ok:
                        break
                    pump(4.0)
                if not ok:
                    print(f"TIMEOUT/REFUSED waiting for {expect!r} ({label}) after 20 resends", flush=True)
                    tail = buf[-1500:]
                    sys.stdout.write("--- window tail ---\n")
                    sys.stdout.flush()
                    sys.stdout.buffer.write(tail.replace(b"\x00", b"") + b"\n")
                    sys.stdout.flush()
                    with open(LOG + ".sockdump", "wb") as f:
                        f.write(buf)
                    return 3
                print(f"PASS [{label}] -> saw {expect!r}", flush=True)
                continue
            mark = len(buf)
            s.sendall(cmd.encode())
            if not until(expect, budget, label, mark):
                tail = buf[mark:][-1500:]
                sys.stdout.write("--- window tail ---\n")
                sys.stdout.flush()
                sys.stdout.buffer.write(tail.replace(b"\x00", b"") + b"\n")
                sys.stdout.flush()
                with open(LOG + ".sockdump", "wb") as f:
                    f.write(buf)
                return 3
            print(f"PASS [{label}] -> saw {expect!r}", flush=True)
        print("ALL-EXIT-STATUS-STEPS-PASS", flush=True)
        with open(LOG + ".sockdump", "wb") as f:
            f.write(buf)
        return 0
    finally:
        try: qemu.terminate()
        except Exception: pass
        time.sleep(1)
        try: qemu.kill()
        except Exception: pass

if __name__ == "__main__":
    sys.exit(main())
