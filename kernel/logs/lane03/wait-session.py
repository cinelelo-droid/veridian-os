# Lane-03 `wait` verb — focused scripted-shell evidence driver.
# Boots the lane03 ESP image in QEMU (serial over TCP socket, same as
# tools/ci-boot-smoke.ps1's chardev), waits for the interactive shell
# prompt, then drives exactly the wait-relevant command sequence —
# each step asserts a literal response substring before continuing.
#
# Cost model (TCG): a post-exit row drain pays one full ORPHAN-sweep
# registry revolution (REGISTRY_SLOTS_TOTAL = 13824 slots, 54x256
# bounded visits) inside the first cnode_revoke of the drain — ~2min
# under emulation, once per teardown while the pending bit is set.
# Join/kill steps therefore carry 300s budgets; refusal steps are
# instant. Deterministic srv-side anchors: '[spawn-srv] wait row N ->
# <verdict>' logs once per terminal verdict; poll probes stay silent.
import socket, subprocess, sys, time, os, re
QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
OVMF = r"C:\Users\leo1l\Haze\repos\veridian-wt\lane03\target\ovmf\OVMF.fd"
ESP  = r"C:\Users\leo1l\AppData\Local\Temp\esp-lane03-wait"
LOG  = r"C:\Users\leo1l\Haze\repos\veridian-wt\lane03\kernel\logs\lane03\wait.session.serial.log"
PORT = 60440

def main():
    if os.path.exists(LOG): os.remove(LOG)
    qemu = subprocess.Popen([
        QEMU, "-m", "256M", "-monitor", "none", "-no-reboot", "-no-shutdown",
        "-chardev", f"socket,id=ci_serial,host=127.0.0.1,port={PORT},server=on,wait=on,logfile={LOG}",
        "-serial", "chardev:ci_serial",
        "-bios", OVMF,
        "-drive", f"format=raw,file=fat:rw:{ESP}",
        "-display", "none", "-cpu", "qemu64,+nx", "-smp", "1",
    ])
    try:
        s = socket.create_connection(("127.0.0.1", PORT), timeout=600)
        s.settimeout(0.5)
        buf = b""
        def pump(sec):
            nonlocal buf
            end = time.time() + sec
            while time.time() < end:
                try:
                    d = s.recv(65536)
                    if not d: break
                    buf += d
                except socket.timeout:
                    pass
        def until(needle, cap, label, mark=0):
            # Scoped to bytes received AFTER the step's mark — a repeated
            # response ('component spawned', 'wait: task N exited') must
            # not stale-match the previous step's copy still in buf.
            end = time.time() + cap
            while time.time() < end:
                if needle.encode() in buf[mark:]: return True
                pump(0.5)
            print(f"TIMEOUT waiting for {needle!r} ({label})", flush=True)
            return False
        # Boot: wait for the shell prompt.
        if not until("veridian> ", 300, "boot->shell"): return 2
        steps = [
            # Populate row0 with a LIVE hello — it parks forever on this
            # image (goodbye SYS_SEND fails), the ideal wait target.
            ("run hello\n",      "component spawned",        "spawn row0 hello", 60),
            # Ctrl-C aborts a LIVE wait on a CLEAN table: probes answer
            # RUNNING instantly; \x03 is queued behind the \n so the
            # shell is already inside the poll loop when it drains it.
            ("wait 0\n\x03",     "wait: interrupted",        "^C aborts live wait", 60),
            # The component is untouched — row0 hello stays LIVE.
            ("tasks\n",          "hello  tcb_slot",          "row0 still LIVE after ^C", 60),
            # Typed refusals — cheap instant replies.
            ("wait 9\n",         "wait: no such task",       "BAD_INDEX"),
            ("wait x\n",         "wait: invalid task index", "junk arg"),
            ("wait 2\n",         "wait: task 2 is not running", "virgin row instant"),
            # THE JOIN PROOF: spawn_exit self-exits; `wait` polls and the
            # probe's own sweep drains the row (~2min orphan revolution
            # under TCG — see header). 'wait: task 1 exited' printed only
            # AFTER the real exit+reap is the blocking-wait evidence; the
            # srv-side '[spawn-srv] wait row 1 -> exited' lands too.
            ("run spawn_exit\n", "component spawned",        "spawn row1 spawn_exit", 60),
            ("wait 1\n",         "wait: task 1 exited",      "join row1 -> exited", 300),
            # Instant epitaph re-read — no poll loop entered.
            ("wait 1\n",         "wait: task 1 exited",      "idempotent re-wait", 60),
            ("tasks\n",          "last: spawn_exit exited",  "epitaph cause check", 60),
            # Generation rejoin: respawn reclaims row1; wait joins the
            # NEW generation (a second drain, same cost).
            ("run spawn_exit\n", "component spawned",        "respawn row1", 60),
            ("wait 1\n",         "wait: task 1 exited",      "rejoin new gen -> exited", 300),
            # Kill→KILLED verdict: kill the yield-parked hello — the
            # delete must land in a narrow descheduled window so resend
            # on 'refused - thread busy' (sentinel below), then wait reads
            # the killed epitaph instantly.
            ("kill 0\n",         "kill: task 0 terminated",  "kill row0", 60, b"RESEND_ON_REFUSED"),
            ("wait 0\n",         "wait: task 0 killed",      "KILLED verdict", 60),
            ("tasks\n",          "last: hello killed",       "killed epitaph check", 60),
            # ROUND-4 bare `wait`: every row now carries a verdict —
            # the all-rows probe closes on the first round and prints
            # both epitaph lines instantly (task 0 killed, task 1
            # exited; rows 2/3 virgin -> no line). Round-4 coverage
            # lives in wait-all-storm-session.py — this step pins the
            # new bare-wait shape on the old table state.
            ("wait\n",           "wait: task 0 killed",      "bare wait all-rows", 60),
        ]
        for spec in steps:
            cmd, expect, label = spec[0], spec[1], spec[2]
            budget = spec[3] if len(spec) > 3 else 8
            follow = spec[4] if len(spec) > 4 else None
            if follow == b"RESEND_ON_REFUSED":
                # Kill-resend: a yield-parked hello owns a core switch
                # slot nearly continuously — SYS_TCB_DELETE refuses
                # outside a narrow descheduled window. Each resend
                # samples that window again (kill is idempotent — a late
                # attempt after a landed delete just reads NOT_RUNNING,
                # or DRAINING while the teardown converges — both mean
                # the kill already landed).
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
                    pump(4.0)  # spacing between window samples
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
        print("ALL-WAIT-STEPS-PASS", flush=True)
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
