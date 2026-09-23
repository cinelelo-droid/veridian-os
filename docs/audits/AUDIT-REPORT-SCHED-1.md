# AUDIT-REPORT-SCHED-1 — the ninth external audit (scheduler + rendezvous-IPC core)

**Engagement:** lane `audit-sched-1` — the external adversarial audit
cycle over the scheduling and rendezvous-IPC heart: `kernel/src/sched/`
(the thread lifecycle machine — `dying` totality, `PENDING_EXIT_VSPACES`
triples, the reaper sweep, run-queue discipline, `mark_dying_commit_
pending_exit` atomicity, idle/wake races), `kernel/src/ipc/` (SEND/
RECV/CALL/REPLY pairing, orphaned queues on peer death, notification
caps post-m-REV-3-1, badge provenance, cap-transfer semantics,
blocking-queue ordering/fairness), the endpoint/notification object
lifecycle vs blocked threads, the TCB fields that drive both, and the
interaction edges (SMP wake, timer/preempt vs lock nesting, the parked-
thread model, the kill path) — commissioned by the architect under the
prior cycles' conventions (`AUDIT-REPORT-LLM-1.md`, `AUDIT-REPORT-CAP-1.md`
et al., replicated verbatim: anchors re-derived, findings filed with
file:line + reproduction shape, zero fabricated severities, CONFORMANT
never claimed without evidence). This surface was never audited as a
surface — i-rev cycles and the a-* correctives touched `dying` /
pending-exit / the commit windows; everything here was re-derived at
HEAD, nothing assumed.

