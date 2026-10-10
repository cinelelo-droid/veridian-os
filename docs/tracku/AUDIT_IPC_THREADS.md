# AUDIT_IPC_THREADS -- lane w25-audit-ipc-threads

RECORD-ONLY deep static audit of the IPC + thread-lifecycle spine at
`wave1/integration` tip `4ece2db3b` (the merge of rev-w25-audit-pmm-cdt).
Zero `kernel/src` production bytes; all records land on the lane surfaces.

* Scope: `kernel/src/ipc/**` (endpoint, notification, buffer, message),
  `kernel/src/sched/**` (scheduler, tcb state machine, sc/pi/placement/
  timer_rearm), the send/recv/call/reply/reply_recv/nb* door arms +
  SYS_SIGNAL/SYS_WAIT + SYS_TCB_SUSPEND/RESUME/DELETE + SYS_PROCESS_EXIT
  in `kernel/src/syscall/mod.rs`, and the cap-space IPC consult/remove/
  deposit-commit interiors in `kernel/src/cap/space.rs`.
* Lane: `lane/w25-audit-ipc-threads`, pin module
  `kernel/tests/r01a-host/src/r_audit_ipc_threads.rs`.
* Method: end-to-end reads of the queue/link/state spine plus
  line-level tracing of every wake/mark/sweep/consume pairing; every
  finding carries file:line sites, a concrete failure sequence, an
  honestly-conditioned impact, a proposed correction, and a confidence
  (high = the mechanism was verified in source, not inferred).

**VERDICT: 0c / 2M / 2m / 0n**

Severity legend: c = critical, M = major, m = minor, n = nit.

## Census

Scope spine: 15 files, 21,624 lines -- `kernel/src/ipc/*` (5 files,
2,355), `kernel/src/sched/*` (8 files, 8,912),
`kernel/src/syscall/{mod,helpers}.rs` (2 files, 10,357).
Deep-walked end to end: `ipc/endpoint.rs` (1,591), `ipc/notification.rs`
(480), `sched/tcb.rs` (674), `sched/scheduler.rs` (6,482; the whole
IPC/state spine -- block/unblock/suspend/resume/delete/fault-reply/
timer-drain/consume legs/commit arms/do_switch/execute_switch/exit
machinery), the `syscall/mod.rs` IPC door arms + reply leg, and the
cap-space interiors `remove_thread_from_ipc_queues` /
`purge_ipc_waiter` / signal-delivery legs / deposit-commit holds.
Targeted interiors only: `ipc/{buffer,message,mod}.rs` (message format +
buffer binding), `sched/{mod,pi,pi_selftest,placement,sc,timer_rearm}.rs`
(ThreadEntry/CoreQueue/commit-window self-tests; placement+PI+idle
internals skimmed), `syscall/helpers.rs`, the arch fastpath commit site
(`arch/x86_64/interrupts.rs` ~991).
Host-side census at pin point: TRACK-U rows 1,209; lib.rs `pub mod`
decls 1,422; whole-tree `fn defect_` sites 1,384 + this module's own;
`kernel/src` dir_loc 172,843.

## Prior-lane boundaries (not re-reported)

F-IPC-1/F-IE-1 (idx-only wakes, gen-checked by fix-ipc-signal-wake --
MERGED), F-SYS2-1/5/6 (commit->effect ordering -- MERGED), F-FE-*/F-FER-*
(fault entry, incl. F-FER-6's deliberate single-slot PendingFault --
MERGED), F-SCHED-* (scheduler SMP/timer surfaces -- MERGED),
F-VSM-REV-2 (unmap-Err unmap arms -- MERGED), F-IE-2/F-IE-4 (RULED),
F-IE-3 (`Notification::signal()` drops the popped generation -- OPEN,
latent; bounded, not re-litigated). The findings below are residual gaps
the named heals did not cover; where a finding touches a healed
mechanism the boundary is named inline.

## Findings

