# REV-PM-FAILURE-DOMAIN — hostile review of the merged pm watch

Date: 2026-09-27. Branch `rev/pm-failure-domain-1` off
`hoplite/parion-f1e092d0` tip `8791f43a` (the lane under review is
merged: `feat/pm-failure-domain` commit `61927347`, merge `8791f43a`;
report of record `docs/tracku/PM-FAILURE-DOMAIN.md`; residual closed
is PM-DOMAIN.md's failure-domain section — pm's entry thread IS the
spawn door, a `[PM] PANIC` → `halt()` left an extant-but-unserved
endpoint wedging every `ipc_call` forever). Review lane — read-only on
production files: findings filed, no code fixed (pin module + this
report + ledger row + sidecar only). Commit style
`pm-failure-domain-rev-1: ×N`; pins module `r_rev_pm_failure_domain`
(`kernel/tests/r01a-host/src/r_rev_pm_failure_domain.rs`).

Under review: (a) init's idle loop polls `tcb_exit_status(PM_TCB_SLOT)`
once per yield; (b) on a terminal record it prints `[init] PM LOST`,
`tcb_delete`s pm's thread — claimed load-bearing because a Faulted park
stays bound and the registry janitor's `tcb_bind_thread` probe reads it
LIVE — then fires a 400 ms-deadline `OP_NOTIFY_EXIT` so the `pm` lease
tombstones; (c) no respawn, because the live census died with pm's
vspace and revoking pm's root CNode would cascade-kill every
door-spawned band.

