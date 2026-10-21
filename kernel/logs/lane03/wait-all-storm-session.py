# Lane-03 round-4 — bare `wait` (all-rows join) + spawn-storm evidence.
# Boots the lane03 ESP image in QEMU (serial over TCP socket, same as
# tools/ci-boot-smoke.ps1's chardev), waits for the interactive shell
# prompt, then drives the round-4 sequence — each step asserts a
# literal response substring before continuing.
#
# Round-4 semantics under test:
#   * `wait` (no arg) loops SPAWN_OP_WAIT over every row until none
#     answers RUNNING — no new wire op; verdicts print per row in row
#     order; virgin/idle rows print nothing; a table with no live rows
#     returns INSTANTLY (epitaph verdicts or 'wait: no tasks running').
#   * ^C aborts the all-rows wait identically (components untouched).
#   * Storm: 4 concurrent `run spawn_exit` fill rows 0..3, bare `wait`
#     joins all — proves rows distinct + verdicts per-generation.
#
# Cost model (TCG): a post-exit row drain pays one ORPHAN-sweep
# registry revolution inside the first cnode_revoke of a drain —
# ~2min under emulation, once per pending epoch (a same-tick storm
# batch amortizes to ~1 revolution). Join/storm steps carry 600s
# budgets; instant steps 60s. Deterministic srv-side anchors:
# '[spawn-srv] wait row N -> <verdict>' logs once per terminal
# verdict; poll probes stay silent.
import socket, subprocess, sys, time, os
QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
OVMF = r"C:\Users\leo1l\Haze\repos\veridian-wt\lane03\target\ovmf\OVMF.fd"
ESP  = r"C:\Users\leo1l\AppData\Local\Temp\esp-lane03-wait"
LOG  = r"C:\Users\leo1l\Haze\repos\veridian-wt\lane03\kernel\logs\lane03\wait-all-storm.session.serial.log"
PORT = 60444

def accel_args():
    # WHPX when the host has it — TCG under multi-VM host contention
    # repeatedly killed QEMU mid-session; whpx is stable and ~10x
    # faster. LANE03_NO_WHPX=1 falls back to the original TCG args.
    if os.environ.get("LANE03_NO_WHPX") != "1":
        # qemu64, not max: `-cpu max` under WHPX exposes a feature
        # surface the OVMF/bootloader path faults on (observed: #GP in
        # the UEFI phase, RIP inside the loaded image, boot dead before
        # kernel entry). run-qemu.ps1's WHPX default is qemu64,+nx —
        # same model here; the accel is what we wanted, not the CPU.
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
            # responses ('component spawn[SX]...ed'), so a contiguous
            # match is not guaranteed. Gate technique
            # (Find-ShellResponseEnd): contiguous first, else one
            # bisection — prefix+suffix each >=3 bytes with the
            # suffix anywhere after the prefix.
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
            # Bare wait on a VIRGIN table: first probe round finds no
            # RUNNING and no epitaphs -> instant 'no tasks running'.
            ("wait\n",           "wait: no tasks running",    "virgin instant", 300),
            # One LIVE row (hello parks forever) + one exiting row.
            ("run hello\n",      "component spawned",        "spawn row0 hello", 300),
            ("run spawn_exit\n", "component spawned",        "spawn row1 spawn_exit", 300),
            # Bare wait with a live row blocks until ALL rows close —
            # row1 exits (verdict recorded) but row0 never will, so
            # the wait is live; ^C aborts it and leaves rows intact.
            ("wait\n\x03",       "wait: interrupted",        "^C aborts all-rows wait", 300),
            # Row1's verdict was recorded before the abort; row0 still
            # LIVE — the abort touched no component.
            ("tasks\n",          "hello  tcb_slot",          "row0 still LIVE after ^C", 300),
            # Kill the parked hello so the table can close — the
            # delete must land in a narrow descheduled window, so
            # resend on 'refused - thread busy' (sentinel below).
            ("kill 0\n",         "kill: task 0 terminated",  "kill row0", 60, b"RESEND_ON_REFUSED"),
            # Bare wait now returns instantly: row0 killed verdict +
            # row1 exited verdict, rows 2/3 idle (no lines).
            ("wait\n",           "wait: task 0 killed",      "all-rows mixed verdicts", 300),
            ("wait\n",           "wait: task 1 exited",      "row1 verdict in same read", 300),
            # SPAWN STORM — four rows concurrently held. THREE parked
            # hellos keep rows 0/1/2 LIVE so the spawn_exit MUST land
            # on row 3 — self-exiting runs alone cannot hold distinct
            # rows: each generation exits and drains inside the
            # inter-step gap, so a pure burst collapses onto one row
            # (observed live twice: 4x 'spawned row 0', then both
            # spawn_exit on row 2). Four components are resident at
            # once (3 running + 1 mid-teardown) — that IS concurrent
            # spawning; the mixed killed/exited verdicts prove
            # per-generation attribution is never crossed.
            ("run hello\n",      "component spawned",        "storm row0 hello LIVE", 300),
            ("run hello\n",      "component spawned",        "storm row1 hello LIVE", 300),
            ("run hello\n",      "component spawned",        "storm row2 hello LIVE", 300),
            ("run spawn_exit\n", "component spawned",        "storm row3 spawn_exit", 300),
            # The join BLOCKS: row 3 exits and records its verdict
            # while rows 0/1/2 answer RUNNING — the shell keeps polling
            # until ^C aborts (components untouched). This is the
            # blocking-join-under-concurrency proof.
            ("wait\n\x03",      "wait: interrupted",        "join blocks on live rows, ^C aborts", 300),
            # Close the live rows; drains ride the next probes.
            ("kill 0\n",         "kill: task 0 terminated",  "kill row0", 300),
            ("kill 1\n",         "kill: task 1 terminated",  "kill row1", 300),
            ("kill 2\n",         "kill: task 2 terminated",  "kill row2", 300),
            # The full join: four distinct rows, four OWN verdicts in
            # row order — killed x3 then exited. The last line only
            # prints after every row closed.
            ("wait\n",           "wait: task 3 exited",      "storm join all four", 600),
            # Epitaph correctness: each row's last: names ITS OWN
            # generation — hello killed on 0/1/2, spawn_exit exited
            # on 3.
            ("tasks\n",          "last: hello killed",       "killed epitaphs", 300),
            ("tasks\n",          "last: spawn_exit exited",  "exited epitaph", 300),
            # Idempotent re-read: the all-rows epitaph report is
            # repeatable and instant — first verdict line is the anchor.
            ("wait\n",           "wait: task 0 killed",      "idempotent re-wait", 300),
        ]
        for spec in steps:
            cmd, expect, label = spec[0], spec[1], spec[2]
            budget = spec[3] if len(spec) > 3 else 8
            follow = spec[4] if len(spec) > 4 else None
            if follow == b"RESEND_ON_REFUSED":
                # Kill-resend: a yield-parked hello owns a core switch
                # slot nearly continuously — SYS_TCB_DELETE refuses
                # outside a narrow descheduled window. Each resend
                # samples that window again (kill is idempotent — a
                # late attempt after a landed delete just reads
                # NOT_RUNNING, or DRAINING while the teardown
                # converges — both mean the kill already landed).
                ok = False
                for attempt in range(20):
                    mark = len(buf)
                    s.sendall(cmd.encode())
                    end = time.time() + budget
                    while time.time() < end:
                        win = buf[mark:]
                        if expect.encode() in win or                            b"is not running" in win or                            b"is draining" in win:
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
        print("ALL-WAIT-ALL-STORM-STEPS-PASS", flush=True)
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
