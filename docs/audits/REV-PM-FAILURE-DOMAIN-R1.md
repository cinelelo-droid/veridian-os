# REV-PM-FAILURE-DOMAIN-R1 — hostile re-review of the merged corrective

Date: 2026-09-27. Branch `rev/pm-failure-domain-r1-1` off
`hoplite/parion-f1e092d0` tip `daf6a2cf` (the corrective under review
is merged: `corr/pm-failure-domain-r1` commit `2dddf514`, merge
`daf6a2cf`; it answers `docs/audits/REV-PM-FAILURE-DOMAIN.md`, verdict
REVISE 0c/0M/2m/4n). Review lane — read-only on production files:
findings filed, no code fixed (pin module + this report + ledger row +
sidecar only). Commit style `pm-failure-domain-r1-rev-1: ×N`; pins
module `r_rev_pm_failure_domain_r1`
(`kernel/tests/r01a-host/src/r_rev_pm_failure_domain_r1.rs`).

Under review: (a) `let _ = tcb_delete(PM_TCB_SLOT)` replaced by a
tested re-poll once per yield inside `watch_pm`'s idle loop; (b) a new
`PM_DELETED` handled latch gating `OP_NOTIFY_EXIT` and the `pm failure
handled` marker on a confirmed delete, with a distinct
`pm delete refused — retrying next yield` print on the refuse leg;
(c) the R-PFD-2 doc fix ("machine-fatal" → "silent and
unrecoverable") and the four nit dispositions (per-leg deadline,
belt-and-suspenders notify, FAULT_REPLY revival boundary, best-effort
vspace reclaim); (d) the defect-pin re-derivations in
`r_rev_pm_failure_domain.rs`.

Verdict: **REVISE** — `0c/0M/1m/2n`. The corrective is faithful to
R-PFD-1 for the only reachable class: on a FAULTED park every
`SYS_TCB_DELETE` refusal gate is provably transient (gate-by-gate
audit below), ordering under the re-poll is exact, and the per-yield
bound cannot starve the loop it lives in — it IS init's terminal
loop. The fix stops one step short, though: **the retry conflates
transient gate refusals with permanent bound-probe refusals, so on
every terminal class where pm's thread is erased by anything other
than init's own door call the watch spins a per-yield refusal line
forever and the handled verdict + notify never fire** — and the
census table's `same` rows for KILLED/EXITED describe a landing that
can never happen on those classes.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|----------------------------|------------------|
| R-PFD-R1-1 | m | `init/src/pm_delegation.rs:593-603`; `kernel/src/syscall/helpers.rs:346-364` (`bound_tcb_thread_idx`); `kernel/src/cap/space.rs:8471-8479` (`unbind_all_tcb_objects_bound_to`); `kernel/src/sched/scheduler.rs:4360-4362` (door-erase releases pending-exit) / `4920` (reaper erase); `docs/tracku/PM-FAILURE-DOMAIN.md:145-147` (census rows) | **The re-poll has no permanent-refusal class — every `u64::MAX` is retried identically, but post-erase refusals can never resolve.** Any erase of pm's (idx, gen) — the pending-exit reaper's `delete_thread_reaping`, a `SYS_PROCESS_EXIT` sibling-gate kill, an internal `delete_thread` — sweeps ALL bound TCB objects including init's slot-1060 cap (`bound_thread` → `dead_thread` breadcrumb). From then on `bound_tcb_thread_idx` refuses permanently (`"TCB object is not bound to any thread"`, `"bound thread no longer exists"`, `"invalid TCB object"`), as do the door's own `"thread not found"` / `"incarnation changed"` legs. For a KILLED record the erase BY DEFINITION already ran (the stamp is written inside the erase hold — `delete_thread_impl:4302-4314`), so the door can never land; for EXITED the door refuses at `pending_exit_committed` until the reaper's own erase lands, then refuses at the bound probe forever. Either way init's terminal loop prints `pm delete refused — retrying next yield` once per yield, forever — an unbounded UART flood — and `PM_DELETED`, the `pm failure handled` verdict, and `OP_NOTIFY_EXIT` never fire. The census table claims KILLED and EXITED get "same" (delete-lands → notify → tombstone) handling; mechanically false — only the consult-side tombstone survives (the janitor's `tcb_bind_thread` fails on a dead tid / a `dying` one, and `lookup`'s per-hit leg tombstones in place). Reachable today: **latent** — pm's only reachable record class is FAULTED (verified: no `process_exit`/`SYS_PROCESS_EXIT` call site in pm; pm is single-threaded and sole occupant of its cspace/vspace, so the sibling gate cannot name it; init holds pm's only TCB cap, and `PM_TID` is set only on a successful spawn) — but the retry design has no terminal-refusal classification, so the first eraser that isn't init's door converts the watch's terminal loop into a spam spin that never reaches its verdict. | classify the bound-probe refusals (unbound / no-longer-exists / not-found / invalid object / incarnation mismatch) as terminal — the thread is already provably dead (the janitor probe fails on the tid by itself), so latch `PM_DELETED`, fire the notify, and print a distinct verdict (`pm already erased — lease consult-swept`) instead of retrying; alternatively bound the retry count and land a loud terminal verdict rather than an infinite identical line. |
| R-PFD-R1-2 | n | `init/src/pm_delegation.rs:600-602` | **The refusal print is class-blind.** A transient gate refusal (SMP switch-out window) and a permanent post-erase refusal emit the identical `pm delete refused — retrying next yield`; the distinguishing reason exists only on the kernel-side `[SYSCALL] SYS_TCB_DELETE: {err}` line, so the watch's own log can't tell converging from never-converging. | doc/print nit — carry the class word (or a monotonic count) so the flood-vs-transient distinction is locally legible. |
| R-PFD-R1-3 | n | `kernel/tests/r01a-host/src/r_pm_failure_domain_r1.rs:139-166` | **The transience pin binds gate-name presence, not convergence.** `delete_refusal_window_is_real_and_transient` asserts `switch_out_pending`/`is_migrating`/`active_vcpu`/`pending_exit_committed` appear in scheduler.rs — it cannot see that for a FAULTED park each gate clears (see audit below), nor that pm's reachable record class is FAULTED-only (no pm-side `process_exit` call site, single-threaded sole root occupant) — the property the whole termination argument rests on. | pin the missing half: pm has no `SYS_PROCESS_EXIT`/`process_exit` call site (pm/src census), and `clear_last_switched_out` clears `switch_out_pending == Some(cpu)` (the window's release edge). |

