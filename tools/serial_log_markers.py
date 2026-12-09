#!/usr/bin/env python3
"""Serial-log marker parser for the smp=1 first-boot profile (stdlib only).

Implements the evidence check from
docs/validation/2026-12-09-boot-qemu-runbook-solo-4531a4be9.md sec.2,
mirroring tools/phase2_boot_run.sh green_check() for smp=1:

  * all three anchored serial markers present, and
  * sidecar exit status 124 (`timeout --foreground 90s ...` killed QEMU
    while the booted kernel idled -- timeout-idle is success, sec.1.3/2).

W+X lines are the `[PTE-AUDIT]` serial report of shared/src/pte_audit.rs
(write_report). They are surfaced as warnings (wx_status); they do not
change the smp=1 verdict, because phase2_boot_run.sh does not check them
and the audit has no guest call site at the pin (runbook sec.4/5).

Verdicts: GREEN (markers + exit 124), RED (marker missing or exit != 124),
INCOMPLETE (no sidecar supplied -- fail closed, never guess timeout state).

CLI exit codes: 0 = GREEN, 1 = RED/INCOMPLETE, 2 = usage or unreadable input.
Output is stable key=value lines so shell wrappers can grep it.
"""

import argparse
import re
import sys

MARKER_PATTERNS = {
    "marker_r02bi3b": re.compile(
        r"^\[R02BI3B\] smp=1 semantics BspOnly mask=0x1 zero AP targets[ \t]*$"
    ),
    "marker_r02bi3af0": re.compile(
        r"^\[R02BI3AF0\] BSP-only before INIT[ \t]*$"
    ),
    "marker_r02bi1_topology": re.compile(
        r"^\[R02BI1\] topology frozen .*compatibility=BspOnly[ \t]*$"
    ),
}

WX_HEADER = re.compile(
    r"^\[PTE-AUDIT\] (\S+) (0x[0-9a-fA-F]+)-(0x[0-9a-fA-F]+): "
    r"(\d+) W\+X violation\(s\), (\d+) unreadable table\(s\)[ \t]*$"
)
WX_VIOL = re.compile(
    r"^\[PTE-AUDIT\] VIOL virt=(0x[0-9a-fA-F]+) phys=(0x[0-9a-fA-F]+) "
    r"entry=(0x[0-9a-fA-F]+)[ \t]*$"
)
WX_VERDICT = re.compile(r"^\[PTE-AUDIT\] (\S+): (PASS|FAIL)[ \t]*$")

SIDECAR_KEYS = ("iter1_exit_status", "exit_status")
SIDECAR_TIMEOUT_KEYS = ("iter1_timeout_status", "timeout_status")


def parse_serial_log(text):
    """Return marker presence and [PTE-AUDIT] findings for serial log text."""
    lines = text.splitlines()
    markers = {
        name: any(pat.match(line) for line in lines)
        for name, pat in MARKER_PATTERNS.items()
    }
    wx_headers = []
    wx_viol_lines = 0
    wx_verdicts = {}
    for line in lines:
        m = WX_HEADER.match(line)
        if m:
            wx_headers.append(
                {
                    "label": m.group(1),
                    "start": m.group(2),
                    "end": m.group(3),
                    "violations": int(m.group(4)),
                    "unreadable": int(m.group(5)),
                }
            )
            continue
        if WX_VIOL.match(line):
            wx_viol_lines += 1
            continue
        m = WX_VERDICT.match(line)
        if m:
            wx_verdicts[m.group(1)] = m.group(2)
    total_violations = sum(h["violations"] for h in wx_headers)
    total_unreadable = sum(h["unreadable"] for h in wx_headers)
    if not wx_headers and not wx_verdicts and wx_viol_lines == 0:
        wx_status = "absent"
    elif total_unreadable > 0:
        wx_status = "unreadable"
    elif total_violations > 0 or "FAIL" in wx_verdicts.values():
        wx_status = "violations"
    else:
        wx_status = "clean"
    return {
        "markers": markers,
        "markers_found": sum(markers.values()),
        "wx_headers": wx_headers,
        "wx_viol_lines": wx_viol_lines,
        "wx_verdicts": wx_verdicts,
        "wx_violation_total": total_violations,
        "wx_unreadable_total": total_unreadable,
        "wx_status": wx_status,
    }


