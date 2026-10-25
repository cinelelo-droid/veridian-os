#!/usr/bin/env python3
"""VeridianOS CI boot-smoke serial driver (Linux port of the marker/shell
logic in tools/ci-boot-smoke.ps1). Launched by tools/ci-boot-smoke.sh.

Launches QEMU itself (argv after '--'), watches the guest serial log for the
ordered marker chain and the reject list, optionally drives the shell over a
socket chardev, kills QEMU, prints a parseable verdict and exits:
  0 PASS | 1 BOOT_FAIL / BOOT_TIMEOUT | 3 FATAL_MARKER (reject marker)

Faithful to the .ps1 contract:
  * ordered markers matched with plain substring search, in order;
  * reject list identical; scripted-shell adds the regex rejects with the
    deterministic self-test park exemptions (complete lines only);
  * shell steps: blank LF, help, echo hi (ready: '[echo-srv] online'), mem,
    ps, cap, then (Linux-only) run spawn_exit, run hello; each needs its expected text then a fresh 'veridian> ' prompt
    (prompt may be bisected once by <=1024 bytes of noise); a blank-LF nudge
    every >=8 s of pending (max 6);
  * reply matching on a '\r'-stripped, printk-record-stripped view with one
    bounded noise-only bisection (ConvertTo-ShellReplyView /
    Find-ShellResponseEnd ports).
"""
import argparse
import os
import re
import signal
import socket
import subprocess
import sys
import time

DEFAULT_MARKERS = [
    '[BOOT] VeridianOS Bootloader',
    '[KERN] VeridianOS boot',
    '[KERN] BootInfo validated',
    '[KERN] Memory management initialized',
    'VeridianOS Phase V: Userland Transition',
    '[KERN] Found initramfs',
    '[LOADER] Process spawned and scheduled',
    '[SCHED] Scheduler started',
    '[init] Initramfs loaded successfully at ring 3!',
    "[init] Found and spawning 'registry.elf'",
    "[init] Found and spawning 'llm_agent.elf'",
]
SHELL_EXTRA_MARKERS = ['[llm_agent] Heap initialized', '[vision_agent] Booting']

REJECT_MARKERS = [
    'KERNEL PANIC',
    'DOUBLE FAULT',
    'INVALID OPCODE',
    'Invalid BootInfo from bootloader',
    '[FATAL] System halted',
    'verdict=FAIL',
    '[FATAL] unhandled page fault',
]

SHELL_STEPS = [
    {'cmd': '', 'exp': '\n'},
    {'cmd': 'help', 'exp': 'Available commands:'},
    {'cmd': 'echo hi', 'exp': 'echo hi\nhi\n', 'ready': '[echo-srv] online'},
    {'cmd': 'mem', 'exp': 'System Telemetry Statistics:'},
    {'cmd': 'ps', 'exp': 'Active system threads:'},
    {'cmd': 'cap', 'exp': 'Shell Process Capability Slots Layout:'},
    # Hark spawn-svc (Linux-only extension, not in the .ps1 default-shell
    # row): the init-mediated spawn service must be up in the default
    # profile. F-5 (aecdeae59) minted the shell's log-Policy cap into the
    # spawn endpoint's slot 12 and every boot since ran with "spawn
    # service unavailable" while the 6-step probe stayed green - nothing
    # in it reached the service. spawn_exit self-exits and its row is
    # reaped; hello parks by design under `run` (its goodbye slot 4 is
    # empty for run children - hello/src/main.rs header), so it holds
    # one of the 4 rows until QEMU is killed.
    # Expect init's gate-anchored row line, NOT the shell's reply: the
    # detached child prints straight to the serial port and tears the
    # shell's "run: component spawned 'name' (detached...)" line at any
    # byte (seen live: "...spawned 'spawn_exit\r\n' (detached" and
    # "tid=run: compone40 ... nt spawned 'hello'"). spawn-srv emits
    # "[spawn-srv] spawned row N component via `run`" as ONE SYS_PRINT
    # (one SERIAL-mutex hold, init/src/main.rs - no mid-line tear), only
    # after a successful spawn; the .ps1 battery anchors on it as well.
    # The match only scans text after the step's send, so the two steps
    # cannot satisfy each other.
    {'cmd': 'run spawn_exit', 'exp': '[spawn-srv] spawned row'},
    {'cmd': 'run hello', 'exp': '[spawn-srv] spawned row'},
]
# Scripted-shell-only literal rejects (Phase-6 degradations the shell
# probe would otherwise only notice as a step timeout).
SHELL_REJECT_MARKERS = [
    "[init] WARNING: spawn service unavailable",
]
PROMPT = 'veridian> '


def log(msg):
    print('[CI-BOOT-SMOKE] ' + msg, flush=True)


