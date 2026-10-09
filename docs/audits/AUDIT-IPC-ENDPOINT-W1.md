# AUDIT-IPC-ENDPOINT-W1 -- lane card

Lane `w25-audit-ipc-endpoint`, branch
`lane/w25-audit-ipc-endpoint`, record-only deep audit
of the IPC endpoint core in `kernel/src` at
wave1/integration tip `42083ca8f`. Zero production
bytes authored.

## Artifacts

- Audit doc: `docs/audits/AUDIT-IPC-ENDPOINT-W1.md` (this file)
- Findings: `docs/tracku/reviews/w25-ipc-endpoint.md`
- Lane card: `docs/tracku/AUDIT_IPC_ENDPOINT_W1.md`
- Pins: `kernel/tests/r01a-host/src/r_audit_ipc_endpoint.rs`
- TRACK-U: `| audit-ipc-endpoint |` (END row)
- Sidecar: `kernel/logs/solo-integration/audit-ipc-endpoint.cmd.txt`
- Evidence: `kernel/logs/audit-ipc-endpoint/`
  (`wake-sites.txt`, `blocked-on-writes.txt`,
  `reply-slot-sites.txt`, `queue-commit-sites.txt`)

## Verdict

**0c/0M/1m/3n.** All four claimed heals re-derive
TRUE at the pin SHA. The one substantive residual is
F-IE-1 (m): five IPC-family arms still call the
idx-only `unblock_thread` after destructuring `..`
past a generation the delivery machinery already
resolved -- the F-IPC-1 wake shape, unhealed on the
peripheral paths (IRQ-drain notification delivery,
domain-fault owner signal, fault-forward post-commit
wake). F-IE-2 (n): `reply_owed` is overwritten
unconditionally on a second CALL delivery; the
orphaned caller waits until timeout/teardown with no
typed-loss arm (seL4-faithful shape). F-IE-3 (n):
`Notification::signal()` drops the popped generation
(dead path on doors; latent). F-IE-4 (n): the
reclaim-thread wake at space.rs:1615 is idx-only by
design and verified safe-by-lifecycle (cap-unreachable
thread, never deleted).

## Method

Static analysis at `42083ca8f`; every claim is a
file:line read, no speculative execution evidence.
Coverage is the deliverable: the tables below
enumerate every audited site class.

## Heal re-verification (merged fixes)

| heal | claimed shape | verified at tip | cite |
|---|---|---|---|
| F-IPC-1 (wake without generation) | door wakes carry `(idx, generation)` and are committed atomically | heal re-verified: `unblock_thread_if_generation(receiver.idx, receiver.generation)` at mod.rs:918 / mod.rs:1587; SignalDelivery carries generation; commit fns revalidate in-hold | scheduler.rs:3331, space.rs:967 |
| F-TCB-DEEP-1 (generation-free reply wake) | `wake_reply_waiters_of` collects (idx,generation) pairs then wakes generation-exactly | heal re-verified | scheduler.rs:3185-3226 |
| F-SYS2-1 (unlink-before-fallible-op on suspend) | suspend commits first, then gen-pinned unlink inside the same hold | heal re-verified: `suspend_thread` at mod.rs:3125 precedes `remove_thread_from_ipc_queues_if_generation` at :3127; scheduler-side refuse-list + post-hold generation re-check | scheduler.rs:3618-3760, 3443 |
| F-SYS2-5 (~13 commit->unblock idx-only sites) | all door-path wakes generation-exact or admit-gated | heal re-verified: unblock_thread_if_generation call sites: 25 (mod.rs 23 + scheduler.rs internal 2); refused-sender sweep uses `unblock_thread_if_pending_send_error` (4 sites) | scheduler.rs:3343 |

Residual from the F-IPC-1 class: see F-IE-1.

## (a) blocked_on transition + queue unlink/insert census

blocked_on write census: 16 sites via
`entry.tcb.blocked_on = ` (one further Some() arm is
line-wrapped at notification.rs:218). Every Some()
stamp is an identity binding to the queue being
entered; every None is a dequeue/cancel/arm clear.
No write bypasses the binding contract.

