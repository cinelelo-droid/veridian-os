# Lane-07 Service Lifecycle — Evidence Report

Branch: `lane/07-services` — service/lifecycle integration for the
VeridianOS naming server.

## What is proven

A registered service's death does not wedge the registry or dependent
clients:

1. **Registry survives service death.** After the fixture service
   (`svc-dead`) is terminated via its own TCB capability, an unrelated
   LOOKUP returns `NOT_FOUND` normally — the naming server keeps serving.
2. **Lazy liveness: a dead service's binding does NOT stay valid.** On
   the LOOKUP path the registry probes the binding's recorded owner TID
   via `SYS_TCB_STATE` (syscall 70 — read-only, cap-free; the TID is the
   kernel-delivered `sender_tid` already disclosed at REGISTER, and TIDs
   are monotonic so a recycled slot can never alias the probe target).
   A dead owner (absent slot, `dying`, or permanently `Inactive`) means
   the deposited endpoint is a dead letter, so the binding is tombstoned
   in place and the lookup answers `NOT_FOUND` — **no explicit
   DEREGISTER is required**, and the tombstone persists on repeat
   lookups. A suspended/faulted owner stays bound (a supervisor can
   still resume it).
<<<<<<< HEAD
3. **Dependent call fails fast on the dead latch.** A CALL on the
   endpoint cap cached before the kill returns `SYS_ERR_IPC_PEER_DEAD`
   immediately — deleting the service drained the endpoint and latched
   it `server_dead`, so no waiter can wedge even without an armed
   deadline.
=======
3. **Dependent call is bounded.** A CALL on the endpoint cap cached
   before the kill returns `SYS_ERR_IPC_TIMEOUT` at the armed R15
   deadline — a clean typed error, never an unbounded wait.
>>>>>>> integration/native-alpha
4. **Authorization is enforced.** Deregistration (and binding
   replacement) requires either the recorded owner TID (from the
   kernel-delivered `RecvOutput.sender_tid`) or the supervisor badge
   (`REGISTRY_SUPERVISOR_BADGE`). An unprivileged deregister is `DENIED`
   (status 5) — including on a dead owner's binding, which only a
   LOOKUP sweep removes.
5. **Restart works without supervisor teardown.** The lazy tombstone
   already freed the dead name, so the respawned service (new owner
   TID, fresh TCB slot) re-registers directly, resolves through the
   registry, and answers a live call. Supervisor badge authority is
   unchanged: the gate still deregisters the rebound binding
   badge-authorized and confirms `NOT_FOUND`.
6. **Console stays alive.** After both kills the scripted shell
   round-trips `help`/`echo`/`mem`/`ps`/`cap` plus the lane step
   `echo l07-shell-alive` — serial→shell→echo unaffected.

## QEMU gate evidence

`run-gate.ps1` (this directory) drives `tools/ci-boot-smoke.ps1` with a
<<<<<<< HEAD
30-marker ordered profile plus `-ExtraShellSteps`.

Latest run: **RESULT: PASS — all 30 ordered markers observed; all 7
shell responses and fresh prompts observed** (build 4.1s + boot 25.0s;
all L07 markers by ~8s, L07-REV at ~22.5s, L07-EMB done ~24.1s).
=======
26-marker ordered profile plus `-ExtraShellSteps`.

Latest run: **RESULT: PASS — all 26 ordered markers observed; all 7
shell responses and fresh prompts observed** (build 11.3s + boot 28.6s).
>>>>>>> integration/native-alpha

Key serial lines (see `qemu-lifecycle-pass.serial.txt`):

```
142  [l07-svc] online
146  [l07-svc] registered svc-dead
150  [l07-svc] first recv w0=1033516817258236433     (0x0E57CA11CA11CA11)
151  [L07] live lookup+call OK
152  [L07] service killed
155  [L07] registry survives service death (unrelated lookup -> not-found)
158  [L07] unprivileged deregister denied        (dead owner: still DENIED)
162  [L07] dead-name lookup -> not-found (lazy tombstone, no deregister)
165  [L07] tombstone persists (repeat lookup -> not-found)
<<<<<<< HEAD
166  [L07] dependent call -> SYS_ERR_IPC_PEER_DEAD  (dead-latched endpoint:
                                                  immediate typed error,
                                                  no deadline needed)
=======
166  [L07] dependent bounded call -> SYS_ERR_IPC_TIMEOUT
>>>>>>> integration/native-alpha
169  [l07-svc] online            (respawned instance — NO dereg needed)
173  [l07-svc] registered svc-dead
178  [L07] respawn re-register + call OK
182  [L07] supervisor deregister OK; dead-name lookup -> not-found
183  [L07] lifecycle PASS
...
<<<<<<< HEAD
440  [L07-REV] endpoints revoked with waiters parked
441  [L07-REV] parked receiver -> SYS_ERR_IPC_PEER_DEAD
442  [L07-REV] queued sender -> SYS_ERR_IPC_PEER_DEAD
443  [L07-REV] revoke-drain PASS
...
508-531  [L07-EMB] ... embedded registry_srv twin: same sequence —
         denied → kill → survives → lazy tombstone → persists →
         dependent send PEER_DEAD → respawn re-register + echo
         roundtrip → supervisor dereg → [L07-EMB] lifecycle PASS
=======
485-700  [L07-EMB] ... embedded registry_srv twin: same sequence —
         denied → kill → survives → lazy tombstone → persists →
         bounded send timeout → respawn re-register + echo roundtrip →
         supervisor dereg → [L07-EMB] lifecycle PASS
>>>>>>> integration/native-alpha
```

