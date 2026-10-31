# CORR lane: exp-irq-notification corrective (rev-exp-irq-notification)

Lane `corr/exp-irq-notification`, base `rev/exp-irq-notification`
merged on top of `wave1/integration` (the IPC-FASE1 union carried
`SYS_TCB_SET_IPC_BUFFER` onto row 87 — the row the impl leg had
armed — plus its `MAX-19`/`MAX-20` error codes), PR into
`wave1/integration`. Closes all five findings of
`docs/reviews/REVIEW_EXP_IRQ.md` (**REVISE — 0c/1M/3m/1n**).

## What landed

- **F-EXPIRQ-REV-1 (M)** — the row-87 + `u64::MAX-20` collision with
  the IPC-FASE1 union. `SYS_IRQ_CONTROL` renumbered `87` → `88` in
  both const twins, the dispatch arm, the register-map doc, the
  contract, the freeze record, the amendment doc and the ADR; the
  `SYS_ERR_IRQ_*` band renumbered `MAX-20..23` → `MAX-21..24` and
  re-declared in the door's gate order (`VECTOR` 21, `BADGE` 22,
  `DENIED` 23, `BOUND` 24) so `LAPSE_BAND_FLOOR` re-points
  `SYS_ERR_IRQ_BADGE` → `SYS_ERR_IRQ_BOUND` — the lowest armed
  refusal. `SYS_ERR_IPC_CANCELLED`/`SYS_ERR_IPC_NO_RECV_SLOTS`
  (`MAX-19`/`MAX-20`) byte-identical.

- **F-EXPIRQ-REV-2 (m)** — the armed zombie binding: a bound IRQ
  line outlived its `IrqHandler` cap. `BoundInterrupt` gains
  `pub handler: Option<Capability>` — `Some` after the mint door
  patches it in under a second short `BOUND_INTERRUPTS` hold
  (`irq_control`, `interrupt_msi_bind`), `Some(interrupt_cap)`
  directly on the `SYS_INTERRUPT_BIND` legacy arm, `None` only
  inside the mint window. `reap_dead_bound_interrupts` drains the
  pending-delivery queue first, then consults the recorded handler
  edge like the notification's — a dead handler evicts the binding,
  frees the line/vector, and returns the band slot to circulation.

- **F-EXPIRQ-REV-3 (m)** — the hardirq dispatch lock exposure:
  `trigger_hardware_interrupt` took `CAP_SPACE`
  (`with_notification_mut` → `pop_wait`) and `THREADS`
  (`with_tcb_mut`, `unblock_thread`) in IRQ context — a contended
  acquisition deadlocks (the preempted holder can't run while IF=0).
  The ISR now only snapshots the binding under `BOUND_INTERRUPTS`
  and queues a `PendingIrqDelivery` onto a leaf
  `Mutex<heapless::Vec>` (`PENDING_IRQ_DELIVERIES`, coalesce-on-irq,
  drop counter + `PENDING_IRQ_DELIVERY_FLAG` fast-path). The real
  delivery leg — `signal_and_consume`, `with_notification_mut`,
  `pop_wait` → `with_tcb_mut` + `unblock_thread`, the
  dead-notification evict with orphan-MSI park + IOAPIC mask — runs
  verbatim off-ISR in `drain_pending_irq_deliveries()`, called at
  `dispatch()` head, `reclaim_thread_round()`, and both idle loops
  (BSP `main.rs`, AP `scheduler.rs`) so the all-blocked case still
  drains.

- **F-EXPIRQ-REV-4 (m)** — the impl sidecar mislabeled
  `SYS_IRQ_ACK` as "row 38" twice; corrected to row 36 (the row the
  ABI table has always served).

- **F-EXPIRQ-REV-5 (n)** — `unwind_irq_control_binding` now reverts
  the `configure_irq_shaped` RTE program the failed door applied
  (masked + fixed shape, canonical unarmed state) on `none` targets,
  and the orphan-CDT invariant is documented on the helper: every
  `insert_cap_slot` failure mode is pre-gated under the same
  `CAP_SPACE` hold that runs the mint, `derive_cdt_node` is atomic,
  and the claim-linkage leg `cnode.remove`s + `CDT.revoke`s before
  the unwind runs — no live-but-unnamed edge survives.

## Verdict

CLOSED — all six `defect_*` pins in `r_rev_exp_irq.rs` flip green
with zero edits to the review file. The rev file's `rows == 529`
census literal drifts to 532 — integrator-owned expected-red under
the lane's zero-edit constraint (sibling convention re-aims it; this
lane's instruction bars any edit), classified in the sidecar.
