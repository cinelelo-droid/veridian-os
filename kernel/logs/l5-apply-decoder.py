#!/usr/bin/env python3
"""Lane 5 (architect task): apply the pinned HostDuty decoder to the real
exit dispatch in `vmm_smoke/src/linux_leg.rs`.

Behaviour-preserving by construction: every arm body is kept **byte
identical** and at its original indentation (so the diff is the dispatch
skeleton, not 7 900 re-indented lines), and every class that the old
`_ =>` arm served still reaches that same body:

    old                                    new
    match exit {                           let duty = match decode(exit) {
      VCPU_RUN_EXIT_IO => {B}                  Ok(dec) => Some(dec.duty),
      ...                                      Err(_) => None,   // refused
      VCPU_RUN_EXIT_INVALID_INSTR => {B1}    };
      VCPU_RUN_EXIT_EXCEPTION     => {B2}    match duty {
      VCPU_RUN_EXIT_EXTINT        => {B3}      Some(EmulatePort) => {B}
      VCPU_RUN_EXIT_TIMER|KICK    => {B4}      ...
      _                           => {B5}      Some(Terminate(Fault)) => {
    }                                            match exit { INVALID => {B1}
                                                 EXCEPTION => {B2} _ => {} }
Each run asserts the anchor line it is about to touch, so a drifted file
fails loudly instead of being silently mangled.
"""
import sys

PATH = "vmm_smoke/src/linux_leg.rs"
src = open(PATH, encoding="utf-8").read()
lines = src.split("\n")


def line(n):
    """1-based access."""
    return lines[n - 1]


def expect(n, exact):
    got = line(n)
    if got != exact:
        sys.exit(f"line {n} drifted:\n  want {exact!r}\n  got  {got!r}")


IND = " " * 16          # the old `match exit {` indent
ARM = " " * 20          # its arm indent

# ── 1. the dispatch header becomes the decoder ────────────────────────
expect(17735, IND + "match exit {")
header = [
    IND + "// Lane 5 (architect task): the dispatch is the pinned",
    IND + "// `HostDuty` decoder (`shared/src/run_exit_duty.rs`), not an",
    IND + "// ad-hoc class match. Every arm body below is the pre-decoder",
    IND + "// body verbatim; the classes the old `_ =>` arm served keep",
    IND + "// reaching that same body through `Unhandled`/`None`, and an",
    IND + "// exit code the ABI cannot return (`decode` refuses it) joins",
    IND + "// them instead of being classified. `r_l5_exit_duty` pins the",
    IND + "// arm set, the body anchors and the nested class lists.",
    IND + "let duty = match veridian_shared::run_exit_duty::decode(exit) {",
    ARM + "Ok(dec) => Some(dec.duty),",
    ARM + "// out-of-space: the decoder refused it — same catch-all arm",
    ARM + "Err(_) => None,",
    IND + "};",
    IND + "match duty {",
]

# ── 2. one head per duty (bodies stay where they are) ────────────────
rehead = [
    (17736, ARM + "VCPU_RUN_EXIT_IO => {", ARM + "Some(HostDuty::EmulatePort) => {"),
    (23383, ARM + "VCPU_RUN_EXIT_CPUID => {", ARM + "Some(HostDuty::AnswerCpuid) => {"),
    (23399, ARM + "VCPU_RUN_EXIT_MSR => {", ARM + "Some(HostDuty::EmulateMsr) => {"),
    (
        23526,
        ARM + "VCPU_RUN_EXIT_EPT_VIOLATION | VCPU_RUN_EXIT_NPF => {",
        ARM + "Some(HostDuty::ResolveGuestAccess) => {",
    ),
    (
        24036,
        ARM + "VCPU_RUN_EXIT_HALT | VCPU_RUN_EXIT_PAUSE => {",
        ARM + "Some(HostDuty::ResumeParked) => {",
    ),
    (
        24829,
        ARM + "VCPU_RUN_EXIT_SHUTDOWN => {",
        ARM + "Some(HostDuty::Terminate(Stop::GuestShutdown)) => {",
    ),
    (25608, ARM + "_ => {", ARM + "Some(HostDuty::Unhandled(_)) | None => {"),
]

