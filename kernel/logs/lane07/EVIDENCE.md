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
   via `SYS_TCB_STATE` (syscall 71 — read-only, cap-free; the TID is the
   kernel-delivered `sender_tid` already disclosed at REGISTER, and TIDs
   are monotonic so a recycled slot can never alias the probe target).
   A dead owner (absent slot, `dying`, or permanently `Inactive`) means
   the deposited endpoint is a dead letter, so the binding is tombstoned
   in place and the lookup answers `NOT_FOUND` — **no explicit
   DEREGISTER is required**, and the tombstone persists on repeat
   lookups. A suspended/faulted owner stays bound (a supervisor can
   still resume it).
3. **Dependent call fails fast on the dead latch.** A CALL on the
   endpoint cap cached before the kill returns `SYS_ERR_IPC_PEER_DEAD`
   immediately — deleting the service drained the endpoint and latched
   it `server_dead`, so no waiter can wedge even without an armed
   deadline.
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
30-marker ordered profile plus `-ExtraShellSteps`. On this integration
base (`c1ed964`, `-smp 4` TCG) the gauntlet additionally needs init
built with `-InitFeatures boot-self-tests` (forwarded through the new
`-InitFeatures` passthrough in both scripts) and `-QemuTimeoutSec 600`.

Captured PASS serial (`qemu-lifecycle-pass.serial.txt`): all 30 markers
in order — `[L07] lifecycle PASS` (line 363), `[L07-REV] revoke-drain
PASS` (883), `[L07-EMB] lifecycle PASS` (1055), `echo l07-shell-alive`
round-trip (1253-1255).

Contention-hardening added on this base (all in init fixture code, not
the kernel semantics under test):

- `l07_service_entry` retries OP_REGISTER (60 × 4 s bounded) — under
  the boot-time registry LOOKUP flood a single 1 s CALL expired while
  queued; observed landing on retry 1–2 normally, ~50 retries under a
  4-VM contended host.
- `l07_spawn_service` polls with a 2 s deadline-sleep on a dedicated
  empty endpoint (slot 166) instead of a bare yield loop that burned
  its whole budget before a storm-delayed register could land.
- `tcb_delete_reap` — bounded-retry TCB delete; the kernel legitimately
  refuses while the doomed thread still owns a core's switch slot
  (`scheduler.rs:3599`), a transient window that outlasts a few yields
  on `-smp 4`.
- `cross_worker_call` — reply wait is now 5 s slices inside a
  heartbeat-reset liveness budget (`CROSS_WORKER_TICK`); a
  starved-but-alive worker gets unbounded patience, a wedged one fails
  observably at ~120 s.
- `validate_fault_handling` recv waits + `validate_service_lifecycle`'s
  registry probe are bounded/retried.

Remaining environment caveat: the ordered gate still fails closed on
upstream fixtures outside this lane — on a host running 3–4 concurrent
TCG VMs, init-tx gauntlet phases can starve past any reasonable bound
and QEMU has exited early with `code=unknown` under load. The
`cross-root worker call failed (map no-share)` signature previously
listed here is **resolved**: it was the `l07_recv_deadline` register-
clobber fixture bug above, not delivery loss — the reply arrived intact
every observed time.

Key serial lines (see `qemu-lifecycle-pass.serial.txt`):

```
281  [l07-svc] online
289  [l07-svc] registered svc-dead
297  [l07-svc] first recv w0=1033516817258236433     (0x0E57CA11CA11CA11)
299  [L07] live lookup+call OK
301  [L07] service killed
307  [L07] registry survives service death (unrelated lookup -> not-found)
313  [L07] unprivileged deregister denied        (dead owner: still DENIED)
321  [L07] dead-name lookup -> not-found (lazy tombstone, no deregister)
327  [L07] tombstone persists (repeat lookup -> not-found)
329  [L07] dependent call -> SYS_ERR_IPC_PEER_DEAD  (dead-latched endpoint:
                                                  immediate typed error,
                                                  no deadline needed)
335  [l07-svc] online            (respawned instance — NO dereg needed)
343  [l07-svc] registered svc-dead
353  [L07] respawn re-register + call OK
361  [L07] supervisor deregister OK; dead-name lookup -> not-found
363  [L07] lifecycle PASS
...
877  [L07-REV] endpoints revoked with waiters parked
879  [L07-REV] parked receiver -> SYS_ERR_IPC_PEER_DEAD
881  [L07-REV] queued sender -> SYS_ERR_IPC_PEER_DEAD
883  [L07-REV] revoke-drain PASS
...
1009-1055  [L07-EMB] ... embedded registry_srv twin: same sequence —
         denied → kill → survives → lazy tombstone → persists →
         dependent send PEER_DEAD → respawn re-register + echo
         roundtrip → supervisor dereg → [L07-EMB] lifecycle PASS
1253-1255  echo l07-shell-alive → l07-shell-alive
```

