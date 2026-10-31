#!/usr/bin/env python3
# Lane-06 true-wedge stall forensics.
# Per run dir: pull the stall signature out of boot-smoke.serial.log +
# boot-smoke.commands.txt + the gate transcript, then classify:
#   TRUE-WEDGE         expected bytes never landed (wholly or truncated);
#                      "shell dead / serial alive" when other components'
#                      tagged prints continue after the shell's last byte
#   TEAR               every expected byte IS present post-injection in the
#                      normalized reply view — the gate should have matched
#                      (matcher bug; report, don't count as wedge)
#   TIMEOUT-CONTENTION guest visibly still progressing right up to the
#                      kill (shell bytes advancing, or untorn response
#                      present but prompt unmatched AND log still growing)
#   BOOT-FAIL          died before the shell phase (markers short)
#   INFRA              no gate transcript / child died
# Usage: lane06-stall-forensics.py <runDir|batchDir> [--json]
import os, re, sys, json

TAGGED = re.compile(r'\[[ A-Za-z#][A-Za-z0-9#_ ./+\-]{0,31}\][^\n]*\n')
TAGGED_LINE = re.compile(r'^\[[ A-Za-z#][A-Za-z0-9#_ ./+\-]{0,31}\]')
ANNOT = re.compile(r'\d{1,3}(?::\d{1,3})*[.,]\d{1,3}s: [^\n]*\n')
ANNOT_LINE = re.compile(r'^\d{1,3}(?::\d{1,3})*[.,]\d{1,3}s: ')
INJ = re.compile(r'(\d{1,3}(?::\d{1,3})*[.,]\d{1,3})s: (.*)')
NUDGE = re.compile(r'<nudge LF #(\d+)>')

# lane06 battery (ci-boot-smoke.ps1 pinned $shellSteps), 1-based display idx
BATTERY = [
    ('', '\n'),
    ('help', 'Available commands:'),
    ('echo hi', 'echo hi\nhi\n'),
    ('mem', 'System Telemetry Statistics:'),
    ('ps', 'Active system threads:'),
    ('cap', 'Shell Process Capability Slots Layout:'),
    ('mem', 'System Telemetry Statistics:'),
    ('mem', 'System Telemetry Statistics:'),
    ('run hello', 'spawned tid='),
    ('run hello', 'spawned tid='),
    ('run ..', 'invalid program name'),
    ('run nosuch', 'not found'),
]

def read(path):
    try:
        with open(path, 'rb') as f:
            return f.read()
    except OSError:
        return b''

def normalize_reply(raw):
    r = raw.replace('\r', '')
    r = TAGGED.sub('', r)
    r = ANNOT.sub('', r)
    return r

def longest_prefix_window(view, expected):
    """longest prefix of expected present anywhere in view"""
    best = 0
    for i in range(len(view)):
        k = 0
        while i + k < len(view) and k < len(expected) and view[i + k] == expected[k]:
            k += 1
        best = max(best, k)
        if best == len(expected):
            break
    return best

NOISE_TAG = re.compile(r'\[[ A-Za-z#][A-Za-z0-9#_ ./+\-]{0,31}\][^\n]*')
NOISE_ANNOT = re.compile(r'\d{1,3}(?::\d{1,3})*[.,]\d{1,3}s: [^\n]*')

def noise_only_gap(gap):
    r = NOISE_TAG.sub('', gap)
    r = NOISE_ANNOT.sub('', r)
    r = re.sub(r'\s', '', r)
    return len(r) == 0

def find_response_end(view, expected):
    """Replicates gate's Find-ShellResponseEnd: contiguous, else one bounded
    bisection (both fragments >=3, gap <=1024B of noise-only bytes)."""
    i = view.find(expected)
    if i >= 0:
        return i + len(expected)
    if len(expected) < 6:
        return -1
    for sp in range(3, len(expected) - 2):
        prefix, suffix = expected[:sp], expected[sp:]
        p = view.find(prefix)
        while p >= 0:
            lo = p + len(prefix) + 1
            hi = min(len(view), p + len(prefix) + 1024)
            s = view.find(suffix, lo)
            while 0 <= s <= hi:
                if noise_only_gap(view[lo:s]):
                    return s + len(suffix)
                s = view.find(suffix, s + 1)
            p = view.find(prefix, p + 1)
    return -1

