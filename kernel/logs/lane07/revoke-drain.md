# L07 — revoke-drain (endpoint/notification object death is safe)

Companion to `dead-endpoint-delivery.md` (df038de): that work covered a
waiter's *server* dying while the endpoint object stays cap-reachable.
This work covers the symmetric wedge — the endpoint (or notification)
*object* dying while threads are still parked on it.

## The wedge (pre-change audit)

`IpcEndpoint`/`Notification` waiters hold the object through the
intrusive `Tcb::{prev_blocked,next_blocked}` queue links — NOT through a
capability. `object_referenced` deliberately does not count them. So
when the *last* live cap to the object disappears:

- `SYS_CNODE_REVOKE` on the final endpoint cap (single slot, or a parent
  CDT subtree revoke that removes all remaining mints),
- `destroy_cspace` / `destroy_cspace_handle` (process exit teardown,
  `SYS_PROCESS_EXIT` path via `destroy_cspace_self_exit`), or
- the orphan sweeps in `drain_pending_reclaim`,

the object is freed while every parked sender/receiver is still queued
on it. An unbounded (`r15 = 0`) waiter then sleeps forever: the cap that
named the object is gone, no send/recv can resolve to it again, and the
block arms no timeout. A recycled TCB slot also inherits stale queue
links (`prev_blocked`/`next_blocked` non-None) that would refuse its
next IPC enqueue forever.

## What changed

All under the same conventions as `dead_server_drain`:
generation-checked wakes, collect-then-unblock, no wake under CAP_SPACE,
frame-gated relink.

`kernel/src/ipc/endpoint.rs`
- `IpcEndpoint::object_dead_drain(error, woken)` (endpoint.rs:959):
  latches `server_dead`, clears `last_receiver` (and `pi_counterpart`
  under `pi-inheritance`), unlinks BOTH queues completely — live or
  dead, so no stale link survives the object — then for each live
  waiter: senders get `pending_send_error = Some(error)` (the SYS_SEND
  resume slot) AND the saved frame `rax` stamped (the queued SYS_CALL
  sender resume reads the frame); receivers get the saved frame `rax`
  only (the SYS_RECV/REPLY_RECV resume reads it when `take_pending_ipc`
  returns empty). `reply_thread` is cleared either way. Live waiters
  are collected as gen-tagged `PoppedPeer`s into `woken`; dead/dying/
  timed-out entries are unlinked WITHOUT a wake (their own
  delete/timeout paths own them).

`kernel/src/ipc/notification.rs`
- `Notification::object_dead_drain(woken)` (notification.rs:211):
  clears the queue heads and unlinks every entry; live
  `BlockedOnNotification` waiters are collected for wake. No bits are
  posted — the wake is bounded/spurious by design: the waiter resumes
  with an empty word, and its next wait on the dead cptr refuses at
  capability lookup.

`kernel/src/cap/space.rs`
- `PENDING_IPC_WAKES` (space.rs:418): a `Mutex<heapless::Vec<PoppedPeer,
  MAX_THREADS>>` — leaf lock taken only under CAP_SPACE, bounded by
  MAX_THREADS by construction.
- `drain_ipc_wakes()` (space.rs:431): takes the collected peers and
  runs `unblock_thread_at_gen(idx, Some(gen))` for each — AFTER the
  CAP_SPACE hold is released. Every reclaim entry point calls it on
  the way out (success and error paths alike), so a partially-completed
  teardown still wakes what it stamped.
- `CapabilitySpace::free_residual_object` (space.rs:5989): the single
  place Endpoint/Notification table slots are cleared. Before
  `.object = None`, endpoint/notification objects get
  `object_dead_drain(...)` with `SYS_ERR_IPC_PEER_DEAD` (endpoints) /
  bounded-wake (notifications).

Call-site coverage (`drain_ipc_wakes()` post-lock):
- `revoke_cap_in_slot` — SYS_CNODE_REVOKE path (space.rs:753, :2699)
- `destroy_cspace` (space.rs:5225)
- `destroy_cspace_handle` (space.rs:6616)
- `destroy_cspace_self_exit` (space.rs:6646) — **new on this integration
  base; the WIP lane commit missed it.** `SYS_PROCESS_EXIT`'s teardown
  freed residual objects under CAP_SPACE with no post-lock drain: a
  parked waiter could be stamped and never woken. Restructured to
  capture the result inside the lock, drop, drain, then return.
- `drain_pending_reclaim` + the orphan sweep loop (space.rs:6675)

## Multi-mint semantics (decided and pinned)

Object death is authority/lifetime-based, not cap-slot-count-based:

- Revoking **one of several independent mints** to the same endpoint:
  the object stays live (a surviving cap keeps it reachable); queued
  waiters are untouched. Pinned by
  `revoke_of_one_mint_leaves_waiters_alone`-style host tests.
- Revoking the **final** mint — directly, or via a parent CNode/CDT
  subtree revoke that removes every remaining cap — is object death:
  all queued senders and receivers fail with `SYS_ERR_IPC_PEER_DEAD`.
- A **committed rendezvous** (waiter already popped off the queue with
  `pending_ipc` staged) is NOT re-failed: it left the endpoint queue
  and completes through the normal delivery/reply machinery — pinned
  by `object_dead_drain_leaves_inflight_delivery_alone` (no
  `pending_send_error` stamped on the already-delivered waiter, while a
  newly-queued peer IS drained).
