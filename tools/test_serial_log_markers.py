#!/usr/bin/env python3
"""Fixture-based unit tests for tools/serial_log_markers.py (stdlib only).

Run: python3 tools/test_serial_log_markers.py
Fixtures are synthetic serial logs in memory / temp files; no QEMU needed
and no boot evidence is claimed -- they pin parser semantics only.
"""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import serial_log_markers as slm

GREEN_LOG = """\
[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets
[R02BI3AF0] BSP-only before INIT
[R02BI1] topology frozen cpus=1 compatibility=BspOnly
"""
GREEN_SIDECAR = "iter1_exit_status=124\niter1_timeout_status=timed_out\n"

# Advisory boot-step lines (waves 10-21 literals; see
# serial_log_markers.BOOT_STEP_PATTERNS). Synthetic fixtures only.
BOOT_LOG = """\
[KERN] VeridianOS boot
[loader] virtio-blk driver spawned successfully!
[SYSCALL] SYS_TCB_CONFIGURE: arg-block ptr is null with non-zero length
[SYSCALL] SYS_TCB_CONFIGURE: no current thread
[SYSCALL] SYS_TCB_CONFIGURE: caller thread not found
[SYSCALL] SYS_TCB_CONFIGURE: caller has no VSpace root
[SYSCALL] SYS_TCB_CONFIGURE: arg-block copy failed in caller VSpace
[SYSCALL] SYS_TCB_START: target thread is not configured
[SYSCALL] SYS_CALL copy_to_user failed: receiver has no VSpace
[SYSCALL] SYS_REPLY_RECV copy_to_user failed: target has no VSpace
Run /init as init process
VeridianOS Linux guest init reached
[SVM DEBUG] build_prepared_linux_guest entry
[HYP-LINUX] layout boot_params=0x91000 cmdline=0x98000+42 kernel=0x1000000+12345 initramfs=None+0 acpi_rsdp=0xe0000 acpi_rsdt=0xe0030 acpi_fadt=0xe0060 acpi_madt=0xe0140 acpi_xsdt=0xe0180 acpi_dsdt=0xe01c0 acpi_facs=0xe0208
[virtio-blk] argv=virtio-blk
[virtio-blk] invalid argv pair
[registry] argv=agent
[registry] invalid argv pair
[llm_agent] argv=agent
[llm_agent] invalid argv pair
[vision_agent] argv=agent
[vision_agent] invalid argv pair
"""

# Wave-37 census gap (Lane 6): boot_vfs_server notices and the
# validate_console_and_shell step lines in init/src/main.rs. Every
# literal below is present in that source body (pinned in
# VfsShellNoticeTests) but has no BOOT_STEP_PATTERNS entry in
# serial_log_markers.py, so a log carrying them earns no boot-step
# credit and the verdict stays governed by the three core markers
# plus the sidecar exit status, per the parser contract. The
# NOT-started line is composed in source from a prefix print plus a
# per-step suffix print; the fixture lines below are the composed
# serial lines. Synthetic fixtures only.
VFS_SHELL_NOTICES = "".join((
    "[init] VFS server constructed and retained "
    "(seam B2: no transport yet)\n",
    "[init] VFS server task spawned "
    "(seam B2: no transport or grant yet)\n",
    "[init] VFS server NOT started: stopped at endpoint retype\n",
    "[init] VFS server NOT started: stopped at "
    "server construction failed\n",
    "[init] VFS server NOT started: stopped at task spawn failed\n",
    "[init] VFS server NOT started: stopped at "
    "shell cap grant (seam B2)\n",
    "[init] VFS server NOT started: stopped at "
    "readiness publish (seam B2)\n",
    "[init] VFS fallback: shell ls/cat report VFS unavailable "
    "(explicit, by design)\n",
    "[init] VFS server task spawned\n",
    "[init] --- Phase 6: Console Server & Interactive Shell ---\n",
    "[init] Help command verified!\n",
    "[init] UNVERIFIED: no shell help output observed "
    "(likely consumed by console-srv, expected behavior in "
    "Phase 6)\n",
    "[init] Telemetry command verified!\n",
    "[init] UNVERIFIED: no shell telemetry output observed "
    "(likely consumed by console-srv, expected behavior in "
    "Phase 6)\n",
    "[init] Console Server & Shell validation successful!\n",
    "[init] Console Server & Shell validation UNVERIFIED "
    "(shell ran; output went to console-srv); continuing\n",
))


# Wave-39 grant/ready step pin (Lane 6): the boot_vfs_server plan
# stops at the GrantShellCap and MarkReady steps (Step::GrantShellCap
# and Step::MarkReady both map to StepOutcome::SeamBlocked in
# init/src/main.rs), and each stop prints the shared NOT-started
# prefix plus that step's suffix. The variant names themselves are
# Rust identifiers and are never printed; neither suffix has a
# BOOT_STEP_PATTERNS entry, so both lines earn zero boot-step credit
# and the verdict stays governed by the three core markers plus the
# sidecar exit status, per the parser contract in
# serial_log_markers.py (classify ignores boot markers entirely).
# Synthetic fixtures only.
GRANT_READY_STOPS = (
    "[init] VFS server NOT started: stopped at "
    "shell cap grant (seam B2)\n"
    "[init] VFS server NOT started: stopped at "
    "readiness publish (seam B2)\n"
)


# Wave-40 grant-success pin (Lane 6): on the success path the
# boot_vfs_server plan completes (GrantShellCap mints both shell
# caps, MarkReady publishes Ready), guest_route returns
# Route::Server, and the closing match in init/src/main.rs prints
# the plain spawned notice below. The SpawnTask step prints the
# same text earlier in the plan, so a successful boot log can
# carry the line twice. Neither print has a BOOT_STEP_PATTERNS
# entry, so the composed line earns zero boot-step credit and the
# verdict stays governed by the three core markers plus the
# sidecar exit status, per the parser contract in
# serial_log_markers.py (classify ignores boot markers entirely).
# The NOT-started prefix is the first of two prints on the
# fallback path (prefix plus per-step suffix); the prefix alone,
# as a complete serial line, earns nothing either. Composed
# current stop lines use the refused suffixes from the same body.
# Synthetic fixtures only.
ROUTE_SERVER_SPAWNED = "[init] VFS server task spawned\n"
NOT_STARTED_PREFIX_LINE = "[init] VFS server NOT started: stopped at \n"
GRANT_READY_STOPS_CURRENT = (
    "[init] VFS server NOT started: stopped at "
    "shell cap grant refused\n"
    "[init] VFS server NOT started: stopped at "
    "readiness publish refused\n"
)


# Wave-41 success-sequence pin (Lane 6): the composed boot_vfs_server
# success path in init/src/main.rs prints, in source order, the bare
# constructed line (Step::ConstructServer arm), the SpawnTask spawned
# line, the shell-caps-granted line (Step::GrantShellCap arm), and --
# after the plan loop, on Route::Server -- the spawned line again.
# The bare constructed line carries no seam suffix (unlike the
# wave-37 fixture variant in VFS_SHELL_NOTICES), and the caps-granted
# line was previously pinned as a source literal only, never fed to
# the parser as a composed line. Neither line has a
# BOOT_STEP_PATTERNS entry, so the sequence earns zero boot-step
# credit and the verdict stays governed by the three core markers
# plus the sidecar exit status, per the parser contract in
# serial_log_markers.py (classify ignores boot markers entirely).
# The serve entry vfs_server_thread_entry (and vfs_server_serve_one)
# prints nothing at all, so no composed serve-entry line exists to
# pin; that silence is pinned on the source slice instead (see
# BootVfsSuccessSequenceTests). Synthetic fixtures only.
VFS_SUCCESS_SEQUENCE = (
    "[init] VFS server constructed and retained\n"
    "[init] VFS server task spawned\n"
    "[init] VFS shell caps granted (slots 12/13)\n"
    "[init] VFS server task spawned\n"
)


# Wave-41 grant-refusal sequence pin (Lane 6): the Step::GrantShellCap
# arm in init/src/main.rs mints the shell endpoint cap into slot 12
# and the reply cap into slot 13; when the slot-12 mint landed and
# the slot-13 mint refused, the wave-41 cleanup revokes the request
# parent (cnode_revoke on CPTR_VFS_ENDPOINT) so the minted shell
# child is swept with it. The cleanup itself prints nothing, so the
# partial-grant refusal is serially identical to an earlier refusal
# (reply retype or first mint): constructed, spawned, then the
# NOT-started prefix plus the grant-refused suffix, then the
# fallback line -- and never a caps-granted line. The readiness
# refusal instead follows a successful grant, so its composed
# sequence carries the caps-granted line before the NOT-started
# prefix plus the readiness-refused suffix and the fallback line.
# Previously only the bare refused stop lines were fed to the
# parser (GRANT_READY_STOPS_CURRENT), never these full sequences.
# No line here has a BOOT_STEP_PATTERNS entry, so each sequence
# earns zero boot-step credit and the verdict stays governed by
# the three core markers plus the sidecar exit status, per the
# parser contract in serial_log_markers.py (classify ignores boot
# markers entirely; the pattern census stays at 22 keys).
# Synthetic fixtures only.
PARTIAL_GRANT_REFUSAL_SEQUENCE = (
    "[init] VFS server constructed and retained\n"
    "[init] VFS server task spawned\n"
    "[init] VFS server NOT started: stopped at "
    "shell cap grant refused\n"
    "[init] VFS fallback: shell ls/cat report VFS unavailable "
    "(explicit, by design)\n"
)
GRANT_THEN_READINESS_REFUSAL_SEQUENCE = (
    "[init] VFS server constructed and retained\n"
    "[init] VFS server task spawned\n"
    "[init] VFS shell caps granted (slots 12/13)\n"
    "[init] VFS server NOT started: stopped at "
    "readiness publish refused\n"
    "[init] VFS fallback: shell ls/cat report VFS unavailable "
    "(explicit, by design)\n"
)


# Wave-42 shell-door notice pin (Lane 6): the ls/cat arms in
# init/src/main.rs execute_command frame a VFS door attempt first
# (ReadDir for ls, Open for cat) and fail closed to the
# shell_filecmds conditional/error notices on every non-success
# outcome. The cat arm prints the conditional notice
# unconditionally on Ok(parse_cat) (main.rs write_conditional
# b"cat"); the ls arm prints it only when the door reply did not
# yield a decoded entry (main.rs write_conditional b"ls"). A
# printable cmd token passes emit_display verbatim, so the
# composed lines are "<cmd>" plus the suffix literal in
# shell_filecmds::write_conditional; parse failures compose the
# usage/missing-path lines via shell_filecmds::write_error.
# No line here has a BOOT_STEP_PATTERNS entry, so the notices
# earn zero boot-step credit and the verdict stays governed by
# the three core markers plus the sidecar exit status, per the
# parser contract in serial_log_markers.py (classify ignores
# boot markers entirely; the pattern census stays at 22 keys).
# Synthetic fixtures only.
SHELL_DOOR_NOTICES = (
    "cat: VFS unavailable in this build (guest end-to-end "
    "is conditional).\n"
    "ls: VFS unavailable in this build (guest end-to-end "
    "is conditional).\n"
    "cat: missing path. Usage: cat <path>\n"
    "Usage: cat <path>\n"
    "Usage: ls [path]\n"
)


# Lane 6 (boot44) write_error pin: shell_filecmds::write_error's
# generic branch composes "<cmd>: <path>: <reason>" (cmd/path
# display-sanitized, reason suffix byte-exact) for every
# FileCmdError outside Usage/MissingPath. The six reason
# suffixes below are pinned verbatim in
# ShellWriteErrorNoticeTests; guest parse failures compose the
# InvalidPath line today, the rest compose through the same
# writer via the run_ls/run_cat host binding. Like the door
# notices above, no line here has a BOOT_STEP_PATTERNS entry.
# Synthetic fixtures only.
WRITE_ERROR_NOTICES = (
    "ls: /nope: No such file or directory\n"
    "ls: /file: Not a directory\n"
    "cat: /d: Is a directory\n"
    "cat: /secret: Permission denied\n"
    "ls: /bad: Invalid path\n"
    "cat: /f: I/O error\n"
)


# Lane 6 (wave47) pre-write-door baseline pin: there is no `write`
# shell verb today -- no parse_write/usage_write/run_write and no
# HELP_WRITE in shell_filecmds.rs, and no b"write" dispatch or help
# entry in execute_command (init/src/main.rs). The denied-error line
# below is the composition write_error's generic branch would emit
# for cmd b"write" + path /secret + the Denied reason suffix
# (": Permission denied", pinned in ShellWriteErrorNoticeTests):
# "<cmd>: <path>: <reason>" with the cmd token swapped from cat to
# write. No source caller composes it today; it is pinned so the
# write door's landing flips this baseline deliberately. Like the
# notices above, it has no BOOT_STEP_PATTERNS entry.
# Synthetic fixtures only.
WRITE_DENIED_NOTICE = "write: /secret: Permission denied\n"


def verdict_of(log, sidecar_text):
    parsed = slm.parse_serial_log(log)
    sidecar = slm.parse_sidecar(sidecar_text) if sidecar_text is not None else None
    return slm.classify(parsed, sidecar), parsed, sidecar


class MarkerTests(unittest.TestCase):
    def test_all_three_markers_detected(self):
        verdict, parsed, _ = verdict_of(GREEN_LOG, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 3)
        self.assertTrue(all(parsed["markers"].values()))
        self.assertEqual(verdict, "GREEN")

    def test_missing_one_marker_is_red(self):
        log = GREEN_LOG.replace("[R02BI3AF0] BSP-only before INIT\n", "")
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 2)
        self.assertFalse(parsed["markers"]["marker_r02bi3af0"])
        self.assertEqual(verdict, "RED")

    def test_unanchored_expectation_text_is_not_evidence(self):
        log = (
            "note: [R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets\n"
            "BSP-only before INIT\n"
            "[R02BI1] topology frozen cpus=1 compatibility=BspOnly extra\n"
        )
        _, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 0)

    def test_topology_marker_requires_bsp_only_compatibility(self):
        log = GREEN_LOG.replace("compatibility=BspOnly", "compatibility=Online")
        _, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertFalse(parsed["markers"]["marker_r02bi1_topology"])


