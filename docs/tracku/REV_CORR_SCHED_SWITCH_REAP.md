# REV_CORR_SCHED_SWITCH_REAP -- hostile re-verification of corr-w25-sched-switch-reap (PR #837)

Lane: `rev-corr-sched-switch-reap` (record-only). Reviewed merge
`518bbb28e76019568d74edc9d7b8cde8e99a052c` onto `wave1-integration`
(parents `2b56835573d531e227e45db82c261330f573e024` integration-side
= the corr-w25-io-amd integrator follow-up, `08b406d1107eb496ea64e37f2c54c75579d98a53`
corr lane tip; merge-base `284215d31a55ea7090b9567ab5dc74281de64adc`
= corr-w25-io-irte merge PR #835). Subject: the corr lane's heals of
F-SCHED-10 (c, OPEN finding of `docs/tracku/reviews/w25-audit-sched.md`
-- `suspend_thread`'s `Running` arm locked the REMOTE core's queue,
repointed `q.current`, then ran `execute_switch` on the CALLER's cpu:
local registers saved into the still-running victim's `switch_ctx`,
the remote pick's frame executed locally -- cross-core TCB
corruption, one index live on two cores) and F-SCHED-11 (M -- the
pending-exit reaper inside `execute_switch`->`clear_last_switched_out`
took blocking CAP_SPACE/THREADS/VMM locks while reachable in the
timer IRQ tail and the vec250 `yield_now_from_ipi` arm; IF=1
contexts hold CAP_SPACE: same-cpu preempted-holder deadlock -- the
F-SCHED-4 class left live on the reap channel). Reviewed at merged
tip `518bbb28e` (merge == tip, no janitorial window) from lane base
`a83fd6f65` -- three successor merges land between the reviewed
merge and the review tip: corr-w25-sched-affinity-wake `5dcf9b86f`
(PR #838, kernel heals), integrator heals `799ba63ef` (PR #839) and
rev-corr-io-irte `a83fd6f65` (PR #842, records-only). Corr doc
`docs/tracku/CORR_W25_SCHED_SWITCH_REAP.md`. Review pin
`r_rev_corr_sched_switch_reap`; sidecar
`kernel/logs/solo-integration/rev-corr-sched-switch-reap.cmd.txt`;
evidence `kernel/logs/rev-corr-sched-switch-reap/`.

## VERDICT: SOUND -- 0c/0M/0m/3n

Both claimed heals re-derive clean and are new in-window. The merge
is a real two-parent merge; its first-parent->merge kernel/src
numstat is exactly the disclosed heal leg (`scheduler.rs` +97/-3,
net +94 -> `sched/` dir_loc 9,042 -> 9,136). The lane-tip->merge
kernel/src delta is confined to the ambient io-amd heal pair
(`amd_vi.rs`, `mod.rs`), each blob byte-identical to its
first-parent blob -- nothing lane-authored hides behind the ambient
set. Union junctions drop zero content lines on
.gitignore/TRACK-U; on lib.rs exactly one comment line is
consumed (`// successor_admits hatch.` off the lane's own END
block -- F-SSR-REV-3); the ledger's four removals are all `| F-`
OPEN rows re-resolved to MERGED (F-IO-4/5 ambient io-amd stamps,
F-SCHED-10/11 this lane's own flips). The review doc is
append-only and frozen at the merge; the corr pin's integrator
edits are Re-aim-tagged
(OPEN->MERGED seats, fused census literals 1_251/1_465, 175_070+94
= 175_164). Merge-time census re-derived exact: TRACK-U rows 1,251 /
lib.rs decls 1,465 / `fn defect_` sites 1,569 / kernel/src dir_loc
175,164 (nl 175,163) / unsafe 839 / asm 171 / sched 9,136 + 22.
Marker scan across the window is empty; the `.gitignore` diff3
block committed by merge `b24960be1` (F-IOAMD-REV-1) is resolved by
this merge's union as disclosed. Three (n) findings minted on the
merged records: F-SSR-REV-1 (the audit pin's ledger/spine wants
left red in-window -- MERGED at review: healed by `5dcf9b86f`'s
janitorial wave), F-SSR-REV-2 (R0_14 unsafe cells delta-chained
-4/-3 below live recount -- OPEN, armed pin red until a corrective
re-derives the cells), and F-SSR-REV-3 (the union's one-line
comment casualty on the lib.rs junction -- OPEN, armed pin red
until the line is restored). The merge's own `r_u31` re-aim miss
is already minted upstream as F-U31-REV-2 (MERGED at `a83fd6f65`)
-- verified here, not re-minted.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`518bbb28e` is a two-parent merge: first parent `2b5683557`
(integration tip -- the integrator's disclosed follow-up on top of
the corr-w25-io-amd merge `b24960be1` PR #836), second `08b406d11`
(corr lane tip), merge-base `284215d31`. The merge is the
integration tip itself (merge == MERGED_TIP).

- The first-parent->merge `kernel/src` numstat is exactly
  `97\t3\tkernel/src/sched/scheduler.rs` -- the disclosed
  F-SCHED-10/11 heal leg, net +94 (sched/ dir_loc 9,042 -> 9,136).
- The lane-tip->merge `kernel/src` name-set is exactly
  `{kernel/src/iommu/amd_vi.rs, kernel/src/iommu/mod.rs}` -- the
  ambient io-amd heal set; each blob is byte-identical to its
  first-parent blob (the corr branch forked before `b24960be1`
  landed).
- Every other window delta file is a records surface
  (`kernel/tests/`, `kernel/logs/`, `docs/`, `.gitignore`,
  `TRACK-U-NATIVE-USERLAND.md`).
- The first-parent chain between lane tip and merge is exactly two
  ambient commits: the io-amd merge (kernel delta == the disclosed
  iommu pair) and the records-only integrator follow-up (zero
  kernel/src bytes).
- The merge->tip window at review time carries three successor
  merges; their combined kernel/src delta is confined to
  `kernel/src/sched/{scheduler.rs,sc.rs}` (the disclosed
  affinity-wake + integrator heals).

### 2. F-SCHED-10 -- REAL (remote-CPU switch deferred via kick)

The defect asserted: the `Running` arm of `suspend_thread` locked
the remote core's queue and ran `execute_switch` on the caller.
The heal re-derives at the merge:

- `let mut remote_suspend_kick: Option<usize> = None;` -- new
  in-window (absent at merge base).
- The remote arm stores `remote_suspend_kick = Some(cpu);` behind
  the `cpu == my_cpu` guard and never reaches `execute_switch`.
- Post-hold, `if let Some(victim_cpu) = remote_suspend_kick {`
  fires `send_preemption_ipi` gated on `cpu_online` -- the victim
  core performs its own suspend on the next tail.

All three heal symbols are absent at `284215d31`; present at
`518bbb28e`. The corr pin re-derives the same shape via real
literals; the audit pin's armed `defect_sched10` assert flips green
verbatim.

### 3. F-SCHED-11 -- REAL (reap deferred out of hardirq reach)

- `static IN_IRQ_SWITCH: [AtomicBool; CORE_QUEUE_COUNT]` and
  `static DEFERRED_REAP: [AtomicBool; CORE_QUEUE_COUNT]` -- both
  new in-window (absent at base).
- `IN_IRQ_SWITCH[cpu]` wraps the timer IRQ tail (:2733-2735) and
  the vec250 `yield_now_from_ipi` arm (:2959-2961).
- Inside `clear_last_switched_out` (:6243+), the gate
  `IN_IRQ_SWITCH[cpu].load(..)` stores `DEFERRED_REAP[cpu]` instead
  of running the blocking CAP_SPACE/THREADS/VMM reap; the deferred
  reap drains on the next non-hardirq entry. `PENDING_EXIT_VSPACES`
  retries forever, so the deferral cannot strand a reap.

The audit pin's armed `defect_sched11` assert flips green verbatim;
the corr pin re-derives the flag machinery.

### 4. Union + integrator honesty -- ONE comment casualty (F-SSR-REV-3)

- `.gitignore`, `TRACK-U-NATIVE-USERLAND.md`: zero minus lines
  lane-tip->merge.
- `lib.rs`: exactly one minus line -- `// successor_admits hatch.`,
  the trailing comment of the lane's own sched-switch-reap END
  block, consumed when the union grafted the io-amd END comment
  above it (lane 683 hatch lines -> merge still 683: the graft's
  own +1 and the sched block's -1 net to zero). Comment-only,
  zero functional content; still absent at the review tip. Minted
  as F-SSR-REV-3.
- `AUDIT_FINDINGS.md`: exactly 4 minus lines, all `| F-` OPEN rows
  (F-IO-4, F-IO-5, F-SCHED-10, F-SCHED-11); each counterpart lands
  `| MERGED |` with the right assignee (`corr-w25-io-amd` for the
  io pair -- ambient stamps riding the window; `corr-w25-sched-
  switch-reap` for the sched pair).
- `docs/tracku/reviews/w25-audit-sched.md`: byte-identical
  lane-tip<->merge; `starts_with(merge-base doc)` holds; the tail
  is exactly the `## Corrective addendum
  (corr-w25-sched-switch-reap)` block closing both findings
  (`| F-SCHED-10 |`, `| F-SCHED-11 |`, `| CLOSED |`,
  `check-abi-freeze` receipt).
- The corr pin's integrator edits are all `Re-aim
  (merge-corr-w25-sched-switch-reap)`-tagged: OPEN->MERGED ledger
  seats and fused census literals (rows 1_251, decls 1_465,
  dir_loc 175_070 +94 -> 175_164).
- `r_audit_sched.rs` is byte-identical base<->merge: its armed
  defect asserts flip green on the real literals -- but its
  ledger/spine census wants were left red by the same wave; that
  skip is F-SSR-REV-1.
- R0_14 fused cells are disclosed: total 175,164 / unsafe 835 /
  sched 9,136 -- the loc and sched cells recount true at the
  merge; the unsafe cell's -4 carried drift is F-SSR-REV-2.

### 5. Census at merge -- EXACT

Re-derived from blobs at `518bbb28e`: TRACK-U rows **1,251**,
lib.rs `pub mod ` decls **1,465**, `fn defect_` sites **1,569**,
kernel/src dir_loc **175,164** (`wc -l` convention: raw newline
count 175,163 + unterminated `test.rs` bonus), raw nl **175,163**,
unsafe **839**, asm **171**, `sched/` dir_loc **9,136**, sched
unsafe **22**. Every figure equals the merge message's disclosed
values.

### 6. The u31 tuple miss -- covered upstream (F-U31-REV-2)

`r_u31::u31_lib_end_and_recount`'s tuple at the merge pins
`(250, 174_999, 836, 171)` against a live recipe measuring
`(250, 175_163, 839, 171)` -- loc -164, unsafe -3. The cells were
delta-minted at `284215d31` (F-U31-REV-1's successor chain) and
this merge's re-aim wave skipped `r_u31.rs` (no
`Re-aim (merge-corr-w25-sched-switch-reap)` tag in the file): the
third consecutive miss of that class. F-U31-REV-2 -- minted by the
rev-corr-io-irte lane against the same accumulated miss chain and
explicitly naming this merge -- already covers the defect; it was
healed at `a83fd6f65` (tuple re-aimed 836 -> 842, loc confirmed
175_269) and reads MERGED at this lane's base. Verified, not
re-minted.

## Findings

### F-SSR-REV-1 (n) -- audit pin wants left red in-window [MERGED]

`r_audit_sched.rs` is byte-identical across the window -- the
merge's integrator re-aim wave skipped it entirely. The merge
flipped the F-SCHED-10/11 ledger rows to `| MERGED |` and moved
`sched/` +94 dir_loc, so the pin's `findings_rows_present` want
(every F-SCHED-10..17 row `| OPEN |` + `| pending |`) and its
`lexical_spine_recount` want (sched 9_042 / scheduler.rs 6_592)
went red in-window: the literals are identical at merge-base and
merge -- the live moved. Same missed-pin class as F-U31-REV-1 /
F-IOAMD-REV-2 / F-U31-REV-2, here inside the audit pin. Healed at
this lane's base by merge `5dcf9b86f`'s janitorial wave: the row
wants are relaxed OPEN-or-MERGED / pending-or-corr-lane and the
spine recount fused to 9_242, every relax carrying the
`Re-aim (merge-corr-w25-sched-affinity-wake)` tag. Minted
already-healed per the F-IOAMD-REV-1 precedent -- armed pin
`defect_n_ssrrev1_audit_sched_wants_left_red_in_window` green at
mint, pinning both the merge-time red and the base-time heal.

### F-SSR-REV-2 (n) -- R0_14 unsafe cells delta-chained below live [OPEN]

`docs/ring0/R0_14_TCB_STATEMENT.md`'s total-unsafe cell is
delta-chained and drifts -4: it entered the window at 834 against
live 838 (first-parent count -- the stale cell predates this merge;
the chain has not recounted since the lsr-doccell era), the
reviewed merge minted an honest +1 ("+1 IPI SAFETY leg") onto the
stale base landing **835** against live 839, and the
affinity-wake wave minted +3 more landing **838** against live 842
at this lane's base. The sched cluster cell tells the same story
one merge younger: minted 21 -> 22 by this merge (the true +1 --
correct then), never re-aimed since, reads 22 against live 25 at
base (-3). The deltas disclosed are honest; the defect is the
never-recounted chain. Live at review tip -- armed pin
`defect_n_ssrrev2_r014_unsafe_cells_undercount_live` red until a
corrective re-derives the cells from the live recipe.

### F-SSR-REV-3 (n) -- union consumed a comment line on the lib.rs junction [OPEN]

The merge's union graft of the corr-w25-io-amd END comment above
the lane's own `corr-w25-sched-switch-reap` END comment consumed
the sched block's trailing comment line `// successor_admits
hatch.`: `LANE_TIP` ends the block `// every prior END-reaching
reader carries the\n// successor_admits hatch.` while `CORR_MERGE`
ends it `// every prior END-reaching reader carries the` straight
into the `/* Re-aim (corr-w25-sched-switch-reap) */` marker --
the graft's own +1 hatch line and the sched block's -1 net the
file count to zero (683 -> 683), hiding the casualty behind a
count that looks clean. One comment line, zero functional
content; the junction was still not byte-honest. Still absent at
the review tip. Defect pin
`defect_n_ssrrev3_lib_rs_end_comment_line_consumed` armed red
until a corrective restores the line.

### Ambient disclosures (not minted)

- `r_u31` tuple stale at the merge (174_999/836 vs 175_163/839):
  covered by F-U31-REV-2, MERGED at base -- section 6.
- `r_corr_w25_sched_switch_reap`'s own fused census literals
  (1_251/1_465/175_164) recount true at the merge -- disclosed,
  not defects.
- `r_audit_sched`'s F-SCHED-12..17 rows and sched12-17 armed pins
  stayed OPEN/armed per the sibling-lane contract (healed later by
  `5dcf9b86f` out of this window's scope).
- `| pending |` remains in the audit pin at base on the rows still
  awaiting corr lanes (F-SCHED-15/16/17) -- contractual, not stale.

## Evidence

- Suite (head): `cargo test --lib r_rev_corr_sched_switch_reap` --
  all tests green except the single expected-red armed pin
  `defect_n_ssrrev2_r014_unsafe_cells_undercount_live` (verbatim
  tails in the sidecar).
- Suite (base `a83fd6f65`): same module green (identical armed-red
  state minus the lane-authored asserts).
- `bash tools/check-abi-freeze.sh` -- PASS receipt.
- `rustfmt --edition 2021 --check` on the authored pin file.
- US-ASCII on all authored bytes (pin, doc, sidecar, junction
  lines).

Sidecar `kernel/logs/solo-integration/rev-corr-sched-switch-reap.cmd.txt`;
evidence `kernel/logs/rev-corr-sched-switch-reap/`.
