# L07 — dead-endpoint delivery (service death is safe)

## Current semantics found (pre-change)

`IpcEndpoint` is a synchronous rendezvous object: `send()`/`receive()`/
`push_send()`/`push_recv()` park waiters on intrusive send/recv queues
linked through `Tcb::{prev_blocked,next_blocked}`.

- `delete_thread` marks the TCB `dying = true`, then
  `cap::space::remove_thread_from_ipc_queues` sweeps every endpoint and
  notification and unlinks the DYING thread's own queue presence.
- `is_live_waiter` rejects `dying`/`ipc_timed_out` entries at dequeue.
- Nothing scanned OTHER TCBs for `reply_thread == Some(dying)` or for
  queued senders on endpoints the dying thread served.
- `pending_send_error` existed as a resume-slot error channel (consumed
  by the SYS_SEND Blocked resume) but no death path ever set it.
- Timer expiry is the only bound: `arm_ipc_timeout_from_frame` arms only
  when the caller supplied `r15 != 0`. With `r15 = 0` (unbounded) a
  caller to a dead endpoint wedged forever.

Gap: a caller that sent before the tombstone — `BlockedOnSend` queued on
the dead endpoint, or `BlockedOnReceive` reply-waiting on the dead
server — had no wake. Tombstoning removed the binding, not the
in-flight wait.

## What changed (minimal kernel change)

New typed error `SYS_ERR_IPC_PEER_DEAD = u64::MAX - 10`
(`shared/src/syscall_abi.rs`, `kernel/src/syscall/abi.rs`).

`kernel/src/ipc/endpoint.rs`
- `IpcEndpoint` gains `last_receiver: Option<usize>` (the thread that
  most recently expressed receive intent — a server mark, not
  ownership) and `server_dead: bool` (dead-letter latch).
- `receive()` and `push_recv()` set the mark and clear the latch — a
  respawned service's first wait reopens the endpoint.
- `send()` returns the new `SendResult::PeerDead` when latched — an
  immediate fail, no queueing.
- `dead_server_drain(dying, error, woken)`: if `last_receiver == dying`
  and no OTHER live receiver is parked (a surviving parked receiver
  inherits the mark), latch `server_dead` and unlink every live queued
  sender with blocking locks (never `try_lock` — a contended node must
  not cut the drain short). Each drained waiter gets `pending_send_error
  = Some(error)` (the SYS_SEND resume slot) AND its saved frame's `rax`
  stamped (the SYS_CALL queued-sender resume reads the frame), plus
  `reply_thread = None`. Popped peers go into `woken` for the caller to
  unblock after CAP_SPACE is released (collect-then-unblock, same as the
  timeout purge).

`kernel/src/cap/space.rs`
- `fail_dead_server_endpoints(thread_idx, error)`: iterates
  `space.endpoints` under the CAP_SPACE hold draining dead-server
  endpoints, then gen-gates `unblock_thread_at_gen` on each popped
  sender after the hold is released.

`kernel/src/sched/scheduler.rs`
- `unblock_thread_at_gen(idx, Option<gen>)` — pub(crate) gen-gated wake
  wrapper.
- `fail_dead_ipc_peers(dying_idx)`: sweeps all THREADS; any TCB with
  `reply_thread == Some(dying_idx)` gets the link cleared, and if it is
  a `BlockedOnReceive` SYS_CALL reply-waiter its saved frame `rax` is
  stamped `SYS_ERR_IPC_PEER_DEAD` and it is gen-gated unblocked. Then
  calls `cap::space::fail_dead_server_endpoints`.
- `delete_thread` calls `fail_dead_ipc_peers` AFTER the slot free /
  lock drop — only once the delete has committed, so a refused delete
  (AUD-055 gates: switch-out pending, current on core, active vCPU,
  running) never touches callers.