### F-IT-1 -- M: resume of a suspended reply-waiter reports a phantom success and leaks the pairing

Sites:

* `kernel/src/sched/scheduler.rs:3978` -- the suspend cancel arm is
  skipped when `reply_thread.is_some()` (commit-evidence gate).
* `kernel/src/sched/scheduler.rs:4096-4110` -- `resume_thread_inner`:
  Suspended->Ready + enqueue, no IPC consult at all.
* `kernel/src/syscall/mod.rs:5277-5290` -- the SYS_CALL resume
  consume chain ends in `read_volatile(&frame.rax)` when nothing
  stands.
* `kernel/src/syscall/mod.rs:383-394` -- the reply leg's discard arm
  tears the pairing only for a Suspended client (or clears it
  silently for any other state).
* `kernel/src/sched/scheduler.rs:3455-3470` -- `wake_reply_waiters_of`
  sweeps only `BlockedOnReceive | Suspended` reply-waiters.

Failure sequence:

1. Client C runs SYS_CALL to server S; the deposit commits;
   `C.reply_thread = Some(S)` (mod.rs:5272) and C parks queue-less in
   `BlockedOnReceive` -- the reply wait never occupies an endpoint
   queue node.
2. SYS_TCB_SUSPEND(C): the `BlockedOnReceive` arm matches,
   `q.current != C`; the gate at :3978 sees `reply_thread.is_some()`
   and does NOT arm `ipc_wait_cancelled`; C is marked Suspended; the
   gen-pinned unlink no-ops (no links); `wake_reply_waiters_of(C)`
   sweeps C's own clients. The pairing survives by design
   (F-IPC3-REV-2: a suspended client keeps `reply_thread` so a later
   reply can still resolve it).
3. SYS_TCB_RESUME(C): Suspended->Ready; no consult of
   `reply_thread`/`pending_ipc`/`ipc_*` flags anywhere in
   resume_thread_inner or the door.
4. C resumes inside its SYS_CALL frame: `ipc_timed_out`,
   `ipc_object_destroyed`, `ipc_wait_cancelled`, `ipc_reply_lost` all
   false; `pending_ipc` none; `pending_send_error` none; the
   fallthrough returns `core::ptr::read_volatile(&frame.rax)` -- the
   untouched saved syscall number -- as the reply word0. The caller
   receives a phantom "success" indistinguishable from a real reply.
5. Residue while C runs: `C.reply_thread = Some(S)` stays armed and
   `S.reply_owed = Some(C)` still stands. (a) S replies: the reply
   leg's revalidation fails on C's state; the discard arm clears
   `C.reply_thread` without arming `ipc_reply_lost` (that flag arm is
   Suspended-only, :386-389) -- the real reply is dropped silently
   and the phantom stands. (b) S dies or is suspended first:
   `wake_reply_waiters_of` requires `BlockedOnReceive | Suspended`,
   so a Running/Ready C is skipped and `C.reply_thread` survives S's
   death indefinitely; when S's slot index is later reused and that
   occupant is swept as a dying/suspended server, C's bare-index
   `reply_thread == Some(idx)` matches the NEW occupant and arms
   `ipc_reply_lost` on whatever unrelated wait C is then parked in --
   a spurious SYS_ERR_IPC_REPLY_LOST plus the consume's
   identity-gated unlink of C's real queue node.

Impact: an IPC call cancelled by suspend reports a garbage "reply"
to userspace; the live pairing then either eats the server's real
reply or poisons a future unrelated wait with a stale bare-index
binding. Conditioned on suspending a CALL client while it
reply-waits and resuming it before the server resolves -- both
doors are real ABI (`SYS_TCB_SUSPEND`/`SYS_TCB_RESUME`).

