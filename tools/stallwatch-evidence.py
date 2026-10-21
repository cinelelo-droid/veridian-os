#!/usr/bin/env python3
# Lane-06 stall-watchdog evidence driver.
#
# Boots the gate-built target/esp (kernel feature l04-stall-dump ->
# born armed) under QEMU -smp 4 with a socket COM1, waits for the
# interactive-shell prompt, then drives the SYS_STALLWATCH console.
# Replies under the llm_agent flood can be starved for tens of
# seconds, so commands retry instead of failing on the first miss —
# the serial transcript is the verdict.
#
#   stallwatch              -> status line
#   stallwatch off / on     -> runtime disarm/arm toggle proof
#   stallwatch dump         -> manual [WATCHDOG] stall-dump m ... done
#   stallwatch mute 100 1800-> ~1 s gap then ~18 s COM1 silence; the
#                             watchdog's own raw-OUTB records still
#                             land inside the window; the unbracketed
#                             'stallwatch: mute lifted d=N' marks
#                             recovery
#   stallwatch              -> post-mute status (mdrop>0)
import socket, subprocess, sys, time, os

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ESP = os.path.join(ROOT, 'target', 'esp')
OVMF = os.path.join(ROOT, 'target', 'ovmf', 'OVMF.fd')
LOG = os.path.join(ROOT, 'target', 'ci', 'stallwatch-evidence.serial.log')
QEMU = r'C:\Program Files\qemu\qemu-system-x86_64.exe'

os.makedirs(os.path.dirname(LOG), exist_ok=True)


def main():
    port = 63380
    args = [
        QEMU, '-m', '256M', '-monitor', 'none', '-no-reboot', '-no-shutdown',
        '-chardev', f'socket,id=ci_serial,host=127.0.0.1,port={port},server=on,wait=off,logfile={LOG}',
        '-serial', 'chardev:ci_serial',
        '-bios', OVMF,
        '-drive', f'format=raw,file=fat:rw:{ESP}',
        '-display', 'none',
        '-cpu', 'qemu64,+nx',
        '-smp', '4',
    ]
    print('[drv] qemu -smp 4 launched; serial ->', LOG, flush=True)
    proc = subprocess.Popen(args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    sock = None
    deadline = time.time() + 30
    while time.time() < deadline:
        try:
            sock = socket.create_connection(('127.0.0.1', port), timeout=2)
            break
        except OSError:
            time.sleep(0.5)
    if sock is None:
        print('[drv] FAIL: could not attach to COM1 socket', flush=True)
        proc.kill()
        return 2
    sock.settimeout(0.2)
    buf = bytearray()

    def pump(seconds):
        end = time.time() + seconds
        while time.time() < end:
            try:
                chunk = sock.recv(65536)
                if chunk:
                    buf.extend(chunk)
            except socket.timeout:
                pass
            except OSError:
                break

    def send(cmd):
        print(f'[drv] >> {cmd}', flush=True)
        try:
            sock.sendall(cmd.encode() + b'\r')
        except OSError:
            pass
        time.sleep(0.05)

    def wait_for(token, timeout):
        end = time.time() + timeout
        t = token.encode()
        while time.time() < end:
            if t in buf:
                return True
            pump(0.5)
        return t in buf

    print('[drv] waiting for veridian> prompt...', flush=True)
    if not wait_for('veridian> ', 300):
        print('[drv] FAIL: no shell prompt in 300s', flush=True)
        proc.kill()
        return 3
    print('[drv] shell live; letting the flood settle 15s', flush=True)
    pump(15)

    # Mute FIRST — the window must complete before the deterministic
    # component-fault phase (~2 min into a boot that just spawned
    # llm_agent's bench suite). Status first (one shot), then the
    # induced stall: COM1 drops inside [+1s, +19s); the watchdog's
    # raw-OUTB records still land inside it, and the unbracketed lift
    # marker ends it.
    # Lane-06 r4: stamp each command's send->reply latency — the
    # starvation wedge shows up as multi-second (or retried) replies.
    t0 = time.time()
    for attempt in range(3):
        send('stallwatch')
        if wait_for('stallwatch: armed=', 25):
            break
    print(f'[drv] status reply latency: {time.time() - t0:.1f}s (attempt {attempt + 1})', flush=True)
    pump(1)
    send('stallwatch mute 100 1800')
    wait_for('stallwatch: muting COM1', 15)
    print('[drv] mute scheduled; collecting ~30s of window traffic', flush=True)
    # In-window canary: typed ~3 s into the [+1 s, +19 s) window, so
    # both its line echo and its reply are dropped on the muted COM1
    # path. Proof = 'MUTE-CANARY' absent from the transcript AND the
    # lift marker's d= counter / status mdrop= nonzero.
    pump(2)
    send('echo MUTE-CANARY')
    lifted = wait_for('stallwatch: mute lifted', 45)
    print(f'[drv] mute lifted seen: {lifted}', flush=True)
    pump(3)

    # Post-mute status + runtime arm toggle (retried — flood may eat
    # replies; a dead console here is the wedge itself, not the mute).
    t0 = time.time()
    for attempt in range(3):
        send('stallwatch')
        if wait_for('mdrop=', 20):
            break
    print(f'[drv] post-mute status latency: {time.time() - t0:.1f}s (attempt {attempt + 1})', flush=True)
    pump(1)
    send('stallwatch off')
    for attempt in range(3):
        if wait_for('armed=0', 15):
            break
        send('stallwatch off')
    pump(1)
    send('stallwatch on')
    for attempt in range(3):
        if wait_for('armed=1', 15):
            break
        send('stallwatch on')
    pump(1)

    # Manual dump — works regardless of the auto budget.
    send('stallwatch dump')
    wait_for('[WATCHDOG] done', 30)
    pump(2)

    t0 = time.time()
    send('echo still-alive')
    ok = wait_for('still-alive', 20)
    print(f'[drv] still-alive latency: {time.time() - t0:.1f}s ok={ok}', flush=True)
    pump(2)

    proc.kill()
    proc.wait(timeout=10)
    print('[drv] qemu stopped; transcript in ' + LOG, flush=True)
    return 0


if __name__ == '__main__':
    sys.exit(main())