class TimeoutSemanticsTests(unittest.TestCase):
    def test_exit_124_is_timeout_idle_success(self):
        verdict, _, sidecar = verdict_of(GREEN_LOG, GREEN_SIDECAR)
        self.assertEqual(sidecar["exit_status"], 124)
        self.assertEqual(sidecar["timeout_status"], "timed_out")
        self.assertEqual(verdict, "GREEN")

    def test_non_124_exit_is_red_even_with_markers(self):
        verdict, _, sidecar = verdict_of(
            GREEN_LOG, "iter1_exit_status=1\niter1_timeout_status=not_timed_out\n"
        )
        self.assertEqual(sidecar["timeout_status"], "not_timed_out")
        self.assertEqual(verdict, "RED")

    def test_missing_sidecar_is_incomplete_never_guessed(self):
        verdict, _, sidecar = verdict_of(GREEN_LOG, None)
        self.assertIsNone(sidecar)
        self.assertEqual(verdict, "INCOMPLETE")

    def test_overall_exit_status_used_when_iter1_absent(self):
        verdict, _, sidecar = verdict_of(
            GREEN_LOG, "exit_status=124\ntimeout_status=timed_out\n"
        )
        self.assertEqual(sidecar["exit_status"], 124)
        self.assertEqual(verdict, "GREEN")

    def test_timeout_status_derived_from_exit_124(self):
        _, _, sidecar = verdict_of(GREEN_LOG, "iter1_exit_status=124\n")
        self.assertEqual(sidecar["timeout_status"], "timed_out")


class WxAuditTests(unittest.TestCase):
    WX_FAIL_LOG = GREEN_LOG + (
        "[PTE-AUDIT] identity 0x0-0x100000000: 2 W+X violation(s), 0 unreadable table(s)\n"
        "[PTE-AUDIT] VIOL virt=0x0 phys=0x0 entry=0x83\n"
        "[PTE-AUDIT] VIOL virt=0x200000 phys=0x200000 entry=0x200083\n"
        "[PTE-AUDIT] identity: FAIL\n"
    )
    WX_PASS_LOG = GREEN_LOG + (
        "[PTE-AUDIT] kernel 0xffffffffffff80000000-0xffffffff00000000: 0 W+X violation(s), 0 unreadable table(s)\n"
        "[PTE-AUDIT] kernel: PASS\n"
    )

    def test_wx_violations_surfaced_and_verdict_stays_marker_based(self):
        verdict, parsed, _ = verdict_of(self.WX_FAIL_LOG, GREEN_SIDECAR)
        self.assertEqual(parsed["wx_violation_total"], 2)
        self.assertEqual(parsed["wx_viol_lines"], 2)
        self.assertEqual(parsed["wx_verdicts"], {"identity": "FAIL"})
        self.assertEqual(parsed["wx_status"], "violations")
        self.assertEqual(verdict, "GREEN")

    def test_wx_clean_pass(self):
        _, parsed, _ = verdict_of(self.WX_PASS_LOG, GREEN_SIDECAR)
        self.assertEqual(parsed["wx_status"], "clean")
        self.assertEqual(parsed["wx_violation_total"], 0)
        self.assertEqual(parsed["wx_verdicts"], {"kernel": "PASS"})

    def test_wx_absent_when_no_audit_lines(self):
        _, parsed, _ = verdict_of(GREEN_LOG, GREEN_SIDECAR)
        self.assertEqual(parsed["wx_status"], "absent")
        self.assertEqual(parsed["wx_headers"], [])

    def test_wx_unreadable_tables_fail_closed(self):
        log = GREEN_LOG + (
            "[PTE-AUDIT] identity 0x0-0x100000000: 0 W+X violation(s), 1 unreadable table(s)\n"
            "[PTE-AUDIT] identity: FAIL\n"
        )
        _, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["wx_unreadable_total"], 1)
        self.assertEqual(parsed["wx_status"], "unreadable")