## Gate-by-gate: is every `SYS_TCB_DELETE` refusal transient for a Faulted park?

The task's question, audited per gate of `delete_thread_impl`
(door path, `reaping=false`) plus the pre/post-door legs:

- **`switch_out_pending` (mid switch-out register save)** — set on the
  outgoing thread inside `do_switch_inner` under both THREADS locks +
  CORE_QUEUES (scheduler.rs:2167); cleared by `clear_last_switched_out`
  on the next entry path ON THE OWNING CPU (`== Some(cpu)` guard,
  scheduler.rs:5030-5031). `park_faulted` stamps the record before
  `block_current(Faulted)` (interrupts.rs:615-621), so a remote-core
  poll inside the stamp→switch-completion window is refused — then the
  parked thread's core finishes the save (the next entry runs the tail
  — there is always the per-CPU idle thread) and the flag clears.
  **Transient, bounded by one switch.** This is exactly the window
  R-PFD-1 named.
- **`q.current == Some(idx)` (owns a core switch slot)** — `q.current`
  is reassigned inside `do_switch_inner` before the switch executes;
  same window, same release. **Transient.**
- **`is_migrating`** — a mailbox in flight; completes or rolls back.
  Only a non-running `Ready` thread may migrate (scheduler.rs:3535), so
  a Running→Faulted pm entry thread is never mid-migration — and the
  gate is transient anyway. **Transient (and unreachable for pm's
  fault).**
- **`active_vcpu`** — refuses while a vCPU latch is held. pm is not a
  vCPU runner (no VM door in its domain), and a ring-3 fault cannot
  coincide with a run (the runner is in kernel context across the run).
  If the latch were ever stale on a parked thread this gate would be
  **permanent** — a Faulted thread never resumes to clear it — but
  that requires a leaked-latch kernel bug elsewhere, not this lane.
- **`pending_exit_committed`** — refuses while a COMMITTED record
  stands; the reaper's own `delete_thread_reaping` is exempt and
  consumes the record by erasing the thread. The GATE is transient —
  but the retry never converges to success: the reaper erases first
  and the next poll dies permanently at `bound_tcb_thread_idx`.
  **Transient gate, terminal outcome — the R-PFD-R1-1 mechanism.**
- **Rendezvous / notification state** — *not refusal gates at all*.
  `remove_thread_from_ipc_queues` purges the thread unconditionally
  (pre-mark pass AND in-loop backstop), and the erase clears
  `pending_ipc`, `reply_thread`, `reply_owed`, `notification_bits`,
  `blocked_on`, `ipc_wait_cancelled`. A pm TCB bound to a notification
  holding pending IRQs does not refuse the delete — the bits are
  zeroed in-erase. A pm parked mid-rendezvous deletes fine; the peer
  side staying blocked is the documented in-flight wedge residual.
