# REV_CORR_IO_AMD -- hostile re-verification of corr-w25-io-amd (PR #836)

Lane: `rev-corr-io-amd` (record-only). Reviewed merge
`b24960be1e90465734a494d905cf1b13fdb92394` onto `wave1-integration`
(parents `284215d31a55ea7090b9567ab5dc74281de64adc` integration-side =
the corr-w25-io-irte merge PR #835, `f26632c97f678c313e10b92969fc7c3c067b47bc`
corr lane tip; merge-base `3a11400e50c3f230cb0fd0c81769eb7773034727` =
the corr-w25-ld2-bootinfo merge PR #834), plus the integrator's own
follow-up `2b56835573d531e227e45db82c261330f573e024`
("Integrator follow-up for merge-corr-w25-io-amd"). Subject: the corr
lane's heal of F-IO-4 (m, AMD-Vi `map_domain_range`/`page_table_leaf`
kept no mint journal -- an unhealed F-DMA-5 twin) and F-IO-5 (n,
`revoke_domain_mappings` reported an empty-mappings domain as
`DomainNotFound`). The integrator's disclosed heals on that merge:
F-IO-4/5 ledger flips -> MERGED; census fused-tip re-aims (rows
1_250, decls 1_464, sites 1_569, dir_loc 175_070, iommu/ 9_454);
R0_14 fused cells (IOMMU 9_384->9_454 + volatile 16->18; total
175,000->175,070 + unsafe 832->834); lane pin re-aims; union dedupe.
The merge's own union also produced a records defect the integrator
caught via pins and repaired in `2b5683557` (TRACK-U row dedupe
regression 1_249 -> 1_119 -> 1_250; R0_14 IOMMU/total dup rows) and
one it did not (committed diff3 marker block in `.gitignore`,
F-IOAMD-REV-1). Reviewed at merged tip
`518bbb28e76019568d74edc9d7b8cde8e99a052c` (= this lane's base; the
window carries one more merge, corr-w25-sched-switch-reap PR #837).
Corr doc `docs/tracku/CORR_W25_IO_AMD.md`; audit doc
`docs/tracku/AUDIT_IOMMU.md` (F-IO-1..5 + corrective addendum);
review pin `r_rev_corr_io_amd`; sidecar
`kernel/logs/solo-integration/rev-corr-io-amd.cmd.txt`; evidence
`kernel/logs/rev-corr-io-amd/`.

## VERDICT: SOUND -- 0c/0M/0m/2n

The claimed heals re-derive clean and byte-verbatim at the merge and
at the merged tip: F-IO-4's `record.parent_slot = entry_ptr as usize`
stamp sits inside `page_table_leaf`'s post-`write_volatile` window
(amd_vi.rs:289-301), `journal_start = manager.table_pages.len()` sits
ahead of the mint loop (:385), and the failure arm rewinds the
attempt's stamped all-zero intermediates deepest-first
(`while index > journal_start`, `parent_slot == 0` skip, the
512-slot all-zero scan, `write_volatile(record.parent_slot, 0)`
detach, `free_table_page(record.phys)`, `flush_domain` after;
:420-447), with residue serial-logged -- mirroring the healed Intel
twin (`intel_vtd.rs:744-758,856-931`) literal-for-literal. F-IO-5's
`snapshot.is_empty()` arm returns `Ok(0)` while the
`self.domain(domain)?` probe still surfaces `DomainNotFound` for a
genuinely absent domain (mod.rs:2015-2021). Both heal blobs are
byte-identical P2 == M == tip; the merge->tip kernel/src delta is
exactly `kernel/src/sched/scheduler.rs` (PR #837's disclosed heal
set). The merge is a real two-parent merge; the lane's kernel/src
delta vs merge-base is exactly `{amd_vi.rs, mod.rs}` (+65/-0,
+8/-3), the P1->M kernel/src delta is the same two files (the heal
arrives through the lane side), and the P2->M kernel/src delta is
exactly the int-side io-irte heal set `{intel_vtd.rs, mod.rs}` whose
union kept the healed mod.rs shape -- zero `let _ =` discards on the
unprogram family, both `if let Err(err)` arms present at merge.
defect_io1..5 all GREEN via real literals at tip; defect_io4/5's
needles verify on the merged blob itself. Census re-measured exact
AT the merge: decls 1_464, sites 1_569, kernel/src dir_loc 175,070
(per-file wc_loc; \n-only 175,069), R0_14 fused cells 9,454 /
175,070; TRACK-U rows 1_119 at merge (the dedupe regression -- the
only disclosed deviation, self-caught and byte-repaired by the
follow-up to 1_250). Two (n) findings minted on the merged records:

- F-IOAMD-REV-1 (n): the merge committed a raw diff3 conflict block
  into `.gitignore` :3795-3820 (`<<<<<<< HEAD` /
  `||||||| 3a11400e5` / `=======` / `>>>>>>> origin/corr/w25-io-amd`)
  -- the union kept both lanes' negation blocks inside the brackets
  (all eight `!kernel/logs/...` lines live; the four bracket lines
  dead ignore-patterns), but the markers themselves shipped in the
  merge tree and survived the integrator's own dedupe follow-up
  `2b5683557` (still present there). Healed by merge `518bbb28e`'s
  union (its message discloses ".gitignore markers" in the dedupe
  pass); at the review tip `.gitignore` carries zero marker lines
  and both negation blocks intact. Minted already-healed: the
  defect pin re-derives the correct state green and the ledger row
  records the healing merge.
- F-IOAMD-REV-2 (n): the merge's integrator re-aim wave missed
  `r_u31.rs` -- the tuple loc cell reads `174_999` (the io-irte
  merge's re-aim) while the live newline-byte recipe measured
  175,069 at the merge (the io-amd heal itself moved kernel/src
  +70: amd_vi +65 nl, mod.rs +5 nl). Second miss in the re-aim
  chain after F-U31-REV-1. Still stale at the review tip:
  `174_999` vs live 175,163 (sched-switch-reap's +94 went unaimed
  too). Armed defect pin; OPEN.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`b24960be1` is a two-parent merge: first parent `284215d31` (the
corr-w25-io-irte merge, PR #835) and second `f26632c97` (the corr
lane tip, = records `83ff9425e` + freeze commit). The merge-base is
`3a11400e5` (the corr-w25-ld2-bootinfo merge, PR #834) -- the
integration tip the lane branched off. Lane kernel/src delta vs
merge-base is exactly `{amd_vi.rs, mod.rs}` (+65/-0, +8/-3); the
P1->M kernel/src delta is the same two files; the P2->M kernel/src
delta is `{intel_vtd.rs, mod.rs}` (io-irte heals carried by the
union; mod.rs lands BOTH heal sets -- verified: the `Ok(0)` arm and
both `if let Err(err)` residue sites coexist at merge, zero
`let _ = intel_vtd::unprogram_device_irte` discards). Every other
P2->M delta (41 files total) is a records/junction surface -- docs,
kernel/tests pins, kernel/logs evidence, TRACK-U, lib.rs,
.gitignore, AUDIT_FINDINGS, R0_14. The merge->tip kernel/src delta
is exactly `kernel/src/sched/scheduler.rs` (PR #837).

### 2. F-IO-4 heal lands real -- CLEAN

Re-derived on the merged blob AND the tip blob (byte-identical):
`page_table_leaf` writes `record.parent_slot = entry_ptr as usize`
on the `table_pages.iter_mut().find(|page| page.phys == next)`
record AFTER `write_volatile(entry_ptr, encoded)` (amd_vi.rs
:289-301); `map_domain_range` snapshots
`let journal_start = manager.table_pages.len();` before
`for page in 0..pages` (:385); the failure arm first runs the
prefix `unmap_domain_range` (the F-IOMMU-1-1 ordering), then
`while index > journal_start` rewinds: `record.parent_slot == 0`
skips, the 512-slot all-zero scan runs, `write_volatile(
record.parent_slot as *mut u64, 0)` detaches the stamped leaf,
`free_table_page(record.phys)` frees it, `flush_domain` runs after
the loop; residue is serial-logged. Ordering re-verified against
the healed Intel twin (`intel_vtd.rs` carries the same
stamp/journal/rewind literals at :744-758,856-931). Numstat: the
delta adds the journal machinery without touching unrelated legs
(amd_vi +65/-0).

### 3. F-IO-5 heal lands real -- CLEAN

`revoke_domain_mappings` on the merged blob AND tip (byte-identical):
the `self.domain(domain)?` probe precedes the snapshot (absent
domain still errors `DomainNotFound`), then
`if snapshot.is_empty() { ... return Ok(0); }` reports a real
drained domain truthfully (mod.rs:2015-2021). The defect_io5 pin's
armed literal (`!a.contains("DomainNotFound")` inside the arm)
re-derives green.

### 4. defect pins via real literals -- CLEAN (defect_io1..5 green)

`r_audit_iommu` at tip: defect_io1/2/3 (io-irte heals) green,
defect_io4/5 green via the real healed literals, plus the expected
ambient reds enumerated below. `r_audit_sched` at tip:
defect_sched10 (`cpu == my_cpu` in the Running arm,
`remote_suspend_kick` recorded, post-hold `send_preemption_ipi`)
and defect_sched11 (`IN_IRQ_SWITCH` wraps both hardirq-reachable
`execute_switch` callsites; `DEFERRED_REAP` latched in the sweep
window) GREEN via real literals -- sched12..17 stand armed red
(OPEN, `pending`), by design for their corrective lanes.
F-IO-1..5 ledger rows at merge and tip:
`| F-IO-1..3 | ... | corr-w25-io-irte | MERGED |`,
`| F-IO-4 |` / `| F-IO-5 |` `| corr-w25-io-amd | MERGED |` --
verified verbatim at both revs.

### 5. Union byte-honesty -- CLEAN with one disclosed regression + one finding

Junctions: `.gitignore` and `lib.rs` drop ZERO content lines in
both directions (P1->M and P2->M; the .gitignore PLUS side carries
the marker block -- a graft recorded as F-IOAMD-REV-1, not a
content drop). TRACK-U is the disclosed regression: the merge's
union dedupe dropped 132 `| ` rows (1_249 -> 1_119 at merge); the
integrator's pins caught it and follow-up `2b5683557` restored
every row -- P1->follow-up TRACK-U is byte-exact except the lane's
one END row (0 content minus lines; rows 1_250). R0_14: the merge
carried a duplicated `**IOMMU**` row and integrator-tagged
fragments; the follow-up deduped (IOMMU row 9,384 -> 9,454 +
volatile 16 -> 18; total 175,000 -> 175,070 + unsafe 832 -> 834).
The ledger's only removals (both directions) are `| F-` rows each
re-appearing in a `+` re-stamp (F-IO-1..5 MERGED flips plus the
stale-twin re-resolutions). All ~20 pin files' P1->M minus-lines
are the disclosed re-aim classes (census literals, OPEN->MERGED
seat re-stamps, Re-aim comments, doc-cell needles); the largest
are r34_6 (14) and r_audit_iommu + r_corr_w25_io_amd (9 each).
`r_audit_iommu.rs` itself is byte-identical P1->M (frozen review
pin untouched). `AUDIT_IOMMU.md` P1->M is addendum-only (0 minus
lines; the `## Corrective addendum (corr-w25-io-amd)` CLOSED table
for F-IO-4/5).

### 6. Census honest -- CLEAN at merge (one stale-cell finding)

Re-measured AT `b24960be1`: lib.rs `pub mod ` decls 1_464; defect
sites (`fn defect_` under kernel/tests/r01a-host/src) 1_569;
kernel/src dir_loc 175,070 under the per-file wc_loc convention
(\n-only 175,069 -- the u31 tuple recipe); R0_14 fused cells
`**9,454**` / `**175,070**` present at the follow-up. The single
dishonest cell: `r_u31`'s tuple loc read `174_999` -- stale by +70
at merge, F-IOAMD-REV-2. Merge->tip fused-tip values (PR #837):
rows 1_251, decls 1_465, sites 1_569, dir_loc 175,163 (\n-only
175,163; zero unterminated .rs files), sched/ 9,136, unsafe 835.

### 7. Lane pin re-aims -- CLEAN

The corr pin's 9 P1->M minus lines are exactly the disclosed
re-aim classes: census literals 1_249->1_250 / 1_463->1_464 /
175_012->175_070, doc cells `**175,012**`->`**175,070**`,
9_396->9_454, and the OPEN->MERGED seat re-stamps; the follow-up
widened the re-aim fragment scan scoped. `r_audit_iommu`'s frozen
verbatim-at-pin amd legs were NOT re-aimed to healed (the pin
stands verbatim -- its amd legs now read pin-time-wrong by design;
ambient red, below).

### 8. Marker scan -- one finding (F-IOAMD-REV-1)

Line-start scan `^(<<<<<<< | ||||||| | ======= | >>>>>>> )` over
every P1->M and P2->M touched file at merge: the ONLY carrier is
`.gitignore` :3795-3820 -- a raw diff3 conflict block keeping the
io-irte negation block on the HEAD side and the io-amd block on
the theirs side, all eight `!kernel/logs/...` negations live
inside the brackets. Present at `2b5683557` (the dedupe follow-up
missed it), absent at `518bbb28e` (the next merge's union
resolved the file and dropped the brackets; its message discloses
".gitignore markers"). Whole-tree scan at merge: the only other
carriers are the ambient `docs/tracku/reviews/w25-fchmodat2.md`
(blob byte-identical merge-base -> merge -> tip; pre-existing
damage, untouched) and `kernel/logs/` carrier-log text
(pre-existing log bytes, not conflicted files). No new markers in
the merge->tip window beyond the ambient set.

### 9. Union deduplication -- DISCLOSED regression, byte-repaired

Re-derived: TRACK-U `| ` rows 1_249 (P1) -> 1_119 (merge) -> 1_250
(follow-up) -> 1_251 (tip, +sched row). The 132-row removal was a
real defect of the merge's union; it is DISCLOSED in both merge
messages and repaired byte-exactly (P1->follow-up net +1 lane row,
zero content minus). Not minted as a finding -- it is the
integrator's own disclosed, already-healed regression.

### 10. New-defect sweep over the heal machinery -- CLEAN

The amd_vi/mod heal introduces no residue: zero `let _ =`
discards on the unprogram/journal family; the rewind arm's every
leg orders correctly (skip unstamped -> scan all-zero -> detach
-> free -> flush); `journal_start` is a length snapshot, not an
index into a mutated vec -- the `table_pages` vector only appends
during mint, so `while index > journal_start` bounds exactly the
attempt's pages. io-irte heals coexist unharmed at merge
(QI-gate order in `enable_unit_ir`, `if let Err(err)` residue
sites :2648/:2840, zero discards). sched heal landed after the
merge under review (PR #837) -- outside this window's heal scope,
verified only for defect_sched status.

## Collateral reds at the tip

Suite tails at `518bbb28e` (full logs under
`kernel/logs/rev-corr-io-amd/`):

- `r_audit_iommu`: 11/14 pass; 3 expected ambient reds, all
  frozen-literal drift classes minted by the heal merges, not
  defects of this merge -- `defective_sites_verbatim_at_pin`
  (pin-time amd legs want `!parent_slot`/`!journal_start`;
  the pin stands verbatim by design), `lexical_spine_recount`
  (9,384 vs live 9,454 -- heal grew iommu/ +70), and
  `census_re_derived_at_pin_point` (TRACK-U 1_249 vs live 1_251).
- `r_corr_w25_io_amd`: 7/9 pass; 2 ambient census reds --
  `live_census_cells` (TRACK-U 1_250 vs live 1_251; +1 sched row
  minted after its frozen fused-tip cells) and `corr_r0_14_cells`
  (`**175,070**` vs live total cell drift under #837).
- `r_audit_sched` + `r_audit_sched_smp_timer`: armed-red
  defect_sched12..17 (OPEN, pending -- by design), frozen
  census/spine/R0_14 drift, and `findings_rows_present`
  (F-SCHED-10/11 rows now MERGED vs the pin's `OPEN` want --
  the seat-relax the integrator wave applies post-merge; the
  audit pin was not re-aimed, a #837-side re-aim residue).
- Ambient marker carriers at tip (pre-existing, untouched):
  `docs/tracku/reviews/w25-fchmodat2.md` :152-158 and
  `kernel/logs/` carrier-log text.

## Findings

| id | sev | finding | site | status |
| --- | --- | --- | --- | --- |
| F-IOAMD-REV-1 | n | Merge `b24960be1` committed a raw diff3 conflict block into `.gitignore` :3795-3820 (`<<<<<<< HEAD` / `\|\|\|\|\|\|\| 3a11400e5` / `=======` / `>>>>>>> origin/corr/w25-io-amd`); both lanes' `.gitignore` negation sets stayed live inside the brackets but the four marker lines shipped as dead patterns. The integrator's dedupe follow-up `2b5683557` repaired TRACK-U and R0_14 but missed this one. | .gitignore | MERGED (healed by `518bbb28e`'s union, which discloses ".gitignore markers") |
| F-IOAMD-REV-2 | n | The merge's integrator re-aim wave skipped `r_u31.rs`: tuple loc cell `174_999` (io-irte's re-aim) vs live newline-byte recipe 175,069 at merge (+70 io-amd legs), still stale at tip vs live 175,163 (+94 sched legs also unaimed). Second chain miss after F-U31-REV-1. | kernel/tests/r01a-host/src/r_u31.rs | OPEN, fix lane pending |

## Honest negatives / residuals

- The union TRACK-U/R0_14 dedupe regression was real inside the
  merge but is the integrator's own disclosed, already-healed
  defect (caught by pins, byte-repaired in `2b5683557`) --
  recorded as an honest negative, not a finding.
- The io-irte heal blobs (`intel_vtd.rs`) reach the merge through
  the union, not the lane -- verified byte-verbatim and asserted
  only as union-carried content.
- `r_u31`'s files/unsafe/asm cells (250/836/171) re-derived
  live-true at the merge -- only the loc cell went stale.
- F-IO-4 residue logging is best-effort by design (serial prints
  on the failure arm); the finding is closed on mechanism, not
  log text.
- `defective_sites_verbatim_at_pin`'s amd legs assert pin-time
  defective literals and will read red forever post-heal --
  verbatim-frozen evidence, not a defect.

Review pin `kernel/tests/r01a-host/src/r_rev_corr_io_amd.rs`
(16 tests: identity + window, heal verbatim, healed-literal
re-derivation, union junctions, census-at-merge, pin flips +
sched status, marker scan, dedupe receipt, 2 defect_n_* pins,
ambient reds, live census, records-only window, bookkeeping +
US-ASCII, abi-freeze observed, surfaces). Evidence:
`kernel/logs/rev-corr-io-amd/`; sidecar
`kernel/logs/solo-integration/rev-corr-io-amd.cmd.txt`.
