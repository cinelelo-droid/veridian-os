# EXP-IRQ-NOTIFICATION: IRQ delivery via notifications — `SYS_IRQ_CONTROL` mint+bind, kernel-stamped badge, instance-exact wake

- **Date:** 2026-09-30
- **Status:** RATIFIED — experimental autonomous lane
  `vorflux/exp-irq-notification` off `corr/ipc-fase1` @ `ce79d3689`
  (which contains `wave1/integration` @ `9d0931f7f`). Stacked on
  ipc-fase1: it must land after ipc-fase1 (row 87 and `MAX-20` are
  ipc-fase1's allocations; this lane takes row **88** and
  `MAX-21..=MAX-24`).
- **Scope:** `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs`
  (row 88, vector window, error band, delivery core),
  `kernel/src/cap/space.rs` (the `irq_control` door),
  `kernel/src/ipc/notification.rs` (`signal_and_take`, `latch`),
  `kernel/src/sched/scheduler.rs` (`commit_notification_wake`),
  `kernel/src/syscall/mod.rs` (dispatch arm + top-half),
  `kernel/src/arch/x86_64/idt.rs` (stubs 48..=55, dispatch window
  33..=55), `libveridian/src/syscalls.rs` (`irq_control` wrapper),
  pins `kernel/tests/r01a-host/src/r_exp_irq.rs`, sidecar
  `kernel/logs/solo-integration/exp-irq.cmd.txt`.
- **Wire surface:** one additive row (88) and four additive typed
  errors (`MAX-21..=MAX-24`). §8 amendment
  `docs/ring0/decisions/A-EXP-IRQ-1-IRQ-CONTROL.md`. Rows 32 and 36
  are unchanged.

## Problem (recon of the current state)

The kernel already delivers IOAPIC interrupts to notifications:

- Row 32 `SYS_INTERRUPT_BIND(irq_cap, notif_cap, badge)` binds a
  singleton `Interrupt` cap's line to a notification with a badge.
- Row 36 `SYS_IRQ_ACK(irq_cap)` unmasks (re-arms) the line.
- The ISR (`idt.rs` `interrupt_dispatch`, vectors 33..=47) masks the
  line, calls `trigger_hardware_interrupt`, and sends EOI.

Three gaps remain:

1. **No control/handler split.** Only a holder of a *singleton*
   Interrupt cap can bind. A driver manager that holds a multi-line
   range must first `SYS_CNODE_MINT` a singleton and then bind it in a
   second call. The binding is not tied to a handler object that can be
   revoked on its own, so there is no clean "take this line away from
   that driver" path short of revoking the notification.
2. **The top-half wake is not instance-exact.** The old path popped a
   waiter under `CAP_SPACE`, then wrote `notification_bits` and called
   `unblock_thread` with no revalidation. If the waiter lapsed between
   the pop and the write (suspend, TCB-slot recycle), the word went to
   the wrong wait instance or was lost.
3. **Only lines 1..=15 are served.** The IDT has stubs only for
   vectors 32..=47; the IOAPIC has 24 RTEs, and lines 16..=23 carry the
   PCI INTx GSIs on q35/i440fx.

## Decision

### 1. Row 88 `SYS_IRQ_CONTROL` — mint + bind in one door

| Reg | Meaning |
|---|---|
| RAX | `88` in; `0` / `SYS_ERR_IRQ_*` / `u64::MAX` out |
| RDI | control CPtr — `Interrupt` cap with **GRANT** whose range `(end<<16)\|start` covers `line = vector - 32` |
| RSI | IDT vector, `IRQ_CONTROL_VECTOR_FIRST..=IRQ_CONTROL_VECTOR_LAST` = **33..=55** |
| RDX | Notification CPtr — `Notification` + **WRITE** |
| R10 | badge — **non-zero**, stamped into the binding |
| R9  | empty slot in the caller's root CNode for the minted IrqHandler |
| R8  | reserved (pass 0) |

The door checks, in this order (the order is contract and is pinned):

1. vector outside 33..=55 → `SYS_ERR_IRQ_VECTOR` (`MAX-21`);
2. badge `0` → `SYS_ERR_IRQ_BADGE` (`MAX-24`);
3. control authority (dead root, missing cap, not `Interrupt`, no
   GRANT, dead edge, range does not cover the line) → `u64::MAX`;
4. notification (missing, wrong type, no WRITE, dead) →
   `SYS_ERR_IRQ_NOTIFICATION` (`MAX-22`);
5. destination slot not empty / out of range → `u64::MAX`;
6. line already bound (any row) → `SYS_ERR_IRQ_BOUND` (`MAX-23`);
   registry full → `u64::MAX`.

Then it mints, links the claim, binds (re-checking under the one
registry hold), and programs the RTE **masked**. A programming refusal
unwinds the registry entry and the handler. The first `SYS_IRQ_ACK`
arms the line.

The two pure-argument checks run first, so a caller that probes a bad
vector or a zero badge learns nothing about the caps it named.

### 2. IrqHandler — no new object type

The handler is a `CapType::Interrupt` (9) cap with `READ | GRANT` and
`object_ref = (line << 16) | line`:

- It is a **singleton**, so `SYS_IRQ_ACK` (row 36) and
  `irq_ack_allowed` accept it with no change.
- It is a **CDT child of the control edge** (`insert_derived_cap`), so
  revoking the control revokes the handler.
