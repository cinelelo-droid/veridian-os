# W25-ARCH-DIAG -- kernel-fix leg closing F-ARCH-A2 + F-ARCH-A3

Kernel-fix lane closing the wave-1 audit's arch/interrupts
diagnostics findings F-ARCH-A2 + F-ARCH-A3 (+ F-INT-03, the
same-class duplicate) in `kernel/src/arch/x86_64/interrupts.rs`.
Branched off `origin/wave1/integration` tip `b02ff4228`;
branch `fix/w25-arch-diag`; ledger
`docs/tracku/AUDIT_FINDINGS.md`; fix pin
`kernel/tests/r01a-host/src/r_fix_arch_diag.rs`; evidence
`kernel/logs/w25-arch-diag/`; sidecar
`kernel/logs/solo-integration/w25-arch-diag.cmd.txt`.

The grant is `kernel/src` for this class only
(`arch/x86_64/interrupts.rs` + the bounded-read helper it
carries) -- verified: `git diff b02ff4228..46d39d259 --
kernel/src` names exactly that one file.

## F-ARCH-A2 (P2) -- #GP stack dump dereferences unvalidated rsp-derived addrs -- CLOSED

Pre-fix, the diagnostic stack walk in `general_protection_handler`
(:422-431) did `unsafe { *(addr as *const u64) }` on
`rsp_aligned + i*8` under a single numeric check
`addr >= 0xffff_8000_0000_0000`. The check proves canonical
form, not mapped-ness: a higher-half hole dereferences into a
#PF *inside* the #GP handler, which the CPU escalates to a
double fault -- the fault and all its diagnostics die together.

The same copy-pasted loop sat in `invalid_opcode_handler` (#UD)
and `page_fault_handler` (#PF): same deref, same escalation (a
second #PF inside the #PF dump is likewise a double fault). All
three sites are in the granted file, so all three now delegate.

Fix: `bounded_stack_dump` -- the dump reads only addresses that
share the live `InterruptFrame`'s own stack page
(`(addr & !0xfff) == frame_page`), on top of the higher-half
check. The frame's page is provably mapped by construction: the
CPU pushed the frame there and the handler is actively reading
it, so no byte of the page can fault. This is the dispatch's
sanctioned fallback: no exported helper names the current kernel
stack's full mapped bounds (`KERNEL_STACKS`,
`CORE_IST_STACKS`, `CORE_KERNEL_STACKS` are module-private
statics), so the window clamps to the frame's page rather than
the stack's extent.

Residual risk class (accepted, recorded in-source):
- A faulting `rsp` near a page boundary yields a truncated dump
  -- only the in-page half of the window prints.
- An `rsp` naming anything outside the handler's own stack page
  yields zero rows (a corrupt or ring-3-shaped frame that
  survived `handle_user_fault`).
- Both outcomes lose diagnostics; neither raises a second fault.
  A wider bound would need new pub surface on `sched`/`tss`
  statics, outside this lane's grant.

## F-ARCH-A3 (P2, = F-INT-03) -- NMI/#DF/#MC print through the SERIAL mutex -- CLOSED

`nmi_handler` (:78-84), `double_fault_handler` (:229-249) and
`machine_check_handler` (:572-577) called `serial_println!`,
which takes `SERIAL.lock()`. All three vectors are IST-delivered
(`NMI_IST_INDEX` / `DOUBLE_FAULT_IST_INDEX` /
`MACHINE_CHECK_IST_INDEX` in `idt.rs`): the exception can land
while the preempted context still holds the serial mutex, and a
locking print there deadlocks mid-fault with no record on the
wire. The #DF body even narrated this hazard then still ran the
locked box dump.

Fix: all three handlers emit end-to-end through the existing
lock-free `serial::emergency_write_*` family -- the same
always-wire idiom the #PF/#DF preambles already use. No new
serial API surface (a `try_` variant or an NMI ring was the
dispatch's alternative if one were needed); the diagnostic
fields are preserved verbatim (NMI/#MC emit rip; #DF emits
rip+rsp+cs+rflags+error_code).

## Discipline kept

- kernel/src bytes confined to `interrupts.rs` + its helper;
  `git diff b02ff4228..46d39d259 -- kernel/src` is exactly that.
- Pins mirror the sibling fix-lane shape: `LANE_HEAD` frozen to
  the content-sha literal `46d39d259`, `BASE` = integration tip
  `b02ff4228`, window assertions literal.
- US-ASCII on every authored surface; the pre-existing box-drawing
  bytes in the file are untouched (the #DF box was deleted, not
  edited, by the lock-free conversion).

## Gates

- `cargo check -p veridian-kernel` -- clean (ambient warnings
  unchanged).
- Paired r01a-host suite, base `b02ff4228` vs lane tip -- the
  comm diff isolates lane-added reds (kernel/src-carrying lanes
  trigger the sanctioned head-only scope/census/bookkeeping
  class: sibling pins counting the new committed bytes).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --check` on interrupts.rs -- authored hunks clean;
  the file carries pre-existing foreign fmt hunks outside the
  lane window.
- Verbatim tails: `kernel/logs/w25-arch-diag/` and the sidecar.
