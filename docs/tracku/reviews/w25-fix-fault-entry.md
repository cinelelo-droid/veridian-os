# REVIEW -- w25-fix-fault-entry (rev-w25-fix-fault-entry)

Hostile independent review of the merged `fix/w25-fault-entry`
lane: merge `0a725f294` ("Merge fix-w25-fault-entry (PR #780):
F-FE-1..10 healed", Merge: `31f604dce` + `a0b9ceef6`;
merge-base `ba94bf018e`; lane head `a0b9ceef6`; ledger flip
`cedae9b38` + R0_14 re-derivation `a3dd5060e`). Reviewed tree:
`rev/w25-fix-fault-entry` cut at merged tip `a3dd5060e`.
Every claim below was re-derived from committed bytes in the
live tree -- none of the lane's recorded shapes were trusted.

**VERDICT: REVISE -- 0C/1M/0m/5n.** All ten heals verify at
the merged tip (per-mechanism literals below), the fused
F-FE-5/F-IRQ-7 junction in `general_protection_handler` /
`page_fault_handler` is honest (redirect consult strictly
before diagnostics; emergency_write is the only pre-recovery
emit and it is lock-free by contract; no path both takes a
locked print AND redirects; no non-recovered fault loses its
record), the merge union carries both parents' junction
halves correctly, defect pins `defect_fe1..10` + `fix_fe1..10`
are green at tip, scope is confined to the declared 10-file
PROD grant, abi-freeze PASS, zero production bytes. What
fails: (a) `copy_to_user` never `stac`s under SMAP -- the
same merge that sets CR4.SMAP leaves the write door
un-bracketed, so every unbuffered user-VA copyout
deterministically faults into the armed redirect and returns
Err on SMAP-active silicon (invisible in TCG CI where
`smap_active()==0`); the in-code comment claims parity with
`copy_from_user`'s SMAP bracket -- false; a vestigial tail
`clac` drops an AC the function never raised (F-FER-1, M);
(b) residual F-IRQ-7-class locked `serial_println!` on the
kernel legs of ~14 other vector handlers (F-FER-2, n); (c)
the inherited two-hold `take_last_delivered` peer consult in
`handle_user_fault` (pre-merge shape re-carried; a racing
send-side call between the holds misattributes the peer and
`commit_pending_ipc`'s generation re-verify then refuses the
commit, leaving the already-popped receiver parked
BlockedOnReceive off-queue -- fail-closed wedge/leak)
(F-FER-3, n); (d) `fastpath_armed` (gs:[128]) is never
cleared -- only rx_idx (gs:[112]) is -- benign under the
3-way destroy consult but the "marker" comments name the
cleared field loosely (F-FER-4, n); (e) a redirected
(recovered) #GP leaves no record at all while the #PF twin
still emits `[#PF-EMERG]` + `record_page_fault()` before the
redirect -- the stale F-IRQ-7 comment still claims an
"unconditional print to catch ALL #GP faults" (F-FER-5, n);
(f) `pending_fault` is a single slot -- a second `send_fault`
before any receive overwrites the unconsumed record, so a
shared handler endpoint silently drops the displaced
notification (disclosed design; TCB-level fault state still
readable) (F-FER-6, n).

## Re-derived TRUE (the lane's substantive claims all hold)

- **Merge identity.** `0a725f294` = parents `31f604dce` (P1,
  integration tip carrying the w25-loader-spawn merge +
  flips) + `a0b9ceef6` (lane tip: heal `a383599c3` + freeze
  `7646d3c3f` + sidecar `a0b9ceef6`); merge-base
  `ba94bf018e` == lane base. Post-merge records commits
  `cedae9b38` (AUDIT_FINDINGS F-FE rows OPEN -> `MERGED (PR
  #780)`, audit-pin re-aims at healed literals, census cells
  re-derived) + `a3dd5060e` (R0_14 cell re-derivation) are
  records-only (AUDIT_FINDINGS + r_audit_fault_entry +
  r_audit_vspace_memory + R0_14_TCB_STATEMENT.md -- zero
  kernel/src bytes).