Verdict: **REVISE** — `0c/0M/2m/4n`. Every load-bearing claim the lane
makes verifies at mechanism level — the Faulted-park-probes-LIVE claim
is exactly right, the delete genuinely is the death-proof, the ordering
is synchronous and correct, the notify is honestly deadline-armed, and
the no-respawn bound is accurate. But two findings are wrong at the
edges the lane itself cares about: **the delete's result is swallowed
behind a fire-once latch and an unconditional success marker** — a
refused delete (reachable under the kernel's own SMP concurrency model
in the record-stamp→switch-completion window) silently restores the
exact live-lease-on-a-dead-door wedge the lane exists to close, while
the serial log claims `spawn surface closed`; and **"init's own death
is machine-fatal by construction" overstates the bound** — a faulted
watch thread parks like any domain thread, the machine keeps running,
and nothing reports it.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|----------------------------|------------------|
| R-PFD-1 | m | `init/src/pm_delegation.rs:560-562`; `kernel/src/arch/x86_64/interrupts.rs:614-621`; `kernel/src/sched/scheduler.rs:4019,4194`; `registry/src/main.rs:565-575` | **`tcb_delete` is a failable door whose result is discarded (`let _ =`), after `PM_LOST` is already latched and before an unconditional `pm failure handled — spawn surface closed` print.** `SYS_TCB_DELETE` fail-closes on `switch_out_pending.is_some()` / `q.current == Some(idx)` ("mid switch-out", "owns a core switch slot"), `is_migrating`, `active_vcpu`, and `pending_exit_committed`. The reach: `park_faulted` calls `record_exit_status` *before* `block_current(Faulted)` — the record is visible to a remote-core poll while the park's own switch is still in flight, so on an SMP profile a `tcb_delete` arriving in that window refuses. Refused delete → notify still fires → the janitor's bind reads the still-bound parked thread LIVE → `LEASE_OWNER_LIVE`, no tombstone → `PM_LOST` latched → never retried → `pm` keeps minting wedging caps forever *and* the log says it was handled. TCG evidence pins `-smp 1` (tools/run-r25-11-tcg.sh:113) so the window is unreachable on the current fixture, but the kernel's concurrency model is SMP (4 `CORE_QUEUES`, migration mailboxes) — the one-shot-on-failable-door shape is wrong under it regardless. | retry `tcb_delete` on later passes until it lands (its refusal gates are transient — the parked thread's save completes); keep `PM_LOST` as the death latch if desired but gate the handled-marker + notify on the delete actually succeeding; a refused delete should print distinctly, never "failure handled". |
| R-PFD-2 | m | `docs/tracku/PM-FAILURE-DOMAIN.md` ("its own death is machine-fatal by construction"); `kernel/src/arch/x86_64/interrupts.rs:603-621` | **init's death is silent and unrecoverable, not machine-fatal.** If init's watch thread faults, `park_faulted` parks it `Faulted` like any ring-3 thread — the kernel keeps scheduling, spawned domains keep running, and no agent reports it ("the kernel spawns no init-reaper" is the accurate half). The system degrades quietly — spawn surface dead, watch dead, nothing notices — precisely the failure class the lane exists to make loud. The honest bound is "one watch rung, no tower" — which the doc also says; the "machine-fatal" phrasing claims a containment the mechanism doesn't provide. | doc-only — restate as unwatched-and-unrecoverable (silent), drop "machine-fatal". |
| R-PFD-3 | n | `init/src/pm_delegation.rs` (`WATCH_NOTIFY_DEADLINE_US`); `kernel/src/syscall/mod.rs:3468-4047` | **"400ms-deadline-armed" is per blocking leg, not per call.** `arm_ipc_timeout_from_frame` re-arms the full r15 budget at each of SYS_CALL's 8 blocking points (send-phase and post-delivery reply waits), so a wedging registry costs up to ~800 ms per fire, not one 400 ms. Still bounded, still honest — a refused arm returns `SYS_ERR_IPC_TIMEOUT` typed — but the prose implies a single-call bound. | doc-only — state the per-leg semantics. |
| R-PFD-4 | n | `registry/src/main.rs:286-315` (`fn lookup` per-hit consult) | **The notify is redundant with the consult for the unwedge guarantee.** `lookup`'s per-hit leg probes `services[i].2` and tombstones a dead-owner row in place — after the delete lands, the next `pm` LOOKUP self-tombstones even if the `OP_NOTIFY_EXIT` is lost to its deadline. The notify's marginal value is prompt teardown (tombstone + deposit revoke of *all* pm-owned rows without consult traffic), not the NOT_FOUND guarantee the doc credits it with. Harmless, but the mechanism description assigns the wrong load-bearer: the delete carries everything; the notify is janitor promptness. | doc-only — clarify which leg is load-bearing. |
| R-PFD-5 | n | `kernel/src/sched/scheduler.rs:3780-3840` (fault-reply restart arm) | **A terminal record is not irrevocable.** `SYS_TCB_FAULT_REPLY` can take a `Faulted` thread back to `Ready` — the watch latches on "record exists", not "death is permanent". Unreachable today: only init holds pm's TCB cap (slot 1060) and init never fault-replies. Worth one documented boundary line. | doc-only — bound the latch's permanence assumption. |
| R-PFD-6 | n | `kernel/src/syscall/mod.rs` (SYS_TCB_DELETE tail — `destroy_vspace` refusal logs "retained"); `pm/src/main.rs:29` | **"Reclaims pm's vspace" is best-effort and conditional.** The DQ-28-4 last-binder reclaim can refuse and retain (logged); it is correct only because pm is verified single-threaded ("exactly one thread"). Both hold today — the doc states the reclaim unconditionally. | doc-only — mark the reclaim best-effort and conditioned on single-binder. |

## Verified sound (mechanism level — pins bind these shapes)

**Watchdog reachability.** Exactly one init thread reaches the watch:
the kernel spawns role 1 (`init-tx`) or role 3 (`init-r01b3`) as the
provisioner — mutually exclusive at `create_user_thread` (feature
`r01b-runtime-ipc` picks one literal) — and only `arg0 == 1 || arg0 ==
3` enters the provision arm whose terminal statement is
`pm_delegation::watch_pm()`, strictly post-`signal_bootcheck_ready()`.
Every userland thread (init, pm, domains, agents) sits at priority 128
with round-robin inside the level, so the poll's "once per yield" is
contention-safe: a same-priority fleet can delay, never starve, and no
in-tree thread outranks it. The poll is the unconditional head of the
loop body — there is no code path where the loop yields without
polling. A pm that dies mid-provision still reports: `PM_TID` is
recorded before the pack build and the ADR-0013 record persists until
popped. `PM_TID == 0` (pm absent or spawn failed) keeps the watch inert
and the loop identical to the old bare yield — verified.

