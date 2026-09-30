# EXP-IRQ-NOTIFICATION: `SYS_IRQ_CONTROL` — capability-governed IRQ delivery to userland via notifications

- **Data:** 2026-09-30
- **Estado:** RATIFICADO for this lane (gate-green; hostile review after landing per wave protocol).
- **Wire surface:** `shared/src/syscall_abi.rs` (row 88 `SYS_IRQ_CONTROL` —
  renumbered 87→88 at corr-exp-irq under the IPC-FASE1 union,
  four new `SYS_ERR_IRQ_*` codes, `LAPSE_BAND_FLOOR` re-point),
  `kernel/src/syscall/mod.rs` (new dispatch arm),
  `kernel/src/cap/space.rs` (new `irq_control` door + `IrqControlError`),
  `kernel/src/arch/x86_64/idt.rs` (ISR stubs 48..=151 + dispatch arm
  `33..=151`), `libveridian/src/syscalls.rs` (`irq_control` wrapper).
  §8 amendment `docs/ring0/decisions/A-EXP-IRQ-1-IRQ-CONTROL.md`.
- **Scope discipline:** IOAPIC-routed INTx lines only. No drivers, no
  new delivery machinery — the ISR snapshots the binding and queues a
  `PendingIrqDelivery`; the badge-OR/wake leg runs off-ISR at the
  `drain_pending_irq_deliveries` drain points (F-EXPIRQ-REV-3).

## Problem

Userland driver domains can *receive* interrupts only if they already
hold a pre-minted singleton `Interrupt` cap for `SYS_INTERRUPT_BIND`
(row 32). Today singleton `Interrupt` caps exist only via the claim
mint (`SYS_DEVICE_CLAIM` claim windows), the `SYS_INTERRUPT_MSI_BIND`
door's reserved-vector mint, and `SYS_CNODE_MINT` subdivision of the
bootstrap global cap `0xFF0000`. There is no door that, under held
authority, allocates the per-line handler object and binds its
notification atomically — the seL4 `IRQControl.get` + `SetNotification`
fusion. A SystemManager wanting to route an IOAPIC line into a driver
domain must hand-script `cnode_mint` + `interrupt_bind`; a domain that
holds only a *range* `Interrupt` cap cannot bind at all (R0.8 §5's
singleton rule) without a second door call.

Second problem — delivery coverage: the IDT wires stubs only for
vectors 32..=47 (lines 0..=15) plus the MSI band and IPI cluster. The
IOAPIC line space (`MAX_IRQ_LINE` = 120 lines → vectors 32..=151) is
half-dressed: a bound line 16..119 can never deliver because its vector
has no stub — it lands in `unhandled_interrupt`, a silent wedge that a
bind cannot observe at bind time. PCI INTx GSIs (16..23 on QEMU) sit
exactly in that gap.

## Decision

### 1. `SYS_IRQ_CONTROL` — row 88, mint+bind door

> Renumbered `87 → 88` at the `corr-exp-irq` merge: row 87 belongs
> to the IPC-FASE1 union's `SYS_TCB_SET_IPC_BUFFER` (F-EXPIRQ-REV-1).

Register map (same slot discipline as row 77):

```
RDI = control_cptr   Interrupt cap + GRANT — the IRQ authority
                     (the IRQControl). Its encoded range must cover
                     `line = vector - 32`; the minted handler is a
                     CDT child of this cap's edge.
RSI = vector         IDT vector; servable window 33..=151
                     (IOAPIC lines 1..=119; line = vector - 32).
RDX = notification_cptr   Notification cap + WRITE (signal authority,
                     same as rows 32/77).
R10 = badge          nonzero; recorded authoritatively into the
                     binding at bind time.
R9  = out_slot       empty slot in the caller's root CNode for the
                     minted handler cap.
RAX = 0 on success; typed SYS_ERR_IRQ_* on refusal.
```

The mandate signature `(irq, notification_cap, badge)` is read
seL4-style: `irq` is the *control* cap (seL4 `IRQControl`), split into
authority (RDI) + selector (RSI) because this kernel's `Interrupt` cap
encodes a *range*, not a numbered IRQ table. The bare-number reading
was rejected — see Rejected (d).

### 2. The IrqHandler object — reuse `CapType::Interrupt` (type 9)

The mandate permits "a new object type … or reuse an existing reserved
CapType slot per the object-type table". There are no reserved slots —
types 0..=18 are all allocated. Reusing type 9 is the honest choice:

- A singleton `Interrupt` cap *is* the per-line handler object: its
  `object_ref` packs `(line << 16) | line`, its lifecycle is the CDT
  edge, and `interrupt_singleton_line()`, `irq_ack_allowed`, and the
  `SYS_IRQ_ACK` arm all already recognize it.
- A parallel `CAP_TYPE_IRQ_HANDLER` would duplicate the same singleton
  encoding for zero semantic gain, fork the ack/liveness machinery,
  and inflate the wire surface (a new object type IS wire-visible) —
  rejected as surface growth with no invariant bought.

