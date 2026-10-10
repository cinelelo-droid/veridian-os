# CORR-W25-IO-AMD -- corrective leg closing F-IO-4 + F-IO-5

Lane `corr-w25-io-amd` at `wave1-integration` tip `3a11400e5`
(already carrying the `w25-audit-iommu` merge) healing the
`m` + `n` OPEN findings assigned to this lane of the record-only
deep static audit of `kernel/src/iommu/` -- report
`docs/tracku/AUDIT_IOMMU.md`, verdict 0c/0M/3m/2n. REAL heal:
production-code changes in `kernel/src/iommu/amd_vi.rs` +
`kernel/src/iommu/mod.rs`; the armed review defect pins
`r_audit_iommu::defect_io4_amd_map_unwind_no_journal` /
`defect_io5_revoke_empty_reports_absent` flip green via real
literals -- their asserts were never edited. F-IO-1/2/3 (the
Intel-side `m`/`n` findings) stay `fix lane pending` for the
sibling corrective lane and their defect pins stay armed red.

## F-IO-4 (m) -- AMD-Vi map path mint journal

The AMD-Vi map path kept no mint journal (the F-DMA-5 twin left
unhealed): `page_table_leaf` minted intermediate table pages via
`allocate_table_page` but never stamped `parent_slot` into the
`PreparedTablePage` record, and `map_domain_range`'s failure arm
tore down the installed leaf prefix yet never rewound the minted
tables -- every aborted map stranded owned-empty table pages
against the 32-record `table_pages` ceiling and the PMM.

### Heal

The Intel twin's journal shape (intel_vtd.rs:744-758 stamping,
:856-931 rewind) is ported verbatim into `amd_vi.rs`:

* `page_table_leaf` (:289-301) stamps
  `record.parent_slot = entry_ptr as usize` into the freshly
  minted page's `PreparedTablePage` record immediately after the
  `write_volatile` that links it into its parent -- the
  `table_pages` suffix above a caller's snapshot IS the mint
  journal; an unstamped record degrades to the pre-lane shape
  (the page leaks, nothing worse).
* `map_domain_range` (:385) snapshots
  `journal_start = manager.table_pages.len()` before the page
  loop. The failure arm keeps the F-IOMMU-1-1 prefix teardown
  through `unmap_domain_range`, then rewinds the attempt's
  minted intermediates deepest-first (:420-447): each stamped
  record whose page scans all-zero detaches from its parent
  slot and returns to the PMM through `free_table_page`; a
  non-empty table (a sibling branch survives) stays, and so do
  its ancestors -- reverse journal order frees children strictly
  before the parents that reference them. Records minted before
  `journal_start` belong to earlier, successful attempts and
  are never touched. Residue (a refused `free_table_page`) is
  serial-logged and the PRIMARY error still propagates.

No owned-empty table page can strand after an aborted map; the
ceiling charge stays honest.

## F-IO-5 (n) -- revoke_domain_mappings empty-vs-absent

`revoke_domain_mappings` reported an empty-mappings domain as
`DomainNotFound` (kernel/src/iommu/mod.rs:1987-1989 pre-heal):
the `self.domain(domain)?` probe one statement above had already
proved the domain exists, so "nothing to revoke" collapsed into
the absence variant -- the public wrapper exposed the lie to any
caller distinguishing gone vs drained.

### Heal

The `snapshot.is_empty()` arm (mod.rs:1987-1994) returns
`Ok(0)` -- a truthful empty drain: the domain exists, zero
ranges were revoked, and only a genuinely absent domain still
surfaces `DomainNotFound` through the same probe one line
earlier. Callers read the distinction honestly: the held
drain's `has_mappings` gate never reaches the arm, and
`virtio::handoff::revoke_device` logs `ranges=0` instead of the
false `OrderingViolation`.

## Defect-pin flips (real literals, never edited asserts)

* `r_audit_iommu::defect_io4_amd_map_unwind_no_journal` --
  baseline red (no `parent_slot` inside the `page_table_leaf`
  window, no `journal_start` inside the `map_domain_range`
  window); post-heal GREEN: both needles present via the real
  journal.
* `r_audit_iommu::defect_io5_revoke_empty_reports_absent` --
  baseline red (`DomainNotFound` inside the `snapshot.is_empty()`
  arm); post-heal GREEN: the arm returns `Ok(0)`, no absence
  variant inside its window.
* `r_audit_iommu::defective_sites_verbatim_at_pin` -- flips red
  by design: it pins the defected state (`!parent_slot`,
  `!journal_start`, `DomainNotFound` in the arm). Integrator-owned
  expected-red re-aim class; the io1/2/3 legs inside it stay
  defected until the sibling lane heals them anyway.
* `r_audit_iommu::honest_negatives_hold` -- kept GREEN: every
  needle it verifies (`fn unwind_installed_range`,
  `unprogram_irte_under_lease`, `record.parent_slot = entry_ptr
  as usize` on the INTEL side, `encode_blocked_dte`,
  `AMD_DEVICE_TABLE_ENTRIES`, `(tail + 2 * 16) % PAGE_SIZE`, ...)
  is untouched by this heal.