def analyze(run_dir):
    out = {'run': os.path.basename(run_dir)}
    root = run_dir
    for sub in sorted(os.listdir(run_dir)):
        if sub.startswith('profile-'):
            root = os.path.join(run_dir, sub)
    serial_b = read(os.path.join(root, 'boot-smoke.serial.log'))
    text = serial_b.decode('utf-8', 'replace')
    cmds = read(os.path.join(root, 'boot-smoke.commands.txt')).decode('utf-8', 'replace')
    transcript = read(os.path.join(root, 'row.stdout.txt')) or read(
        os.path.join(run_dir, 'run.stdout.txt'))
    transcript = transcript.decode('utf-8', 'replace')
    out['exit'] = read(os.path.join(run_dir, 'run.exitcode')).decode('utf-8', 'replace').strip()
    if out['exit'] == '0':
        out['class'] = 'PASS'
        return out

    m = re.search(r'(?m)^\[CI-BOOT-SMOKE\] detail: (.+)$', transcript)
    out['detail'] = m.group(1).strip() if m else ''
    m = re.search(r"shell step (\d+)/(\d+) '(.*?)'", out['detail'])
    if m:
        out['stall_step'] = int(m.group(1))
        out['stall_cmd'] = m.group(3)
    steps = re.findall(r'(?m)shell (\d+)/(\d+) @([0-9.,]+)s:', transcript)
    out['last_ok_step'] = max((int(s[0]) for s in steps), default=0)
    out['serial_bytes'] = len(serial_b)
    lines = text.split('\n')

    # commands log: injections (non-nudge) + nudge count
    inj = [(t, c) for t, c in INJ.findall(cmds) if 'nudge' not in c]
    out['injections'] = [c for _, c in inj]
    out['last_inject'] = inj[-1] if inj else None
    out['nudges'] = len(NUDGE.findall(cmds))

    # Find which injection corresponds to the stalled step: injections are
    # the step commands in order (index = step). The pending step's command
    # is the last non-nudge injection.
    pending_cmd = (inj[-1][1] if inj else '').strip('\r\n')
    expected = None
    for ci, (bc, be) in enumerate(BATTERY):
        if bc == pending_cmd:
            expected = be
            out['battery_idx'] = ci + 1
    out['pending_cmd'] = pending_cmd

    # Replicate the gate's reply view: normalize the WHOLE log, anchor at
    # the last 'veridian> <cmd>' echo (the prompt the pending command was
    # typed at — echoes rejoin in the normalized view even if torn raw).
    # The reply window = everything after 'veridian> ' (echo + response),
    # exactly what the matcher's $reply spans post-injection. If the echo
    # itself is torn, degrade to the longest echoed prefix >= 2 chars.
    view_all = normalize_reply(text)
    off = -1
    probe = pending_cmd
    while off < 0 and len(probe) >= 2:
        off = view_all.rfind('veridian> ' + probe)
        probe = probe[:-1]
    if off < 0:
        off = view_all.rfind('veridian> ')
    reply_view = view_all[off + 10:] if off >= 0 else view_all
    out['anchor'] = view_all[off:off + 10 + len(pending_cmd) + 4] if off >= 0 else ''
    out['reply_view_len'] = len(reply_view)
    out['norm_view_tail'] = reply_view[-160:]
    view = reply_view

    # --- last shell-path byte --------------------------------------------
    # Shell/console bytes are untagged, non-annotation, non-blank. Walk the
    # physical lines; record the last such line's END offset in the text.
    last_shell_off = -1
    pos = 0
    shell_lines = 0
    for l in lines:
        stripped = l.strip()
        if stripped and not TAGGED_LINE.match(stripped) and not ANNOT_LINE.match(stripped):
            last_shell_off = pos + len(l)
            shell_lines += 1
        pos += len(l) + 1
    out['last_shell_line_off'] = last_shell_off

    # post-stall continuity: tagged lines after the last shell byte
    after = text[last_shell_off:] if last_shell_off >= 0 else ''
    after_lines = [l for l in after.split('\n') if l.strip()]
    tag_hist = {}
    for l in after_lines:
        mm = TAGGED_LINE.match(l.strip())
        if mm:
            t = mm.group(0).strip('[] ')
            tag_hist[t] = tag_hist.get(t, 0) + 1
    out['tagged_after_last_shell'] = dict(sorted(tag_hist.items(), key=lambda kv: -kv[1]))
    out['lines_after_last_shell'] = len(after_lines)

    # kernel-side window: last 200 physical lines, tag histogram
    window = lines[-200:]
    wt = {}
    for l in window:
        mm = TAGGED_LINE.match(l.strip())
        if mm:
            t = mm.group(0).strip('[] ')
            wt[t] = wt.get(t, 0) + 1
    out['tail200_tag_hist'] = dict(sorted(wt.items(), key=lambda kv: -kv[1]))

    # targeted counts over the whole log
    pats = {
        'FAULT_PF': r'\[FAULT\]|\[#PF', 'FATAL': r'\[FATAL\]', 'SCHED': r'\[SCHED\]',
        'SYSCALL': r'\[SYSCALL\]', 'registry': r'\[registry', 'spawn_srv': r'spawn-srv',
        'stale_frame': r'stale receiver frame|receiver frame stale|no saved syscall frame',
        'AI_DAEMON': r'\[AI-DAEMON\]', 'L04': r'L04-DIAG', 'SMP': r'\[SMP\]',
        'exec': r'\[exec\]|exec service|spawned tid=', 'console_srv': r'console-srv',
        'init_tx': r'\[init-tx\]', 'reg_doomed': r'reg-doomed|call timed out|not waiting',
    }
    out['tag_counts'] = {k: len(re.findall(p, text)) for k, p in pats.items() if re.findall(p, text)}

    # nearest spawn/registry/exec exchange before the stall (in last 200 lines)
    exch = [l.strip()[:140] for l in window if re.search(
        r'exec|registry|spawned tid=|spawn-srv|tcb-child|SCHED.*[Cc]reated', l)]
    out['tail_exchanges'] = exch[-6:]

    # unterminated tail (the literal mid-print cut)
    nl = text.rfind('\n')
    tail = text[nl + 1:]
    out['unterminated_tail'] = tail[:140]

    # last 8 nonblank physical lines
    out['log_tail'] = [l for l in lines if l.strip()][-8:]

    # --- classification ----------------------------------------------------
    if not out.get('stall_step'):
        out['class'] = 'BOOT-FAIL(before shell phase)' if '[init]' in text else 'INFRA'
        return out
    if expected is None:
        out['class'] = 'UNKNOWN-STEP'
        return out
    lp = longest_prefix_window(view, expected)
    out['expected_len'] = len(expected)
    out['expected_prefix_found'] = lp
    rend = find_response_end(view, expected)
    out['response_end_off'] = rend
    if rend >= 0:
        # expected bytes all present (contiguous or one bounded bisection).
        # The gate then also needs a fresh 'veridian> ' after response_end —
        # check that too before blaming the matcher.
        if 'veridian> ' in view[rend:]:
            out['class'] = 'TEAR(matcher missed; response+prompt both present)'
        else:
            out['class'] = 'TEAR-PARTIAL(response present; fresh prompt absent)'
    elif lp > 0:
        out['class'] = 'TRUE-WEDGE(mid-print cut: %d/%d expected bytes)' % (lp, len(expected))
    else:
        # nothing of the response — check whether log still grew with other
        # content (contention) vs total silence (wedge) vs shell dead
        if out['lines_after_last_shell'] > 40 or out['tagged_after_last_shell']:
            out['class'] = 'TRUE-WEDGE(shell output dead; other threads still printing)'
        else:
            out['class'] = 'TRUE-WEDGE(total silence after shell bytes)'
    return out

def main():
    d = sys.argv[1]
    runs = []
    if os.path.isdir(os.path.join(d, 'run01')):
        for sub in sorted(os.listdir(d)):
            p = os.path.join(d, sub)
            if os.path.isdir(p) and sub.startswith('run'):
                runs.append(analyze(p))
    else:
        runs.append(analyze(d))
    print(json.dumps(runs, indent=1))

if __name__ == '__main__':
    main()