- Queued senders (SYS_SEND and queued SYS_CALL): `pending_send_error` +
  frame `rax` = `SYS_ERR_IPC_PEER_DEAD`.
- Parked receivers (SYS_RECV / SYS_REPLY_RECV): frame `rax` =
  `SYS_ERR_IPC_PEER_DEAD` read when `take_pending_ipc` is empty.
- Notification waiters: unlinked + woken; resume sees an empty word;
  the next wait on the dead cptr fails at lookup. Deliberately bounded
  rather than typed — the object is gone so no resume contract exists
  to stamp through it.

## Host tests

`kernel/tests/r01a-host/src/lane07_revoke_drain.rs` — **18 tests**:
sender-queue drain (both resume shapes), receiver-queue drain,
stale/dying-entry unlink-without-wake, generation-gated wake behavior,
last-cap receiver drain, last-cap sender drain, parent-CDT subtree
drain, non-last-mint retention, notification waiter drain, the public
revoke helper's wake path, `destroy_cspace_self_exit` drain (the new
integration-base entry point), in-flight committed rendezvous, and
source pins wiring every reclaim entry point.

Run from a neutral directory (workspace `.cargo/config.toml` build-std
leaks otherwise):

```
env RUST_MIN_STACK=16777216 cargo test \
    --manifest-path kernel/tests/r01a-host/Cargo.toml \
    lane07_revoke_drain
# 18 passed; 0 failed
```

Full lane07-filtered run: **37 passed** (18 revoke-drain +
19 service-lifecycle). Full suite: **1959 passed, 0 failed, 19 ignored**.

## QEMU evidence

`init/src/main.rs` fixture (`validate_revoke_drain`, slots 162–166 —
above the L07 lifecycle fixture 158–161 and clear of the dynamic-spawn
row window 144–157): parks an unbounded receiver and a queued sender on
fresh endpoints, revokes the final caps, expects both to resume with
`SYS_ERR_IPC_PEER_DEAD`:

```
[L07-REV] endpoints revoked with waiters parked
[L07-REV] parked receiver -> SYS_ERR_IPC_PEER_DEAD
[L07-REV] queued sender -> SYS_ERR_IPC_PEER_DEAD
[L07-REV] revoke-drain PASS
```

Observed live under `qemu-system-x86_64 -smp 4` (TCG) — see
`qemu-lifecycle-pass.serial.txt`.

## Real bugs found on this integration base

1. **`destroy_cspace_self_exit` missed the post-lock drain** (fixed
   above): new reclaim entry point introduced by the integration base,
   not covered by the original lane commit — `SYS_PROCESS_EXIT`
   teardown could stamp waiters and never wake them.
2. **`SYS_TCB_DELETE` transient switch-slot refusal → gauntlet wedge.**
   `delete_thread` fails closed while the target still owns its core's
   `q.current` / mid-switch-out slot (`scheduler.rs:3599-3603`). Under
   `-smp 4` the parked/faulted thread's core may not reschedule for
   several ticks after the fault snapshot is visible, so a single-shot
   delete races the slot release. init's gauntlet treated the refusal
   as fatal → silent `loop { yield }` wedge. Fixed fixture-side with
   `tcb_delete_reap` (bounded 8192-yield retry) at all hard-fail sites;
   a persistent refusal still fails the test. Whether an *idle* core
   can hold a blocked thread's switch slot indefinitely is a real
   lane-06 SMP question — flagged, not fixed here.
3. **Registry-storm starvation of bounded calls.** The L07 fixture
   service's single 1 s `OP_REGISTER` CALL could expire while queued
   behind the boot-time LOOKUP flood → `register refused
   ret=SYS_ERR_IPC_TIMEOUT` → `[L07] lifecycle SKIP`. Same class as
   lane-04's scripted-gate starvation (c1ed964). Fixed fixture-side:
   bounded 60×4 s retry in `l07_service_entry`, a 2 s deadline-sleep
   between init-side polls on a dedicated empty endpoint (slot 166),
   and an 8-try registry probe. Lands on retry 1–2 in practice.
4. **Unbounded init-tx waits.** `cross_worker_call` and the three
   `validate_fault_handling` fault-message `recv_word`s were unbounded:
   a starved worker wedges init-tx silently. Now bounded at 30 s —
   generous enough that only a genuine wedge trips, since TCG emulated
   progress can lag wall-clock deadlines by an order of magnitude.
5. **Gate-script `-InitFeatures` binding.** `ci-boot-smoke.ps1` quoted
   every `-CreateDiskArgs` token so `-InitFeatures` bound positionally
   as `OutputImage`; fixed so the named parameter binds. Also
   `run-gate.ps1`'s extra shell step used `|` instead of the documented
   `command=>expected` separator.

## Blockers / notes

- A committed rendezvous whose waiter already left the queue is
  deliberately not re-failed on object death — its staged `pending_ipc`
  delivery completes through the normal reply/death machinery. This is
  the documented carve-out, not a gap.
- Notification drain wakes are bounded/spurious by design (no typed
  error stamped) — the dead cptr refuses the next wait at lookup.
- The full 30-marker `run-gate.ps1` profile additionally gates the
  pre-existing `[L07]`/`[L07-EMB]` lifecycle fixtures and the agent
  spawns — see EVIDENCE.md for the current gate verdict; TCG `-smp 4`
  makes upstream fixture timing inherently flaky (above).
