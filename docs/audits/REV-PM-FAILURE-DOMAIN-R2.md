# REV-PM-FAILURE-DOMAIN-R2 — hostile re-review of the merged corrective

Date: 2026-09-28. Branch `rev/pm-failure-domain-r2-1` off
`hoplite/parion-f1e092d0` tip `9978e328` (the corrective under review
is merged: `corr/pm-failure-domain-r2` commit `8181d3db`, merge
`9978e328`; it answers `docs/audits/REV-PM-FAILURE-DOMAIN-R1.md`,
verdict REVISE 0c/0M/1m/2n). Review lane — read-only on production
files: findings filed, no code fixed (pin module + this report +
ledger row + sidecar only). Commit style `pm-failure-domain-r2-rev-1:
×N`; pins module `r_rev_pm_failure_domain_r2`
(`kernel/tests/r01a-host/src/r_rev_pm_failure_domain_r2.rs`).

Under review: (a) `PM_PROBE_TCB_SLOT` = 1063 — a scratch TCB minted in
`spawn_pm` and armed by binding to the live `pm_tid`
(`PM_PROBE_ARMED` latch); (b) per-refusal reclassification via
`tcb_bind_thread(PM_PROBE_TCB_SLOT, tid)` — bind ⇒ live ⇒ transient ⇒
bounded re-poll; refuse ⇒ gone-or-committed ⇒ PERMANENT after a
two-pass (one-yield) confirm ⇒ the already-deleted path
(`PM_DELETED` + `notify_pm_exit` + the handled marker); (c)
class-carrying prints under `PM_REFUSAL_PRINT_BUDGET` = 8 plus one
suppression marker per leg; unarmed-probe fallback = bounded blind
retry; (d) the doc's corrected KILLED/EXITED census rows.

Verdict: **REVISE** — `0c/0M/1m/2n`. The oracle is honest in both
directions (the audit below): a bind can never succeed on a
dead-but-present tid, a refuse can never name a live pm except through
a transient `dying` mark, the armed-probe rebind is idempotent, and
every post-erase state refuses correctly. The remaining hole is the
confirm itself: **the permanent verdict rests on ONE intervening
yield, but the transient mark it guards against spans the foreign
deleter's lock-free CAP_SPACE sweep — two probe refusals inside a
single mark→fail-restore window false-latch PERMANENT on a live pm,
and the watch then lies "handled" while the bound thread keeps the
lease live forever.**

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|--------------------------|------------------|
| R-PFD-R2-1 | m | `init/src/pm_delegation.rs:713-734` (confirm legs); `kernel/src/sched/scheduler.rs:4068-4074` (T2 mark under THREADS) → `4076-4098` (mark held across the lock-free `remove_thread_from_ipc_queues` CAP_SPACE sweep + `tcb_objects_bound_to_thread` registry scan) → `4142-4219` (gate fail-restores) | **The confirm window is a heuristic, not a bound.** The only probe refusal on a live pm is the in-hold `dying` check (`syscall/mod.rs:1714-1719`), and the only transient `dying` author is a foreign `delete_thread_impl`'s T2 mark — which stays standing across the mark→purge→capture→gate stretch, none of which holds a scheduler lock for its duration. A foreign delete that marks pm `dying`, spends longer than one watch pass in that stretch, and then fails a gate and restores (switch-slot / `is_migrating` / `active_vcpu` / `pending_exit_committed`) produces two consecutive probe refusals → `else if probe_refused` fires → `PM_DELETED` latches, `notify_pm_exit` runs (the registry re-proves a LIVE pm and refuses the tombstone), `pm failure handled` prints — and the delete is never retried: pm's bound thread keeps the janitor's `tcb_bind_thread` answering LIVE, so the `pm` lease never tombstones. The corrective converts R-PFD-R1-1's loud flood into a silent handled-marker lie on the same never-deleted outcome. Reach: **latent** — no in-tree caller foreign-deletes pm: init holds pm's only TCB cap (the door is init's own synchronous call, and a refused door delete restores its own mark before returning — the retry loop cannot self-inflict the window); `process_exit_shared_sibling_gate` needs a vspace/cspace sharer (pm is sole occupant); `mark_dying_commit_pending_exit` is pm's own exit path (no call site); the reaper only fires on `dying && Inactive` occupants and its restore keeps `dying` standing behind a committed record (already permanent-true). The window is real only if a future deleter (or a pm multi-root change) appears — the confirm needs depth (N consecutive refusals ≈ N quanta ≫ one mark window) or the deferred §13 wire change. | deepen the confirm to a count, or take the wire-class amendment; the pin binds today's two-pass shape so either fix flips it |
| R-PFD-R2-2 | n | `init/src/pm_delegation.rs:727-734` vs `556-560` | **The first-refusal confirm print escapes the declared budget.** `pm delete refused — probe: pm thread gone or reaper-bound; confirming next yield` carries no count and sits under no `PM_REFUSAL_PRINT_BUDGET` gate — the invariant "every refusal print carries its class and a monotonic count and stops at the budget + one suppression marker" is false for this leg. A bind↔refuse alternation (each foreign mark+restore cycle) re-arms `probe_refused = false` on the bind pass and reprints the confirm line on the next refuse — once per flap, unbounded in flap count (per-event, not per-yield — the flood this nit describes is bounded by foreign deleter attempts, unreachable today). | gate it on the same counter (or drop the print) |
| R-PFD-R2-3 | n | `shared/src/pm_pack.rs:67-76` | **The scratch-slot survey comment is now stale.** It claims a consumer census "leaves 1062..1129 empty at pack-build time" — but `spawn_pm` mints the probe at 1063 *before* `build_delegation_pack` runs (`pm_delegation.rs:430-445`), so at pack-build time 1063 is occupied. No functional collision (the build only touches 1062), but a future lane trusting the survey as a free-slot census would collide at 1063+. | amend the survey wording ("1063 is the watch's probe; 1064..1065 gap, pool band 1065..1128") |

