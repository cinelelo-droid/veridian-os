# REV_CORR_IPC_PAIRING -- hostile re-verification of corr-w25-ipc-pairing (PR #809)

Lane: `rev-corr-ipc-pairing` (record-only). Reviewed merge
`95dfc054d1535d72b113f5fcd65aeae0c25af0d6` onto `wave1/integration`
(parents `67da4698b4bd9603714c23ff6e68cee4937c44de` integration-side,
`23c5b71513532df9a5461c1d379f7c4444a74759` corr lane tip; merge-base
`a4e1f78b8301be2f5ea83862b033a3d8731ee0a3` = the corr-w25-ipc-doors
merge, PR #810). Subject: the corr lane's heals of four IPC-pairing
findings -- F-ITA-REV-1 (M, the `rax==33` SYS_CALL fastpath pairing
installed `reply_owed` unconditionally: the F-IT-2 busy-debt clobber
the audit's coverage table missed because arch/x86_64/syscall.rs was
never walked), F-IT-REV-1 (m, `resolve_displaced_reply_debt` tore a
BlockedOnReceive displaced client but never woke it -- the armed
`ipc_reply_lost` was undeliverable and the disarmed deadline killed
the timeout escape), F-IT-REV-2 (m, the same ungated fastpath
install seen from the fix-lane side: a fastpath CALL to a receiver
already owing a reply silently overwrote the standing debt),
F-IT-REV-4 (m, the resolve identified the displaced client by bare
idx + `reply_thread == Some(server)` with no generation check -- a
reincarnated slot self-tore the new caller's just-armed pairing).
Reviewed at merged tip `ec562162ad296821273cad9afbb1856660371f34` (=
this lane's base). Subject review docs:
`docs/tracku/REV_AUDIT_IPC_THREADS.md` (F-ITA-REV-1) and
`docs/tracku/REV_FIX_IPC_THREADS.md` (F-IT-REV-1..5; REV-3/REV-5 are
the sibling corr-w25-ipc-doors lane's boundary, healed at PR #810);
corr doc `docs/tracku/CORR_W25_IPC_PAIRING.md`. Review pin
`r_rev_corr_ipc_pairing`; sidecar
`kernel/logs/solo-integration/rev-corr-ipc-pairing.cmd.txt`;
evidence `kernel/logs/rev-corr-ipc-pairing/`.

## VERDICT: SOUND -- 0c/0M/0m/0n

All four claimed heals re-derive clean at the merged tip. The merge
is a real two-parent merge whose kernel/src delta is EMPTY -- the
lane's four heal files land byte-verbatim from the lane tip and all
seven heal-machinery files stay byte-identical to the review tip;
every other tip->merge delta (26 files) is a records union surface
or a disclosed integrator re-aim;
the junctions drop zero content lines and the ledger's only removals
are the four disclosed `| F-` finding rows re-stamped MERGED. The
rev pins' four defect asserts are verbatim and green on real healed
literals (rev-fix 13/13, rev-audit 14/14 at tip). The merge->tip
kernel/src window is fully attributable to the disclosed heals of
PRs #812/#813/#815/#816/#817. The heal machinery itself survives the
same hostile lens that minted the findings: no new defects filed.
F-IT-REV-3/REV-5 belong to the sibling corr-w25-ipc-doors lane
(merged PR #810) -- a coverage boundary, not a defect of this merge.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`95dfc054d` is a two-parent merge: first parent `67da4698b` (the
integration tip), second `23c5b7151` (the corr lane tip). The
merge-base resolves to `a4e1f78b8` = the corr-w25-ipc-doors merge,
so the lane's frozen window endpoints are consistent. The production
delta is the cleanest possible shape:

- The tip->merge `kernel/src` delta is EMPTY -- the lane's own
  kernel delta vs merge-base is exactly four files
  (`arch/x86_64/syscall.rs`, `sched/mod.rs`, `sched/tcb.rs`,
  `syscall/mod.rs`) and they land byte-verbatim (merge blob ==
  lane-tip blob); the heal machinery they call
  (`sched/scheduler.rs`'s `unblock_thread_if_generation`,
  `ipc/endpoint.rs`, `ipc/notification.rs`) came in with the
  ipc-doors merge-base and is likewise byte-identical through the
  merge and to tip. Zero kernel/src graft of any kind.
- Every tip->merge delta (26 files) is a records surface: the four
  junctions (`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `AUDIT_FINDINGS.md`, `lib.rs`), docs (the CORR doc + both subject
  REV docs' corrective addenda byte-verbatim, the R0_14 census doc's
  fused cells, int-side audit-space-doors landings the lane never
  carried), int-side lane evidence under `kernel/logs/`, and
  seventeen pin files (the disclosed re-aim classes only: census
  literals, OPEN->MERGED wants-table flips, doc-cell needles, the
  u31 tuple).
- The merge->tip kernel/src delta is exactly the disclosed set:
  `arch/x86_64/vmx.rs` + `vmxrun.rs` (PR #817 rip-order),
  `cap/space.rs` (PR #816 space-doors), `mm/pmm.rs` (PR #813
  freedoc), `vm.rs` (PR #815 vcpu-pending-relatch). All seven heal
  files are byte-identical merge->tip -- nothing that landed after
  touched the machinery under review.

### 2. F-ITA-REV-1 / F-IT-REV-2 -- REAL (busy-debt gate on the fastpath install)

`arch/x86_64/syscall.rs`'s `rax==33` fastpath CALL arm now carries
`if !receiver_entry.tcb.reply_owed.is_none() { return 0; }` at :658,
positionally AFTER the `state != ThreadState::BlockedOnReceive` gate
(:649) and BEFORE the `CORE_QUEUES[cpu].try_lock()` (:687) and
`pop_recv_already_locked` (:693) -- a receiver already owing a reply
defers to the slowpath CALL arm, which runs `gate_reply_owed` +
post-hold `resolve_displaced_reply_debt` (the leg the fastpath
cannot run: a third THREADS lock plus a resolve that takes its own
hold). The install downstream -- `receiver_entry.tcb.reply_owed =
Some(current_idx); receiver_entry.tcb.reply_owed_gen =
current_entry.tcb.generation;` at :743-744 -- therefore lands only
on a free slot. Verifications:

- The gate sits inside the eligibility gauntlet before any state
  mutation: every earlier bail is a `return 0` pre-queue touch, so
  deferring a busy receiver is side-effect-free.
- The reply leg's ~20 `Some(reply_idx)` writes at :916-1296 are
  take/restore preserves behind `reply_owed.take()` (:908), NOT new
  installs -- every non-commit arm re-seats the taken idx before
  returning (restore arms verified on the full body).
- The chained install at :1341 is a different door: it installs on
  the client's `next_is_call` arm where the slot was just `take()`n
  free -- and it too stamps the generation (:1344).
- The fastpath deferral cannot livelock: the slowpath CALL arm is
  the same door the debt-owed receiver already used, and the debt
  itself clears on the reply leg.

### 3. F-IT-REV-1 -- REAL (displaced waiter unblocked post-hold)

`resolve_displaced_reply_debt` (syscall/mod.rs :278-296) now mirrors
the `wake_reply_waiters_of` discipline: under `with_tcb_mut` it
tears the pairing only when `tcb.reply_thread == Some(server_idx)
&& tcb.generation == displaced_gen`, sets `reply_thread = None`,
zeroes `ipc_deadline`, arms `ipc_reply_lost` iff `pending_ipc`
is_none (a standing pending IS the reply), and COLLECTS the waiter
-- `woken = Some((displaced_idx, tcb.generation))` when
`tcb.state == ThreadState::BlockedOnReceive` -- then, post-hold,
calls `scheduler::unblock_thread_if_generation(idx, generation)`.
Verifications:

- `unblock_thread_if_generation` (scheduler.rs :3653) is
  `unblock_thread_inner(idx, Some(gen))` -> `unblock_thread_inner_pred`
  which re-verifies `entry.tcb.generation != expected_gen` INSIDE
  the same IRQ-atomic THREADS hold that flips `Ready` -- a slot
  reincarnated between the collect and the wake drops the stale
  wake in place. Generation-exact end to end.
- The woken waiter exits `BlockedOnReceive` into `Ready` so its
  armed `ipc_reply_lost` (or standing `pending_ipc`) is actually
  delivered on the next syscall return -- the wait-forever class
  F-IT-REV-1 named is closed.
- Suspended displaced waiters resolve at resume: the suspend/resume
  path re-runs the pairing consult (`wake_reply_waiters_of`
  discipline), consistent with the existing contract -- the resolve
  deliberately only unblocks `BlockedOnReceive`, not suspended
  states (verified: `woken` collect is gated on that exact state).
- `resolve_displaced_reply_debt` is never called inside a
  commit-hold closure: all 9 call sites (:211, :701, :725, :1337,
  :1968, :5427, :5601, :6076, :6439) sit on post-hold positions, and
  the stash cells (`displaced_reply_debt` typed
  `Option<(usize,u64)>` at :5370, :5471) resolve after the commit
  returns -- `ipc_deposit_commit_leg`'s closure is terminal
  (`Ok((slots, deposited, result))` is the last statement in
  cap/space.rs :14382+, Err arms carry only pre-commit state), so no
  post-commit failure path can strand a stashed displaced pair.

### 4. F-IT-REV-4 -- REAL (generation stamp + resolve re-verify)

- `pub reply_owed_gen: u64` (tcb.rs :379) carries the debt's
  generation stamp; `0` is the documented never-match placeholder.
- EVERY install stamps it: `gate_reply_owed` (syscall/mod.rs
  :238-256) stamps `client_gen` on both the fresh-install arm and
  the replace arm; the fastpath install stamps
  `current_entry.tcb.generation` (:744); the chained install stamps
  `next_client_entry.tcb.generation` (:1344); the sched/mod.rs
  self-test seeds stamp gen too (:444-445, :545-546 -- verified:
  every `.reply_owed = Some` write kernel-wide is either a stamped
  install or a take/restore preserve).
- `gate_reply_owed`'s same-idx arm (`Some(i) if i == client_idx =>
  None`) reports no displacement on a same-client re-pair -- a
  self-hit cannot tear the caller's own just-armed pairing.
- The resolve re-verifies `tcb.generation == displaced_gen` inside
  the identity check, so a slot reincarnated since the debt was
  stamped keeps its live pairing -- the F-IT-REV-4 self-tear is
  closed.
- Stale `reply_owed_gen` after a `reply_owed = None` clear is dead
  state: the field is read ONLY inside `gate_reply_owed`'s replace
  arm and `resolve_displaced_reply_debt` (mod.rs :247, :281-282,
  :1326 class) where a new `Some()` debt exists -- the sweep found
  zero `reply_owed_gen` reads outside the gate/resolve machinery.

### 5. Defect flips -- REAL LITERALS

The subject pins' defect asserts are verbatim (names and needles
unchanged since the review lanes) and green at the merged tip via
real code state:

- `r_rev_audit_ipc_threads::defect_m_itarev1_fastpath_reply_owed_gated`
  needles the live install literal + a busy-guard name
  (`reply_owed.is_none()` present at :658).
- `r_rev_fix_ipc_threads::defect_rev1_displaced_waiter_never_woken`
  needles `unblock`/`woken` inside a 700-byte window of
  `resolve_displaced_reply_debt` (both present).
- `defect_rev2_fastpath_install_ungated` needles a gate name inside
  a +-600-byte window of the install -- satisfied (see honest
  negatives: the real gate verified upstream at :658; the window
  matches the corr comment's `displaced` literal, but the claim is
  independently re-derived in section 2).
- `defect_rev4_displaced_resolve_no_generation` needles
  `generation` in the resolve window (present at :281).

Suite state at tip: `r_rev_fix_ipc_threads` 13/13,
`r_rev_audit_ipc_threads` 14/14, `r_corr_w25_ipc_doors` all-green --
verbatim tails in `kernel/logs/rev-corr-ipc-pairing/`.

### 6. Union byte-honesty -- CLEAN

Line-exact: `.gitignore`, `TRACK-U-NATIVE-USERLAND.md`, and `lib.rs`
drop ZERO content lines tip->merge (pure-add unions: the int-side
MODS/ROWS/decls and negations the lane never carried). The ledger's
only removals are the four disclosed `| F-` finding rows --
F-ITA-REV-1, F-IT-REV-1, F-IT-REV-2, F-IT-REV-4 -- each re-stamped
MERGED with the corr assignee (the union dropped the stale OPEN
twins and kept the int-side stamped rows). The pin files' only
removals are the disclosed re-aim classes across the whole set (79
pin minus-lines total): census literals, wants-table OPEN->MERGED
flips, doc-cell needles (lsr pin's fused `**173,804**`/21,617/9,022
cells), the u31 tuple cell, and the corr pin's four (rows/decls/
sites literals + the OPEN assert). The R0_14 census doc's 5
minus-lines are all fused table cells carrying Re-aim comments.
Both subject REV docs' corrective addenda and the corr doc landed
byte-verbatim. No diff3/conflict markers in any touched file.

### 7. Census arithmetic -- HONEST

Re-measured independently AT the merge commit `95dfc054d`:

- TRACK-U `| ` rows = 1,225 (disclosed 1_224 -> 1_225)
- lib.rs `pub mod ` decls = 1,439 (disclosed 1_438 -> 1_439)
- `fn defect_` text sites under `kernel/tests/r01a-host/src` = 1,450
  (`git grep -c`; disclosed base -> 1_450)
- `dir_loc("kernel/src")` = 173,897 (disclosed 173_804 -> 173_897,
  +93 ipc heals: syscall +57, sched +20, arch +16)
- audit-pin 15-file scope = 22,102 (disclosed 22_025 -> 22_102)
- `syscall/mod.rs` wc = 9,872 (disclosed 9_815 -> 9_872)
- `kernel/src/ipc/` dir_loc = 2,505
- R0_14 fused cells at merge: sched 9,022 -> 9,042, arch 21,617 ->
  21,633, syscall 12,343 -> 12,400, total -> 173,897 (comma-forms
  verified present in `docs/ring0/R0_14_TCB_STATEMENT.md` at merge)

Every disclosed cell re-measures exactly.

## Collateral reds at the tip (disclosed, not defects of the heal)

Measured by suite runs at the review tip `ec562162a` (verbatim tails
in `kernel/logs/rev-corr-ipc-pairing/`):

- `r_corr_w25_ipc_pairing`: 17/18 -- `census_cells_live_at_tip` is
  red on the DECL census only (asserts 1_442, live 1_445): the
  integrator re-aimed this pin's rows/sites/loc cells through the
  last three merges but missed its decls cell (vmx-rip-order
  1_443, space-doors 1_444, rev-corr-cap-lifecycle 1_445). A
  base-carried frozen-cell drift on LATER merges' re-aim coverage,
  NOT a defect of merge `95dfc054d` (at the merge this cell was
  correctly re-aimed 1_438 -> 1_439). Classified ambient, PAIRED
  ATTRIBUTION in the sidecar.
- `r_corr_w25_ipc_doors`: all green (the sibling lane's pins).
- Ambient/base-carried reds unrelated to this merge: the standing
  live-census drift class (`*_census_cells_live*` pins re-measure
  rows/decls/sites/loc on every merge -- integrator re-aims follow
  on subsequent merges, the disclosed posture), armed `defect_*`
  pins for in-flight corr lanes (F-VR-1/5/6/7 -> pending corr
  lanes; F-SD-* ledgered), and the `r_ext_*` model-suite failures
  present at the first parent identically.

## Findings

None. The re-verification found no defect in the merge, the heal
machinery, or the records -- the ledger section
`### rev-corr-ipc-pairing findings` records a clean-records note
instead of new finding rows.

## Honest negatives / residuals

- **Coverage boundary (already ledgered, not a new finding).**
  F-IT-REV-3 (Suspended->Ready skips the pairing consult) and
  F-IT-REV-5 (tail-ward reclaim walk breaks at first erased node)
  are the sibling corr-w25-ipc-doors lane's boundary (merged PR
  #810, `MERGED` in the ledger) -- outside this merge's scope,
  correctly assigned.
- **`defect_rev2`'s +-600-byte window is loose.** The pin passes on
  the corr comment's `displaced` literal near the install; the real
  busy-debt gate sits ~3.8kB upstream at :658 inside the eligibility
  gauntlet. The claim is nonetheless REAL -- section 2 re-derives
  the gate's position before the queue lock and pop independently
  of the pin's window. Noted as a pin-looseness observation, not a
  defect.
- **Corr pin decls cell red at tip** (1_442 vs live 1_445): frozen-
  cell drift minted by the three LATER merges' missed re-aim
  coverage on this one cell -- ambient records drift, not a defect
  of the merge under review; self-heals on the next re-aim.
- **Suspended displaced waiters resolve at resume**, not inside
  `resolve_displaced_reply_debt` -- the same discipline
  `wake_reply_waiters_of` carries: only `BlockedOnReceive` waiters
  are collected, and the suspend path's own pairing consult runs
  the deferred wake. Verified consistent, not a hole.
- **Stale `reply_owed_gen` after clears** is dead state: reads are
  confined to the replace arm + resolve where a `Some()` debt
  exists; `0` can never match a live generation.
- **Err arms after a stash cannot strand a displaced pair:**
  `ipc_deposit_commit_leg`'s commit closure is terminal, so every
  Err arm that can carry a `displaced_reply_debt` stash precedes
  commit; post-commit the resolve runs unconditionally. Verified
  on the full commit-leg body.
- **Reply-leg take/restore arms** (:916-1296) re-seat `reply_owed =
  Some(reply_idx)` on every non-commit return -- a refused reply
  keeps its debt armed, and the new generation stamp already
  belongs to the same client (gen cannot stale within one
  incarnation).
