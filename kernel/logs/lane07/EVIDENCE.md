# Lane-07 Service Lifecycle — Evidence Report

Branch: `lane/07-services` — service/lifecycle integration for the
VeridianOS naming server.

## What is proven

A registered service's death does not wedge the registry or dependent
clients:

1. **Registry survives service death.** After the fixture service
   (`svc-dead`) is terminated via its own TCB capability, an unrelated
   LOOKUP returns `NOT_FOUND` normally — the naming server keeps serving.
2. **Stale binding is documented, not hidden.** The registry is a naming
   server, not a liveness oracle: a dead-name LOOKUP still returns the
   stored endpoint capability (bearer-capability semantics).
3. **Dependent call is bounded.** A CALL to the dead service's endpoint
   returns `SYS_ERR_IPC_TIMEOUT` at the armed R15 deadline — a clean typed
   error, never an unbounded wait.
4. **Authorization is enforced.** Deregistration (and binding
   replacement) requires either the recorded owner TID (from the
   kernel-delivered `RecvOutput.sender_tid`) or the supervisor badge
   (`REGISTRY_SUPERVISOR_BADGE`). An unprivileged deregister is `DENIED`
   (status 5).
5. **Supervisor-mediated restart works.** The supervisor-badged endpoint
   removes the stale name (lookup then returns `NOT_FOUND`), the service
   is respawned via TCB create/configure/start on the same slot, it
   re-registers, resolves through the registry, and answers a live call.
6. **Console stays alive.** After both kills the scripted shell
   round-trips `help`/`echo`/`mem`/`ps`/`cap` plus the lane step
   `echo l07-shell-alive` — serial→shell→echo unaffected.

## QEMU gate evidence

`run-gate.ps1` (this directory) drives `tools/ci-boot-smoke.ps1` with a
21-marker ordered profile plus `-ExtraShellSteps`.

Latest run: **RESULT: PASS — all 21 ordered markers observed; all 7
shell responses and fresh prompts observed** (build 3.8s + boot 26.4s).

Key serial lines (see `qemu-lifecycle-pass.serial.txt`):

```
142  [l07-svc] online
146  [l07-svc] registered svc-dead
150  [l07-svc] first recv w0=1033516817258236433     (0x0E57CA11CA11CA11)
151  [L07] live lookup+call OK
152  [L07] service killed
155  [L07] registry survives service death (unrelated lookup -> not-found)
157  [L07] dead-name lookup returns stale binding (documented)
158  [L07] dependent bounded call -> SYS_ERR_IPC_TIMEOUT
161  [L07] unprivileged deregister denied
165  [L07] supervisor deregister OK; dead-name lookup -> not-found
168  [l07-svc] online            (respawned instance)
172  [l07-svc] registered svc-dead
177  [L07] respawn re-register + call OK
178  [L07] lifecycle PASS
...
476-694  [L07-EMB] ... embedded registry_srv twin: same sequence,
         echo roundtrip, [L07-EMB] lifecycle PASS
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

`kernel/tests/r01a-host/src/lane07_service_lifecycle.rs` (14 tests):
registry state-machine model + source pins covering the ABI constants,
libveridian `DeregisterRequest`, registry.elf owner/deny contract, the
embedded twin, authorization matrices (deregister + re-register), stale
binding + unrelated-survival semantics, bounded IPC primitives, kernel
dead-waiter handling, fixture ordering, the supervisor respawn
sequence, and the new reply-link pairing contract
(`kernel_chained_caller_reply_link_is_paired`).

Run from a neutral directory (workspace `.cargo/config.toml` build-std
leaks otherwise):

```
env RUST_MIN_STACK=16777216 cargo test \
    --manifest-path kernel/tests/r01a-host/Cargo.toml \
    lane07_service_lifecycle
# 14 passed; 0 failed
```

## Protocol additions

- `OP_DEREGISTER = 4` and `DeregisterRequest` in `libveridian/src/ipc.rs`
- `REGISTRY_CMD_DEREGISTER`, `REGISTRY_SUPERVISOR_BADGE`,
  `REGISTRY_STATUS_DENIED` in `shared/src/syscall_abi.rs`
- Bindings record `(name, endpoint cptr, owner_tid)`; owner or
  supervisor may replace/deregister; unrelated senders get `DENIED`.

## Capability model

No new global kill authority: teardown uses the authorized TCB
capability held by the fixture (`tcb_suspend` + `tcb_delete` on its own
slot). The supervisor badge is a `CNODE_MINT` derivative of init's own
endpoint cap — agents receive WRITE-only mints and cannot forge it.
Receiver-side transactional cap deposit unchanged.

## Blockers / notes

- Stale-name lookup succeeding is intended and documented (naming vs
  liveness); proactive reaping would be a separate lane.
- `[SYSCALL] SYS_REPLY_RECV: reply target N not waiting` lines may
  still appear for genuinely-timed-out callers — that is the tolerated
  reply-failure path, not the defect fixed here.
- The full r01a-host suite result is recorded with the commit; one
  unrelated shared-state flake (`sec13_virtio_owner`) was observed
  earlier in the lane and passes in isolation.
