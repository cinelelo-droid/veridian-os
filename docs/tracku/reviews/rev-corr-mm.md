# rev-corr-mm -- hostile records-only re-verification of merge `505584e2c` (PR #884 corr-w25-mm)

Lane: `rev/corr-mm` off `wave1-integration` tip `505584e2c` (the reviewed graft itself --
this lane's fork is the merge; zero later landings sit between). Records only: no
`kernel/src/**` byte touched.

**VERDICT: SOUND -- 0c/0M/0m/2n.**

## Merge identity (re-derived)

- Commit `505584e2c2c5e2beceb0bb47cbd64a98a6162db3`, two parents in declared order:
  `17eb2f7e7` (integration tip) + `e8f08ab62` (corr-w25-mm lane tip).
- Merge-base `6182be939` = the w25-audit-mm merge (PR #882) -- the corr lane's pinned
  fork, a proper ancestor of P1. Real three-way union, not a fast-forward or graft
  artifact.

## Heals byte-real -- F-MM-1..5 re-derived at merge blob AND live

- **F-MM-1** (mm/frame.rs): `n.checked_mul(PAGE_SIZE)` +
  `Some(v) if v <= 0x000F_FFFF_FFFF_FFFF => v` + panic + `start: PhysAddr::new(start),`;
  pre-heal `n * PAGE_SIZE` gone.
- **F-MM-2** (mm/address.rs): `match self.checked_to_virt() {` /
  `match self.checked_to_phys() {` + panics; `self.0 -/+ DIRECT_MAP_OFFSET` unchecked
  forms gone.
- **F-MM-3** (mm/tlb.rs): `-> Result<(), TlbShootdownError>` x2 signatures,
  `return Err(TlbShootdownError::UnsupportedCpu);`, call-site
  `REQUEST_STATE.store(ShootdownState::Faulted ...)` + `r01d_trace("TLB_FAULT"`;
  no bare `return;` in the send arm.
- **F-MM-4** (mm/tlb.rs `unquarantine_tlb_cpu`): 2x
  `if ONLINE_TLB_CPUS.load(Ordering::Acquire) & bit == 0 {` gates +
  `fetch_and(!bit)` clear + `fetch_or(bit)` re-arm + `return false;`; unguarded
  `fetch_and` -> `true` tail gone.
- **F-MM-5** (mm/address.rs): 2x `self.0.checked_add(PAGE_SIZE - 1)` +
  `self.0.checked_add(align - 1)` + three `Some(v) => ...` arms + panic; unchecked
  `+ ... - 1` adds gone.

All five `defect_mm*` pins in `r_audit_mm` flip green via REAL literals (pre-heal
needles absent file-wide, healed needles present). Host gate re-run on this clone:
`r_corr_w25_mm` 13/13 (8 own `#[test]` + 5 substring-matched `r_corr_w25_mmap_fault`),
`r_audit_mm` 14/14, `cargo check -p veridian-kernel --target x86_64-unknown-none`
exit 0, `tools/check-abi-freeze.sh` PASS at merge.

## Records audit

All corr-lane surfaces present non-empty: pin `r_corr_w25_mm.rs` (801 lines, 8 tests),
doc `CORR_W25_MM.md`, evidence `kernel/logs/corr-w25-mm/` (7 files), sidecar non-empty,
TRACK-U row byte-identical lane->merge pair-adjacent to the audit row, lib.rs x3
admits with Re-aim tag, .gitignore 5-line negation block, five `| corr-w25-mm | MERGED |`
ledger stamps inside `### w25-audit-mm findings`, audit-doc `## Corrective addendum
(corr-w25-mm)` append-only.

## Integrator re-aims honest

Census cells re-derived EXACT at merge and live: TRACK-U `^| ` rows 1_290,
`pub mod ` decls 1_504, defect-site census 1_702 (+3 vs rev-corr-cap2 from
`defect_n_c2rrev*`), `dir_loc kernel/src` 176_073 (pin wc_loc recipe: +1 for the
UTF-16 test.rs lacking trailing newline), `kernel/src/mm` 8_267. All re-aims tagged
`Re-aim (integrator, PR #884 merge)`; the corr lane's own carry
`Re-aim (corr-w25-mm)`. Lane->merge pin edits are exactly the disclosed set (3 stale
census literals on each of the two pins).

## Union junctions -- line-set audited

- `.gitignore`, `TRACK-U`, `lib.rs`: **zero drops both ways**; every merge-new line
  traces to a parent's added set (no third-party content).
- `AUDIT_FINDINGS.md`: P1->merge drops = exactly the 5 stale
  `| F-MM-* | fix lane pending | OPEN |` rows superseded by MERGED re-stamps.
- `r_audit_mm.rs`: lane->merge drops = 3 stale census asserts; P1->merge drops = 22
  retired pre-heal literals/comments (all superseded by the corr lane's own re-aims).
- 379 `| F-` rows standalone at merge (column-zero = any-position count; zero glued).
- Zero added col-0 markers in the merge diff; `git diff --check` clean outside
  verbatim carrier receipts under `kernel/logs/`.

## Findings minted (2n -- records scars, neither touches function)

- **F-CMR-REV-1** (n, OPEN): stray `======` col-0 remnants -- a diff3 `=======`
  separator that lost a char (same union-remnant family as F-IOAMD-REV-1) -- at
  `.gitignore`:4126 (between the corr-w25-mm and rev-corr-cap2 negation blocks) and
  `docs/tracku/AUDIT_FINDINGS.md`:992 (between the F-MM-5 row and
  `### rev-corr-cap2 findings`). Provenance: both `+======`-added by merge
  `17eb2f7e7` (PR #883's union) and carried verbatim by this merge -- ambient
  debris sighted in the reviewed tree, not this merge's product. Inert.
- **F-CMR-REV-2** (n, OPEN): TRACK-U `| corr-w25-mm |` row claims "9 tests"; the
  pin carries exactly 8 `#[test]` fns at every revision (13/13 = 8 own + 5
  substring-matched `r_corr_w25_mmap_fault`). Lane-authored overclaim carried
  byte-verbatim.

Each carries an armed `defect_n_cmrr*` pin in `r_rev_corr_mm` asserting the cured
state (expected-red until a corrective lands).

## Hostility notes

- Every claimed number re-derived with own commands on this fresh clone (row counts,
  decl counts, site census, dir_loc, `#[test]` census, drop sets, add sets).
- Merge-time census re-verified via `show_at` blobs, not the live tree.
- The `======` strays provenance-triaged: `git log -S` pins birth at `17eb2f7e7`'s
  diff -- they are P1-carried ambient scars, charged n (precedent: F-A2R-REV-1).
- Ambient-red gate confirmed: abi-freeze PASS at merge; lane-head ambient FAIL in the
  corr sidecar was record-at-time, intervening amendments cover it.

## Lane bookkeeping

- Pin `kernel/tests/r01a-host/src/r_rev_corr_mm.rs` -- 19 tests (17 verification +
  2 armed `defect_n_cmrr*`).
- `docs/tracku/reviews/rev-corr-mm.md` (this doc); evidence `kernel/logs/rev-corr-mm/`;
  sidecar `kernel/logs/solo-integration/rev-corr-mm.cmd.txt`.
- TRACK-U +1 END row `| rev-corr-mm |`; lib.rs sorted MODS + pair-adjacent ROWS +
  END decl + Re-aim comment; `.gitignore` 7-line negation block (brace + unbraced
  twins + sidecar).
- Ledger `### rev-corr-mm findings` + `| F-CMR-REV-1 |`/`| F-CMR-REV-2 |`
  `| fix lane pending | OPEN |`.
