# REV_CORR_LSR_DOCCELL -- hostile re-verification of corr-w25-lsr-doccell (PR #808)

Lane: `rev-corr-lsr-doccell` (record-only). Reviewed merge
`6845d383f26ece3f10a95c532041de991b39e54e` onto `wave1/integration`
(parents `49c272388db032b5f108b2544e3280c9d91bf128` integration-side,
`6b875c10bcc84919ace5b0dc3e1052a43d089570` corr lane tip; merge-base
`d298fd2956fd2bb12763ed02c943ca9441116636` = the lane's fork on
wave1/integration). Subject: the corr lane's heal of F-LSR-1 (n,
the R0_14 **total** LoC cell stale against the pin-asserted live
`dir_loc` recount) plus the same-class sweep the lane disclosed --
every stale `N,NNN` cluster cell re-derived, the `vm/` row adjoined,
composition splits and member/delta cells healed with
`<!-- Re-aim (corr-w25-lsr-doccell): old -> new -->` provenance.
Reviewed at merged tip `ec562162ad296821273cad9afbb1856660371f34` (=
this lane's base). Subject review doc:
`docs/tracku/reviews/w25-fix-loader-spawn.md`; corr doc
`docs/tracku/CORR_W25_LSR_DOCCELL.md`. Review pin
`r_rev_corr_lsr_doccell`; sidecar
`kernel/logs/solo-integration/rev-corr-lsr-doccell.cmd.txt`;
evidence `kernel/logs/rev-corr-lsr-doccell/`.

## VERDICT: SOUND -- 0c/0M/0m/1n

The merge is a real two-parent merge whose P->M kernel/src delta is
EMPTY: the merged production tree is the integration parent's
verbatim, so zero integrator-authored kernel/src grafts. The
lane->merge kernel/src delta is exactly one file,
`kernel/src/cap/space.rs` -- the already-merged F-CLR-REV heal
grafted in from the first parent. The junction unions are
byte-honest (.gitignore / TRACK-U / lib.rs drop zero content lines),
the ledger's only removals are the nine disclosed finding-row
re-resolutions, and the R0_14 doc's only minus lines are the two
disclosed fused cells (cap/ 19,854 -> 19,920; **total** 173,581 ->
173,647 -- the +66 space.rs leg debt the merge message declares).
Every healed literal re-derives REAL at the merge sha: all fifteen
section-3 cluster cells + top-level equal live recounts measured
via `git show` at `6845d383f`, and the table sums to 173,647 ==
live `dir_loc`. All three defect pins (lsrev1 / ldrrev1 / w5sn_rev1)
replay green on real literals at the merge. Merge-time census
re-measures exact (rows 1,222 / decls 1,436 / sites 1,442 / loc
173,647; u31's newline-only recipe 173,646 with the disclosed
annotation). The merge->tip kernel/src window is fully attributable
to the disclosed heals of PRs #809/#810/#813/#815/#816/#817.

One new finding minted: **F-LSR-REV-1** (n) -- the tip-state red of
`defect_n_w5sn_rev1_r014_cluster_census`. The defect is a FORM
regression, not a truth regression: the post-merge sanctioned
integrator re-aims that kept the doc cells live-true re-wrote the
`cap/` and `syscall/` cells comment-first (`95dfc054d` PR #809:
syscall/ 12,343 -> 12,400; `8f4e9c906` PR #816: cap/ 19,920 ->
20,639), and the w5sn pin's strict positional parse
(`row.split('|').nth(3)`) now panics `InvalidDigit`. The bare-cell
contract this merge established for the four positionally-parsed
cells survives on loader/ + component/ only. Not introduced by this
merge -- ledgered OPEN, `corr lane pending`.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`6845d383f` is a two-parent merge: first parent `49c272388` (the
integration tip, carrying the corr-cap-lifecycle merge PR #807),
second `6b875c10` (the corr lane tip). The merge-base resolves to
`d298fd295` = the lane's documented fork point. The production
shape is the cleanest this lane has seen:

- `git diff --name-only 49c272388 6845d383f -- kernel/src` is EMPTY
  -- merged `kernel/src` is byte-for-byte the first parent's tree.
  Zero integrator-authored production grafts of any kind.
- `git diff --name-only 6b875c10 6845d383f -- kernel/src` is
  exactly `kernel/src/cap/space.rs` -- the F-CLR-REV heal that P
  already carried, grafted in by the union (disclosed in the
  merge's own +66 cell note).
- The full lane->merge delta is 56 files, all records surfaces:
  junctions (.gitignore / TRACK-U-NATIVE-USERLAND.md / lib.rs),
  docs (R0_14 fused cells, AUDIT_FINDINGS union, three int-side
  REV docs + the corr doc lineage), int-side + lane evidence under
  `kernel/logs/`, and fifteen pin files carrying the disclosed
  re-aim classes (live-census literals, OPEN->MERGED wants,
  tail-window widens, F-IT filter disambiguation, END asserts'
  successor_admits shapes, rustfmt reflows).
- Lane-authored surfaces the integrator did not disclose editing
  are byte-identical lane->merge: `CORR_W25_LSR_DOCCELL.md`, the
  subject review `w25-fix-loader-spawn.md`, the corr evidence dir
  and sidecar.

### 2. Union byte-honesty -- CLEAN

Minus-line audit of the merge diff (lane tip -> merge):

- `.gitignore`, `TRACK-U-NATIVE-USERLAND.md`, `lib.rs`: ZERO
  content lines dropped -- pure unions.
- `docs/tracku/AUDIT_FINDINGS.md`: exactly nine `-| F-` removals,
  each re-resolved in the merged ledger: F-LSR-1 (this merge's
  flip to MERGED, assignee corr-w25-lsr-doccell), F-CLR-REV-1..3
  (P-side MERGED stamps superseding the lane's stale copies),
  F-IT-1..4 + F-ISWR-2 (stale-dup OPEN rows superseded by their
  MERGED twins). Every one of the nine survives at the merge
  stamped MERGED.
- `docs/ring0/R0_14_TCB_STATEMENT.md`: exactly two minus lines --
  the `cap/` row and the `**total**` row, the two fused cells the
  merge message discloses (+66 F-CLR-REV space.rs legs).
- Pin files: removals confined to the disclosed re-aim classes
  (stale census literals, OPEN->MERGED wants-table stamps,
  tail-window widens, the F-IT row filter, successor_admits END
  shapes, rustfmt reflows). No pin body's defect asserts were
  touched.

### 3. Healed literals -- REAL (all cells live-true at merge)

Every section-3 cluster cell re-measured at `6845d383f` via
`git show` against the merge tree's own file set (wc_loc recipe:
newline count + 1 for an unterminated tail):

| row | files | doc cell | live recount @merge |
|-----|-------|----------|---------------------|
| `arch/` | 25 | 21,617 | 21,617 |
| `mm/` | 10 | 8,193 | 8,193 |
| `syscall/` | 5 | 12,343 | 12,343 |
| `iommu/` | 14 | 9,326 | 9,326 |
| `sched/` | 8 | 8,930 | 8,930 |
| `loader/` | 4 | 1,190 | 1,190 |
| `acpi/` | 9 | 3,154 | 3,154 |
| `cap/` | 8 | 19,920 | 19,920 |
| `virtio/` | 35 | 15,354 | 15,354 |
| `pci/` | 5 | 1,342 | 1,342 |
| `ipc/` | 5 | 2,440 | 2,440 |
| `platform/` | 55 | 42,794 | 42,794 |
| `component/` | 58 | 18,495 | 18,495 |
| `vm/` | 1 | 363 | 363 (`vm/guest_apic_runtime.rs`) |
| top-level | 8 | 8,186 | 8,186 |
| **total** | **250** | **173,647** | **173,647** |

The table sums honestly: 173,647 == the merge-time `dir_loc`
re-measure, byte-exact. The `vm/` row adjoin is real
(`kernel/src/vm/guest_apic_runtime.rs`, 363 LoC, unchanged since
the merge-base). The disclosed +66 fusion reads in the diff:
lane-tip cap/ 19,854 -> merge 19,920 and lane-tip total 173,581 ->
merge 173,647, both carrying the disclosed integrator Re-aim
provenance comments. The four positionally-parsed cells
(loader/component/cap/syscall) are bare numerics at the merge --
the contract the corr lane restored for the downstream `loc_cell`
parsers.

### 4. Defect flips -- REAL at merge; tip-state regression filed separately

Replaying each defect pin's own assert logic against the merge
tree (never trusting the merge message's "flip green" claim):

- `defect_n_lsrev1_r014_total_cell_stale`: the total row at merge
  carries `**173,647**` == live `dir_loc` at merge -- GREEN.
- `defect_n_ldrrev1_r014_cluster_cells_stale`: loader/ 1,190 and
  component/ 18,495 parse strict and equal live recounts -- GREEN.
- `defect_n_w5sn_rev1_r014_cluster_census`: cap/ 19,920 and
  syscall/ 12,343 parse strict and equal live recounts -- GREEN.

The merge message's healed-pin claim ("flip green via real
literals") held at the merge commit. At the review tip
`ec562162a`: lsrev1 and ldrrev1 remain green (their cells are
either needle-tolerant or still bare); w5sn is red -- filed as
F-LSR-REV-1 (form regression, post-merge collateral, not this
merge's defect).

### 5. Census at merge -- EXACT

Re-measured at `6845d383f` (git show / git grep, never carried):

- TRACK-U `| ` rows: **1,222** (merge message: "rows 1222")
- `pub mod ` decls in lib.rs: **1,436** (merge message: "decls 1436")
- `fn defect_` sites across `kernel/tests/r01a-host/src`: **1,442**
- `kernel/src` `dir_loc` (.rs-only, lossy-decode + unterminated
  edge): **173,647** (merge message: "dir_loc 173_647")
- u31 recipe tuple at merge: `(250, 173_646, ...)` with the
  disclosed "counts newline bytes only" annotation -- the recipe
  differs from wc_loc by exactly the unterminated `test.rs` tail.

### 6. Merge->tip kernel/src window -- FULLY DISCLOSED

Twelve files, every one attributable to a named post-merge heal:

- PR #809 `95dfc054d` corr-w25-ipc-pairing:
  `arch/x86_64/syscall.rs`, `sched/tcb.rs`, `syscall/mod.rs`,
  `sched/mod.rs`
- PR #810 `a4e1f78b8` corr-w25-ipc-doors: `ipc/endpoint.rs`,
  `ipc/notification.rs`, `sched/scheduler.rs`
- PR #813 `48e7b79ac` corr-w25-pmm-freedoc: `mm/pmm.rs` (doc lines)
- PR #815 `aa2e667dc` corr-w25-vcpu-pending-relatch: `vm.rs`
- PR #816 `8f4e9c906` corr-w25-space-doors: `cap/space.rs`
- PR #817 `b61fea65e` corr-w25-vmx-rip-order:
  `arch/x86_64/vmx.rs`, `arch/x86_64/vmxrun.rs`

## New-defect sweep

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-LSR-REV-1 | n | `defect_n_w5sn_rev1_r014_cluster_census` red at tip: the positional `loc_cell` (`row.split('|').nth(3)` -> u64) panics `InvalidDigit` on `cap/` (and `syscall/` would follow) because the post-merge sanctioned integrator re-aims that kept both cells live-true re-wrote them comment-first (`95dfc054d` PR #809 syscall/ 12,343 -> 12,400; `8f4e9c906` PR #816 cap/ 19,920 -> 20,639). At the merge all four positionally-parsed cells were bare and the pin was green on real literals; the bare-cell contract this merge established is intact on loader/ + component/ only. Doc values are live-true at tip -- the defect is form-vs-parser. | `docs/ring0/R0_14_TCB_STATEMENT.md` `cap/` + `syscall/` rows (section-3 table); pin `kernel/tests/r01a-host/src/r_rev_w5_sharedframe_nested.rs` | corr lane pending | OPEN |

Healed-state contract asserted by the expected-red pin
`defect_n_lsrrev1_r014_positional_cells_regressed`: all four
positionally-parsed cells parse strict (bare) and equal the live
recount -- restored either by re-baring the cells to the merge-time
form (provenance comment moved after the number) or by an
equivalent contract restore; a corr lane may instead re-aim the
w5sn parser and this pin's strict extraction with it.

## Coverage / limitations

- **In scope and re-derived**: merge shape + confinement (two-parent,
  merge-base, P->M kernel/src empty, L->M kernel/src == space.rs
  only, 56-file delta all records), junction/ledger/doc union
  minus-lines, every section-3 cluster cell + top-level + total at
  merge, the vm/ row adjoin, all three defect pins' flip truth at
  merge AND their tip state, merge-time census literals, the
  merge->tip kernel/src attribution, the +66 disclosed fusion.
- **Verified independently**: no claim was taken from the corr
  lane's own pin text, corr doc, or the merge message; every
  literal was re-measured from `git show` at the merge sha or from
  the live tree.
- **Not re-verified**: the corr lane's *sweep* completeness claim
  beyond the section-3 table (the re-derived section-3.1/4.1/4.2
  cells were sanity-checked via the corr pin's own 7/7 green at
  tip, not re-counted line-by-line); the R0_14 doc's unsafe/asm
  cells beyond the totals' consistency; the 15 re-aimed pin files'
  internals beyond their disclosed minus-line classes.
- **Honest negatives**: the merge did NOT introduce the w5sn red
  (green at merge; post-merge collateral). The junction unions,
  ledger dedup, END asserts and tail-window widens are all in the
  merge message's own disclosure -- nothing undisclosed was found.
- The tip moved during review only by merging lanes disclosed in
  the merge->tip window table; the review tip is pinned at
  `ec562162a` = this lane's base.

## Corrective addendum (corr-w25-lsr-rev1)

Corrective leg at `wave1/integration` tip `038c3c489` closing the
one OPEN finding. Heal shape: the doc fix (preferred by the
finding's own disposition) -- the four positionally-parsed LoC
cells restored to bare `N` so the number leads its own
`row.split('|').nth(3)` cell and provenance rides a LATER cell;
the contract is now documented in the section-3 preface so future
integrator re-aims keep it. The frozen pins' asserts were never
edited -- both defect pins flip green via the real literals.

| id | status | closure |
|----|--------|---------|
| F-LSR-REV-1 | CLOSED | `cap/` LoC cell re-bared `<!-- Re-aim (merge-corr-w25-space-doors): 19,920 -> 20,639 (+719 ...) --> 20,639` -> `20,639` (provenance relocated to the unsafe cell; the displaced strings survive exactly once each); `syscall/` LoC cell re-bared `<!-- Re-aim (merge-corr-w25-ipc-pairing): 12,343 -> 12,400 (+57 ...) --> 12,400` -> `12,400` (provenance relocated to the composition cell); `loader/` + `component/` already bare (honest negatives, verbatim). All four cells strict-parse `nth(3)` -> u64 and equal the live `dir_loc` recount (loader/ 1,190; component/ 18,495; cap/ 20,639; syscall/ 12,400). `defect_n_w5sn_rev1_r014_cluster_census` + `defect_n_lsrrev1_r014_positional_cells_regressed` green at lane head. Contract note `Positional-cell contract (corr-w25-lsr-rev1, F-LSR-REV-1)` added to the section-3 preface. Corr doc `docs/tracku/CORR_W25_LSR_REV1.md`; pin `r_corr_w25_lsr_rev1`. |

The frozen findings table, verdict, coverage and every byte above
this heading are verbatim -- this addendum is append-only.