class BootStepMarkerTests(unittest.TestCase):
    def test_all_boot_step_markers_detected(self):
        verdict, parsed, _ = verdict_of(GREEN_LOG + BOOT_LOG, GREEN_SIDECAR)
        self.assertEqual(parsed["boot_markers_found"], 22)
        self.assertTrue(all(parsed["boot_markers"].values()))
        self.assertEqual(parsed["boot_status"], "complete")
        self.assertEqual(verdict, "GREEN")

    def test_wave16_virtio_blk_argv_lines_matched(self):
        # Wave-16 (760849380..3565bb746) added the driver's START
        # argv consumer (log_delivered_argv in
        # crates/virtio-blk-driver/src/main.rs): the delivered name
        # is logged as "[virtio-blk] argv=" + name, the non-UTF8 arm
        # as "[virtio-blk] argv=<non-utf8>", and an invalid pair as
        # "[virtio-blk] invalid argv pair" -- all via libveridian
        # print (SYS_PRINT to kernel serial). Both new lines fit the
        # advisory purpose (step reached / failure diagnosed), so
        # they are patterned, not excluded; the legacy zero pair
        # prints nothing, so neither is ever required.
        root = Path(__file__).resolve().parent.parent
        # Wave-17 flip: the print bodies moved into the shared
        # libveridian helper (tag + suffix prints); the driver
        # delegates under its "[virtio-blk]" tag.
        text = (root / "libveridian/src/syscalls.rs").read_text(
            encoding="utf-8"
        )
        for literal in (
            'print(" invalid argv pair\\n");',
            'print(" argv=");',
            'print(" argv=<non-utf8>\\n");',
        ):
            self.assertIn(literal, text, f"{literal!r} not in libveridian syscalls.rs")
        drv = (root / "crates/virtio-blk-driver/src/main.rs").read_text(
            encoding="utf-8"
        )
        self.assertIn(
            'log_delivered_argv("[virtio-blk]", arg_ptr, arg_len);',
            drv,
            "driver must delegate to the shared helper under its tag",
        )
        log = GREEN_LOG + (
            "[virtio-blk] argv=virtio-blk\n"
            "[virtio-blk] invalid argv pair\n"
        )
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertTrue(parsed["boot_markers"]["boot_virtio_blk_argv"])
        self.assertTrue(
            parsed["boot_markers"]["boot_virtio_blk_invalid_argv_pair"]
        )
        self.assertEqual(verdict, "GREEN")
        # The <non-utf8> arm shares the argv= prefix and counts too.
        _, parsed, _ = verdict_of(
            GREEN_LOG + "[virtio-blk] argv=<non-utf8>\n", GREEN_SIDECAR
        )
        self.assertTrue(parsed["boot_markers"]["boot_virtio_blk_argv"])
        self.assertFalse(
            parsed["boot_markers"]["boot_virtio_blk_invalid_argv_pair"]
        )
        # Unanchored mentions are not evidence.
        _, parsed, _ = verdict_of(
            GREEN_LOG
            + "note: [virtio-blk] argv=virtio-blk\n"
            + "note: [virtio-blk] invalid argv pair\n",
            GREEN_SIDECAR,
        )
        self.assertEqual(parsed["boot_markers_found"], 0)

    def test_wave17_registry_argv_lines_matched(self):
        # Wave-17 (3565bb746..4654a6f7f, shell15) added the registry
        # as the shared helper's second consumer: registry/src/main.rs:23
        # calls log_delivered_argv("[registry]", arg_ptr, arg_len), and
        # the helper body in libveridian/src/syscalls.rs:420 prints
        # tag + suffix (" invalid argv pair\n" at :426, " argv=" +
        # name at :437-440, " argv=<non-utf8>\n" at :443-444). The
        # composed lines mirror the virtio-blk pair under the
        # "[registry]" tag and are advisory (legacy zero pair prints
        # nothing). Inventory of the wave-17 range in kernel/init/
        # registry/libveridian/virtio-driver source found no other
        # new serial literal besides the helper prints, this
        # delegation, the virtio-blk delegation, and the vmx.rs
        # layout acpi_fadt suffix.
        root = Path(__file__).resolve().parent.parent
        text = (root / "libveridian/src/syscalls.rs").read_text(
            encoding="utf-8"
        )
        for literal in (
            'print(" invalid argv pair\\n");',
            'print(" argv=");',
            'print(" argv=<non-utf8>\\n");',
        ):
            self.assertIn(literal, text, f"{literal!r} not in libveridian syscalls.rs")
        reg = (root / "registry/src/main.rs").read_text(encoding="utf-8")
        self.assertIn(
            'log_delivered_argv("[registry]", arg_ptr, arg_len);',
            reg,
            "registry must delegate to the shared helper under its tag",
        )
        log = GREEN_LOG + (
            "[registry] argv=agent\n"
            "[registry] invalid argv pair\n"
        )
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertTrue(parsed["boot_markers"]["boot_registry_argv"])
        self.assertTrue(
            parsed["boot_markers"]["boot_registry_invalid_argv_pair"]
        )
        self.assertEqual(verdict, "GREEN")
        # The <non-utf8> arm shares the argv= prefix and counts too.
        _, parsed, _ = verdict_of(
            GREEN_LOG + "[registry] argv=<non-utf8>\n", GREEN_SIDECAR
        )
        self.assertTrue(parsed["boot_markers"]["boot_registry_argv"])
        self.assertFalse(
            parsed["boot_markers"]["boot_registry_invalid_argv_pair"]
        )
        # Unanchored mentions and the pre-existing registry IPC
        # print (registry/src/main.rs:48) are not evidence.
        _, parsed, _ = verdict_of(
            GREEN_LOG
            + "note: [registry] argv=agent\n"
            + "note: [registry] invalid argv pair\n"
            + "[registry] Received IPC! op=OP_REGISTER\n",
            GREEN_SIDECAR,
        )
        self.assertEqual(parsed["boot_markers_found"], 0)
        # Advisory: absence leaves the verdict GREEN.
        verdict, parsed, _ = verdict_of(GREEN_LOG, GREEN_SIDECAR)
        self.assertFalse(parsed["boot_markers"]["boot_registry_argv"])
        self.assertEqual(verdict, "GREEN")

    def test_wave18_llm_and_vision_agent_argv_lines_matched(self):
        # Wave-18 (4654a6f7f..5cfb4d1f3, shell16) added llm_agent and
        # vision_agent as the shared helper's third and fourth
        # consumers: llm_agent/src/main.rs:69 calls
        # libveridian::syscalls::log_delivered_argv("[llm_agent]",
        # arg_ptr, arg_len) and vision_agent/src/main.rs:25 calls it
        # under "[vision_agent]"; the helper body in
        # libveridian/src/syscalls.rs:420 prints tag + suffix
        # (" invalid argv pair\n" at :426, " argv=" + name at
        # :437-440, " argv=<non-utf8>\n" at :443-444). The composed
        # lines mirror the registry pair under each agent's tag and
        # are advisory (legacy zero pair prints nothing). Inventory
        # of the wave-18 range's non-test source found no other new
        # serial literal besides these two delegations (the helper
        # suffix prints are the pre-existing wave-17 body).
        root = Path(__file__).resolve().parent.parent
        text = (root / "libveridian/src/syscalls.rs").read_text(
            encoding="utf-8"
        )
        for literal in (
            'print(" invalid argv pair\\n");',
            'print(" argv=");',
            'print(" argv=<non-utf8>\\n");',
        ):
            self.assertIn(literal, text, f"{literal!r} not in libveridian syscalls.rs")
        consumers = (
            (
                "[llm_agent]",
                "llm_agent/src/main.rs",
                'libveridian::syscalls::log_delivered_argv("[llm_agent]", arg_ptr, arg_len);',
                "boot_llm_agent_argv",
                "boot_llm_agent_invalid_argv_pair",
            ),
            (
                "[vision_agent]",
                "vision_agent/src/main.rs",
                'libveridian::syscalls::log_delivered_argv("[vision_agent]", arg_ptr, arg_len);',
                "boot_vision_agent_argv",
                "boot_vision_agent_invalid_argv_pair",
            ),
        )
        for tag, rel, delegation, argv_key, invalid_key in consumers:
            with self.subTest(tag=tag):
                agent = (root / rel).read_text(encoding="utf-8")
                self.assertIn(
                    delegation,
                    agent,
                    "agent must delegate to the shared helper under its tag",
                )
                log = GREEN_LOG + (
                    f"{tag} argv=agent\n"
                    f"{tag} invalid argv pair\n"
                )
                verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
                self.assertTrue(parsed["boot_markers"][argv_key])
                self.assertTrue(parsed["boot_markers"][invalid_key])
                self.assertEqual(verdict, "GREEN")
                # The <non-utf8> arm shares the argv= prefix and counts too.
                _, parsed, _ = verdict_of(
                    GREEN_LOG + f"{tag} argv=<non-utf8>\n", GREEN_SIDECAR
                )
                self.assertTrue(parsed["boot_markers"][argv_key])
                self.assertFalse(parsed["boot_markers"][invalid_key])
                # Unanchored mentions are not evidence.
                _, parsed, _ = verdict_of(
                    GREEN_LOG
                    + f"note: {tag} argv=agent\n"
                    + f"note: {tag} invalid argv pair\n",
                    GREEN_SIDECAR,
                )
                self.assertEqual(parsed["boot_markers_found"], 0)
                # Advisory: absence leaves the verdict GREEN.
                verdict, parsed, _ = verdict_of(GREEN_LOG, GREEN_SIDECAR)
                self.assertFalse(parsed["boot_markers"][argv_key])
                self.assertFalse(parsed["boot_markers"][invalid_key])
                self.assertEqual(verdict, "GREEN")

    def test_boot_steps_advisory_absent_verdict_unchanged(self):
        # Healthy native smp=1 log: no boot-step lines, still GREEN.
        verdict, parsed, _ = verdict_of(GREEN_LOG, GREEN_SIDECAR)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(parsed["boot_status"], "absent")
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(verdict, "GREEN")

    def test_boot_step_partial_status(self):
        _, parsed, _ = verdict_of(
            GREEN_LOG + "[KERN] VeridianOS boot\n", GREEN_SIDECAR
        )
        self.assertEqual(parsed["boot_markers_found"], 1)
        self.assertEqual(parsed["boot_status"], "partial")
        self.assertTrue(parsed["boot_markers"]["boot_kern_boot"])
        self.assertFalse(parsed["boot_markers"]["boot_vmx_guest_prep_entry"])

    def test_unanchored_kern_and_loader_mentions_not_counted(self):
        log = (
            GREEN_LOG
            + "note: [KERN] VeridianOS boot\n"
            + "prefix [loader] virtio-blk driver spawned successfully!\n"
        )
        _, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["boot_markers_found"], 0)

    def test_copy_to_user_reason_suffixes_matched(self):
        log = GREEN_LOG + (
            "[SYSCALL] SYS_CALL copy_to_user failed: some typed reason\n"
            "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: other\n"
        )
        _, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertTrue(
            parsed["boot_markers"]["boot_syscall_call_copy_to_user_failed"]
        )
        self.assertTrue(
            parsed["boot_markers"][
                "boot_syscall_reply_recv_copy_to_user_failed"
            ]
        )

    def test_tcb_configure_and_start_error_suffixes_matched(self):
        log = GREEN_LOG + (
            "[SYSCALL] SYS_TCB_CONFIGURE: caller thread not found\n"
            "[SYSCALL] SYS_TCB_CONFIGURE: caller has no VSpace root\n"
            "[SYSCALL] SYS_TCB_CONFIGURE: some typed copy-failure reason\n"
            "[SYSCALL] SYS_TCB_START: some typed start failure\n"
        )
        _, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertTrue(
            parsed["boot_markers"][
                "boot_syscall_tcb_configure_caller_thread_not_found"
            ]
        )
        self.assertTrue(
            parsed["boot_markers"][
                "boot_syscall_tcb_configure_caller_has_no_vspace_root"
            ]
        )
        self.assertTrue(
            parsed["boot_markers"]["boot_syscall_tcb_configure_failed"]
        )
        self.assertTrue(
            parsed["boot_markers"]["boot_syscall_tcb_start_failed"]
        )
        self.assertFalse(
            parsed["boot_markers"]["boot_syscall_tcb_configure_no_current_thread"]
        )

    def test_boot_step_literals_exist_in_kernel_init_source(self):
        # No invented markers: every advisory pattern's literal must
        # appear verbatim in kernel/init/driver source at the pinned path.
        root = Path(__file__).resolve().parent.parent
        expectations = {
            "kernel/src/main.rs": ["[KERN] VeridianOS boot"],
            "init/src/loader.rs": [
                "[loader] virtio-blk driver spawned successfully!"
            ],
            "kernel/src/syscall/mod.rs": [
                "[SYSCALL] SYS_TCB_CONFIGURE: arg-block ptr is null "
                "with non-zero length",
                "[SYSCALL] SYS_TCB_CONFIGURE: no current thread",
                "[SYSCALL] SYS_TCB_CONFIGURE: caller thread not found",
                "[SYSCALL] SYS_TCB_CONFIGURE: caller has no VSpace root",
                "[SYSCALL] SYS_TCB_CONFIGURE: {}",
                "[SYSCALL] SYS_TCB_START: {}",
                "[SYSCALL] SYS_CALL copy_to_user failed:",
                "[SYSCALL] SYS_CALL copy_to_user failed: "
                "receiver has no VSpace",
                "[SYSCALL] SYS_REPLY_RECV copy_to_user failed:",
                "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: "
                "target has no VSpace",
            ],
            "libveridian/src/syscalls.rs": [
                'print(" invalid argv pair\\n");',
                'print(" argv=");',
                'print(" argv=<non-utf8>\\n");',
            ],
            "crates/virtio-blk-driver/src/main.rs": [
                'log_delivered_argv("[virtio-blk]", arg_ptr, arg_len);',
            ],
            "registry/src/main.rs": [
                'log_delivered_argv("[registry]", arg_ptr, arg_len);',
            ],
            "llm_agent/src/main.rs": [
                'libveridian::syscalls::log_delivered_argv("[llm_agent]", arg_ptr, arg_len);',
            ],
            "vision_agent/src/main.rs": [
                'libveridian::syscalls::log_delivered_argv("[vision_agent]", arg_ptr, arg_len);',
            ],
            "kernel/src/arch/x86_64/linux_boot.rs": [
                "Run /init as init process",
                "VeridianOS Linux guest init reached",
            ],
            "kernel/src/arch/x86_64/vmx.rs": [
                "[SVM DEBUG] build_prepared_linux_guest entry",
            ],
        }
        for rel, literals in expectations.items():
            text = (root / rel).read_text(encoding="utf-8")
            for literal in literals:
                self.assertIn(literal, text, f"{literal!r} not in {rel}")
        # Layout literal: the vmx.rs layout format ends at
        # acpi_facs={:#x} (wave-24 appended " acpi_facs={:#x}" after
        # the wave-21 madt/xsdt/dsdt tail; the trailing '",' pins the
        # end). Only the full facs-ending shape is accepted now.
        vmx = (root / "kernel/src/arch/x86_64/vmx.rs").read_text(
            encoding="utf-8"
        )
        layout_prefix = (
            "[HYP-LINUX] layout boot_params={:#x} cmdline={:#x}+{} "
            "kernel={:#x}+{} initramfs={:?}+{} acpi_rsdp={:#x} "
            "acpi_rsdt={:#x} acpi_fadt={:#x}"
        )
        pre_lane4_shape = layout_prefix + '",\n'
        wave21_shape = (
            layout_prefix
            + " acpi_madt={:#x} acpi_xsdt={:#x} acpi_dsdt={:#x}"
            + '",\n'
        )
        wave24_shape = (
            layout_prefix
            + " acpi_madt={:#x} acpi_xsdt={:#x} acpi_dsdt={:#x}"
            + " acpi_facs={:#x}"
            + '",\n'
        )
        # Wave-24 tightening: Lane 4 appended the facs suffix, so
        # only the full facs-ending shape is accepted now.
        self.assertTrue(
            wave24_shape in vmx
            and pre_lane4_shape not in vmx
            and wave21_shape not in vmx,
            "vmx layout literal must be the full wave-24 "
            "madt/xsdt/dsdt/facs shape",
        )

    def test_wave15_hyp_layout_requires_acpi_rsdt_suffix(self):
        # Wave-14 (e197965ca..2b097304f) added the " acpi_rsdp={:#x}"
        # suffix to the pre-existing [HYP-LINUX] layout serial_println!
        # in vmx.rs. Wave-15 (2b097304f..760849380) added a further
        # " acpi_rsdt={:#x}" suffix (vmx.rs:1687 at the wave-15 pin,
        # reporting LINUX_GUEST_RSDT_GPA). Both the pre-wave-14 line
        # (no acpi_rsdp field) and the wave-14 line (no acpi_rsdt
        # field) must not count under the current pattern.
        prefix = (
            "[HYP-LINUX] layout boot_params=0x91000 cmdline=0x98000+42 "
            "kernel=0x1000000+12345 initramfs=None+0"
        )
        for stale_line in (
            prefix + "\n",
            prefix + " acpi_rsdp=0xe0000\n",
        ):
            _, parsed, _ = verdict_of(GREEN_LOG + stale_line, GREEN_SIDECAR)
            self.assertFalse(
                parsed["boot_markers"]["boot_vmx_linux_layout_acpi_rsdp"]
            )
            self.assertEqual(parsed["boot_markers_found"], 0)
        # Some(...) initramfs arm ({:?} of Option<u64>) also matches
        # (with the full current suffix chain; the suffix-by-suffix
        # requirement is pinned in
        # test_wave21_hyp_layout_requires_madt_xsdt_dsdt_suffixes).
        new_line = (
            "[HYP-LINUX] layout boot_params=0x91000 cmdline=0x98000+42 "
            "kernel=0x1000000+12345 initramfs=Some(4194304)+999 "
            "acpi_rsdp=0xe0000 acpi_rsdt=0xe0030 acpi_fadt=0xe0060 "
            "acpi_madt=0xe0140 acpi_xsdt=0xe0180 "
            "acpi_dsdt=0xe01c0 acpi_facs=0xe0208\n"
        )
        _, parsed, _ = verdict_of(GREEN_LOG + new_line, GREEN_SIDECAR)
        self.assertTrue(parsed["boot_markers"]["boot_vmx_linux_layout_acpi_rsdp"])
        # Unanchored mention is not evidence.
        _, parsed, _ = verdict_of(
            GREEN_LOG + "note: " + new_line, GREEN_SIDECAR
        )
        self.assertFalse(parsed["boot_markers"]["boot_vmx_linux_layout_acpi_rsdp"])

    def test_wave17_and_pre_wave21_layout_shapes_no_longer_match(self):
        # Wave-17 (3565bb746..4654a6f7f, linuxboot16) added the
        # " acpi_fadt={:#x}" suffix to the [HYP-LINUX] layout line
        # (kernel/src/arch/x86_64/vmx.rs:1697 at the wave-17 pin) and
        # the advisory pattern then admitted it optionally, so both
        # the fadt shape and the pre-wave-17 rsdt-only shape matched.
        # Wave-21 (Lane 4) appended the acpi_madt=/acpi_xsdt=/
        # acpi_dsdt= suffixes and the pattern now requires the full
        # chain, so BOTH pre-wave-21 shapes (rsdt-only and
        # fadt-ending) no longer match
        # boot_vmx_linux_layout_acpi_rsdp; the stale shapes without
        # acpi_rsdt stay rejected by
        # test_wave15_hyp_layout_requires_acpi_rsdt_suffix.
        prefix = (
            "[HYP-LINUX] layout boot_params=0x91000 cmdline=0x98000+42 "
            "kernel=0x1000000+12345 initramfs=None+0"
        )
        fadt_line = (
            prefix
            + " acpi_rsdp=0xe0000 acpi_rsdt=0xe0030 acpi_fadt=0xe0060\n"
        )
        pre_wave17_rsdt_only_line = (
            prefix + " acpi_rsdp=0xe0000 acpi_rsdt=0xe0030\n"
        )
        # Wave-24: the wave-21 dsdt-ending shape is stale too.
        pre_wave24_dsdt_end_line = (
            prefix
            + " acpi_rsdp=0xe0000 acpi_rsdt=0xe0030 acpi_fadt=0xe0060 "
            "acpi_madt=0xe0140 acpi_xsdt=0xe0180 acpi_dsdt=0xe01c0\n"
        )
        for shape_line in (
            fadt_line,
            pre_wave17_rsdt_only_line,
            pre_wave24_dsdt_end_line,
        ):
            _, parsed, _ = verdict_of(GREEN_LOG + shape_line, GREEN_SIDECAR)
            self.assertFalse(
                parsed["boot_markers"]["boot_vmx_linux_layout_acpi_rsdp"],
                f"pre-wave-24 layout shape must not match: {shape_line!r}",
            )
            self.assertEqual(parsed["boot_markers_found"], 0)
        full_line = (
            prefix
            + " acpi_rsdp=0xe0000 acpi_rsdt=0xe0030 acpi_fadt=0xe0060 "
            "acpi_madt=0xe0140 acpi_xsdt=0xe0180 acpi_dsdt=0xe01c0 "
            "acpi_facs=0xe0208\n"
        )
        _, parsed, _ = verdict_of(GREEN_LOG + full_line, GREEN_SIDECAR)
        self.assertTrue(parsed["boot_markers"]["boot_vmx_linux_layout_acpi_rsdp"])
        # The Some(...) initramfs arm matches with the full suffix
        # chain too.
        _, parsed, _ = verdict_of(
            GREEN_LOG
            + "[HYP-LINUX] layout boot_params=0x91000 cmdline=0x98000+42 "
            "kernel=0x1000000+12345 initramfs=Some(4194304)+999 "
            "acpi_rsdp=0xe0000 acpi_rsdt=0xe0030 acpi_fadt=0xe0060 "
            "acpi_madt=0xe0140 acpi_xsdt=0xe0180 acpi_dsdt=0xe01c0 "
            "acpi_facs=0xe0208\n",
            GREEN_SIDECAR,
        )
        self.assertTrue(parsed["boot_markers"]["boot_vmx_linux_layout_acpi_rsdp"])
        # Unanchored mention of the full shape is not evidence.
        _, parsed, _ = verdict_of(
            GREEN_LOG + "note: " + full_line, GREEN_SIDECAR
        )
        self.assertFalse(parsed["boot_markers"]["boot_vmx_linux_layout_acpi_rsdp"])

    def test_wave21_hyp_layout_requires_madt_xsdt_dsdt_suffixes(self):
        # Wave-21 (Lane 4): LinuxGuestLayout already carried
        # acpi_madt_gpa / acpi_xsdt_gpa / acpi_dsdt_gpa (vmx.rs struct,
        # populated from LINUX_GUEST_MADT_GPA / LINUX_GUEST_XSDT_GPA /
        # LINUX_GUEST_DSDT_GPA in linux_boot.rs; MADT landed wave-18,
        # XSDT wave-19, DSDT by wave-20), but through wave-20 the
        # [HYP-LINUX] layout serial_println! format ended at
        # acpi_fadt={:#x} and madt/xsdt suffixes deliberately did not
        # count (the wave-20 carried-but-unprinted pin, retired here).
        # Lane 4 appends " acpi_madt={:#x} acpi_xsdt={:#x}
        # acpi_dsdt={:#x}" to that format string; the pattern now
        # requires all three in order after acpi_fadt=, anchored
        # end-of-line. A line carrying the full suffix chain matches
        # (madt, xsdt and dsdt likewise); a line missing any of them
        # -- including the wave-20 fadt-ending shape -- no longer
        # counts. Advisory only: the verdict stays GREEN either way.
        # Wave-24: Lane 4 further appends " acpi_facs={:#x}" (the
        # struct already carried acpi_facs_gpa unprinted); the
        # pattern now also requires it after acpi_dsdt= EOL, so the
        # wave-21 dsdt-ending shape no longer counts (probed below).
        root = Path(__file__).resolve().parent.parent
        vmx = (root / "kernel/src/arch/x86_64/vmx.rs").read_text(
            encoding="utf-8"
        )
        self.assertIn("pub acpi_madt_gpa: u64,", vmx)
        self.assertIn("pub acpi_xsdt_gpa: u64,", vmx)
        self.assertIn("pub acpi_dsdt_gpa: u64,", vmx)
        self.assertIn("pub acpi_facs_gpa: u64,", vmx)
        # Source shape: wave-24 Lane 4 appended " acpi_facs={:#x}"
        # after the wave-21 dsdt tail; only the full facs-ending
        # shape is accepted now.
        layout_prefix = (
            "[HYP-LINUX] layout boot_params={:#x} cmdline={:#x}+{} "
            "kernel={:#x}+{} initramfs={:?}+{} acpi_rsdp={:#x} "
            "acpi_rsdt={:#x} acpi_fadt={:#x}"
        )
        self.assertTrue(
            layout_prefix
            + " acpi_madt={:#x} acpi_xsdt={:#x} acpi_dsdt={:#x}"
            + " acpi_facs={:#x}"
            + '",\n'
            in vmx,
            "vmx layout literal must be the full wave-24 "
            "madt/xsdt/dsdt/facs shape",
        )
        prefix = (
            "[HYP-LINUX] layout boot_params=0x91000 cmdline=0x98000+42 "
            "kernel=0x1000000+12345 initramfs=None+0"
        )
        fadt_end = (
            prefix
            + " acpi_rsdp=0xe0000 acpi_rsdt=0xe0030 acpi_fadt=0xe0060"
        )
        full_line = (
            fadt_end
            + " acpi_madt=0xe0140 acpi_xsdt=0xe0180 acpi_dsdt=0xe01c0 "
            "acpi_facs=0xe0208\n"
        )
        _, parsed, _ = verdict_of(GREEN_LOG + full_line, GREEN_SIDECAR)
        self.assertTrue(parsed["boot_markers"]["boot_vmx_linux_layout_acpi_rsdp"])
        for missing_line in (
            # Wave-20 fadt-ending shape: none of the three suffixes.
            fadt_end + "\n",
            # Each single suffix alone, and each proper prefix.
            fadt_end + " acpi_madt=0xe0140\n",
            fadt_end + " acpi_xsdt=0xe0180\n",
            fadt_end + " acpi_dsdt=0xe01c0\n",
            fadt_end + " acpi_madt=0xe0140 acpi_xsdt=0xe0180\n",
            # dsdt present but xsdt missing.
            fadt_end + " acpi_madt=0xe0140 acpi_dsdt=0xe01c0\n",
            # Full chain but acpi_fadt= missing.
            prefix
            + " acpi_rsdp=0xe0000 acpi_rsdt=0xe0030 "
            "acpi_madt=0xe0140 acpi_xsdt=0xe0180 acpi_dsdt=0xe01c0\n",
            # Suffixes out of order.
            fadt_end
            + " acpi_xsdt=0xe0180 acpi_madt=0xe0140 acpi_dsdt=0xe01c0\n",
            fadt_end
            + " acpi_madt=0xe0140 acpi_dsdt=0xe01c0 acpi_xsdt=0xe0180\n",
            # Wave-21 dsdt-ending shape: facs suffix missing (wave-24).
            fadt_end
            + " acpi_madt=0xe0140 acpi_xsdt=0xe0180 acpi_dsdt=0xe01c0\n",
            # facs present but dsdt missing.
            fadt_end
            + " acpi_madt=0xe0140 acpi_xsdt=0xe0180 acpi_facs=0xe0208\n",
            # facs/dsdt out of order.
            fadt_end
            + " acpi_madt=0xe0140 acpi_xsdt=0xe0180 "
            "acpi_facs=0xe0208 acpi_dsdt=0xe01c0\n",
            # Trailing token after acpi_facs= (end-of-line anchor).
            full_line.rstrip("\n") + " extra\n",
        ):
            verdict, parsed, _ = verdict_of(
                GREEN_LOG + missing_line, GREEN_SIDECAR
            )
            self.assertFalse(
                parsed["boot_markers"]["boot_vmx_linux_layout_acpi_rsdp"],
                f"layout missing a required suffix must not count: "
                f"{missing_line!r}",
            )
            self.assertEqual(parsed["boot_markers_found"], 0)
            self.assertEqual(verdict, "GREEN")

    def test_wave14_nonserial_new_literals_deliberately_excluded(self):
        # Vocabulary completeness for the wave-14 non-test kernel/init
        # diff: the [HYP-LINUX] layout format string above is the only
        # new serial format literal. Deliberately excluded, with reason:
        #   linux_boot.rs "acpi RSDP placement exceeds guest RAM" and
        #     "acpi RSDP placement collides with guest payload": typed
        #     InvalidLinuxPayload error payloads, not bracket serial
        #     lines.
        #   vmx.rs "acpi rsdp": LinuxPayloadRange label flowing into
        #     VmxError::InvalidLinuxPayload, never printed.
        #   loader.rs VIRTIO_BLK_ARGV b"virtio-blk\0": argv payload
        #     bytes copied at CONFIGURE time, never printed (the loader
        #     print! lines are unchanged in wave-14).
        #   linux_boot.rs b"RSD PTR " / b"VERIDN": binary ACPI RSDP
        #     fields, not serial output.
        root = Path(__file__).resolve().parent.parent
        expectations = {
            "kernel/src/arch/x86_64/linux_boot.rs": [
                "acpi RSDP placement exceeds guest RAM",
                "acpi RSDP placement collides with guest payload",
                'b"RSD PTR "',
                'b"VERIDN"',
            ],
            "kernel/src/arch/x86_64/vmx.rs": ['LinuxPayloadRange::new("acpi rsdp"'],
            "init/src/loader.rs": ['b"virtio-blk\\0"'],
        }
        for rel, literals in expectations.items():
            text = (root / rel).read_text(encoding="utf-8")
            for literal in literals:
                self.assertIn(literal, text, f"{literal!r} not in {rel}")
        log = GREEN_LOG + (
            "acpi RSDP placement exceeds guest RAM\n"
            "acpi RSDP placement collides with guest payload\n"
            "acpi rsdp\n"
        )
        _, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["boot_markers_found"], 0)

    def test_wave15_removed_debug_prints_deliberately_not_patterned(self):
        # Lane 7 sec13 (wave-15, 2b097304f..760849380) removed these
        # serial prints outright. They were never BOOT_STEP_PATTERNS
        # and must stay unpatterned: patterns cover present literals
        # only. Pin both halves -- source absence in the owning file
        # and no advisory credit for a log carrying the old lines.
        root = Path(__file__).resolve().parent.parent
        removed = {
            "kernel/src/cap/space.rs": [
                "[DEBUG] lookup_slot_cap: cnode_id={} does not exist",
                "[DEBUG] lookup_slot_cap: cptr_extract for guard "
                "failed. bit_offset={}, cnode.guard_bits()={}",
                "[DEBUG] lookup_slot_cap: guard mismatch. "
                "Expected {}, got {}",
                "[DEBUG] lookup_slot_cap: cptr_extract for slot failed",
                "[DEBUG] lookup_slot_cap: slot value {} is not "
                "valid usize",
                "[DEBUG] lookup_slot_cap: MAX_CSPACE_WALK_DEPTH exceeded",
            ],
            "kernel/src/arch/x86_64/syscall.rs": [
                "[FASTPATH] reply chain: old client changed before enqueue",
            ],
        }
        for rel, literals in removed.items():
            text = (root / rel).read_text(encoding="utf-8")
            for literal in literals:
                self.assertNotIn(
                    literal, text, f"removed {literal!r} back in {rel}"
                )
        for key in slm.BOOT_STEP_PATTERNS:
            self.assertNotIn("fastpath", key)
            self.assertNotIn("debug", key)
            self.assertNotIn("lookup_slot", key)
        log = GREEN_LOG + (
            "[DEBUG] lookup_slot_cap: cnode_id=7 does not exist\n"
            "[DEBUG] lookup_slot_cap: cptr_extract for slot failed\n"
            "[DEBUG] lookup_slot_cap: MAX_CSPACE_WALK_DEPTH exceeded\n"
            "[FASTPATH] reply chain: old client changed before enqueue\n"
        )
        _, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["boot_markers_found"], 0)

    def test_wave15_nonserial_new_literals_deliberately_excluded(self):
        # Vocabulary completeness for the wave-15 non-test kernel/init
        # diff: the [HYP-LINUX] layout format string is the only new
        # serial format literal. Deliberately excluded, with reason:
        #   linux_boot.rs "acpi RSDT placement ...": typed
        #     InvalidLinuxPayload error payloads, not serial lines.
        #   linux_boot.rs b"RSDT": binary ACPI RSDT signature field.
        #   vmx.rs "acpi rsdt": LinuxPayloadRange label flowing into
        #     VmxError::InvalidLinuxPayload, never printed.
        #   loader.rs AGENT_ARGV b"agent\0": argv payload bytes copied
        #     at CONFIGURE time, never printed (used only via
        #     AGENT_ARGV.as_ptr()/len() at the spawn_agent site).
        root = Path(__file__).resolve().parent.parent
        expectations = {
            "kernel/src/arch/x86_64/linux_boot.rs": [
                "acpi RSDT placement exceeds guest RAM",
                "acpi RSDT placement collides with guest payload",
                'b"RSDT"',
            ],
            "kernel/src/arch/x86_64/vmx.rs": [
                'LinuxPayloadRange::new("acpi rsdt"'
            ],
            "init/src/loader.rs": ['b"agent\\0"', "AGENT_ARGV.as_ptr()"],
        }
        for rel, literals in expectations.items():
            text = (root / rel).read_text(encoding="utf-8")
            for literal in literals:
                self.assertIn(literal, text, f"{literal!r} not in {rel}")
        log = GREEN_LOG + (
            "acpi RSDT placement exceeds guest RAM\n"
            "acpi RSDT placement collides with guest payload\n"
            "acpi rsdt\n"
        )
        _, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["boot_markers_found"], 0)