Files:
- `qemu-lifecycle-pass.serial.txt` — full serial capture (chardev logfile)
- `qemu-lifecycle-pass.commands.txt` — injected shell commands log
- `run-gate.ps1` — reproducible gate invocation + marker profile

## Mid-request service-death audit (wedge check)

**Question:** can a client blocked ON a service at the moment it dies
wait forever? The lifecycle fixtures only ever called into a service
that was already dead — the parked-waiter shapes needed their own
proof.

**Answer: handled, in all reachable wait classes** — verified by the
`[L07-MID]` serial fixture (init) and the host model/pins:

- **Queued senders** (`BlockedOnSend` on the svc endpoint):
  `delete_thread` -> `cap::space::fail_dead_server_endpoints` ->
  `IpcEndpoint::dead_server_drain` — bounded intrusive-queue walk
  (`MAX_THREADS`), stamps `pending_send_error` AND `frame.rax`, then a
  generation-gated wake after CAP_SPACE is released. The endpoint
  latches `server_dead`: later sends fail fast without queueing.
- **Reply-waiters** (`BlockedOnReceive` + `reply_server == dying`):
  `delete_thread` -> `fail_dead_ipc_peers` — bounded `MAX_THREADS`
  sweep, clears both pin directions, stamps `pending_send_error` +
  `frame.rax`, generation-gated wake. `[L07-MID] reply-waiter ->
  SYS_ERR_IPC_PEER_DEAD` + `queued caller -> SYS_ERR_IPC_PEER_DEAD`
  prove both wake on the kill edge.
- **The wedge window that IS the contract:** an unhandled ring-3 fault
  parks the thread `Faulted`, NOT dead — `park_unhandled_user_thread`
  runs no IPC drain (pinned by `kernel_faulted_park_runs_no_ipc_drain`)
  because a fault is survivable (fault-reply can resume the server).
  Callers stay blocked until the supervisor reaps the faulted TCB —
  `[L07-MID] faulted server: callers still blocked (wedge window, reap
  required)` then `post-reap * -> SYS_ERR_IPC_PEER_DEAD`. The typed
  failure is keyed to `SYS_TCB_DELETE`, not to the fault edge. Bounded
  callers resolve sooner via their own armed deadline
  (SYS_ERR_IPC_TIMEOUT) — never a silent hang for a deadline-armed
  client either way.

**Reconnect semantics (the explicit contract):** endpoint death binds
to the THREAD, not the OBJECT — the endpoint object survives, so a cap
cached before the kill answers again once the respawned service's first
receive clears the `server_dead` latch (`[L07-MID] pre-kill cached cap
answered post-respawn`). Clients holding a cap to a still-living
endpoint object need NO re-resolution; name-level reconnect (fresh
LOOKUP) is only needed when the binding/owner changed — the lazy
tombstone frees the dead owner's name and the respawned instance
fresh-binds under its new TID. There is NO name-based auto-rebind of
stale caps (a cap to a destroyed endpoint object stays a dead letter).

**Kernel hardening this audit added:** `fail_dead_ipc_peers`'s
reply-waiter gate required the saved frame to decode SYS_CALL — an
unreachable frame (`syscall_frame == 0` mid-transition) would have
dropped the wake with the pin already cleared, leaving the caller in an
unowned `BlockedOnReceive` forever (unreachable today, but a
fail-closed violation). The pin is now the authority: the gate fails
closed on an undecodable frame, and the sweep stamps the TCB-side
`pending_send_error` unconditionally — both SYS_CALL reply-wait resumes
consume it before reading `frame.rax` (`kernel_call_reply_wait_resumes_
consume_pending_send_error` pins all four IPC resume shapes).

