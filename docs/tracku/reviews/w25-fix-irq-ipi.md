# rev-w25-fix-irq-ipi -- hostile re-verification of the F-IRQ fix chain

Lane `rev-w25-fix-irq-ipi`, branch `rev/w25-fix-irq-ipi`, cut from
`wave1/integration` at merged tip `587ba8387` (the lane merge plus the
ledger row commit). Review is RECORD-ONLY: findings get defect pins,
never production patches.

## Chain under review

- Audit: `w25-audit-irq-ipi`, pinned base `0b13f4bd9`. Findings
  F-IRQ-1..10, verdict 0c/3M/4m/3n, ledger `docs/tracku/AUDIT_FINDINGS.md`
  rows, pin `r_audit_irq_ipi.rs`.
- Fix: `fix-w25-irq-ipi` (branch `fix/w25-irq-ipi`), merged PR #778 at
  `542ab16e7` -- parents `ecb33d768` (integration side, already
  carrying the fix-w25-sched-smp merge) and lane tip `8aaf5864d`;
  reviewed tip `587ba8387`. Fix doc `docs/tracku/FIX_IRQ_IPI.md`, pin
  `kernel/tests/r01a-host/src/r_fix_w25_irq_ipi.rs` (LANE_HEAD
  `a54312721571f1b41cabfd93324c6d4afca8d442`, LANE_FORK `624d53a4e`).
- Disclosed integrator-side content inside the merge window: the
  fix-w25-sched-smp heals on shared surfaces (smp.rs `icr_wait_idle`
  + `send_icr_atomic -> bool`, idt.rs `yield_now_from_ipi`,
  interrupts.rs #NM try_lock), the abi-freeze amendment row
  (2 body drifts + 1 tail drop), the F-IRQ OPEN->MERGED flips, and
  the one tagged fix-pin re-aim (`yield_now()` ->
  `yield_now_from_ipi()`, `Re-aim integrator post-#778`).

## VERDICT: REVISE -- 0c / 0M / 1m / 2n

Every claimed heal re-derives CORRECT AS DESIGNED from the merged
tree, the merge itself is byte-honest (all four drifted lane surfaces
attribute to disclosed integration-side heals), and no out-of-scope
production bytes exist. Three residuals queued for a corr lane:
F-IIRQ-REV-1 (m) locked `serial_println!` remains on thirteen
non-#GP/#PF exception handlers -- the F-IRQ-7 deadlock mechanism
survives verbatim there and in `park_faulted`/`unhandled_interrupt`
(the fix doc's "no residual serial_println! in exception paths" is
overbroad); F-IIRQ-REV-2 (n) the non-topology TLB sender still spins
unbounded on the ICR delivery bit and now does it at IF=0 inside the
lane's own `without_interrupts` wrap (strictly worse context; the
bounded `icr_wait_idle` precedent landed in the same merge);
F-IIRQ-REV-3 (n) the F-IRQ-6 `IRQ_LINE_LEVEL` record at
ioapic.rs:182 stores the new shape before the masked reprogram the
F-IRQ-10 heal added inside the hold -- a runtime re-shape of a live
unmasked line leaves a delivery window classified under the wrong
trigger shape (bounded, reachable via the bind door).

## Merge identity

Parents verified: `542ab16e7` = (`ecb33d768` integration,
`8aaf5864d` lane tip). Lane-declared surfaces byte-compared
tip-vs-merge: identical except four -- `smp.rs`, `idt.rs`,
`interrupts.rs` (fix-w25-sched-smp heals absorbed integration-side,
each hunk carrying its `F-SCHED-*` comment attribution) and
`r_fix_w25_irq_ipi.rs` (one tagged re-aim literal). Every other
tip->merge delta is confined to `.gitignore` / TRACK-U /
`docs/` / `kernel/logs/` / `kernel/tests/` records unions or files
present in the merge-base..first-parent integration diff. No
undisclosed graft. Evidence: `kernel/logs/rev-w25-fix-irq-ipi/
merge-identity.txt`, `integrator-production-diffs.txt`.

## Per-finding healed-shape verification (at merged tip)