* `defect_io1` / `defect_io2` / `defect_io3` -- stay armed red
  (sibling lane's seats).

## Ambient reds at the lane tip (not this lane's findings)

* `r_audit_iommu::lexical_spine_recount` -- the 14-file iommu
  spine grew (9,326 -> 9,396: amd_vi +65, mod.rs +5); the pinned
  census literal is the every-lane re-aim class the integrator
  fuses at merge.
* `r_audit_iommu::census_re_derived_at_pin_point` -- rows
  1_248 -> 1_249 / decls 1_462 -> 1_463 (+1/+1 own admits) and
  `dir_loc("kernel/src")` 174_942 -> 175_012 (+70 heal legs)
  re-aim its literal cells ambient-red; its `sites` arm stays
  green (this pin carries ZERO `fn defect_` text -- the census
  needle is assembled, no `defect_` pins minted on a corr lane).
* `r_audit_iommu::window_diff_is_records_only` and
  `lane_records_admitted` / `audit_doc_exists_and_pins_sha` /
  `findings_rows_present` -- stay green (the audit lane's frozen
  window and records are untouched; F-IO-4/F-IO-5 keep `| OPEN |`
  for the integrator flip).
* Sibling live-census pins across the suite (rows/decls/dir_loc
  literal cells) are red at base identically or made redder by
  the same class -- integrator-owned expected-reds, never this
  lane's findings.

## Bookkeeping

* Ledger `docs/tracku/AUDIT_FINDINGS.md` F-IO-4 / F-IO-5 rows:
  fix-lane `fix lane pending` -> `corr-w25-io-amd`, status stays
  `| OPEN |` (integrator flips to MERGED); the ledger delta is
  exactly those two lines.
* Review doc `docs/tracku/AUDIT_IOMMU.md`: append-only
  `## Corrective addendum (corr-w25-io-amd)` at file END,
  `| F-IO-4 | CLOSED |` + `| F-IO-5 | CLOSED |` rows; the
  `(reserved)` placeholder and the frozen findings stand
  verbatim.
* R0_14 `docs/ring0/R0_14_TCB_STATEMENT.md` live-binding cells:
  `**IOMMU**` 9,326 -> 9,396 (+70) and `amd_vi` volatile sites
  16 -> 18; `**total**` 174,942 -> 175,012 (+70) and unsafe
  832 -> 834 (+2 mint-rewind volatile legs); files 250 / asm
  171 carried -- each cell carrying `Re-aim (corr-w25-io-amd)`
  provenance newest-first.
* Pin module `kernel/tests/r01a-host/src/r_corr_w25_io_amd.rs`:
  healed-state re-derivations + frozen review-pin verbatim +
  window identity + records-declared-scope + LIVE census cells
  (rows 1,249 / decls 1,463 / sites 1,569+0 / dir_loc 175,012 /
  arch 21,661) + corr bookkeeping + US-ASCII; ZERO `fn defect_`
  occurrences (assembled needles), ZERO defect_* pins minted.
* TRACK-U +1 END row `| corr-w25-io-amd |`; lib.rs x3 (sorted
  MODS `r_corr_w25_inotify` < `r_corr_w25_io_amd` <
  `r_corr_w25_io_uring` + pair-adjacent ROWS after
  `| audit-iommu |` + END `pub mod` decl + lane comment);
  `.gitignore` negations
  `!kernel/logs/corr-w25-io-amd/**/*.{log,txt}` (+ unbraced
  twins) + `!kernel/logs/solo-integration/corr-io-amd.cmd.txt`.
* Evidence `kernel/logs/corr-w25-io-amd/` (own-pins + defect-flip
  + gate receipts) + sidecar
  `kernel/logs/solo-integration/corr-io-amd.cmd.txt`.

## Discipline kept

* ZERO edits to the review pin `r_audit_iommu.rs`, the review
  doc's frozen content (append-only addendum), and every frozen
  surface inside the lane window.
* ZERO `defect_*` pins minted -- the corr pin carries no
  `fn defect_` text (census needle assembled).
* `Re-aim (corr-w25-io-amd)` comments only on this lane's own
  live literals (R0_14 cells, pin census cells, lib.rs seats);
  none contain the literal `fn defect_`.
* `docs/tracku/reviews/w25-fchmodat2.md` untouched (ambient
  damage class).

## Gates

* `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib r_corr_w25_io_amd` -- green.
* `cargo test --lib r_audit_iommu` -- `defect_io4` + `defect_io5`
  GREEN via real literals; `defect_io1`/`io2`/`io3` stay armed red
  for the sibling lane.
* `cargo check -p veridian-kernel` -- clean (also clean under
  `--features iommu-program`, the heal's gated surface).
* `bash tools/check-abi-freeze.sh` -- PASS.
* `rustfmt --edition 2021` on the authored pin only.
* US-ASCII on every authored file; verbatim gate tails appended
  to `kernel/logs/solo-integration/corr-io-amd.cmd.txt`.
