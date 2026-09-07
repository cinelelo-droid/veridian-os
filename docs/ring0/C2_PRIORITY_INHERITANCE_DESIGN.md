# C2 Priority Inheritance — design document

Status: **RATIFIED-AMENDED** (2026-09-07, PLAN-PHASE10 10.3 — see the
Ratification Record at the end of this document)
Scope: design only; no implementation, no feature gates, no code changes in
phase 10. The implementation is contracted to phase 11 under the phasing
amendments below. Phase: PLAN-PHASE8 8.4 (A2) wrote this document;
PLAN-PHASE10 10.3 (B1) rendered the verdict.

### Source anchors

Grounded in the current `solo-integration` line (head `8cd90c6`, phase8 8.3):

- `SchedContext` — `kernel/src/sched/sc.rs`: budget/period in timer ticks
  (`budget`, `remaining`, `period`, `period_start`), `replenish` at the period
  boundary; default 1000/1000 µs (1 ms slice). Per-`ThreadEntry`
  (`sched_ctx`), replenished at reschedule (`scheduler.rs`
  `reschedule_current_inner`).
- Fixed topology — `kernel/src/sched/scheduler.rs`: `NUM_PRIORITIES = 256`
  (line 22) ready queues per core; `CORE_QUEUE_COUNT` cores
  (`sched/placement.rs`); migration via `PUSH_MAILBOXES` (bounded `Q8`).
- Thread priority — `kernel/src/sched/tcb.rs`: `Tcb::priority: u8` (0 = lowest,
  255 = highest); queue placement uses it directly
  (`push_ready_back_inner(q, priority, idx)`).
- IPC wait queues — `kernel/src/ipc/endpoint.rs`: FIFO lists through
  `prev_blocked`/`next_blocked` (`push_send` publishes `BlockedOnSend` at
  line 440, `push_recv` publishes `BlockedOnReceive` at line 470). No
  priority order today; the head of the queue is the next delivery.
- Chain link — `kernel/src/sched/tcb.rs`: `reply_thread: Option<usize>`
  (line 270): the REPLY_RECV server→client dependency edge.
- C1 timeouts — `kernel/src/sched/scheduler.rs`: `arm_ipc_timeout` /
  `take_ipc_timeout`, timer-queue deadline wake marks the waiter `Ready` and
  collects it for the post-lock `remove_thread_from_ipc_queues` purge.
- Lifecycle — T2 `dying` invisibility; A3 exit (`PENDING_EXIT_VSPACES`
  reaper sweep inside `clear_last_switched_out`); 8.3
  `switch_out_pending` (ADR-0007).

## Problem

A high-priority thread H that blocks on IPC (SEND to a busy endpoint, or
RECV/REPLY_RECV behind other waiters) waits in a FIFO queue behind
lower-priority waiters, and the runnable peer (the server S that will make H
runnable again) competes with H's priority only through S's OWN base
priority. Two unbounded inversions follow:

1. **Peer inversion:** S runs at `priority(S)` even though H's completion
   depends on S executing (classic unbounded priority inversion; today only
   mitigated by C1 timeouts bounding the WAIT, not the inversion).
2. **Queue inversion:** the endpoint wait queue is FIFO — a low-priority
   waiter ahead of H is served first (head-of-line), delaying H's wake by
   the service time of every predecessor.

## Design

**D1 — Effective priority, never base mutation.** `Tcb` gains
`effective_priority: u8` plus a bounded donation record. The base
`priority` field is never written by PI. `effective_priority =
max(base, donated)`; recomputed ONLY at defined events (D4), never by
background scanning.