## The oracle, audited leg by leg — SOUND

`tcb_bind_thread` (`syscall/mod.rs:1642-1767`) succeeds iff `frame.rsi`
resolves to a present, non-`dying` thread — verified per leg:

- **`thread_idx_by_tid` (scheduler.rs:1867-1879)** — scans THREADS for
  `tcb.tid == tid`; a present pm (any state, `dying` included) resolves;
  an erased pm returns `None` → "target tid not found" refuse. Tids are
  never reused, so a recycled index can never alias pm's tid.
- **`thread_cspace_root_handle` + `ensure_tcb_target_isolation`
  (helpers.rs:232-264)** — static-pass for this probe: init's retype
  mint carries REVOKE by construction (`created_cap_rights`,
  capability.rs:318-325, ORs the family REVOKE bit), so the cross-root
  gate the arm proved at spawn passes identically at watch time; a
  refusal here would only follow pm-side teardown (a death-path state —
  permanent is the honest class anyway).
- **In-hold re-verify (mod.rs:1714-1719)** — under CAP_SPACE (THREADS
  nested), `(tcb.tid, tcb.dying, tcb.generation)` is re-read and the
  bind refused "target thread is dying or gone" on a mismatched tid or
  a `dying` flag. This is the ONLY refusal that can name a live pm.
- **Rebind idempotency (mod.rs:1720-1737)** —
  `bound_thread_idx() == Some(existing)` refuses only when
  `existing != target_idx && !REVOKE`; a same-idx rebind takes the `_`
  arm and rewrites `(idx, gen)`. For this probe `existing != target_idx`
  is unreachable: it only ever binds `PM_TID`, and once pm's idx is
  erased `thread_idx_by_tid` refuses upstream before the bound check —
  so the armed rebind can never false-classify on the object's own
  state. Post-erase the sweep dead-binds the probe (breadcrumb kept),
  still refused upstream.
- **Read-only on the probed thread (mod.rs:1741-1756)** — a retype-
  default TCB reports `configured_priority() == None` → the bind
  records and returns 0 without `set_thread_priority`; the probe never
  mutates pm.

**No dead-but-not-`dying` present state exists.** FAULTED parks live
and unmarked — binds, correctly transient. A KILLED record exists only
*inside the erase hold past every fail point*
(scheduler.rs:4287-4315: `record_exit_status` then `*thread = None` in
one CQ+THREADS hold) — the record's existence implies the erase
committed, so probe refusals after a KILLED stamp are permanently
honest. EXITED marks `dying` at `mark_dying_commit_pending_exit`
(scheduler.rs:4795-4798) and the mark is never restored (the gate
restores OR in `pending_exit_committed_for`) — a committed pm reads
`dying` from commit through reap. The full `tcb.dying = true` writer
census is two sites: T2 (`delete_thread_impl`) and the exit mark —
there is no third transient-mark author.