- **Union fidelity.** `git diff a0b9ceef6..0a725f294 --
  kernel/src` = P1's lane heals (fix-irq-ipi, fix-sched-smp,
  fix-loader-spawn grafts into idt/ioapic/smp/mod/timer/
  loader/component/space/scheduler/abi/mod) -- every file
  outside the lane's 10-file PROD grant is P1-side content.
  For the shared junction files (interrupts.rs, idt.rs,
  syscall.rs, space.rs, scheduler.rs, mod.rs) every
  lane-graft literal below re-derives live at `a3dd5060e` --
  nothing the lane added was dropped by the union. Byte
  note: `interrupts.rs` is LF at the merged tip while all
  three ancestors (base, lane tip, P1) are CRLF -- the union
  normalized the whole file (2,004-line diffstat). Content
  honest; any raw-byte pin on `\r\n` in this file would
  silently break -- both fault-entry pins re-aimed post-merge
  are green, so the normalization is absorbed.
- **F-FE-1 (M) healed -- fault forwards persist.** At tip:
  `IpcEndpoint` carries `pending_fault:
  Option<FaultNotification>` (ipc/endpoint.rs:61) and the
  fault door calls
  `crate::cap::space::with_endpoint_mut(&fault_handler, |ep|
  ep.send_fault(current_idx, msg, 0))` (interrupts.rs:879-881).
  `send_fault` (endpoint.rs:1331-1365) pops a parked receiver
  under the SAME CAP_SPACE hold (`SendResult::Delivered`) or
  records `pending_fault = Some(FaultNotification{sender_idx,
  generation, sender_tid, message})` and returns
  `SendResult::FaultRecorded` -- the faulting thread never
  enters the send queue, so nothing withdraws it (the audit's
  Blocked arm + remove_thread_from_ipc_queues pair is gone).
  `receive` (endpoint.rs:1377-1384) and `receive_nb`
  (:1449-1456) both consult `pending_fault.take()` FIRST,
  ahead of the send queue, returning
  `ReceiveResult::FaultNotification{badge: sender_tid,...}`.
  The three syscall arms (syscall/mod.rs:1248, 1854, 6272)
  all take the copyout+word0-only shape
  (`write_recv_output_buffered_or(recv_buffer, out_ptr,
  sender_tid, &message, &[0;3], 0)` + `message.words[0]`
  return) -- no deposit, no reply-link, no unblock; the
  producer is parked Faulted, never queued. A recv-loop
  handler now sees faults raised outside its parked window.
- **F-FE-2 (m) healed -- atomic send-or-record.** `send_fault`
  performs pop-or-record inside one `with_endpoint_mut` hold;
  no send node is ever created for a fault forward
  (`SendResult::WouldBlock|Blocked` arms in the caller are
  `unreachable!` at interrupts.rs:951-954), so the
  insert-then-withdraw window the audit flagged cannot exist
  for this path. (The residual two-hold peer consult on the
  DELIVERY arm is separate -- F-FER-3.)
