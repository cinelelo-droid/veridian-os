# REVIEW-EXP-IRQ — hostile independent review of lane `exp-irq-notification`

Date: 2026-09-30. Branch `rev/exp-irq-notification` off `origin/wave1/integration`
with `exp/irq-notification` merged in for review (impl tip `710c12fa1`,
merge-base with `wave1/integration` = `7243c6fd6`; merged tree carries
`exp/cdt-revoke-cascade` too — the union is the reviewed object).
Review lane — findings filed, no code fixed (pin file + this report +
ledger row + sidecar only). Read-only on production files and on the
lane's own files.

Lane under review: `exp/irq-notification` (PR #114) — amendment
A-EXP-IRQ-1: `SYS_IRQ_CONTROL` (claimed row 87,
`(control_cptr, vector, notification_cptr, badge, out_slot)` in
RDI/RSI/RDX/R10/R9) mints the per-line IrqHandler object — a singleton
`Interrupt` cap (type 9 reused), READ|GRANT, CDT child of the control
edge — and binds its IOAPIC line to a Notification+WRITE cap with the
badge stamped at bind, in one `CAP_SPACE` hold. Vectors 33..=151 only
(IOAPIC; exceptions <32, timer 32, MSI 152..=167, unrouted 168..=249,
IPI 250..=254, spurious 255 refused typed). New error band
`SYS_ERR_IRQ_{VECTOR,DENIED,BOUND,BADGE}` = `MAX-20..23`; lapse floor
re-pointed. IDT widened to stubs 48..=151 (`irq_stubs[120]` covering
32..=151) + dispatch arm 33..=151 reaping BEFORE `CAP_SPACE.lock()`.
ADR `docs/adr/EXP-IRQ-NOTIFICATION.md`; sidecar
`kernel/logs/solo-integration/exp-irq.cmd.txt`; pins
`kernel/tests/r01a-host/src/r_exp_irq.rs`.

Verdict: **REVISE** — `0c/1M/3m/1n` (0 critical / 1 major / 3 minor /
1 note). The mechanism is sound — the delivery path is real, every
dereferenced handle is generation-checked, the reap-before-hold order
is both mandatory and correct, coalescing is genuinely idempotent, and
evidence is honestly labelled. The findings are a wire-surface
collision the corrective leg already owns, a lifecycle wedge on
handler death, an inherited-but-widened ISR lock hazard, and two
bookkeeping defects.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-EXPIRQ-REV-1 | major | `shared/src/syscall_abi.rs` (impl: `SYS_IRQ_CONTROL = 87`, `SYS_ERR_IRQ_VECTOR = u64::MAX - 20`, `LAPSE_BAND_FLOOR` re-pointed to `SYS_ERR_IRQ_BADGE`) | Row-87 and error-band collision with the queued `corr/ipc-fase1` lane, which already claims `SYS_TCB_SET_IPC_BUFFER = 87` and `SYS_ERR_IPC_NO_RECV_SLOTS = u64::MAX - 20` (re-pointing `LAPSE_BAND_FLOOR` to that code). Verified first-hand on `origin/corr/ipc-fase1`. If corr lands first and this merges as-is, row 87 carries two doors (the second match arm is dead code — one of the two syscalls unreachable on the wire), `MAX-20` names two different refusals, and `LAPSE_BAND_FLOOR` is contested. Not a defect of the impl's logic — a merge-order ABI collision. Per the orchestrator brief, flagged only; the corrective leg owns the renumber. | Renumber `SYS_IRQ_CONTROL` off 87 and `SYS_ERR_IRQ_*` off the `MAX-20..` band (or drop whichever row corr owns); re-bake manifest + twins. Expected-red pins `defect_M_expirq_rev1_row_87_collision`, `defect_M_expirq_rev1_error_band_collision`. |
| F-EXPIRQ-REV-2 | minor | `kernel/src/syscall/abi.rs` (`BoundInterrupt` `{irq, notification, badge, claim, msi}` — no handler edge; `reap_dead_bound_interrupts` ~1139; `irq_ack_allowed` ~1211), `kernel/src/cap/space.rs` `irq_control` mint ~4520 | Minted-handler death leaves an armed zombie binding. The IrqHandler is a CDT child of the control edge, so `SYS_CNODE_DELETE` on `out_slot` — or a control-edge revoke cascading into the child — kills the handler while the `BoundInterrupt` persists: reap consults only `bound.notification` liveness, `unbind_irq_lines_for_claim` sweeps only by claim. The line stays bound; the next arrival masks it (mask-on-arrival) and signals a notification that still lives, with possibly zero live ack authority — `SYS_IRQ_ACK` needs a singleton `Interrupt` edge for the line that also passes `irq_ack_allowed` (claim-bound bindings additionally require claim membership). Recovery exists (unclaimed: any freshly minted singleton for the line acks; claimed: a claim member's singleton; always: notification death or claim sweep) but is undocumented, and while zombied the slot blocks rebind with `Bound`. New to this door: row-32's ack authority is the caller-retained cap whose lifetime the caller controls — here it is a door-minted CDT child an external revoke can kill. | Record the handler edge in `BoundInterrupt` and consult it in the reap path (or document the zombie lifecycle + surface an unbind door). Expected-red pin `defect_m_expirq_rev2_handler_edge_reaped`. |
| F-EXPIRQ-REV-3 | minor | `kernel/src/syscall/mod.rs` `trigger_hardware_interrupt` ~8046; `kernel/src/cap/space.rs:1679` (reclaim `sti`) | The IRQ-dispatch path takes `CAP_SPACE` and `THREADS` in hardirq context: `BOUND_INTERRUPTS` snapshot → `with_notification_mut` (`CAP_SPACE.lock()`) → `signal_and_consume` → `pop_wait` (`THREADS[i].lock()`) → `with_tcb_mut` + `unblock_thread`. The lock *graph* is consistent (BOUND_INTERRUPTS is dropped before CAP_SPACE is taken; CAP_SPACE→THREADS is the notification order), but any IF=1 kernel context holding CAP_SPACE/THREADS — the reclaim thread runs `sti` at space.rs:1679 while holding CAP_SPACE for sweep rounds — preempted by a bound IRQ on the same CPU hard-deadlocks: the ISR spins on the held lock forever. Syscall contexts are safe (IF=0 under IA32_FMASK). Pre-existing for bound lines 0..15 (row 32); this lane widens the armed set by 104 vectors and PCI INTx lines live exactly in 16..119, so the exposure is now real on QEMU-class hardware, not theoretical. | Deferred delivery (bottom-half) or IRQ-save lock discipline; at minimum document the constraint in the ADR. Expected-red pin `defect_m_expirq_rev3_isr_takes_cap_space`. |
| F-EXPIRQ-REV-4 | minor | `kernel/logs/solo-integration/exp-irq.cmd.txt:11,71` | The sidecar mislabels `SYS_IRQ_ACK` as "row 38" twice; the frozen row is **36** (`shared/src/syscall_abi.rs:319`), and the lane's own ADR, amendment, and TRACK-U row all say 36 — the evidence doc contradicts the lane's own contract claims. | Correct the sidecar to row 36. Expected-red pin `defect_m_expirq_rev4_sidecar_row_label`. |
| F-EXPIRQ-REV-5 | note | `kernel/src/cap/space.rs` `unwind_irq_control_binding` (~4540s), `insert_derived_cap` ~3671 | Unwind legs leave residue: the binding is evicted but the `cfg(target_os="none")` RTE program leg (`configure_irq_shaped(line, vector, true, shape)`) is not reverted — the line stays programmed-masked (inert: masked = no delivery, and a later bind reprograms it — but stale). Also, a post-derive `insert_cap_slot` failure would orphan the derived CDT node — unreachable today because every insert failure mode is pre-gated under the same `CAP_SPACE` hold, making the unwind legs effectively dead code. | Either revert the RTE program in unwind + mark the unreachable legs explicitly unreachable, or document the invariant. Expected-red pin `defect_n_expirq_rev5_unwind_leaves_rte`. |

## Axis dispositions (verified, not findings)

1. **Delivery path is real end-to-end.** `idt.rs` installs
   `irq_stubs[i]` at vector `32 + i` for `i in 0..120` → coverage
   32..=151, with 104 `isr_no_error!` stubs spanning 48..=151; the
   dispatch arm `33..=151 → irq = (vector - 32) as u8` masks the
   IOAPIC line, calls `trigger_hardware_interrupt`, EOI. The handler
   snapshots `BOUND_INTERRUPTS`, calls
   `with_notification_mut(&bound.notification, |n| n.signal_and_consume(bound.badge))`
   — ORing ONLY the badge recorded at bind (kernel-stamped; caller bits
   never ride the IRQ path) — then `pop_wait` →
   `tcb.notification_bits = val` + `unblock_thread`; a dead
   notification (`None`) evicts the binding and leaves the line masked.
2. **Generation checks on every dereferenced handle.** Control cap:
   `slot_matches_handle(CNode, root)` → `lookup_slot_cap` →
   `cap_type == Interrupt` + GRANT + `CDT.is_valid_at(edge)` →
   coverage `object_ref & 0xFFFF_FFFF`. Notification: `lookup_slot_cap`
   → `Notification` + WRITE + `cap_usable` (edge validity +
   object-generation match). `cap_still_live` is generation-exact edge
   liveness; `insert_derived_cap` re-validates the parent edge under
   the same hold; the minted handler is parented on the control edge
   with the `cdt_gen` snapshot.
3. **Reap-before-lock is mandatory AND correct.**
   `reap_dead_bound_interrupts` internally takes `CAP_SPACE` via
   `cap_still_live`; the row-87 arm runs it BEFORE `CAP_SPACE.lock()`
   — a post-hold reap would self-deadlock. The exp-revoke row-23 arm's
   post-revoke reap is live at merged tip (`bound_irq_reap_at_revoke_arm_source`
   pin green) — a revoked notification does not leave a bound IRQ armed.
4. **Coalescing is genuinely idempotent.** `signal_and_consume` ORs the
   badge into the notification word; `word == 0 → None`; a repeated IRQ
   while bits are pending re-ORs the same badge — one wake, no lost
   edge (bits accumulate until consumed). Verified behaviorally.
5. **Refusal order + vector bounds match IOAPIC reality** — vector
   window (33..=151 → lines 1..=119) → badge ≠ 0 → root → control
   type/GRANT/edge → coverage → notification type/WRITE/live →
   out_slot empty → dedupe + registry space under `BOUND_INTERRUPTS`.
   The `msi.is_none()` dedupe filter keeps reserved-band MSI rows
   (irq = vector 152..=167) from colliding with same-index legacy
   lines; MSI entries are structurally excluded from line binds.
6. **Minted cap shape is safe.** Singleton `(line << 16) | line`,
   READ|GRANT, `with_interrupt_authored(control.interrupt_authored())`
   — `interrupt_authored` only ever rides singletons in production
   (`ClaimSlot::Interrupt` mints singleton-only authored caps and
   `mint()` cannot widen a sub-range past the authored dword), so a
   range control yields `RteShape::fixed(0)` — consistent with row-32's
   `None → fixed` RTE semantics.
7. **Contract text verbatim.** ABI-FREEZE row 87 register map
   `| SYS_IRQ_CONTROL | intr_ctl_cptr | vector | notif_cptr | badge | — | out_slot | — | 0 / SYS_ERR_IRQ_* |`
   matches the arm's arg order (rdi/rsi/rdx/r10/r9; r8/r12 reserved)
   and `RAX = 0` on success; all four `SYS_ERR_IRQ_*` refusals are
   typed and in the error table; badge=0 refusal is consistent with
   decision-A badge semantics (a zero badge ORs nothing — refusing it
   is correct). §8 amendment A-EXP-IRQ-1 + manifest rebake present;
   `bash tools/check-abi-freeze.sh` PASS at merged tip (3 drifted rows
   covered by 2 markers). The row-87 VALUE collides with corr-ipc-fase1
   — see F-EXPIRQ-REV-1.
8. **libveridian wrapper is correct.** `syscall7` maps arg4→r10,
   arg5→r8, arg6→r9, arg7→r12; `irq_control` passes
   `(control, vector, notif, badge, 0, out_slot, 0)` → R10=badge,
   R9=out_slot, reserved regs zeroed.
9. **Evidence honesty is good.** The sidecar parks the
   `cfg(target_os = "none")` RTE-program leg and every hardware-IRQ leg
   verbatim (no IOAPIC mount on host); host pins exercise the real
   mechanism — `irq_control` battery on the real `CapabilitySpace`,
   `signal_and_consume` on a real notification object, reap ordering
   via real registry — not just census. One labelling defect:
   F-EXPIRQ-REV-4.

## Expected-red classification at merged tip (not findings)

- `r_exp_irq::tests::census_cells_and_bookkeeping` is expected-red at
  this merged head: it asserts the lane-tip literals
  (`kernel/src` 156_953, `cap/` 17_199, `syscall/` 10_109, TRACK-U
  526) while the merged tip measures 157_228 / 17_440 / 10_125 / 528
  (+ exp-revoke chain). Per convention the lane's pin literals record
  its own tip; the merge re-derives the contested cells (R0_14 cells +
  the lib.rs `recount:kernel_loc` union row `157_228` carry the merged
  truth, marked `Re-aim (merge-exp-irq)`).
- Seven other `r_exp_irq` pins fail in the full-suite run only as
  `PoisonError` mutex-poison cascades (an unrelated test panics while
  holding a shared `Mutex`, poisoning it for every later taker) — all
  10 non-census `r_exp_irq` tests pass in isolation
  (`cargo test --lib r_exp_irq::`: 10 passed, 1 failed — the census
  literal above).
