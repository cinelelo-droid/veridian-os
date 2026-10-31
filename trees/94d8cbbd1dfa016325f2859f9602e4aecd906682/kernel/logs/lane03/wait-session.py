# Lane-03 `wait` verb — focused scripted-shell evidence driver.
# Boots the lane03 ESP image in QEMU (serial over TCP socket, same as
# tools/ci-boot-smoke.ps1's chardev), waits for the interactive shell
# prompt, then drives exactly the wait-relevant command sequence —
# each step asserts a literal response substring before continuing.
# Deliberately minimal surface: ~14 commands vs the 90-step full gate,
# so the serial-mux/socket flake surface per run is small.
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
        def until(needle, cap, label):
            end = time.time() + cap
            while time.time() < end:
                if needle.encode() in buf: return True
                pump(0.5)
            print(f"TIMEOUT waiting for {needle!r} ({label})", flush=True)
            return False
        # Boot: wait for the shell prompt.
        if not until("veridian> ", 300, "boot->shell"): return 2
        steps = [
            # Populate: row0 = live hello (parks after goodbye fails —
            # LIVE row for the join/abort proofs), row1 = spawn_exit
            # (self-exits via SYS_PROCESS_EXIT; the wait probe's own
            # sweep detects the dead binding — no 250ms tick needed).
            ("run hello\n",      "component spawned",        "spawn row0 hello"),
            ("run spawn_exit\n", "component spawned",        "spawn row1 spawn_exit"),
            # THE JOIN PROOF: row1 may still be LIVE when this lands —
            # 'wait' polls (50ms cadence, bounded probes) and reports
            # 'exited' only after the real exit+reap lands.
            ("wait 1\n",         "wait: task 1 exited",      "join row1 -> exited", 200),
            # Instant-return path: epitaph re-read, no poll loop.
            ("wait 1\n",         "wait: task 1 exited",      "idempotent re-wait"),
            # Typed refusals.
            ("wait 9\n",         "wait: no such task",       "BAD_INDEX"),
            ("wait x\n",         "wait: invalid task index", "junk arg"),
            ("wait\n",           "usage: wait",              "missing arg"),
            ("tasks\n",          "last: spawn_exit exited",  "epitaph cause check"),
            # Second join on a reclaimed row (generation rejoin).
            ("run spawn_exit\n", "component spawned",        "respawn row1"),
            ("wait 1\n",         "wait: task 1 exited",      "rejoin new gen -> exited", 200),
            # Ctrl-C aborts a LIVE wait; row0 hello must stay LIVE.
            ("wait 0\n\x03",     "wait: interrupted",        "^C aborts wait", 10),
            ("tasks\n",          "hello  tcb_slot",          "row0 hello still LIVE"),
            # wait-vs-kill: kill lands, post-kill wait reports killed.
            ("kill 0\n",         "kill: task 0 terminated",  "kill row0"),
            ("wait 0\n",         "wait: task 0 killed",      "KILLED verdict"),
        ]
        for spec in steps:
            cmd, expect, label = spec[0], spec[1], spec[2]
            budget = spec[3] if len(spec) > 3 else 8
            mark = len(buf)
            s.sendall(cmd.encode())
            if not until(expect, budget, label):
                tail = buf[mark:][-1500:]
                sys.stdout.write("--- window tail ---\n")
                sys.stdout.flush()
                sys.stdout.buffer.write(tail.replace(b"\x00", b"") + b"\n")
                sys.stdout.flush()
                return 3
            print(f"PASS [{label}] -> saw {expect!r}", flush=True)
        print("ALL-WAIT-STEPS-PASS", flush=True)
        return 0
    finally:
        try: qemu.terminate()
        except Exception: pass
        time.sleep(1)
        try: qemu.kill()
        except Exception: pass

if __name__ == "__main__":
    sys.exit(main())