- **F-IRQ-1 (M): VERIFIED.** All fifteen `BOUND_INTERRUPTS.lock()`
  sites in kernel/src enumerated and classified: fourteen thread-side
  holds sit inside `without_interrupts` -- abi.rs :1369 (evict sweep),
  :1445 (unbind sweep), :1517 (snapshot), :1540 (evict; the nested
  `release_msi_route`/`MSI_VECTORS.lock()` inside the hold predates
  the lane and those locks are never ISR-taken), syscall/mod.rs :4789
  (bind-door registry_hold closure returning through
  `without_interrupts` at :4907), :6374/:6435 (both SYS_IRQ_ACK
  consults), cap/space.rs :4849/:4971/:5026/:5281/:5330/:5426/:5479
  (irq_control + MSI holds). The single bare site, mod.rs:9349
  `trigger_hardware_interrupt`, is the ISR-side leaf the audit itself
  scoped as hardirq-legal (it runs at IF=0 inside dispatch).
  Evidence: `f1-bound-sites.txt`.
- **F-IRQ-2 (M): VERIFIED.** `send_icr_atomic` (smp.rs:2517) wraps the
  bounded wait + ICR_HI/ICR_LO pair in `without_interrupts` and
  returns bool: `icr_wait_idle` gates on `ICR_DELIVERY_SPIN_LIMIT`
  (1,000,000) and counts wedges on `ICR_DELIVERY_TIMEOUTS`; the
  `ICR_HI << 24` destination form is preserved (`lapic_write(0x310,
  (apic_id as u32) << 24)`, `lapic_write(0x300, 0x0000_4000 |
  vector as u32)`). All five send sites route through it: the three
  broadcast arms (:2449 vector 250, :2481 VCPU_KICK 254, :2501 vector
  252), `send_ipi_to_logical` (:2555, propagating
  `ModelError::OfflineIcrTarget` on wedge), and
  `X86InterruptController::send_ipi` (mod.rs:190). Remaining bare
  ICR pairs are INIT (:1089-1090, :1593-1594 `0x00004500`) and SIPI
  (:1110-1127, :1600-1611 `0x00004600|0x08`) writes inside
  `boot_aps` only -- pre-IDT AP bring-up where interrupt-atomic
  scoping is vacuous, matching the lane's stated exclusion. Evidence:
  `f2-icr-sites.txt`.
- **F-IRQ-3 (M): VERIFIED (ordering) + residual notes.** Ordering
  inside `unquarantine_tlb_cpu` (tlb.rs:425): ONLINE bit set -> local
  full `mov cr3` flush -> quarantine clear, exactly the claimed
  sequence. The pulse site is correct-side: `maybe_reonboard_tlb_cpu`
  runs from each CPU's own LAPIC timer tick (timer.rs:86) and calls
  `unquarantine_tlb_cpu(current_cpu_index())` (tlb.rs:450-451) -- a
  wedged CPU never ticks, so the pulse always executes on the CPU it
  heals. Two honest negatives folded to Residuals: the non-atomic
  quarantine clear has no harmful interleaving (a re-mark needs the
  CPU online at the initiator's mask snapshot -- only reachable after
  this window closes), and the `pub fn` door carries no self-check
  (no remote caller exists today). Evidence: `f3-unquarantine.txt`.
- **F-IRQ-4 (m): VERIFIED.** The bind door refuses `irq == 0`
  (syscall/mod.rs ~:4703) and the band arithmetic is exact:
  `MAX_IRQ_LINE = (0x100 - IOREDTBL_BASE) / 2 = 120` admits vectors
  33..=151 (line 0 -> vector 32 = the LAPIC timer arm is refused).
  No off-by-one opened. Evidence: `f4-bind-door.txt`.
- **F-IRQ-5 (m): VERIFIED.** Dispatch arms enumerated at
  idt.rs: 32 timer, 33..=151 (level-gated arrival mask :215-217),
  152..=167, 250/251/252/253/254 individually armed (250 broadcast,
  251 TLB `handle_tlb_shootdown_ipi`, 252, 253 parked-IRTE journal,
  254 vCPU kick) -- no legit vector is swallowed by the catch-all.
  The `168..=249 | 255` arm journals once per vector through
  `STRAY_VECTOR_LOGGED` + `emergency_write_str/hex` (lock-free), then
  EOI + return -- no `halt_loop` remains on the stray path; the
  SVR-programmed spurious vector 255 is covered. Evidence:
  `f5-catchall.txt`.