- **"stage" references** — pm's spawn stages are pm-address-space
  state, not a kernel delete gate.
- **Pre-door legs** — `lookup_typed_cptr` (WRITE on slot 1060:
  retype-minted, full rights), `current_cspace_root`,
  `ensure_tcb_target_isolation` (cross-root needs REVOKE — present on
  the retype mint), `thread_cspace_root_handle` — all static-pass for
  the bound pm cap; they refuse permanently only after a foreign erase
  (bound-probe legs above).
- **Post-erase legs that still return MAX** — `"TCB object binding
  changed during delete"` / `"invalid TCB object"`: an erase-then-
  refused outcome reports conservatively (no false success) but lands
  in the same unbounded retry — folded into R-PFD-R1-1.

## Ordering under the re-poll — SOUND

`watch_pm` is single-threaded and the delete is a synchronous syscall:
no stale refusal can be "in flight" to race `PM_DELETED`. The
success leg is strictly `delete ok → PM_DELETED → notify_pm_exit →
pm failure handled`; the refuse leg is the `else` of the same `if`.
The marker cannot precede the landing on any pass. The local
`lost = true` after the `PM_LOST` write lets the delete run on the
detection pass itself — correct, and on UP the parked switch has
already completed by the time the watch runs, so the first attempt
lands. Once `PM_DELETED` latches the delete block is skipped and the
loop idles exactly as before.

## Boundedness — SOUND for the reachable class

One door call + one print per yield is bounded per pass; `yield_now`
keeps the equal-priority fleet scheduled (RR inside 128 — verified by
the prior review); the watch IS init's terminal loop, so nothing
in-init starves. The only unbounded cost is the R-PFD-R1-1 flood on
the permanent classes. A longer-lived pm lease during the transient
window is one extra yield — immaterial (the janitor consult already
serves NOT_FOUND only after erase, and the lease reads LIVE either
way until then — identical to the pre-fix semantics in that window).

## R-PFD-2 + nit dispositions — verified against code

- **R-PFD-2**: `machine-fatal` absent; "silent and unrecoverable" +
  "no init-reaper" present. Mechanism-true — `park_faulted` parks
  init's thread `Faulted` like any ring-3 thread.
- **R-PFD-3 (per-leg deadline)**: `arm_ipc_timeout_from_frame` re-arms
  r15 at every SYS_CALL blocking point (≥2 arms on the CALL path:
  send-phase + reply-wait); "~800 ms worst per fire" matches.
- **R-PFD-4 (notify belt-and-suspenders)**: `lookup`'s per-hit leg
  probes `services[i].2` via `tcb_bind_thread` and tombstones in place
  (registry/src/main.rs:303-308) — the notify is promptness, not the
  NOT_FOUND guarantee. Accurate.
- **R-PFD-5 (revival boundary)**: `fault_reply_thread` takes
  `Faulted`/`BlockedOnException` back (`action==1` → `Ready`;
  `action==0` → `Inactive` + KILLED stamp) — the doc's "terminal
  record is not irrevocable … unreachable today (init holds pm's only
  TCB cap)" boundary is accurate.
- **R-PFD-6 (best-effort reclaim)**: `destroy_vspace` refusal retains,
  logged; pm verified single-threaded (pm/src/main.rs:29 "exactly one
  thread") so the delete is the last-binder reclaim. Accurate.

## Defect-pin re-derivations — verified broken→fixed

- `r_pfd_1_delete_result_swallowed`: on the pre-fix tree
  `let _ = tcb_delete(PM_TCB_SLOT);` was present → the now-inverted
  `!contains` assertion fails there; post-fix ordering assertions
  (`del < mark < notif < handled`) match the new code. Flips
  correctly.
- `r_pfd_2_machine_fatal_overclaim`: pre-fix doc contained
  `machine-fatal` → the now-inverted assertion fails there. Flips
  correctly.
- The corrective's new pin file additionally binds the retry shape
  (result tested, per-yield position inside the loop, distinct
  refusal print, ordering, latch decls) — adequate for the FIXED
  claim; the convergence half is unpinned (R-PFD-R1-3).

## Sweep notes (checked, not findings)

- `tcb_exit_status` resolves the `dead_thread` breadcrumb post-erase,
  so on a foreign-erase path the `PM LOST` report still lands and
  pops the record once — only the delete leg wedges (R-PFD-R1-1).
- A refused delete's fail-closed undo restores `dying` occupant-keyed
  (`generation == dead_generation && was_dying`) — a refused pass
  leaves pm's parked thread unmarked; no poison accumulates across
  retries.
- `PM_TID == 0` / unspawned-pm inertness and the `!lost` poll gate
  (record polled exactly once, popped once) unchanged and correct.
