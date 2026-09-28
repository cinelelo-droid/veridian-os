# REV-PM-FAILURE-DOMAIN-R3 — hostile re-review of the merged corrective

Date: 2026-09-28. Branch `rev/pm-failure-domain-r3-1` off
`hoplite/parion-f1e092d0` tip `de5264f2` (the corrective under review
is merged: `corr/pm-failure-domain-r3` commit `3f990236`, merges
`7ac204e0`/`de5264f2`; it answers `docs/audits/REV-PM-FAILURE-DOMAIN-R2.md`,
verdict REVISE 0c/0M/1m/2n). Review lane — read-only on production
files: findings filed, no code fixed (pin module + this report +
ledger row + sidecar only). Commit style `pm-failure-domain-r3-rev-1:
×N`; pins module `r_rev_pm_failure_domain_r3`
(`kernel/tests/r01a-host/src/r_rev_pm_failure_domain_r3.rs`).

Under review: the R-PFD-R2-1 fix — the two-pass/one-yield confirm is
gone; a refused probe is now split on `SYS_TCB_FAULT_GET_SNAPSHOT`
against pm's bound slot-1060 cap (`init/src/pm_delegation.rs:741-773`):
`bound_tcb_thread_idx` resolves the cap's recorded (idx, gen) only
while that incarnation still occupies its scheduler slot —
present+faulted ⇒ TRANSIENT-MARK re-poll; not resolving ⇒ PERMANENT
(`PM_DELETED` + notify + handled). Plus R-PFD-R2-2 (all three retry
classes counted/budgeted) and R-PFD-R2-3 (pack survey → 1064..1129).

Verdict: **SOUND** — `0c/0M/0m/2n`. The presence oracle is honest in
both directions on every reachable pm state: the snapshot read
resolves iff the bound incarnation is slot-resident AND carries a
fault snapshot, pm's only reachable present+marked class (FAULTED)
always carries one (stamped at fault entry before every park arm),
the only present+marked+snapshot-less class (committed EXITED) is
irrevocable by construction, and every post-erase or recycled state
refuses correctly. No interleaving leaves a live pm PERMANENT or a
dead pm TRANSIENT — the mark window's own bound closes the
classification: restore → the probe rebinds; commit → the cap
dead-binds. Two nits: the oracle's contract is presence∧snapshot-
bearing, not pure presence (n-R-PFD-R3-1), and the "one suppression
marker each" wording overcounts a marker that can fire only once
globally (n-R-PFD-R3-2).

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|--------------------------|------------------|
| R-PFD-R3-1 | n | `kernel/src/syscall/mod.rs:2645-2665` (`Some(None) → "fault snapshot is not available"` refuse); wording at `init/src/pm_delegation.rs:735-740`, `docs/tracku/PM-FAILURE-DOMAIN.md:91-99` | **The oracle is presence∧snapshot-bearing, not presence.** The claim "resolves only while pm's incarnation still occupies its slot" is narrower in code than in prose: a resident incarnation whose `fault_snapshot` is `None` refuses identically to an erased one. Honest on every reachable class today — FAULTED stamps the snapshot at fault entry (`interrupts.rs:636-646`, before all three park arms), and the only present+dying+snapshot-less state is the committed EXITED whose mark can never be restored (every deleter restore ORs in `pending_exit_committed_for`, scheduler.rs:4126-4215) — so permanent is the honest verdict there. The seam: a future revocable record class that parks pm present + `dying` + snapshot-less would false-latch PERMANENT on a live pm (PM_DELETED + handled while the bound thread keeps `pm` live). Latent by construction — no such class exists; the doc's own census names only FAULTED/KILLED/EXITED. | tighten the census/mechanism wording to state the contract sharply ("resolves while the incarnation is slot-resident AND carries a fault snapshot"), or a §13-adjacent pure-presence door |
| R-PFD-R3-2 | n | `init/src/pm_delegation.rs:709-711, 723-725, 753-755` vs the r3 ledger/doc wording "one suppression marker each" | **The suppression marker is a global first-crossing, not one per leg.** `delete_refusals` is a single shared counter across all three retry classes, so `== PM_REFUSAL_PRINT_BUDGET + 1` is true for exactly one pass across the watch's whole life — whichever leg holds the 9th refusal prints ITS marker; the other classes' marker arms are dead thereafter. The bound actually delivered is *stricter* than documented (≤8 class prints + ≤1 marker total, not per class), so this is doc-precision only — "bounded" is true, "each" is not. | reword, or give each class its own counter if per-class markers are wanted |

## Attack (1): can the snapshot resolve a dead-but-not-erased incarnation? — NO

Leg-by-leg over `SYS_TCB_FAULT_GET_SNAPSHOT` (mod.rs:2599-2674):

