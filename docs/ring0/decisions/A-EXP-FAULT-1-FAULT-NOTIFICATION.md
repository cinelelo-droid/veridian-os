# A-EXP-FAULT-1: typed fault delivery to userland — `SYS_TCB_SET_FAULT_NOTIFICATION` on row 91

- **Date:** 2026-09-30
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. One
  additive served row at **91**, adjoined past `SYS_NBRECV` (90) out
  of the `_` arm's previously undeclared space (rows 67–69 unchanged —
  no reserved row consumed): `SYS_TCB_SET_FAULT_NOTIFICATION` — route
  a victim TCB's ring-3 faults to a Notification with a bind-stamped
  badge. Three additive typed-error consts — `SYS_ERR_FAULT_DENIED`
  `MAX-26`, `SYS_ERR_FAULT_BADGE` `MAX-27`, `SYS_ERR_FAULT_LOOP`
  `MAX-28` — adjoined under `SYS_ERR_IPC_WOULD_BLOCK` (`MAX-25`);
  `LAPSE_BAND_FLOOR` re-pointed `SYS_ERR_IPC_WOULD_BLOCK` →
  `SYS_ERR_FAULT_LOOP` (the floor names the lowest allocated code —
  classification semantics unchanged). Two additive KILLED exit
  reasons — `EXIT_REASON_FAULT_LOOP` = 3,
  `EXIT_REASON_FAULT_UNDELIVERABLE` = 4. Every other row's wire shape
  is unchanged. Normative design: ADR `docs/adr/EXP-FAULT.md`.

## Context

A ring-3 fault had two destinations (`handle_user_fault`): no handler
→ park `Faulted` with a `FAULTED` exit status and nobody told; or the
row-26 handler endpoint → a synchronous `ep.send` inside the exception
context under `CAP_SPACE`, whose notice is lost when no receiver
waits, whose receiver wakes before the victim publishes `Faulted`, and
which has no loop prevention and no dead-handler policy beyond "park".
The mandate asks for seL4-style fault notifications: a per-thread
binding, a delivery that never blocks the kernel, loop prevention, and
a kill+reap fallback when the handler is dead or revoked.

## Semantics

- `SYS_TCB_SET_FAULT_NOTIFICATION` (91) — RDI = victim `tcb_cptr`:
  `Tcb` + **WRITE**, bound, under the row-26 isolation rule (same
  CSpace root, or REVOKE on the TCB cap). RSI = `notification_cptr`:
  `Notification` + **WRITE** (the signal right — as rows 32/77/88), or
  **0 = clear** the victim's route. RDX = `badge`, **nonzero iff
  RSI != 0** — stamped at bind; the delivery ORs only this word.
  R10/R8/R9/R12 are reserved and must be 0. The **caller thread** is
  recorded as the route's handler: `(idx, generation)` read under its
  `THREADS` hold.
- Refusal order (typed, fail-closed, before any state moves): a
  nonzero reserved arg, a TCB cap that is missing / wrong type /
  missing WRITE / unbound / failing isolation, a notification cap that
  is missing / wrong type / missing WRITE / dead →
  `SYS_ERR_FAULT_DENIED`; badge/cap presence mismatch →
  `SYS_ERR_FAULT_BADGE`; victim == caller, or the caller's own route
  names the victim as handler (2-cycle) → `SYS_ERR_FAULT_LOOP`; the
  route write lands only while the victim slot still holds the probed
  generation and is not `dying`, else `SYS_ERR_FAULT_DENIED`. RAX = 0
  on success.
- **Precedence.** At exception time the row-91 route wins, then the
  row-26 endpoint (unchanged), then the `park_faulted` default.
- **Delivery.** The exception path stores the `FaultSnapshot`, bumps
  the victim's per-incarnation `fault_seq`, runs the loop checks,
  queues one entry `(victim_idx, victim_gen, seq, route)` on the leaf
  `PENDING_FAULT_DELIVERIES` queue, and parks `Faulted`. It never
  blocks and never takes `CAP_SPACE`. The drain
  (`drain_pending_fault_deliveries`, called at the top of
  `drain_pending_irq_deliveries` — every existing drain point) signals
  `signal_and_consume(badge)` only after the victim has published
  `Faulted` with the same generation, sequence number, and in-flight
  mark; a victim still `Running` in its enqueue→park window is
  re-queued. The typed payload (vector, CR2, error code, RIP, RSP,
  RFLAGS, RAX) is read by the handler with row 28; row 27 answers.
  No exit status is recorded on a delivered fault.
- **Loop prevention.** A thread that faults while its previous routed
  fault is in flight, or while it is the recorded handler of any live
  route, is killed: `EXIT_CLASS_KILLED | EXIT_REASON_FAULT_LOOP`,
  parked `Inactive`, no delivery. The bind refuses self-handler and
  2-cycles. Kernel-mode exceptions (`cs&3 != 3`) never reach the route.
- **Dead or revoked handler.** A handler incarnation that is not live
  (absent, recycled, dying, `Inactive`, or itself `Faulted`) at
  exception time kills the victim with
  `EXIT_REASON_FAULT_UNDELIVERABLE`; at drain time the same test, and
  a dead notification cap (`with_notification_mut` → `None` — revoked
  edge, including a revoke cascade, or a destroyed object), kill the
  parked victim through `fault_kill_parked` (gated on the same
  generation/sequence/`Faulted`). The reap is the existing path: row
  80 `SYS_TCB_EXIT_STATUS` + `SYS_TCB_DELETE`.