class VfsShellNoticeTests(unittest.TestCase):
    def test_wave37_vfs_shell_literals_exist_in_init_source(self):
        # Enumerated by grep of boot_vfs_server (init/src/main.rs
        # around the constructed notice) and of
        # validate_console_and_shell (the Phase 6 banner through
        # the validation-successful tail, called immediately before
        # boot_vfs_server in sender_loop). No invented literals:
        # each composed fixture line's text must appear verbatim in
        # init/src/main.rs. The NOT-started line is the exception
        # in source shape only: it is printed as a prefix plus one
        # per-step suffix, so both fragments are pinned separately.
        root = Path(__file__).resolve().parent.parent
        text = (root / "init/src/main.rs").read_text(encoding="utf-8")
        for literal in (
            "[init] VFS server constructed and retained\\n",
            "[init] VFS server task spawned\\n",
            "[init] VFS server NOT started: stopped at ",
            '"endpoint retype\\n"',
            '"server construction failed\\n"',
            '"task spawn failed\\n"',
            '"shell cap grant refused\\n"',
            '"readiness publish refused\\n"',
            "[init] VFS fallback: shell ls/cat report VFS "
            "unavailable (explicit, by design)",
            "[init] VFS server task spawned",
            "[init] --- Phase 6: Console Server & Interactive "
            "Shell ---",
            "[init] Help command verified!",
            "[init] UNVERIFIED: no shell help output observed "
            "(likely consumed by console-srv, expected behavior "
            "in Phase 6)",
            "[init] Telemetry command verified!",
            "[init] UNVERIFIED: no shell telemetry output "
            "observed (likely consumed by console-srv, expected "
            "behavior in Phase 6)",
            "[init] Console Server & Shell validation "
            "successful!",
            "[init] Console Server & Shell validation "
            "UNVERIFIED (shell ran; output went to "
            "console-srv); continuing",
        ):
            self.assertIn(literal, text, f"{literal!r} not in init main")
        # Census gap, pinned both ways: no boot-step key names a
        # VFS or shell notice, and no boot-step pattern matches
        # any composed notice line.
        for name in slm.BOOT_STEP_PATTERNS:
            self.assertNotIn("vfs", name)
            self.assertNotIn("shell", name)
        for line in VFS_SHELL_NOTICES.splitlines():
            for name, pat in slm.BOOT_STEP_PATTERNS.items():
                self.assertFalse(
                    pat.match(line),
                    f"{name} must not match unpatterned notice: {line!r}",
                )

    def test_vfs_shell_notices_no_boot_credit_verdict_green(self):
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + VFS_SHELL_NOTICES, GREEN_SIDECAR
        )
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(parsed["boot_status"], "absent")
        self.assertEqual(verdict, "GREEN")
        # With the full advisory census present, the notices add
        # nothing: the found count stays at the census size.
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + BOOT_LOG + VFS_SHELL_NOTICES, GREEN_SIDECAR
        )
        self.assertEqual(parsed["boot_markers_found"], 22)
        self.assertEqual(parsed["boot_status"], "complete")
        self.assertEqual(verdict, "GREEN")

    def test_vfs_shell_notices_cannot_rescue_missing_core_marker(self):
        log = GREEN_LOG.replace(
            "[R02BI3AF0] BSP-only before INIT\n", ""
        ) + VFS_SHELL_NOTICES
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 2)
        self.assertFalse(parsed["markers"]["marker_r02bi3af0"])
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(verdict, "RED")

    def test_vfs_shell_notices_sidecar_gates_still_apply(self):
        verdict, _, _ = verdict_of(GREEN_LOG + VFS_SHELL_NOTICES, None)
        self.assertEqual(verdict, "INCOMPLETE")
        verdict, _, sidecar = verdict_of(
            GREEN_LOG + VFS_SHELL_NOTICES,
            "iter1_exit_status=1\niter1_timeout_status=not_timed_out\n",
        )
        self.assertEqual(sidecar["exit_status"], 1)
        self.assertEqual(verdict, "RED")


