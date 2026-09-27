# EXIT-STATUS-R1-CORRECTIVE — closing REVIEW-EXIT-STATUS-1

Corrective on `feat/exit-status-1` (tip `9dc7ead5`), branch
`corr/exit-status-1-r1`, closing `docs/reviews/REVIEW-EXIT-STATUS-1.md`
(verdict REVISE — 0c/1M/3m/2n). Report + pin lane name
`exit-status-r1-corr`.

## Findings → closures

### F-ES1-1 (M) — FAULTED unreachable on init's surface

The sweep's liveness probe was `tcb_set_priority(band.tcb_slot,
SPAWNED_DOMAIN_PRIORITY) == u64::MAX`: a *bound* parked-Faulted thread
returns `Ok` on the unchanged-priority no-op (no state gate), so a
faulted domain read as live forever. `op_kill`'s success leg
`tcb_delete`d without reading `tcb_exit_status` first — the door's own
KILLED record then overwrote FAULTED unread (same-key refresh was
last-writer-wins, F-ES1-3). `SPAWN_STATE_FAULTED` was dead code.

Fix (`init/src/spawn_door.rs`): new probe `band_dead_status(band) ->
Result<Option<u64>, ()>` — the priority no-op still detects an *erased*
bound thread (and consumes any raced record so it publishes rather than
dying unread); on a *still-bound* cap it consults
`SYS_TCB_EXIT_STATUS` — the terminal authority — `Some(word)` is
bound-terminal (parked FAULTED / fault-reply park / raced kill),
`None` is live. `reap_dead_bands` and `op_kill` both route through it;
`reap_dead_band(pool, index, band, status)` publishes the consumed
word. `op_kill`'s live leg additionally reads `tcb_exit_status` *after*
the delete — first-terminal-wins (F-ES1-3) preserves a FAULTED that
landed between probe and delete — and dispatches FAULTED →
`mark_exited`, anything else → `mark_killed(status)`.

### F-ES1-2 (m) — internal `delete_thread` kills wrote no record

`delete_thread_impl` gained `kill_reason: u64`; the erase tail (after
`unbind_all_tcb_objects_bound_to`, generation already captured) stamps
`KILLED<<32 | kill_reason` under `if !reaping`. Callers:
`delete_thread` → `EXIT_REASON_KERNEL_TEARDOWN` (PROCESS_EXIT sibling
teardown, `teardown_booted_component`), new `delete_thread_door` →
`EXIT_REASON_TCB_DELETE` (the SYS_TCB_DELETE arm now calls it), and the
fault-reply action-0 park records `KILLED<<32 | FAULT_REPLY_PARK` at
the `ThreadState::Inactive` transition. `delete_thread_reaping` passes
`true`/`0` — the reaper's delete never stamps KILLED over the EXITED
record it is consuming. New ABI consts adjoined in both twins
(`EXIT_REASON_KERNEL_TEARDOWN = 1`, `EXIT_REASON_FAULT_REPLY_PARK = 2`).

### F-ES1-3 (m) — same-key refresh was undocumented last-writer-wins

`record_exit_status` is now **first-terminal-wins**: the same-key leg
early-returns without writing — a standing FAULTED record can never be
overwritten by a later door KILLED stamp. The remaining fall-through
(free slot → same-index supersede evict → drop-new) is unchanged;
teardown is still never refused. Encoded in code (the fn's doc comment
names the policy) and in ADR-0013 ("Ordering — first-terminal-wins").
The kernel self-test asserts `take_exit_status(T0, 8)` returns the
FIRST word (`1 << 32`) after a same-key rewrite.

### F-ES1-4 (m) — "killer holds no post-delete read path" was false

`unbind_thread` moves the binding into `dead_thread`, so the killer's
cap is dead-bound and readable via SYS_TCB_EXIT_STATUS. The ADR
paragraph is corrected ("Killed-record observability (corrected)") and
the TCB_DELETE arm comment now states the deleting cap is *not*
consumed — it is left dead-bound, so the killer (and any other READ
holder) can pop the record.

### F-ES1-5 (n) — init's class mapping

`mark_exited` decodes `EXIT_CLASS_KILLED` → `SPAWN_STATE_KILLED`
(was: mapped to `SPAWN_STATE_EXITED`); `mark_killed(band_base,
kernel_status: Option<u64>)` now publishes the consumed record's own
low-32 reason with `EXIT_REASON_TCB_DELETE` only as the dropped-record
fallback.

### F-ES1-6 (n) — pop-on-READ authority model

`take_exit_status` pops: the first READ-holder to reach the record
consumes it. ADR-0013 now names this explicitly — a single-consumer,
any-READ-holder authority model, with the denial-of-evidence admission
(any malicious or raced READ holder can consume the evidence before
init's sweep reads it; mitigated by init being the only planned READ
holder on band caps and by the bounded-table drop-new already bounding
evidence retention).

## Amendment bookkeeping

ADR-0013 updated (reason consts, write-site list, ordering paragraph,
corrected observability, authority model); §13 row
`exit-status-r1-corr (REVIEW-EXIT-STATUS-1 corrective, F-ES1-1..6)`
appended to `docs/ring0/ABI-FREEZE-1.0.md`; manifest re-baked via
`python3 tools/freeze_manifest.py --amend -o
conformance/abi-freeze-1.0.manifest.txt` — 7 drifted rows covered by
the new marker.

## Gates

`tools/check-abi-freeze.sh` FAILS standalone on this branch line — the
script's marker census predates base's newest gated markers
(known-artifact, per the lane brief); the equivalent verification is
the gated `--amend` run above (PASS — every drifted row named by the
§13 marker) plus the manifest byte-identity check. Full gate tails are
in `kernel/logs/solo-integration/exit-status-r1-corr.cmd.txt`.

## Residuals

- The bounded 8-slot table can still drop a bound-terminal record under
  pressure (drop-new); `band_dead_status` then falls back to
  dead-when-erased — documented in the fn's doc comment and ADR-0013.
- Denial-of-evidence via pop-on-READ is admitted, not closed
  (F-ES1-6 names the model).