**QEMU evidence:** `[L07-MID]` markers 19-24 landed on the first run —
both callers parked mid-request, service deleted, reply-waiter +
queued sender -> PEER_DEAD, phase A PASS, cached cap reopened
post-respawn; the crash verb parked the service Faulted as designed.
The first run's phase-B caller-B respawn hit the fixture's single-shot
delete window (`tcb_delete` refused while the yield-loop caller owned a
switch slot -> `TCB object already bound` x64 -> SKIP) — fixture-side
teardown gap, not a kernel wedge: the faulted-server reply-waiter then
resolved on its 5 s armed deadline (SYS_ERR_IPC_TIMEOUT), itself
evidence that a bounded waiter never hangs on a faulted service.
Fixture hardened to `l07_mid_reap` (bounded suspend+delete).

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

## Kernel defect #2 — reply-pin split (`373fb17e1`)

**Root cause:** `Tcb::reply_thread` was multiplexed over two logically
independent edges — (a) server-side owed-reply pin ("this server owes a
reply to client X") and (b) client-side wait pin ("this caller waits for
a reply from server Y"). A server mid-service that issued a nested
`SYS_CALL` had `reply_wait::begin` overwrite the same field holding its
owed client: spawn-srv handling caller 2 nested a registry LOOKUP to
server 7 and `reply_thread` flipped `Some(2) → Some(7)`. Its later
`SYS_REPLY_RECV` then consumed 7 as the owed caller, failed
`belongs_to`, dropped the real reply silently, and caller 2 wedged to
its deadline — the boot signature was
`[SYSCALL] SYS_REPLY_RECV: reply target 6 not waiting for server`.

**Fix layer:** kernel tracking, not endpoint topology — split into two
fields (`kernel/src/sched/tcb.rs`):

- `reply_thread` — exclusively the server-side owed-reply pin. Armed
  when a request is delivered to a server (slowpath, fastpath, chained
  pop); consumed by `SYS_REPLY_RECV`; preserved across unrelated
  re-parks, timeouts, and endpoint-dead drains (it is a live obligation
  owed BY this thread).
- `reply_server` — exclusively the caller-side wait pin. Armed by
  `reply_wait::begin` on `SYS_CALL`; drained when a wait instance ends
  (`begin_ipc_wait`, IPC timeout, endpoint-dead sweep); the
  `belongs_to` authentication reads it. A nested `SYS_CALL` now writes
  only `reply_server`, leaving the outstanding `reply_thread` intact.

Death sweep handles both directions (callers pinned on a dying server
are failed+woken; servers owing a dying client drop the obligation).
`SYS_TCB_DELETE` clears both. Stall dump (`l04_stall_dump.rs`) prints
both; the PI self-test seeds `reply_server` for caller-side donation.
x86_64 fastpath and generic slowpath use identical field roles
(`fastpath reply_recv_pairs_both_pins_and_belongs_to_on_reply_server`
pins the parity).

**Host regression:** `kernel/tests/r01a-host/src/lane07_reply_pin_split.rs`
(8 tests) — nested-call coexistence (owed pin survives `SYS_CALL`),
`SYS_REPLY_RECV` still authenticates the ORIGINAL caller after the
nested call, timeout/death/delete cleanup of each field independently,
and source-level pins for the `begin(reply_server)` /
`belongs_to(reply_server)` contract.

## Fixture defect found this lane — `l07_recv_deadline` register clobber

`init/src/main.rs`: the deadline receive helper mapped the syscall
output registers into the `RecvOutput` struct —
`inout rdx => out.label`, `rsi => out.sender_tid`, `rdi => out.badge`.
But SYS_RECV resumption always pulls from `pending_ipc`: the kernel
fills those fields by copyout into the `*out` buffer (r14) and never
writes the registers (rdx still holds the recv-window input 0). The asm
epilogue then overwrote the correctly-copied struct with the stale
inputs — `out.label` always read 0 on this path. The shared
`ipc_receive` helper already discards those outputs (`=> _`).

Observed as `[init-tx] cross-root worker call failed (map no-share)`:
the worker's reply WAS delivered intact (`w0 == CROSS_RESP_MAGIC`,
`len == 2`) — the fixture rejected its own valid reply on the poisoned
label. Introduced in `6483234a3`; the historical PASS serial predates
the helper (it used `recv_word`/`ipc_receive`), so the bug was never
covered by a green gate. Fix discards the three register outputs like
`ipc_receive` does; reason-tagged failure prints added to
`cross_worker_call` so a future failure names the leg (request send /
hard recv error / reply mismatch w/ sender+badge / flat budget).
`l07_svc_recv` had the same mapping hazard (fields unread — fixed for
consistency). With the fix the cross-root phase completes
(`frame cross-root share test OK` observed in-gate).