class GrantReadyStepTests(unittest.TestCase):
    def test_wave39_grant_ready_step_literals_exist_in_source(self):
        # Enumerated by grep of boot_vfs_server in init/src/main.rs
        # and of the Step plan in init/src/vfs_boot.rs (both read-only
        # here). The executor maps both grant steps to SeamBlocked
        # and the stop print selects the suffix per stopped step;
        # the plan order in vfs_boot.rs is RetypeEndpoint,
        # ConstructServer, SpawnTask, GrantShellCap, MarkReady with
        # BootState TaskRunning -> CapGranted -> Ready.
        root = Path(__file__).resolve().parent.parent
        main_text = (root / "init/src/main.rs").read_text(encoding="utf-8")
        for literal in (
            "Step::GrantShellCap => {",
            "Step::MarkReady => StepOutcome::Ok,",
            'Step::GrantShellCap => "shell cap grant refused\\n",',
            'Step::MarkReady => "readiness publish refused\\n",',
            "[init] VFS server NOT started: stopped at ",
            "[init] VFS server task spawned\\n",
        ):
            self.assertIn(literal, main_text, f"{literal!r} not in init main")
        vfs_text = (root / "init/src/vfs_boot.rs").read_text(
            encoding="utf-8"
        )
        for literal in (
            "GrantShellCap,",
            "MarkReady,",
            "(BootState::TaskRunning, Step::GrantShellCap) => "
            "BootState::CapGranted,",
            "(BootState::CapGranted, Step::MarkReady) => "
            "BootState::Ready,",
        ):
            self.assertIn(literal, vfs_text, f"{literal!r} not in vfs_boot")
        plan = vfs_text[
            vfs_text.index("pub const PLAN"):vfs_text.index("];", vfs_text.index("pub const PLAN"))
        ]
        self.assertLess(
            plan.index("Step::GrantShellCap"), plan.index("Step::MarkReady")
        )
        # Parser body census: derive the credit expectation from the
        # pattern table itself -- no key names a grant, readiness,
        # mark-ready, or VFS step, and no pattern matches either
        # composed stop line.
        for name in slm.BOOT_STEP_PATTERNS:
            self.assertNotIn("grant", name)
            self.assertNotIn("ready", name)
            self.assertNotIn("mark_ready", name)
        for line in GRANT_READY_STOPS.splitlines():
            for name, pat in slm.BOOT_STEP_PATTERNS.items():
                self.assertFalse(
                    pat.match(line),
                    f"{name} must not match grant/ready stop: {line!r}",
                )
                self.assertFalse(
                    pat.match("note: " + line),
                    f"{name} must not match unanchored stop: {line!r}",
                )

    def test_grant_ready_stops_no_boot_credit_verdict_green(self):
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + GRANT_READY_STOPS, GREEN_SIDECAR
        )
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(parsed["boot_status"], "absent")
        self.assertEqual(verdict, "GREEN")
        # Beside the full advisory census the stops add nothing.
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + BOOT_LOG + GRANT_READY_STOPS, GREEN_SIDECAR
        )
        self.assertEqual(parsed["boot_markers_found"], 22)
        self.assertEqual(parsed["boot_status"], "complete")
        self.assertEqual(verdict, "GREEN")
        # The Step variant names are never printed: a line carrying
        # the raw identifier in place of the suffix earns nothing
        # either.
        raw_names = (
            "[init] VFS server NOT started: stopped at "
            "GrantShellCap\n"
            "[init] VFS server NOT started: stopped at "
            "MarkReady\n"
        )
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + raw_names, GREEN_SIDECAR
        )
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(verdict, "GREEN")

    def test_grant_ready_stops_cannot_rescue_and_sidecar_gates(self):
        log = GREEN_LOG.replace(
            "[R02BI3AF0] BSP-only before INIT\n", ""
        ) + GRANT_READY_STOPS
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 2)
        self.assertFalse(parsed["markers"]["marker_r02bi3af0"])
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(verdict, "RED")
        verdict, _, _ = verdict_of(GREEN_LOG + GRANT_READY_STOPS, None)
        self.assertEqual(verdict, "INCOMPLETE")
        verdict, _, sidecar = verdict_of(
            GREEN_LOG + GRANT_READY_STOPS,
            "iter1_exit_status=1\niter1_timeout_status=not_timed_out\n",
        )
        self.assertEqual(sidecar["exit_status"], 1)
        self.assertEqual(verdict, "RED")

    def test_truncated_grant_ready_variants_per_contract(self):
        # Advisory truncations never move the verdict: truncated
        # grant/ready suffixes earn zero boot credit and the log
        # stays GREEN on core markers plus sidecar alone. A
        # truncated core marker beside them is still RED.
        log = GREEN_LOG + (
            "[init] VFS server NOT started: stopped at "
            "shell cap gran\n"
            "[init] VFS server NOT started: stopped at "
            "shell cap grant (seam B2\n"
            "[init] VFS server NOT started: stopped at "
            "readiness publis\n"
            "[init] VFS server NOT started: stopped at "
            "readiness publish (seam B\n"
            "[init] VFS server task spawned "
            "(seam B2: no transport or gran\n"
        )
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(parsed["boot_status"], "absent")
        self.assertEqual(verdict, "GREEN")
        # Split across lines the suffix earns nothing either.
        log = GREEN_LOG + (
            "[init] VFS server NOT started: stopped at "
            "shell cap\n"
            "grant (seam B2)\n"
        )
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(verdict, "GREEN")
        # Truncated core marker plus full grant/ready stops: RED.
        log = GREEN_LOG.replace(
            "[R02BI3AF0] BSP-only before INIT\n",
            "[R02BI3AF0] BSP-only before INI\n",
        ) + GRANT_READY_STOPS
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 2)
        self.assertEqual(verdict, "RED")


class GrantSuccessSpawnedTests(unittest.TestCase):
    def test_wave40_route_server_spawned_literals_exist_in_source(self):
        # Enumerated by grep of the current main body: the closing
        # guest_route match and the fallback stop prints in
        # init/src/main.rs, plus the routing decision in
        # init/src/vfs_boot.rs (both read-only here). The grant
        # arm runs inside the plan loop; the route match runs
        # after the loop, so its index must follow the grant arm.
        # Route::Server requires Ready with transport present;
        # Ready requires CapGranted plus MarkReady in advance().
        root = Path(__file__).resolve().parent.parent
        main_text = (root / "init/src/main.rs").read_text(encoding="utf-8")
        for literal in (
            "match vfs_boot::guest_route(state) {",
            'vfs_boot::Route::Server => print("[init] VFS server '
            'task spawned\\n"),',
            "[init] VFS shell caps granted (slots 12/13)\\n",
            "[init] VFS server NOT started: stopped at ",
            'Step::GrantShellCap => "shell cap grant refused\\n",',
            'Step::MarkReady => "readiness publish refused\\n",',
        ):
            self.assertIn(literal, main_text, f"{literal!r} not in init main")
        self.assertLess(
            main_text.index("Step::GrantShellCap => {"),
            main_text.index("vfs_boot::Route::Server => print("),
        )
        self.assertLess(
            main_text.index("[init] VFS server NOT started: stopped at "),
            main_text.index("vfs_boot::Route::Server => print("),
        )
        vfs_text = (root / "init/src/vfs_boot.rs").read_text(
            encoding="utf-8"
        )
        for literal in (
            "pub const GUEST_TRANSPORT_PRESENT: bool = true;",
            "pub fn route(state: BootState, transport_present: bool) -> Route {",
            "if state == BootState::Ready && transport_present {",
            "pub fn guest_route(state: BootState) -> Route {",
            "route(state, GUEST_TRANSPORT_PRESENT)",
            "(BootState::TaskRunning, Step::GrantShellCap) => "
            "BootState::CapGranted,",
            "(BootState::CapGranted, Step::MarkReady) => "
            "BootState::Ready,",
        ):
            self.assertIn(literal, vfs_text, f"{literal!r} not in vfs_boot")
        # Parser body census: no boot-step key names a VFS notice,
        # and no pattern matches the composed spawned line, the
        # NOT-started prefix alone, or either current stop line.
        # The loader virtio spawned pattern is anchored to its own
        # prefix and must not claim the init spawned line.
        for name in slm.BOOT_STEP_PATTERNS:
            self.assertNotIn("vfs", name)
        for fixture in (
            ROUTE_SERVER_SPAWNED,
            NOT_STARTED_PREFIX_LINE,
            GRANT_READY_STOPS_CURRENT,
        ):
            for line in fixture.splitlines():
                for name, pat in slm.BOOT_STEP_PATTERNS.items():
                    self.assertFalse(
                        pat.match(line),
                        f"{name} must not match grant-success line: {line!r}",
                    )
                    self.assertFalse(
                        pat.match("note: " + line),
                        f"{name} must not match unanchored line: {line!r}",
                    )

    def test_route_server_spawned_no_boot_credit_verdict_green(self):
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + ROUTE_SERVER_SPAWNED, GREEN_SIDECAR
        )
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(parsed["boot_status"], "absent")
        self.assertEqual(verdict, "GREEN")
        # Beside the full advisory census the line adds nothing:
        # the SpawnTask print and the route print carry the same
        # text, so twice in one log still earns nothing.
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + BOOT_LOG + ROUTE_SERVER_SPAWNED * 2, GREEN_SIDECAR
        )
        self.assertEqual(parsed["boot_markers_found"], 22)
        self.assertEqual(parsed["boot_status"], "complete")
        self.assertEqual(verdict, "GREEN")

    def test_route_server_spawned_cannot_rescue_and_sidecar_gates(self):
        log = GREEN_LOG.replace(
            "[R02BI3AF0] BSP-only before INIT\n", ""
        ) + ROUTE_SERVER_SPAWNED
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 2)
        self.assertFalse(parsed["markers"]["marker_r02bi3af0"])
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(verdict, "RED")
        verdict, _, _ = verdict_of(GREEN_LOG + ROUTE_SERVER_SPAWNED, None)
        self.assertEqual(verdict, "INCOMPLETE")
        verdict, _, sidecar = verdict_of(
            GREEN_LOG + ROUTE_SERVER_SPAWNED,
            "iter1_exit_status=1\niter1_timeout_status=not_timed_out\n",
        )
        self.assertEqual(sidecar["exit_status"], 1)
        self.assertEqual(verdict, "RED")

    def test_truncated_spawned_and_prefix_alone_per_contract(self):
        # Truncated spawned variants earn zero boot credit and
        # the log stays GREEN on core markers plus sidecar alone.
        for variant in (
            "[init] VFS server task spawne\n",
            "[init] VFS server task spawned \n",
            "[init] VFS server task\n",
            "[init] VFS server\n",
        ):
            with self.subTest(variant=variant):
                verdict, parsed, _ = verdict_of(
                    GREEN_LOG + variant, GREEN_SIDECAR
                )
                self.assertEqual(parsed["markers_found"], 3)
                self.assertEqual(parsed["boot_markers_found"], 0)
                self.assertEqual(parsed["boot_status"], "absent")
                self.assertEqual(verdict, "GREEN")
        # Split across lines the spawned text earns nothing.
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + "[init] VFS server task\nspawned\n", GREEN_SIDECAR
        )
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(verdict, "GREEN")
        # The NOT-started prefix alone, as a complete line, earns
        # nothing; beside the full census it adds nothing, and
        # the composed current refused stops earn nothing either.
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + NOT_STARTED_PREFIX_LINE, GREEN_SIDECAR
        )
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(parsed["boot_status"], "absent")
        self.assertEqual(verdict, "GREEN")
        verdict, parsed, _ = verdict_of(
            GREEN_LOG
            + BOOT_LOG
            + NOT_STARTED_PREFIX_LINE
            + GRANT_READY_STOPS_CURRENT,
            GREEN_SIDECAR,
        )
        self.assertEqual(parsed["boot_markers_found"], 22)
        self.assertEqual(parsed["boot_status"], "complete")
        self.assertEqual(verdict, "GREEN")
        # Truncated core marker plus the full spawned line: RED.
        log = GREEN_LOG.replace(
            "[R02BI3AF0] BSP-only before INIT\n",
            "[R02BI3AF0] BSP-only before INI\n",
        ) + ROUTE_SERVER_SPAWNED
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 2)
        self.assertEqual(verdict, "RED")


class BootVfsSuccessSequenceTests(unittest.TestCase):
    def test_wave41_success_and_refused_literals_exist_in_source(self):
        # Enumerated by grep of boot_vfs_server and the serve entry
        # in init/src/main.rs (read-only here). Success-path prints
        # in source order: constructed (ConstructServer arm), task
        # spawned (SpawnTask arm), shell caps granted (GrantShellCap
        # arm), task spawned again (Route::Server arm, after the
        # plan loop). The RetypeEndpoint and MarkReady arms print
        # nothing themselves; a MarkReady refusal surfaces only via
        # the NOT-started prefix plus its suffix. The refused
        # suffixes are the current Step:: arm strings, distinct from
        # the stale "(seam B2)" wave-39 fixture suffixes.
        root = Path(__file__).resolve().parent.parent
        main_text = (root / "init/src/main.rs").read_text(encoding="utf-8")
        for literal in (
            'print("[init] VFS server constructed and retained\\n");',
            'print("[init] VFS shell caps granted (slots 12/13)\\n");',
            "[init] VFS server NOT started: stopped at ",
            'Step::GrantShellCap => "shell cap grant refused\\n",',
            'Step::MarkReady => "readiness publish refused\\n",',
            'vfs_boot::Route::Server => print("[init] VFS server '
            'task spawned\\n"),',
            "vfs_server_thread_entry as *const () as u64,",
        ):
            self.assertIn(literal, main_text, f"{literal!r} not in init main")
        constructed_at = main_text.index(
            'print("[init] VFS server constructed and retained\\n");'
        )
        spawned_at = main_text.index(
            'print("[init] VFS server task spawned\\n");'
        )
        granted_at = main_text.index(
            'print("[init] VFS shell caps granted (slots 12/13)\\n");'
        )
        route_at = main_text.index("vfs_boot::Route::Server => print(")
        self.assertLess(constructed_at, spawned_at)
        self.assertLess(spawned_at, granted_at)
        self.assertLess(granted_at, route_at)
        # Serve entry silence: vfs_server_thread_entry only loops
        # serve_one + yield, and neither it nor vfs_server_serve_one
        # contains a print at base, so no composed serve-entry line
        # exists. vfs_boot.rs likewise contains no print at all.
        entry_at = main_text.index("fn vfs_server_thread_entry()")
        serve_slice = main_text[
            main_text.index("fn vfs_server_serve_one() {"):entry_at
        ]
        self.assertNotIn("print(", serve_slice)
        boot_at = main_text.index("fn boot_vfs_server()")
        entry_slice = main_text[entry_at:boot_at]
        self.assertIn("vfs_server_serve_one();", entry_slice)
        self.assertIn("yield_now();", entry_slice)
        self.assertNotIn("print(", entry_slice)
        vfs_text = (root / "init/src/vfs_boot.rs").read_text(
            encoding="utf-8"
        )
        self.assertNotIn("print(", vfs_text)
        # Parser body census: no boot-step key names a constructed,
        # granted, or refused notice, and no pattern matches any
        # composed success-sequence or current refused line.
        for name in slm.BOOT_STEP_PATTERNS:
            self.assertNotIn("constructed", name)
            self.assertNotIn("granted", name)
            self.assertNotIn("refused", name)
        for fixture in (VFS_SUCCESS_SEQUENCE, GRANT_READY_STOPS_CURRENT):
            for line in fixture.splitlines():
                for name, pat in slm.BOOT_STEP_PATTERNS.items():
                    self.assertFalse(
                        pat.match(line),
                        f"{name} must not match wave-41 line: {line!r}",
                    )
                    self.assertFalse(
                        pat.match("note: " + line),
                        f"{name} must not match unanchored line: {line!r}",
                    )

    def test_success_sequence_and_refused_no_boot_credit_verdict_green(self):
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + VFS_SUCCESS_SEQUENCE, GREEN_SIDECAR
        )
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(parsed["boot_status"], "absent")
        self.assertEqual(verdict, "GREEN")
        # The current refused stops likewise earn nothing standing
        # alone (previously exercised only beside the full census).
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + GRANT_READY_STOPS_CURRENT, GREEN_SIDECAR
        )
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(parsed["boot_status"], "absent")
        self.assertEqual(verdict, "GREEN")
        # Beside the full advisory census neither adds anything.
        verdict, parsed, _ = verdict_of(
            GREEN_LOG
            + BOOT_LOG
            + VFS_SUCCESS_SEQUENCE
            + GRANT_READY_STOPS_CURRENT,
            GREEN_SIDECAR,
        )
        self.assertEqual(parsed["boot_markers_found"], 22)
        self.assertEqual(parsed["boot_status"], "complete")
        self.assertEqual(verdict, "GREEN")

    def test_success_sequence_and_refused_cannot_rescue_and_sidecar_gates(self):
        for fixture in (VFS_SUCCESS_SEQUENCE, GRANT_READY_STOPS_CURRENT):
            with self.subTest(fixture=fixture[:32]):
                log = GREEN_LOG.replace(
                    "[R02BI3AF0] BSP-only before INIT\n", ""
                ) + fixture
                verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
                self.assertEqual(parsed["markers_found"], 2)
                self.assertFalse(parsed["markers"]["marker_r02bi3af0"])
                self.assertEqual(parsed["boot_markers_found"], 0)
                self.assertEqual(verdict, "RED")
                verdict, _, _ = verdict_of(GREEN_LOG + fixture, None)
                self.assertEqual(verdict, "INCOMPLETE")
                verdict, _, sidecar = verdict_of(
                    GREEN_LOG + fixture,
                    "iter1_exit_status=1\n"
                    "iter1_timeout_status=not_timed_out\n",
                )
                self.assertEqual(sidecar["exit_status"], 1)
                self.assertEqual(verdict, "RED")

    def test_truncated_success_sequence_variants_per_contract(self):
        # Truncated constructed/granted variants earn zero boot
        # credit and the log stays GREEN on core markers plus
        # sidecar alone.
        for variant in (
            "[init] VFS server constructed and retaine\n",
            "[init] VFS server constructed and retained \n",
            "[init] VFS shell caps granted (slots 12/1\n",
            "[init] VFS shell caps granted\n",
        ):
            with self.subTest(variant=variant):
                verdict, parsed, _ = verdict_of(
                    GREEN_LOG + variant, GREEN_SIDECAR
                )
                self.assertEqual(parsed["markers_found"], 3)
                self.assertEqual(parsed["boot_markers_found"], 0)
                self.assertEqual(parsed["boot_status"], "absent")
                self.assertEqual(verdict, "GREEN")
        # Split across lines the constructed text earns nothing.
        verdict, parsed, _ = verdict_of(
            GREEN_LOG
            + "[init] VFS server constructed and\nretained\n",
            GREEN_SIDECAR,
        )
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(verdict, "GREEN")
        # Truncated core marker plus the full success sequence: RED.
        log = GREEN_LOG.replace(
            "[R02BI3AF0] BSP-only before INIT\n",
            "[R02BI3AF0] BSP-only before INI\n",
        ) + VFS_SUCCESS_SEQUENCE
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 2)
        self.assertEqual(verdict, "RED")


