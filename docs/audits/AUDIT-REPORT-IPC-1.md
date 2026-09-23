# AUDIT-REPORT-IPC-1 — the sixteenth external audit (IPC endpoint/queue/deliver machinery)

**Engagement:** lane `audit-ipc-1` — the external adversarial audit
cycle over the IPC delivery heart: `kernel/src/ipc/` (the endpoint
state machine — SEND/CALL/RECV/REPLY_RECV arm coverage, pending
installs, park/cancel semantics, the badge minting provenance site,
the cap-carrier deposit) — plus the adjacent machinery the IPC
contract crosses: `kernel/src/arch/x86_64/syscall.rs`
(`try_fastpath_lookup`, the parallel CALL/REPLY_RECV delivery
implementation invoked from the naked `syscall_entry`),
`kernel/src/sched/scheduler.rs` (the wake-flag consume trio,
`block_current`/`suspend_thread`/`resume_thread`, the timeout
arm/drain/purge chain, `fault_reply_thread`, `delete_thread`),
`kernel/src/arch/x86_64/interrupts.rs` (`handle_user_fault` /
`park_faulted` — the fault-forward IPC leg), `kernel/src/cap/space.rs`
(`ipc_deposit_and_commit`/`ipc_reply_deposit_and_commit`,
`deposit_ipc_caps_leg`, `reply_leg_delivered_cap`,
`remove_thread_from_ipc_queues`, `purge_ipc_waiter`, the destroy
drain), `kernel/src/syscall/mod.rs` (the four IPC doors + SYS_WAIT/
SYS_SIGNAL/SYS_TCB_SUSPEND gates), and `libveridian/src/syscalls.rs`
(the user-facing register contract the deliveries land in).
Commissioned by the architect under the prior cycles' conventions
(replicated verbatim: anchors re-derived, findings filed with
file:line + reproduction shape, zero fabricated severities,
CONFORMANT never claimed without evidence). The IPC core was never
audited as a surface — audit-sched-1 skimmed its queue discipline;
the deliver legs, the fastpath's parallel delivery implementation,
the reply-chain pairing, and the consume asymmetries here are new.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`,
branch `audit/ipc-1` at `da02cc07`. All file:line cites re-derived by
content search — the pin file
(`kernel/tests/r01a-host/src/r_ipc_audit1.rs`) re-derives each
load-bearing anchor at whatever HEAD it runs on.

**Adversary:** a user thread controlling syscall timing and cap
presentation — SYS_TCB_SUSPEND/RESUME on a peer mid-IPC, coincident
deadlines, a destroyed endpoint with queued waiters, cap-carrier
replies through both the slowpath and the arch fastpath, a fault
forward to a not-yet-waiting handler, and a stale `reply_owed`/
`reply_thread` pair leaking across unrelated waits.

**Method:** source-level re-derivation of every anchor at `da02cc07`;
mechanical leg census (every pop → revalidate → deposit → commit →
unblock → consume chain, on both the slowpath doors and the arch
fastpath); evasion hunt — for every prior corrective that touched
this surface (cap-r1-corr narrowing, sch-corr/sch-r1-corr identity
binding, a-ulib-corr badge provenance) enumerate the legs it was
required to land in and check each. No TCG leg for the racy arms —
on-metal fires named as gaps (prior-cycle convention).

---

## A. Surfaces table (anchors re-derived at `da02cc07`)

| # | Commissioned surface | Real anchors | Disposition |
|---|---|---|---|
| 1 | endpoint state machine — `kernel/src/ipc/endpoint.rs` | `send` :1128 (deliver `badge = param` :1133 / queue: `ipc_message`+`ipc_badge`+**`state = BlockedOnSend` at :1144 while still running** + `push_send` :1146); `receive` :1155 (`state = BlockedOnReceive` :1174 + `push_recv` :1176); `prepare_waiter` :98-117 (dying→refuse, binds `blocked_on = Endpoint(self_handle)`, `ipc_block_seq += 1`, **clears `ipc_wait_cancelled` at :117 — but never `reply_thread`/`pending_ipc`**); `push_send`/`push_recv`+`_front` :199-619 — all refuse `dying`, all cursor/scan paths `cursor_bound_here`/`last|first_bound_from_head` (:134-197); `pop_send` :401 / `pop_recv` :621 / `pop_wait` (`notification.rs`:153) — `!bound_here` sheds head cursor and continues, `is_dying` unlinks+skips; **`pop_*` head-advance writes `next.prev_blocked = None` UNGATED (:503-511, :726-734, already_locked :934-938/:832-836, notification :186-194) — the one mutation site the sch-r1-corr neighbor-gate missed** (contrast `unlink_ordered_already_locked` :384-387 and `remove_from_queue` :1013-1018 — both gate on the neighbor's own `blocked_on`); `remove_thread` :1029 (blocked_on gate + membership walk); `select_max_effective` :302 (skips dying + non-bound, try_lock only); `take_last_delivered`/`take_last_received` :1118/:1124; `blocked_send_recv_lengths` :1109 | **findings-filed** (F-IPC-1-1, F-IPC-1-9) — arm coverage complete (send→pop_recv, recv→pop_send), wake-ordering one-wake-per-pop holds on designed paths; dying-totality + identity binding verified |
| 2 | cap-carrier deposit — `cap/space.rs` | `deposit_ipc_caps_leg` :6996 (shared Send/Reply leg: `Null`→`Authority`→device-binding→`GRANT`(:7077)→`SharedFrame`→`Frame`-cross-root-`REVOKE`(:7083-7089)→live-object(:7094) gates on the RESIDENT cap, then `Reply` leg narrows via `reply_leg_delivered_cap` :7104-7108 inside the same pre-commit pass — `Send` leg deposits verbatim); `reply_leg_delivered_cap` :6950 (`Endpoint`/`Notification` → `mint(∩{WRITE}, badge)` :6953, others verbatim — cap-r1-corr resident-vs-delivered ordering intact); `ipc_deposit_commit_leg` :7340 (gen+`expected_state`+`!ipc_timed_out` revalidation :7364-7371 under CAP_SPACE→THREADS hold BEFORE `plan`, `ipc_deadline = 0` at :7394 disarms the wait at commit); `deposit_ipc_caps_transactional` :6967 / `deposit_ipc_caps_reply_transactional` :6987; failed deposit legs return `Err` before any slot write (`delivered[]` staged never installed); commit-err arms `push_recv_front`/`push_send_front` restore the popped peer (:381-384, :3383-3385, :3999-4001, :4120-4122) | **findings-filed** (F-IPC-1-4 — the fastpath chained arm never deposits the next client's caps at all; the deposit leg itself verified conformant) — resident-gate-before-narrow ordering, all-or-nothing commit, generation-exact revalidation verified |
| 3 | badge + provenance | send-door mint: `ep.send(sender, msg, endpoint_cap.badge)` :270 (SEND) — sender's WRITE-cap badge → `ipc_badge` :1143 / `delivered_msg.badge` :1133; CALL pending stamp `delivered.badge = endpoint_cap.badge` :3357; reply consume arms write `frame.rdi = pending.message.badge` :4187/:4404/:4610, `frame.rdi = message.badge` :4341/:4549, chained `frame.rdi = next_msg.badge` :4079 (`badge: tcb.ipc_badge` :4027), CALL fastarm `rx_frame.rdi = endpoint_cap.badge` :3497 — **every slowpath arm delivers the sender's committed badge (a-ulib-corr verified)**; **arch fastpath chained arm `target_rdi = endpoint_cap.badge` :926 = the SERVER's own READ-cap badge — the one leg the fix never reached** (contrast :539 — caller's cap, correct); `write_recv_output` reads `message.badge` into the struct (helpers.rs:352) — honest on every arm; libveridian `ipc_reply_recv` `inout("rdi") endpoint => badge` (syscalls.rs:288→:304) — user-visible; `ipc_call` zeroes badge/sender_tid (:210-211) | **findings-filed** (F-IPC-1-3) — all six slowpath consume legs verified; the fastpath chained leg diverges |
| 4 | cancel/park/fault legs | `suspend_thread` sched:2985 (`BlockedOn*→Suspended` arm :3016-3032: arms `ipc_wait_cancelled` iff `pending_ipc.is_none() && reply_thread.is_none()` :3028 — **never unlinks**); `resume_thread` :3059 (`Suspended→Ready` + `push_ready_back_inner` :3085 — **no `q.current`/running check**); `block_current` :2394 (allowed set :2405-2415 = Running/BlockedOn*/BlockedOnException/Faulted/`s==state` — **`Suspended` excluded → refuses to switch a suspended-marked running thread**); `SYS_TCB_SUSPEND` mod.rs:1733-1744 (`remove_thread_from_ipc_queues` :1736 BEFORE `suspend_thread` :1738 — can't cover a push in its own window); `take_ipc_wait_cancelled` sched:2691-2717 (outrank guard :2702 — **no `remove_thread_from_ipc_queues` — and never clears `ipc_object_destroyed`**; siblings :2651/:2681 unlink); `take_ipc_timeout` :2623 (clears pending/reply_thread/error/destroyed + unlink :2651 — **never clears `ipc_wait_cancelled`**); `take_ipc_object_destroyed` :2661 (same + unlink :2681 — **never clears `ipc_wait_cancelled`**); `fault_reply_thread` :3410-3548 (clears pending_ipc/pending_send_error/notification_bits/fault_snapshot — **never `reply_thread`/`reply_owed`/queue links**); `handle_user_fault` interrupts.rs:614 — `ep.send(current, msg{badge:0,label=vector},0)` :677-679; Delivered→`commit_pending_ipc` :711 + unblock :728 + `block_current(Faulted)` :730; **Blocked→`block_current(Faulted)` :733-735 — the just-queued node stays linked under a Faulted state SYS_RECV can never revalidate**; `park_faulted` :603; `pending_exit` interaction: `delete_thread` clears every IPC field + links (:3691-3702) | **findings-filed** (F-IPC-1-1, F-IPC-1-5, F-IPC-1-7, F-IPC-1-8, F-IPC-1-10) |
| 5 | timeout + delivery identity | `arm_ipc_timeout` sched:2546 (stamps `(ipc_deadline, ipc_wait_seq)` :2561-2562 + TimerEvent push :2553; refusal marks `ipc_timed_out` :2568 → typed `SYS_ERR_IPC_TIMEOUT`, never an unobservable wait); `drain_expired_timer_events` :2303 (state+deadline+`wait_seq` revalidation :2336-2342 — **BlockedOnSend|BlockedOnReceive only** — captures `(blocked_on, ipc_block_seq)` :2341-2342 → collect ≤8 :2355 → post-lock `purge_ipc_waiter` :2214 keyed on the tuple); `purge_ipc_waiter` cap:7854 (`live != Some((expected, seq))` → refuse :7870); deferred backlog 16 + `DROPPED_IPC_PURGES` counter :2224-2240 — bound made visible; sibling preservation via gated splices; `commit_pending_ipc` :2742 / `commit_reply_link` :2768 (gen+state+`!timed_out` one hold); **REPLY side: slowpath `reply_owed.take()`+`reply_thread == Some(server)` revalidation :3744-3753 — the arch fastpath reply leg carries no equivalent (arch:572-626 check is_migrating+state+frame-shape only)**; SYS_WAIT never arms a timeout (mod.rs:2287-2343 — no `arm_ipc_timeout_from_frame` call) | **findings-filed** (F-IPC-1-6, F-IPC-1-12, F-IPC-1-13) — the sch-corr identity machinery verified end-to-end; the reply-side revalidation has a fastpath hole |

## B. Surface dispositions

### B.1 — endpoint state machine: **findings-filed** (F-IPC-1-1, F-IPC-1-9)

Arm coverage is complete: `send` delivers into `pop_recv` else
queues the sender; `receive` delivers from `pop_send` else queues
the receiver; `push_send_front`/`push_recv_front` rebind via
`prepare_waiter` (fresh `ipc_block_seq` per wait — the
sch-r1-corr wait-instance discipline holds). The wake-ordering
invariant — a blocked receiver wakes exactly once per delivered
message — holds on every designed path: each pop is consumed
exactly once (`take_last_delivered`/`take_last_received`), each
commit installs exactly one `pending_ipc` or one frame-write, and
`ipc_deadline = 0` at commit (cap:7394) closes the timer's second
wake. The exceptions filed are the suspend window (F-IPC-1-1 —
the pre-block `state` write at :1144/:1174 lets `suspend_thread`'s
mark interpose between the state write and the link push, and
`block_current`'s allowed set then refuses the `Suspended` mark)
and the ungated head-advance writes (F-IPC-1-9).

### B.2 — cap-carrier deposit: **findings-filed** (F-IPC-1-4) — the leg itself holds; one deliver arm skips it entirely

The post-cap-r1-corr shape is verified end-to-end: every gate
reads the RESIDENT cap (GRANT at :7077 included), the reply leg
narrows the *delivered* copy to `∩{WRITE}` for channel types only
at :7104-7108, and a refusal faults the whole deposit before any
destination slot is written — no minted-slot leak, no silent drop,
no partial install. Commit is generation+state+`!timed_out`-exact
under one CAP_SPACE→THREADS hold, and `ipc_deadline` disarms
inside it. The filed gap is upstream: the arch fastpath chained
arm never invokes the deposit leg at all (F-IPC-1-4) — a queued
next client's `cap_transfer` is dropped and the server's `r9`/`r12`
report echoes its own inputs.

### B.3 — badge + provenance: **findings-filed** (F-IPC-1-3) — the a-ulib-corr fix landed in every slowpath leg

Leg census (mechanical): the delivered badge reaches userland
through exactly ten writes — seven slowpath (`frame.rdi =
pending.message.badge` :4187/:4404/:4610, `frame.rdi =
message.badge` :4341/:4549, `frame.rdi = next_msg.badge` :4079,
`rx_frame.rdi = endpoint_cap.badge` :3497 — the CALL door's own
cap, correct), three fastpath (`target_rdi = endpoint_cap.badge`
:539 — the CALLER's cap, correct; `target_rdi = 0` :768 — the
no-next arm, correct-noop for `ipc_call`'s discarded rdi; and
**`target_rdi = endpoint_cap.badge` :926 — the SERVER's cap
delivered as the chained client's sender badge**). Every
pending-install now stamps the sender's committed badge at deposit
(:3357/:4027) and every consume reads it — the F-ULIB-1-1 defect
is closed on all slowpath legs and evaded exactly once.

### B.4 — cancel/park/fault legs: **findings-filed** (F-IPC-1-1, F-IPC-1-5, F-IPC-1-7, F-IPC-1-8, F-IPC-1-10)

The wake-flag consume order is uniform across all four doors
(timeout → destroyed → cancelled → pending/error/frame) and the
typed-error alphabet is in place. The filed holes: `suspend_thread`
marks `Suspended` but neither it nor the SYS_TCB_SUSPEND door can
cover a push landing inside the mark window — and `block_current`
refuses the mark outright (F-IPC-1-1); `take_ipc_wait_cancelled`
is the one consume without the sibling `remove_thread_from_ipc_
queues` backstop (F-IPC-1-8); `reply_thread` survives delivery and
suppresses the cancel arm-gate on the next unrelated wait
(F-IPC-1-5); a queued fault-forward is undeliverable the moment
the handler isn't already waiting (F-IPC-1-7); the flag
cross-clearing is asymmetric (F-IPC-1-10 — latent under current
arms, filed for parity).

### B.5 — timeout + delivery identity: **findings-filed** (F-IPC-1-6, F-IPC-1-12, F-IPC-1-13) — the sch-corr shape holds; the reply side has a fastpath hole

The post-sch-corr machinery verified: `(blocked_on, ipc_block_seq)`
captured at mark, `purge_ipc_waiter` refuses a non-matching pair
(:7870), stale TimerEvents skip via `deadline+wait_seq`
revalidation (:2336-2342), collect bound 8 + defer bound 16 both
counter-visible, and sibling preservation holds via the gated
splices. The reply-side gap the sched audit couldn't see: the
fastpath's `reply_owed` arm never re-checks `reply_thread ==
current` — a stale `reply_owed` (the client's timeout cleared its
own `reply_thread`, never the server's `reply_owed`) can inject a
forged reply into a `BlockedOnReceive` client mid-call to a
different server (F-IPC-1-6). The chained next-client picks on
both paths skip `is_migrating` (F-IPC-1-12), and SYS_WAIT has no
timeout arm at all (F-IPC-1-13 — the ABI's r15 is silently
ignored).

---

## Findings

#### F-IPC-1-1 — `suspend_thread`'s `Suspended` mark interposes mid-push and `block_current` refuses it: the suspended thread keeps *running* (marked Suspended, queue-committed-but-undeliverable, cancel flag cleared as "stale"), SYS_TCB_SUSPEND reports `Ok`, and SYS_TCB_RESUME then enqueues a still-executing TCB — same thread index can schedule on a second core (shared kernel stack + TCB torn between two CPUs) (critical — cross-domain-equivalent corruption reachable via ordinary suspend/resume on a bound TCB)

- **surface:** `kernel/src/ipc/endpoint.rs` `send`/`receive`
  :1128-1179 — `entry.tcb.state = ThreadState::BlockedOnSend`
  (:1144) / `BlockedOnReceive` (:1174) written while the thread is
  still RUNNING, before `push_send`/`push_recv`; `prepare_waiter`
  :98-117 — `entry.tcb.ipc_wait_cancelled = false` (:117) clears
  whatever cancel flag stands, treating any armed flag as "the
  stale cancel marker from an earlier suspended wait".
  `kernel/src/sched/scheduler.rs`: `suspend_thread` :2985 —
  `BlockedOnSend|BlockedOnReceive|BlockedOnNotification` arm
  :3016-3032 arms `ipc_wait_cancelled` (iff `pending_ipc.is_none()
  && reply_thread.is_none()` :3028) then `state = Suspended`
  :3031 — the queue links are never unlinked here; `block_current`
  :2394 — the allowed set at :2405-2411 (`Running`,
  `BlockedOnSend`, `BlockedOnReceive`, `BlockedOnNotification`,
  `BlockedOnException`, `Faulted`, `s == state`) does NOT include
  `Suspended` → `state_is_blocked` stays false → no switch
  :2421-2423; `resume_thread` :3059 — `Suspended → Ready` :3082 +
  `push_ready_back_inner` :3085 with no `q.current` check (the
  push's own dedup at :1014 only sees ready-list membership, not
  the live `q.current` slot); `take_ipc_wait_cancelled`
  :2691-2717 (no `remove_thread_from_ipc_queues`, F-IPC-1-8).
  `kernel/src/syscall/mod.rs`: `SYS_TCB_SUSPEND` :1733-1744 —
  `remove_thread_from_ipc_queues(target)` :1736 THEN
  `suspend_thread` :1738.
- **stream:** `SYS_TCB_SUSPEND` (remote CPU or same-CPU admin)
  firing while the target is inside its own `SYS_SEND`/`SYS_RECV`/
  `SYS_CALL`/`SYS_REPLY_RECV` pre-block window; `SYS_TCB_RESUME`
  afterwards.
- **reach:** interleaving (the suspend side needs only
  `CORE_QUEUES[cpu]`+`THREADS[idx]` — it does NOT take CAP_SPACE,
  so it lands *inside* the sender's `with_endpoint_mut` hold):
  T executes `ep.send` — :1144 writes `BlockedOnSend`, THREADS
  lock drops; suspend lands its mark+flag arm (:3031/:3029);
  `push_send → prepare_waiter` re-acquires — binds `blocked_on`,
  bumps `ipc_block_seq`, **clears the just-armed
  `ipc_wait_cancelled` as a "stale marker"** (:117), and links T
  into `E.send`; `send` returns `Blocked`; SYS_SEND's
  `block_current(BlockedOnSend)` reads `s == Suspended` — not in
  the allowed set — refuses to switch; post-block consume: no
  timeout, no destroy, **cancelled flag is now false**,
  `pending_ipc` none, `pending_send_error` none →
  `read_volatile(&frame.rax)` → the SYS_SEND pre-write at
  mod.rs:432 left `rax = 0` → **the send reports success while
  the thread is marked Suspended and keeps executing userspace**.
  The just-linked send node can never satisfy a receiver's pop
  revalidation (`state == BlockedOnSend` fails — it's `Suspended`)
  → the next `SYS_RECV` returns spurious `u64::MAX` (mod.rs:524)
  and the message is lost. `SYS_TCB_RESUME(T)` → `Suspended →
  Ready` + `push_ready_back_inner` — T is enqueued on a ready
  queue **while still `q.current` and executing**: the ready-list
  duplicate is stealable (`handle_pull_task_ipi` picks
  `Ready && !is_migrating` members :4255-class) or migratable, so
  the same TCB index can be scheduled on a second core — two CPUs
  share one kernel stack + one TCB (the F-ARCH-1-1 class).
  Alternate interleave (suspend lands *between* `push_send` and
  `block_current`): the armed flag survives → the consume reports
  `SYS_ERR_IPC_CANCELLED` — but the node stays linked (the cancel
  consume has no unlink, F-IPC-1-8) → the same ghost-pop class.
  Third interleave (suspend sees `Running` before :1144): the
  `Running` arm (:3038-3046) marks `Suspended` and switches T out
  mid-syscall — on resume T continues inside `ep.send`, whose
  unconditional `state = BlockedOnSend` write **overwrites the
  Suspended mark** — the suspend is silently lost while reporting
  `Ok(())`.
- **bound analysis:** the suspend→resume TCB-duplicate is
  bounded by one dup per race (the same-cpu self-switch arm heals
  `state` on the next pick, but the foreign-core pick first runs
  the duplicate). The ghost node dies on its first pop (one
  spurious MAX) or survives until a re-push truncates. The lost
  suspend + undeliverable committed send are permanent until the
  thread exits. Consequence ladder: (a) `SYS_TCB_SUSPEND` returns
  `Ok` while the target keeps running; (b) the queued send/recv
  is committed to the endpoint but undeliverable; (c) the thread
  executes marked `Suspended` — every subsequent `block_current`
  refuses to switch it (its waits return the raw frame); (d) a
  resume enqueues a live thread → same-TCB-on-two-CPUs
  corruption window.
- **severity + trigger sketch:** critical — the corruption leg
  needs only `SYS_TCB_SUSPEND(T)` racing T's own IPC block
  (window = the THREADS-lock gap between :1144 and
  `prepare_waiter`'s lock — a real window: suspend takes no
  CAP_SPACE) plus one `SYS_TCB_RESUME(T)`; the steal/migrate
  pickup of the ready-queued duplicate is the designed path, not
  an adversary primitive. Even without the SMP leg, the
  suspend-lies + committed-undeliverable-send + ghost-MAX chain
  is a live protocol corruption on the hot path.
- **owner suggestion:** `block_current` must admit `Suspended`
  and *preserve* the external mark (park the thread for real —
  the resume push then lands on a genuinely-blocked TCB);
  independently, `suspend_thread`'s `BlockedOn*` arm gains the
  sibling `remove_thread_from_ipc_queues` (or
  `take_ipc_wait_cancelled` gains it — F-IPC-1-8), and
  `prepare_waiter`'s flag clear should be instance-keyed (the
  armed flag vs "stale marker" distinction needs a seq compare,
  not a blind clear). **Audit lane does not fix.**

#### F-IPC-1-2 — `pending_send_error` is armed on the popped producer whether it was a SEND or a CALL — but only SYS_SEND's resume consumes it: a CALL producer woken by a deposit failure returns `frame.rax` (= `SYS_CALL` = 33) as a fabricated successful reply word0, and the armed `Some(u64::MAX)` detonates on the producer's next unrelated SYS_SEND (major)

- **surface:** `kernel/src/syscall/mod.rs` — SYS_RECV
  deposit-failure arms :538-542 / :594-597 —
  `tcb.pending_send_error = Some(u64::MAX)` +
  `unblock_thread(sender_idx)` unconditionally (the `is_syscall`
  discrimination lives only inside the *successful* commit
  closure :567-577); the sole consume is SYS_SEND's resume
  :438-443; SYS_CALL's own resume chain :3399-3400
  (timeout → destroyed → cancelled →
  `read_volatile(&frame.rax)`) never consults it; same for the
  `rx_frame.rax == SYS_REPLY_RECV` CALL arm's resume (:3529)
  and every other CALL block arm.
- **stream:** `SYS_RECV` pops a queued `SYS_CALL` producer whose
  `cap_transfer` fails validation (receiver CSpace full, GRANT
  missing, device-binding root mismatch — any `Deposit`/`Rejected`
  leg) — the caller committed a call, gets an un-reportable
  failure.
- **reach:** deterministic on a failed cap transfer to a queued
  CALL producer: pop succeeds (:507 `sender.idx == sender_idx`,
  revalidation :514-518 passes — it's `BlockedOnSend`), deposit
  fails → :595 arms `Some(MAX)` + unblocks it; the producer's
  SYS_CALL resume at :3399-3400 finds no flags → falls to
  `read_volatile(&frame.rax)` → `frame.rax` is still `SYS_CALL`
  → returns **33 as word0**. libveridian `ipc_call`
  (syscalls.rs:212-214) writes `out.words[0] = 33`,
  `out.extra_caps_count` = the client's own stale r9 input, and
  `out.cap_slots[0]` = the client's own cptr-array pointer value
  — a fabricated reply the client cannot distinguish from a
  real one. If the producer instead later issues a plain
  `SYS_SEND` that queues + wakes normally, the stale
  `Some(MAX)` left armed from the earlier failure fires at :441
  → a delivered send reports `u64::MAX`.
- **bound analysis:** one fabricated reply per failed deposit;
  the stale `Some(MAX)` persists until any SYS_SEND resume
  consumes it (or delete clears at sched:3692). No cross-domain
  memory write — the lie is value-level (fabricated word0 +
  phantom cap-count/ptr echo). The CALL producer's `reply_thread`
  was never paired (pairing lives in the Ok closure :574), so no
  late reply can correct the record.
- **severity + trigger sketch:** major — reachable on any
  cap-carrying CALL whose deposit fails; the fabricated `33` is
  indistinguishable at the ABI.
- **owner suggestion:** consume `pending_send_error` in SYS_CALL's
  resume chain exactly as SYS_SEND does (:438 shape) — or deliver
  the typed error through the reply path's frame-write arms.
  **Audit lane does not fix.**

#### F-IPC-1-3 — the arch fastpath's chained REPLY_RECV arm delivers `endpoint_cap.badge` — the *server's own* READ-cap badge — as the next client's sender badge; the a-ulib-corr badge-provenance fix landed in all six slowpath consume arms but never in this leg (major — F-ULIB-1-1 evasion)

- **surface:** `kernel/src/arch/x86_64/syscall.rs` —
  `try_fastpath_lookup` REPLY_RECV chained arm: `CPU_LOCAL[cpu]
  .target_rdi = endpoint_cap.badge` :926 (in the "server stays
  running, picks up the queued next client" delivery at
  :914-929 — `endpoint_cap` is the *current* thread's cap
  resolved at :3680-class READ gate). Contrast the slowpath
  chained arm: `frame.rdi = next_msg.badge` mod.rs:4079 where
  `next_msg.badge = tcb.ipc_badge` — the queued sender's
  committed badge (mod.rs:4027, the a-ulib-corr site). User side:
  `libveridian::ipc_reply_recv` maps `inout("rdi") endpoint =>
  badge` into `out.badge` (syscalls.rs:288 → :304).
- **stream:** `SYS_REPLY_RECV` on the arch fastpath (rax=34
  entry gate, `r10==0 && r9==0 && r15==0 && r14==0` — the zero
  extra-caps/zero out-ptr case) with a reply owed AND a client
  queued on the same endpoint + same CPU.
- **reach:** deterministic whenever the chained arm fires: a
  server in its reply-recv loop with ≥1 queued client — the
  normal service pattern. Every chained client's reported
  `out.badge` equals the server's own cap badge — either `0`
  (unbadged server cap — registry's `out.badge != 0` gates are
  dead for chained deliveries) or the *server's* badge value
  (a wrong, non-zero identity — every chained client is
  indistinguishable and wears the server's provenance).
- **bound analysis:** value-level provenance corruption only —
  the delivered label/word0/tid are the queued client's real
  ones (`target_rax = next_frame.rsi` :924, `target_rsi =
  next_tid` :925, `target_rdx = next_frame.rdx` :927); only the
  identity field diverges. A server that dispatches on badge
  (the design's intended sender-identification channel) makes
  wrong per-client decisions — accounting, ACL tables,
  REGISTER_DENIED gates all misattribute.
- **severity + trigger sketch:** major — the exact class
  F-ULIB-1-1 was filed for, in the one delivery leg the
  corrective didn't enumerate.
- **owner suggestion:** `target_rdi` must take
  `next_client_entry.tcb.ipc_badge` — the slowpath's provenance
  (mod.rs:4027/4079) — not `endpoint_cap.badge`.
  **Audit lane does not fix.**

#### F-IPC-1-4 — the arch fastpath's chained arm unconditionally reply-pairs EVERY popped next client (a queued `SYS_SEND` producer becomes a phantom `BlockedOnReceive` reply-waiter) and never deposits its `cap_transfer` — caps silently dropped + the server's `r9`/`r12` report echoes its own reply inputs (major)

- **surface:** `kernel/src/arch/x86_64/syscall.rs` :831-872 —
  `ep.pop_send_already_locked(next_client_idx, next_client_
  entry)` :832, then unconditionally `next_client_entry.tcb
  .state = ThreadState::BlockedOnReceive` :870 +
  `current_entry.tcb.reply_owed = Some(next_client_idx)` :871 +
  `next_client_entry.tcb.reply_thread = Some(current_idx)` :872
  — no `tcb.syscall_frame.rax == SYS_CALL` discrimination;
  **no `ipc_deposit_and_commit`/cap-deposit call exists anywhere
  in the fastpath** — `tcb.ipc_message.cap_transfer` is never
  read; the server gets `target_rax = next_frame.rsi` :924,
  `target_rsi = next_tid`, `target_rdi` (wrong — F-IPC-1-3),
  `target_rdx = next_frame.rdx` — and `target_r9`/`target_r12`
  are never written (the server's `ipc_reply_recv` reads back
  its own `r9`/`r12` inputs as `out.extra_caps_count` /
  `out.cap_slots[0]` — the F-ULIB-1-4 stale-report class).
  Contrast slowpath mod.rs:4034-4061 (`next_is_syscall` from the
  live frame, state+pair only on `is_syscall`) + :4088-4101
  (`reply_owed` repair for calls, `unblock_thread(next_idx)` for
  plain sends) + :4011-4046 (`ipc_deposit_and_commit` on the
  next client with `next_msg.cap_transfer`).
- **stream:** `SYS_REPLY_RECV` fastpath with `reply_owed` set
  and a `SYS_SEND` (non-call) producer queued — or any queued
  producer carrying `extra_caps`/`cap_transfer`.
- **reach:** deterministic — a one-way send queued behind a
  call on a busy endpoint, or a queued send-with-caps. For the
  plain-SEND producer: marked `BlockedOnReceive` +
  `reply_thread = server` → its send now completes only when
  the server's *next* `SYS_REPLY_RECV` consumes
  `reply_owed = Some(it)` and delivers an unrequested reply into
  its frame — `ipc_send` returns the server's reply word0 as
  the send result (one-way semantics become call semantics;
  and if the server never replies again the sender hangs past
  its send's actual commit). For caps: `cap_transfer` sits
  unread in `tcb.ipc_message` — the server never receives them
  and sees `extra_caps_count` = its own input.
- **bound analysis:** semantic corruption bounded per popped
  client — the phantom reply-waiter eventually gets *a* reply
  (misattributed) or hangs until timeout/delete; its caps stay
  in its own CSpace (loss, never a foreign injection — the
  fastpath writes only the peer frame, no memory write into
  client vspace). The phantom `cap_slots[0]` = the server's own
  input pointer is a value lie the ABI can't flag.
- **severity + trigger sketch:** major — reachable on the
  standard service loop (reply_recv with a second client
  queued); needs only a SYS_SEND producer or a cap-carrying
  producer in the queue.
- **owner suggestion:** the chained arm must compute
  `is_syscall` (`next_frame.rax == SYS_CALL`) and only
  reply-pair calls — a plain send pops → `unblock_thread`; and
  either deposit the queued `cap_transfer` (it is reachable —
  the fastpath entry already refused *its own* `r9/r12`, not
  the client's queued ones) or refuse the arm to slowpath when
  `next_client_entry.tcb.ipc_message.info.extra_caps != 0`.
  **Audit lane does not fix.**

#### F-IPC-1-5 — `reply_thread` is never cleared on reply delivery: a client's completed call leaves `reply_thread = Some(server)` forever, and `suspend_thread`'s arm-gate (`pending_ipc.is_none() && reply_thread.is_none()` :3028) then refuses to arm the cancel flag on the client's NEXT unrelated wait — the post-a-sch-corr `SYS_ERR_IPC_CANCELLED` silently no-ops and the resumed waiter returns the raw `frame.rax` (the A-SCH-1-1 untyped-resume class the gate exists to prevent) (major)

- **surface:** clear-site census for `reply_thread`:
  `delete_thread` sched:3693, `take_ipc_timeout` :2634,
  `take_ipc_object_destroyed` :2670, `take_ipc_wait_cancelled`
  :2710, SYS_CALL's stale-pairing recovery arms mod.rs:3609
  /:3639 — **none on the reply-delivery path**: neither
  `ipc_reply_deposit_and_commit`'s commit closure
  (mod.rs:3805-3950 — it writes the client frame only) nor the
  chained/no-next arms clear `tx.reply_thread` after delivering.
  `prepare_waiter` (endpoint.rs:98-117) clears
  `ipc_wait_cancelled` but NOT `reply_thread` — a re-block
  carries it forward. Gate: `suspend_thread` sched:3028.
  Uninformed resume: `read_volatile(&frame.rax)` fallbacks
  mod.rs:3400 (CALL), :691 (RECV), :4205/:4422/:4631
  (REPLY_RECV arms).
- **stream:** any `SYS_CALL` → reply delivered → the client
  blocks on ANY wait (SEND/RECV/CALL/REPLY_RECV) →
  `SYS_TCB_SUSPEND` → `SYS_TCB_RESUME`.
- **reach:** deterministic: client completes `ipc_call(S)` —
  `reply_thread = Some(S)` persists; client `ipc_recv(E2)` —
  blocks `BlockedOnReceive` linked on E2; admin suspends →
  gate :3028 sees `reply_thread.is_some()` → flag NOT armed →
  `Suspended`; resume → waiter wakes — consume: no timeout, no
  destroy, `take_ipc_wait_cancelled` reads `cancelled = false`
  → pending none → `read_volatile(&frame.rax)` → returns
  `SYS_RECV`'s number as word0 — the exact untyped-resume lie
  A-SCH-1-1 was corrected for, re-entering through the stale
  pairing field. Secondary consequence: the stale
  `reply_thread = Some(S)` also feeds F-IPC-1-6's fastpath
  hole and keeps `suspend_thread` from cancelling on every
  subsequent wait until a *successful* consume or a new call's
  stale-pair arm clears it.
- **bound analysis:** one untyped lie per suspend+resume on a
  post-call client; the stale field survives arbitrarily many
  waits. Not cross-domain — the error is the wrong *class* of
  result on the client's own wait.
- **severity + trigger sketch:** major — the cancel machinery's
  central gate is defeated by normal call→recv→suspend
  sequencing.
- **owner suggestion:** clear `reply_thread` at reply delivery
  (the `ipc_reply_deposit_and_commit` commit closure writes the
  client frame — clearing `tcb.reply_thread` there is free) and
  in `commit_reply_link`-delivered wakes; or key the :3028 gate
  to the live wait instance (`ipc_block_seq`) instead of field
  presence. **Audit lane does not fix.**

#### F-IPC-1-6 — the fastpath `SYS_REPLY_RECV` reply leg never re-checks `reply_thread == Some(current)`: a stale `reply_owed` (the client's timeout cleared its own `reply_thread`, never the server's `reply_owed`) lets a server inject a forged reply — word0 + label — into a `BlockedOnReceive` client mid-call to a DIFFERENT server (major — T4c.3 evasion)

- **surface:** `kernel/src/arch/x86_64/syscall.rs` :572-626 —
  `current_entry.tcb.reply_owed.take()` :572 → checks
  `client.is_migrating` :593 + `state == BlockedOnReceive` :605
  + `tx_frame_addr != 0` :611 + `tx_frame.rax != 33 &&
  tx_frame.rsi != 0` :619 (slowpath-fallback) — **no
  `reply_thread == Some(current)` anywhere**; delivery writes
  `tx_frame.{rax = frame.rsi, rsi = 0, rdi = 0, rdx = frame.rdx}`
  :842-845. Contrast slowpath mod.rs:3751-3753 — `state ==
  BlockedOnReceive && reply_thread == Some(server_idx)` both
  required. Stale source: `take_ipc_timeout` clears the
  *caller's* `reply_thread` sched:2634 — the server's
  `reply_owed = Some(client)` survives until consumed.
- **stream:** `SYS_REPLY_RECV` fastpath (rax=34 entry,
  `r10==0 && r9==0 && r15==0`) from a server carrying a stale
  `reply_owed`.
- **reach:** client `ipc_call(S1)` times out → its
  `reply_thread` cleared, S1's `reply_owed = Some(client)`
  persists; client later `ipc_call(S2)` → `BlockedOnReceive`,
  `reply_thread = Some(S2)`, `frame.rax == 33`, same CPU;
  S1's `SYS_REPLY_RECV` hits the fastpath — `reply_owed.take()
  = Some(client)` → client passes every fastpath check →
  **S1's reply word0+label are written into the client's
  in-flight S2 call frame** → `ipc_call` returns S1's payload
  as S2's answer. The slowpath would refuse this at :3753.
- **bound analysis:** value-level reply injection — word0 and
  label only (the entry gate's `r9==0` refusal means no caps on
  this arm); consumed once (the `take` at :572) and the client's
  `reply_thread = Some(S2)` survives so S2's real reply still
  arrives late → refused at the gate — bounded, single forged
  reply. The forged reply IS indistinguishable from S2's at the
  ABI — a credential/permission service confusion.
- **severity + trigger sketch:** major — needs a timed-out call
  + a stale-owed server's next reply_recv + a re-blocked client;
  all ordinary operations.
- **owner suggestion:** add the T4c.3 check to the fastpath arm
  (`client.reply_thread == Some(current_idx)` — restore
  `reply_owed` and `return 0` on mismatch).
  **Audit lane does not fix.**

#### F-IPC-1-7 — a queued fault-forward is permanently undeliverable: `handle_user_fault`'s `Blocked` arm leaves the faulted thread queue-linked as `BlockedOnSend` then parks it `Faulted` — a handler's `SYS_RECV` pops it, fails the `state == BlockedOnSend` revalidation, and returns spurious `u64::MAX` instead of the fault; `fault_reply_thread` clears the snapshot but never unlinks the node (major)

- **surface:** `kernel/src/arch/x86_64/interrupts.rs`
  `handle_user_fault` :614 — `ep.send(current_idx, msg{badge:0,
  label=vector, words=[rip,fault_addr,error_code,rflags]}, 0)`
  :658-679; `SendResult::Blocked` arm :733-735 —
  `block_current(Faulted)` with the node still linked;
  `fault_reply_thread` sched:3410-3548 — clears
  `pending_ipc`/`pending_send_error`/`notification_bits`/
  `fault_snapshot` on all four actions — **never
  `prev_blocked`/`next_blocked`/`blocked_on`, never
  `remove_thread_from_ipc_queues`, never `reply_thread`/
  `reply_owed`**; the revalidation that rejects the ghost:
  SYS_RECV's `tcb.state == ThreadState::BlockedOnSend` gate
  mod.rs:514-518 → :524 `u64::MAX`.
- **stream:** any user fault routed to a registered
  `fault_handler` endpoint while the handler is NOT already
  `BlockedOnReceive` — the Delivered arm (:682-731) covers only
  the already-waiting handler.
- **reach:** deterministic on the first fault a handler catches
  late (handler busy, preempted, or not yet armed): the faulted
  thread T queues on the handler endpoint as `BlockedOnSend`
  with the fault message in `ipc_message` — then `block_current`
  transitions it to `Faulted` — the node stays bound+linked.
  Handler calls `SYS_RECV` → `pop_send` pops T (bound, alive)
  → revalidation sees `Faulted` ≠ `BlockedOnSend` → returns
  `u64::MAX` — the handler's first receive is a spurious error
  and the fault record is gone (the pop cleared T's links). If
  a `SYS_TCB_FAULT_REPLY` lands first — restart (action 1/2/3)
  → T is `Ready`+linked → same ghost-pop on the handler's next
  recv.
- **bound analysis:** one lost fault + one spurious MAX per
  blocked-forward; the node dies on first pop (pop unlinks) so
  the wedge is bounded per endpoint, but every fault under a
  non-waiting handler loses its report — the fault-forward
  contract is silently unreliable. No foreign write.
- **severity + trigger sketch:** major — a fault routed under
  handler load reaches it on the first boot cycle of any
  service that registers a fault endpoint.
- **owner suggestion:** the `Blocked` arm must either unlink the
  just-queued node before the `Faulted` park (deliver the fault
  via `pending_ipc`/the fault snapshot channel instead of a
  queued send), or keep the node deliverable — e.g. park as
  `Faulted` but leave the send queued with a state the recv
  revalidation accepts (`BlockedOnSend` + fault marker). The
  minimal consistent shape: pop the handler-free send back out
  (`remove_thread`) before `block_current(Faulted)`, so a
  later-armed handler sees `park_faulted`-equivalent semantics.
  **Audit lane does not fix.**

#### F-IPC-1-8 — `take_ipc_wait_cancelled` is the one wake-flag consume without `remove_thread_from_ipc_queues`: a cancelled-while-linked node stays bound+linked in its endpoint — ghost-pops hand spurious `u64::MAX` to peers and the stale links truncate a re-push exactly like the F-SCH-1-2 arms the sibling consumes were hardened against (minor — bounded ghost class)

- **surface:** `kernel/src/sched/scheduler.rs` —
  `take_ipc_wait_cancelled` :2691-2717 (clears the flag +
  `ipc_timed_out`/`ipc_deadline`/`pending_ipc`/`reply_thread`/
  `pending_send_error`; outrank guard :2702; **no
  `crate::cap::space::remove_thread_from_ipc_queues(idx)`**);
  siblings `take_ipc_timeout` :2651 and
  `take_ipc_object_destroyed` :2681 both call it — the
  a-sch-corr (F-SCH-1-2a) backstop the cancel consume never
  got. Door side: `SYS_TCB_SUSPEND` unlinks at mod.rs:1736
  *before* `suspend_thread` — a target that re-pushes inside
  the unlink→mark window (F-IPC-1-1) stays linked with the
  armed flag.
- **stream:** `SYS_TCB_SUSPEND` racing the target's own IPC
  push (or any path that suspends a linked waiter — the
  F-IPC-1-1 window) then `SYS_TCB_RESUME` → the waiter wakes,
  consumes `SYS_ERR_IPC_CANCELLED`, links intact.
- **reach:** the armed-flag consume returns `true` and the
  waiter returns CANCELLED — but its node was never unlinked:
  a sender's `pop_recv` pops it (bound, alive → pass) → the
  sender's revalidation `state == BlockedOnReceive` sees
  `Suspended`→`Ready` — post-resume it's `Ready` ≠ — fails →
  `u64::MAX` to the sender; on the send side symmetric. A
  re-push of the same thread overwrites its links → the old
  queue's interior is truncated (F-SCH-1-2 class, bounded —
  pop-walks follow `next` from the head only).
- **bound analysis:** one spurious peer MAX per ghost node +
  bounded truncation — never cross-delivers (bound+gen gates
  hold). Same bound class the sibling consumes fixed by adding
  the unlink; this consume simply never got it.
- **severity + trigger sketch:** minor — reachable via the
  F-IPC-1-1 window or a suspend-unlink race; consequence
  bounded but the asymmetry is structural.
- **owner suggestion:** give `take_ipc_wait_cancelled` the
  sibling `remove_thread_from_ipc_queues(idx)` call under the
  same `cancelled` condition. **Audit lane does not fix.**

#### F-IPC-1-9 — the four `pop_*` head-advance sites (and the dying-skip arms) write `next.prev_blocked = None` WITHOUT the `bound_here` gate every other mutation site carries: a stale/foreign `next` gets its LIVE `prev` link in a foreign queue truncated — the sch-r1-corr neighbor-splice fix landed on `unlink_ordered`/`remove_from_queue` but not on any pop (minor — bounded foreign-queue prev-truncation)

- **surface:** `kernel/src/ipc/endpoint.rs` — `pop_send` :503-511
  (`THREADS[next_idx].lock()` → `entry.tcb.prev_blocked = None`
  unconditioned) and the dying-skip arm :483-484 (same write);
  `pop_recv` :726-734; `pop_recv_already_locked` :832-836;
  `pop_send_already_locked` :934-938; `notification.rs`
  `pop_wait` :186-194 (same shape). Gated for contrast:
  `unlink_ordered_already_locked` :384-387 writes `next.prev`
  only `if is_bound_here(...)`; `remove_from_queue` :1013-1018
  gates both neighbor writes; `notification.rs`
  `remove_thread` :264-277 gates the same.
- **stream:** any send/recv pop whose popped head's `next_blocked`
  names a node bound to a DIFFERENT object — reachable per the
  designed-tolerated stale-link model (a deferred-purge drop
  recounted at sched:2224 + re-push, or the F-IPC-1-8
  cancel-leaves-links residue).
- **reach:** X bound to E1 (`X.next = Y`), Y re-bound to E2
  (deferred purge dropped it, it re-pushed E2 — `Y.prev =
  E2.tail`, `Y.next = None`); E1's next pop reaches X
  (bound_here ✓) → pops X → **`Y.prev_blocked = None`
  unconditionally** — Y's live `prev` in E2 is severed: E2's
  `*tail = prev` splices on removal now read a wrong anchor and
  `remove_thread`'s membership walk can disagree with the link
  shape → bounded corruption confined to E2's prev-link
  integrity (forward `next`-walks stay correct).
- **bound analysis:** one severed `prev` per pop-through-stale;
  pops never follow `prev`, so delivery can't misroute — the
  damage is to the foreign queue's removal/splice correctness
  (a `remove_thread` on the foreign object writes through
  `prev=None` as if the node were head). Bounded by
  MAX_THREADS walk bounds everywhere.
- **severity + trigger sketch:** minor — the exact class the
  sch-r1-corr gates exist for, at the four sites the corrective
  didn't enumerate.
- **owner suggestion:** gate the `next.prev_blocked = None`
  writes on `self.is_bound_here(next's blocked_on)` — the same
  check `unlink_ordered` and `remove_from_queue` already carry.
  **Audit lane does not fix.**

#### F-IPC-1-10 — the wake-flag cross-clearing is asymmetric: `take_ipc_timeout`/`take_ipc_object_destroyed` never clear `ipc_wait_cancelled`, and `take_ipc_wait_cancelled` never clears `ipc_object_destroyed` — a surviving flag mis-reports on a later wait's bare wake (note — latent under current arms: `prepare_waiter` clears the cancelled flag at re-push and the destroyed flag only arms on a drain-pop)

- **surface:** `kernel/src/sched/scheduler.rs` —
  `take_ipc_timeout` :2633-2640 (clears pending/reply_thread/
  error/`ipc_object_destroyed` — no `ipc_wait_cancelled`);
  `take_ipc_object_destroyed` :2666-2671 (clears destroyed/
  timed_out/deadline/pending/reply/error — no
  `ipc_wait_cancelled`); `take_ipc_wait_cancelled` :2706-2711
  (clears cancelled/timed_out/deadline/pending/reply/error —
  no `ipc_object_destroyed`).
- **stream:** suspend-arms-cancel THEN timeout (or destroy)
  consuming first — the cancel flag outlives its wait.
- **reach:** the surviving `ipc_wait_cancelled` is cleared by
  the next wait's `prepare_waiter` (:117) before any consume
  sees it — so no arm reads a stale cancel today; the reverse
  direction (`ipc_object_destroyed` surviving a cancel consume)
  is the same — it arms only inside the destroy drain's pop,
  which also unlinks, so the waiter that consumed CANCELLED
  can't see a stale destroy without a new destroy event.
  Filed for parity — the consume matrix claims "the classes are
  mutually exclusive" (:2636-2638 comment) but the code doesn't
  enforce it symmetrically.
- **bound analysis:** latent — no reachable wrong-class report
  under current arm/push ordering; the fix is cheap.
- **severity + trigger sketch:** note — structural asymmetry,
  no live fire path found at this HEAD.
- **owner suggestion:** each consume clears the other two
  flags (full mutual-exclusion), or document the push-side
  clear as the invariant that makes the asymmetry safe.
  **Audit lane does not fix.**

#### F-IPC-1-11 — the non-CALL reply arm echoes raw server registers into the client frame (`tx_frame.r8/r10/r12/r14` from the server's inputs) and treats `tx_frame.rsi` as an out-ptr — dead under the current pairing writes (the arm's `tx_frame.rax != SYS_CALL` gate can't fire while `reply_thread` only pairs from CALL frames) but it's a confused-deputy write shape if the pairing ever loosens; the live CALL arm's `tx_frame.r14 = frame.r14` is the same echo (dead-on-arrival in libveridian — `r14 => _`) (note)

- **surface:** `kernel/src/syscall/mod.rs` :3848-3896 — the
  `tx_frame.rax != SYS_CALL` arm reads `tx_frame.rsi` as
  `tx_out_ptr` (:3849, the *client's own* register) and writes
  a `RecvOutput` there, then echoes `tx_frame.r12 =
  frame.r12` :3887, `r8`/`r10` :3890-3891, `r14` :3895 — the
  SERVER's live register values into the client frame; live
  CALL arm :3936-3947 echoes `r14` :3947 too. libveridian:
  `ipc_call`'s `inout("r14") out as *mut RecvOutput => _`
  (syscalls.rs:203) discards it; `ipc_send` reads no frame
  fields back.
- **stream:** `SYS_REPLY_RECV` reply leg with a pairing whose
  client frame isn't `SYS_CALL` — unreachable at this HEAD
  (`reply_thread`/`reply_owed` pair only inside
  `rx_frame.rax == SYS_CALL` pairing sites).
- **reach:** dead today — the pairing sites (fastpath :470-471,
  slowpath :3394/:3522/:574/:4060/:4281/:4493) all install
  `reply_thread` only on CALL producers; the gate at :3848 can
  only fire through a torn pairing (F-IPC-1-5's stale field
  doesn't reach it — the :3753 check requires
  `reply_thread == Some(server)` on a `BlockedOnReceive` client
  whose `frame.rax` could be non-33 only via a non-CALL block
  — which `reply_thread` can't name). Filed so the shape is on
  the record: if reached, it writes a 96-byte `RecvOutput` at
  a client-chosen userspace address and leaks server r8/r10/
  r12/r14.
- **bound analysis:** dead arm — bounds moot; the disclosure
  shape is cross-domain (server's live regs → client frame)
  if ever live.
- **severity + trigger sketch:** note — defensive arm carrying
  a write primitive.
- **owner suggestion:** refuse the reply outright when
  `tx_frame.rax != SYS_CALL` (consume the owed binding + MAX)
  instead of delivering registers into a non-call frame; and
  drop the r14 echo from the CALL arm (the ABI doesn't read
  it). **Audit lane does not fix.**

#### F-IPC-1-12 — the chained next-client picks on both paths skip `is_migrating`: the slowpath's filter checks only `generation + state == BlockedOnSend` (mod.rs:3973-3979) and the fastpath checks only `assigned_cpu` equality (arch:805-810) — a mid-migration client's queued message is committed `BlockedOnReceive`/`reply_thread`-paired while the migration machinery is editing its state/queues (note — REPLY-side revalidation the sched audit couldn't see)

- **surface:** `kernel/src/syscall/mod.rs` :3973-3979 (the
  chained filter) + :4064-4104 (commit → `state =
  BlockedOnReceive`/`reply_thread = Some(server)` on
  is_syscall); `kernel/src/arch/x86_64/syscall.rs` :805
  (`assigned_cpu` equality only — `is_migrating` never
  consulted for the next client; it IS checked for the
  receiver :390 and the reply client :593). Contrast the
  receiver-side handling: `rx_migrating → push_recv_front +
  re-block` mod.rs:3299-3310 — the migration-safe shape exists
  for receivers only.
- **stream:** `SYS_REPLY_RECV` chained arm while the queued
  next client is inside `begin_remote_migration`/staged
  publish.
- **reach:** a migration in flight on the queued client — the
  commit flips its `state` to `BlockedOnReceive` +
  `reply_thread` while the migration's own state/queue edits
  are mid-flight; the migrate path's refusal gates
  (`!is_migrating` at begin) don't cover this leg.
- **bound analysis:** bounded — the migration reconcile
  eventually re-derives the client's placement; the paired
  wait is the client's live state anyway. The identity+gen
  checks hold, so no foreign TCB is touched.
- **severity + trigger sketch:** note — a real but bounded
  ordering gap; same class as A-SCH-1-3's migrating-receiver
  handling, on a leg that lacks it.
- **owner suggestion:** the chained filter should check
  `!tcb.is_migrating` (and the fastpath the same) — a
  migrating next client falls through to the no-client arm or
  gets `push_send_front` restored like the receiver path.
  **Audit lane does not fix.**

#### F-IPC-1-13 — `SYS_WAIT` never arms the r15 deadline (`arm_ipc_timeout_from_frame` is only called from the four IPC doors), and `drain_expired_timer_events` covers only `BlockedOnSend|BlockedOnReceive` — a notification wait armed with a deadline silently never lapses; the fault-forward message carries `badge: 0` (kernel-internal provenance absent — the field is the channel's, the kernel is the producer) (note — the first arm is consistent-by-ABI, filed for the record)

- **surface:** `kernel/src/syscall/mod.rs` SYS_WAIT :2287-2343
  (`arm_ipc_timeout_from_frame` never called before
  `block_current(BlockedOnNotification)`); `kernel/src/sched/
  scheduler.rs` `drain_expired_timer_events` :2336-2346 (the
  state filter covers only `BlockedOnSend | BlockedOnReceive`
  — a `BlockedOnNotification` waiter could not lapse even if
  armed); `kernel/src/arch/x86_64/interrupts.rs` :660 +
  :678 — `badge: 0` + `ep.send(..., 0)`.
- **stream:** `SYS_WAIT` with `r15` set — per the ABI table
  (shared/src/syscall_abi.rs:64) SYS_WAIT's args don't carry
  r15, so a wrapper can't express it today.
- **reach:** not reachable through libveridian (the wrapper
  forces `r15 = 0`); a hand-rolled syscall site could arm it
  and wait forever with a live deadline bit that nothing
  consumes — `ipc_timed_out` never fires for
  `BlockedOnNotification` regardless.
- **bound analysis:** a non-lapsing wait is bounded by the
  object's own destroy drain (typed `SYS_ERR_OBJECT_DESTROYED`)
  — the leak is semantic only.
- **severity + trigger sketch:** note — consistency gap
  between the arm/drain coverage and the wait family;
  documented for the corrective lane.
- **owner suggestion:** arm the timeout in SYS_WAIT's
  `BlockedOnNotification` wait + extend the drain's state
  filter (or assert `frame.r15 == 0` at the door and document
  the refusal). **Audit lane does not fix.**

## C. Coverage matrix (surface × bound class — the IPC deliver machinery)

| surface | lifecycle/leak | ordering/fairness | race/class | silence/honesty |
|---|---|---|---|---|
| endpoint queues (push/pop/remove) | destroy drain sweeps + typed destroyed wake (conformant) | **pop head-advance writes foreign `prev` ungated — F-IPC-1-9** | bound+gen+state gates on every consume (conformant) | stale-link residue bounded + countered (conformant) |
| pending install/commit | `ipc_deadline=0` at commit disarms (conformant) | recheck→deposit→commit in one hold everywhere (conformant) | **`pending_send_error` armed for CALL, consumed only by SEND — F-IPC-1-2** | failed-deposit legs refuse loudly, never silent (conformant) |
| reply-chain pairing (`reply_owed`↔`reply_thread`) | `reply_owed.take()` consume + drop-on-refuse (conformant) | **fastpath reply leg skips `reply_thread` revalidation — F-IPC-1-6** | **`reply_thread` never cleared at delivery — F-IPC-1-5** | stale pair suppresses the cancel arm — F-IPC-1-5 |
| badge provenance | sender's committed badge at every slowpath consume (conformant) | deposit-time class stamps, not live-frame reads (conformant) | **fastpath chained arm delivers the server's own badge — F-IPC-1-3** | `out.badge` honest on 9/10 arms |
| cap-carrier deposit | all-or-nothing; staged `delivered[]` never leaks on Err (conformant) | resident-gate-then-narrow ordering (conformant) | **fastpath chained arm never deposits queued caps — F-IPC-1-4** | phantom `r9`/`r12` report off fastpath — F-IPC-1-4 |
| cancel/suspend/resume | `SYS_TCB_SUSPEND` unlinks first (conformant-by-design) | **Suspended mark lands mid-push; `block_current` refuses it — F-IPC-1-1** | **resume enqueues a running TCB — F-IPC-1-1** | **cancel consume lacks the sibling unlink — F-IPC-1-8**; cross-flag clearing asymmetric — F-IPC-1-10 |
| fault forward | delivered-arm pending commit honest (conformant) | **queued-forward undeliverable; fault_reply doesn't unlink — F-IPC-1-7** | parked-vs-forwarded races bounded by commit gates (conformant) | fault `badge: 0` — F-IPC-1-13 |
| timeout machinery | mark-side `(blocked_on,seq)` capture + bounded backlog + drop counter (conformant) | consume-side unlink heals dropped purges on 2/3 flags (conformant) | `reply_thread`-side REPLY revalidation gap — F-IPC-1-6 | SYS_WAIT unarmed + drain filter gap — F-IPC-1-13 |
| chained next-client picks | gen+state revalidation both paths (conformant) | **`is_migrating` skipped on both paths — F-IPC-1-12** | slowpath discriminates `is_syscall`; **fastpath doesn't — F-IPC-1-4** | same |

## D. Reproduction notes

- **F-IPC-1-1:** T calls `ipc_send(E)` with no receiver; on a
  second thread/core (or the same via preemption), admin issues
  `SYS_TCB_SUSPEND(T)` — for it to land inside the window,
  suspend's `CORE_QUEUES+THREADS` locks must interpose between
  T's `state = BlockedOnSend` write (:1144) and `prepare_
  waiter`'s lock (:99) — both inside T's CAP_SPACE hold, which
  suspend does not need. Observable: `SYS_TCB_SUSPEND` returns
  `Ok`, T keeps running (userspace visible), `SYS_TCB_RESUME(T)`
  enqueues a live TCB, a later `SYS_RECV` on E returns
  `u64::MAX` once, and T's send never lands. Host-replayable at
  the intrusive-queue level only.
- **F-IPC-1-2:** queue a `SYS_CALL` producer carrying a cap the
  receiver CSpace refuses (full/grantless); `SYS_RECV` pops it
  → deposit `Err` → producer's `ipc_call` returns
  `out.words[0] == 33` + phantom `extra_caps_count`.
- **F-IPC-1-3/-1-4/-1-6:** a server in a `ipc_reply_recv` loop
  with ≥2 queued clients on the same CPU hits the fastpath
  chained arm — `out.badge` equals the server's own cap badge
  (not the client's), a queued plain-SEND producer is
  reply-paired, and queued `cap_transfer` is never deposited.
- **F-IPC-1-5:** complete `ipc_call(S)`, then `ipc_recv(E2)`,
  then `SYS_TCB_SUSPEND` + `RESUME` on the client — the resumed
  recv returns the raw `frame.rax` (the syscall number) instead
  of `SYS_ERR_IPC_CANCELLED`.
- **F-IPC-1-7:** register a fault handler on E, fault a thread
  while the handler is not blocked on E — the handler's
  `SYS_RECV` returns `u64::MAX` and the fault record is gone.
- **F-IPC-1-8/-1-9:** suspend a linked waiter inside the
  F-IPC-1-1 window (or drop a deferred purge via the 16-slot
  bound), resume, observe the ghost-pop's `u64::MAX` at the
  peer and the truncated `prev` on the foreign queue.

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-IPC-1-1 | **critical** | suspend marks `Suspended` mid-push window; `block_current` refuses it → thread runs marked Suspended (cancel flag cleared as "stale"); resume enqueues the live TCB → same index schedulable on a second core |
| F-IPC-1-2 | **major** | `pending_send_error` armed for CALL producers but consumed only by SYS_SEND → fabricated `word0 = 33` reply + stale error detonating on a later send |
| F-IPC-1-3 | **major** | fastpath chained arm delivers `endpoint_cap.badge` (server's own cap) as the next client's sender badge — F-ULIB-1-1 evaded exactly once |
| F-IPC-1-4 | **major** | fastpath chained arm reply-pairs EVERY queued client (a plain send becomes a phantom call-wait) and never deposits its caps — silent cap drop + stale `r9`/`r12` report |
| F-IPC-1-5 | **major** | `reply_thread` never cleared at delivery → stale pair suppresses `suspend_thread`'s cancel arm on the next unrelated wait → untyped `frame.rax` resume (A-SCH-1-1 returns) |
| F-IPC-1-6 | **major** | fastpath reply leg skips `reply_thread == current` → stale `reply_owed` injects a forged reply into a client mid-call to a different server |
| F-IPC-1-7 | **major** | queued fault-forward parks Faulted while queue-linked → SYS_RECV revalidation can never pass → handler gets spurious MAX, fault lost |
| F-IPC-1-8 | minor | `take_ipc_wait_cancelled` lacks the sibling `remove_thread_from_ipc_queues` → cancelled-while-linked ghost pops |
| F-IPC-1-9 | minor | four `pop_*` head-advance sites write foreign `next.prev_blocked = None` ungated — sch-r1-corr gate missed exactly these |
| F-IPC-1-10 | note | wake-flag consume matrix asymmetric (cancelled survives timeout/destroy; destroyed survives cancel) — latent under current arms |
| F-IPC-1-11 | note | dead non-CALL reply arm echoes server r8/r10/r12/r14 into the client frame + `tx_frame.rsi`-as-out-ptr write; live arm's r14 echo is ABI-dead |
| F-IPC-1-12 | note | chained next-client picks skip `is_migrating` on both paths |
| F-IPC-1-13 | note | SYS_WAIT never arms the r15 deadline + the drain's state filter can't cover it anyway; fault-forward carries `badge: 0` |

## F. Context register (documented, sanctioned, bounded — not findings)

- **No `SYS_REPLY_SEND` exists** — replies are delivered by the
  `SYS_REPLY_RECV` reply leg exclusively; the ABI table
  (shared/src/syscall_abi.rs:73-74) confirms the two-door
  shape. "REPLY_SEND" in the commission maps onto the reply leg.
- **Two parallel delivery implementations** — the slowpath
  doors (mod.rs) and `try_fastpath_lookup`
  (arch/x86_64/syscall.rs:304-939) — are intentional (the
  fastpath handles the `r10==0 && r9==0 && r15==0`+door-specific
  registers-zero case and falls back on anything richer); every
  divergence between them is a real leg-coverage question, which
  is why F-IPC-1-3/-1-4/-1-6 are filed separately rather than
  collapsed.
- **Lock order CAP_SPACE → CORE_QUEUES → THREADS** observed at
  every combined site (`ipc_deposit_and_commit`,
  `remove_thread_from_ipc_queues`, destroy drain); the timer
  IRQ's purge runs post-queue-lock with a bounded defer
  (a-sch-corr shape intact). `suspend_thread` takes
  CORE_QUEUES+THREADS *without* CAP_SPACE — that is the exact
  property that lets F-IPC-1-1's window exist.
- **One thread = at most one wait queue** — `prev_blocked`/
  `next_blocked` are shared across endpoints and notifications;
  the block paths enforce it, not the links — F-IPC-1-8/-1-9
  are the arms where residue survives.
- **`endpoint_cap.badge` in the fastpath is the CURRENT
  thread's cap** — correct for the CALL arm (:539, caller's
  badge to receiver) and wrong for the chained arm (:926, the
  server's own cap where the client's badge belongs).
- **`frame.rax` pre-write `0` on SYS_SEND queue** (mod.rs:432)
  — the designed "delivered" default a clean wake returns;
  F-IPC-1-1 is the arm that makes it a lie.
- **Fault forwards carry `badge: 0`** — the kernel is the
  producer; the handler's provenance channel is uninformative
  by design (named, F-IPC-1-13's second arm).
- **Deferred-purge bound 16 + collect bound 8** —
  `DROPPED_IPC_PURGES` counts drops (sched:2224/:2234/:2362);
  the consume-side unlink is the designed recovery (except in
  the cancel consume — F-IPC-1-8).

## G. Gaps (named honestly)

- **No TCG leg exercises the suspend window or the fastpath
  chained arms on-metal** — F-IPC-1-1's race is provable from
  the lock-shape and state-set membership alone (suspend takes
  no CAP_SPACE; `block_current`'s allowed set is missing
  `Suspended` — both source-visible); the double-execution leg
  needs a cross-cpu steal — unstageable on the single-core TCG
  harness in-tree.
- **F-IPC-1-4's cap-drop requires a queued cap-carrying
  producer + a fastpath reply_recv** — the in-tree service loops
  all go through `ipc_call` (CALL producers), and the fastpath
  refuses `r9 != 0` replies — the plain-SEND-with-caps client is
  a real ABI path but thin in-tree usage.
- **`is_migrating` is never set true in host tests** — the
  chained-pick skip (F-IPC-1-12) is provable by source
  comparison, not by a fire.
- **`r01b-runtime-ipc` and `pi-inheritance` are off in the
  default build** — the injection points and donation edges are
  audit-visible but not live in shipped images; conformant
  notes cite the non-PI arms only.
- **`init/`/`user/` consumers were audited only as far as the
  IPC contract touches them** (the fault-handler register, the
  registry's badge gates) — read-only for reach; the lane's
  permission covers kernel/src read-only.

## H. Recommendations (corrective lane shapes)

- **F-IPC-1-1 →** `block_current` admits `Suspended` and
  *preserves* the external mark (don't overwrite with the
  param): the suspend's park completes atomically with the
  thread's own block — `resume_thread` can then never enqueue a
  live TCB. Independently: `suspend_thread`'s `BlockedOn*` arm
  runs `remove_thread_from_ipc_queues` inside the same hold
  (closing the SYS_TCB_SUSPEND door's unlink→mark gap), and
  `prepare_waiter`'s flag clear becomes instance-aware (compare
  `ipc_block_seq` — the armed flag dies with its wait, not at
  the next push). Either alone bounds the lie; both close it.
- **F-IPC-1-2 →** consume `pending_send_error` in the SYS_CALL
  resume chain (the :438 shape) — or route the typed error
  through `is_syscall`'s commit arm so a failed reply-capable
  deposit reports on the reply channel it created.
- **F-IPC-1-3 →** `target_rdi = next_client_entry.tcb.ipc_badge`
  — the slowpath's provenance — in the chained arm.
- **F-IPC-1-4 →** compute `is_syscall` (`next_frame.rax ==
  SYS_CALL`) and reply-pair only calls — plain sends unblock
  — and refuse the arm to slowpath when
  `ipc_message.info.extra_caps != 0` (the fastpath has no
  deposit leg; silent drop is worse than slowpath latency).
- **F-IPC-1-5 →** clear `reply_thread` at reply delivery inside
  the commit closure (free — the peer lock is already held)
  + key the :3028 gate to the live `ipc_block_seq`.
- **F-IPC-1-6 →** add `client.reply_thread == Some(current_idx)`
  to the fastpath's reply gate (restore `reply_owed` + `return
  0` on mismatch — the :594/:608/:614/:627 shape already
  exists).
- **F-IPC-1-7 →** `handle_user_fault`'s `Blocked` arm unlinks
  the just-queued node before `block_current(Faulted)` —
  deliver the fault via `pending_ipc` semantics or park the
  faulted thread detached; `fault_reply_thread` gains the
  field-clear parity (`reply_thread`, `reply_owed`, queue
  links via `remove_thread_from_ipc_queues`).
- **F-IPC-1-8 →** `take_ipc_wait_cancelled` gains the sibling
  `remove_thread_from_ipc_queues(idx)` call.
- **F-IPC-1-9 →** gate the four pop head-advance `prev_blocked`
  writes on `next`'s `bound_here` — the check
  `unlink_ordered_already_locked` :384-387 already carries.
- **F-IPC-1-10 →** symmetric clear (each consume clears the
  other two flags) or a comment binding the asymmetry to the
  push-side clear invariant.
- **F-IPC-1-11 →** the non-CALL arm refuses (consume the owed
  binding + MAX) rather than echoing server registers; drop
  `tx_frame.r14 = frame.r14` from both arms.
- **F-IPC-1-12 →** `!is_migrating` in both chained filters —
  restore via `push_send_front` like the receiver path
  (:3307).
- **F-IPC-1-13 →** arm + cover `BlockedOnNotification` in the
  drain, or refuse `r15 != 0` at the SYS_WAIT door and document
  it.

## I. Verdict

**`findings-filed` — `1c/6M/2m/4n`.** The IPC surface's hardened
layers hold where prior cycles installed them: the sch-corr
identity binding (`blocked_on` + `ipc_block_seq` at every
push/pop/remove/purge) is genuinely load-bearing and complete on
the endpoint's own machinery; the cap-r1-corr resident-vs-
delivered ordering is intact in `deposit_ipc_caps_leg`; and the
a-ulib-corr badge provenance is verified in every *slowpath*
consume arm. The evasion hunt is where this cycle lands: the
arch fastpath is a parallel delivery implementation that
re-implements pop, pair, deposit, and badge-write — and three of
its arms carry the pre-fix semantics (wrong badge to the chained
client, unconditional reply-pairing of non-call producers, no
cap deposit, no reply-target revalidation). The single critical
is the suspend→block_current refusal → resume-duplicate chain:
a `Suspended` mark is neither honored by `block_current` nor
stabilized by `suspend_thread`'s arm, and `resume_thread`'s
push has no `q.current` check — same TCB, two cores, one kernel
stack.