Minted handler: `Capability::new(CapType::Interrupt, READ | GRANT,
(line << 16) | line)`, authored RTE record propagated from the control
cap (`with_interrupt_authored`), CDT child of the control cap's edge.
`READ` re-arms via `SYS_IRQ_ACK`; `GRANT` lets the minter deposit the
handler into a worker domain's CSpace (without it the cap is
non-delegable, breaking the resource-manager mints-for-a-driver flow).
`WRITE`/`EXECUTE` carry no semantics on an `Interrupt` object and are
not granted; `REVOKE` is withheld — a handler's subtree is killed
through the authority edge, and binding lifetime is governed by the
notification cap + claim edge, not by the handler's own subtree.

Derivation rule for the handler: `SYS_CNODE_MINT` on it subdivides a
one-line range, so the only derivable child is the identical singleton
— delegation, not amplification.

### 3. Servable vector window — 33..=151

`line = vector - IRQ_BASE(32)`; `MAX_IRQ_LINE` = 120 ⇒ lines 0..=119 ⇔
vectors 32..=151. Vector 32 is kernel-owned (the LAPIC timer tick owns
the `32` dispatch arm; an IOAPIC line 0 would land there and never
deliver — the same latent wedge this lane removes for lines 16..119).
Refusals, all `SYS_ERR_IRQ_VECTOR`:

| vector input | refusal reason |
|---|---|
| `>= 256` | outside the IDT |
| `255` | spurious vector |
| `250..=254` | kernel IPI cluster (preempt/TLB/pull/parked/kick) |
| `168..=249` | unrouted IDT space — no IOAPIC line |
| `152..=167` | reserved MSI band — owned by row 77 |
| `32` | kernel-owned LAPIC timer |
| `0..=31` | reserved exceptions |

The mandate's "refuse vectors in the kernel IPI range (250..=254) and
reserved exceptions (<32)" is implemented on the RSI arg exactly.

### 4. `SYS_IRQ_ACK` — row 36 unchanged

The minted handler is a singleton `Interrupt` cap: it passes
`irq_ack_allowed` verbatim. When the control cap is claim-bound
(`ownership::binding_of(edge) != None`), the binding records the claim
and the minted handler is `bind_cap`'d to the same claim, so the
claim-bound ack leg holds; when the control cap is unclaimed (the
SystemManager global or a derived range), the binding is unclaimed and
any live singleton edge for the line acks — the existing least-
privilege stance for unclaimed bindings, unchanged.

### 5. Delivery semantics — deferred off the ISR (F-EXPIRQ-REV-3)

IRQ fires → the `33..=151` dispatch arm does the minimal top-half:
`ioapic::mask(line)` (mask-on-arrival),
`trigger_hardware_interrupt(line)` — which snapshots the binding under
`BOUND_INTERRUPTS` and queues a `PendingIrqDelivery` onto the leaf
queue — LAPIC EOI. The `with_notification_mut(signal_and_consume)` +
wake leg runs off-ISR in `drain_pending_irq_deliveries` (drained at
the `dispatch()` head, the reclaim thread round, and the BSP/AP idle
loops).
The ISR ORs **only** the recorded `bound.badge` — the badge is stamped
at bind, never taken from a delivery-time argument; arbitrary delivery
bits cannot be injected. `signal_and_consume` ORs the word and pops the
notification-queue waiter generation-exactly
(`is_bound_here = BlockedOn::Notification(self_handle)`); a TCB blocked
on an endpoint is in a different queue and can never be popped here —
the generation + `ipc_block_seq` discipline lives in the existing
push/pop machinery and is untouched.

Coalescing: mask-on-arrival means at most one outstanding delivery per
bound line; a level/edge re-assert before `SYS_IRQ_ACK` re-arms stays
masked. If two deliveries land before the waiter drains (e.g. mask
races), the OR is idempotent — the word is 64 bits, never an unbounded
queue.

Binding teardown: claim-death sweep (`unbind_irq_lines_for_claim`) for
claim-bound bindings, `reap_dead_bound_interrupts` for dead-notification
bindings, handler-edge death leaves a binding that any live singleton
for the line can still ack or that the control cap can re-fulfill via a
fresh `cnode_mint` — same lifecycle as row 32.

### 6. Refusal order (typed, in door order)

1. `vector` outside the servable window → `SYS_ERR_IRQ_VECTOR`.
2. `badge == 0` → `SYS_ERR_IRQ_BADGE` (a zero-bit signal can never
   wake; refuse at bind rather than wedge silently).
3. control cap wrong type / missing `GRANT` / dead CDT edge →
   `SYS_ERR_IRQ_DENIED`.
4. `line` not covered by the control cap's range → `SYS_ERR_IRQ_DENIED`
   (authority present but insufficient).
5. notification cap wrong type / missing `WRITE` / dead →
   `SYS_ERR_IRQ_DENIED`. WRITE is the signal right, matching rows
   32 and 77 — READ is *not* required and is not checked.
6. occupied `out_slot` → `SYS_ERR_IRQ_DENIED`.
7. line already bound → `SYS_ERR_IRQ_BOUND`; registry full →
   `SYS_ERR_IRQ_DENIED`.