- **Rights.** The arm gates the cap `CapType::Tcb` + `READ`
  (2602). Slot 1060's cap is init's `retype_tcb` mint: Tcb's
  `family_mask()` is `ALL` (capability.rs:277-295) and the bootstrap
  untyped authority is `CapRights::ALL` (space.rs:1904+), so
  `created_cap_rights` (capability.rs:318-324) yields ALL — READ
  present, REVOKE present. The same cap already passes the
  READ-gated `SYS_TCB_EXIT_STATUS` door (6890-6913, the DETECT leg)
  and the WRITE-gated `SYS_TCB_DELETE`.
- **Dead-but-not-erased occupancy.** A `Faulted`-parked pm still
  occupies its THREADS slot — `bound_tcb_thread_idx`
  (helpers.rs:346-364) reads `bound_thread()` under CAP_SPACE and
  re-validates `tcb.generation == generation` on the live slot; the
  pair resolves, and `fault_snapshot` is `Some` (stamped at fault
  entry, interrupts.rs:636-646 — before *every* park arm:
  no-handler 665, handler-cap-dead 767, and the delivered/blocked
  forward parks 744/757). So a present FAULTED pm resolves even
  mid-mark. What does NOT resolve: a dead-bound cap (`unbind_thread`
  moves the record to the `dead_thread` breadcrumb — space.rs:437 —
  and `bound_tcb_thread_idx` never consults it), a stale generation
  (a recycled slot's next occupant carries a fresh
  `NEXT_GENERATION.fetch_add`, tcb.rs:473), an empty slot
  (`with_tcb_mut` → `None`), and a snapshot-less resident (the
  R-PFD-R3-1 seam — committed EXITED only, honest-permanent).
- **All record classes?** Deliberately not — the call refuses a
  resident-without-snapshot, which is exactly the one present class
  that is already dead-in-fact (committed EXITED → the reaper's
  exempt erase owns the teardown; the mark restores only as `true`,
  never cleared). For pm specifically the class is unreachable
  anyway (no pm-side `process_exit` call site).

## Attack (2): convergence — every interleaving closed

Enumerate the mark window (`delete_thread_impl`, scheduler.rs):
T2 mark under THREADS[idx] (4068-4074) → lock-free IPC purge (4079)
→ (idx, gen)-exact object capture (4093-4098) → gates that each
restore `dying` occupant-keyed + committed-OR (4124-4219) →
stamp-then-erase in ONE CQ+THREADS hold (`record_exit_status` then
`*thread = None`, 4302-4315) → post-erase sweep dead-binds every
captured object (4370-4374, identity-scoped to (idx, gen)).

- **Mark in flight:** probe refuses at the in-hold
  `(tid, dying, gen)` re-verify (mod.rs:1714-1719); the snapshot
  resolves (present + faulted) → TRANSIENT-MARK → re-poll. The
  verdict does not depend on the window's length at all — the r2
  heuristic hole is closed by construction.
- **Mark restored (gate fail):** next pass's probe binds →
  TRANSIENT-GATE → the delete is re-polled and lands (or refuses a
  fresh gate). Convergent, at most one wasted yield. A mid-window
  restore between probe-refuse and snapshot-read is equally closed:
  the snapshot still resolves → one extra re-poll.
- **Erase committed:** `*thread = None` makes `with_tcb_mut`/`gen`
  refuse immediately; the sweep then dead-binds slot 1060 — BOTH the
  erase→sweep gap (cap bound, slot empty: gen-check refuses) and the
  post-sweep state (breadcrumb: `bound_thread()` is `None`) refuse
  identically → PERMANENT. Honest: pm's incarnation is gone.
- **Dead pm TRANSIENT forever:** impossible — TRANSIENT-MARK needs
  the snapshot to resolve (⇒ the incarnation is slot-resident), and
  the mark window is bounded by the foreign syscall itself (every
  fail arm restores, success erases — there is no abandoning path;
  `tcb.dying = true` has exactly two writers in the kernel:
  scheduler.rs:4073 and 4798).