| site | write | context |
|---|---|---|
| endpoint.rs:106 | `= None` | prepare_waiter refuse arm |
| endpoint.rs:118 | `= Some(BlockedOn::Endpoint(self.self_handle))` | prepare_waiter bind (the ONLY Endpoint stamp) |
| endpoint.rs:415 | `= None` | unlink_ordered_already_locked pop clear |
| endpoint.rs:519 / endpoint.rs:545 | `= None` | pop_send loop clears |
| endpoint.rs:747 / endpoint.rs:779 | `= None` | pop_recv loop clears |
| endpoint.rs:953 / endpoint.rs:981 | `= None` | pop_*_already_locked clears |
| endpoint.rs:1063 / endpoint.rs:1092 | `= None` | remove_from_queue / remove_thread clears |
| endpoint.rs:1168 | `= None` | remove_thread clear |
| notification.rs:199 / notification.rs:315 / notification.rs:397 | `= None` | pop_wait / remove_thread clears |
| notification.rs:218 | `= Some(BlockedOn::Notification(self.self_handle))` | wait() bind (the ONLY Notification stamp) |
| scheduler.rs:4823 | `= None` | slot reuse / teardown clear |

Queue op sites (all bound-checked: pushes verify
`blocked_on == self_handle` via `is_bound_here` /
`cursor_bound_here` / `*_bound_from_head`; pops
capture `(idx, generation)` into `PoppedPeer` and
refuse dying/suspended/binding-mismatched nodes):

| site | op | discipline |
|---|---|---|
| endpoint.rs:98 | prepare_waiter | binds + refuses dying/Suspended/ipc_wait_cancelled |
| endpoint.rs:132,143,160,186 | is_bound_here / cursor_bound_here / last/first_bound_from_head | binding predicates |
| endpoint.rs:208 / endpoint.rs:255 | push_send / push_send_front | bound-checked tail/head insert |
| endpoint.rs:377 | unlink_ordered_already_locked | gen+state pop on delivered node |
| endpoint.rs:419 | pop_send | generation-capturing loop w/ bound+dying gates |
| endpoint.rs:564 / endpoint.rs:613 | push_recv / push_recv_front | bound-checked |
| endpoint.rs:650 | pop_recv | generation-capturing loop |
| endpoint.rs:885 / endpoint.rs:995 | pop_recv_already_locked / pop_send_already_locked | caller-hold pop w/ gen capture |
| endpoint.rs:1104 | remove_from_queue | membership walk + identity-gated neighbour splice |
| endpoint.rs:1174 | remove_thread | identity-gated unlink |
| endpoint.rs:1273 | send | stamps ipc_message/ipc_badge + BlockedOnSend then push_send |
| endpoint.rs:1300 | receive | reads popped sender's msg/badge; BlockedOnReceive + push_recv |
| endpoint.rs:1331 / endpoint.rs:1355 | send_nb / receive_nb | no write on empty (no-block forms) |
| notification.rs:106 | bound_endpoint_wait | returns (idx, bound_gen, endpoint handle) after flag consult |
| notification.rs:262 | pop_wait | generation-capturing pop |
| notification.rs:325 | remove_thread | identity-gated unlink |
| notification.rs:404 | signal | F-IE-3: drops popped generation (`peer.idx` only) |
| notification.rs:440 | signal_and_consume | returns SignalConsume carrying generation |
| notification.rs:467 | wait | binds BlockedOn::Notification + push |

idx-only vs generation-checked verdict for (a):
every queue unlink/insert consults the `blocked_on`
binding; every pop that hands a thread to a commit
carries its generation. No idx-only queue op exists.

## (b) commit -> effect pairs (effect reachable after generation change)