- **F-IRQ-6 (m): VERIFIED + REV-3 residual.** `IRQ_LINE_LEVEL` is
  stored at RTE program time (ioapic.rs:182, Release) and the ISR's
  arrival-mask consult fires only for level lines (:215-217); edge
  lines keep latched edges and the per-line singleton dedupe stays
  the sharer authority. The record placement itself is off -- see
  F-IIRQ-REV-3. Evidence: `f6-line-level.txt`.
- **F-IRQ-7 (m): PARTIAL -> F-IIRQ-REV-1.** #GP/#PF/`bounded_stack_dump`
  are fully converted to `emergency_write_*` (88 in-file uses), and
  the #NM handler's comment explicitly documents why the locked path
  deadlocks mid-NMI. But the conversion stops there: `serial_println!`
  remains in #DE (:104-105), #DB (:120), #BP (:149), #OF (:155), the
  22-print #UD register dump (:178-199), :162/:335, plus
  `park_faulted`, `unhandled_interrupt`, and
  `usercopy_recovery_self_test` -- thirteen exception handlers total.
  A synchronous fault inside a `serial_println!` hold (fmt arg
  evaluation, or a nested fault inside one of these very prints)
  deadlocks while holding SERIAL, freezing the console for every CPU.
  Identical mechanism and consequence class to the parent finding;
  only the per-vector reachability shrank. Evidence:
  `f7-emergency.txt`.
- **F-IRQ-8 (n): VERIFIED + REV-2 residual.** The non-topology TLB
  sender (tlb.rs:507-523) writes `0x0000_4000 | TLB_IPI_VECTOR`
  (Level-Assert) under `without_interrupts`. The surviving unbounded
  delivery spin inside that wrap is F-IIRQ-REV-2. Evidence:
  `f8-level-assert.txt`.
- **F-IRQ-9 (n): VERIFIED.** `X86Timer::set_oneshot` performs the
  count before the LVT unmask and stores `LAST_ONESHOT_US` after the
  arm commits (mod.rs). Evidence: `f9-oneshot.txt`.
- **F-IRQ-10 (n): VERIFIED.** `configure_irq_shaped` pre-masks bit 16
  inside the `IOAPIC_LOCK` + `without_interrupts` hold before the
  hi->lo RTE pair (ioapic.rs:190-195), so the reprogram commits
  atomically from the device's view. `X86InterruptController::send_ipi`
  (mod.rs:174-190) is real -- resolves `LogicalCpuId` and routes
  through `send_icr_atomic`; no residual stub text. Evidence:
  `f10-shaped.txt`.

## Hostile probes

- **Exception-path locked prints (F-IRQ-7 residual):** the fix doc
  claims "no residual serial_println! in exception paths" -- false.
  Forty locked-print sites survive on thirteen handler bodies plus
  `park_faulted`/`unhandled_interrupt`/`usercopy_recovery_self_test`.
  The #UD dump alone issues 22 sequential locked prints. A fault on
  vector #DE/#DB/#BP/#OF/#UD (or a nested fault inside one of these
  prints) while SERIAL is held deadlocks the CPU holding the console
  lock -> every later print on every CPU wedges. -> **F-IIRQ-REV-1 (m)**.
- **Non-topology TLB sender spin:** tlb.rs:515 keeps
  `while lapic.add(0x300/4).read_volatile() & (1 << 12) != 0 {}` --
  unbounded -- and the lane's own `without_interrupts` wrap now runs
  it at IF=0, so a wedged delivery bit spins forever where it could
  previously at least be preempted. The bounded `icr_wait_idle`
  precedent exists in the same merge one module away. -> **F-IIRQ-REV-2 (n)**.
- **IRQ_LINE_LEVEL ordering:** the store at ioapic.rs:182 runs before
  the IOAPIC_LOCK+without_interrupts hold; the in-code justification
  ("a still-masked RTE raises no delivery that could race this store")
  assumes the line is masked at call time -- but callers reprogram
  live lines (mod.rs:290/292 `masked=false`; the bind path at
  syscall/mod.rs:4857 and cap/space.rs:4907/5048). Between the store
  and the in-hold pre-mask, a delivery under the OLD shape is
  classified by the NEW flag: level->edge skips the arrival mask
  (storm until the mask write lands); edge->level masks an edge line
  (deduped delivery absorbed, then unmasked by the caller's mask
  write). Bounded (~hold duration), but the comment's premise is
  wrong on reachable paths. -> **F-IIRQ-REV-3 (n)**.