`kernel/src/syscall/mod.rs`
- `SYS_SEND`: `SendResult::PeerDead => SYS_ERR_IPC_PEER_DEAD`.
- `SYS_CALL` (no-queued-receiver arm): `Some(SendResult::PeerDead) =>
  SYS_ERR_IPC_PEER_DEAD`.
- `SYS_CALL` queued-sender requeue (receiver-with-no-frame tail):
  dead-check + waiter-state publish + queue link run under the same
  CAP_SPACE hold so a drain cannot slip between them.
- Both reply-wait publishes (SYS_RECV-shaped receiver and
  SYS_REPLY_RECV-shaped receiver) re-validate
  `gen && !dying && reply_thread == Some(sender)` after publishing;
  a dead or recycled server fails the publish boundedly with
  `SYS_ERR_IPC_PEER_DEAD` instead of blocking forever. (The delete sweep
  only sees links already published — this closes the last window.)
- The fastpath publish needs no check: it holds the receiver's THREADS
  lock from pop to link-store, so the delete mark cannot interleave; a
  post-publish death is caught by the commit-time sweep.

`kernel/src/arch/x86_64/interrupts.rs`
- Fault-report delivery treats `PeerDead` like an unusable handler
  endpoint (`false` → default handler), never parks on a dead letter.

`init/src/main.rs` (fixture expectations)
- Real-registry fixture: `l07_call_deadline` on the cached dead cap now
  asserts `SYS_ERR_IPC_PEER_DEAD` (immediate fail on the latched
  endpoint) instead of `SYS_ERR_IPC_TIMEOUT`.
- Embedded twin: `send_words_deadline` on the cached dead cap asserts
  `SYS_ERR_IPC_PEER_DEAD`.

`kernel/tests/r01a-host`
- `lane07_service_lifecycle.rs`: updated pins to PEER_DEAD + new
  `ModelEndpoint`/`model_delete_thread` policy twin +
  `kernel_dead_endpoint_delivery_is_pinned` source pins (ABI twins,
  latch/mark/drain, sweep position after `*thread = None`, gen-gated
  wakes, both publish revalidations, fault-path arm).
- `lib.rs`: harness `TestTcb` gains `pending_send_error`,
  `reply_thread`, `syscall_frame`; new `unblock_thread_at_gen` mirror.
- `lane03_ipc_stale_queue.rs`, `lib.rs`: `SendResult::PeerDead` panic
  arms for exhaustive matches (unreachable — endpoint never latched).

## Semantics, per category

1. Queued senders on the dead endpoint: unlinked and woken with
   `SYS_ERR_IPC_PEER_DEAD` (bounded). If another live receiver is still
   parked, the mark hands off to it and callers stay queued.
2. Blocked senders to it: same as (1) — the send-queue drain.
3. Reply-waiters on it: woken with `SYS_ERR_IPC_PEER_DEAD`; the dead
   link is cleared.
4. Future sends: fail fast on the dead latch until a receiver
   re-engages (respawn reopens the same endpoint object).

Bounded-ness caveat: `server_dead` keys on the last engaged receiver —
an endpoint whose only consumer is a one-shot receiver thread that dies
drains too (by design: nobody is left to serve it). Slot-reuse of the
marked index is gen-checked on every stamped TCB.

## Evidence

- `cargo check -p veridian-kernel -p init` — clean (warnings only).
- Host suite `r01a-host-invariants`: 1561 lib tests + 19 doctests,
  0 failures (kernel/logs/lane07/r01a-host-full.log); lane07 module
  19/19 green including the two new model tests + the delivery pins.
- QEMU live run (kernel/logs/lane07/qemu-l07-markers.txt):
  `[L07] dependent call -> SYS_ERR_IPC_PEER_DEAD`,
  `[L07] lifecycle PASS`, `[L07-EMB] dependent send ->
  SYS_ERR_IPC_PEER_DEAD`, `[L07-EMB] lifecycle PASS`, respawn
  re-register + call OK on the reopened endpoint.
