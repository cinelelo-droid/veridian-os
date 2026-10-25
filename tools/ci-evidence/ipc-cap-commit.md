# hark/ipc-cap-commit — IPC caps deposited inside the delivery commit (IPC-CC)

Base: origin/integration/native-alpha d2ae6f2e8. Branch hark/ipc-cap-commit (local: no push, no merge).
Follow-up (3) of tools/ci-evidence/ipc-recv-race.md. lane/01..09 and solo-integration untouched.
All touched files are LF and stay LF. Gate/soak numbers for the final SHA: worktree REPORT.md (not committed).

## Problem

`SYS_REPLY_RECV` deposited the reply's transferred caps into the client CSpace
(`try_deposit_received_caps`) BEFORE the reply commit gate (`reply_may_commit`, re-proved in
the client's `THREADS` hold together with the frame write). When the client's deadline won
in between (or its slot turned over / the pairing died), the reply was refused but the caps
stayed: up to 3 slots the client was never told about, CDT-charged to it (holder pays).
IPC-RR assessed it and documented it rather than rolling it back (rolling back after the
fact races the now-running client's own cap ops).

The same class existed on the three SYS_SEND / SYS_CALL deliveries into a waiting receiver:
caps deposited, then the store/frame gate refused (receiver's wait ended in between) and the
stale-pop retry deposited the caps AGAIN into the next waiter — orphan slots in the stale
receiver plus a second CDT charge.

## Fix — the deposit becomes part of the commit

`CapabilitySpace::deposit_ipc_caps_transactional` is split (behaviour of the one-shot call
unchanged = prepare + publish):

- `prepare_ipc_deposit` — every validation, slot choice and the CDT derivation (children
  charged to the receiver). Nothing is visible in the receiver CSpace. Returns a
  `#[must_use] PreparedIpcDeposit` (slots + count already final).
- `publish_ipc_deposit` — the delivery committed: insert the prepared caps at those slots
  (infallible: all fallible checks ran in prepare, the CNode cannot change under the hold).
- `abort_ipc_deposit` — the delivery was refused: revoke the never-visible CDT children.
  The sender's caps are untouched (the transfer is a GRANT copy), the receiver gets nothing,
  no slot and no CDT capacity leaks.

`syscall::helpers::deposit_received_caps_at_commit(rx_idx, &msg, commit)` drives it:
`CAP_SPACE.lock()` -> prepare -> `commit(&slots, count)` (the delivery's own gate + frame /
pending write, under `THREADS[rx]`) -> publish iff `committed`, else abort — all in ONE
`CAP_SPACE` hold. A receiver can only inspect its CSpace through `CAP_SPACE`, so it observes
either {delivery + caps} or {refusal/timeout, no caps}. A cap-less message runs `commit`
without taking `CAP_SPACE` (lock footprint of the common path unchanged). An `Err` (transfer
refused: no root, no free slot, stale source, CDT capacity) means `commit` never ran — each
site keeps its old rejection handling (pin restored / receiver requeued).

Sites converted (all four deliveries into a peer whose wait can end concurrently):
1. `SYS_REPLY_RECV` reply -> client (`reply_wait::reply_caps_publish(frame committed)`).
2. `SYS_SEND` -> popped receiver (`set_pending_ipc` store).
3. `SYS_CALL` -> popped `SYS_RECV` receiver (`set_pending_ipc` store).
4. `SYS_CALL` -> popped `SYS_REPLY_RECV` receiver (frame write).

Contract kept: a C3 copy-out failure is still a COMMITTED delivery (typed
`SYS_ERR_IPC_COPYOUT` frame, wait committed) so its caps are published, as before.
Not converted (deposit into the CURRENT thread, which cannot time out under itself):
SYS_RECV / SYS_REPLY_RECV popping a queued sender (`try_deposit_received_caps(..,
receiver_idx|server_idx, ..)`) and the chained-client delivery to the server.

## Lock order (reviewed)

Nested, blocking acquisitions on the new path (`IPC_CC_LOCK_ORDER` in `ipc/reply_wait.rs`):

```
THREADS[rx]                         cspace_root read (released before CAP_SPACE)
CAP_SPACE                           prepare_ipc_deposit
  -> CDT                            derive children (released)
  -> THREADS[rx]                    commit gate + frame write / pending store
       -> CREATED_VSPACES           copy-out pin, leaf (released)
       -> copy-out window           IRQ-off, takes no lock
     (THREADS released)
  -> CDT                            abort only
  (publish: CNode insert, no further lock)
```

Every edge already existed and is documented in the tree: CAP_SPACE -> THREADS
(`bind_thread`, endpoint collect-then-unblock, SYS_TCB_SUSPEND), CAP_SPACE -> CDT (revoke),
CAP_SPACE -> CREATED_VSPACES (`pin_vspace_walk`), THREADS -> CREATED_VSPACES (the copy-out
under the peer's THREADS hold predates this change). Rules that make it cycle-free:
CAP_SPACE is never taken blocking under THREADS / CORE_QUEUES / CDT / PMM / CREATED_VSPACES;
CDT and THREADS are never nested in either direction (the commit runs after CDT is released,
abort after THREADS is released); the commit closure takes neither CAP_SPACE nor CDT (the
`r01b3_trace::event` hooks take CAP_SPACE, so they are emitted before the helper, not inside
it). The arch fastpaths reach CAP_SPACE under THREADS[current] only via `try_lock` (no wait
edge) and never carry caps. Each call site was checked to hold no lock at the helper call
(the old deposit already took CAP_SPACE there, which would have self-deadlocked otherwise).
Cost: a cap-carrying delivery now holds CAP_SPACE across the peer's frame write/copy-out
(bounded: <= sizeof(RecvOutput) bytes); arch fastpath `try_lock`s that collide fall back to
the slowpath as they already do.

## Evidence

- `ipc/reply_wait.rs` host models (mounted by r01a-host):
  `reply_caps_arrive_with_the_reply_or_not_at_all_in_every_interleaving` (every merge of
  prepare/gate/publish with the timer and two client CSpace observations, n = 1..3 caps:
  caps iff reply, exactly one of {reply, timeout}, live CDT children == client caps, server
  keeps its caps, both outcomes reachable), `pre_fix_cap_model_leaves_orphan_caps_in_a_timed_out_client`
  (3 orphan slots + 3 CDT children reproduced, and caps observable before the reply),
  `reply_caps_publish_follows_the_commit_exactly`,
  `ipc_cc_lock_order_is_acyclic_and_covers_the_commit_path`.
- Real code: r01a-host `ipc_cap_deposit_prepare_abort_leaves_no_trace_and_publish_matches_slots`
  (CapabilitySpace prepare -> abort x4 per count: no slot, CDT count and capacity restored,
  sender intact; prepare -> publish lands at the prepared slots).
- Source pins: `lane07_reply_pin_split.rs::kernel_cap_deposit_inside_commit_wiring`.
- Boot: the race needs a reply with caps losing to a timeout; the default gate profile has no
  fixture for it (latent, as IPC-RR found for its races), so the boots prove no regression and
  no deadlock on the new lock nesting; the host models are the proof of the property.