| commit | effect site | guard |
|---|---|---|
| scheduler.rs:3267 `commit_pending_ipc` | state->Ready + queue move | gen + state + !timed_out revalidated under CORE_QUEUES+THREADS |
| scheduler.rs:3293 `commit_reply_link` | reply_thread pairing | gen + state revalidate in-hold |
| scheduler.rs:3353 `unblock_thread_inner_pred` | Ready + push_ready_back | gen + admit predicate + dying under CORE_QUEUES+THREADS |
| scheduler.rs:3238 `wake_with_object_destroyed` | Ready + ipc_object_destroyed | generation-exact |
| scheduler.rs:3443 `remove_thread_from_ipc_queues_if_generation` | unlink | generation-exact consult |
| scheduler.rs:3185 `wake_reply_waiters_of` | wakes all reply waiters of a server | (idx,generation) pair per waiter (F-TCB-DEEP-1) |
| space.rs:12959 `ipc_deposit_and_commit` | msg/badge/cap deposit + state commit | atomic peek->pop->commit under CAP_SPACE |
| space.rs:12997 `ipc_reply_deposit_and_commit` | reply deposit | same atomic shape |
| space.rs:13187 / space.rs:13325 `ipc_endpoint_send_window_checked` / `ipc_endpoint_recv_window_checked` | window delivery | atomic peek->pop under CAP_SPACE |
| space.rs:13291 `ipc_skip_refused_senders` | dequeue -> pending_send_error stamp | admit gate: `unblock_thread_if_pending_send_error` |
| space.rs:13938 `remove_thread_from_ipc_queues` | teardown unlink | blocked_on-dispatched + full-table fallback |
| space.rs:14210 `signal_deliver_legs` | notification splice | re-consults (idx,gen,ep) in-hold before pop |
| mod.rs:918 / mod.rs:1587 commit->wake | `unblock_thread_if_generation(receiver.idx, receiver.generation)` | gen-exact (F-IPC-1/F-SYS2-5 heal) |

Residual: five commit->wake effects that keep the
idx-only form -- F-IE-1 (below).

## (c) badge minting/verification

- Mint: `capability.rs:473` `Capability::mint` writes
  the badge word; `space.rs:3619 / space.rs:14618`
  `mint_cap_to_cnode_slot` installs minted copies;
  retype/mint paths keep the badge immutable after
  mint (no post-install rewrite found).
- Send stamp: `endpoint.rs:1273` `send(msg, badge)`
  stamps `entry.tcb.ipc_badge`; mod.rs:5503 passes
  `endpoint_cap.badge`; fastpath arch/syscall.rs
  arms deposit `delivered.badge = endpoint_cap.badge`
  (mod.rs:5082 / mod.rs:5205 / mod.rs:5248,
  `tcb.ipc_badge` stamps at mod.rs:5318 /
  mod.rs:5382 / mod.rs:5432 / mod.rs:5474).
- Recv read: `endpoint.rs:1300` `receive` reads the
  popped sender's `ipc_message`/`ipc_badge` pair;
  SYS_RECV deposit commits the badge with the
  message under the same CAP_SPACE hold (no split).
- mod.rs:751 / mod.rs:1472 `endpoint_cap.badge` is read from
  the resolved cap, never from caller state.
- Notification path: badge ORs into the signal word
  (space.rs:14153 area) -- the badge is the label
  word; sender verification is by capability, not by
  word contents (consistent with seL4).

No badge integrity defect: badges are
capability-carried end-to-end; the receiver observes
exactly the minted word of the cap the sender used.

## (d) endpoint destroy while waiters queued (drain semantics)

- space.rs Endpoint destroy arm (~:15733): drains
  `pop_send`/`pop_recv` until empty; each popped
  waiter woken via `wake_with_object_destroyed(
  peer.idx, peer.generation)` -- generation-exact
  (scheduler.rs:3238), arming `ipc_object_destroyed`
  so resume paths fail the wait rather than
  silently fall through.
- Notification arm: clears the bound TCB's half
  generation-matched via
  `clear_bound_notification_for_thread`
  (space.rs:13989 region / pub(crate) space.rs:14095),
  then drains `pop_wait`.
- A waiter pushed concurrently with destroy loses:
  `prepare_waiter` refuses a dying cap / dying
  thread, and the post-push binding re-checks refuse
  a queue whose object is being torn down
  (`refuse-and-scan` anchors in push_*).
- Timeout purge runs the same identity discipline
  out-of-band: `purge_ipc_waiter(idx, blocked_on,
  ipc_block_seq)` (space.rs:13989/14484) re-checks
  the captured binding AND the wait-instance seq so
  a same-object re-block inside the deferral window
  refuses; the deferred path is a bounded
  try_lock (scheduler.rs:2413) -- documented reason:
  CAP_SPACE is never hard-taken under CORE_QUEUES.

Drain verdict: complete + generation-exact. No
orphaned waiter can survive an endpoint destroy.