def ordered_count(text, markers):
    pos = 0
    found = 0
    for m in markers:
        idx = text.find(m, pos)
        if idx < 0:
            break
        pos = idx + len(m)
        found += 1
    return found


def reject_hit(text, scripted):
    for r in REJECT_MARKERS:
        if r in text:
            return r
    if scripted:
        for r in SHELL_REJECT_MARKERS:
            if r in text:
                return r
        m = re.search(r'(?im)receiver[- ]slot[^\r\n]*reused|\[FATAL\]', text)
        if m:
            return m.group(0)
        for m in re.finditer(r'(?im)^.*unhandled[^\r\n]*fault[^\r\n]*\r?\n', text):
            line = m.group(0)
            if 'park' in line.lower():
                continue
            self_test = (re.search(r'vector=6\b', line) and re.search(r'fault_addr=0x0\b', line)) \
                or 'unhandled fault park OK' in line \
                or 'unhandled-fault park gate: PASS' in line
            if not self_test:
                return line.strip()
    return None


def prompt_after(text, frm):
    frm = max(frm, 0)
    if frm >= len(text):
        return False
    tail = text[frm:]
    if PROMPT in tail:
        return True
    for i in range(1, len(PROMPT)):
        pat = re.escape(PROMPT[:i]) + r'[\s\S]{1,1024}?' + re.escape(PROMPT[i:])
        if re.search(pat, tail):
            return True
    return False


def reply_view(raw):
    r = raw.replace('\r', '')
    r = re.sub(r'(?m)^\[(?!spawn-srv\])(?!line truncated)[ A-Za-z#][A-Za-z0-9#_ ./+-]{0,31}\][^\n\[]*\n', '', r)
    r = re.sub(r'\d{1,3}(?::\d{1,3})*[.,]\d{1,3}s: [^\n]*\n', '', r)
    return r


def noise_only(gap):
    r = re.sub(r'\[[ A-Za-z#][A-Za-z0-9#_ ./+-]{0,31}\][^\n]*', '', gap)
    r = re.sub(r'\d{1,3}(?::\d{1,3})*[.,]\d{1,3}s: [^\n]*', '', r)
    return re.sub(r'\s', '', r) == ''


def response_end(reply, exp):
    idx = reply.find(exp)
    if idx >= 0:
        return idx + len(exp)
    if len(exp) < 6:
        return -1
    for i in range(3, len(exp) - 2):
        pre, suf = exp[:i], exp[i:]
        p = reply.find(pre)
        while p >= 0:
            lo = p + len(pre)
            hi = min(len(reply), lo + 1024)
            if lo < hi:
                s = reply.find(suf, lo)
                while 0 <= s <= hi:
                    if s > lo and noise_only(reply[lo:s]):
                        return s + len(suf)
                    s = reply.find(suf, s + 1)
            p = reply.find(pre, p + 1)
    return -1