class GrantRefusalSequenceTests(unittest.TestCase):
    def test_wave41_grant_refusal_and_cleanup_literals_exist_in_source(self):
        # Enumerated by grep of the Step::GrantShellCap arm in
        # boot_vfs_server (init/src/main.rs, read-only here). Since
        # wave46 F1 the reply parent is retyped by the spawn arm
        # (before the server locals and configure); the grant arm
        # mints WRITE-only into shell slot 12, then READ-only into
        # slot 13; the caps-granted
        # print fires only when both mints landed (if granted), and
        # the wave-41 partial-grant cleanup (slot 12 landed, slot 13
        # refused) revokes the request parent before reporting
        # SeamBlocked. The cleanup prints nothing.
        root = Path(__file__).resolve().parent.parent
        main_text = (root / "init/src/main.rs").read_text(encoding="utf-8")
        for literal in (
            "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT) "
            "!= u64::MAX",
            "CPTR_VFS_SERVER_CSPACE_ROOT",
            "let endpoint_granted = cnode_mint(",
            "vfs_boot::SHELL_VFS_ENDPOINT_SLOT,",
            "vfs_boot::VFS_SHELL_GRANT_RIGHTS,",
            "vfs_boot::SHELL_VFS_REPLY_SLOT,",
            "vfs_boot::VFS_SHELL_REPLY_RIGHTS,",
            "if granted {",
            'print("[init] VFS shell caps granted (slots 12/13)\\n");',
            "if endpoint_granted {",
            "let _ = cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT);",
        ):
            self.assertIn(literal, main_text, f"{literal!r} not in init main")
        arm = main_text[
            main_text.index("Step::GrantShellCap => {"):main_text.index(
                "Step::MarkReady =>", main_text.index("Step::GrantShellCap => {")
            )
        ]
        spawn = main_text[
            main_text.index("Step::SpawnTask =>"):main_text.index(
                "Step::GrantShellCap =>", main_text.index("Step::SpawnTask =>")
            )
        ]
        self.assertLess(
            spawn.index("retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)"),
            spawn.index("tcb_configure("),
        )
        self.assertLess(
            main_text.index("Step::SpawnTask =>"),
            main_text.index("let endpoint_granted = cnode_mint("),
        )
        self.assertLess(
            arm.index("vfs_boot::SHELL_VFS_ENDPOINT_SLOT,"),
            arm.index("vfs_boot::SHELL_VFS_REPLY_SLOT,"),
        )
        self.assertLess(
            arm.index("vfs_boot::SHELL_VFS_REPLY_SLOT,"),
            arm.index('print("[init] VFS shell caps granted'),
        )
        self.assertLess(
            arm.index('print("[init] VFS shell caps granted'),
            arm.index("let _ = cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT);"),
        )
        self.assertLess(
            arm.index("let _ = cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT);"),
            arm.index("StepOutcome::SeamBlocked"),
        )
        self.assertEqual(
            arm.count('print("[init] VFS shell caps granted'), 1
        )
        # Fixture shape: the partial-grant refusal carries no
        # caps-granted line; the readiness refusal follows one.
        self.assertNotIn(
            "caps granted", PARTIAL_GRANT_REFUSAL_SEQUENCE
        )
        self.assertIn(
            "[init] VFS shell caps granted (slots 12/13)\n",
            GRANT_THEN_READINESS_REFUSAL_SEQUENCE,
        )
        # Parser body census: no boot-step key names a grant,
        # cleanup, revoke, granted, or refused notice, and no
        # pattern matches any composed refusal-sequence line.
        for name in slm.BOOT_STEP_PATTERNS:
            self.assertNotIn("grant", name)
            self.assertNotIn("revoke", name)
            self.assertNotIn("cleanup", name)
            self.assertNotIn("granted", name)
            self.assertNotIn("refused", name)
        for fixture in (
            PARTIAL_GRANT_REFUSAL_SEQUENCE,
            GRANT_THEN_READINESS_REFUSAL_SEQUENCE,
        ):
            for line in fixture.splitlines():
                for name, pat in slm.BOOT_STEP_PATTERNS.items():
                    self.assertFalse(
                        pat.match(line),
                        f"{name} must not match refusal line: {line!r}",
                    )
                    self.assertFalse(
                        pat.match("note: " + line),
                        f"{name} must not match unanchored line: {line!r}",
                    )

    def test_grant_refusal_sequences_no_boot_credit_verdict_green(self):
        for fixture in (
            PARTIAL_GRANT_REFUSAL_SEQUENCE,
            GRANT_THEN_READINESS_REFUSAL_SEQUENCE,
        ):
            with self.subTest(fixture=fixture.splitlines()[2][:32]):
                verdict, parsed, _ = verdict_of(
                    GREEN_LOG + fixture, GREEN_SIDECAR
                )
                self.assertEqual(parsed["markers_found"], 3)
                self.assertEqual(parsed["boot_markers_found"], 0)
                self.assertEqual(parsed["boot_status"], "absent")
                self.assertEqual(verdict, "GREEN")
        # Beside the full advisory census neither sequence adds
        # anything.
        verdict, parsed, _ = verdict_of(
            GREEN_LOG
            + BOOT_LOG
            + PARTIAL_GRANT_REFUSAL_SEQUENCE
            + GRANT_THEN_READINESS_REFUSAL_SEQUENCE,
            GREEN_SIDECAR,
        )
        self.assertEqual(parsed["boot_markers_found"], 22)
        self.assertEqual(parsed["boot_status"], "complete")
        self.assertEqual(verdict, "GREEN")

    def test_grant_refusal_sequences_cannot_rescue_and_sidecar_gates(self):
        for fixture in (
            PARTIAL_GRANT_REFUSAL_SEQUENCE,
            GRANT_THEN_READINESS_REFUSAL_SEQUENCE,
        ):
            with self.subTest(fixture=fixture.splitlines()[2][:32]):
                log = GREEN_LOG.replace(
                    "[R02BI3AF0] BSP-only before INIT\n", ""
                ) + fixture
                verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
                self.assertEqual(parsed["markers_found"], 2)
                self.assertFalse(parsed["markers"]["marker_r02bi3af0"])
                self.assertEqual(parsed["boot_markers_found"], 0)
                self.assertEqual(verdict, "RED")
                verdict, _, _ = verdict_of(GREEN_LOG + fixture, None)
                self.assertEqual(verdict, "INCOMPLETE")
                verdict, _, sidecar = verdict_of(
                    GREEN_LOG + fixture,
                    "iter1_exit_status=1\n"
                    "iter1_timeout_status=not_timed_out\n",
                )
                self.assertEqual(sidecar["exit_status"], 1)
                self.assertEqual(verdict, "RED")

    def test_truncated_grant_refusal_tails_per_contract(self):
        # Truncated refused suffixes and fallback tails earn zero
        # boot credit and the log stays GREEN on core markers plus
        # sidecar alone.
        for variant in (
            "[init] VFS server NOT started: stopped at "
            "shell cap grant refuse\n",
            "[init] VFS server NOT started: stopped at "
            "readiness publish refuse\n",
            "[init] VFS fallback: shell ls/cat report VFS "
            "unavailable (explicit, by desig\n",
            "[init] VFS fallback: shell ls/cat report VFS "
            "unavailable\n",
        ):
            with self.subTest(variant=variant):
                verdict, parsed, _ = verdict_of(
                    GREEN_LOG + variant, GREEN_SIDECAR
                )
                self.assertEqual(parsed["markers_found"], 3)
                self.assertEqual(parsed["boot_markers_found"], 0)
                self.assertEqual(parsed["boot_status"], "absent")
                self.assertEqual(verdict, "GREEN")
        # Split across lines the fallback tail earns nothing either.
        verdict, parsed, _ = verdict_of(
            GREEN_LOG
            + "[init] VFS fallback: shell ls/cat report VFS "
            "unavailable (explicit,\nby design)\n",
            GREEN_SIDECAR,
        )
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(verdict, "GREEN")
        # Truncated core marker plus the full refusal sequence: RED.
        log = GREEN_LOG.replace(
            "[R02BI3AF0] BSP-only before INIT\n",
            "[R02BI3AF0] BSP-only before INI\n",
        ) + PARTIAL_GRANT_REFUSAL_SEQUENCE
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 2)
        self.assertEqual(verdict, "RED")