**Post-erase ordering is consistent.** Between `*thread = None`
(4315) and the binding sweep (`unbind_all_tcb_objects_bound_to`,
4370 — identity-scoped to (idx, gen), so a mid-flight rebind is still
caught) the slot-1060 delete dies at `bound_tcb_thread_idx`
("bound thread no longer exists", helpers.rs:346-364) and the probe
dies at `thread_idx_by_tid` — the interim gap still refuses correctly.
`tcb_exit_status` keeps resolving the `dead_thread` breadcrumb
(mod.rs:6890+), so a record survives the sweep for the watch's pop.

## Attack surfaces (2)-(5), resolved

- **(2) confirm window** — the R-PFD-R2-1 finding.
- **(3) slot census** — 1059 `PM_CNODE_SLOT`, 1060 `PM_TCB_SLOT`, 1061
  `PM_ANCHOR_BASE`, 1062 `PM_PACK_SCRATCH_SLOT`, 1063 probe, pool band
  1065..1128; `1063` appears nowhere else in init/src; the probe is
  never minted into pm's root (`build_delegation_pack` names only the
  pack slots). Collision-free. Residual doc staleness: R-PFD-R2-3.
- **(4) print bound** — the two counted legs are mutually exclusive
  per boot (`PM_PROBE_ARMED` is fixed at spawn), so the shared
  `delete_refusals` counter is coherent: ≤8 class prints + 1
  suppression marker per leg; the permanent leg prints once (PM_DELETED
  latches the whole block). The one uncovered print is R-PFD-R2-2.
- **(5) doc census** — KILLED/EXITED/FAULTED rows now match the code:
  KILLED's "erase already ran in-stamp" is exactly the 4302-4315
  ordering; EXITED's "reaper's own lifecycle" is the
  `pending_exit_committed` door refusal + exempt `delete_thread_reaping`
  + standing `dying` (probe refuses before AND after the reap);
  FAULTED's transient-then-land path is the r1-verified gate audit.

## Ordering under classification — SOUND

The classify block is `lost && !deleted`-gated inside the same
single-threaded synchronous loop: success leg (delete-ok → PM_DELETED →
notify → handled) still precedes every refusal leg; the permanent leg
runs latch → print → notify → handled; the confirm latch is armed only
on a refusal and cleared on any bind or the unarmed leg. No stale
refusal can race the latch — each pass's syscalls complete before the
next reads state. The probe arm runs *after* `PM_TID` is recorded and
*before* `build_delegation_pack`, so a spawn-time pm death degrades to
the documented unarmed posture rather than a broken probe.

## The unarmed fallback — documented bound, verified honest

A never-armed probe (`retype`/`bind` failure at spawn) keeps the
bounded blind-retry posture: prints cap at budget+1, but the re-poll
never terminates on the permanent classes — R-PFD-R1-1's wedge minus
the flood. This is the only honest init-side answer absent the
deferred wire change: a probe whose own arm failed cannot
distinguish "pm gone" from "probe broken", so classifying on it would
be unsound. Not a finding — the corrective documents it and the pin
binds the posture.

## Defect-pin flips on the pre-fix tree — verified

At `9978e328^1` the watch carries `pm delete refused — retrying next
yield` and no probe machinery: the corrective's re-aimed r1 defect pin
(`!contains` on the class-blind line) and every probe/ordering pin in
`r_pm_failure_domain_r2.rs` fail there — the negative space flips
correctly. This lane's defect pins bind the CURRENT confirm shape
(two-pass bool latch, unbudgeted confirm print, stale survey text) so
a corrective flips them.

## Sweep notes (checked, not findings)

- A permanently-gated-but-live pm (e.g. a leaked `active_vcpu` latch —
  the r1 review's noted kernel-bug class) probes LIVE forever →
  transient leg → silent bounded re-poll; the oracle answers liveness,
  not gate-permanence, by design.
- `probe_refused` is a bool, not a count — a bind between two refusals
  correctly restarts the confirm.
- pm's spawn failure paths leave `PM_TID == 0` → watch stays inert;
  probe mint precedes pack build, so an unprovisioned pm still gets an
  armed probe (correct — pm is live, classification must work).
