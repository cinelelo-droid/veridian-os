# REV_CORR_IPC_DOORS -- hostile re-verification of corr-w25-ipc-doors (PR #810)

Lane: `rev-corr-ipc-doors` (record-only). Reviewed merge
`a4e1f78b8301be2f5ea83862b033a3d8731ee0a3` onto `wave1/integration`
(parents `6845d383f26ece3f10a95c532041de991b39e54e` integration-side,
`a8db92cee82485f95677a5c34ac202481ee9203f` corr lane tip; merge-base
`49c272388db032b5f108b2544e3280c9d91bf128` = the
rev-corr-cap-lifecycle-rev merge). Subject: the corr lane's heals of
three findings -- F-IT-REV-3 (m, SYS_TCB_START re-admits
Suspended->Ready with no IPC pairing consult, the second door to the
Ready mark the F-IT-1 heal does not cover), F-IT-REV-5 (n, the
F-IT-4 tail-ward reclaim walk breaks at the first erased or
foreign-bound node, orphaning the whole segment head-ward), and
F-ITA-REV-2 (m, `remove_from_ready_queues_inner` early-returns when
the linked node's ThreadEntry is erased, leaving a dead `queue.head`
that masks the priority level forever). Reviewed at merged tip
`ec562162ad296821273cad9afbb1856660371f34` (= this lane's base;
`origin/wave1/integration` and `origin/wave1-integration` agree).
Subject review docs: `docs/tracku/REV_FIX_IPC_THREADS.md` +
`docs/tracku/REV_AUDIT_IPC_THREADS.md`; corr doc
`docs/tracku/CORR_W25_IPC_DOORS.md`. Review pin
`r_rev_corr_ipc_doors`; sidecar
`kernel/logs/solo-integration/rev-corr-ipc-doors.cmd.txt`; evidence
`kernel/logs/rev-corr-ipc-doors/`.

## VERDICT: SOUND -- 0c/0M/0m/0n

All three claimed heals re-derive clean at the merged tip. The merge
is a real two-parent merge whose production delta is EMPTY -- all
three heal files land byte-verbatim (lane-tip blob == merge blob ==
tip blob); every tip->merge delta is a records union surface or a
disclosed integrator re-aim; the junctions are union byte-honest
with only the four disclosed finding-row re-resolutions in the
ledger. The rev pins' three defect asserts are verbatim and green on
real healed literals; the corr pin stands 9/9 at tip. The
merge->tip kernel/src window is fully attributable to subsequent
documented lanes. The heal machinery itself survives the same
hostile lens that minted the findings: no new defects filed.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`a4e1f78b8` is a two-parent merge: first parent `6845d383f` (the
integration tip), second `a8db92cee` (the corr lane tip). The
merge-base resolves to `49c272388` = the rev-corr-cap-lifecycle-rev
merge, so the lane's frozen window endpoints are consistent. The
production delta is the cleanest possible shape:

- The tip->merge `kernel/src` delta is EMPTY --
  `sched/scheduler.rs`, `ipc/endpoint.rs`, `ipc/notification.rs`
  all land byte-verbatim (`git rev-parse` blob equality lane-tip ->
  merge, re-verified merge -> tip). Zero kernel/src graft.