class ShellDoorNoticeTests(unittest.TestCase):
    def test_cat_ls_door_notice_literals_exist_in_source(self):
        # Enumerated by grep of the ls/cat arms in execute_command
        # (init/src/main.rs, read-only here) and the notice writers
        # in init/src/shell_filecmds.rs. Since wave43 both cat and
        # ls conditional notices fire only when nothing was printed
        # (cat prints drained Read bytes verbatim on success); the
        # send door takes handle+aux0 params. Parse failures
        # route to write_error in both arms.
        root = Path(__file__).resolve().parent.parent
        main_text = (root / "init/src/main.rs").read_text(encoding="utf-8")
        for literal in (
            "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::ReadDir, path, veridian_vfs_proto::types::VfsHandle::new(0), 0)",
            'shell_filecmds::write_conditional(&mut emit, b"ls")',
            'shell_filecmds::write_error(&mut emit, b"ls", shown, e)',
            "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Open, path, veridian_vfs_proto::types::VfsHandle::new(0), veridian_vfs_proto::types::OpenFlags::RDONLY.raw() as u64)",
            'shell_filecmds::write_conditional(&mut emit, b"cat")',
            'shell_filecmds::write_error(&mut emit, b"cat", shown, e)',
            "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Read, &[], open_handle, SHELL_VFS_DATA_BUF_BYTES as u64)",
            "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Close, &[], open_handle, 0)",
        ):
            self.assertIn(literal, main_text, f"{literal!r} not in init main")
        self.assertEqual(
            main_text.count('write_conditional(&mut emit, b"cat")'), 1
        )
        self.assertEqual(
            main_text.count('write_conditional(&mut emit, b"ls")'), 1
        )
        # ls conditional fires only behind the not-printed guard.
        self.assertIn("if !printed {", main_text)
        self.assertLess(
            main_text.index("if !printed {"),
            main_text.index('shell_filecmds::write_conditional(&mut emit, b"ls")'),
        )
        # Cat success silence (wave43): the Ok(parse_cat) success
        # path prints drained Read bytes verbatim, one byte at a
        # time through shell_write_char, and sets printed; it has
        # no print literal and no composed line, so no emitted
        # line can match a BOOT_STEP_PATTERNS entry. Slice pin
        # follows the serve-entry silence precedent in
        # test_wave41_success_and_refused_literals_exist_in_source.
        cat_at = main_text.index("match shell_filecmds::parse_cat(line) {")
        cat_end = main_text.index(
            'shell_filecmds::write_error(&mut emit, b"cat", shown, e)', cat_at
        )
        cat_slice = main_text[cat_at:cat_end]
        cat_guard_at = cat_slice.index("if !printed {")
        success_slice = cat_slice[:cat_guard_at]
        self.assertEqual(
            success_slice.count("shell_write_char(shell_shmem, data_buf[i]);"),
            1,
        )
        self.assertIn("printed = true;", success_slice)
        self.assertLess(
            success_slice.index("shell_write_char(shell_shmem, data_buf[i]);"),
            success_slice.index("printed = true;"),
        )
        self.assertNotIn("print(", success_slice)
        self.assertNotIn("shell_write_str", success_slice)
        self.assertNotIn("emit(", success_slice)
        self.assertLess(
            cat_at + cat_guard_at,
            main_text.index(
                'shell_filecmds::write_conditional(&mut emit, b"cat")', cat_at
            ),
        )
        # No source line in the success slice is itself a
        # BOOT_STEP_PATTERNS-matched (composed boot-step) line.
        for src_line in success_slice.splitlines():
            for name, pat in slm.BOOT_STEP_PATTERNS.items():
                self.assertFalse(
                    pat.match(src_line.strip()),
                    f"{name} must not match cat success source: {src_line!r}",
                )
        cmds_text = (root / "init/src/shell_filecmds.rs").read_text(
            encoding="utf-8"
        )
        for literal in (
            'emit(b": VFS unavailable in this build '
            '(guest end-to-end is conditional).\\r\\n");',
            'b"Usage: ls [path]\\r\\n"',
            'b"Usage: cat <path>\\r\\n"',
            'emit(b": missing path. ");',
        ):
            self.assertIn(literal, cmds_text, f"{literal!r} not in shell_filecmds")
        # Fixture shape: composed "<cmd>" + conditional suffix for
        # both arms, plus the parse-failure usage lines.
        self.assertIn(
            "cat: VFS unavailable in this build (guest end-to-end "
            "is conditional).\n",
            SHELL_DOOR_NOTICES,
        )
        self.assertIn(
            "ls: VFS unavailable in this build (guest end-to-end "
            "is conditional).\n",
            SHELL_DOOR_NOTICES,
        )
        # Parser body census: no pattern matches any composed
        # door-notice line, anchored or unanchored.
        for line in SHELL_DOOR_NOTICES.splitlines():
            for name, pat in slm.BOOT_STEP_PATTERNS.items():
                self.assertFalse(
                    pat.match(line),
                    f"{name} must not match door notice line: {line!r}",
                )
                self.assertFalse(
                    pat.match("note: " + line),
                    f"{name} must not match unanchored line: {line!r}",
                )

    def test_shell_door_notices_no_boot_credit_verdict_green(self):
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + SHELL_DOOR_NOTICES, GREEN_SIDECAR
        )
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(parsed["boot_status"], "absent")
        self.assertEqual(verdict, "GREEN")
        # Beside the full advisory census the notices add nothing.
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + BOOT_LOG + SHELL_DOOR_NOTICES, GREEN_SIDECAR
        )
        self.assertEqual(parsed["boot_markers_found"], 22)
        self.assertEqual(parsed["boot_status"], "complete")
        self.assertEqual(verdict, "GREEN")

    def test_shell_door_notices_cannot_rescue_and_sidecar_gates(self):
        log = GREEN_LOG.replace(
            "[R02BI3AF0] BSP-only before INIT\n", ""
        ) + SHELL_DOOR_NOTICES
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 2)
        self.assertFalse(parsed["markers"]["marker_r02bi3af0"])
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(verdict, "RED")
        verdict, _, _ = verdict_of(GREEN_LOG + SHELL_DOOR_NOTICES, None)
        self.assertEqual(verdict, "INCOMPLETE")
        verdict, _, sidecar = verdict_of(
            GREEN_LOG + SHELL_DOOR_NOTICES,
            "iter1_exit_status=1\niter1_timeout_status=not_timed_out\n",
        )
        self.assertEqual(sidecar["exit_status"], 1)
        self.assertEqual(verdict, "RED")


class ShellWriteErrorNoticeTests(unittest.TestCase):
    def test_write_error_reason_literals_exist_in_source(self):
        # Enumerated by grep of shell_filecmds::write_error in
        # init/src/shell_filecmds.rs (read-only here): the Usage
        # dispatch on the cmd token, the generic-branch ": "
        # separator, and the six byte-exact reason suffixes. The
        # write_error call sites in main.rs and the usage lines
        # themselves are already pinned in ShellDoorNoticeTests;
        # the composed "<cmd>: <path>: <reason>" lines were not.
        root = Path(__file__).resolve().parent.parent
        cmds_text = (root / "init/src/shell_filecmds.rs").read_text(
            encoding="utf-8"
        )
        for literal in (
            'if cmd == b"cat" {',
            "emit(usage_cat());",
            "emit(usage_ls());",
            'emit(b": ");',
            'FileCmdError::NotFound => b": No such file or directory\\r\\n".as_slice(),',
            'FileCmdError::NotDirectory => b": Not a directory\\r\\n".as_slice(),',
            'FileCmdError::IsDirectory => b": Is a directory\\r\\n".as_slice(),',
            'FileCmdError::Denied => b": Permission denied\\r\\n".as_slice(),',
            'FileCmdError::InvalidPath => b": Invalid path\\r\\n".as_slice(),',
            '_ => b": I/O error\\r\\n".as_slice(),',
        ):
            self.assertIn(literal, cmds_text, f"{literal!r} not in shell_filecmds")
        # Fixture shape: one composed line per reason suffix.
        for line in (
            "ls: /nope: No such file or directory\n",
            "ls: /file: Not a directory\n",
            "cat: /d: Is a directory\n",
            "cat: /secret: Permission denied\n",
            "ls: /bad: Invalid path\n",
            "cat: /f: I/O error\n",
        ):
            self.assertIn(line, WRITE_ERROR_NOTICES)
        # Parser body census: no pattern matches any composed
        # write_error line, anchored or unanchored.
        for line in WRITE_ERROR_NOTICES.splitlines():
            for name, pat in slm.BOOT_STEP_PATTERNS.items():
                self.assertFalse(
                    pat.match(line),
                    f"{name} must not match write_error line: {line!r}",
                )
                self.assertFalse(
                    pat.match("note: " + line),
                    f"{name} must not match unanchored line: {line!r}",
                )
            for name, pat in slm.MARKER_PATTERNS.items():
                self.assertFalse(
                    pat.match(line),
                    f"{name} must not match write_error line: {line!r}",
                )

    def test_write_error_notices_no_boot_credit_verdict_green(self):
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + WRITE_ERROR_NOTICES, GREEN_SIDECAR
        )
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(parsed["boot_status"], "absent")
        self.assertEqual(verdict, "GREEN")
        # Beside the full advisory census the notices add nothing.
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + BOOT_LOG + WRITE_ERROR_NOTICES, GREEN_SIDECAR
        )
        self.assertEqual(parsed["boot_markers_found"], 22)
        self.assertEqual(parsed["boot_status"], "complete")
        self.assertEqual(verdict, "GREEN")

    def test_write_error_notices_cannot_rescue_and_sidecar_gates(self):
        log = GREEN_LOG.replace(
            "[R02BI3AF0] BSP-only before INIT\n", ""
        ) + WRITE_ERROR_NOTICES
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 2)
        self.assertFalse(parsed["markers"]["marker_r02bi3af0"])
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(verdict, "RED")
        verdict, _, _ = verdict_of(GREEN_LOG + WRITE_ERROR_NOTICES, None)
        self.assertEqual(verdict, "INCOMPLETE")
        verdict, _, sidecar = verdict_of(
            GREEN_LOG + WRITE_ERROR_NOTICES,
            "iter1_exit_status=1\niter1_timeout_status=not_timed_out\n",
        )
        self.assertEqual(sidecar["exit_status"], 1)
        self.assertEqual(verdict, "RED")


class PreWriteDoorBaselineTests(unittest.TestCase):
    def test_write_verb_and_help_census_absent_from_shell_filecmds(self):
        # Enumerated by grep of init/src/shell_filecmds.rs (read-only
        # here) at the wave47 baseline: the HELP_ census is exactly
        # HELP_LS + HELP_CAT, and no write-verb token, parser, usage,
        # or runner exists. write_conditional/write_error/write_ls_entry
        # are writer helper names, not a `write` shell verb, so the
        # absence pins target the verb spellings specifically. Every
        # absence here flips when the write door lands.
        root = Path(__file__).resolve().parent.parent
        cmds_text = (root / "init/src/shell_filecmds.rs").read_text(
            encoding="utf-8"
        )
        for literal in (
            'pub const HELP_LS: &[u8] = b"  ls [path]     List directory entries (VFS conditional)\\r\\n";',
            'pub const HELP_CAT: &[u8] = b"  cat <path>    Show file contents (VFS conditional)\\r\\n";',
        ):
            self.assertIn(literal, cmds_text, f"{literal!r} not in shell_filecmds")
        self.assertEqual(cmds_text.count("HELP_"), 2)
        for absent in (
            "HELP_WRITE",
            'b"write"',
            'b"write "',
            "parse_write",
            "usage_write",
            "run_write",
        ):
            self.assertNotIn(
                absent,
                cmds_text,
                f"pre-write-door baseline: {absent!r} in shell_filecmds",
            )

    def test_write_verb_absent_from_execute_command_help_text(self):
        # execute_command slice in init/src/main.rs (read-only here):
        # the help branch prints HELP_LS/HELP_CAT and no other
        # file-command help entry, and no b"write" verb dispatch
        # exists anywhere in the function. Absences flip when the
        # write door lands.
        root = Path(__file__).resolve().parent.parent
        main_text = (root / "init/src/main.rs").read_text(encoding="utf-8")
        exec_at = main_text.index("fn execute_command(")
        exec_end = main_text.index("fn shell_main()", exec_at)
        exec_slice = main_text[exec_at:exec_end]
        self.assertEqual(exec_slice.count("HELP_LS"), 2)
        self.assertEqual(exec_slice.count("HELP_CAT"), 2)
        self.assertEqual(exec_slice.count("HELP_"), 4)
        for absent in ("HELP_WRITE", 'b"write"', 'b"write "'):
            self.assertNotIn(
                absent,
                exec_slice,
                f"pre-write-door baseline: {absent!r} in execute_command",
            )
        self.assertNotIn("HELP_WRITE", main_text)
        # Help branch slice: from the b"help" match through the
        # HELP_CAT emit; the write verb must not appear even as
        # help text.
        help_at = exec_slice.index('&raw const *b"help" as *const u8, 4')
        help_end = exec_slice.index("shell_filecmds::HELP_CAT.len(),")
        help_slice = exec_slice[help_at:help_end]
        self.assertIn("HELP_LS", help_slice)
        self.assertIn("HELP_CAT", help_slice)
        for absent in ("HELP_WRITE", 'b"write"', 'b"write "'):
            self.assertNotIn(
                absent,
                help_slice,
                f"pre-write-door baseline: {absent!r} in help text",
            )

    def test_denied_write_line_matches_zero_boot_patterns(self):
        # Fixture shape: write_error generic-branch composition for
        # the Denied suffix (pinned in ShellWriteErrorNoticeTests)
        # with the cmd token swapped from cat to write. No source
        # caller composes this line today (there is no write verb);
        # it is the denied-write shape the door will compose.
        root = Path(__file__).resolve().parent.parent
        cmds_text = (root / "init/src/shell_filecmds.rs").read_text(
            encoding="utf-8"
        )
        self.assertIn(
            'FileCmdError::Denied => b": Permission denied\\r\\n".as_slice(),',
            cmds_text,
            "Denied suffix not in shell_filecmds",
        )
        self.assertIn(
            "write: /secret: Permission denied\n", WRITE_DENIED_NOTICE
        )
        # Parser body census: no pattern matches the composed line,
        # anchored or unanchored (probed wave47: zero of 22).
        for line in WRITE_DENIED_NOTICE.splitlines():
            for name, pat in slm.BOOT_STEP_PATTERNS.items():
                self.assertFalse(
                    pat.match(line),
                    f"{name} must not match denied-write line: {line!r}",
                )
                self.assertFalse(
                    pat.match("note: " + line),
                    f"{name} must not match unanchored line: {line!r}",
                )
            for name, pat in slm.MARKER_PATTERNS.items():
                self.assertFalse(
                    pat.match(line),
                    f"{name} must not match denied-write line: {line!r}",
                )
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + WRITE_DENIED_NOTICE, GREEN_SIDECAR
        )
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(parsed["boot_status"], "absent")
        self.assertEqual(verdict, "GREEN")
        # Beside the full advisory census the line adds nothing.
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + BOOT_LOG + WRITE_DENIED_NOTICE, GREEN_SIDECAR
        )
        self.assertEqual(parsed["boot_markers_found"], 22)
        self.assertEqual(parsed["boot_status"], "complete")
        self.assertEqual(verdict, "GREEN")


class MalformedMarkerTests(unittest.TestCase):
    def test_truncated_core_marker_is_red(self):
        for whole, truncated in (
            (
                "[R02BI3AF0] BSP-only before INIT\n",
                "[R02BI3AF0] BSP-only before INI\n",
            ),
            (
                "[R02BI3B] smp=1 semantics BspOnly mask=0x1 "
                "zero AP targets\n",
                "[R02BI3B] smp=1 semantics BspOnly mask=0x1 "
                "zero AP target\n",
            ),
            (
                "[R02BI1] topology frozen cpus=1 "
                "compatibility=BspOnly\n",
                "[R02BI1] topology frozen cpus=1 "
                "compatibility=BspOnl\n",
            ),
        ):
            with self.subTest(truncated=truncated):
                verdict, parsed, _ = verdict_of(
                    GREEN_LOG.replace(whole, truncated), GREEN_SIDECAR
                )
                self.assertEqual(parsed["markers_found"], 2)
                self.assertEqual(verdict, "RED")

    def test_truncated_advisory_and_new_notices_stay_green(self):
        log = GREEN_LOG + (
            "[KERN] VeridianOS boo\n"
            "[loader] virtio-blk driver spawned successfully\n"
            "[init] VFS server constructed and retained "
            "(seam B2: no transport\n"
            "[init] VFS server task spawned "
            "(seam B2: no transport or grant\n"
            "[init] VFS fallback: shell ls/cat report VFS "
            "unavailable (explicit, by desig\n"
            "[init] Console Server & Shell validation "
            "successful\n"
        )
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(parsed["boot_status"], "absent")
        self.assertEqual(verdict, "GREEN")

    def test_marker_split_across_lines_not_counted(self):
        core_split = GREEN_LOG.replace(
            "[R02BI3AF0] BSP-only before INIT\n",
            "[R02BI3AF0] BSP-only before\nINIT\n",
        )
        cases = (
            ("core", core_split, "RED", 2, 0),
            (
                "boot",
                GREEN_LOG + "[KERN] VeridianOS\nboot\n",
                "GREEN",
                3,
                0,
            ),
            (
                "vfs",
                GREEN_LOG
                + "[init] VFS server constructed and retained "
                "(seam B2:\nno transport yet)\n",
                "GREEN",
                3,
                0,
            ),
            (
                "shell",
                GREEN_LOG
                + "[init] Console Server & Shell validation\n"
                "successful!\n",
                "GREEN",
                3,
                0,
            ),
        )
        for label, log, want_verdict, want_markers, want_boot in cases:
            with self.subTest(label=label):
                verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
                self.assertEqual(parsed["markers_found"], want_markers)
                self.assertEqual(parsed["boot_markers_found"], want_boot)
                self.assertEqual(verdict, want_verdict)

    def test_duplicate_markers_count_once(self):
        verdict, parsed, _ = verdict_of(GREEN_LOG + GREEN_LOG, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(verdict, "GREEN")
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + "[KERN] VeridianOS boot\n" * 3, GREEN_SIDECAR
        )
        self.assertTrue(parsed["boot_markers"]["boot_kern_boot"])
        self.assertEqual(parsed["boot_markers_found"], 1)
        self.assertEqual(parsed["boot_status"], "partial")
        self.assertEqual(verdict, "GREEN")
        verdict, parsed, _ = verdict_of(
            GREEN_LOG + VFS_SHELL_NOTICES + VFS_SHELL_NOTICES,
            GREEN_SIDECAR,
        )
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(verdict, "GREEN")