Two further gate blockers found downstream of it:

- `CPTR_ECHO_ENDPOINT` collided with root slot 32 after
  `AGENT_MEM_UNTYPED_SLOTS` grew its sixth block there (upstream
  `96c156ea98`) — `SYS_RETYPE` correctly refused `destination slot
  already occupied` at the first echo spawn. Moved to slot 44 (free
  band between the echo code frames 35..=42 and registry block 51).
- `cross_worker_call`'s flat no-progress budget (24×5 s) could not
  distinguish a CPU-starved worker from a dead one — under the
  agent-benchmark flood (`bench_256` ≈ 200 s wall under TCG) a live
  worker produced no `CROSS_WORKER_TICK` for >120 s. The wait now
  learns the worker tid from `sender_tid`, fails fast on
  `SYS_TCB_STATE == MAX` (provably dead), and gives a live worker 320 s
  of patience.

Further contention windows hardened in the same pass (all init
fixture-side, same bounded-retry discipline as `tcb_delete_reap`):

- `[L07-EMB] echo respawn`: `tcb_create` on the just-deleted slot can
  refuse while the doomed thread still owns a core's switch slot —
  now retried 64× with yields.
- `suspend after restart-at`: `SYS_TCB_SUSPEND` refuses while the
  recovered thread is still running on another core — retried 64×.
- `require_registry` (agent spawn): a 1 s LOOKUP timeout under the
  agent-benchmark flood meant "live but late", not dead — a dead
  endpoint returns `SYS_ERR_IPC_PEER_DEAD`, not timeout — so timeouts
  are now retried bounded (8×) instead of terminal.
- `CROSS_CMD_PROTECT_SHARE_RO`: `SYS_FRAME_PROTECT` TLB-shootdown IPI
  timeouts are typed and leave the page unmapped — one bounded retry.

Remaining gate flake outside this lane: `SYS_FRAME_PROTECT` TLB
shootdown IPI timeouts can persist past the single retry under extreme
load (lane09 territory), and QEMU itself has exited early
(`code=unknown`) or hit the shared `.lck-qemu` mutex cap several times
on a host running 4–5 concurrent TCG VMs — infrastructure contention,
not guest correctness.

## Gate-script defect found and fixed

`tools/ci-boot-smoke.ps1`: the scripted-shell matcher normalized the
serial reply with a single `\r\n`→`\n` pass, but the wire emits
`\r\r\n` (kernel console CRLF through a TX layer that also expands bare
`\n`). The leftover `\r` broke the `echo hi\nhi\n` expectation — the
shell was healthy, the match was not. The reply window now strips all
`\r` before matching.

## Host tests

`kernel/tests/r01a-host/src/lane07_service_lifecycle.rs` (19 tests):
registry state-machine model + source pins covering the ABI constants
(including `SYS_TCB_STATE = 71` in both twins), the scheduler's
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
    lane07