## (e) pending_send_error admit-gate coverage

- Stamp: `ipc_skip_refused_senders` (space.rs:13291)
  stamps `pending_send_error =
  SYS_ERR_IPC_NO_RECV_SLOTS` on each dequeued sender;
  generic refuses stamp `u64::MAX`-style sentinels
  at mod.rs:1096 / mod.rs:1150 / mod.rs:1168 /
  mod.rs:1704 / mod.rs:1747 / mod.rs:1758.
- Wake: all four refused-sender sweeps use
  `unblock_thread_if_pending_send_error`
  (mod.rs x4) -- the stamp is the admit gate (the
  dequeue leg carries no generation, so the
  generation check is replaced by the error-token
  check; a recycled slot without the armed stamp
  refuses the wake). Stamped wakes that do carry a
  generation use `unblock_thread_if_generation`
  instead.
- Consume: resume paths `.take()` the stamp at
  mod.rs:942 / mod.rs:5034 / mod.rs:5132 /
  mod.rs:5293 / mod.rs:5340 / mod.rs:5404 /
  mod.rs:5451 / mod.rs:5493+
  and sibling clears run at scheduler.rs
  teardown/suspend sites; a stale stamp cannot
  survive a thread's next block (`prepare_waiter`
  + suspend clears).

Coverage verdict: every refused dequeue is paired
with either a gen-exact or error-gated wake. The
admit gate is complete on the audited surface.

## (f) lock ordering

Established order `CAP->THREADS` (CAP_SPACE ->
CORE_QUEUES -> per-TCB THREADS[i]); IPC queues are
CAP_SPACE-owned objects whose intrusive links live
in the TCB -- every op that crosses both domains
takes them in this order.

- scheduler.rs:2413: IRQ-context purge uses
  `CAP_SPACE.try_lock()` precisely to avoid
  CAP-under-CORE_QUEUES inversion (comment cites
  the delete_thread law).
- scheduler.rs:3618 `suspend_thread`: refuse-list
  consulted under THREADS, unlink via gen-pinned
  `unlink_ipc_gen` capture, post-hold generation
  re-check -- no CAP under CORE_QUEUES.
- syscall paths: CAP_SPACE -> THREADS ->
  CORE_QUEUES (mod.rs SYS_SEND/RECV/REPLY commit
  closures).
- abi.rs drain: CAP_SPACE scoped to the delivery
  consult, released before the stamp+wake (wider
  F-IE-1 window, but correct order).
- No reverse edge found: no site takes CAP_SPACE
  while holding CORE_QUEUES or a THREADS lock that
  an IRQ could be spinning on.

## (g) reply-slot consume-once (ABA)

- Arm: `reply_owed = Some(sender_idx)` on CALL
  delivery (mod.rs:1184 / mod.rs:1767 / mod.rs:5073 /
  mod.rs:5183 / mod.rs:5740 / mod.rs:6092,
  pair_pending_call mod.rs:143 / mod.rs:167, arch fastpath
  arms; reply_owed write census: 34 sites total,
  9 mod.rs + 23 arch/syscall.rs fastpath chain
  re-arms + 2 sched/mod.rs).
- Consume: `reply_leg` (mod.rs:321) does
  `reply_owed.take()` -- consume-once; a torn
  target discards the debt rather than re-queueing
  (documented wedge prevention).
- Client side: `reply_thread = Some(server)` armed
  on delivery, consumed gen-exactly by the reply
  commit (`commit_reply_link` revalidates
  `reply_thread == server` + tx_gen in-hold).
- Reply-loss: `wake_reply_waiters_of`
  (scheduler.rs:3185) + suspend reply-loss arm fire
  `ipc_reply_lost` on teardown paths.
- ABA on slot reuse: a recycled client slot fails
  `commit_reply_link`'s in-hold gen+pairing check;
  the server's consume then hits the discard arm.
  Reply-capability ABA is closed on the commit
  path.
- Residual F-IE-2 (n): `reply_owed` writes are
  unconditional -- a server that takes a second
  CALL while a debt is armed silently drops the
  earlier caller's debt; the orphan keeps
  `reply_thread` armed until timeout/teardown.
  seL4-faithful shape; recorded, not defended.

