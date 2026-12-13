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

Boot-step lines (BOOT_STEP_PATTERNS, boot_status) are likewise advisory:
they cover kernel/init, Linux-guest, and virtio-blk driver guest steps
whose serial literals landed
or changed in waves 10-21 (SYS_TCB_CONFIGURE argv carriage, its wave-13
proc12 caller-space copy-in failure lines, the SYS_TCB_START error
surfacing, and the SYS_CALL/SYS_REPLY_RECV copy_to_user reports in
kernel/src/syscall/mod.rs; the InitReached vocabulary and guest-prep
entry on the relocated-GPA Linux path; the wave-14 `[HYP-LINUX] layout`
line's `acpi_rsdp=` suffix in kernel/src/arch/x86_64/vmx.rs, which
reports the guest RSDP load GPA from the shared Linux-guest
preparation; and that line's wave-15 `acpi_rsdt=` suffix reporting the
guest RSDT GPA, that line's wave-17 `acpi_fadt=` suffix reporting
the guest FADT GPA, that line's wave-21 `acpi_madt=`, `acpi_xsdt=`
and `acpi_dsdt=` suffixes reporting the guest MADT, XSDT and DSDT GPAs,
and that line's wave-24 `acpi_facs=` suffix reporting the guest FACS GPA;
all suffixes from `acpi_rsdp=` onward are now required in order, so
every pre-wave-24 shape (including the wave-21 dsdt-ending shape) no
longer counts).
Wave-15 also added the init `AGENT_ARGV` block (never
printed) and removed the sec13 `[FASTPATH]` reply-chain and
`lookup_slot_cap` debug prints; neither is patterned. Wave-16 added the
virtio-blk driver's START argv consumer (`log_delivered_argv` in
crates/virtio-blk-driver/src/main.rs), which logs the delivered
program name and the invalid-pair refusal through the libveridian
SYS_PRINT path to serial; both lines are patterned advisory (the
legacy zero pair logs nothing, so a healthy boot may carry neither).
Wave-17 moved that consumer's body into the shared libveridian helper
(`log_delivered_argv(tag, ...)` in libveridian/src/syscalls.rs) and
added the registry as a second consumer under its `[registry]` tag
(registry/src/main.rs); both lines are patterned advisory there too.
Wave-18 added llm_agent and vision_agent as third and fourth
consumers under their `[llm_agent]` / `[vision_agent]` tags
(llm_agent/src/main.rs, vision_agent/src/main.rs); both lines are
patterned advisory there too.
They are profile-dependent --
a native smp=1 log never carries the Linux-guest lines and a healthy
boot never carries the
failure-path syscall lines -- so requiring them would false-RED healthy
boots. They are surfaced found/missing and never change the verdict,
exactly like the W+X lines. Every pattern is anchored to a literal that
exists in kernel/init/driver source (pinned by test_serial_log_markers.py);
none is invented. The Linux InitReached lines use end-of-line
contains-semantics, mirroring linux_line_is_init_reached in
kernel/src/arch/x86_64/linux_boot.rs (UART lines may carry prefixes).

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