# 45 passed; 0 failed  (19 lifecycle + 18 revoke-drain + 8 reply-pin split)
# Full suite: 2082 passed; 0 failed; 19 ignored
```

## Protocol additions

- `OP_DEREGISTER = 4` and `DeregisterRequest` in `libveridian/src/ipc.rs`
- `REGISTRY_CMD_DEREGISTER`, `REGISTRY_SUPERVISOR_BADGE`,
  `REGISTRY_STATUS_DENIED` in `shared/src/syscall_abi.rs`
- `SYS_TCB_STATE = 71` in `shared/src/syscall_abi.rs` +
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
  already-deposited endpoint cap — it fails immediately with the typed
  `SYS_ERR_IPC_PEER_DEAD` on the dead-latched endpoint.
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


## Init defect — cap-deposit low-slot leak (marker-35 stall)

**Root cause.** The kernel deposits a reply's transferred caps into the
LOWEST free root-CNode slot (16+), and no init consumer ever reclaimed
its deposit. Each successful named LOOKUP (`svc-dead` on the real
registry, `echo` on the embedded twin, `vfs` for the spawn-srv session)
leaked one low slot permanently. With bootstrap + fixture caps filling
most of 0..32, a handful of lookup hits marched the deposit window into
the embedded-echo fixed window at 33..44: the second post-fixture
`retype_tcb(CPTR_ECHO_TCB=33)` refused `destination slot already
occupied` and `validate_multi_process` bailed before the `[L07-EMB]`
markers — observed twice as the gate stalling at marker 35/40
(`[init-tx] echo tcb retype failed` + `SYS_RETYPE: destination slot
already occupied` on serial).

**Fix — relocate every used deposit, reclaim every unused one**
(`init/src/main.rs`):

- `relocate_deposit(dep, dest)` — MOVES the deposited cap to a
  dedicated fixed slot (revoke-then-move refresh, so repeated lookups
  reuse one slot); the move empties the deposit slot in the same call.
  Consumers: `l07_lookup_svc_cap` -> slot 174,
  `test_registry_lookup` -> 175, the multi-process echo resolve ->
  176, the vfs session cap -> 2006.
- `reclaim_reply_caps(&out)` — revokes the deposit slot when a reply
  unexpectedly carries a cap the caller drops; wired onto the six
  `l07_registry_call` miss/deny/lookup sites and
  `test_registry_cmd_status`.

The relocation MUST be a MOVE, not copy-then-revoke. First-cut of the
fix used `cnode_copy(dep -> dest)` + `cnode_revoke(dep)` — but COPY
stamps `dest` as a CDT *child* of the deposit edge, and REVOKE
invalidates the whole subtree: the fresh `dest` cap was swept with its
parent, the slot read back empty, and `l07_call_deadline` on it
refused `SYS_CALL: invalid capability pointer` (`[L07] live call
FAILED (ret=MAX)` — gate run of 2026-10-23 stalled at marker 10/40
with `next expected: '[L07] service killed'`). `SYS_CNODE_MOVE`
carries the cap's own CDT edge across unchanged — the authority
survives at `dest`, and the source slot is emptied atomically (no
window where both slots hold the cap, so no amplification).

All relocated caps address the same endpoint object, so call
semantics are unchanged: the EMB dead-letter send still observes
`SYS_ERR_IPC_PEER_DEAD` on the pre-kill cap, and the respawn proof
still resolves the refreshed fixed slot. Deposits now exist only
transiently inside a call — lookup volume can never again collide with
a fixed retype target.

## Supervisor faulted-reap — the bounded end of the wedge window

The `[L07-MID]` phase-B fixture proved a *faulted-but-live* server is
the one remaining wedge window: the kernel parks the thread
`ThreadState::Faulted` (resumable — a fault is not death), runs no IPC
drain, and callers stay blocked until someone deletes the TCB. The
fixture drove the delete itself; the production path is the spawn-srv
sweep (`init/src/main.rs` `sweep_spawn_rows`):

- `DynRow` records the child's kernel tid at `mark_live`
  (`spawn_component` now returns the `SYS_TCB_CREATE` tid via
  `tid_out`; the GCP-agent spawn passes a sink — it is not a dynrow).
- Every ~250 ms sweep wake probes LIVE rows with
  `libveridian::syscalls::tcb_state(tid)` — the quiet, cap-free
  `SYS_TCB_STATE` read (the fault-snapshot probe logs a refusal per
  empty read and cannot poll). Raw state `7`
  (`THREAD_STATE_FAULTED_ABI`, pinned to `sched/tcb.rs`
  `Faulted = 7`) counts a tick via `note_faulted_tick`.
- At `FAULT_REAP_GRACE = 4` consecutive faulted reads (~1 s grace —
  long enough for a hypothetical out-of-band `FAULT_REPLY` to resume
  the thread and clear the count), the sweep prints the reap verdict
  once, `tcb_suspend` + `tcb_delete` the row TCB, and drains through
  the normal LIVE -> DRAINING -> FREE path recording
  `DYN_CAUSE_FAULTED` (`tasks` renders `last: <name> faulted`).
- The delete edge is the same commit edge the kernel's
  `fail_dead_ipc_peers` machinery keys on, so every blocked caller
  wakes `SYS_ERR_IPC_PEER_DEAD` — bounded ~1 s worst case, typed, and
  no row can livelock: a refused delete retries on the next sweep,
  and `DRAIN_RETRY_MAX` consecutive drain failures still retire the
  row `DEAD`.
- `run` components never carry a fault handler (the loader mints
  none), so in practice the park is terminal and the reap always
  lands; a handler-resumed component would simply clear its tick
  count on the next healthy probe and keep its LIVE row.

QEMU evidence payload: `spawn_fault.elf` (new crate, staged into the
initramfs) prints `[SF] alive tid=N`, executes `ud2` (vector 6), and
the scripted gate's `-ExtraShellSteps` drives `run spawn_fault` ->
`tasks` -> `mem` -> `ps` -> `tasks`, asserting
`last: spawn_fault faulted` after the grace window.

## Fresh host results (this pass)

```
env RUST_MIN_STACK=16777216 cargo test     --manifest-path kernel/tests/r01a-host/Cargo.toml lane07
# 52 passed; 0 failed
env RUST_MIN_STACK=16777216 cargo test     --manifest-path init/tests/exec-loader-host/Cargo.toml
# 64 passed; 0 failed   (DynRows tid/fault-tick/fault-epitaph coverage)
env RUST_MIN_STACK=16777216 cargo test     --manifest-path kernel/tests/r01a-host/Cargo.toml
# 2089 passed; 0 failed; 19 ignored
```

The `mm_agent_mem_ceiling` source pin was updated to the real
contract: `require_registry` retries `SYS_ERR_IPC_TIMEOUT` bounded
(8x) because a dead endpoint answers `SYS_ERR_IPC_PEER_DEAD`, never a
timeout — a timeout means "live but late" under CPU flood.

## Second-pass gate hardening (2026-10-23)

Three fixture-side flakes surfaced once the kernel semantics were
correct - all bounded, none a service-death wedge:

1. **Reply-waiter arming race -> false FAIL.** The post-deregister
   OP_LOOKUP once observed `FAIL: deregistered name still resolves`.
   Serial proved the registry DID answer NOT_FOUND but the reply was
   dropped: `SYS_REPLY_RECV: reply target 4 not waiting for server` -
   the caller had not armed its reply-wait when the server replied
   (SMP race; the registry side already tolerates it with
   `reply-failure tolerated: re-arming receive`). Fix: the lookup is
   retried bounded (8x, 250 ms pacing) only while the transport reports
   TIMEOUT/u64::MAX; a real resolution still fails closed.
   `init/src/main.rs` `validate_service_lifecycle` tail.

2. **TCG starvation vs 5 s tripwire.** Under foreign-QEMU CPU
   contention the mid-request fixture's 5 s armed deadline fired before
   the fixture's own `tcb_suspend`+`tcb_delete` choreography landed -
   caller A woke SYS_ERR_IPC_TIMEOUT (u64::MAX-1) instead of
   PEER_DEAD; caller B still woke PEER_DEAD. The deadline is a
   tripwire, not the mechanism, so it was raised to 20 s for both
   callers (still bounded; a true wedge still resolves typed).
   Host pin updated in `lane07_service_lifecycle.rs`.

3. **EMB respawn CSpace reseed.** The embedded-twin respawn stalled at
   the re-register poll: echo came `[echo-srv] online` but its
   fire-and-forget `SYS_SEND` REGISTER (error return discarded) could
   not land - the kill-side teardown can drain the dead thread's CNode
   and this ABI has no foreign-CNode slot delete. Fix: revoke the ROOT
   cap over `CPTR_ECHO_CSPACE_ROOT`, retype a fresh CNode into slot 34,
   and re-install the four seeds (self/registry/echo-ep/send-only)
   exactly like initial spawn - deterministic under either teardown
   state. `init/src/main.rs` `validate_embedded_lifecycle` restart
   block.

**QEMU infra notes (not guest defects):** two earlier runs saw the
QEMU process exit silently mid-gate (`qemu-err` shows only the serial
socket disconnect; no panic/panic-adjacent serial). Classified as
host-side/shared-CI instability - the clean 2026-10-23 run reached
38/40 markers with every lane-07 assertion landed before the fixture
stall above; foreign lanes' QEMU instances contended on every flaky
run. Shared `.lck-qemu`/`.lck-build` waits consumed real time
(lock-wait 653 s on the 38/40 run alone).