## Findings

### F-IE-1 (m) -- residual idx-only wake+stamp on five SignalDelivery/commit-consumer arms

The F-IPC-1 heal converted the door paths but left
five peripheral arms calling the idx-only
`unblock_thread` after destructuring `..` past the
generation the machinery already resolved:

| site | arm | dropped value |
|---|---|---|
| abi.rs:1317 | IRQ-drain `SignalDelivery::BoundWaiter` | generation + `with_tcb_mut` stamp is gen-free too |
| abi.rs:1327 | IRQ-drain `SignalDelivery::QueueWaiter` | generation |
| interrupts.rs:852 | fault-forward post-commit wake | `p.generation` (commit was gen-exact) |
| space.rs:6517 | domain-fault owner signal BoundWaiter | generation + gen-free stamp |
| space.rs:6525 | domain-fault owner signal QueueWaiter | generation |

`alloc_slot` (scheduler.rs:923) is NOT serialized
by CAP_SPACE, and slot erase needs only
THREADS[i] -- so a remote-CPU delete+spawn inside
the consult->stamp->wake gap lands the
`notification_bits`/`ipc_notified` stamp and the
Ready flip on a fresh incarnation parked in any
BlockedOn* state. Reachable but narrow (the gap is
a few dozen instructions; needs delete+realloc+
reblock or a fresh block on another CPU).
idx-only wake census: 6 total -- the sixth is
space.rs:1615, the reclaim thread (F-IE-4).

defect pins `defect_ie1_irq_drain_idx_only_wake`,
`defect_ie1_fault_forward_idx_only_wake`,
`defect_ie1_domain_fault_idx_only_wake` assert the
FIXED states (expected-red).

### F-IE-2 (n) -- reply_owed unconditional overwrite

`reply_owed = Some(sender_idx)` at mod.rs:1184
et al. replaces an armed debt with no
`reply_owed.is_none()` guard anywhere in the tree
and no typed-loss arm to the orphaned caller --
the orphan's `reply_thread` stays armed until
timeout or teardown. Mirrors seL4's single reply
slot (a server that never replies orphans its
caller there too); the kernel's typed-loss arms
cover teardown/suspend only, not overwrite.
Recorded as a note: reachable-by-design, silent.

### F-IE-3 (n) -- Notification::signal() drops the popped generation

`notification.rs:404` `signal()` returns
`self.pop_wait().map(|peer| peer.idx)` -- the
`PoppedPeer.generation` is discarded while
`signal_and_consume` (:440) carries it. Doors use
the consume path; `signal()` is only reachable
from test/in-kernel callers today, so this is a
latent hazard, not a live arm.

### F-IE-4 (n) -- reclaim-thread wake is idx-only, safe-by-lifecycle

`space.rs:1615` `signal_reclaim_thread` calls
`unblock_thread(idx)` on `RECLAIM_THREAD_IDX`.
The reclaim thread is cap-unreachable and never
deleted, so its slot never recycles -- idx-only
is safe here. Recorded so future IDX-only sweeps
don't re-flag it.

## Census recap (live at 42083ca8f)

- blocked_on write census: 16 (`endpoint.rs` 12,
  `notification.rs` 3, `scheduler.rs` 1) + the
  wrapped notification.rs:218 Some() arm.
- idx-only wake census: 6 (`abi.rs` 2,
  `interrupts.rs` 1, `space.rs` 3) -- 5 F-IE-1,
  1 F-IE-4.
- unblock_thread_if_generation call sites: 25
  (mod.rs 23, scheduler.rs internal 2; def at
  scheduler.rs:3331).
- unblock_thread_if_pending_send_error call
  sites: 4 (all mod.rs refused-sender sweeps;
  def at scheduler.rs:3343).
- reply_owed write census: 34 (mod.rs 9,
  arch/syscall.rs 23, sched/mod.rs 2).

## Gates

Own-module pins (`--lib r_audit_ipc_endpoint`),
full `r01a-host` suite, rustfmt,
`tools/check-abi-freeze.sh`, US-ASCII -- verbatim
tails in the sidecar.

-- RECORD-ONLY: zero `kernel/src`, `shared/`,
`init/`, `vmm_smoke`, `tools` bytes authored.
