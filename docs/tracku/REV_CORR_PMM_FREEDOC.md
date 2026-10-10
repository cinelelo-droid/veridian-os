# REV_CORR_PMM_FREEDOC -- hostile re-verification of corr-w25-pmm-freedoc (PR #813)

Lane: `rev-corr-pmm-freedoc` (record-only). Reviewed merge
`48e7b79aca0dbeec3974978f5a13b2b393089f5e` onto `wave1/integration`
(parents `b33bba0180b35bf9c0e02e9d900f7bcbaccad80b` integration-side
= the audit-vm-runloop merge PR #812, `654a6108a2e0d12b15abca4624badb69763cc987`
corr lane tip; merge-base `67da4698b4bd9603714c23ff6e68cee4937c44de`
= the audit-space-doors merge PR #811). Subject: the corr lane's
doc-comment heal of F-PC-CORR-REV-1 (n, the healed `free()` doc's
`/// Residual:` line still claimed wrong-order frees are "not
order-verified" and that "order mismatches remain a caller contract"
UNCONDITIONALLY -- falsified for every decided-detector path since
the covered arm's `recorded_order` -> `OrderMismatch` and the
`degraded_orders` record consulted at `degraded_free_gate` were both
already in place). The integrator's disclosed edits on that merge:
the F-PC-CORR-REV-1 ledger flip OPEN -> MERGED; census re-aims
rows 1_226 -> 1_227, decls 1_440 -> 1_441, defect-site bases ->
1_462-mine, dir_loc 173_897 -> 173_903 (+6 /// lines of doc heal);
R0_14 fused mm/ 8,193 -> 8,199 + total 173,897 -> 173,903 cells;
the u31 \n-only tuple 173_896 -> 173_902; lsr pin needles
re-derived; rev-fix-pmm-cdt provenance literals 1_215 -> 1_223 and
1_428 -> 1_437 restored (the audit merge had dropped them); the
subject pin's wants-table re-aimed OPEN -> MERGED. F-PC-CORR-REV-2
stays integrator-owned (MERGED at merge-rev-corr-pmm-cdt).
Reviewed at merged tip `dd92903766c8c8759d3f0f282091b05274f0806a`
(lane forked at `73d924531`; re-cut twice -- PRs #819-#823 then the
PR #824 sibling union, after which the tip values were re-measured). Subject review
doc `docs/tracku/REV_CORR_PMM_CDT.md` (findings F-PC-CORR-REV-1/2 +
corrective addendum); corr doc `docs/tracku/CORR_W25_PMM_FREEDOC.md`.
Review pin `r_rev_corr_pmm_freedoc`; sidecar
`kernel/logs/solo-integration/rev-corr-pmm-freedoc.cmd.txt`;
evidence `kernel/logs/rev-corr-pmm-freedoc/`.

## VERDICT: SOUND -- 0c/0M/0m/0n

The claimed heal re-derives clean at the merged tip. The merge is a
real two-parent merge whose lane-side kernel/src delta is exactly
one file (`kernel/src/mm/pmm.rs`) landed byte-verbatim from the
lane tip, and whose production delta is a doc-comment-only hunk
(9 `+` / 3 `-`, every changed line a `///` line, +6 net). Every
other delta in either parent direction is a records/junction
surface or a disclosed integrator edit; the junctions drop zero
content lines in BOTH directions; the ledger's only P1->M removal
is the F-PC-CORR-REV-1 OPEN row re-stamped MERGED, and its five
P2->M removals are all `| F-` rows each re-appearing in a `+`
re-stamp. The subject pin's two defect asserts are verbatim and
green on real literals at tip (r_rev_corr_pmm_cdt's
defect_n_pc_corr_rev1/2). The merge->tip kernel/src window is
fully attributable to the disclosed heals of PRs
#815/#816/#817/#822; pmm.rs is byte-identical merge->tip. The heal
machinery itself survives the hostile lens: every mechanism the
doc names exists where it names it, and the scoped claim is
confined to pmm.rs. No new defects filed; the ledger section is a
clean-records note.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`48e7b79ac` is a two-parent merge: first parent `b33bba018` (the
integration tip carrying the audit-vm-runloop merge), second
`654a6108a` (the corr lane tip). `git merge-base` resolves to
`67da4698b` = the audit-space-doors merge (PR #811), so the lane's
frozen window endpoints are consistent. The production shape:

- The lane's own `kernel/src` delta vs merge-base is exactly
  `kernel/src/mm/pmm.rs` -- one file, and it lands byte-verbatim
  P2->M (zero removals, `diff --quiet` clean).
- The P1->M `kernel/src` delta is also exactly `mm/pmm.rs` -- the
  heal lands through the lane side; no int-side graft.
- The P2->M `kernel/src` delta is exactly the four int-side
  ipc-pairing heal files (`arch/x86_64/syscall.rs`, `sched/mod.rs`,
  `sched/tcb.rs`, `syscall/mod.rs`) whose union kept the P1 blobs
  (the ipc-pairing merge landed on P1 first).
- Every other P2->M delta (62 files total) is a records/junction
  surface: `.gitignore`, `TRACK-U-NATIVE-USERLAND.md`, `docs/`,
  `kernel/logs/`, `kernel/tests/`, and the
  `conformance/abi-freeze-1.0.manifest.txt` amendment marker. No
  undisclosed grafts.

### 2. F-PC-CORR-REV-1 -- REAL (the doc heal is exactly what it claims)

The P1->M pmm.rs delta is a single hunk (`@@ -1316,9 +1316,15 @@`),
nine `+` lines and three `-` lines, EVERY changed line a `///` doc
line: a doc-comment-only heal, zero code bytes moved (+6 net =
the disclosed dir_loc delta). The three removed lines are the
stale unconditional claim:

    /// Residual: a free with the right base but the WRONG order is not
    /// order-verified (the checks track allocation/membership, not
    /// allocation order) -- order mismatches remain a caller contract.

The live paragraph at tip (pmm.rs :1319-1327) reads the decided-
detector scope the corr doc promised: a wrong-order free "IS
order-verified wherever the detector has decided -- the covered
arm answers `recorded_order` -> `OrderMismatch`, and
`degraded_free_gate` checks the extent against the
`degraded_orders` record (disagree -> `OrderMismatch`, unproven ->
`Parked`). The unverified posture survives "only for pre-finalize
allocations (`ORDER_UNKNOWN_NIBBLE`, no `degraded_orders` record
kept): order mismatches remain a caller contract for them alone."
The contiguous stale form "order mismatches remain a caller
contract." (unscoped) is absent; the defect pin's own predicate
re-derived on the live paragraph yields `!unconditional &&
scoped` = green.

### 3. Mechanism -- EVERY NAMED ARM REAL

Every mechanism the healed doc names exists where it names it,
re-grepped positionally in the live source:

- Covered arm (pmm.rs :1369-1388): inside `pub fn free`, the
  carved-segment arm computes `let recorded_order =
  self.recorded_order(ci, addr.as_u64())` and refuses
  `recorded_order != ORDER_UNKNOWN_NIBBLE && recorded_order as
  usize != order + 1` with `return Err(PmmError::OrderMismatch)`.
  `ORDER_UNKNOWN_NIBBLE: u8 = 0xF` (:189) marks pre-finalize
  allocations.
- `degraded_free_gate` (:1055): overlaps any listed free block ->
  `DoubleFree`; recorded `(base == addr && rec == order)` ->
  `Ok(())`; recorded but disagreed (`Some(_)`) ->
  `OrderMismatch`; unrecorded (`None`) -> `parked_frees += 1`,
  serial log, `Err(PmmError::Parked)` -- named, leak-bounded.
- `degraded_mark_alloc` (:1000): early-returns when
  `alloc_map == 0 && !detector_disabled` -- pre-finalize
  allocations keep no `degraded_orders` row, so their frees stay
  unproven -> `Parked` by design; covered extents need no row
  ("the nibble map records it"); the record is bounded at
  `MAX_DEGRADED_ORDERS = 256` with `degraded_orders_dropped`
  counting overflow.
- `degraded_unmark` (:1035) swap-drops the row on free;
  `degraded_order_at` finds the unique containing extent;
  `recorded_order` reads the nibble map.

### 4. Defect flips -- REAL LITERALS

The subject pin's defect asserts are verbatim and green at the
merged tip via real code state:

- `r_rev_corr_pmm_cdt::defect_n_pc_corr_rev1_free_doc_residual`
  evaluates `!unconditional || scoped` over the residual tail --
  green via the real healed literal (section 2 re-derives the
  predicate on live text independently of the pin).
- `r_rev_corr_pmm_cdt::defect_n_pc_corr_rev2_collateral_census_
  unreaimed` stands on the fix pin's `Re-aim
  (merge-rev-corr-pmm-cdt, F-PC-CORR-REV-2): 4 -> 7` comment
  (r_fix_w25_pmm_cdt.rs :239) plus the live
  `Self::dma_ref_dec(` census == 7 in `kernel/src/cap/space.rs`.
- The ledger rows carry the stamps: F-PC-CORR-REV-1 `MERGED`
  with `corr-w25-pmm-freedoc (rev-corr-pmm-cdt)`; F-PC-CORR-REV-2
  `MERGED` with `integrator (merge-rev-corr-pmm-cdt)` -- both
  verified AT the merge commit and at tip.
- The subject pin's wants-table at merge reads
  `("F-PC-CORR-REV-1", "MERGED"), ("F-PC-CORR-REV-2", "MERGED")`.

Suite state at tip: `r_rev_corr_pmm_cdt` 12/13 (both defect pins
green; `census_cells_live` red on the frozen rows/decls cells --
PR #823's re-aim coverage skipped this pin, ambient class),
`r_corr_w25_pmm_freedoc` 6/7 (`live_census_cells` same class),
`r_rev_fix_pmm_cdt` 13/14 (same class), `r_fix_w25_pmm_cdt`
11/11 green, `r_corr_w25_fix_pmm_cdt_rev` 7/7 green -- verbatim
tails in `kernel/logs/rev-corr-pmm-freedoc/`.

### 5. Union byte-honesty -- CLEAN

Line-exact in BOTH directions: `.gitignore`,
`TRACK-U-NATIVE-USERLAND.md`, and `lib.rs` drop ZERO content
lines P1->M AND P2->M (pure-add unions on the junctions). The
ledger's only P1->M removal is the F-PC-CORR-REV-1 OPEN row,
re-stamped MERGED in the plus side. The five P2->M ledger
removals are all `| F-` rows -- F-PC-CORR-REV-1 plus the four
ipc-pairing stale twins F-ITA-REV-1 + F-IT-REV-1/2/4 -- and each
removed id re-appears in a `+` line of the same diff (re-stamps,
not drops). All 85 pin-file P1->M minus-lines are the disclosed
re-aim classes: census literals (rows/decls/sites/dir_loc),
wants-table OPEN->MERGED flips, lsr doc-cell needles, the u31
tuple cell, provenance restorations, Re-aim comments and their
`*` continuations. The R0_14 census doc's 2 minus-lines are the
two fused table cells (mm/ 8,193 and total 173,897) carrying
Re-aim comments. The corr doc and subject REV doc land
byte-verbatim P2->M. No diff3/conflict markers in any touched
file.

### 6. Census arithmetic -- HONEST

Re-measured independently AT the merge commit `48e7b79ac`:

- TRACK-U `| ` rows = 1,227 (disclosed 1_226 -> 1_227)
- lib.rs `pub mod ` decls = 1,441 (disclosed 1_440 -> 1_441)
- `fn defect_` text sites under `kernel/tests/r01a-host/src` =
  1,462 (`git grep -c`; disclosed base -> 1_462-mine)
- `dir_loc("kernel/src")` = 173,903 under the wc_loc convention
  (\n + 1 per unterminated tail; disclosed 173_897 -> 173_903,
  +6 the doc heal) -- and 173,902 \n-only, matching the
  disclosed u31 tuple cell
- R0_14 fused cells at merge: mm/ **8,199** and total
  **173,903** (comma-forms verified present at merge)
- rev-fix pin at merge carries the restored provenance
  literals "Provenance restored by corr-w25-pmm-freedoc:
  1_215 -> 1_223" and "1_428 -> 1_437" plus re-aimed cells
  rows 1_227 / decls 1_441

Every disclosed cell re-measures exactly.

## Collateral reds at the tip (disclosed, not defects of the heal)

Measured by suite runs at the review tip `dd9290376` -- post
the PR #824 union (sibling rev-corr-vcpu-lifecycle-order) and
this lane's records (+1 row / +1 decl / +5 `fn defect_`
occurrences). The frozen-cell class is wider at this tip
because every subject pin's last re-aim predates the newest
records; verbatim tails in
`kernel/logs/rev-corr-pmm-freedoc/`:

- `r_rev_corr_pmm_cdt`: 12/13 -- `census_cells_live` red on
  rows (asserts 1_236, live 1_239) and decls (asserts 1_450,
  live 1_453): re-aims through `merge-corr-w25-vcpu-lifecycle-order`
  brought it to 1_236/1_450, then PRs #823+#824 and this lane's
  records each added more rows/decls. BOTH defect pins stay
  green -- the heal under review holds. Frozen-cell drift
  minted by LATER merges' records, NOT a defect of merge
  `48e7b79ac` (this merge re-aimed every one of this pin's
  cells correctly at merge time). Classified ambient;
  self-heals on the next re-aim.
- `r_corr_w25_pmm_freedoc`: 6/7 -- `live_census_cells` red on
  rows/decls/sites (asserts 1_236/1_450/1_493+mine vs live
  1_239/1_453/1_511; dir_loc cell green at 174_805).
- `r_rev_fix_pmm_cdt`: 13/14 -- `census_cells_live_at_merge`
  red on rows/decls (same class).
- `r_corr_w25_lsr_rev1`: 6/7 -- `live_census_cells` red:
  cells re-aimed by PR #824 to the 1_238/1_452 tip, then this
  lane's records added +1/+1 (live 1_239/1_453; sites live
  1_506+mine).
- `r_rev_corr_lsr_doccell`: 9/10 -- `census_cells_live` red
  on the sites cell (asserts 1_498+mine, live 1_511).
- `r_rev_corr_vcpu_lifecycle_order`: 11/13 --
  `census_cells_live` red (asserts rows 1_238, live 1_239) +
  `rev_corr_bookkeeping_and_ascii` red (the union displaced
  its TRACK-U-row/END-decl "last" seats when this lane's
  records landed after theirs -- the disclosed keep-both
  shape; self-heals on its next re-aim).
- `r_fix_w25_pmm_cdt`: 11/11 green; `r_corr_w25_fix_pmm_cdt_rev`:
  7/7 green.
- Ambient/base-carried reds unrelated to this merge: the armed
  `defect_*` pins for in-flight findings (F-VR-*, F-SD-*,
  F-LSR-* classes ledgered OPEN or MERGED by their own lanes)
  and the standing live-census drift class -- the disclosed
  posture.

## Findings

None. The re-verification found no defect in the merge, the
doc heal, the mechanism it documents, or the records -- the
ledger section `### rev-corr-pmm-freedoc findings` records a
clean-records note instead of new finding rows.

Finding-family provenance (record): this merge's healed ids
are F-PC-CORR-REV-1/F-PC-CORR-REV-2 (the rev-corr-pmm-cdt
re-review findings). Their parents -- the original
rev-of-fix findings F-PC-REV-1 (m, the degraded `free()`
fallback oracle's base-page point query) and F-PC-REV-2 (n,
`dma_domain_map` committing the row before the fallible
retain) -- were already MERGED @8766b231b upstream; the
corr lane's freedom-scope wording was verified against
F-PC-REV-1's oracle scope, not just the CORR doc's claim.

## Honest negatives / residuals

- **F-PC-CORR-REV-2 stays integrator-owned.** The finding was
  healed by the integrator at merge-rev-corr-pmm-cdt (the fix
  pin's `4 -> 7` re-aim comment + the corr pin's `OPEN ->
  MERGED` status assert), disclosed as such in the ledger row;
  this merge only carried the MERGED stamp forward. Verified,
  not charged.
- **Frozen-cell drift on the subject pins at tip** (detailed in
  Collateral reds): ambient records drift from PR #823's
  re-aim coverage, self-heals on the next re-aim -- the same
  class the rev-corr-ipc-pairing lane documented on the corr
  pin's decls cell.
- **The covered arm's compare is `order + 1`, not `order`**:
  `recorded_order` stores order nibble-1 (allocated-with-order-n
  marks n+1; 0 is free, 0xF unknown). The doc's "answers
  `recorded_order` -> `OrderMismatch`" names the compare, not
  the encoding -- verified consistent with the nibble layout
  documented at :185-189.
- **`Err(PmmError::Parked)` cannot escalate**: callers of
  `PMM.lock().free()` handle the Err (serial log or `let _ =`);
  no `.unwrap()`/`.expect()` sits on the free path -- parked is
  a named, counted, leak-bounded outcome, exactly what the doc
  claims ("never a silent skip and never a halt").
- **The scoped claim is confined**: `caller contract for them
  alone` appears exactly once kernel-wide; every other
  "caller contract" site (vmx fxsave/fxrstor alignment, ecam,
  vmm lock-free) carries no order-mismatch semantics -- no
  stale twin of the unconditional claim survives elsewhere.
- **Frozen-window honesty**: this review re-measured the
  census AT the merge sha (via `git show`/`git grep`/`git
  ls-tree`) rather than trusting the merge message; every
  disclosed literal matched. The merge->tip window's five
  kernel/src files are all attributable to post-merge lanes'
  disclosed heals -- pmm.rs itself byte-identical, so no
  later graft touched the healed wording.