Proposed correction: make resume honest about a standing IPC
pairing -- `resume_thread_inner` (or the SYS_TCB_RESUME door)
consults `reply_thread`/`pending_ipc` before marking Ready: when a
reply pairing still stands, either refuse the resume (the suspended
wait stays owned by the reply-lost resolution) or arm
`ipc_reply_lost` + clear `reply_thread` under the same hold so the
door returns the typed error and the residue dies there. Symmetric
hardening, not required: suspend may arm `ipc_wait_cancelled` even
when `reply_thread` stands -- a pairing is a debt, not a
resolution; the consume gate already prefers a real commit.

Confidence: high -- every step verified line-by-line in source.

### F-IT-2 -- M: `reply_owed` is a single-slot bare-index debt silently overwritten by the next call pairing

Sites:

* `kernel/src/syscall/mod.rs:186` (`pair_pending_call`), :5226,
  :5336, :1203, :1821, :5893, :6245 -- every
  `tcb.reply_owed = Some(...)` assign is unconditional; no site
  anywhere consults `reply_owed.is_none()`.
* `kernel/src/syscall/mod.rs:345-349` -- the reply leg consumes the
  debt via `reply_owed.take()`.

Failure sequence:

1. Client C1 calls S; the pairing arms `S.reply_owed = Some(C1)` and
   `C1.reply_thread = Some(S)`.
2. Before replying, S consumes a second call's pairing -- a pipelined
   SYS_RECV loop, a SYS_REPLY_RECV ordering that consumes the next
   pending before the reply leg, or a second queued CALL producer
   delivered on the next receive -- and the pairing arm overwrites
   `S.reply_owed = Some(C2)` unconditionally. There is no queue, no
   overflow marker, no displaced-client consult.
3. S replies: `reply_leg` takes the standing debt -- now C2 -- and
   delivers C1's response (payload + deposited cap slots) to C2.
   C1 keeps `reply_thread = Some(S)` and waits: nothing owes it a
   reply any more, no flag was armed, and a later reply finds the
   debt empty or naming another client.
4. C1 resolves only at its own deadline (SYS_ERR_IPC_TIMEOUT on a
   call whose reply went to the wrong client) or waits forever
   unbounded; the F-IT-1 residue class applies if it is suspended or
   deleted meanwhile.

Impact: reply misdelivery across clients -- including cap slots the
deposit leg already installed for the reply -- plus an orphaned
caller that never resolves. Conditioned on a server letting a second
call pair while a reply debt stands (pipelined servers, batching
loops, two racing callers).

Proposed correction: never overwrite a standing debt -- the pairing
arms gate on `reply_owed.is_none()`; on a busy debt either defer the
second pairing (the producer stays queued, its reply capability
unspent) or widen `reply_owed` into a small bounded list. At minimum
the overwrite must arm `ipc_reply_lost` on the displaced client so
it resolves to a typed error instead of an indefinite wait.

Confidence: high -- all six assign sites verified unconditional;
no busy-debt guard exists anywhere in the tree.

### F-IT-3 -- m: SYS_RECV resume destructively takes `pending_ipc` before consulting `take_ipc_notified`

Sites:

* `kernel/src/syscall/mod.rs:1323-1338` -- `take_pending_ipc` runs at
  :1323-1325 (destructive: the slot is cleared); the
  `take_ipc_notified` consult runs at :1338 and, when armed, returns
  the signal word -- the already-taken pending is dropped.
* `kernel/src/sched/scheduler.rs:3403-3416` -- the notified consume
  clears only `ipc_notified` + `notification_bits`; it does not
  restore or report the pending it displaced.