8. RTE program / mint / ownership-bind failure → `SYS_ERR_IRQ_DENIED`
   with the binding evicted (no half-committed binds).

New error band (appended below `SYS_ERR_IPC_CANCELLED`):

| const | value | meaning |
|---|---|---|
| `SYS_ERR_IRQ_VECTOR` | `u64::MAX - 21` | vector outside the servable window |
| `SYS_ERR_IRQ_BADGE` | `u64::MAX - 22` | `badge == 0` |
| `SYS_ERR_IRQ_DENIED` | `u64::MAX - 23` | cap/authority/registry refusal |
| `SYS_ERR_IRQ_BOUND` | `u64::MAX - 24` | line already bound |

(declared in gate order; `SYS_ERR_IPC_NO_RECV_SLOTS` keeps `MAX-20`.)

`LAPSE_BAND_FLOOR` re-points to `SYS_ERR_IRQ_BOUND` (the lowest by
name), keeping `SYS_ERR_BAND` (MAX-15..=MAX-24) the sole
lapse-classifier window.

## New states

None beyond existing: the binding lifecycle (masked-at-bind → armed on
first `SYS_IRQ_ACK` → mask-on-arrival → delivered-coalesced) is the row
32/77 model verbatim; no new TCB state, no new wait-queue shape.

## Impact on existing invariants

- **A waiter stays in exactly one queue** — untouched:
  `signal_and_consume` only pops the notification's own queue.
- **(index,generation) pairs** — the minted handler cap gets a fresh
  CDT-derived `(node, gen)`; the binding retains the caller's
  notification cap verbatim.
- **`ipc_block_seq` per wait instance** — untouched (no waiter-path
  code added).
- **Transactional cap commit `CAP_SPACE -> THREADS[target]`** — the
  door does all cap work inside one `CAP_SPACE` hold (the arm reaps
  *before* locking, matching row 77's documented deadlock order).
- **No user-reachable panic, no silent drop** — every refusal is a
  typed `SYS_ERR_IRQ_*`; a refused or failed bind leaves no binding.
- **Bit-disjoint badges** — the DOOR-8 lesson stands: the caller-named
  badge must be disjoint from the notification's other writers; the
  kernel stamps it verbatim (authority = the control cap holder's).

## Rejected alternatives

(a) **Poll-based delivery** — a readable IRQ-status mailbox/word the
driver spins on. Rejected: turns a wake edge into ambient state, needs
a new shared-memory surface and a polling loop; contradicts the
notification model (wait is a block, not a read).

(b) **Wait-sets / epoll-style multiplexing** — a new object type where
a thread blocks on N sources. Rejected for this lane: the notification
word already multiplexes (64 bit positions, badge-disjoint producers);
a new object duplicates it and doubles the blocked-on identity surface
(`ipc_block_seq` machinery). If a real driver needs >64 producers the
word-slot pressure will tell us.

(c) **Shared-memory mailbox** (IRQ → ring buffer shared with the
domain) — rejected: the mandate's own model is signal-not-copy; a
mailbox needs a mapping door + ownership story and buys nothing over
the badge word for delivery (data-carrying interrupts are an MSI door
concern, out of scope).

(d) **Bare `irq` number arg, profile-gated** (`SYS_IRQ_CONTROL(vector,
notif, badge)` + SystemManager-profile check like `SYS_DEVICE_CLAIM`) —
rejected: the profile gate makes every line the SM's to bind, forcing
the SM to pre-bind every driver line (it cannot name a driver-owned
notification), and offers no delegated-authority story — a driver
holding a minted sub-range still could not mint its own handler. The
Interrupt cap *is* the IRQControl authority; gating on the held cap is
the capability-governed reading of the mandate.

(e) **`SYS_INTERRUPT_BIND` as-is** — rejected: it requires a
pre-minted singleton, leaves the authority cap bound (rather than a
distinct handler), and cannot serve range-cap holders in one door; the
IrqHandler object it implicitly binds is the caller's authority, not a
purpose-minted handler.

(f) **New `CapType::IRQ_HANDLER` (type 19)** — rejected per §2 above.

## Implementation notes

- `cap/space.rs::irq_control` runs the gate battery under one
  `CAP_SPACE` hold; `#[cfg(target_os = "none")]` gates the IOAPIC RTE
  program so the door is behaviorally exercisable on the host harness
  (the RTE leg is the only MMIO; failure there maps to `Denied` and
  unwinds the binding).
- `idt.rs`: 104 `isr_no_error!` stubs (48..=151) + the init array
  extended to 120 entries + dispatch arm `33..=47` → `33..=151`; the
  existing arm body (mask → trigger → EOI) covers the whole window
  verbatim.
- `SYS_INTERRUPT_BIND` (row 32) and `SYS_INTERRUPT_MSI_BIND` (row 77)
  are byte-for-byte unchanged; line 0's latent non-delivery wedge is
  documented here but the frozen row's refusal set is untouched.