class CensusOrderingTests(unittest.TestCase):
    # Wave-38 census (Lane 6): BOOT_STEP_PATTERNS is an advisory
    # subset of the kernel/init serial vocabulary (waves 10-21 step
    # lines only), not an inventory of every printed line. The
    # kernel/init bodies carry far more serial_println! and print
    # literals than the census patterns; everything outside the
    # census earns no boot-step credit and cannot move the verdict,
    # which stays governed by the three core markers plus the
    # sidecar exit status. The earn side is pinned exhaustively
    # below (exact key census plus BOOT_LOG coverage both ways);
    # the no-credit side pins sampled literals from each body
    # family, each verified verbatim in its owning source file.
    EXPECTED_KEYS = (
        "boot_kern_boot",
        "boot_init_loader_virtio_spawned",
        "boot_syscall_tcb_configure_argblock_null",
        "boot_syscall_tcb_configure_no_current_thread",
        "boot_syscall_tcb_configure_caller_thread_not_found",
        "boot_syscall_tcb_configure_caller_has_no_vspace_root",
        "boot_syscall_tcb_configure_failed",
        "boot_syscall_tcb_start_failed",
        "boot_syscall_call_copy_to_user_failed",
        "boot_syscall_reply_recv_copy_to_user_failed",
        "boot_linux_init_kernel_marker",
        "boot_linux_init_guest_marker",
        "boot_vmx_guest_prep_entry",
        "boot_vmx_linux_layout_acpi_rsdp",
        "boot_virtio_blk_argv",
        "boot_virtio_blk_invalid_argv_pair",
        "boot_registry_argv",
        "boot_registry_invalid_argv_pair",
        "boot_llm_agent_argv",
        "boot_llm_agent_invalid_argv_pair",
        "boot_vision_agent_argv",
        "boot_vision_agent_invalid_argv_pair",
    )

    # (owning file, source literal, composed serial line). Format
    # placeholders are composed with a representative value.
    UNPATTERNED = (
        ("kernel/src/main.rs", '"[PCI] probe failed: {:?}"',
         "[PCI] probe failed: err"),
        ("kernel/src/main.rs", '"[ACPI] probe failed: {:?}"',
         "[ACPI] probe failed: err"),
        ("kernel/src/main.rs", '"[R02BI3AF0W] BSP-only before INIT"',
         "[R02BI3AF0W] BSP-only before INIT"),
        ("init/src/loader.rs",
         "[loader] Spawning virtio-blk driver agent...",
         "[loader] Spawning virtio-blk driver agent..."),
        ("init/src/loader.rs", "[loader] Failed to allocate TCB",
         "[loader] Failed to allocate TCB"),
        ("init/src/loader.rs",
         "[loader] virtio broker bind unavailable; "
         "skipping driver spawn",
         "[loader] virtio broker bind unavailable; "
         "skipping driver spawn"),
        ("init/src/main.rs", "[init-tx] frame multi-map test OK",
         "[init-tx] frame multi-map test OK"),
        ("init/src/main.rs", "[init-tx] cnode mint OK",
         "[init-tx] cnode mint OK"),
        ("kernel/src/syscall/mod.rs",
         '"[SYSCALL] SYS_SEND: no current thread"',
         "[SYSCALL] SYS_SEND: no current thread"),
        ("kernel/src/syscall/helpers.rs",
         '"[SYSCALL] CREATED_VSPACES registry full, '
         'cannot register new VSpace!"',
         "[SYSCALL] CREATED_VSPACES registry full, "
         "cannot register new VSpace!"),
    )

    def test_wave38_census_keys_and_earn_coverage(self):
        self.assertEqual(
            tuple(slm.BOOT_STEP_PATTERNS), self.EXPECTED_KEYS
        )
        self.assertEqual(len(slm.BOOT_STEP_PATTERNS), 22)
        lines = BOOT_LOG.splitlines()
        # Earn side, exhaustive: every pattern matches at least one
        # BOOT_LOG line (no dead pattern) and every BOOT_LOG line
        # matches at least one pattern (no uncounted fixture line).
        for name, pat in slm.BOOT_STEP_PATTERNS.items():
            self.assertTrue(
                any(pat.match(line) for line in lines),
                f"{name} matches no BOOT_LOG line",
            )
        for line in lines:
            self.assertTrue(
                any(pat.match(line) for pat in slm.BOOT_STEP_PATTERNS.values()),
                f"BOOT_LOG line earns nothing: {line!r}",
            )
        verdict, parsed, _ = verdict_of(GREEN_LOG + BOOT_LOG, GREEN_SIDECAR)
        self.assertEqual(parsed["boot_markers_found"], 22)
        self.assertEqual(parsed["boot_status"], "complete")
        self.assertEqual(verdict, "GREEN")

    def test_wave38_unpatterned_kernel_init_literals_no_credit(self):
        root = Path(__file__).resolve().parent.parent
        texts = {}
        composed = []
        for rel, literal, line in self.UNPATTERNED:
            if rel not in texts:
                texts[rel] = (root / rel).read_text(encoding="utf-8")
            self.assertIn(literal, texts[rel], f"{literal!r} not in {rel}")
            for name, pat in slm.BOOT_STEP_PATTERNS.items():
                self.assertFalse(
                    pat.match(line),
                    f"{name} must not match unpatterned line: {line!r}",
                )
            for name, pat in slm.MARKER_PATTERNS.items():
                self.assertFalse(
                    pat.match(line),
                    f"{name} must not match unpatterned line: {line!r}",
                )
            composed.append(line)
        log = GREEN_LOG + "".join(line + "\n" for line in composed)
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(parsed["boot_markers_found"], 0)
        self.assertEqual(parsed["boot_status"], "absent")
        self.assertEqual(verdict, "GREEN")
        # Beside the full census they add nothing.
        verdict, parsed, _ = verdict_of(log + BOOT_LOG, GREEN_SIDECAR)
        self.assertEqual(parsed["boot_markers_found"], 22)
        self.assertEqual(parsed["boot_status"], "complete")
        self.assertEqual(verdict, "GREEN")
        # Near-miss core line: the F0W variant in source earns no
        # core credit either, so it cannot rescue a missing marker.
        log = GREEN_LOG.replace(
            "[R02BI3AF0] BSP-only before INIT\n",
            "[R02BI3AF0W] BSP-only before INIT\n",
        )
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 2)
        self.assertFalse(parsed["markers"]["marker_r02bi3af0"])
        self.assertEqual(verdict, "RED")

    def test_duplicate_and_interleaved_notices_ordering(self):
        # Parser contract: presence is per pattern over all lines,
        # so duplicates count once and interleaving no-credit
        # notices (VFS/shell, unpatterned kernel/init lines)
        # between repeated core and boot lines changes nothing.
        boot_lines = BOOT_LOG.splitlines()
        half = len(boot_lines) // 2
        unpatterned = "".join(
            line + "\n" for _, _, line in self.UNPATTERNED[:3]
        )
        interleaved = (
            GREEN_LOG.splitlines(keepends=True)[0]
            + VFS_SHELL_NOTICES
            + "".join(line + "\n" for line in boot_lines[:half])
            + unpatterned
            + GREEN_LOG
            + "".join(line + "\n" for line in boot_lines)
            + VFS_SHELL_NOTICES
            + "".join(line + "\n" for line in boot_lines[half:])
            + GREEN_LOG
        )
        verdict, parsed, _ = verdict_of(interleaved, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 3)
        self.assertTrue(all(parsed["markers"].values()))
        self.assertEqual(parsed["boot_markers_found"], 22)
        self.assertTrue(all(parsed["boot_markers"].values()))
        self.assertEqual(parsed["boot_status"], "complete")
        self.assertEqual(verdict, "GREEN")
        # Reversed core order, duplicated, notices between lines:
        # still each marker counted exactly once, verdict GREEN.
        reversed_core = "".join(
            reversed(GREEN_LOG.splitlines(keepends=True))
        )
        log = (
            reversed_core
            + VFS_SHELL_NOTICES
            + reversed_core
            + "[KERN] VeridianOS boot\n" * 2
        )
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 3)
        self.assertEqual(parsed["boot_markers_found"], 1)
        self.assertEqual(parsed["boot_status"], "partial")
        self.assertEqual(verdict, "GREEN")


class CliTests(unittest.TestCase):
    def run_cli(self, log_text, sidecar_text=None):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        (root / "boot.log").write_text(log_text)
        argv = [
            sys.executable,
            str(Path(__file__).with_name("serial_log_markers.py")),
            "--log",
            str(root / "boot.log"),
        ]
        if sidecar_text is not None:
            (root / "boot.cmd.txt").write_text(sidecar_text)
            argv += ["--sidecar", str(root / "boot.cmd.txt")]
        return subprocess.run(argv, capture_output=True, text=True)

    def test_cli_green_exit_0(self):
        proc = self.run_cli(GREEN_LOG, GREEN_SIDECAR)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("verdict=GREEN", proc.stdout)
        self.assertIn("markers_found=3/3", proc.stdout)
        self.assertIn("sidecar_exit_status=124", proc.stdout)
        self.assertIn("wx_status=absent", proc.stdout)

    def test_cli_boot_step_lines(self):
        proc = self.run_cli(GREEN_LOG + BOOT_LOG, GREEN_SIDECAR)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("markers_found=3/3", proc.stdout)
        self.assertIn("boot_markers_found=22/22", proc.stdout)
        self.assertIn("boot_status=complete", proc.stdout)
        self.assertIn("boot_kern_boot=found", proc.stdout)
        self.assertIn("boot_linux_init_guest_marker=found", proc.stdout)
        self.assertIn("boot_virtio_blk_argv=found", proc.stdout)
        self.assertIn(
            "boot_virtio_blk_invalid_argv_pair=found", proc.stdout
        )
        self.assertIn("boot_registry_argv=found", proc.stdout)
        self.assertIn(
            "boot_registry_invalid_argv_pair=found", proc.stdout
        )
        self.assertIn("boot_llm_agent_argv=found", proc.stdout)
        self.assertIn(
            "boot_llm_agent_invalid_argv_pair=found", proc.stdout
        )
        self.assertIn("boot_vision_agent_argv=found", proc.stdout)
        self.assertIn(
            "boot_vision_agent_invalid_argv_pair=found", proc.stdout
        )

    def test_cli_vfs_shell_notices_no_boot_credit(self):
        proc = self.run_cli(GREEN_LOG + VFS_SHELL_NOTICES, GREEN_SIDECAR)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("verdict=GREEN", proc.stdout)
        self.assertIn("markers_found=3/3", proc.stdout)
        self.assertIn("boot_markers_found=0/22", proc.stdout)
        self.assertIn("boot_status=absent", proc.stdout)

    def test_cli_grant_ready_stops_no_boot_credit(self):
        proc = self.run_cli(GREEN_LOG + GRANT_READY_STOPS, GREEN_SIDECAR)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("verdict=GREEN", proc.stdout)
        self.assertIn("markers_found=3/3", proc.stdout)
        self.assertIn("boot_markers_found=0/22", proc.stdout)
        self.assertIn("boot_status=absent", proc.stdout)
        log = GREEN_LOG.replace(
            "[R02BI3AF0] BSP-only before INIT\n", ""
        ) + GRANT_READY_STOPS
        proc = self.run_cli(log, GREEN_SIDECAR)
        self.assertEqual(proc.returncode, 1)
        self.assertIn("verdict=RED", proc.stdout)

    def test_cli_route_server_spawned_no_boot_credit(self):
        log = (
            GREEN_LOG
            + ROUTE_SERVER_SPAWNED
            + NOT_STARTED_PREFIX_LINE
        )
        proc = self.run_cli(log, GREEN_SIDECAR)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("verdict=GREEN", proc.stdout)
        self.assertIn("markers_found=3/3", proc.stdout)
        self.assertIn("boot_markers_found=0/22", proc.stdout)
        self.assertIn("boot_status=absent", proc.stdout)
        log = GREEN_LOG.replace(
            "[R02BI3AF0] BSP-only before INIT\n", ""
        ) + ROUTE_SERVER_SPAWNED
        proc = self.run_cli(log, GREEN_SIDECAR)
        self.assertEqual(proc.returncode, 1)
        self.assertIn("verdict=RED", proc.stdout)

    def test_cli_red_exit_1_on_missing_marker(self):
        proc = self.run_cli(GREEN_LOG.replace("BSP-only before INIT\n", ""), GREEN_SIDECAR)
        self.assertEqual(proc.returncode, 1)
        self.assertIn("verdict=RED", proc.stdout)
        self.assertIn("marker_r02bi3af0=missing", proc.stdout)

    def test_cli_missing_log_exit_2(self):
        proc = subprocess.run(
            [
                sys.executable,
                str(Path(__file__).with_name("serial_log_markers.py")),
                "--log",
                "/nonexistent/boot.log",
            ],
            capture_output=True,
            text=True,
        )
        self.assertEqual(proc.returncode, 2)


if __name__ == "__main__":
    unittest.main(verbosity=2)