- **Amendment drift:** `bash tools/check-abi-freeze.sh` PASS at the
  merged tip; the lane's amendment row honestly records the two body
  drifts (SYS_INTERRUPT_BIND registry-hold closure, SYS_IRQ_ACK
  consult closures) and the one tail drop (BIND `u64::MAX` -- the
  extractor cannot see into the moved closure; the refusal word is
  unchanged). Wire shapes unchanged: same args, same result values.
- **Integrator heal honesty:** all four drifted lane surfaces
  attribute cleanly (fix-w25-sched-smp comment tags + one tagged
  re-aim literal); `r_fix_w25_sched_smp`'s own re-aim carries
  `send_icr_atomic(` = 5 and the icr gate count 4->1 at the helper.
  Honest.
- **Scope/bytes audit:** lane-declared grant scope
  (kernel/src/{syscall/{abi,mod},cap/space,
  arch/x86_64/{smp,idt,interrupts,ioapic,timer,mod},mm/tlb}.rs +
  pins/docs/logs) vs the actual lane diff -- confined; zero
  out-of-scope production edits.
- **New panics:** zero new user-triggerable panic/`.expect`
  introduced; the three `.expect`s inside the unreachable trait
  `send_ipi` (zero callers tree-wide) are not triggerable.

## Census recounts (live at this tip, recomputed under this pin's own
conventions)