**D2 — Donation record, single-link, bounded depth.** Each TCB carries
`donated_by: Option<(donor_idx: usize, donor_effective: u8)>` — at most ONE
active donor per thread (the highest-effective waiter on the resource that
thread will service). Transitive chains (H → S → T) are realized by
propagation at event time with a hard depth bound `MAX_DONATION_DEPTH = 4`
(fixed constant, matching the codebase's bounded-static style): each hop
re-derives the next link from `reply_thread` / the endpoint wait-queue head;
no pointer chasing at wake time. Depth overflow at hop N simply stops
propagation (bounded staleness, no panic — TLB-1 discipline).

**D3 — Donation triggers.** Donation is established exactly at
`push_send`/`push_recv_already_locked` publish time (the peer is known
there: the endpoint's current counterpart) and re-established when the peer
changes (a delivery pops a waiter; a new head donates). Timeout wake
(`BlockedOn*` → timed-out) and queue purge remove the donation in the same
critical path (C1 interplay: a timed-out donor stops donating immediately;
the typed `SYS_ERR_IPC_TIMEOUT` semantics are untouched).

**D4 — Recompute points (closed set).**
- `push_ready_back_inner` / migrate `DEST_INSERT`: placement uses
  `effective_priority`.
- `push_send`/`push_recv` (donation established/changed) and the delivery
  pops (donation released or re-headed).
- `reschedule_current_inner` budget-replenish site: unchanged (budgets are
  NOT donated — D6).
- Lifecycle: `delete_thread`/A3 exit and T2 dying purge all donation records
  referencing the slot (dying threads donate nothing; reaper order is
  unaffected — the A3 sweep retries transient refusals per ADR-0007).

**D5 — Queue order (answers inversion 2).** Endpoint wait queues remain
FIFO-linked but the DELIVERY choice (which waiter a server's
REPLY_RECV/fastpath serves next, and which receiver a sender wakes) selects
by `effective_priority` (highest first, FIFO among equals). This is a
semantic change to delivery order — it MUST be ratified explicitly because
it changes observable IPC ordering (fairness contract), not just scheduling.

**D6 — MCS budget discipline (answers the SchedContext interaction).**
Donation transfers PRIORITY only, never budget or CPU-time authority. A
donated server still consumes its OWN `sched_ctx`; when the server's budget
is exhausted it is not runnable regardless of donation, and the donation
waits for the server's next replenish. This is the MCS-correct choice
(SeL4-style SC semantics: the SC, not the priority, is the CPU-time
authority). Consequence, accepted: donation is best-effort within the
server's budget envelope. Budget borrowing/criticality inheritance is
OUT OF SCOPE.

**D7 — Lock law.** Donation writes touch the DONOR's and the PEER's
`THREADS` locks only (same lock domain as the existing publish sites); no
`CAP_SPACE` is taken under queue locks (the purge path already established
this discipline); no locks are held across VMM edits. Donation updates ride
the existing critical sections of D4 rather than opening new ones.

**D8 — Migration.** Donation state lives on the TCB (`donated_by`,
`effective_priority`), not on the queue or the endpoint, so migration
(mailbox transit) carries it transparently; `DEST_INSERT` places by
effective priority. A stale donation whose donor has since timed out or
exited is corrected at the next D4 event on the destination core (bounded
staleness).

**D9 — Observability.** No new syscall and no ABI change in this design:
`effective_priority` is kernel-internal. If a later step wants to expose it
(e.g., a debug/telemetry read), that step needs a policy note in `shared`
(pre-R0.12 discipline) and re-ratification of this document's D9.

## Interaction summary

| Concern | Behavior |
|---|---|
| C1 IPC timeouts | Timeout purge removes the donation in the same path; no stale donors; typed errors unchanged |
| AUD-055 (8.3) | Orthogonal: donation rides state-publish events; `switch_out_pending` guards deletion, not donation |
| A3 process exit | Reaper purges donation records with the dying purge; retry sweep tolerates transient states |
| 4-queue topology | No change; placement input switches to effective priority |
| SMP migration | Donation travels on the TCB; bounded staleness until the next recompute event |
| Identity gate | Default binary gains no new symbols unless implemented — implementation is a separate ratified step |

## Explicitly out of scope

Deadline inheritance, budget borrowing, immediate/steep ceiling priorities
(no mutex objects exist in this kernel — IPC endpoints are the only
blocking resources), multi-donor bookkeeping per endpoint beyond the head
waiter, and any change to `NUM_PRIORITIES`, `CORE_QUEUE_COUNT`, or the C1
timeout ABI.

## Ratification checklist (architect-of-record)

1. Donation trigger set (D3) — agree it is exactly the publish/pop events.
2. Delivery-order change (D5) — this is the observable-semantics item;
   confirm highest-effective-first with FIFO tie-break is acceptable.
3. `MAX_DONATION_DEPTH = 4` — confirm the bound (or set another).
4. Budget-exhaustion policy (D6) — confirm priority-only donation with
   best-effort within the server's envelope.
5. Single-donor record (D2) — confirm head-waiter-only donation (no
   per-endpoint donor lists).
6. Kernel-internal observability (D9) — confirm no ABI exposure now.
7. Implementation phasing — suggested: feature-gated (`pi-inheritance`) with
   bringup self-test evidence (donation established/removed, chain depth,
   timeout purge) before any default-profile enable; host suites gain
   facade-level unit tests for the pure recompute function only.

Verdict required: **RATIFIED** / **AMENDED** (with the amendments) /
**REJECTED**. Until then this document makes no claim about the kernel's
behavior.

## Ratification Record (PLAN-PHASE10 10.3 / B1, 2026-09-07)

Verdict: **AMENDED** — the design is ratified as the end state, with the
following amendments binding the implementation. Rendered by the
architect-of-record on the author's delegation; the checklist dispositions:

1. **Donation trigger set (D3): CONFIRMED** — donation is established or
   changed exactly at the publish/pop events and released in the same
   critical path on timeout wake and queue purge; C1 typed errors are
   untouched.
2. **Delivery-order change (D5): RATIFIED AS END STATE, AMENDED IN
   LANDING** — the delivery-order change splits into its own sub-feature
   gate (`pi-inheritance-order`) with a dedicated ordering fixture (three
   waiters at distinct effective priorities: highest-effective-first
   delivery proven; FIFO tie-break among equals proven), landing AFTER the
   donation core. Under the donation-only gate every existing FIFO-order
   fixture must pass unchanged — the first implementation step is
   provably non-semantic for observable IPC ordering (scheduling placement
   only).
3. **`MAX_DONATION_DEPTH = 4`: CONFIRMED** — bounded staleness on
   overflow, no panic (TLB-1 discipline).
4. **Budget-exhaustion policy (D6): CONFIRMED** — priority-only donation;
   the SchedContext remains the sole CPU-time authority; an exhausted
   server is not runnable regardless of donation; budget borrowing and
   criticality inheritance stay OUT.
5. **Single-donor record (D2): CONFIRMED** — head-waiter-only; no
   per-endpoint donor lists.
6. **Kernel-internal observability (D9): CONFIRMED** — `effective_priority`
   stays kernel-internal; any future exposure needs a policy note in
   `shared` and re-ratification of D9.
7. **Implementation phasing: AMENDED** — the PI implementation is
   CONTRACTED TO PHASE 11, in this order: (i) the feature-gated
   `pi-inheritance` donation core (D1–D4, D6–D8) with bringup self-tests
   (donation established/removed, bounded chain depth, timeout purge, exit
   purge, migration carries the donation) and host facade tests for the
   pure recompute function only; (ii) the D5 ordering step under its own
   `pi-inheritance-order` gate with the ordering fixture; (iii)
   default-profile enablement only after both, as its own ratified step.
   The default binary gains zero symbols until enablement.

No other amendments. The "Explicitly out of scope" list stands unchanged
and is ratified with the document.
