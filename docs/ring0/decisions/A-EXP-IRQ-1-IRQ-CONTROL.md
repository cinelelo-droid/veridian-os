# A-EXP-IRQ-1: `SYS_IRQ_CONTROL` (row 88) — IRQ-control mint+bind door + the `SYS_ERR_IRQ_*` band (exp-irq)

- **Date:** 2026-09-30
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. One
  *additive* served row at **88**, out of the `_` arm's previously
  undeclared space (no reserved row consumed; 67–69 unchanged), plus
  four *additive* typed errors `u64::MAX-21 ..= u64::MAX-24`, contiguous
  under the error-band convention. Rows 32 (`SYS_INTERRUPT_BIND`) and
  36 (`SYS_IRQ_ACK`) keep their register maps, return contracts and
  refusal alphabets verbatim.
- **ADR:** `docs/adr/EXP-IRQ-NOTIFICATION.md` (design, invariants,
  rejected alternatives).
- **Base:** `corr/ipc-fase1` @ `ce79d3689` — row 87
  (`SYS_TCB_SET_IPC_BUFFER`) and `MAX-20` (`SYS_ERR_IPC_NO_RECV_SLOTS`)
  are ipc-fase1's allocations; this amendment must land after them.

## Semantics

- **Row 88 `SYS_IRQ_CONTROL`.** RDI = control CPtr (`Interrupt` +
  GRANT, encoded range covering `line = vector - 32`), RSI = IDT vector
  (`IRQ_CONTROL_VECTOR_FIRST..=IRQ_CONTROL_VECTOR_LAST` = 33..=55 —
  IOAPIC lines 1..=23), RDX = Notification CPtr (Notification + WRITE),
  R10 = non-zero badge, R9 = empty root-CNode slot for the minted
  IrqHandler, R8 reserved. RAX = `0` / `SYS_ERR_IRQ_*` / `u64::MAX`.
- **Refusal order:** vector → badge → control authority (`u64::MAX`)
  → notification → destination slot (`u64::MAX`) → registry
  (Bound / full → `u64::MAX`).
- **IrqHandler:** `CapType::Interrupt` (9, no new cap type), `READ |
  GRANT`, `object_ref = (line << 16) | line`, CDT child of the control
  edge; inherits the control's authored RTE record when the control is
  that same singleton; linked to the control's claim when claim-bound.
- **Binding:** `BoundInterrupt::handler = Some((cdt_node, cdt_gen))`
  (rows 32/77 carry `None`). A dead handler edge retires the binding
  (reap evicts + masks; the top-half refuses delivery).
- **Delivery (all binding rows):** `abi::irq_deliver` ORs only the
  bind-time badge, pops + takes under one `CAP_SPACE` hold, commits the
  wake only under the popped `(generation, ipc_block_seq)`
  (`scheduler::commit_notification_wake`), re-posts a refused commit's
  word (bounded by `MAX_THREADS`), else latches. Coalescing is
  idempotent.
- **IDT:** stubs `isr_48..=isr_55` adjoined; the IOAPIC dispatch arm
  widens `33..=47` → `33..=55` (mask-on-arrival → deliver → EOI,
  unchanged).

## New typed errors

| Value | Name | Meaning |
|---|---|---|
| `MAX-21` | `SYS_ERR_IRQ_VECTOR` | vector outside 33..=55 (exceptions, timer, MSI band, IPIs 250..=254, spurious) |
| `MAX-22` | `SYS_ERR_IRQ_NOTIFICATION` | not a live Notification cap with WRITE |
| `MAX-23` | `SYS_ERR_IRQ_BOUND` | the line already carries a live binding |
| `MAX-24` | `SYS_ERR_IRQ_BADGE` | badge `0` |

`LAPSE_BAND_FLOOR` (shared twin) re-points to `SYS_ERR_IRQ_BADGE` — the
band's new lowest member (literal-equal semantics).

## Surface touched

`shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — the
`SYS_IRQ_CONTROL` `88`, `IRQ_CONTROL_VECTOR_FIRST` `33`,
`IRQ_CONTROL_VECTOR_LAST` `55` const rows and the four `SYS_ERR_IRQ_*`
rows adjoined; `LAPSE_BAND_FLOOR` RHS re-pointed; `BoundInterrupt`
gains `handler`; `irq_handler_edge_live`, `IrqDelivery`, `irq_deliver`
adjoined. `kernel/src/syscall/mod.rs` — one new dispatch arm
(`SYS_IRQ_CONTROL` → `space.irq_control`) — census `arms/members`
+1; `trigger_hardware_interrupt` re-aimed onto `irq_deliver`; the
row-32 `SYS_INTERRUPT_BIND` body gains `handler: None` (body sha256
drift, zero wire drift). `kernel/src/cap/space.rs`,
`kernel/src/ipc/notification.rs`, `kernel/src/sched/scheduler.rs`,
`kernel/src/arch/x86_64/idt.rs` (kernel-internal, unwatched).
`libveridian/src/syscalls.rs` — `irq_control` wrapper (non-watched).

## Out of scope / parked

- A live hardware-IRQ leg under QEMU (a device raising a line in
  33..=55 with a ring-3 driver waiting) — parked; host pins only.
- Multi-IOAPIC GSIs above 23 and MSI through row 88 — MSI stays on row
  77.
- An explicit unbind door — revoking the handler is the unbind.