**Ordering.** Fully synchronous: `tcb_exit_status` pop → `PM_LOST`
latch → marker → `tcb_delete` → `OP_NOTIFY_EXIT` CALL — the notify
cannot fire before the delete completes, and the janitor re-proves on
arrival anyway (the hint is never trusted). The only hazard is the
swallowed failure in R-PFD-1, not a race.

**Faulted-park claim — TRUE.** `park_faulted` stamps
`EXIT_CLASS_FAULTED<<32 | vector | err<<8` then `block_current(Faulted)`
— no `dying`, no unbind, the CSpace root stays. The janitor's probe
(`SYS_TCB_BIND_THREAD`) fails only on tid-gone or `dying`
("target thread is dying or gone") or a root-less thread; a parked
pm passes all three → bind succeeds → `LEASE_OWNER_LIVE` → tombstone
refused. The delete is the *only* death-proof: erase clears the tid
binding, the probe fails, the row falls. Verified — the lane's central
claim is not hand-waving.

**Mid-flight delete semantics.** `tcb_delete` fires only after a
terminal record, so pm's thread is already `Faulted`/erased — never
mid-syscall. pm is single-threaded (`pm/src/main.rs`: "exactly one
thread"), so the delete is the last-binder vspace reclaim too. In-flight
RUN/RUNV callers get a wedge, not UB and not a clean error: a sender
parked in the door endpoint's send queue, and a delivered-but-unreplied
CALL waiter (`reply_thread` naming pm), both stay parked —
`delete_thread` purges pm's *own* queue links and clears pm's
`reply_thread`/`reply_owed` but nothing walks the reverse edge to wake
the waiters. The doc's "in-flight callers stay blocked … no in-band
retract" is accurate — `SYS_ERR_OBJECT_DESTROYED` would wake them, but
that requires destroying the door endpoint, which lives in pm's root —
i.e. the fleet-kill path the lane rejects.

**Non-respawn bound — accurate.** Band TCB/CNode/stage slots live in
pm's root for the domain's lifetime (`spawn_pool::program_band`,
`revoke_band`); deleting pm's root CNode object destroys the band TCB
objects and kills the fleet's threads — the cascade-kill claim is
mechanically right, and a respawn preserving the fleet has no path
because pm's spawn-side caps are exactly the fleet's lifelines. The
claim is a real bound, not a gap in hiding.

**Self-watch — honest residual, wrong word.** "One watch rung, no
tower" is the truth; "machine-fatal" is not (R-PFD-2).

**Detection chain end-to-end.** `[PM] PANIC` → `halt()`'s ring-3 `hlt`
→ #GP at IOPL=0 → `park_faulted` → FAULTED record. pm registers no
fault handler (no `SYS_TCB_SET_FAULT_HANDLER` call site in pm), so the
park arm is the only door. Kernel kills stamp KILLED; the reaper's
committed-exit path stamps KILLED under first-terminal-wins. A clean
EXIT would refuse the delete ("teardown is the reaper's") but still
tombstone — the exit path marks `dying`, which fails the janitor's
bind by itself. The only pop-on-read consumer of pm's entry record is
init's cap — no competing reaper exists.

## Sweep notes (checked, not findings)

- The arg0==0/2 init threads keep a bare `yield_now` spin — by design
  (evidence-role threads); the provisioner is the watch. The lane's
  pin comment ("the only surviving `loop { yield_now(); }` is the
  unreachable `unknown role` arm") is imprecise — the assertion it
  guards (`watch_pm();}else{`) still binds correctly.
- A pack-build FATAL leaves `PM_TID` set on a live-but-unprovisioned pm
  — the watch correctly stays silent (live thread, no record): pm is
  parked-live, matching the live-lock residual class.
- `delete_thread`'s post-erase KILLED stamp rewrites the record for
  any later reader of the dead-bound breadcrumb — kernel-designed
  evidence policy (first-terminal-wins), not a lane defect.
- Watch cost: one `SYS_TCB_EXIT_STATUS` syscall per yield — the same
  spin the bare loop had plus a bounded syscall; no allocation, no
  lock-order edge.