**Naming note (commission remap):** the commission's ledger name
(`## Ledger` in `ARCH-DECISION-ROADMAP.md`) does not exist in-tree —
the standing convention is `## U-ledger` in
`TRACK-U-NATIVE-USERLAND.md`; this lane records its row there per the
eight prior cycles and names the delta honestly.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`,
branch `audit/sched-1` at `6f090b65`. All file:line cites re-derived
by content search — the pin file
(`kernel/tests/r01a-host/src/r_sched_audit1.rs`) re-derives each
load-bearing anchor at whatever HEAD it runs on.

**Adversary:** the kernel's own concurrency and lifecycle races — a
user thread controlling syscall timing (SYS_TCB_SET_PRIORITY on a
queued peer, SYS_TCB_SUSPEND/RESUME on a blocked peer, SYS_TCB_DELETE
mid-switch, SYS_PROCESS_EXIT racing a remote reaper), coincident IPC
deadlines on the default single-core topology (every thread is born
`assigned_cpu = 0`), CAP_SPACE-holding slow syscalls colliding with
the timer-IRQ purge path, cap-transfer mid-flight failures, and a
destroyed endpoint/notification with live waiters.

**Method:** source-level re-derivation of every anchor at `6f090b65`;
mechanical reproduction on the host where a reproducer exists (the pin
file carries a link-structure model of the filed arms — the stale-head
orphaning sequence and the lost-purge stale-link sequence are replayed
on a mirror intrusive-queue model). No TCG leg for the racy arms —
on-metal fires named as gaps (prior-cycle convention).

---

## A. Surfaces table (anchors re-derived at `6f090b65`)

| # | Commissioned surface | Real anchors | Disposition |
|---|---|---|---|
| 1 | `sched/scheduler.rs` — thread lifecycle + run queues | `alloc_slot` :884 (slots 0-3 reserved for per-core idles, user threads ≥4); `push_ready_back_inner` :1013 (dedup-first `remove_from_ready_queues_inner` :1014, tail-append :1024-1051); `remove_from_ready_queues_inner` :1564 (non-PI arm :1579-1588 reads live `entry.tcb.priority` for the head/tail-fixup level at :1591-1602; PI arm uses recorded `ready_pri` :1576); `pick_next_inner` :1819 (lazy prune of non-runnable heads :1838); `do_switch_inner` :1967 (index-ordered THREADS pair locks; `switch_out_pending = Some(cpu)` :2080); `timer_tick` :2099 (`ipc_timeouts: [usize; 8]` :2116, `purge_backlog: [usize; 24]` :2120, CAP_SPACE-busy defer :2186-2193, defer-full drop :2189-2195, CORE_QUEUES-busy loss :2195-2197); `drain_expired_timer_events` :2261 (deadline+`wait_seq` revalidation :2284-2287, mark+Ready+push :2289-2309, collect capped at 8 :2302-2304); `take_ipc_timeout` :2559 (clears pending/reply/error/destroyed/deadline — never `prev_blocked`/`next_blocked`); `commit_pending_ipc` :2621 / `commit_reply_link` :2643 (generation+state+`!timed_out` — no object identity); `unblock_thread` :2667; `set_thread_priority` :2809 (`entry.tcb.priority = new_priority` :2833 BEFORE `remove_from_ready_queues_inner` :2845); `suspend_thread` :2857 / `resume_thread` :2917; `delete_thread` :3406 (preflight :3415-3422, `dying = true` :3440, unconditional `remove_thread_from_ipc_queues` :3446+:3474, three refusals with `was_dying \|\| pending_exit_committed` restore :3502-3526, field clear :3540-3558, slot free :3569, `release_pending_exit` :3581, `unbind_all_tcb_objects_bound_to` :3589, provisioned-stack tri-state :3601-3662); `PENDING_EXIT_VSPACES` :3799 (`(idx, vspace, committed)` ×8, `slot.0 == 0` free sentinel); `record_pending_exit` :3808 / `release_pending_exit` :3824 / `mark_dying_commit_pending_exit` :3843 / `pending_exit_committed` :3866; `reap_exited_thread` :3890 (consume-record :3917-3924 THEN `let _ = delete_thread` :3932); `clear_last_switched_out` :3970 (`switch_out_pending` clear :3994, staged-migration publish :4009-4033, reaper sweep :4039-4065 gated on `dying && state == Inactive` with record presence); `execute_switch` :4068; `handle_pull_task_ipi` :4227 (steal requires `Ready && !is_migrating && affinity` :4255) | **findings-filed** (F-SCH-1-1 reprioritize wrong-level fixup, F-SCH-1-3 commit-window timeout asymmetry, F-SCH-1-4 consume-before-delete zombie, A-SCH-1-1 suspend-resume untyped return, A-SCH-1-2 sentinel collision) |
| 2 | `ipc/` — rendezvous machinery | `endpoint.rs`: `push_send` :75 / `push_recv` :327 / `push_wait` (`notification.rs:29`) — all refuse `dying` by clearing links + returning false; `pop_send` :221 / `pop_recv` :373 / `pop_wait` (`notification.rs:65`) — non-PI FIFO pops skip only `is_dying` heads (:252-254, :405-407, :72-75), empty-slot head → head=tail=None; NO state check — a stale-linked live waiter pops normally; `pop_recv_already_locked` :486 / `pop_send_already_locked` :575 — same dying-only gate + `try_lock` neighbor splice; `select_max_effective` :132 (PI-order only); `unlink_ordered_already_locked` :188 (F-15: both neighbor locks before mutation); `remove_from_queue` :663 (contains-walk from head then link splice); `send` :792 / `receive` :819; `recv_head`/`send_head` :749/:753 (raw head, no dying check — fastpath relies on the syscall-layer T4c revalidation); `notification.rs`: `signal_and_consume` :172 (F-20-7 atomic bits-OR + pop + word write under one CAP_SPACE hold), `wait` :184 (state→BlockedOnNotification then `push_wait`), `remove_thread` :101 | **findings-filed** (F-SCH-1-2 lost-purge stale-link class, A-SCH-1-3 migrating-receiver requeue) — pairing/splice discipline, destroy drain, and the dying-totality on push/pop verified conformant |
| 3 | Endpoint/Notification lifecycle vs blocked threads | `cap/space.rs`: `remove_thread_from_ipc_queues` :7586-7597 (iterates every endpoint + notification, contains-scan + splice — a node whose links were overwritten is unreachable to the scan), pub wrapper :7729-7730; endpoint destroy :8724-8731 (`pop_send`/`pop_recv` drain + `wake_with_object_destroyed` typed error — F-20-6 sweep holds); notification destroy :8735-8738 same shape; `syscall/mod.rs`: `SYS_WAIT` :2140 — `Notification + READ` gate :2143 (m-REV-3-1 narrowing verified), `notif.wait` :2161, `block_current(BlockedOnNotification)` :2175 — **no `arm_ipc_timeout`** (notification waits are unbounded by design), resume consumes `ipc_object_destroyed` :2178 → `notification_bits` read+zero :2185-2188; `SYS_SIGNAL` :2104 — `Notification + WRITE` :2108, `signal_and_consume` under CAP_SPACE :2122, bits written BEFORE `unblock_thread` :2135-2136; destroyed-with-blocked-senders = sweep, never wedge — *bounded by the waiter's own links being sane* (F-SCH-1-2) | **findings-filed** (F-SCH-1-2's destroy-truncation arm) — the destroy drain + typed destroyed-error + narrowing verified conformant |
| 4 | TCB fields + syscall gates | `tcb.rs` full field census: no `ipc_buffer` field — a blocked sender's payload lives in `tcb.ipc_message`/`tcb.ipc_badge` (read by the receiver at pop); `pending_ipc`/`PendingIpc` :85-105 (`sender_idx`,`is_call`,`sender_tid`,`sender_gen`,message,`cap_slots[3]`); `ipc_deadline`/`ipc_wait_seq`/`ipc_timed_out`; `reply_thread`/`reply_owed`; `prev_blocked`/`next_blocked` shared across endpoints AND notifications (one thread = at most one wait queue — enforced by block paths, NOT by the links themselves); `switch_out_pending`; `generation`; `dying`. Gates: `lookup_typed_cptr` type+right (helpers.rs:40-53); SYS_SEND `Endpoint+WRITE` :169, SYS_RECV `Endpoint+READ` :443, SYS_CALL `Endpoint+WRITE` :3031, SYS_REPLY_RECV `Endpoint+READ` :3478, SYS_WAIT `Notification+READ` :2143, SYS_SIGNAL `Notification+WRITE` :2108; TCB verbs `bound_tcb_thread_idx` (helpers.rs:291 — bound + slot-live, dying-blind) + `ensure_tcb_target_isolation` (:247 — same-root or REVOKE); badge = kernel-stamped `endpoint_cap.badge` (arch fastpath :523 / `msg.badge` :248) — user cannot forge; reply-delivered channel caps minted `∩{WRITE}` (helpers.rs:475-493) | **findings-filed** (F-SCH-1-2's gate-absence arm, A-SCH-1-1) — gate classes, badge stamping, reply-cap narrowing verified conformant |
| 5 | Interaction edges | `timer_tick` :2099 — CORE_QUEUES `try_lock` :2123 (busy → `set_oneshot(10)` re-arm, no work lost); purge post-lock :2171-2198; `rollback_expired_migrations` post-lock :2202; `execute_switch` :4068 → `clear_last_switched_out` pre+post :4069/:4193; `try_fastpath_lookup` calls `clear_last_switched_out` every syscall entry (arch/x86_64/syscall.rs:305) → the reaper sweep runs at every syscall + every switch (progress guarantee: any syscall/switch anywhere makes it retry); SYS_CALL fastpath gates :328-418 (`r10==0 && r9==0 && r15==0`, `Endpoint+WRITE`, receiver `BlockedOnReceive` + `rx_frame.rax == SYS_REPLY_RECV`(34) + `r14==0`); `arm_ipc_timeout_from_frame` :61 — refused arm pre-marks `ipc_timed_out` → typed `SYS_ERR_IPC_TIMEOUT`, never an unobservable wait; `begin_remote_migration` :1099 — refuses `idx < CORE_QUEUE_COUNT` (idle can't migrate :1123), requires `assigned==source && Ready && !active_on_cpu && !is_migrating`; `suspend_thread` :2857 does NOT clear `ipc_deadline`; SYS_TCB_SUSPEND :1601 `remove_thread_from_ipc_queues(target)` :1639 THEN `suspend_thread` :1641; SYS_TCB_DELETE :1284 → `delete_thread` :1325 → bound-vspace reclaim scan :1343-1349 (documented non-atomic); SYS_PROCESS_EXIT :1215 → `drain_pending_reclaim` :1223 → sibling-Running refuse :1241 → `record_pending_exit` :1252 → `destroy_cspace` :1261 → `mark_dying_commit_pending_exit` :1278 → `block_current(Inactive)` :1280; no SYS_TCB_KILL exists — kill = DELETE; init's parked-thread model verified via `park`/`resume` readers | **findings-filed** (A-SCH-1-1, A-SCH-1-3) — lock-order totality, staged-migration release edge, fastpath gates, arm-refusal fail-closed, idle-can't-migrate verified conformant |

## B. Surface dispositions

### B.1 — `dying` totality + pending-exit triples: **findings-filed** (A-SCH-1-2) — the committed-flag discipline is complete

Every `.dying =` write and every reader was enumerated. Write sites:
`delete_thread` mark :3440, the three committed-flag restores
:3503/:3513/:3523 (`was_dying || pending_exit_committed(thread_idx)` —
the i-rev-2 discipline verified intact), and
`mark_dying_commit_pending_exit` :3846. Readers: push gates
(`endpoint.rs:87`/`339`, `notification.rs:41`), pop head-skips
(`endpoint.rs:254`/`407`, `notification.rs:72`), `bind_thread` reverify
(`syscall/mod.rs:1526`), delete preflight/prefetches, reaper sweep
:4043, `unbind_all_tcb_objects_bound_to`, `pending_exit_committed` —
all conformant. The `PENDING_EXIT_VSPACES` triples: every record is
consumed by the reaper or released by delete/failed-exit paths —
`release_pending_exit` fires at :1264 (destroy_cspace fail), :3581
(delete), :3917 (reap consume); record-without-consume is impossible
by construction *except* the consume-then-refused-delete arm filed
as F-SCH-1-4. The reaper sweep's tid-class reach is `dying &&
Inactive && record present` — only PROCESS_EXIT threads land there
(DELETE does not record) — verified; the progress guarantee is "any
later `clear_last_switched_out` on any cpu" — which every syscall
entry and every switch runs — bounded but real (a fully quiescent
system stalls the sweep; named in §G).

### B.2 — run-queue discipline: **findings-filed** (F-SCH-1-1)

Push-side dedup (`remove_from_ready_queues_inner` first at :1014),
pick-time lazy prune of non-runnable heads (:1838), steal-side
validity (`Ready && !is_migrating && affinity` :4255), and idle
fallback (:1842) are all sound. The defect is the fixup level:
`remove_from_ready_queues_inner`'s non-PI arm derives
`queue = &mut q.ready[entry.tcb.priority]` (:1591) from the LIVE
field while the thread's links still point into the level it was
inserted at — and `set_thread_priority` mutates that field BEFORE
the remove (:2833 → :2845). Head/tail members' fixups land on the
wrong level permanently (links-splice still works for interior
members; the orphan class needs a head or tail). PI builds are immune
(recorded `ready_pri` :1576 — the C2-D4 comment :1565-1568 says the
non-PI arm is "byte-for-byte the pre-gate code"). `default = []` in
`kernel/Cargo.toml` — the shipped build is the non-PI arm.

### B.3 — rendezvous pairing + wait-queue discipline: **findings-filed** (F-SCH-1-2, A-SCH-1-3)

Pairing: SEND→pop_recv / RECV→pop_send / CALL→pop_recv+reply-link /
REPLY→`reply_owed.take()`+revalidation — all conformant where links
are honest. Orphaned queue on receiver death: `delete_thread`
unconditionally calls `remove_thread_from_ipc_queues` (:3446, :3474)
BEFORE the refusal gates — a refused delete still clears the wait
links (no stale-link arm on that path; verified). The defect class
is upstream: the timeout purge can be *lost* (`ipc_timeouts` 8-collect
cap :2302-2304; deferred-purge-full drop :2189-2195; CORE_QUEUES-busy
drop :2195-2197), and a lost-purge waiter keeps intrusive links into
its old queue — `take_ipc_timeout` never clears `prev_blocked`/
`next_blocked` (:2569-2576). Re-block overwrites them (`push_send`/
`push_recv`/`push_wait` write fresh links), truncating the old queue's
walk (orphans wedge until their own timeouts or a destroy that can't
reach them), while the stale node itself remains pop-able — pops skip
only `is_dying` heads, and every revalidation gate
(`commit_pending_ipc` :2629-2633, T4c at `syscall/mod.rs:307-312`/
:507-511, `commit_reply_link` :2650-2654, fastpath `pop_recv_
already_locked` :486+) checks generation+state+timeout but never
*which object the thread blocked on* → the stale node passes on any
same-state re-block → cross-endpoint delivery + merged queues. The
design comments claim "pop-time revalidation already rejects stale
waiters" (:2168-2169, :2195-2197) — true only while the waiter stays
timed-out or state-mismatched; false for the re-block case.

### B.4 — object lifecycle + caps: **findings-filed** (A-SCH-1-3) — destroy sweep, narrowing, badge, deposit atomicity all hold

Endpoint/notification destroy drains both queues with
`wake_with_object_destroyed` (:8724-8731/:8735-8738) — blocked peers
get the typed `SYS_ERR_OBJECT_DESTROYED`, never a wedge *while their
links are honest*. `SYS_WAIT` resolves `Notification + READ` :2143 and
`SYS_SIGNAL` `Notification + WRITE` :2108 — m-REV-3-1 narrowing
verified verbatim, and `narrow_reply_caps` mints `Endpoint |
Notification → ∩{WRITE}` (helpers.rs:478-482) so a reply-deposited
door can never satisfy the READ/GRANT gates. Badge: `msg.badge =
endpoint_cap.badge` — the kernel stamps the *cap's* badge; user input
never reaches the field (SYS_SEND :248, fastpath :523, pending replay
:3162). Cap transfer is derive-not-move: `resolve_ipc_send_caps`
clones into the message (:1699) and `deposit_ipc_caps_transactional`
installs CDT children — sender slots untouched; the deposit is
validate-all-then-commit with CDT-revoke rollback (:7003-7075) and
all-or-nothing binding propagation (:7083-7104) — a mid-transfer
failure cannot partial-install (NF-C1-1 verified). The missing-IPC-
capability arm post-narrowing is the loud `Err` at :6928 — fail-
closed (F-CAP-1-3 verified).

### B.5 — interaction edges: **findings-filed** (F-SCH-1-4, A-SCH-1-1)

`SYS_TCB_SUSPEND` unlinks the target from every wait queue first
(:1639), then marks Suspended — a suspended waiter can never be
delivered-into nor re-paired while suspended (contains-scan finds
nothing; generation revalidation would fail the pop anyway). The
residual is the resume return value (A-SCH-1-1). `switch_out_pending`
blocking delete is honored at all three refusal gates with the
committed-flag restore. No new deadlock class vs the recorded
THREADS→PENDING nest: the only PENDING-acquiring paths while holding
THREADS are `mark_dying_commit_pending_exit` (:3843) and the three
`pending_exit_committed` reads inside `delete_thread`'s THREADS hold
— both follow the recorded nest direction; no inverse edge exists
(`record/release/reap` all take PENDING unlocked-from-THREADS —
reap's `delete_thread` call at :3932 runs after the record lock is
dropped). SMP wake/migration edges verified (staged publish post-save,
rollback, idle-can't-migrate, steal validity).

## Findings

#### F-SCH-1-1 — `set_thread_priority` mutates `tcb.priority` before `remove_from_ready_queues_inner`, and the remove's non-PI arm derives its head/tail-fixup level from that live field: a reprioritized head/tail member leaves a dangling head/tail entry at its OLD level; a thread pushed there next chains off the detached node, and once the stale node is picked (while legitimately Ready at its new level — pops and revalidations never check which queue the links belong to) its cleared `next_ready` orphans everything behind it — the entire vacated priority level wedges permanently: every member pushed at that level is runnable-but-never-scheduled (major — the commission's own named class; deterministic, single-CPU, no race needed beyond one yield)

- **surface:** `kernel/src/sched/scheduler.rs` —
  `remove_from_ready_queues_inner` :1564; non-PI arm :1579-1588:
  `entry.tcb.priority as usize` consulted for `let queue =
  &mut q.ready[pri]` (:1591); fixups `if queue.head ==
  Some(thread_idx) { queue.head = next; }` / `queue.tail = prev`
  (:1594-1602) then the links-splice (:1604-1614); `push_ready_back_inner`
  :1013 (dedup-first :1014, tail-append via `queue.tail` :1024-1051);
  `pick_next_inner` :1819 (head walk :1821-1822, runnable → remove +
  return :1834-1837, prune → `curr = next` :1838-1839);
  `set_thread_priority` :2809 — `entry.tcb.priority = new_priority`
  at :2833, `was_ready` arm `remove_from_ready_queues_inner(&mut q,
  thread_idx)` :2845, `push_ready_back_inner(&mut q, new_priority …)`
  :2846.
- **stream:** `SYS_TCB_SET_PRIORITY` (syscall/mod.rs — `decode_priority`
  u8 bound + `bound_tcb_thread_idx` + `ensure_tcb_target_isolation`,
  then `scheduler::set_thread_priority`) — a Ready thread's base
  priority changed while it sits queued.
- **reach:** deterministic. Setup on one core (the default topology —
  `assigned_cpu = 0` for every spawned thread, tcb.rs:482 /
  scheduler.rs:1700,:1756): T Ready and sole member (head=tail) of
  level P; `SYS_TCB_SET_PRIORITY(T, Q≠P)` → :2833 mutates priority,
  :2845 remove consults `q.ready[Q]` — head/tail are `None` there →
  no fixup, `was_in_queue=false` → no `ready_count` decrement;
  :2846 push at Q. Residue: `q.ready[P].head == q.ready[P].tail ==
  Some(T)` stale, `ready_count` over-counted by 1. Push W at P →
  tail-append writes `T.next_ready = Some(W)`, `W.prev_ready = T`.
  Any pick: scan hits P → T runnable (legitimately Ready at Q) →
  `remove_from_ready_queues_inner` consults Q → T unlinked at Q
  correctly — but T's `next_ready` is now `None` while `W.prev_ready`
  still names T. `q.ready[P].head` remains `Some(T)` forever (the
  fixup only ever ran at Q; the prune path re-derives the same Q
  level every visit). Every later pick at P walks head→T→`next=None`
  → level ends → W unreachable forever; every later push at P
  tail-appends through the orphaned tail chain → also unreachable.
  `ready_count` never returns to truth (ghost count) — the
  `ready_count > 0` reschedule gates fire spuriously forever.
- **bound analysis:** interior (non-head/tail) members splice
  correctly via `prev`/`next` links regardless of the consulted level
  — the defect needs the reprioritized member to be a head or a tail
  of its level (sole member trivially satisfies both). The orphan is
  permanent: nothing in the tree ever clears a stale `head`/`tail`
  entry except a fixup at the *correct* level, which this call shape
  never reaches. PI builds are immune by the recorded `ready_pri`
  (:1576) — the shipped `default = []` build is not.
- **severity + trigger sketch:** major — a whole priority level on a
  core silently wedges; the trigger is `SYS_TCB_SET_PRIORITY` on a
  queued head/tail thread (a one-ELF init-side reproducer: TCB_CREATE
  A + B, suspend-to-queue A, reprio A, push B at the vacated level,
  yield-loop — B never runs). TCG-exercisable (no SMP, no timing).
  Host-model repro in the pin file: the same consult-then-splice
  sequence replayed on a mirror ReadyQueue shows `head` never
  advancing past the cleared node.
- **owner suggestion:** make the remove consult the level the thread
  was inserted at — record `ready_pri` unconditionally (drop its
  `#[cfg(feature = "pi-inheritance")]` gate and write it in both push
  arms, which already exist at :1033-1047), then derive `pri` from it
  in the non-PI arm exactly like the PI arm does; or remove-before-
  mutate in `set_thread_priority` (read old pri → remove → write →
  push). Audit lane does not fix.