- **Live pm PERMANENT:** requires a snapshot refuse on a live
  resident pm — every refuse leg enumerated is either static
  (cap type/right, reserved args, init's own root, usercopy into
  init's own stack), isolation (static-pass REVOKE), or implies the
  bound incarnation is not slot-resident / is committed-exit. The
  only present-snapshot-less resident class is irrevocable. No
  reachable interleaving false-latches.
- **Double-delete race:** the watch's own `tcb_delete` is NOT gated
  on `dying` (no such gate exists), so it can land *inside* a foreign
  mark window — the foreign deleter's re-lock then sees
  `thread not found` and exits without touching state it no longer
  owns; its captured sweep list is already dead-bound and skips
  (unbind is `bound_thread() == Some((idx,gen))`-gated,
  space.rs:8451-8462). Symmetrically, a foreign erase landing first
  turns the watch's delete into MAX → probe refuse → snapshot refuse
  → PERMANENT — the same honest verdict.
- **Delete-succeeded-but-MAX:** the arm's post-erase binding clear
  (mod.rs:1545-1568) can return MAX after the erase already landed
  ("binding changed during delete") — folds into probe-refuse →
  snapshot-refuse → PERMANENT, still honest. The convergence is
  self-healing even at the reporting edge.
- **Snapshot can't be yanked mid-mark:** every
  `fault_snapshot = None` site sits inside the fault-reply dispatch
  (scheduler.rs:3825/3843/3875/3924), gated on `!dying` (3801) +
  `Faulted` state (3805) — a marked pm's snapshot is immutable for
  the whole window even hypothetically, and pm's only TCB cap is
  init's slot 1060 which is never fault-replied (documented
  boundary).

## Attack (3): cross-domain isolation — enforced, rights present

The arm runs the same isolation chain as BIND/DELETE:
`thread_cspace_root_handle` (generation-exact root read,
helpers.rs:232-248) → `ensure_tcb_target_isolation` (caller_root ==
target_root OR cap REVOKE, helpers.rs:252-264). init's root ≠ pm's
root → the REVOKE bit carries it, and the mint's ALL-rights supply it.
The disclosed payload is init's own supervisory read of pm — the
intended direction.

## Attack (4): print budget — all three classes covered, R-PFD-R3-2 aside

Unarmed (704-711), transient-gate (718-725), transient-mark
(748-755): each increments the shared `delete_refusals`, prints
class+count under `<= BUDGET`, and carries a `== BUDGET+1`
suppression arm. The permanent leg prints once under the PM_DELETED
latch, uncounted by design. No leg can flood the UART. The only
imprecision is R-PFD-R3-2's "each".

## Attack (5): defect pins fail pre-fix — verified

At the pre-merge tree (`7ac204e0^1`) `pm_delegation.rs` still carries
`probe_refused`/`confirming next yield` (6 hits), no
`tcb_fault_get_snapshot` leg exists, the pack survey still reads
"1062..1129 empty", and the doc lacks the presence-proven wording —
`permanent_verdict_is_presence_proven`, `every_refusal_print_is_
counted_and_budgeted`, `pack_survey_names_probe_and_true_band`,
`doc_census_follows_presence_proof`, `deliverables_present`, and
`successor_admits_extended` all flip. Negative space verified.

## Attack (6): slot census — 1063/1064..1129 verified live

Init-root: 1059 `PM_CNODE_SLOT`, 1060 `PM_TCB_SLOT`, 1061
`PM_ANCHOR_BASE` (declared, never minted — `requests: &[]`), 1062
`PM_PACK_SCRATCH_SLOT`, 1063 `PM_PROBE_TCB_SLOT`; `1064` appears
nowhere outside the survey comment; the 1065..1129 pool band is the
U11-freed window surveyed-vacant and NOT taken (shell staging went
to 1340..1421, loader.rs:2710-2749); tmpfs takes 1130/1131+. Probe
mint precedes `build_delegation_pack` (433 vs 448). The corrected
survey (pm_pack.rs:67-77) is the true census.

## Sweep notes (checked, not findings)

- **Unarmed fallback unchanged:** a never-armed probe keeps the
  bounded blind retry — `PM_DELETED` never latches on a dead pm, so
  the notify/handled marker never fire; tombstoning then rides on
  `lookup`'s per-hit consult. Documented bound, honest, unchanged
  from r2's review.
- **`PM_DELETED` on permanent is correct-by-irrevocability:** every
  snapshot-refuse leg implies pm's bound incarnation is
  non-resident (erased/recycled) or committed-exit — both are states
  where the watch's delete can never land and a foreign teardown
  owns (or already completed) the death-proof.
- **The popped FAULTED record vs the re-stamped KILLED:** the watch's
  DETECT pop frees the table slot; the erase's in-hold KILLED stamp
  lands a fresh same-key record that is never popped (watch stops
  polling post-`lost`) — bounded table, generation-keyed eviction on
  slot reuse, harmless.
- **`notify_pm_exit` on a pre-reap committed pm:** the registry's
  janitor probe (`tcb_bind_thread`) refuses on `dying` → tombstone —
  correct prompt handling; and a notify dropped in the theoretical
  destroy→commit gap (present, not yet marked) still leaves the next
  LOOKUP self-tombstoning.
- **`snap` payload is presence-only:** the returned
  `FaultSnapshotAbi` is intentionally unused — the call is a
  liveness oracle, not a diagnostics read.