- TRACK-U rows: **1,194** (with this review's row).
- `pub mod ` decls in lib.rs: **1,407** (with this lane's END decl).
- `fn defect_` text sites under kernel/tests/r01a-host/src:
  **1,301** (1,296 + this pin's five literal sites: three defect defs
  plus two `fn defect_` mentions inside its own census pin).
- kernel/src loc under the wc metric (unterminated last line counted):
  **170,131** (`kernel/src/test.rs` has no trailing newline).
- Audit SCOPE deep-walk, 15-file sum: **25,770** (matches the
  integrator re-aim).

## Findings

- **F-IIRQ-REV-1 (m)** -- locked `serial_println!` survives on every
  exception vector except #GP/#PF/#NM: #DE (:104-105), #DB (:120),
  #BP (:149), #OF (:155), :162, the 22-print #UD register dump
  (:178-199), :335, plus `park_faulted`, `unhandled_interrupt`, and
  `usercopy_recovery_self_test` -- thirteen handlers, ~40 sites in
  interrupts.rs. The F-IRQ-7 deadlock is intact: a synchronous fault
  inside a SERIAL hold (fmt arg evaluation) or a nested fault inside
  one of these prints deadlocks while holding the console lock,
  wedging serial output for all CPUs. `park_faulted` adds the
  ring-3 recovery leg via `handle_user_fault`. The fix doc's "no
  residual serial_println! in exception paths" is overbroad. FIXED
  shape asserted by `defect_m_iirq_rev1_locked_exception_prints`:
  zero `serial_println!` inside `*_handler` bodies in interrupts.rs.
- **F-IIRQ-REV-2 (n)** -- `send_tlb_shootdown_ipi_apic` keeps an
  unbounded `while lapic.add(0x300 / 4).read_volatile() & (1 << 12)
  != 0 {}` delivery spin (tlb.rs:515), now inside the lane's
  `without_interrupts` wrap -- a wedged delivery bit parks the CPU at
  IF=0 forever, a strictly worse context than the pre-lane shape and
  inconsistent with the bounded `icr_wait_idle` precedent landed in
  the same merge (smp.rs:2394-2414). FIXED shape asserted by
  `defect_n_iirq_rev2_tlb_sender_unbounded_spin`: the spin is
  bounded/counted (icr_wait_idle-shaped).
- **F-IIRQ-REV-3 (n)** -- `IRQ_LINE_LEVEL[irq].store` at ioapic.rs:182
  precedes the IOAPIC_LOCK + `without_interrupts` hold that pre-masks
  and rewrites the RTE; the store's justification assumes a masked
  line, but runtime callers (bind door syscall/mod.rs:4857, cap/space
  irq arms :4907/:5048, boot arms mod.rs:290/292) can re-shape a live
  unmasked line -- a delivery in the store..mask window is classified
  under the new shape while riding the old RTE (bounded storm or
  absorbed edge). FIXED shape asserted by
  `defect_n_iirq_rev3_line_level_before_mask`: the record lands inside
  the hold after the pre-mask write.

## Residuals (checked-and-waived)

- `unquarantine_tlb_cpu` clears QUARANTINED non-atomically after the
  ONLINE set + flush; the harmful interleaving is unreachable -- a
  re-mark requires the CPU online in the initiator's mask snapshot,
  which only this window's own `fetch_or` opens, and any such
  shootdown's deadline lands ~ms after the ~ns window closes (the
  victim also acks on ISR exit). Honest negative.
- `unquarantine_tlb_cpu` is `pub` with no self-CPU check; the only
  caller is `maybe_reonboard_tlb_cpu` (`current_cpu_index()`). Latent
  hardening gap only -- no remote caller exists.
- `X86InterruptController::send_ipi` discards `send_icr_atomic`'s
  bool (trait signature is `()`); the trait has zero callers. Honest
  negative.
- The ambient `| OPEN |`-tripwire class red in the audit module is
  program convention; the integrator flips ledger rows at merge.
- No runtime repro for REV-1..3: reachability-by-construction
  (nested/hold-spanning fault; hardware delivery wedge; live-line
  re-shape window), consistent with record-only grading.

## Pins

`kernel/tests/r01a-host/src/r_rev_w25_fix_irq_ipi.rs` -- green
re-derivation pins (merge identity + window, all ten healed-shape
re-derivations, integrator-heal attribution, abi-freeze PASS shape,
live census cells, own bookkeeping, US-ASCII) + three expected-red
`defect_*` pins asserting the FIXED states (red until a
`corr-w25-fix-irq-ipi-rev` leg heals them). Gates and verbatim tails
live in `kernel/logs/solo-integration/rev-w25-fix-irq-ipi.cmd.txt`;
evidence under `kernel/logs/rev-w25-fix-irq-ipi/`.

## Own-lane record

TRACK-U +1 END row `| rev-w25-fix-irq-ipi |`; lib.rs sorted MODS seat
`r_rev_w25_fix_ipc_signal_wake` < `r_rev_w25_fix_irq_ipi` <
`r_rev_w25_fix_loader`, ROWS pair-adjacent after `| fix-irq-ipi |`,
END decl appended with the successor-admit hatch; `.gitignore`
negations for `kernel/logs/rev-w25-fix-irq-ipi/` (brace + unbraced
twins) plus the sidecar path. Zero kernel/src production bytes --
review, not patch.

## Corrective addendum (corr-w25-fix-irq-ipi-rev)

Corrective leg closing the three OPEN findings. Heals verified by
the lane's own pin module `r_corr_w25_fix_irq_ipi_rev` and the rev
module's `defect_*` pins flipping green; zero edits to this file's
findings, to the rev pin, and to the audit/fix pins.

| id | status | closure |
| --- | --- | --- |
| F-IIRQ-REV-1 | CLOSED | All 40 locked `serial_println!` sites converted to the lock-free `emergency_write_str`/`emergency_write_hex`/`emergency_write_dec` path -- thirteen exception handlers (#DE/#DB/#BP/#OF/#BR/#UD register dump/#TS/#NP/#SS/#MF/#AC/#XM/#VE) plus `park_faulted`, `unhandled_interrupt`, and `usercopy_recovery_self_test`; zero `serial_println` text survives in interrupts.rs. Marker shapes kept verbatim (`[EXCEPTION] #XX`, `[USERFAULT]`, `[INT]`, `[B011]`). |
| F-IIRQ-REV-2 | CLOSED | `send_tlb_shootdown_ipi_apic` gates the delivery-pending wait on the shared bounded `icr_wait_idle` (widened to pub(crate) in smp.rs); a wedge drops the send counted on `ICR_DELIVERY_TIMEOUTS` instead of parking the CPU at IF=0 -- the shootdown's own ack wait then fails honestly as TimedOut. The `0x0000_4000 | TLB_IPI_VECTOR` Level-Assert pair inside `without_interrupts` is unchanged. |
| F-IIRQ-REV-3 | CLOSED | `IRQ_LINE_LEVEL[irq].store` moved inside the `IOAPIC_LOCK` + `without_interrupts` hold, after the pre-mask write and before the RTE hi->lo pair: the record now flips only while the line is provably masked, so no delivery can consult the new shape under the old RTE (or the old shape under the new). |

Defect pins: `defect_m_iirq_rev1_locked_exception_prints`,
`defect_n_iirq_rev2_tlb_sender_unbounded_spin`,
`defect_n_iirq_rev3_line_level_before_mask` -- all green at the
lane head.