#### F-SCH-1-2 — an IPC timeout's queue purge can be lost (8-entry `ipc_timeouts` collect cap, 16-entry deferred-purge overflow, CORE_QUEUES-busy drop), and a lost-purge waiter keeps intrusive `prev_blocked`/`next_blocked` links into its old wait queue (`take_ipc_timeout` never clears them): on its next block the links are overwritten, truncating the old queue's walk — everything behind the stale node is orphaned — while the stale node itself stays pop-able and passes every revalidation (generation + state + timeout — none check *which object* the wait lives on): cross-endpoint misdelivery, merged queues, orphaned waiters, and a destroy drain that stops at the truncation (major — rendezvous integrity + permanent-wedge class; the design comment's "pop-time revalidation rejects stale waiters" is false for the re-block arm)

- **surface:** `kernel/src/sched/scheduler.rs` —
  `drain_expired_timer_events` :2261 marks every armed+expired
  BlockedOnSend/Receive waiter (`ipc_timed_out = true`,
  `ipc_deadline = 0`, `state = Ready`, `push_ready_back_inner`
  :2307) but only collects `if is_ipc_timeout && *ipc_timeout_count <
  8` :2302-2304 into `ipc_timeouts: [usize; 8]` :2116; the purge loop
  :2171-2198 (`CAP_SPACE.try_lock` gate :2186 → on busy
  `deferred_ipc_purge` at :2188-2192 → `dlen <
  MAX_DEFERRED_IPC_PURGE(16)` else **drop** :2193-2195;
  CORE_QUEUES `try_lock` fail → entry lost :2195-2197);
  `take_ipc_timeout` :2559 — clears `ipc_timed_out`/`ipc_deadline`/
  `pending_ipc`/`reply_thread`/`pending_send_error`/
  `ipc_object_destroyed` — no `prev_blocked`/`next_blocked` write;
  `commit_pending_ipc` :2621 gate `generation == generation &&
  state == expected_state && !ipc_timed_out` :2629-2633;
  `commit_reply_link` :2643 same shape :2650-2654.
  `kernel/src/ipc/endpoint.rs` — `push_send` :75/`push_recv` :327/
  `notification.rs` `push_wait` :29 (dying→refuse; else overwrite
  links); `pop_send` :221/`pop_recv` :373/`pop_wait` :65 — the skip
  is `is_dying` only (:252-254/:405-407/:72-75), the walk is
  `next_blocked` links; `remove_from_queue` :663 contains-walk from
  head — a truncated walk cannot find nodes behind the truncation.
  `kernel/src/cap/space.rs` — `remove_thread_from_ipc_queues` :7586
  scans every endpoint+notification via the same contains-walk.
  `kernel/src/syscall/mod.rs` — T4c revalidation `generation ==
  receiver.generation && state == BlockedOnReceive` :307-312 (SEND),
  :507-511 (RECV) — generation and state, never the endpoint.