Failure sequence: a wait that resolves with both `pending_ipc` and
`ipc_notified` standing loses the committed delivery: the message
(and the cap slots the deposit leg already installed into the
receiver's cspace) vanish with no typed error on either side -- the
sender completed, the receiver reports only the signal word. Today
the coexistence is closed by ordering: every delivery path clears
`blocked_on` at the pop before the commit, and
`bound_endpoint_wait` (notification.rs:106-125) requires
`blocked_on == Some(Endpoint)` -- so a bound signal never arms while
a commit is in flight on the same wait. That ordering is
load-bearing and unasserted: any future deposit path that commits
onto a still-linked waiter, or a torn residue that leaves both
standing, drops a committed message silently.

Impact: silent loss of a delivered message + cap transfer.
Conditioned on the pending+notified coexistence, which no current
producer reaches -- recorded as a latent ordering assumption, not a
live path.

Proposed correction: consult `take_ipc_notified` before the
destructive `take_pending_ipc`, or restore/refund the taken pending
when the signal class wins; pin the exclusivity in code (the consume
should observe both standing and fail loudly) rather than only in
the comment at :1333-1337.

Confidence: mechanism verified at the consume sites; reachability
conditioned -- honest m.

### F-IT-4 -- m: pop-family truncation arm orphans the live tail on an erased entry

Sites:

* `kernel/src/ipc/endpoint.rs:547-549` (pop_send) and
  `kernel/src/ipc/endpoint.rs:778-781` (pop_recv) -- the erased-entry
  `else` arms; the skip/advance arms' own head+tail writes are legit
  last-node empties and are NOT the defect.
* `kernel/src/ipc/notification.rs:277-279` (pop_wait).

Failure sequence: when the head node's `THREADS[idx]` entry is
`None` (a TCB slot erased while still queue-linked), the pop writes
BOTH `head = None` and `tail = None` and returns. Every live waiter
linked behind the dead node is orphaned -- never popped, never
woken, invisible to `queue_lengths`; an unbounded waiter parks
forever. The orphaned nodes keep `prev_blocked`/`next_blocked`/
`blocked_on` residue naming the dropped prefix, so a later `push_*`
splices a new waiter against stale links and grafts the corruption
forward. Note the asymmetry: the foreign-bound (`!bound_here`) arm
sheds ONLY the head cursor precisely because a stale node's links
are live elsewhere (:561-568); the erased-entry `else` arm instead
writes `head = None` AND `tail = None` unconditionally -- the dead
entry's `next_blocked` is unreadable, so the arm guesses the queue
empty where a bounded reclaim walk (or an unlink-before-free
invariant making the state unreachable) would contain the damage to
the dead node.

Impact: queue-wide lost wakeup + a stale-link corruption seed.
Conditioned on a `ThreadEntry` erased while still queue-linked --
the gen-pinned purge backstops cover the normal paths, so this is
defense-in-depth reachability: a torn state the heals prevent is
converted into a queue-wide orphaning instead of being contained to
the dead node.

Proposed correction: shed only the dead node -- advance `head` to
`next` exactly as the foreign-bound arm does (never write
`tail = None` while live nodes remain reachable), or bound-walk the
chain clearing each orphaned node's links.

Confidence: mechanism verified verbatim; conditioned reachability --
honest m.

## Coverage / limitations

| Surface | Depth | Notes |
|---|---|---|
| kernel/src/ipc/endpoint.rs (1,591) | deep | queues/pops/pushes/remove_thread/send/receive/send_fault/nb*/PendingFault |
| kernel/src/ipc/notification.rs (480) | deep | word semantics, wait queue, bound consult, signal_and_consume |
| kernel/src/ipc/{buffer,message,mod}.rs (284) | targeted | message format + buffer binding contract only |
| kernel/src/sched/tcb.rs (674) | deep | ThreadState, Tcb IPC fields, PendingIpc, BlockedOn |
| kernel/src/sched/scheduler.rs (6,482) | deep on the IPC/state spine | block/unblock/suspend/resume/delete/fault-reply/drain/consume/commit/do_switch/execute_switch/exit machinery; AP-idle + migration internals skimmed |
| kernel/src/sched/{mod,pi,pi_selftest,placement,sc,timer_rearm}.rs (2,436) | targeted | ThreadEntry/CoreQueue + commit-window self-tests; placement/PI/idle internals skimmed |
| kernel/src/syscall/mod.rs (9,674) | deep on IPC arms | SEND/RECV/CALL/REPLY_RECV/REPLY/NB*/SIGNAL/WAIT + TCB_SUSPEND/RESUME/DELETE + PROCESS_EXIT + reply leg; other arms skimmed |
| kernel/src/syscall/helpers.rs (683) | skimmed | cptr lookup + frame plumbing |
| kernel/src/cap/space.rs | targeted interiors | remove_thread_from_ipc_queues, purge_ipc_waiter, signal-delivery legs, deposit-commit holds, destroy drains |
| kernel/src/arch/x86_64/interrupts.rs | targeted | IPC fastpath commit site (~991) |

Not audited in depth: scheduler placement/steal internals, PI
donation propagation, AP idle loop, migration mailbox state machine
(the F-SCHED-* lane's surface), cap-space destroy/reg internals
beyond the IPC consult, usermode ABI validation layers, TCG/boot
harness behavior.

## Recommended fix order

1. F-IT-1 -- the suspend/resume reply-waiter hole produces a
   user-visible phantom success; it also seeds the stale bindings
   the other findings' residue rides on.
2. F-IT-2 -- the single-slot `reply_owed` clobber needs a busy-debt
   gate (cheap; stops the wrong-caller reply + orphan).
3. F-IT-3 -- reorder the consume (or restore the pending) before any
   new deposit path can exercise the coexistence.
4. F-IT-4 -- narrow the truncation arm to a cursor shed; queue
   integrity hardening.

## Honest negatives (checked and held)

* The bound-signal consult (`bound_endpoint_wait`,
  notification.rs:106-125) is airtight: generation + dying +
  `BlockedOnReceive` + no `reply_thread` + all four error flags
  clear + `bound_notification` symmetry + `blocked_on == Endpoint`
  -- a bound signal can never deliver onto a torn or non-endpoint
  wait.
* `reply_owed` stale-after-client-teardown is benign: the next
  pairing overwrites it and the reply leg's revalidation refuses a
  non-waiting occupant -- no cross-incarnation delivery is
  reachable.
* `commit_pending_ipc`/`commit_reply_link`/the reply commit
  re-derive generation + expected state + `!ipc_timed_out` inside
  the commit hold and disarm `ipc_deadline` under the same hold --
  no commit can land on an expired or reincarnated wait.
* The timer drain's (deadline, wait_seq, generation) triple key plus
  the deferred `q.current` consult means a stale TimerEvent can
  never mark a live wait or ghost-enqueue a still-current thread.
* Every typed-error consume clears the sibling wake flags and runs
  the identity-gated `remove_thread_from_ipc_queues` -- the wake
  classes are mutually exclusive by enforcement, not by claim.
* Suspend/resume/delete all refuse the pre-block `q.current` window
  -- a published-but-unparked blocked state can never be marked
  Suspended or dying mid-window.
* The pop arms skip dying and foreign-bound nodes with
  identity-gated neighbour writes -- foreign live links are never
  spliced.
* The reply leg's in-hold recheck (`reply_target pairing torn before
  IPC commit`) + the effect-side `reply_thread = None` make the
  sweep-vs-commit serialization airtight both directions.
* Suspend's commit-evidence gate not consulting `ipc_notified` is
  self-correcting: the cancel consume refuses the flag when the
  bound-signal delivery stands.
* `block_current` declines to park when a wake already landed (the
  state gate) -- the check-then-block lost wakeup is closed.
* SYS_WAIT carries no deadline ABI (r15 refused) and consults
  `notification_bits` directly -- the QueueWaiter arm needs no
  deadline/flag clears.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
<wt>/kernel/tests/r01a-host/Cargo.toml --lib r_audit_ipc_threads`
(green pins + red-by-design defect pins) + `bash
tools/check-abi-freeze.sh` + `rustfmt --edition 2021` own file +
US-ASCII on added files -- verbatim tails in
`kernel/logs/solo-integration/audit-ipc-threads.cmd.txt`.