- **Waiter discipline unchanged.** `ipc_block_seq`, the one-queue
  invariant and the notification wait queue are untouched — the victim
  enters no IPC queue on this route; the signal leg is the
  notification family's existing path verbatim.

## Surface touched

- `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` —
  `SYS_TCB_SET_FAULT_NOTIFICATION` `91` adjoined past `SYS_NBRECV`
  (const rows + the shared `//!` register-map row and note); the
  `SYS_ERR_FAULT_DENIED`, `SYS_ERR_FAULT_BADGE`, `SYS_ERR_FAULT_LOOP`
  band `MAX-26..28` adjoined past `SYS_ERR_IPC_WOULD_BLOCK`;
  `EXIT_REASON_FAULT_LOOP`/`EXIT_REASON_FAULT_UNDELIVERABLE` adjoined
  past `EXIT_REASON_FAULT_REPLY_PARK`; `LAPSE_BAND_FLOOR` re-pointed to
  `SYS_ERR_FAULT_LOOP`.
- `kernel/src/syscall/mod.rs` — one new dispatch `match` arm/`body`
  row (`SYS_TCB_SET_FAULT_NOTIFICATION`) in `_`-arm space; `match`-site
  count unchanged.
- `kernel/src/syscall/abi.rs` (kernel-internal leg) — the drain hook
  at the top of `drain_pending_irq_deliveries`.
- `kernel/src/sched/fault_route.rs` (new, kernel-internal, unwatched)
  — the pure policy and the leaf queue; `kernel/src/sched/tcb.rs` —
  three TCB fields; `kernel/src/sched/scheduler.rs` — the drain, the
  kill legs, and the `fault_inflight` clears;
  `kernel/src/arch/x86_64/interrupts.rs` — the route leg of
  `handle_user_fault`.
- `libveridian/src/syscalls.rs` — `tcb_set_fault_notification`
  wrapper (implementation leg, non-watched).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — §2 error-table rows
  `MAX-26..28` + the free-band line `MAX-26`→`MAX-29`; §3.5
  unallocated `≥91`→`≥92`; §3.6 note 20 + the new §3.9 row-91 entry;
  §6 rewritten (the stale "fail-closed halt" text replaced by the
  landed park, the row-91 route semantics added); the Deferred cell's
  reserved numbers `91+`→`92+`, `MAX-26+`→`MAX-29+`; the
  recorded-amendments bullet.
- `docs/ring0/decisions/A-EXP-FAULT-1-FAULT-NOTIFICATION.md` — this
  file adjoined; the freeze doc `ABI-FREEZE-1.0.md` — §2 census cells
  (implemented-row enumeration names row 91, `SYS_*` names 99→100
  over 91→92 rows, the `_`-arm note `≥91`→`≥92`, dispatch member
  paragraphs 90→91, the lineage paragraph gains the A-EXP-FAULT-1
  boundary), §12 count + the §13 record row, and the doc-hash rows for
  this amendment.

## Referenced rows

| Row | Relationship |
|---|---|
| 91 `SYS_TCB_SET_FAULT_NOTIFICATION` | this amendment — new served row |
| 26 `SYS_TCB_SET_FAULT_HANDLER` | legacy endpoint route — byte-identical; consulted after the row-91 route |
| 27 `SYS_TCB_FAULT_REPLY` | the handler's answer — byte-identical; every action clears the in-flight mark |
| 28 `SYS_TCB_FAULT_GET_SNAPSHOT` | the typed payload read — byte-identical |
| 15 `SYS_TCB_SUSPEND` | resolves an in-flight fault (mark cleared) — byte-identical |
| 80 `SYS_TCB_EXIT_STATUS` / 20 `SYS_TCB_DELETE` | the reap of a killed victim — byte-identical |
| 25 `SYS_WAIT` | the handler's notification wait — byte-identical |
| every other row | arg/out/error/authority | **unchanged** |

## Out of scope (named honestly)

- An explicit handler TCB argument (the caller is the handler) — a
  future extension, ADR alternative 5.
- A full IPC fault message on the notification route — the payload is
  the row-28 snapshot; the badge is the notice.
- Fault budgets for resume→fault loops the handler chooses to serve —
  userland policy (ADR alternative 7).
- Migrating the row-26 endpoint route onto the deferred queue — row 26
  stays frozen byte-identical.

## Disposition

§8 amendment: one additive served row at 91 out of the `_` arm's
previously undeclared space (no reserved row consumed; 67–69
unchanged; served space dense 0..=91), three additive
`SYS_ERR_FAULT_*` codes at `MAX-26..28` (disjoint from the
`SYS_ERR_IRQ_*` band `MAX-21..24` and from every `SYS_ERR_IPC_*`
code, the lowest of which is `MAX-25`), two additive KILLED exit
reasons, and the `LAPSE_BAND_FLOOR` re-point (classification bound,
not a wire value). No new `CapType`, no new `ThreadState`. Manifest
regenerated via `tools/freeze_manifest.py --amend`.