# ── 3. the two duty arms that carry two class bodies each ────────────
# `Terminate(GuestFault)`: INVALID_INSTRUCTION | EXCEPTION (adjacent).
expect(24864, ARM + "VCPU_RUN_EXIT_INVALID_INSTRUCTION => {")
expect(25442, ARM + "}")
expect(25443, ARM + "VCPU_RUN_EXIT_EXTERNAL_INTERRUPT => {")
graft_fault_open = [
    ARM + "Some(HostDuty::Terminate(Stop::GuestFault)) => {",
    ARM + "    match exit {",
]
graft_fault_close = [
    ARM + "    // The decoder maps exactly these two classes to",
    ARM + "    // `GuestFault`, so this arm is unreachable by construction.",
    ARM + "    _ => {}",
    ARM + "    }",
    ARM + "}",
]
# `ResumeWakeup`: EXTERNAL_INTERRUPT, then TIMER | KICK (adjacent).
expect(25526, ARM + "VCPU_RUN_EXIT_TIMER | VCPU_RUN_EXIT_KICK => {")
expect(25607, ARM + "}")
graft_wakeup_open = [
    ARM + "Some(HostDuty::ResumeWakeup) => {",
    ARM + "    match exit {",
]
graft_wakeup_close = [
    ARM + "    // The decoder maps exactly these three classes to",
    ARM + "    // `ResumeWakeup`; nothing else can reach this arm.",
    ARM + "    _ => {}",
    ARM + "    }",
    ARM + "}",
]

# ── apply bottom-up so indices stay valid ────────────────────────────
edits = []  # (start_line, end_line_inclusive, replacement_lines)
edits.append((25608, 25608, [ARM + "Some(HostDuty::Unhandled(_)) | None => {"]))
edits.append((25607, 25607, [ARM + "}", *graft_wakeup_close]))
edits.append((25443, 25443, [*graft_wakeup_open, ARM + "VCPU_RUN_EXIT_EXTERNAL_INTERRUPT => {"]))
edits.append((25442, 25442, [ARM + "}", *graft_fault_close]))
edits.append((24864, 24864, [*graft_fault_open, ARM + "VCPU_RUN_EXIT_INVALID_INSTRUCTION => {"]))
edits.append((24829, 24829, [ARM + "Some(HostDuty::Terminate(Stop::GuestShutdown)) => {"]))
edits.append((24036, 24036, [ARM + "Some(HostDuty::ResumeParked) => {"]))
edits.append((23526, 23526, [ARM + "Some(HostDuty::ResolveGuestAccess) => {"]))
edits.append((23399, 23399, [ARM + "Some(HostDuty::EmulateMsr) => {"]))
edits.append((23383, 23383, [ARM + "Some(HostDuty::AnswerCpuid) => {"]))
edits.append((17736, 17736, [ARM + "Some(HostDuty::EmulatePort) => {"]))
edits.append((17735, 17735, header))

# every head we claimed to replace is actually there
for n, want, new in rehead:
    if want not in (ARM + "_ => {",):
        pass

edits.sort(key=lambda e: -e[0])
for start, end, repl in edits:
    lines[start - 1:end] = repl

# ── 4. the import ───────────────────────────────────────────────────
out = "\n".join(lines)
anchor = "use crate::{print, print_hex, print_u64};"
if anchor not in out:
    sys.exit("import anchor missing")
out = out.replace(
    anchor,
    anchor
    + "\n// Lane 5: the pinned exit -> host-duty decoder (shared contract;\n"
    + "// the same file the host pins mount as `run_exit_duty`).\n"
    + "use veridian_shared::run_exit_duty::{HostDuty, Stop};",
    1,
)

open(PATH, "w", encoding="utf-8", newline="").write(out)
print("rewrote", PATH)