# Advisory boot-step markers (never required for GREEN; see docstring).
# Literals verified in source by test_serial_log_markers.py:
#   boot_kern_boot          kernel/src/main.rs "[KERN] VeridianOS boot"
#   boot_init_loader_*      init/src/loader.rs "[loader] virtio-blk ..."
#   boot_syscall_tcb_configure_*  kernel/src/syscall/mod.rs
#                                 SYS_TCB_CONFIGURE failure lines
#                                 (arg-block, caller copy-in, err surfacing)
#   boot_syscall_tcb_start_*      kernel/src/syscall/mod.rs SYS_TCB_START err
#   boot_syscall_*_copy_*   kernel/src/syscall/mod.rs copy_to_user failed
#   boot_linux_init_*       kernel/src/arch/x86_64/linux_boot.rs markers
#   boot_vmx_guest_prep     kernel/src/arch/x86_64/vmx.rs guest-prep entry
#   boot_vmx_linux_layout_acpi_rsdp  kernel/src/arch/x86_64/vmx.rs:1728
#                                 "[HYP-LINUX] layout ... acpi_rsdp={:#x}"
#                                 " acpi_rsdt={:#x} acpi_fadt={:#x}"
#                                 " acpi_madt={:#x} acpi_xsdt={:#x}"
#                                 " acpi_dsdt={:#x} acpi_facs={:#x}"
#                                 (wave-14 RSDP, wave-15 RSDT, wave-17
#                                 FADT, wave-21 MADT/XSDT/DSDT, wave-24
#                                 FACS suffixes; all required in order,
#                                 end-of-line)
#   boot_virtio_blk_argv      crates/virtio-blk-driver/src/main.rs:574
#                                 delegates to the shared helper under
#                                 "[virtio-blk]" (wave-16 START argv
#                                 consumer; name or <non-utf8>)
#   boot_virtio_blk_invalid_argv_pair  same delegation site
#                                 "[virtio-blk] invalid argv pair"
#   boot_registry_argv        registry/src/main.rs:23 delegates to
#                                 libveridian/src/syscalls.rs:420
#                                 log_delivered_argv under "[registry]"
#                                 (wave-17 second consumer; helper
#                                 prints tag + " argv=" at :437-438)
#   boot_registry_invalid_argv_pair  same delegation site
#                                 "[registry] invalid argv pair"
#                                 (helper print(tag) + suffix at :425-426)
#   boot_llm_agent_argv       llm_agent/src/main.rs:69 delegates to
#                                 libveridian/src/syscalls.rs:420
#                                 log_delivered_argv under "[llm_agent]"
#                                 (wave-18 third consumer; helper
#                                 prints tag + " argv=" at :437-438)
#   boot_llm_agent_invalid_argv_pair  same delegation site
#                                 "[llm_agent] invalid argv pair"
#                                 (helper print(tag) + suffix at :425-426)
#   boot_vision_agent_argv    vision_agent/src/main.rs:25 delegates
#                                 to the same helper under
#                                 "[vision_agent]" (wave-18 fourth
#                                 consumer; helper prints as above)
#   boot_vision_agent_invalid_argv_pair  same delegation site
#                                 "[vision_agent] invalid argv pair"
#                                 (helper print(tag) + suffix at :425-426)
BOOT_STEP_PATTERNS = {
    "boot_kern_boot": re.compile(r"^\[KERN\] VeridianOS boot[ \t]*$"),
    "boot_init_loader_virtio_spawned": re.compile(
        r"^\[loader\] virtio-blk driver spawned successfully![ \t]*$"
    ),
    "boot_syscall_tcb_configure_argblock_null": re.compile(
        r"^\[SYSCALL\] SYS_TCB_CONFIGURE: arg-block ptr is null "
        r"with non-zero length[ \t]*$"
    ),
    "boot_syscall_tcb_configure_no_current_thread": re.compile(
        r"^\[SYSCALL\] SYS_TCB_CONFIGURE: no current thread[ \t]*$"
    ),
    "boot_syscall_tcb_configure_caller_thread_not_found": re.compile(
        r"^\[SYSCALL\] SYS_TCB_CONFIGURE: caller thread not found[ \t]*$"
    ),
    "boot_syscall_tcb_configure_caller_has_no_vspace_root": re.compile(
        r"^\[SYSCALL\] SYS_TCB_CONFIGURE: caller has no VSpace root[ \t]*$"
    ),
    # Generic err-surfacing line (wave-13 proc12 copy-failure err at
    # kernel/src/syscall/mod.rs:1990 shares this prefix format with the
    # other SYS_TCB_CONFIGURE err/reason reports).
    "boot_syscall_tcb_configure_failed": re.compile(
        r"^\[SYSCALL\] SYS_TCB_CONFIGURE: .+[ \t]*$"
    ),
    "boot_syscall_tcb_start_failed": re.compile(
        r"^\[SYSCALL\] SYS_TCB_START: .+[ \t]*$"
    ),
    "boot_syscall_call_copy_to_user_failed": re.compile(
        r"^\[SYSCALL\] SYS_CALL copy_to_user failed: .+[ \t]*$"
    ),
    "boot_syscall_reply_recv_copy_to_user_failed": re.compile(
        r"^\[SYSCALL\] SYS_REPLY_RECV copy_to_user failed: .+[ \t]*$"
    ),
    "boot_linux_init_kernel_marker": re.compile(
        r"^.*Run /init as init process[ \t]*$"
    ),
    "boot_linux_init_guest_marker": re.compile(
        r"^.*VeridianOS Linux guest init reached[ \t]*$"
    ),
    "boot_vmx_guest_prep_entry": re.compile(
        r"^\[SVM DEBUG\] build_prepared_linux_guest entry[ \t]*$"
    ),
    # Wave-14: the pre-existing [HYP-LINUX] layout line gained an
    # " acpi_rsdp={:#x}" suffix reporting LINUX_GUEST_RSDP_GPA.
    # Wave-15: the same line gained a further " acpi_rsdt={:#x}"
    # suffix reporting LINUX_GUEST_RSDT_GPA (vmx.rs:1687 at the
    # wave-15 pin). Both suffixes are required so the pre-wave-14
    # line (no acpi_rsdp field) and the wave-14 line (no acpi_rsdt
    # field) do not count. The wave-14 key name is retained.
    # Wave-17: the same line gained " acpi_fadt={:#x}" reporting
    # LINUX_GUEST_FADT_GPA (vmx.rs:1697 at the wave-17 pin); it was
    # admitted optionally then so the pre-wave-17 rsdt-only shape
    # still counted.
    # Wave-21 (Lane 4): the same line gained " acpi_madt={:#x}
    # acpi_xsdt={:#x} acpi_dsdt={:#x}" reporting LINUX_GUEST_MADT_GPA,
    # LINUX_GUEST_XSDT_GPA and LINUX_GUEST_DSDT_GPA. All suffixes
    # from acpi_rsdp= onward are now required in order after
    # acpi_fadt=, still anchored end-of-line, so every pre-wave-21
    # shape (rsdt-only and fadt-ending) no longer counts.
    # Wave-24 (Lane 4): the same line gained a further
    # " acpi_facs={:#x}" reporting LINUX_GUEST_FACS_GPA, required
    # after acpi_dsdt= and still anchored end-of-line, so the
    # wave-21 dsdt-ending shape no longer counts.
    "boot_vmx_linux_layout_acpi_rsdp": re.compile(
        r"^\[HYP-LINUX\] layout boot_params=0x[0-9a-fA-F]+ "
        r"cmdline=0x[0-9a-fA-F]+\+\d+ kernel=0x[0-9a-fA-F]+\+\d+ "
        r"initramfs=.+\+\d+ acpi_rsdp=0x[0-9a-fA-F]+ "
        r"acpi_rsdt=0x[0-9a-fA-F]+ acpi_fadt=0x[0-9a-fA-F]+ "
        r"acpi_madt=0x[0-9a-fA-F]+ acpi_xsdt=0x[0-9a-fA-F]+ "
        r"acpi_dsdt=0x[0-9a-fA-F]+ "
        r"acpi_facs=0x[0-9a-fA-F]+[ \t]*$"
    ),
    # Wave-16: the virtio-blk driver's START argv consumer logs
    # through libveridian print (SYS_PRINT to kernel serial).
    # Wave-17: the body moved into the shared helper
    # (log_delivered_argv(tag, ...) at libveridian/src/syscalls.rs:420,
    # print(tag) + suffix prints at :425-426, :437-438 and :443-444);
    # the driver delegates under its tag at
    # crates/virtio-blk-driver/src/main.rs:574. Composed lines:
    # "[virtio-blk] argv=" + name or "[virtio-blk] argv=<non-utf8>"
    # -- one pattern covers both suffixes -- plus the invalid-pair
    # refusal, mirroring the SYS_TCB_CONFIGURE failure lines. The
    # legacy zero pair returns silently, so healthy boots may
    # carry neither line; advisory only, never required.
    "boot_virtio_blk_argv": re.compile(
        r"^\[virtio-blk\] argv=.*[ \t]*$"
    ),
    "boot_virtio_blk_invalid_argv_pair": re.compile(
        r"^\[virtio-blk\] invalid argv pair[ \t]*$"
    ),
    # Wave-17: the registry is the shared helper's second consumer
    # (log_delivered_argv("[registry]", ...) at
    # registry/src/main.rs:23; helper body as above). Composed
    # lines mirror the virtio-blk pair under the "[registry]" tag:
    # "[registry] argv=" + name / "<non-utf8>" variant, and the
    # invalid-pair refusal. The legacy zero pair returns silently,
    # so a healthy boot may carry neither; advisory only.
    "boot_registry_argv": re.compile(
        r"^\[registry\] argv=.*[ \t]*$"
    ),
    "boot_registry_invalid_argv_pair": re.compile(
        r"^\[registry\] invalid argv pair[ \t]*$"
    ),
    # Wave-18: llm_agent and vision_agent are the shared helper's
    # third and fourth consumers
    # (libveridian::syscalls::log_delivered_argv("[llm_agent]", ...)
    # at llm_agent/src/main.rs:69 and "[vision_agent]" at
    # vision_agent/src/main.rs:25; helper body as above). Composed
    # lines mirror the registry pair under each agent's tag:
    # "[llm_agent] argv=" + name / "<non-utf8>" variant, and the
    # invalid-pair refusal. The legacy zero pair returns silently,
    # so a healthy boot may carry neither; advisory only.
    "boot_llm_agent_argv": re.compile(
        r"^\[llm_agent\] argv=.*[ \t]*$"
    ),
    "boot_llm_agent_invalid_argv_pair": re.compile(
        r"^\[llm_agent\] invalid argv pair[ \t]*$"
    ),
    "boot_vision_agent_argv": re.compile(
        r"^\[vision_agent\] argv=.*[ \t]*$"
    ),
    "boot_vision_agent_invalid_argv_pair": re.compile(
        r"^\[vision_agent\] invalid argv pair[ \t]*$"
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


def _split_lines(text):
    """Split on LF only, stripping one trailing CR per line (CRLF logs).

    Deliberately not str.splitlines(): that also splits on VT, FF,
    FS/GS/RS, NEL and U+2028/U+2029, so garbage bytes containing one
    of those separators could forge an anchored marker line out of a
    longer physical line and turn RED evidence GREEN. Serial logs are
    LF- or CRLF-terminated; anything else stays part of its line and
    fails the anchored patterns (fail closed).
    """
    return [line[:-1] if line.endswith("\r") else line
            for line in text.split("\n")]


def parse_serial_log(text):
    """Return marker/boot-step presence and [PTE-AUDIT] findings."""
    lines = _split_lines(text)
    markers = {
        name: any(pat.match(line) for line in lines)
        for name, pat in MARKER_PATTERNS.items()
    }
    boot_markers = {
        name: any(pat.match(line) for line in lines)
        for name, pat in BOOT_STEP_PATTERNS.items()
    }
    boot_found = sum(boot_markers.values())
    if boot_found == 0:
        boot_status = "absent"
    elif boot_found == len(BOOT_STEP_PATTERNS):
        boot_status = "complete"
    else:
        boot_status = "partial"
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
        "boot_markers": boot_markers,
        "boot_markers_found": boot_found,
        "boot_status": boot_status,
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
    for line in _split_lines(text):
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
    for name in BOOT_STEP_PATTERNS:
        lines.append(
            f"{name}={'found' if parsed['boot_markers'][name] else 'missing'}"
        )
    lines.append(
        f"boot_markers_found={parsed['boot_markers_found']}/{len(BOOT_STEP_PATTERNS)}"
    )
    lines.append(f"boot_status={parsed['boot_status']}")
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
