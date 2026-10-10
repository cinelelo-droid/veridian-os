# REV_CORR_PMM_CDT -- hostile re-verification of corr-w25-fix-pmm-cdt-rev (PR #800)

Lane: `rev-w25-corr-pmm-cdt-rev` (record-only). Reviewed merge
`8766b231bd16280b6e645237857af561d4e2b51e` onto
`wave1/integration` (parents `e1f8a980d1536588f7521336a90ddd949b8eb5cb`
integration-side, `5fcd3d27f0e3c17470517a6561d777a8768cb41f` corr lane
tip; merge-base `a4c1304d5fad61da756ae5f85e3cc0106cdee04f` = the
rev-fix-pmm-cdt merge, PR #795). Subject: the corr lane's two heals of
the rev-fix-pmm-cdt findings -- F-PC-REV-1 (m, the degraded `free()`
oracle was a point query on the freed block's base page) and
F-PC-REV-2 (n, `dma_domain_map` committed the mapping row before the
fallible retain). Reviewed at merged tip
`de7ecec04b3be2cc2257e97cb5bd1a89569bc4e4` (= this lane's base; the
lane head freezes after the content commit). Review doc:
`docs/tracku/AUDIT_FIX_PMM_CDT_REV.md` (verdict REVISE -- 0c/0M/1m/1n);
corr doc `docs/tracku/CORR_W25_FIX_PMM_CDT_REV.md`. Review pin
`r_rev_corr_pmm_cdt`; sidecar
`kernel/logs/solo-integration/rev-corr-pmm-cdt.cmd.txt`; evidence
`kernel/logs/rev-corr-pmm-cdt/`.

## VERDICT: SOUND -- 0c/0M/0m/2n

Both claimed heals re-derive clean at the merged tip. The merge is a
real two-parent merge whose production delta is exactly the corr
lane's authored two-file heal; the four junction files
(`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
`kernel/tests/r01a-host/src/lib.rs`, `kernel/src/cap/space.rs`) plus
the findings ledger are union byte-honest with only the two disclosed
integrator edits (F-PC-REV-1/2 ledger assignee+status cells, rev pin
census re-aim literals). The rev pin's defect flips are green via
real literals in the healed code, not edited asserts. Two findings
survive, both doc/bookkeeping grade: a stale residual claim inside
the healed `free()` doc, and merge-caused collateral pin reds left
unre-aimed while the merge message cites lane-tip suite state.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`8766b231b` is a two-parent merge: first parent `e1f8a980d` (the
integration tip), second `5fcd3d27f` (the corr lane tip). The
merge-base resolves to `a4c1304d5` = the rev-fix-pmm-cdt merge, so the
lane's frozen window endpoints are consistent. The production delta
is clean in both directions:

- Every tip->merge `kernel/src` delta (`context.rs`, `svm.rs`,
  `vmx.rs`, `vmxrun.rs`, `space.rs`, `syscall/mod.rs`, `vm.rs`) is
  attributable to the integration side -- `merge-base..first-parent`
  carries the sibling corr-w25-fix-vmx-worldswitch and audit-lane
  content the reviewed lane never touched. Per-file added-line
  counts match the int-side exactly (72/22/15/37/189/7/21).
- The lane's own production file `pmm.rs` is byte-identical
  tip->merge; on `space.rs` (the one file both parents touched) all
  189 tip->merge added lines are int-side grafts and all 97
  lane-side added lines survive at the merge -- union byte-honest,
  verified line-exact.

### 2. Extent oracle -- REAL (every color x order, hop-bounded, fails closed)

`free_list_contains_extent` (pmm.rs:726) runs the same hop-bounded
walk as the point query -- `for color in 0..self.num_colors` x
`for order in 0..MAX_ORDER`, `(*phys_to_ptr::<FreeBlock>(head)).next`
per hop, bail at `hops > self.free_frames + 1` -- but the hit is
`addr >= head && end <= head + block_size`: the WHOLE extent must sit
inside ONE listed free block. `free_list_overlaps` (:759) walks the
same lists and hits on `addr < head + block_size && end > head` (ANY
partial overlap). Both compute `end` via `addr.checked_add(size)` and
return `true` on wrap -- a wrapped extent is treated as
contained/overlapped, so the free is refused; the wrap arm fails
closed on both.

`degraded_free_gate` (:1055) is consulted on EVERY coverage-missing
arm of `free()`: the carved-but-unmapped `cover[ci].2 == 0` arm
(:1382) and the `cover_index -> None` arm (:1389) both fall through
`free_list_contains`-then-`free_list_contains_extent` into
`self.degraded_free_gate(addr.as_u64(), order)?`. The gate refuses
partial overlap with `DoubleFree`, proves the rest against the
`degraded_orders` record (base+order accepts, disagreement is
`OrderMismatch`), and parks the unprovable (`parked_frees += 1`,
serial log, `Err(PmmError::Parked)`). No uncovered arm still
point-queries and pushes.

### 3. `degraded_orders` record -- SOUND

- Insert: the single alloc funnel `allocate_with_color` (:1234) calls
  `degraded_mark_alloc(addr, order)` (:1286) right after
  `mark_block(addr, order, true)` (:1283). All alloc entry points
  (`allocate`, `allocate_frame`, `allocate_frame_with_color`,
  `allocate_contiguous`) reach it; `degraded_mark_alloc` (:1000)
  returns early when the detector is undecided
  (`alloc_map == 0 && !detector_disabled` -- pre-finalize allocs keep
  the unverified posture and never consume rows) or when the extent
  is covered (`cover[ci].2 != 0`). Same-base re-record upserts in
  place.
- Remove: `degraded_unmark` (:1035) swap-removes on base match and
  runs once in `free()`'s success tail (:1435), after
  `mark_block(addr, order, false)` (:1432) -- reached by every
  degraded free path (both gate arms return `Ok` into the shared
  tail).
- Capacity: `MAX_DEGRADED_ORDERS = 256` (:174). A full table does NOT
  silently drop -- `degraded_orders_dropped += 1` plus a one-shot
  serial log, and every later free of that unrecorded extent parks
  fail-closed at the gate.
- Compare: `degraded_order_at` (:979) returns the record CONTAINING
  `addr` (`addr >= base && addr < base + block_size(ord)`); the gate
  accepts only `base == addr && rec == order` exactly -- an
  interior-page free or a wrong-order free at a recorded base is
  `OrderMismatch`.
- Lifecycle: the record fields (`degraded_orders`,
  `degraded_orders_count`, `degraded_orders_dropped`) are zeroed in
  `init` (:376-378); `cover[seg]` is written only by the single-shot
  `finalize_detector` (:1182), so the covered/degraded partition is
  stable once recording starts.

### 4. Retain ordering -- REAL (retain before commit, every Err arm unwinds)

`dma_domain_map` (:5968-6156) now runs checks -> retain -> commit:

- Phase 1 (:6038-6090, first domain borrow): lifecycle check
  (:6043), the F-IOMMU-1-3 bound-domain refusal (:6066), the IOVA
  overlap sweep (:6078), the `is_full` capacity check (:6085), and
  the `claim_binding` read -- every fallible domain check.
- Retain (:6095-6109): `frame_object_mut` +
  `frame.dma_ref_count.saturating_add(1)` BEFORE any row exists.
- Commit (:6138-6151, re-acquired domain borrow): `mappings.push`
  (:6138), lifecycle edge to `Active` (:6145), `mark_claim_active`
  (:6151).

All THREE post-retain Err arms unwind through the floored
`Self::dma_ref_dec(frame, "dma_domain_map_retain_unwind")`: the
domain re-resolve miss (:6118), the late `is_full` (:6127), and the
push-failure arm (:6141). No other Err path sits between retain and
push -- the re-resolve, capacity, and push arms are the complete set,
and each unwinds. A frame-miss Err now leaves before any row exists;
no committed row without retention, no phantom reference.

### 5. Rev-pin defect flips -- REAL LITERALS

`r_rev_fix_pmm_cdt`'s two defect pins are green at the merged tip via
the healed code state, not edited asserts: both
`defect_m_pc_rev1_uncovered_walk_is_base_only` (:671) and
`defect_n_pc_rev2_map_row_before_retain` (:690) are verbatim from the
rev lane's commit (asserts unchanged); the first asserts the live
`free()` body contains `free_list_contains_extent(addr.as_u64(),
size)` (present, :1382) and the second asserts `retain < push`
(present, :6095 < :6138). The p1->merge delta on the rev pin file is
confined to the disclosed census-literal re-aim + `Re-aim` tags.

### 6. Union byte-honesty -- CLEAN

Line-exact check: TRACK-U and lib.rs carry zero minus-lines
tip->merge; `.gitignore` drops exactly one blank separator line
(no content lines) -- pure unions, their-side chronology
preserved. The ledger's only tip->merge removals are the two
F-PC-REV-* rows being status-stamped; the rev pin's only removals
are the four stale census literals being re-aimed; on `space.rs`
every tip->merge removal is an int-side removal. The two
integrator-authored edits are exactly the disclosed ones: the
F-PC-REV-1/2 ledger rows' assignee+status cells and the rev pin's
census re-aim literals (rows 1_215, decls 1_428, defect sites
1_409+mine(5), kernel/src loc 173_341 -- all re-derived live at the
merge and exact).

### 7. Census arithmetic -- HONEST

The re-aimed census literals in `census_cells_live_at_merge` were
re-measured independently at the merge commit: TRACK-U `| ` rows =
1,215; lib.rs `pub mod ` decls = 1,428; `fn defect_` text sites under
`kernel/tests/r01a-host/src` = 1,409 + the rev pin's own 5 = 1,414;
`dir_loc("kernel/src")` = 173,341 (wc-style: `\n` count +1 on an
unterminated tail, `from_utf8_lossy` for the one non-UTF-8 file).
All four cells match the stamped literals exactly; the `mine == 5`
self-count is right (2 defect fns + 3 self-referential `fn defect_`
occurrences in comments/needles).

## Collateral reds at the merge (disclosed, not defects of the heal)

Measured at the merged tip (`cargo test --lib pmm_cdt`, verbatim tail
in `rev-corr-pmm-cdt/merge-tip-suite.txt`):

- `r_rev_fix_pmm_cdt`: 14/14 green -- both defect pins flipped by the
  real healed literals.
- `r_corr_w25_fix_pmm_cdt_rev`: 6/7 -- `corr_defect_pins_verbatim` is
  red post-stamp because it asserts `row.contains("OPEN")` and the
  integrator stamped `MERGED @PENDING`/`MERGED @8766b231b`; the
  assert is designed-to-rot (the pin documents the status cell as the
  integrator's flip surface). The merge message's "corr pin 7/7
  green" cites lane-tip evidence -- strictly false at the merge
  commit.
- `r_fix_w25_pmm_cdt::fix_pc4_dec_floor_diagnostic`: red post-heal --
  the `Self::dma_ref_dec(` site census drifted 4 -> 7 under the heal's
  three `dma_domain_map_retain_unwind` sites (green at p1, so
  merge-caused). Integrator-owned re-aim pending -> F-PC-CORR-REV-2.
- Ambient/base-carried reds unrelated to this merge (red at p1 too):
  `r_audit_pmm_cdt::census_re_derived_at_pin_point` +
  `lexical_spine_recount` (frozen census literals, stale since earlier
  merges), `r_fix_w25_pmm_cdt::fix_audit_pin_untouched_and_flips`
  (needles a `} else if` form the audit pin never carried) +
  `fix_findings_verbatim` (F-PC-* `OPEN` asserts, stamped by earlier
  merges), `r_rev_w25_audit_pmm_cdt::defect_n_pcrev1_audit_census_
  literals_drift` (ambient-drift defect pin, red by design until the
  audit pin's census is re-aimed).

## Findings

### F-PC-CORR-REV-1 (n) -- stale order-residual claim inside the healed `free()` doc

**Site:** `kernel/src/mm/pmm.rs:1319-1321` (the `/// Residual:` line
above `pub fn free`).

**Defect (doc-grade).** The doc still claims "a free with the right
base but the WRONG order is not order-verified ... order mismatches
remain a caller contract" -- true when the degraded oracle was a
point query, falsified by the heal it documents: the covered arm
refuses wrong order via `recorded_order` -> `OrderMismatch` (in place
since the fix merge) and both degraded arms now prove order through
the `degraded_orders` record at the gate (`OrderMismatch`). The claim
survives only for the pre-finalize window the corr doc itself
discloses (`degraded_mark_alloc` skips undecided-detector allocs).
FIXED when the residual is scoped to pre-finalize allocations or
dropped.

### F-PC-CORR-REV-2 (n) -- merge-caused collateral pin reds left unre-aimed

**Site:** `kernel/tests/r01a-host/src/r_fix_w25_pmm_cdt.rs`
(`fix_pc4_dec_floor_diagnostic`, `Self::dma_ref_dec(` site census
literal `4`) and `kernel/tests/r01a-host/src/r_corr_w25_fix_pmm_cdt_rev.rs`
(`corr_defect_pins_verbatim`, `row.contains("OPEN")`).

**Defect (records-grade).** Two sibling/lane pins are red at the
merged tip BECAUSE of this merge: the fix pin's dma_ref_dec site
census drifted 4 -> 7 (the heal's three unwind sites are the
legitimate delta; the literal wants a `Re-aim`), and the corr pin's
`OPEN` assert rotted on the integrator's status stamp. Neither is
disclosed as collateral in the merge message, which instead cites
"Rev pin 14/14 + corr pin 7/7 green" -- true at the corr lane tip,
false at the merge commit. FIXED when both literals are re-aimed
(fix pin site census to 7; corr pin status assert to the stamped
state) or the pins carry a documented successor admit.

## Honest negatives / residuals

- `Err(PmmError::Parked)` propagation is safe end-to-end: every
  `PMM.lock().free()` caller handles the Err (`if let Err(err)` serial
  log or `let _ =`); no `.unwrap()`/`.expect()` sits on the free path,
  so the new refusal cannot escalate to a halt. Parked is a bounded
  leak, counted and named -- the disclosed posture.
- The post-retain Err arms in `dma_domain_map` are unreachable in
  practice (`&mut self` admits no interleaving mutation between the
  re-resolve and the push) but each still unwinds -- the correct
  defensive shape, disclosed as such by the corr doc.
- `degraded_orders` records only decided-detector degraded context;
  pre-finalize allocations keep `ORDER_UNKNOWN_NIBBLE` posture by
  design (disclosed in both docs). Bounded at 256 with the dropped
  counter -- the residual bound is honest.
- `detector_disabled` frees (managed-list overflow / `carved == 0`)
  route through `cover_index -> None` -> the gate, so the
  degraded-mode leak shrank further than the finding required --
  credited, not charged.

## Corrective addendum (corr-w25-pmm-freedoc)

| id | status | closure |
|---|---|---|
| F-PC-CORR-REV-1 | CLOSED | the `free()` doc's residual paragraph in `kernel/src/mm/pmm.rs` re-aimed honest: a wrong-order free IS order-verified wherever the detector has decided -- the covered arm answers `recorded_order` -> `OrderMismatch`, and the `degraded_orders` record proves the extent at `degraded_free_gate` (disagree -> `OrderMismatch`, unproven -> `Parked`); only pre-finalize allocations (`ORDER_UNKNOWN_NIBBLE`, no record kept) keep the unverified caller-contract posture. Doc-comment-only heal -- zero functional changes. |

Defect pins: `defect_n_pc_corr_rev1_free_doc_residual` in
`kernel/tests/r01a-host/src/r_rev_corr_pmm_cdt.rs` (pin file
untouched -- frozen review window) flips green via the real healed
literal: the residual's tail now scopes the surviving caller
contract to pre-finalize allocations while naming both verification
paths. F-PC-CORR-REV-2 stays integrator-owned (re-aimed MERGED at
the review merge) -- outside this lane's scope.