def parse_sidecar(text):
    """Parse key=value sidecar text; iter1_* keys win over overall keys."""
    fields = {}
    for line in text.splitlines():
        if "=" in line:
            key, _, value = line.partition("=")
            fields[key.strip()] = value.strip()
    exit_status = None
    for key in SIDECAR_KEYS:
        if key in fields:
            try:
                exit_status = int(fields[key])
            except ValueError:
                exit_status = None
            break
    timeout_status = None
    for key in SIDECAR_TIMEOUT_KEYS:
        if key in fields:
            timeout_status = fields[key]
            break
    if timeout_status is None and exit_status is not None:
        timeout_status = "timed_out" if exit_status == 124 else "not_timed_out"
    return {"exit_status": exit_status, "timeout_status": timeout_status}


def classify(parsed, sidecar):
    """GREEN only with all markers and sidecar exit 124 (timeout-idle)."""
    if sidecar is None:
        return "INCOMPLETE"
    if parsed["markers_found"] == len(MARKER_PATTERNS) and sidecar["exit_status"] == 124:
        return "GREEN"
    return "RED"


def render(parsed, sidecar, verdict):
    lines = []
    for name in MARKER_PATTERNS:
        lines.append(f"{name}={'found' if parsed['markers'][name] else 'missing'}")
    lines.append(f"markers_found={parsed['markers_found']}/{len(MARKER_PATTERNS)}")
    if sidecar is None:
        lines.append("sidecar_exit_status=none")
        lines.append("sidecar_timeout=unknown")
    else:
        exit_status = sidecar["exit_status"]
        lines.append(
            f"sidecar_exit_status={exit_status if exit_status is not None else 'none'}"
        )
        lines.append(f"sidecar_timeout={sidecar['timeout_status'] or 'unknown'}")
    lines.append(f"wx_header_count={len(parsed['wx_headers'])}")
    lines.append(f"wx_violation_total={parsed['wx_violation_total']}")
    lines.append(f"wx_unreadable_total={parsed['wx_unreadable_total']}")
    lines.append(f"wx_viol_lines={parsed['wx_viol_lines']}")
    for label in sorted(parsed["wx_verdicts"]):
        lines.append(f"wx_verdict_{label}={parsed['wx_verdicts'][label]}")
    lines.append(f"wx_status={parsed['wx_status']}")
    lines.append(f"verdict={verdict}")
    return "\n".join(lines) + "\n"


def main(argv=None):
    parser = argparse.ArgumentParser(
        description="Parse smp=1 boot markers, sidecar timeout state, and W+X lines."
    )
    parser.add_argument("--log", required=True, help="serial log path")
    parser.add_argument("--sidecar", help=".cmd.txt sidecar path (optional)")
    parser.add_argument("--smp", default="1", help="only smp=1 is supported")
    args = parser.parse_args(argv)
    if args.smp != "1":
        parser.error("only --smp 1 is supported by this parser")
    try:
        with open(args.log, encoding="utf-8", errors="replace") as fh:
            log_text = fh.read()
    except OSError as exc:
        print(f"serial_log_markers: cannot read log: {exc}", file=sys.stderr)
        return 2
    sidecar = None
    if args.sidecar:
        try:
            with open(args.sidecar, encoding="utf-8", errors="replace") as fh:
                sidecar = parse_sidecar(fh.read())
        except OSError as exc:
            print(f"serial_log_markers: cannot read sidecar: {exc}", file=sys.stderr)
            return 2
    parsed = parse_serial_log(log_text)
    verdict = classify(parsed, sidecar)
    sys.stdout.write(render(parsed, sidecar, verdict))
    return 0 if verdict == "GREEN" else 1


if __name__ == "__main__":
    sys.exit(main())