- When the control is the same singleton and carries an authored RTE
  record (a claim-minted cap), the handler inherits that record, and
  the RTE is programmed with its trigger/polarity/destination.
- When the control is claim-bound, the handler is linked to the same
  claim (`ownership::bind_cap`), so the claim-death sweep and the ack
  gate reach it.

A new object type was considered and rejected: it would add a
`CapType` discriminant (a frozen enum), a new retype arm, and a second
ack path, with no authority the singleton `Interrupt` cap does not
already express.

### 3. The binding records the handler edge

`BoundInterrupt` gains `handler: Option<(u32, u32)>` — the handler's
`(cdt_node, cdt_gen)`. Rows 32/77 set `None`. A binding dies when:

- its notification cap is dead (unchanged), or
- its claim died (unchanged), or
- **its handler edge is dead** (new — the handler was deleted or
  revoked, or a control ancestor was revoked).

`reap_dead_bound_interrupts` evicts such an entry; the top-half refuses
to deliver through it and masks the line.

### 4. Delivery core `abi::irq_deliver(irq)`

One delivery path serves rows 32, 77 and 88:

1. Find the binding for the line (`Unbound` if none).
2. If the handler edge is dead → `Dead(bound)`.
3. `with_notification_mut(signal_and_take(badge))` — under one
   `CAP_SPACE` hold: `word |= badge`; pop the head waiter; read its
   `ipc_block_seq`; take and clear the word. (`None` from the lookup →
   `Dead`; no waiter → `Latched`.)
4. `commit_notification_wake(idx, generation, block_seq, word)` —
   under one `THREADS` hold, hand the word over only if the slot still
   holds the same thread (generation), in the same wait instance
   (`ipc_block_seq`), still `BlockedOnNotification`, not dying and not
   timed out. On success, `unblock_thread` → `Woke(idx)`.
5. A refused commit re-posts the taken word (`bits = wake.word`) and
   retries from step 3. The loop is bounded by `MAX_THREADS`; past the
   bound the word is latched without a pop.

Only `bound.badge` — the word stamped at bind time — is ever ORed. No
delivery-time input (vector, frame, register) reaches the notification.

## Invariants

- **I-IRQ-1 (badge provenance):** the only bits an IRQ delivery ORs
  into a notification are the non-zero badge stamped at bind time.
- **I-IRQ-2 (exactly one queue):** a waiter stays in exactly one
  queue. `signal_and_take` pops only nodes whose `blocked_on` names
  this notification; a popped waiter is in no queue until it re-waits.
  An IRQ delivery never enqueues anything.
- **I-IRQ-3 (instance-exact wake):** a word is committed to a waiter
  only under the `(generation, ipc_block_seq)` captured at pop. A
  lapsed waiter never receives a word meant for an earlier instance.
- **I-IRQ-4 (no loss):** a refused commit ORs the taken word back into
  the notification. The interrupt is never lost; at worst it is
  latched for the next `SYS_WAIT`.
- **I-IRQ-5 (idempotent coalescing):** N deliveries of the same line
  with no waiter leave `word == badge` (OR is idempotent). The
  notification is a latch, not a queue; the driver sees "at least one
  interrupt since the last wait".
- **I-IRQ-6 (no dead-binding delivery):** a binding whose notification
  or handler edge is dead never delivers; it is evicted and its line
  masked.
- **I-IRQ-7 (IOAPIC only):** row 88 serves only vectors 33..=55. It
  refuses exceptions (<32), the timer (32), the MSI band (152..=167),
  the IPI cluster (250..=254) and the spurious vector (255).
- **I-IRQ-8 (one binding per line):** the registry holds at most one
  live binding per line; the check and the insert run under one
  `BOUND_INTERRUPTS` hold.

## Lock discipline

`CAP_SPACE -> BOUND_INTERRUPTS` in the door (the sweep order). The
top-half takes `BOUND_INTERRUPTS` (snapshot, released), then `CDT`
(edge check, released), then `CAP_SPACE` (`signal_and_take`, which
takes `THREADS[idx]` inside it — the existing F-20-7 order), then
`THREADS[idx]` alone for the commit. Syscalls run with IF masked
(`IA32_FMASK`), so the ISR never interrupts a holder of these locks on
the same CPU.

## Rejected alternatives

- **Poll-based delivery** (the driver polls a per-line pending bit via
  a syscall). Rejected: it burns CPU while idle, adds latency equal to
  the poll period, and still needs a kernel-side latch — the
  notification word already is that latch, and `SYS_WAIT` already
  blocks on it.
- **Wait-sets** (one wait over many notifications/endpoints). Rejected
  for this lane: it needs a second queue membership per waiter, which
  breaks I-IRQ-2 ("a waiter stays in exactly one queue") and every
  cancellation/timeout path that assumes one `blocked_on`. A driver
  that serves several lines binds them all to one notification with
  distinct badges — the badge OR already multiplexes.
- **Shared-memory mailbox** (the kernel writes IRQ records into a
  user-mapped ring). Rejected: the ISR would write user memory
  (fault/pinning hazards in interrupt context), the ring can overflow
  (it is a queue, not a latch — I-IRQ-5 fails), and a wake primitive is
  still needed on top of it.

## Parked

A live hardware-IRQ leg — a real device raising a line in 33..=55
under QEMU TCG with a ring-3 driver waiting on the notification — is
not exercised by this lane. The host pins drive the door and the
delivery core directly; the boot image is not re-smoked. This is
recorded as "parked" in the sidecar.
