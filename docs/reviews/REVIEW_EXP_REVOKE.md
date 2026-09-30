# REVIEW_EXP_REVOKE — hostile self-review of `exp-revoke` (A-EXP-REV-1)

- **Scope:** branch `exp/cdt-revoke-cascade` (base `wave1/integration`
  @ `73a3bcedf`), the PHASE 2 implementation before the corrective:
  `shared/src/syscall_abi.rs`, `kernel/src/syscall/{abi,mod}.rs`,
  `kernel/src/cap/space.rs`, `kernel/src/sched/{tcb,scheduler}.rs`,
  `kernel/src/ipc/{endpoint,notification}.rs`,
  `kernel/src/arch/x86_64/syscall.rs`, the ipc-model, and the host pins.
- **Method:** read every wait bind, every wake path that can reach a
  stamped wait, and every resume path of a woken waiter. For each
  path, ask: can the revoke (a) strand a wait, (b) cancel a wait it did
  not authorize, (c) double-wake, (d) return a wrong word, (e) break a
  lock order, (f) panic on a user path.
- **Grades:** C = critical, M = major, m = minor, n = note.

## Verdict

**REVISE** — 0 C / 1 M / 1 m / 4 n. One major defect (F-EXP-REV-1):
the fastpath-parked REPLY_RECV wait gets a wrong return word. Every
finding is closed by `docs/tracku/CORR_EXP_REVOKE.md`.

## Findings

| id | grade | where | finding | disposition |
|---|---|---|---|---|
| F-EXP-REV-1 | **M** | `kernel/src/arch/x86_64/syscall.rs` REPLY_RECV fastpath no-next arm (`ep.push_recv(current_idx)` + `stamp_wait_auth`), `kernel/src/cap/space.rs` `cancel_revoked_waits` | The fastpath re-parks the server as `BlockedOnReceive` on the endpoint queue and sets `switch_ctx.rsp = frame_addr - 56`, so the resume goes through `fastpath_resume_trampoline`. That trampoline pops the saved `SyscallFrame` and returns to user; it never runs the slowpath consume chain. The PHASE 2 code stamped this wait, so a revoke cancelled it by setting `ipc_cap_revoked` and waking it. Result: the server returned to user with `rax = 34` (its own syscall number, still in the saved frame) instead of `SYS_ERR_IPC_REVOKED`, and the flag stayed armed. A stale flag is a latent leak: a later block site that does not bind through `prepare_waiter` could consume it as a spurious REVOKED. Audit note A-FP-1-4 ("not queue-bound") holds for the CALL-parked caller only; the REPLY_RECV server park IS queue-bound. | **FIX** — mark the fastpath stamp `frame_resume = true`; the cancel writes the word into the parked frame's `rax` and does not arm the flag; a frame-resume wait without a bound frame is refused before the unlink. Defect pin `fastpath_parked_wait_gets_frame_word`. |
| F-EXP-REV-2 | m | `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` §2 | The error table stopped at `MAX-18`, and the text "`u64::MAX-19` and below are **free/reserved**" was already false at the base (A-SCH-1-1 allocated MAX-19) and is more false now. A userland author reading the contract would not find either IPC word. The sentence is a pinned needle (`r36_7`), so it cannot be edited in place. | **FIX** — add the `MAX-19`/`MAX-20` rows and a superseding amendment note directly under the sentence; the lifecycle paragraph names `Revoked`. |
| F-EXP-REV-3 | n | `kernel/tests/r01a-host/src/r_shared_audit1.rs` (v) | The strict-descending alphabet census `codes: [u64; 20]` ends at MAX-19. It passes, but it no longer covers the whole alphabet, so a future mint that reused MAX-20 would not trip it. | **FIX** — extend to 21 codes with the MAX-20 anchor. |
| F-EXP-REV-4 | n | `cancel_revoked_waits` → `unblock_thread` | Pre-block window: the door binds the wait under `CAP_SPACE`, drops it, and then calls `block_current`. A revoke on another cpu in that window finds the thread still `q.current` with state `BlockedOnReceive`, sets the flag, and `unblock_thread` pushes it Ready. `block_current_inner` then sees `Ready`, does not block, and the syscall re-checks its flags and returns REVOKED. This is the same shape as the destroy wake and a peer delivery in that window. | **SOUND** — no change; recorded. |
| F-EXP-REV-5 | n | SYS_CALL reply wait (`BlockedOnReply`), fastpath CALL park | Queue-less waits are not cancelled. The caller already delivered; completion is bound to the server's `reply_owed`, not to the revoked cap. `cancellable` also refuses `reply_thread.is_some()`. | **SOUND by design** — recorded in the ADR §3 and the amendment "Out of scope". |
| F-EXP-REV-6 | n | `revoke_cap_in_slot` snapshot before `CDT.lock()` | TOCTOU check. The snapshot reads THREADS outside CDT (lock order). Every writer of `ipc_wait_auth` and every queue bind/pop runs under `CAP_SPACE`, which the revoke's caller holds for the whole call: the door helpers, the fastpath (it holds `CAP_SPACE` from the `try_lock` through the park), `prepare_waiter`, and the notification bind. The only writers outside it are the consume/delete clears, and the cancel's identity check `(blocked_on, ipc_block_seq, ipc_wait_auth)` refuses any instance that moved. Stack: the watch vector is bounded by `MAX_THREADS` (256), the same order as the existing 256-entry `candidates` vector, inside a 128 KiB kernel stack. | **SOUND** — no change; recorded. |

## Checks that passed (no finding)

- **Double wake:** destroy outranks revoke. The reclaim pass runs
  before the cancel and drains a destroyed object's waiters; the
  cancel then finds `blocked_on` cleared (identity miss) or
  `ipc_object_destroyed` set (pre-check refusal). Pin
  `destroy_outranks_revoke`.
- **Wrong instance:** the seq-gated stamp plus the identity check mean
  a re-bound wait is never cancelled for an older authority. Pins
  `rebind_clears_authority`, `predead_edge_not_charged`.
- **Popped / in-flight:** the identity-gated `remove_thread` is the
  linearization point under `CAP_SPACE`. Pin
  `popped_in_flight_wait_is_not_cancelled`.
- **Stranding:** the pre-check runs before the unlink, so a refused
  wait stays linked. Pin `committed_install_refuses_before_unlink`.
- **Lock order:** CAP_SPACE → THREADS (snapshot, stamp, cancel);
  CAP_SPACE → CDT (walk); CAP_SPACE → CORE_QUEUES → THREADS
  (`unblock_thread`). THREADS is never taken inside CDT. Pin
  `revoke_walk_order`.
- **Panics:** no `unwrap`/`expect`/`panic!` on the new kernel paths.
  `THREADS[..]` is indexed only by the `0..MAX_THREADS` snapshot loop,
  by snapshot indices taken from it, or by `current_thread_idx()`.
  Every miss is a `continue`/`return`.
- **Model:** ipc-model I7 (revoke-wrong-instance, revoke-over-delivery,
  revoke-count, revoke-stranded) holds on the bounded exploration. The
  model abstracts the resume channel, so F-EXP-REV-1 is a
  production-only defect; it is pinned on the host shim.

## Out of scope (surfaced, not fixed here)

The destroy wake has the same resume gap as F-EXP-REV-1: a
fastpath-parked REPLY_RECV server woken by an endpoint destroy also
resumes through the trampoline with `rax = 34` and a stale
`ipc_object_destroyed`. It predates this lane (fastpath lane
A-FP-1-4). The corrective helper `deliver_parked_frame_rax` is the
natural fix; it is left to the owning lane.