- **stream:** per-core `q.timer_queue` → `drain_expired_timer_events`
  → `ipc_timeouts[8]` / `deferred_ipc_purge[16]` →
  `remove_thread_from_ipc_queues` (CAP_SPACE).
- **reach:** three independent loss arms. (a) ≥9 armed waiters on one
  core whose deadlines lapse in one drain — default topology has
  every thread on core 0 and `arm_ipc_timeout` callers can share a
  `local_ticks`-frozen deadline: waiters 9+ are marked+readied but
  never collected → never purged. (b) CAP_SPACE held at the purge
  moment (any in-flight cap verb; a caller descheduled inside a
  blocking IPC handler — the code's own comment names it :2183-2186)
  with the 16-deep deferred list already full → drop. (c)
  CORE_QUEUES busy on the defer re-lock → drop. After arm (a) or a
  lost deferral, W resumes → `take_ipc_timeout` → links intact → W
  calls SYS_RECV on endpoint F: `push_recv(F)` writes
  `W.prev_blocked = F.tail`/`W.next_blocked = None` — W was still
  mid-chain on E (`P.next_blocked = W`, `N.prev_blocked = W`): E's
  forward walk now ends at W (`next=None`) → **every waiter behind
  W on E is orphaned** (never popped, never delivered, never reached
  by `remove_thread_from_ipc_queues`' contains-scan, never woken by
  E's destroy drain — untimed waiters wedge forever). Meanwhile W is
  still mid-E-chain: a sender on E pops W when it reaches head →
  T4c: `generation` matches (same TCB), `state == BlockedOnReceive`
  matches (W is blocked — on F), `!ipc_timed_out` matches (consumed
  and cleared) → **`ipc_deposit_and_commit` succeeds — E's sender
  delivers E's message + derived caps to a thread blocked on F**;
  W's resume consumes `pending_ipc` and returns it as F's delivery;
  F's own chain is now truncated/merged the same way by the clear.
  Both queues corrupt from one lost purge.
- **bound analysis:** the loss arms are bounded but real — the
  correct floor ("pop-time revalidation") is only true while the
  waiter remains `ipc_timed_out` or in a different state class;
  nothing binds a wait to its object identity (no `blocked_on`
  handle on the TCB). Untimed waiters orphaned behind the truncation
  have no self-recovery (SYS_WAIT on notifications has no timeout
  arm at all — verified conformant-by-design at :2175); timed ones
  recover only when their own event drains — and their purge then
  hits the same arms.
- **severity + trigger sketch:** major — the rendezvous machine
  delivers a message across endpoints (authority + payload to the
  wrong waiter) and silently wedges untimed waiters. Reach needs 9
  coincident same-core expiries (trivial under the default
  single-core topology and shared frozen `local_ticks`) or one
  CAP_SPACE collision at a full backlog. TCG-exercisable in
  principle (9 armed recvers with equal deadlines on core 0; the
  CAP_SPACE-busy arm needs a slow cap verb racing a tick — less
  deterministic); host-model repro in the pin file replays the
  overwrite→truncate→pop sequence on a mirror queue.
- **owner suggestion:** bind the wait to its object — record the
  endpoint/notification handle on the waiter at block time
  (`tcb.blocked_on`) and revalidate it at pop/commit, or have
  `push_*` repair when the incoming links are non-None (splice out
  of the old chain first — symmetric with `push_ready_back_inner`'s
  dedup). The 8-collect cap can also be lifted structurally: the
  drain already walks every expired event — the purge could run in
  the same sweep (it currently can't because CAP_SPACE is the
  ratified outer lock). Audit lane does not fix.

#### F-SCH-1-3 — a delivery committed inside the drain window is invisible to the drain: `ipc_deposit_and_commit` can land `pending_ipc` + derived caps on a still-armed waiter after the drain's THREADS recheck but before `unblock_thread`, the drain then marks it `ipc_timed_out`, the resumed waiter consumes the timeout and `take_ipc_timeout` clears the committed `pending_ipc` — the sender was told the delivery succeeded, the receiver returns `SYS_ERR_IPC_TIMEOUT`, the message is dropped, and the derived caps stay installed in the receiver's CSpace with no receipt (minor — asymmetric rendezvous outcome; the window is one lock-handoff wide, wall-clock thin)

- **surface:** `kernel/src/sched/scheduler.rs` — the drain's mark
  :2289-2294 (state BlockedOnSend/Receive + `ipc_deadline ==
  evt_deadline` + `ipc_wait_seq == evt_wait_seq` →
  `ipc_timed_out`/`ipc_deadline = 0`/`state = Ready`); the commit's
  recheck :2629-2633 / `ipc_deposit_and_commit` cap/space.rs:7170-7181
  (same generation+state+`!ipc_timed_out` under CAP_SPACE→THREADS);
  `take_ipc_timeout` :2569-2576 clearing `pending_ipc` on the
  timeout consume; `unblock_thread` :2667 (no-op on an
  already-Ready peer).
- **stream:** `SYS_SEND`/`SYS_CALL`/`SYS_RECV` Delivered arm —
  `ep.pop_*` → `ipc_deposit_and_commit` (cap deposit + `pending_ipc`
  install in ONE CAP_SPACE→THREADS hold) → `unblock_thread` →
  sender returns 0. The drain runs on the waiter's cpu under
  CORE_QUEUES→THREADS.
- **reach:** the deadline event and the commit both consult the same
  THREADS mutex — winner is lock order, not wall clock: drain marks
  first → commit refuses `ipc_timed_out` (PeerGone — clean);
  commit lands first → the deposit is durable, `pending_ipc` set,
  `ipc_deadline` still armed (it is cleared only by the drain or the
  consume) → the drain sees state==BlockedOnReceive + deadline+seq
  match → marks the waiter anyway → `state = Ready` →
  `unblock_thread` no-ops → the resumed caller reads
  `ipc_timed_out()` first in every resume arm (SYS_SEND :431-436,
  SYS_RECV :673) → `take_ipc_timeout` clears the committed
  `pending_ipc` → returns `SYS_ERR_IPC_TIMEOUT`. The sender's
  syscall already returned 0 — delivered.
- **bound analysis:** the window is the commit-hold → drain-mark
  handoff — bounded by a timer IRQ landing between two THREADS lock
  acquisitions on the waiter's cpu; not fabricable without a lapsed
  deadline in that interval. The side-effects are bounded but real:
  the message itself is lost (the `pending_ipc` clear discards it),
  the `cap_slots` receipt is lost, and the derived caps installed by
  `deposit_ipc_caps_transactional` remain in the receiver's CSpace —
  authority deposited for a delivery the caller was told never
  happened (the sender keeps its originals — derive-not-move — so
  the leak is duplication into a receiver that has no record of it).
- **severity + trigger sketch:** minor — one lapsed deadline inside
  the commit→wake handoff produces the asymmetric outcome + residue;
  no wedge, no corruption, no crash. TCG leg would need a calibrated
  deadline racing a sender — named gap; source-order pin asserts the
  consume-side precedence (`take_ipc_timeout` clearing
  `pending_ipc`) that makes the arm possible.
- **owner suggestion:** order the consume: a committed `pending_ipc`
  should outrank the timeout flag at resume (take the pending first
  and only then the timeout), or revoke the deposited caps when the
  timeout consume clears a committed pending. Alternatively clear
  `ipc_deadline` inside `ipc_deposit_and_commit`'s commit — a
  committed waiter is no longer armed. Audit lane does not fix.

#### F-SCH-1-4 — `reap_exited_thread` consumes the `PENDING_EXIT_VSPACES` record before calling `delete_thread`, and ignores the delete's result: a refused delete (the three preflight gates — `switch_out_pending` on another cpu, `q.current`, `active_vcpu`) leaves the thread `dying && Inactive` with its record gone — the reaper's sweep is record-driven, so it can never retry: the slot, kernel stack, TCB bindings, and any unreclaimed provisioned stack leak permanently (minor — a real leak class; needs the remote-cpu sweep inside the post-switch `switch_out_pending` window or a vCPU-active exit)

- **surface:** `kernel/src/sched/scheduler.rs` — `reap_exited_thread`
  :3890 — finds the record :3893-3901, early-return on
  `vspace == 0` :3903-3905, `destroy_vspace` :3907, still-active →
  keep-record return :3909-3915, **consume record** :3917-3924,
  `let _ = delete_thread(thread_idx);` :3932; `delete_thread`'s
  refusals :3502 (`switch_out_pending.is_some() || q.current ==
  Some(thread_idx)`), :3512 (`active_vcpu`), :3520 (`state ==
  Running`), each restoring `was_dying ||
  pending_exit_committed(thread_idx)`; the sweep :4039-4065 —
  iterates `PENDING_EXIT_VSPACES` slots, not THREADS — gates on
  `dying && state == Inactive` + record present :4043-4052;
  `switch_out_pending` is set by `do_switch_inner` :2080 on the
  OUTGOING cpu and cleared by `clear_last_switched_out` :3994 on
  that same cpu's next switch/syscall entry.
- **stream:** `SYS_PROCESS_EXIT` records `(idx, vspace, committed)`
  → the thread goes `dying + Inactive` → the sweep runs inside any
  later `clear_last_switched_out` on ANY cpu → `reap_exited_thread`.
- **reach:** the exited thread switched out on cpu A → A's
  `do_switch_inner` set `switch_out_pending = Some(A)` — cleared
  only by A's next `clear_last_switched_out` (post-`switch_to`
  :4193, or A's next syscall entry :305 of arch fastpath). If cpu
  B's `clear_last_switched_out` sweep runs inside that window,
  `reap_exited_thread` destroys the vspace (the vspace is already
  deactivated by the exit path — not blocked on the still-active
  arm), consumes the record, then `delete_thread` refuses on
  `switch_out_pending` → restores `dying = true ||
  committed` (correct — the thread stays dying) → returns Err →
  ignored. Residue: `THREADS[idx]` populated, `dying && Inactive`,
  `switch_out_pending` eventually cleared by A — but the record is
  consumed → the sweep's scan never selects the thread again →
  permanent zombie: slot never freed, `bound_thread_idx` bindings
  never unbound (`unbind_all_tcb_objects_bound_to` :3589 never
  reached), kernel stack + any provisioned user stack never
  reclaimed — and `bound_tcb_thread_idx` still resolves the bound
  TCB object to a live slot (slot is `Some`) — the thread is
  killable/configurable dead-weight that liveness probes report
  by slot-shape.
- **bound analysis:** the window is the source cpu's post-switch
  tail (~µs) — a cross-cpu sweep must land inside it; the
  `active_vcpu` arm needs a vCPU-exited process (the exit runs
  outside any vCPU run — the marker is a syscall-scoped guard —
  so that arm is unreachable today; named). Record-without-consume
  is otherwise impossible: SYS_PROCESS_EXIT's own failure legs
  release (:1264) and `delete_thread` releases at :3581.
- **severity + trigger sketch:** minor — a permanent but bounded
  leak (one slot + bindings + stack per occurrence) needing an
  SMP-coincident sweep; TCG multi-APIC legs can stage it
  (two cores, one exiting + one switching in a loop — probabilistic);
  on-metal fire named.
- **owner suggestion:** delete-first, release-after — run
  `delete_thread` before consuming the record (a refusal then just
  retries next sweep; the vspace is already destroyed so ordering
  is safe), or make the sweep also select `dying && Inactive` TCBs
  without a record as a fallback reaper pass. Audit lane does not fix.

#### A-SCH-1-1 — a blocked IPC waiter that is suspended then resumed returns its own syscall number: the SYS_RECV/SYS_SEND blocked arms resume into `take_pending_ipc()` → `None` → `read_volatile(&frame.rax)` — `frame.rax` is the syscall word the thread entered with (e.g. `SYS_RECV`'s number), delivered to userspace as word0 with success shape; `suspend_thread` also leaves `ipc_deadline` armed (stale — rejected at drain by state+seq) and keeps `pending_ipc`/`reply_*` untouched (note — an untyped, success-shaped residual for a wait the suspend explicitly cancelled)

- **surface:** `kernel/src/syscall/mod.rs` — SYS_TCB_SUSPEND :1601 —
  `remove_thread_from_ipc_queues(target)` :1639 then
  `suspend_thread` :1641 (state→Suspended, `ipc_deadline` NOT
  cleared, :2857-2915); SYS_RESUME :1648+ → `resume_thread` :2917
  (Suspended→Ready+push); the resume-side of the blocked arms:
  SYS_RECV :671-686 — `take_pending_ipc()` → `None` →
  `return unsafe { core::ptr::read_volatile(&frame.rax) }` :684 —
  `frame.rax` still carries `SYS_RECV` (33-armed syscall number is
  in rax at entry; the blocked arm at :645 `block_current` never
  rewrites it); SYS_SEND's mirror arm :425-437 returns
  `pending_send_error` (None → `frame.rax` similarly). SYS_WAIT's
  arm :2175-2188 reads `ipc_object_destroyed` →
  `notification_bits` — a suspended-then-resumed WAIT returns the
  live bits word (a different residual shape, same class).
- **stream:** `SYS_TCB_SUSPEND`/`SYS_TCB_RESUME` on a peer thread
  blocked in SYS_SEND/SYS_RECV/SYS_CALL/SYS_WAIT.
- **reach:** deterministic — TCB_SUSPEND on a blocked peer
  (unlinked :1639 → Suspended), TCB_RESUME → the peer returns from
  its syscall with `frame.rax` = its syscall number (e.g.
  `SYS_RECV`=29 → the caller sees word0 = 29 as if a sender
  delivered it — no typed "cancelled" marker exists; the
  `pending_send_error` u64::MAX sentinel :587-590 is only armed by
  the cap-fail path, not by suspend). `ipc_deadline` left armed is
  benign (the drain's state+seq revalidation rejects it —
  `timer_event_live` :2410 class) and the next block re-arms —
  cosmetic.
- **bound analysis:** bounded to the return value's ambiguity — no
  memory or authority corruption; the suspended wait IS cancelled
  correctly on the queue side (:1639 sweep verified). The returned
  number is indistinguishable from a legitimately delivered word0 —
  a receiver that cannot tell "cancelled" from "delivered" will
  process the syscall number as payload.
- **severity + trigger sketch:** note — documented-or-nit class;
  seL4's suspend does not define the in-flight syscall's outcome,
  but this tree's own typed-error discipline (timeout/destroyed/
  PeerGone all typed) makes the untyped residual stand out.
  TCG-exercisable; host pin asserts the `read_volatile(&frame.rax)`
  fallback + the absent `ipc_deadline` clear.
- **owner suggestion:** a typed `SYS_ERR_IPC_CANCELLED` (or the
  `pending_send_error` sentinel, already the convention) armed by
  `suspend_thread` when it unlinks a waiter — matching the
  destroy/timeout consume shapes. Audit lane does not fix.

#### A-SCH-1-2 — `PENDING_EXIT_VSPACES`' free sentinel is `slot.0 == 0` — colliding with `THREADS` index 0, a valid thread index (the four per-core idle threads): a record for index 0 would alias an empty slot and be invisible to `release_pending_exit`, `pending_exit_committed`, and the reaper scan (note — unreachable today: `alloc_slot` only hands out ≥4 and idle threads never run userspace syscalls, so `record_pending_exit(0)` cannot fire; the load-bearing assumption is undocumented in the table's own comment)

- **surface:** `kernel/src/sched/scheduler.rs` —
  `PENDING_EXIT_VSPACES` :3799 `Mutex<[(usize, PhysAddr, bool);
  8]>`; `record_pending_exit` :3808 first-free-slot scan `slot.0
  == 0`; `release_pending_exit` :3824 clears `slot.0 ==
  thread_idx`; `pending_exit_committed` :3866 scans `slot.0 ==
  thread_idx && slot.2`; reaper :4039 same `slot.0 != 0` filter;
  `alloc_slot` :884 `for i in 4..MAX_THREADS`.
- **stream:** `SYS_PROCESS_EXIT` → `record_pending_exit`.
- **reach:** none today — `alloc_slot` never returns <4 and the
  occupied 0..3 are `Tcb::new(...)` idles that cannot syscall.
  The footgun is any future arm that lets a slot-0 thread record
  (an idle-thread exit path, or `alloc_slot` widened) — the table
  silently loses it.
- **bound analysis:** today the collision is unreachable; the
  sentinel's contract ("0 = empty") is stated nowhere on the
  static — the invariant lives only in `alloc_slot`'s `4..` start.
- **severity + trigger sketch:** note — latent shape, zero reach.
- **owner suggestion:** `usize::MAX` (or `Option<usize>`) as the
  sentinel + a comment on the static naming the alloc-slot
  invariant. Audit lane does not fix.

#### A-SCH-1-3 — a receiver or reply target caught `is_migrating` mid-delivery is re-queued at the tail (`ep.push_recv`/`ep.push_send`), silently losing its FIFO position — every migration-or-delivery race re-orders the queue behind whoever raced it (note — bounded unfairness; the requeue is the correct fail-safe vs delivery-into-migration, only the position loss is unpriced)

- **surface:** `kernel/src/syscall/mod.rs` — SYS_CALL migrating-
  receiver arm :3128-3136 (`ep.push_recv(rx_idx)` after the pop —
  tail position); SYS_REPLY_RECV migrating-target arm :3570-3576
  (`reply_owed` restored + server re-blocks); SYS_SEND's mirror
  arm :316-321 (migrating receiver → `push_recv` + sender blocks);
  `begin_remote_migration` :1099 gates `Ready`-only.
- **stream:** a `SYS_CALL`/`SYS_SEND` whose popped receiver is
  mid-migration (staged message published, `is_migrating` set at
  `begin_remote_migration` :1176+).
- **reach:** a receiver that begins migrating while queued loses
  its head position on the next send — it re-queues behind every
  later arrival. Bounded: at most one position-loss per
  migration event; the wait itself is still served.
- **bound analysis:** the requeue is mandatory (a migrating TCB
  cannot be delivered-into — its queue ownership is in flight);
  the FIFO loss is the unpriced edge — no starvation bound beyond
  "one lost place per migrate".
- **severity + trigger sketch:** note — fairness wart; SMP-only
  reach (migrations need a remote cpu).
- **owner suggestion:** splice the migrating waiter back at its
  old position (the queue is FIFO-linked — an insert-before-next
  is a two-link write), or record the position loss as accepted
  behavior in the migration gate's comment. Audit lane does not fix.

## C. Coverage matrix (surface × bound class — the sched/IPC surface)

| surface | lifecycle/leak | ordering/fairness | race/class | silence/honesty |
|---|---|---|---|---|
| ready queues (push/remove/pick/set-pri) | dedup-first push holds | **stale head/tail at vacated level — F-SCH-1-1** | prune path re-derives level correctly for interior members | ghost `ready_count` drift silent — F-SCH-1-1 side arm |
| `dying` + THREADS slot lifecycle | **zombie on consume-before-delete — F-SCH-1-4** | restores consult committed flag everywhere (conformant) | switch_out_pending cross-cpu window named | none |
| `PENDING_EXIT_VSPACES` | record always consumed or released (conformant) | sentinel `slot.0==0` collision — A-SCH-1-2 | THREADS→PENDING nest only (no inverse — conformant) | none |
| endpoint/notification wait queues | destroy drain sweeps + typed error (conformant) | **lost purge → stale links → truncation — F-SCH-1-2** | stale node passes identity-free revalidation — F-SCH-1-2 | migrating requeue position loss — A-SCH-1-3 |
| IPC timeout machinery | wait_seq+deadline tagging (conformant) | collect cap 8 + defer 16 + two try_lock drops — F-SCH-1-2 | commit-vs-drain ordering window — F-SCH-1-3 | dropped purge entries are silent (no counter/print) — F-SCH-1-2 |
| reply/call pairing | `reply_owed.take()` consume (conformant) | T4c.3 `reply_thread == server` revalidation (conformant) | migrating reply-target restores owed link (conformant) | suspended-resume untyped `frame.rax` — A-SCH-1-1 |
| cap transfer | derive-not-move + all-or-nothing deposit (conformant) | missing-cap arm loud post-narrowing (conformant) | commit-time gen-exact revalidation (conformant) | none |
| notification paths | bits-before-wake (conformant) | no timeout arm — unbounded by design (conformant, named) | signal_and_consume atomic under CAP_SPACE (conformant) | none |
| migration/SMP | staged publish post-save + rollback (conformant) | idle-can't-migrate + steal validity (conformant) | remote-deadline cross-cpu IPC arm documented residual | IPI-per-wake noise only |
| suspend/resume | unlink-before-suspend (conformant) | suspended wait truly cancelled queue-side (conformant) | resume returns `frame.rax` — A-SCH-1-1 | stale `ipc_deadline` left armed (cosmetic) |

## D. Reproduction notes

- **F-SCH-1-1 (host model + source):** the pin file replays the
  exact sequence on a mirror intrusive ready-queue — sole member at
  level P, reprio consult at Q (the mutated field), stale head
  residue, push W at P tail-appending to the detached node, pick
  clearing the stale node's `next_ready` — the orphaned member is
  unreachable while `head` stays pinned at the stale node. The
  defect is a consult-order, not a timing window: TCG needs only
  `SYS_TCB_SET_PRIORITY` on a queued head/tail thread + one queued
  successor + a yield — deterministic single-CPU.
- **F-SCH-1-2 (host model + source):** the pin asserts all three
  loss arms verbatim (`*ipc_timeout_count < 8`, `dlen <
  MAX_DEFERRED_IPC_PURGE` else drop, CORE_QUEUES try_lock else
  loss) plus `take_ipc_timeout`'s no-link-clear shape and the
  identity-free revalidation gate (`generation && state &&
  !ipc_timed_out` — no object field); a mirror wait-queue replay
  shows the overwrite-truncate-orphan sequence and the
  stale-node-pop pass. TCG reach: 9 armed same-deadline receivers
  on core 0 (the default topology) → the 9th's purge is never
  collected; then a re-block + a foreign send — named gap (needs
  the multi-ELF harness).
- **F-SCH-1-3 (source):** the ordering is lock-handoff decidable —
  the pin asserts `take_ipc_timeout` clears `pending_ipc` (the
  consume-side precedence that makes the asymmetric outcome) and
  the drain's armed-state match shape. TCG leg would need a
  deadline lapsed inside commit→wake — probabilistic; named gap.
- **F-SCH-1-4 (source):** consume-then-delete + ignored result +
  record-driven sweep — all pinned verbatim at anchor; the SMP
  window itself is not forceable in a single-core TCG leg.
- **A-SCH-1-1..3 (source pins):** anchors asserted at content
  search; note class — no reproduction needed.
- No hardware required for any filed claim: the majors are
  consult-order and link-shape, provable at source + host model.

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-SCH-1-1 | **major** | reprio consults live `tcb.priority` for the head/tail fixup → stale head/tail at the old level → pushed members orphan behind a node whose `next_ready` gets cleared → the whole level wedges permanently (runnable-but-never-scheduled) |
| F-SCH-1-2 | **major** | lost IPC-timeout purges leave stale intrusive wait links → re-block truncates the old queue + the stale node passes identity-free revalidation → cross-endpoint delivery, merged queues, orphaned waiters, truncated destroy drains |
| F-SCH-1-3 | minor | commit lands `pending_ipc`+caps before the drain marks → timeout consume clears the committed pending: sender got success, receiver gets `SYS_ERR_IPC_TIMEOUT`, derived caps stay installed unreceipted |
| F-SCH-1-4 | minor | `reap_exited_thread` consumes the pending-exit record before `delete_thread` and ignores its refusal → dying+Inactive zombie the record-driven sweep can never retry (slot+bindings+stack leak) |
| A-SCH-1-1 | note | suspended-blocked-IPC resume returns `frame.rax` = the syscall number as word0 — untyped success-shape for a cancelled wait |
| A-SCH-1-2 | note | `PENDING_EXIT_VSPACES` `slot.0==0` sentinel collides with valid index 0 — latent, unreachable today (slots ≥4, idles can't syscall) |
| A-SCH-1-3 | note | `is_migrating` receiver/reply-target re-queued at tail — unpriced FIFO position loss per migration |

## F. Context register (documented, sanctioned, bounded — not findings)

- **Default build is non-PI** (`kernel/Cargo.toml` `default = []`:
  `pi-inheritance`, `pi-inheritance-order`, `r01b-runtime-ipc` all
  off) — the FIFO pop paths and the `entry.tcb.priority` consult
  are the shipped code; PI commentary in the report is for contrast
  only.
- **One thread = at most one wait queue** — `prev_blocked`/
  `next_blocked` are shared across endpoints and notifications; the
  discipline is enforced by the block paths (a thread can only be
  in one state), NOT by the links — F-SCH-1-2 is exactly the arm
  where that invariant is lost.
- **Lock order CAP_SPACE → CORE_QUEUES → THREADS → PENDING_EXIT_
  VSPACES** is ratified; every nested acquisition observed
  (`ipc_deposit_and_commit`, `mark_dying_commit_pending_exit`,
  delete's `pending_exit_committed` reads) follows the recorded
  direction; `timer_tick` never takes CAP_SPACE under a queue lock
  (the purge runs post-lock — F-SCH-1-2 is the cost of that law).
- **Every syscall entry runs the reaper sweep** (`clear_last_
  switched_out` inside `try_fastpath_lookup`,
  arch/x86_64/syscall.rs:305) — the pending-exit machinery makes
  progress on any syscall or switch anywhere; only a fully
  quiescent system stalls it (§G).
- **`assigned_cpu = 0` default** (tcb.rs:482, scheduler.rs:1700,
  :1756) — threads share core 0's queue until an affinity request;
  the ≥9-coincident-expiry reach in F-SCH-1-2 assumes the default
  topology.
- **`SYS_WAIT` has no timeout arm** — notification waits are
  unbounded by design (no `arm_ipc_timeout` call at :2175); the
  narrowing (Notification+READ) is the m-REV-3-1 fix verified.
- **`SYS_TCB_SUSPEND` unlinks before suspending** (:1639 — the
  suspend cancels the wait queue-side, by design); A-SCH-1-1 files
  the untyped resume value, not the cancel.
- **reply `is_syscall` is read from the live peer frame** inside
  the combined hold (:559-565/:3755-3762) — the 28-rev F-1
  commission note holds: pairing consults `pending.is_call` at
  deposit-time for the pending path and the live frame for the
  chained path, both under the peer lock.
- **Delete-refusal restores** (`was_dying ||
  pending_exit_committed`) at all three gates — i-rev-2 verified
  intact; the dying write-census found no committed-flag site
  missed.

## G. Gaps (named honestly)

- **No TCG leg exercises either major on-metal** — F-SCH-1-1 is
  host-modeled + source-pinned (a TCG leg needs only the 3-thread
  reprio+yield dance but no such harness exists in-tree);
  F-SCH-1-2's 9-coincident-expiry arm needs a multi-ELF waiters
  harness; the CAP_SPACE-busy arm is probabilistic.
- **F-SCH-1-3's commit→drain handoff is one IRQ wide** — provable
  only by source ordering; a deterministic on-metal fire is not
  scheduled.
- **F-SCH-1-4's SMP window is cross-cpu** — the sweep must land
  between the source's `switch_out_pending` set and clear;
  single-core TCG cannot stage it.
- **Idle threads and the parked-init model were read, not booted**
  — the `park`/`resume` state machine and `init`'s parked threads
  were verified at the state-machine level (readers + writers
  enumerated); no runtime evidence.
- **`sched/placement.rs` migration-letter internals** were audited
  at the edges the scheduler consumes (`begin_remote_migration`,
  `drain_push_mailbox`, `remote_dispatch`, staged publish/rollback)
  — the placement policy evaluator itself (load balance heuristics)
  was walked for lock-shape only.
- **vCPU `active_vcpu` delete-refusal arm** — the marker is
  syscall-scoped; the F-SCH-1-4 arm naming it is unreachable
  today (exit cannot run inside a vCPU run) — named, not filed.

## H. Recommendations (corrective lane shapes)

- **F-SCH-1-1 → consult the recorded insert level:** promote
  `ready_pri` out of the `pi-inheritance` cfg gate (both push arms
  already write it at :1033-1047) and derive `pri` from it in the
  non-PI arm — or reorder `set_thread_priority` to remove-then-
  mutate. A `#[cfg(test)]` self-test asserting head/tail totality
  after a reprio is cheap.
- **F-SCH-1-2 → bind the wait to its object:** add
  `tcb.blocked_on: Option<ObjectHandle>` (or the queue's own id)
  written at `push_*` and checked at pop/commit — makes the
  revalidation floor actually reject a stale node; or have
  `push_*` splice-out stale links first (the ready-queue dedup
  precedent). Independently: clear `prev_blocked`/`next_blocked`
  in `take_ipc_timeout` as a defensive floor, and make the
  8-collect cap/16-defer bound visible (a dropped-purge counter)
  — the loss is currently silent.
- **F-SCH-1-3 → pending-before-timeout consume order,** or clear
  `ipc_deadline` inside the commit so a delivered waiter is no
  longer armed; optionally revoke derived caps on the timeout-
  consume-with-pending arm.
- **F-SCH-1-4 → delete-before-consume** in `reap_exited_thread`
  (vspace already destroyed — a refusal then just retries), or a
  TCB-side fallback scan for `dying && Inactive` without a record.
- **A-SCH-1-1 → a typed cancel** (`SYS_ERR_IPC_CANCELLED` or the
  `pending_send_error` sentinel armed at suspend).
- **A-SCH-1-2 → `usize::MAX` sentinel** + the alloc-slot
  invariant documented on the static.
- **A-SCH-1-3 → re-insert at the old position** (prev/next links
  are available at pop time) or document the accepted loss.
- **Process:** the reaper's progress depends on
  `clear_last_switched_out` firing — worth a comment on the
  sweep function naming the "any syscall/switch anywhere" bound.

## I. Verdict

**`findings-filed` — `0c/2M/2m/3n`.** The sched/IPC heart's
hardened layers hold: the `dying` totality is complete (every
write site enumerated; the committed-flag restores verified at all
three refusal gates — no site missed the discipline), the destroy
drain sweeps blocked waiters with a typed error, cap transfer is
derive-not-move with all-or-nothing deposit + CDT rollback, badges
are kernel-stamped, the m-REV-3-1 notification narrowing is
verbatim, the commit-window revalidation (generation+state+
timeout, CAP_SPACE→THREADS single hold) is real, the wait_seq+
deadline timer tagging is sound, and staged-migration publish is
correctly post-save. The two majors are discipline gaps the
hardening itself left open: the reprioritize path consults a field
it just mutated (the PI arm already had the recorded answer — the
non-PI arm is "byte-for-byte the pre-gate code"), and the timeout
purge's bounded buffers make a lost purge possible while every
revalidation gate refuses to know *which object* a waiter was
blocked on. The minors are an asymmetric commit/timeout ordering
and a consume-before-delete in the reaper; the notes are an
untyped suspend-resume return, a sentinel collision, and an
unpriced FIFO loss. TCG-only evidence, never hardware — the
on-metal fires for the racy arms are named gaps.

*Audit lane `audit/sched-1` @ `6f090b65` — findings + pins filed;
the architect disposes. This lane is read-only on source: report,
pins, ledger row, README tally, sidecar.*