- Every other tip->merge delta (32 files) is a records surface:
  the four junctions (`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `AUDIT_FINDINGS.md`, `lib.rs`), docs (`CORR_W25_IPC_DOORS.md`,
  `CORR_W25_LSR_DOCCELL.md`, the w25-fix-loader-spawn review addendum,
  `R0_14_TCB_STATEMENT.md`), int-side lane evidence under
  `kernel/logs/` (corr-w25-lsr-doccell), and pin files (the
  disclosed re-aims on the three subject pins, int-side pin
  landings incl. r31_5/r29_4 hex-literal restorations and the r_u31
  tuple, plus unrelated pin files taken int-side).

### 2. F-IT-REV-3 -- REAL (the TCB_START consult, correct placement)

`start_thread_inner` (kernel/src/sched/scheduler.rs) now runs the
pairing consult at :4692-4698 -- `entry.tcb.reply_thread.is_some()`
clears the pairing, disarms `ipc_deadline`, and arms
`ipc_reply_lost` iff `entry.tcb.pending_ipc.is_none()` (a standing
pending IS the delivered reply -- no loss flag). Position
re-verified: after the `entry.tcb.dying` gate (:4670) and the
Inactive/Suspended admit (:4678), before
`entry.tcb.state = ThreadState::Ready` (:4700). The shape is the
`resume_thread_inner` consult (:4191-4196) verbatim -- the second
Suspended->Ready door can no longer launch a thread whose consume
tail reads the saved syscall number as word0 (the audited phantom)
while `reply_thread` rides a Running thread.

### 3. F-IT-REV-5 -- REAL (predecessor by inversion, all three walks)

`bound_pred_here` (endpoint.rs :238-249; notification.rs :169-180)
re-derives a cursor's queue predecessor by inversion: a bounded
`0..MAX_THREADS` scan for `i != c` whose live entry has
`next_blocked == Some(c)` and is bound-here. It is read-only -- no
`next_blocked`/`prev_blocked` write anywhere in its body -- so it
can never truncate a foreign queue through a stale link. Both
endpoint walks consume it in the else arm (:598 send, :866 recv)
and `pop_wait`'s walk at notification.rs :330; each walk keeps the
`unwrap_or((None, false))` erased-entry fallback as the else-arm
entry, rewrites the head cursor to the deepest live bound node, and
nils the tail on an empty reclaim. Zero `if!bound{break;` survives
in either file (the defect's literal).

### 4. F-ITA-REV-2 -- REAL (erased-entry reclaim, re-verified splice)

`remove_from_ready_queues_inner`'s erased arm (:1700-1776) no
longer early-returns. It scans `0..MAX_THREADS` skipping
`i == thread_idx` (the arm's own held guard) for neighbours still
naming the dead index -- `next_ready == Some(thread_idx)` names
the predecessor, `prev_ready` the successor, either reports the
level via its recorded `ready_pri` (:1722-1728). Sole-member edge:
the head/tail cursor scan over `0..NUM_PRIORITIES` covers a dead
node no neighbour names (:1734-1737). Neighbours are re-verified
before the splice (:1758-1770) because the scan ran under dropped
per-slot holds; head/tail memberships clear (:1743-1750) and
`ready_count` decrements via `saturating_sub` (:1773). The defect's
literal (`} else {\n            return;`) is absent; the normal
arm's splice (:1779-1815) is byte-shape intact.

### 5. Defect flips -- HONEST (real literals, verbatim asserts)

The three armed defect asserts are unchanged since the review lanes
and each needles a REAL healed literal:
`defect_rev3_tcb_start_skips_pairing_consult` asserts the Ready mark
plus a `reply_thread` consult inside `start_thread_inner`'s window
(both present); `defect_rev5_reclaim_single_erasure_only` asserts
zero `if!bound{break;` in endpoint.rs + notification.rs (zero);
`defect_m_itarev2_ready_queue_erased_reclaim` asserts the
early-return literal is gone (gone). Suite state at tip: corr pin
9/9, both rev pins green including the flipped defect asserts --
verbatim tails in `kernel/logs/rev-corr-ipc-doors/`.

### 6. Union byte-honesty -- CLEAN

`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`, and `lib.rs` drop ZERO
content lines tip->merge (pure-add unions). The ledger's only
removals are four `| F-` finding rows re-resolved by the union:
F-IT-REV-3, F-IT-REV-5, F-ITA-REV-2 re-stamped MERGED with the
corr-w25-ipc-doors assignee, and F-LSR-1 re-stamped MERGED with the
corr-w25-lsr-doccell assignee (the sibling resolution in the same
merge). Subject pin removals are the disclosed re-aims only -- the
corr pin's five (the OPEN assert + four census literals), the
rev-fix pin's twelve (stale census + the lib tail-window +
F-IT-REV row asserts), the rev-audit pin's six (stale census +
the F-ITA row split). r31_5/r29_4 carry the disclosed hex-literal
restorations; r_u31 the disclosed tuple re-aim. No diff3/conflict
markers in any touched file.

### 7. Census arithmetic -- HONEST

Re-measured independently AT the merge commit `a4e1f78b8`:
TRACK-U `| ` rows = 1,223; lib.rs `pub mod ` decls = 1,437;
`fn defect_` text sites under `kernel/tests/r01a-host/src` = 1,442
(`git grep -c`); `dir_loc("kernel/src")` = 173,804 (per-file
`git show` walk, wc-style `\n`+1 edge on unterminated tails, lossy
decode). All four cells match the stamped literals exactly --
including the disclosed R0_14 fused cells (sched/ 9,022; ipc/
2,505; total 173,804: sched/ dir_loc re-counts 9,022 and ipc/
2,505 live). Live tip cells: 1,231 rows / 1,445 decls / 1,473
defect sites / 174,754 loc -- this lane's records add exactly +1
row, +1 decl, and this pin's own defect-site occurrences.

## Collateral reds at the merge (disclosed, not defects of the heal)

- `r_corr_w25_ipc_doors`: 9/9 green at tip -- the integrator's
  OPEN->MERGED re-aim landed AT the merge, no merge-caused corr red.
- `r_rev_fix_ipc_threads` / `r_rev_audit_ipc_threads`: green at tip
  including the three flipped defect asserts (tails in evidence).
- Armed `defect_*` pins for in-flight corr lanes (F-VR-5/6/7 ->
  corr lane pending, audit-vm-runloop family) stay red by design --
  outside this merge's scope.
- The standing live-census drift class (`*_census_cells_live*` pins
  re-measure rows/decls/sites/loc on every merge -- integrator
  re-aims follow on subsequent merges, the disclosed posture).

## Findings

None. The re-verification found no defect in the merge, the heal
machinery, or the records -- the ledger section
`### rev-corr-ipc-doors findings` records a clean-records note
instead of new finding rows.

## Honest negatives / residuals

- **Lock-order sweep (deadlock hypothesis -- eliminated).**
  `bound_pred_here` locks every `THREADS[i]` (0..MAX_THREADS). It
  is invoked only in the else arm of the `if let Some(c) = cur`
  reclaim loops; under edition 2024 the `if let` scrutinee
  temporary (`THREADS[c].lock()` inside the tuple read) drops
  before the else arm runs, so the scan cannot self-deadlock on c.
  Call-site sweep over every `pop_send`/`pop_recv`/`pop_wait`
  caller: none holds a `THREADS[j]` lock across the call (the
  established order ranks THREADS below CAP_SPACE/ENDPOINT; the
  notification revoke's `THREADS[bidx]` guard closes before the
  drain). The `_already_locked` pop variants use
  `unlink_ordered_already_locked` and bypass `bound_pred_here`
  entirely -- no ordering break.
- **Ready-queue arm lock sweep -- eliminated.** The F-ITA-REV-2
  scan skips `i == thread_idx` (the arm's own held guard). Callers
  of `remove_from_ready_queues_inner` hold either no THREADS guard
  or the same-index one (skipped) across the call; scoped guards at
  :4302 and the try_lock windows at :2147/:2150 close before the
  call. No foreign-index guard crosses the call.
- **`ipc_reply_lost` asymmetry -- by design.** The consult arms the
  loss flag only when `pending_ipc` is absent; a standing pending
  is the delivered reply itself (the consume tail reads it, no
  loss to report). Same semantics as `resume_thread_inner`.
- **Re-verify window.** The erased arm's neighbour scan runs under
  dropped per-slot holds, then re-verifies each link still names
  the dead index before rewriting it -- a re-linked neighbour is
  skipped rather than spliced (the F-SCH-REV-1-1 identity
  discipline). A neighbour that re-links AND re-points at the dead
  index between scan and splice still writes only its own two link
  fields -- consistent by construction.
- **Coverage boundary (not a defect of this merge).** The reclaim
  walks skip dead links but still bound by MAX_THREADS; a queue
  carrying only erased/foreign nodes reclaims to `head=None` and
  `tail=None` -- the honest empty shape, verified in both files.

## Limitations

Record-only lane: zero kernel/src bytes authored, no kernel build
or runtime exercise -- the heals are verified by source
re-derivation and the host pin suites, not by executing the
scheduler/IPC paths on hardware or under the model suite. The
ready-queue reclaim is asserted on shape (scan, fallback,
re-verify, decrement) -- a live erased-entry race would need a
concurrency harness outside this lane's scope. Census cells were
re-measured exactly but only at the disclosed conventions
(wc-style loc, `fn defect_` text sites, `pub mod `/`| ` prefixes).