def read_text(path):
    try:
        with open(path, 'rb') as f:
            return f.read().decode('utf-8', errors='replace')
    except FileNotFoundError:
        return ''


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--serial-log', required=True)
    ap.add_argument('--commands-log', required=True)
    ap.add_argument('--qemu-out', required=True)
    ap.add_argument('--timeout', type=float, default=120)
    ap.add_argument('--scripted-shell', action='store_true')
    ap.add_argument('--serial-port', type=int, default=0)
    ap.add_argument('--extra-step', action='append', default=[],
                    help="'command=>expected-substring', appended after built-in steps")
    ap.add_argument('--extra-marker', action='append', default=[],
                    help='literal marker appended to the ordered chain (repeatable)')
    ap.add_argument('--extra-reject', action='append', default=[],
                    help='literal reject marker (repeatable)')
    ap.add_argument('--chain-marker', action='append', default=[],
                    help='literal marker of a named profile chain (repeatable, ordered); '
                         'when given it REPLACES the default chain, like -Markers <profile> in the .ps1')
    ap.add_argument('qemu', nargs=argparse.REMAINDER)
    a = ap.parse_args()
    qemu = a.qemu[1:] if a.qemu and a.qemu[0] == '--' else a.qemu

    REJECT_MARKERS.extend(a.extra_reject)
    base = list(a.chain_marker) if a.chain_marker else list(DEFAULT_MARKERS)
    markers = base + (SHELL_EXTRA_MARKERS if a.scripted_shell else []) + a.extra_marker
    steps = list(SHELL_STEPS)
    for es in a.extra_step:
        c, _, e = es.partition('=>')
        steps.append({'cmd': c, 'exp': e})

    with open(a.commands_log, 'w'):
        pass
    qout = open(a.qemu_out, 'wb')
    t0 = time.monotonic()
    proc = subprocess.Popen(qemu, stdin=subprocess.DEVNULL, stdout=qout, stderr=subprocess.STDOUT,
                            start_new_session=True)
    el = lambda: time.monotonic() - t0

    sock = None
    found = 0
    reject = None
    reason = None
    step = 0
    pending = False
    shell_off = 0
    quiet_since = None
    nudges = 0
    ready_deadline = None

    def cmdlog(s):
        with open(a.commands_log, 'a') as f:
            f.write('%.3fs: %s\n' % (el(), s))

    try:
        while el() < a.timeout:
            if a.scripted_shell:
                if sock is None:
                    try:
                        sock = socket.create_connection(('127.0.0.1', a.serial_port), timeout=1)
                        sock.setblocking(False)
                        sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
                    except OSError:
                        sock = None
                if sock is not None:
                    for _ in range(16):
                        try:
                            b = sock.recv(8192)
                        except BlockingIOError:
                            break
                        except OSError:
                            b = b''
                        if not b:
                            reason = 'BOOT_FAIL: serial socket closed'
                            break
                    if reason:
                        break
            text = read_text(a.serial_log)
            if text:
                reject = reject_hit(text, a.scripted_shell)
                if reject:
                    break
                now = ordered_count(text, markers)
                while found < now:
                    log('marker %d/%d @%.1fs: %s' % (found + 1, len(markers), el(), markers[found]))
                    found += 1
                if found == len(markers):
                    if not a.scripted_shell:
                        break
                    if sock is not None:
                        if pending:
                            exp = steps[step]['exp']
                            view = reply_view(text[shell_off:])
                            end = response_end(view, exp)
                            ok = end >= 0 and prompt_after(view, end)
                            if not ok:
                                ri = text.find(exp, shell_off)
                                ok = ri >= 0 and prompt_after(text, ri + len(exp))
                            if ok:
                                log('shell %d/%d @%.1fs: %s + new prompt' % (
                                    step + 1, len(steps), el(), steps[step]['cmd'] or '<blank LF>'))
                                step += 1
                                pending = False
                                nudges = 0
                                quiet_since = None
                            elif quiet_since is not None and time.monotonic() - quiet_since >= 8 and nudges < 6:
                                sock.sendall(b'\n')
                                nudges += 1
                                cmdlog('<nudge LF #%d>' % nudges)
                                log('shell %d/%d pending >=8s - nudging console with blank LF' % (step + 1, len(steps)))
                                quiet_since = time.monotonic()
                        if step == len(steps):
                            break
                        if not pending:
                            if ready_deadline is None:
                                ready_deadline = el() + 30.0
                            rm = steps[step].get('ready')
                            if rm is None or rm in text or el() >= ready_deadline:
                                ready_deadline = None
                                quiet_since = time.monotonic()
                                nudges = 0
                                shell_off = len(text)
                                c = steps[step]['cmd']
                                sock.setblocking(True)
                                sock.sendall((c + '\n').encode('ascii'))
                                sock.setblocking(False)
                                cmdlog(c or '<blank LF>')
                                pending = True
            if proc.poll() is not None:
                reason = 'BOOT_FAIL: QEMU exited early (code=%s); see %s' % (proc.returncode, a.qemu_out)
                break
            time.sleep(0.05 if a.scripted_shell else 0.5)
    finally:
        boot_sec = el()
        if proc.poll() is None:
            try:
                os.killpg(proc.pid, signal.SIGTERM)
                proc.wait(5)
            except Exception:
                try:
                    os.killpg(proc.pid, signal.SIGKILL)
                except Exception:
                    pass
        if sock is not None:
            sock.close()
        qout.close()

    text = read_text(a.serial_log)
    found = ordered_count(text, markers)  # final recount on the full log
    if reject:
        verdict, code = 'FAIL', 3
        reason = "FATAL_MARKER: reject marker '%s' in serial log" % reject
    elif found == len(markers) and (not a.scripted_shell or step == len(steps)):
        verdict, code = 'PASS', 0
        reason = 'all %d ordered markers observed' % len(markers)
        if a.scripted_shell:
            reason += '; all %d shell responses and fresh prompts observed' % len(steps)
    else:
        verdict, code = 'FAIL', 1
        if not reason:
            if a.scripted_shell and found == len(markers):
                if sock is None:
                    reason = 'BOOT_TIMEOUT: serial socket connection not established'
                else:
                    reason = "BOOT_TIMEOUT: shell step %d/%d '%s' response/new prompt missing in %ds" % (
                        step + 1, len(steps), steps[step]['cmd'], a.timeout)
            else:
                nxt = markers[found] if found < len(markers) else '?'
                reason = "BOOT_TIMEOUT: marker %d/%d '%s' not seen in %ds" % (found + 1, len(markers), nxt, a.timeout)
    log('RESULT %s markers=%d/%d shell=%s boot=%.1fs reason=%s' % (
        verdict, found, len(markers), ('%d/%d' % (step, len(steps))) if a.scripted_shell else 'n/a',
        boot_sec, reason))
    return code


if __name__ == '__main__':
    sys.exit(main())