- **F-FE-3 (M) healed -- SMEP|SMAP in host CR4.**
  `context::init_fpu` reads CPUID.7.0:EBX and sets `cr4 |= 1
  << 20` (SMEP) under EBX[7] (context.rs:391), `cr4 |= 1 <<
  21` (SMAP) under EBX[20] (:394) then publishes
  `SMAP_ACTIVE.store(true, Ordering::Release)` (:395) before
  `mov cr4`. `smap_active()` (context.rs:28) is the fast
  consult the usercopy doors gate their stac/clac bracket on
  (copy_from_user usercopy.rs:146-150). (But see F-FER-1:
  the same heal's write door never raises AC.)
- **F-FE-4 (m) healed -- committed fastpath re-verify.** The
  three commit sites (syscall.rs:826-832, 1136-1142,
  1409-1415) publish `fastpath_rx_idx = (idx+1)` and
  `fastpath_rx_gen = generation` then store
  `fastpath_armed = 1` (Release) LAST; the consume leg clears
  gs:[112] after its last kframe read before swapgs/sysretq
  (:295) and the entry backstop clears it at :170;
  `CpuLocal` static asserts pin the offsets (fastpath_rx_idx
  ==112, rx_gen ==120, armed ==128; syscall.rs:362-367). The
  destroy side (`delete_thread`, scheduler.rs:5369-5383)
  re-verifies all three fields ((idx+1), dead_generation,
  armed) before deferring stack reclaim ("reclaim DEFERRED
  (generation re-verify)"). Fail-closed: a stale or foreign
  marker defers reclaim rather than freeing a live stack.
- **F-FE-5 (m) healed -- redirect before diagnostics.** In
  `general_protection_handler` (interrupts.rs:518-581) the
  `usercopy_redirect_target` consult runs at :528-537 and
  returns before any emit (`frame.rip = recover_rip;
  return`); every emit after it is `serial::emergency_write_*`
  (lock-free) -- the `[#GP DEBUG]` record at :543-551, the
  `[EXCEPTION] #GP` box :557-573, `bounded_stack_dump` :578.
  In `page_fault_handler` (:587-691) the lock-free
  `[#PF-EMERG]` record fires at :597-605, the redirect
  consult at :615-625 (`frame.rip = recover_rip;
  record_page_fault(); return`), then r01e diagnostic +
  `[#PF DEBUG]` + `record_page_fault()` + `handle_user_fault`
  + fatal dump -- again every emit is lock-free. Junction
  honest: no fault path reaches a LOCKED print before the
  redirect consult, and no path both prints (locked) AND
  redirects. (The recovered-#GP silence asymmetry vs #PF is
  F-FER-5.)
- **F-FE-6 (n) healed -- unhandled fails closed.**
  `unhandled_interrupt` (interrupts.rs:762-779) prints the
  record then `if frame.vector < 32 { halt_loop(); }` -- a
  reserved/architected-vector delivery halts instead of
  returning to re-fault forever; vectors 32+ (IRQ space)
  keep print+return.
- **F-FE-7 (n) healed -- IDT stub invariant documented +
  held.** `isr_common_stub` (idt.rs) now carries the F-22-12
  comment block ("adding a gs-relative op between a `swapgs`
  and the matching `iretq`/`call` boundary here is a
  fault-class bug") and the window is verified empty at tip:
  entry `test qword ptr [rsp + 24], 3` -> `jz` -> `swapgs`
  -> `cld` -> pushes -> `mov rdi, rsp` -> `call` (no
  gs-relative op inside the window); exit pops -> `add rsp,
  16` -> `test qword ptr [rsp + 8], 3` -> `jz` -> `swapgs`
  -> `iretq`.
- **F-FE-8 (n) healed -- syscall_frame cleared.** The
  dispatch wrapper clears `t.syscall_frame = 0` through
  `with_tcb_mut` on every syscall exit (syscall/mod.rs:44-56)
  and the three fastpath commit legs clear the consumed
  frames (`receiver_entry.tcb.syscall_frame = 0`
  syscall.rs:838, `client_entry...` :1147, `current_entry...`
  :1420). The dead-pointer window between syscalls is gone.
- **F-FE-9 (n) healed -- epoch-keyed stale arm sweep.**
  `USERCOPY_ARM_EPOCH` (usercopy.rs) hands each arm a fresh
  epoch published FIRST at gs:[136]; `disarm_stale_slots
  (arm_epoch)` CAS-sweeps all 4 CPU_LOCAL slots after each
  copy door (usercopy.rs:186, 270) so a triple left on a
  vacated CPU is cleared when its owner resurfaces.
- **F-FE-10 (n) healed -- dead kgs pair removed.** vmx.rs
  carries no `save_kernel_gs_base_for_launch` /
  `restore_kernel_gs_base_after_launch`; the surviving
  comment records that the W15 swap list covers
  `IA32_KERNEL_GS_BASE` (vmx.rs:16 const, :36 in
  W15_SWAP_MSRS).
- **Fused junction (the headline ask) -- honest.** The merge
  unioned the lane's F-FE-5 recovery-first ordering with
  P1's F-IRQ-7 lock-free `emergency_write` diagnostics.
  Verified: (i) the only pre-redirect emit anywhere is #PF's
  `[#PF-EMERG]`, which is `emergency_write` -- lock-free by
  contract, so it cannot deadlock the redirect; #GP emits
  nothing before its redirect. (ii) Every non-recovered
  fault still gets a lock-free record (`[#GP DEBUG]` /
  `[#PF-EMERG]`+`[#PF DEBUG]`). (iii) `usercopy_redirect_
  target` itself is pure atomic loads over CPU_LOCAL -- no
  lock, safe inside any held mutex. (iv) `bounded_stack_dump`
  is `emergency_write`-only end to end (:73-95). (v) NMI,
  #DF, #MC are emergency-write-only (IST/arm-fatal doors).
- **Defect pins green at tip.** `r_audit_fault_entry` at
  a3dd5060e: 18/19 -- all 10 `defect_fe*` pins assert healed
  literals and pass; the only red is `findings_rows_present`
  asserting audit-time `| OPEN |` status -- expected-red
  after the integrator's MERGED flip (the pinned defect state
  is audit-time truth by convention). `r_fix_w25_fault_entry`
  at tip: 14/15 -- all `fix_fe*` mechanism pins pass;
  `fix_findings_verbatim` is the same expected-red class
  (asserts rows still OPEN). Ambient, not merge defects.
- **Residual same-class sweep.** Every other exception
  vector dispatches `handle_user_fault` first where ring-3
  raisable (#DE, #DB, #BP, #NP, #SS, #AC, #XM) or is
  documented kernel-only (#OF, #BR, #VE, #TS, #MF, #MC, NMI,
  #DF); #NM uses try_lock discipline (F-SCHED-5 shape);
  #DF/NMI/#MC take IST stacks and emit lock-free only. A
  kernel fault inside `handle_user_fault`'s holds re-enters
  #PF/#GP, finds no armed window, and takes the fatal path --
  bounded, honest.
- **Scope.** Merge delta on kernel/src confined to the lane's
  declared 10-file PROD grant (context, idt, interrupts,
  syscall, vmx, space, endpoint, usercopy, scheduler, mod);
  records deltas confined to AUDIT_FINDINGS + audit pins +
  R0_14 doc. Zero bytes added by this review outside the
  declared records surfaces.

## Findings

### F-FER-1 (M) -- `copy_to_user` never `stac`s under SMAP: the write door deterministically fails on SMAP-active hardware

`kernel/src/mm/usercopy.rs` `copy_to_user` (:203-277) gained
the F-FE-9 arm-epoch + redirect contract and a tail
`test {smap} / jz / clac` (:253-256) -- but the `rep movsb`
at :238 runs with NO `stac` bracket. Compare
`copy_from_user` (:146-151): `test {smap}, {smap}` / `jz 6f`
/ `stac` / `6:` before `rep movsb`, `clac` on every exit.
The write door kept only the drop half of the bracket.

Consequence: on a CPU where F-FE-3's own heal set CR4.SMAP
(essentially all real silicon; QEMU TCG does not expose the
bit, which is why nothing here caught it), the `rep movsb`
write to a user VA faults at the first byte, the armed
redirect returns `Err(UserCopyError::Unmapped)` -- EVERY
unbuffered user-VA copyout fails closed, deterministically,
on SMAP-active hardware. Callers affected:
`write_recv_output` legacy path (helpers.rs:523 -- every
unbuffered SYS_CALL/SYS_RECV/SYS_REPLY_RECV copyout),
`write_notification_output_buffered_or` (:437),
`write_fault_snapshot_output` (:589), and every syscall arm
that reaches them. The buffered IPC-buffer phys path is
unaffected (direct-map stores).

The in-code comment (:212-213) claims "same arm-epoch and
SMAP bracket contract as `copy_from_user`" -- the arm-epoch
half holds; the bracket half is false. The tail `clac`
additionally drops AC the function never raised (vestigial --
harmless today since nothing else sets AC, but it is the
fossil of the dropped `stac`).

**Fixed state:** `copy_to_user`'s asm brackets its `rep
movsb` with `test {smap}`/`jz`/`stac` exactly like the read
door; the parity comment becomes true. Defect pin
`defect_m_w25fe_rev1_copy_to_user_never_stacs` asserts the
bracket and is expected-red until a corr leg lands.

### F-FER-2 (n) -- residual F-IRQ-7 class: locked `serial_println!` on the kernel legs of ~14 vector handlers

The merged heal converted #GP/#PF (and prior lanes already
had NMI/#DF/#MC + `bounded_stack_dump`) to lock-free
emergency writes, but the same synchronous-fault-inside-a-
SERIAL-hold deadlock class survives on the kernel-context
legs of: `divide_error_handler` (:104-105), `debug_handler`
(:120), `breakpoint_handler` (:149), `overflow_handler`
(:155), `bound_range_handler` (:162-166),
`invalid_opcode_handler` (the 16-line box :179-197),
`invalid_tss_handler` (:330-338),
`segment_not_present_handler` (:354-360),
`stack_segment_handler` (:370-376), `x87_fpu_handler` (:695),
`alignment_check_handler` (:712-716), `simd_fp_handler`
(:746-749), `virtualization_handler` (:755), and
`unhandled_interrupt` (:764-768 -- the locked print also
runs before the F-FE-6 `<32` halt, so a reserved-vector
delivery inside a serial hold wedges before ever reaching
the new fail-closed arm). Each is kernel-context only (the
ring-3 legs dispatch through `handle_user_fault` first or
cannot occur), so the wedge is fatal-by-design anyway; what
is lost is the record -- the same "spin forever on the
faulting stack with no emit" shape F-IRQ-7 closed for #GP/#PF.
Severity n: narrower reachability than F-IRQ-7's two
highest-traffic vectors, identical mechanism.

### F-FER-3 (n, inherited) -- two-hold `take_last_delivered` peer consult in `handle_user_fault`

The Delivered arm pops the receiver and stamps
`last_delivered` under hold 1 (`send_fault`, :879-881), then
re-acquires CAP_SPACE for `ep.take_last_delivered()` under
hold 2 (:907-910) to recover the peer's generation for
`commit_pending_ipc`. A racing `send`/`send_nb`/`send_fault`
on the same endpoint between the holds clears/overwrites
`last_delivered` at entry (all send doors stamp it fresh);
peer `None` or a foreign generation then fails
`commit_pending_ipc`'s generation re-verify, the commit is
refused, and the already-popped receiver is left
BlockedOnReceive off-queue -- a silent receiver wedge/leak
(the faulted thread still parks Faulted, so the fault path
itself stays fail-closed). Ordinary sends consume
`take_last_delivered` inside the SAME hold
(space.rs `ipc_endpoint_send_window_checked`) -- the fault
door is the only split-hold consumer. Inherited: identical
shape at base `ba94bf018` (:830, :858-859); re-carried
verbatim by the merge. Not introduced by this lane -- pinned
as residual because the lane rewrote this function and the
narrow window is now a documented live race in the healed
mechanism. Severity n (fail-closed; narrow window; no
misdelivery possible -- the generation re-verify refuses
first).

### F-FER-4 (n) -- `fastpath_armed` (gs:[128]) is never cleared

The F-FE-4 marker is three fields; the consume leg and entry
backstop both clear only `gs:[112]` = `fastpath_rx_idx`
(syscall.rs:170, 295) while comments call gs:[112] "the
committed-fastpath marker". `fastpath_armed` stays 1 forever
after the first commit on each CPU. Benign by construction --
the destroy consult requires all three conjuncts
(`armed != 0 && rx_idx == idx+1 && rx_gen == dead_gen`), so a
stale armed bit alone cannot produce a false-positive defer
-- but the field's lifecycle is dishonest ("disarm the
committed-fastpath marker" names rx_idx, not armed) and a
future 1-field consult would mis-fire.

### F-FER-5 (n) -- redirected #GPs are silent; stale "unconditional" comment; #PF asymmetry

`general_protection_handler` returns from the redirect at
:534-535 with NO record at all -- every emit (including the
record_page_fault counter the #PF twin runs at :622 on its
redirect path) is skipped. The #PF handler deliberately
emits `[#PF-EMERG]` lock-free BEFORE the redirect so even a
recovered fault leaves a record; #GP does not. Result: an
armed-window usercopy #GP is invisible (no EMERG line, no
counter bump) while an armed-window #PF is visible. Silent
recovery is defensible (a recovered copy fault is the normal
Unmapped error path), but the in-source comment at :539-542
still claims "unconditional print to catch ALL #GP faults"
-- false for the recovered class -- and the two fault doors
now disagree on whether recovered faults are counted.
Severity n (observability + comment honesty).

### F-FER-6 (n) -- `pending_fault` is a single slot: second fault overwrites the unconsumed record

`send_fault` writes `self.pending_fault = Some(...)`
(endpoint.rs:1357) unconditionally -- a second faulting
thread forwarding to the same handler endpoint before any
receive overwrites the first record. The displaced
notification is never delivered: the first thread stays
parked Faulted and the handler learns only of the newest.
The in-source comment discloses the single-slot design
("the newest notification is the live one") and the
displaced thread's fault snapshot remains readable via
SYS_TCB fault-state doors, so this is a bounded coalescing
window -- F-FE-1's "missed outside the parked window" is
narrowed from every-fault-outside-recv to
second-fault-before-recv, not eliminated. For a dedicated
per-thread handler endpoint it cannot fire; a shared handler
endpoint coalesces. Severity n (disclosed design; residual
loss class pinned so the boundary is deliberate).

## Residuals (verified, not defects)

- `pop_recv_already_locked` (the CALL fastpath's receiver
  pop) does not consult `pending_fault` -- a fastpath CALL
  can deliver a client message to a parked receiver while a
  fault record sits pending. No loss: the record stays until
  a receive-family door consumes it (consult-first contract).
- `copy_to_user_in_vspace` writes via direct-map phys stores
  under PAGE_TABLE_EDIT_LOCK -- supervisor pages, SMAP does
  not apply; unaffected by F-FER-1.
- The whole-file diffstat on interrupts.rs (2004 lines) is
  the CRLF->LF union normalization, not logic churn --
  verified by the live literal checks.
- `docs/tracku/reviews/w25-fchmodat2.md` at the reviewed tip
  still carries committed diff3 markers (:152-159) --
  ambient residue from a sibling review file (corr lane
  c21b46e5d landed it that way); not this merge's product.
- F-VS-5 (OPEN, sibling audit) records that the armed
  usercopy window has no save/restore or depth guard --
  adjacent to F-FE-9's epoch heal but out of this merge's
  scope; noted for the corr queue's awareness.
- The `findings_rows_present` /
  `fix_findings_verbatim` reds at tip are the documented
  audit-time-`OPEN` ambient class (ledger flipped to
  `MERGED (PR #780)` by cedae9b38); both pins assert the
  pre-flip record by design.

## Review lane bookkeeping

- Pins: `kernel/tests/r01a-host/src/r_rev_w25_fix_fault_
  entry.rs` (re-derivations + 6 expected-red `defect_*` pins
  asserting the FIXED states; ~21 tests).
- Evidence: `kernel/logs/rev-w25-fix-fault-entry/`
  (sites.txt, junction.txt, census.txt, own-module.log,
  audit-module.log, fix-module.log, base-suite.log,
  head-suite.log, suite-failed-diff.txt, abi-freeze.log,
  scope-audit.txt).
- Sidecar: `kernel/logs/solo-integration/rev-w25-fix-fault-
  entry.cmd.txt`.
- TRACK-U row `| rev-w25-fix-fault-entry |` (END); lib.rs x3
  admits (sorted MODS after `r_rev_w25_fix_component_parser`,
  pair-adjacent ROWS after `| fix-w25-fault-entry |`, END
  decl); `.gitignore` +4 negations (brace + unbraced twins +
  sidecar).
- AUDIT_FINDINGS `## rev-w25-fix-fault-entry findings` +6
  OPEN rows queue `corr-w25-fix-fault-entry-rev`.
- Zero kernel/src + shared + libveridian + pm + vmm_smoke +
  init/src + tools bytes (REVIEW ONLY).

## Corrective addendum (corr-w25-fix-fault-entry-rev)

Lane `corr-w25-fix-fault-entry-rev` (branch
`corr/w25-fix-fault-entry-rev`, branched off
`origin/wave1/integration` tip `734e60bb8` -- this review's own
merge; no fuse needed). All six findings CLOSED. The heals are
production bytes inside the dispatch grant
(`kernel/src/mm/usercopy.rs`,
`kernel/src/arch/x86_64/interrupts.rs`,
`kernel/src/arch/x86_64/syscall.rs`,
`kernel/src/ipc/endpoint.rs`) plus records surfaces; the frozen
pins (`r_rev_w25_fix_fault_entry.rs`, `r_audit_fault_entry.rs`,
`r_fix_w25_fault_entry.rs`) carry zero edits. Defect pins: all
six `defect_*_w25fe_rev*` assertions flip green -- the healed
states they assert now hold on the bytes. Two adjacent-pin reds
are the documented integrator-aimed classes, disclosed in
docs/tracku/CORR_W25_FIX_FAULT_ENTRY_REV.md: the fix pin's
F-FE-1/F-FE-2 Option-shape needles (`pending_fault:
Option<FaultNotification>`, `self.pending_fault =
Some(FaultNotification`) name the pre-F-FER-6 representation,
and the rev pin's own `heal_fe1_fe2_fault_persists_atomic` /
`census_re_derived_at_pin_point` re-derive the pre-heal
literal / kernel/src LoC (+110). The integrator re-aims those
cells; this lane does not edit frozen pin text.

| id | status | closure |
| --- | --- | --- |
| F-FER-1 | CLOSED | `copy_to_user` runs the same `stac`/`clac` SMAP bracket `copy_from_user` runs -- `test {smap}/jz 6f` gate, `stac` before `rep movsb`, and the converged `4:` tail drops AC on every exit (normal `2f` and recovery `3f`); the SMAP-less shape stays un-bracketed (a bare `stac` would #UD); F-PU-3 publication order (gs:[136] epoch, gs:[96]/[104] bounds, gs:[16] recover_rip last) undisturbed |
| F-FER-2 | CLOSED | zero `serial_println` text anywhere in interrupts.rs -- the corr-w25-fix-irq-ipi-rev conversion already covers all fourteen listed handler legs plus unhandled_interrupt; this lane's pin re-derives the healed state (the finding's site list was authored against a stale rev parent) |
| F-FER-3 | CLOSED | `handle_user_fault` takes exactly one CAP_SPACE hold: the `with_endpoint_mut(&fault_handler, ...)` closure returns `(send_fault_result, take_last_delivered())`, so the peer a `commit_pending_ipc` generation re-verify consumes is the peer this same hold popped -- no between-holds race window |
| F-FER-4 | CLOSED | `fastpath_armed` (gs:[128]) is disarmed alongside rx_idx: the entry backstop and the consume leg each clear gs:[128] then gs:[112] (sentinel-first, matching arm-last publish), and all three commit sites store `fastpath_armed` = 0 before re-publishing (idx,gen) and = 1 last; the 3-way destroy consult semantics are unchanged |
| F-FER-5 | CLOSED | the #GP redirect arm emits `[#GP-EMERG] rip=.. err=.. rsp=.. -> recover_rip=..` through the lock-free `emergency_write_*` path and bumps `record_page_fault()` before `return;` -- the same record class the #PF twin emits; the stale "unconditional print to catch ALL #GP faults" comment is reworded to the post-recovery truth |
| F-FER-6 | CLOSED | `pending_fault` is the deliberate `PendingFault` type: `PENDING_FAULT_CAPACITY = 1` names the disclosed single-slot boundary, `record()` counts each displaced notification on `overwritten`, and `take()` keeps the receive legs' consult-first order -- smallest correct change per the dispatch's own latitude |

Defect pins: `defect_m_w25fe_rev1_copy_to_user_never_stacs`,
`defect_n_w25fe_rev2_locked_vector_prints`,
`defect_n_w25fe_rev3_peer_two_holds`,
`defect_n_w25fe_rev4_armed_never_cleared`,
`defect_n_w25fe_rev5_gp_recovered_silent`,
`defect_n_w25fe_rev6_pending_fault_coalesces` -- all green at
the lane head.