Files:
- `qemu-lifecycle-pass.serial.txt` — full serial capture (chardev logfile)
- `qemu-lifecycle-pass.commands.txt` — injected shell commands log
- `run-gate.ps1` — reproducible gate invocation + marker profile

## Kernel defect found and fixed by this lane

`kernel/src/syscall/mod.rs`, `SYS_REPLY_RECV` chained-next-client path
(the `ep.pop_send()` pop, ~line 3650): a queued `SYS_CALL` sender was
transitioned to `BlockedOnReceive` **without pairing**
`tcb.reply_thread = Some(server_idx)`. The server's subsequent reply
failed the `reply_thread == Some(server_idx)` liveness check, the reply
was dropped silently, and the queued caller burned out its IPC deadline
("reply target N not waiting for server"). Every other conversion site
(direct-delivery path, `ep.receive()` pop paths, `SYS_RECV` pop) already
pairs the link — the chained `pop_send` path was the odd one out. Fix
mirrors the sibling sites (generation-gated state + reply link).

Effect observed pre-fix: the fixture service's REGISTER and the
fixture's dependent CALL both timed out under the agent lookup flood,
because both calls were delivered via the chained pop path while the
registry was busy.

## Gate-script defect found and fixed

`tools/ci-boot-smoke.ps1`: the scripted-shell matcher normalized the
serial reply with a single `\r\n`→`\n` pass, but the wire emits
`\r\r\n` (kernel console CRLF through a TX layer that also expands bare
`\n`). The leftover `\r` broke the `echo hi\nhi\n` expectation — the
shell was healthy, the match was not. The reply window now strips all
`\r` before matching.

## Host tests

`kernel/tests/r01a-host/src/lane07_service_lifecycle.rs` (16 tests):
registry state-machine model + source pins covering the ABI constants
(including `SYS_TCB_STATE = 70` in both twins), the scheduler's
`tid_state_if_live` fold and its dispatch arm, libveridian
`DeregisterRequest` + `tcb_state`, registry.elf owner/deny contract and
lazy-liveness LOOKUP arm, the embedded twin's shared swap-remove,
authorization matrices (deregister + re-register, including
stranger-DENIED on a dead owner), the lazy tombstone +
unrelated-survival semantics, bounded IPC primitives, kernel
dead-waiter handling, fixture ordering, the supervisor respawn
sequence, and the reply-link pairing contract
(`kernel_chained_caller_reply_link_is_paired`).

Run from a neutral directory (workspace `.cargo/config.toml` build-std
leaks otherwise):

```
env RUST_MIN_STACK=16777216 cargo test \
    --manifest-path kernel/tests/r01a-host/Cargo.toml \
    lane07_service_lifecycle
# 16 passed; 0 failed
```

## Protocol additions

- `OP_DEREGISTER = 4` and `DeregisterRequest` in `libveridian/src/ipc.rs`
- `REGISTRY_CMD_DEREGISTER`, `REGISTRY_SUPERVISOR_BADGE`,
  `REGISTRY_STATUS_DENIED` in `shared/src/syscall_abi.rs`
- `SYS_TCB_STATE = 70` in `shared/src/syscall_abi.rs` +
  `kernel/src/syscall/abi.rs` (dense-append), the
  `tid_state_if_live` predicate in `kernel/src/sched/scheduler.rs`,
  the dispatch arm in `kernel/src/syscall/mod.rs`, and the
  `tcb_state(tid)` wrapper in `libveridian/src/syscalls.rs`.
- Bindings record `(name, endpoint cptr, owner_tid)`; owner or
  supervisor may replace/deregister; unrelated senders get `DENIED`.
  LOOKUP probes `owner_tid` via `SYS_TCB_STATE` and tombstones a dead
  binding in place.

## Capability model

No new global kill authority: teardown uses the authorized TCB
capability held by the fixture (`tcb_suspend` + `tcb_delete` on its own
slot). The supervisor badge is a `CNODE_MINT` derivative of init's own
endpoint cap — agents receive WRITE-only mints and cannot forge it.
Receiver-side transactional cap deposit unchanged. `SYS_TCB_STATE` is
read-only and cap-free by design: it discloses only the schedulable
state of a TID the caller already legitimately holds (the
kernel-delivered `sender_tid`), grants no authority over the thread,
and its `u64::MAX` fold makes it fail-closed for the sweep.

## Blockers / notes

- Stale-name lookup succeeding is **no longer intended**: the lazy
  tombstone makes a dead binding unresolvable without explicit
  deregistration. The stale-cap window that remains is a dependent's
<<<<<<< HEAD
  already-deposited endpoint cap — it fails immediately with the typed
  `SYS_ERR_IPC_PEER_DEAD` on the dead-latched endpoint.
=======
  already-deposited endpoint cap — bounded by the R15 deadline to the
  typed `SYS_ERR_IPC_TIMEOUT`.
>>>>>>> integration/native-alpha
- REGISTER on a dead-but-not-yet-swept name still answers DENIED to a
  non-owner (the stranger-gate is unchanged); the name frees on the
  next LOOKUP sweep or supervisor DEREGISTER. That is the pre-existing
  restart dependency (previously only supervisor teardown freed it), so
  a respawn should follow a sweep — as the fixture orders it.
- `[SYSCALL] SYS_REPLY_RECV: reply target N not waiting` lines may
  still appear for genuinely-timed-out callers — that is the tolerated
  reply-failure path, not the defect fixed here.
- The full r01a-host suite result is recorded with the commit; one
  unrelated shared-state flake (`sec13_virtio_owner`) was observed
  earlier in the lane and passes in isolation.
