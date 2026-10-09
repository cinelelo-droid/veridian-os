# rev-w25-fix-component-parser -- hostile re-verification of the F-CP fix chain

Lane `rev-w25-fix-component-parser`, branch `lane/rev-w25-fix-component-parser`,
cut from `wave1/integration` at `f290658c5` (the merge under review).
Record-only: zero kernel/src bytes authored; every claim below was
re-derived on the merged bytes and git objects, nothing trusted.

## Chain under review

- Audit: `w25-audit-component-parser` (PR #752) -- doc
  `docs/tracku/AUDIT_COMPONENT_PARSER.md`, pin
  `r_audit_component_parser.rs` (16 tests), sidecar
  `kernel/logs/solo-integration/audit-component-parser.cmd.txt`.
  Findings F-CP-1..7, ledger `docs/tracku/AUDIT_FINDINGS.md`
  rows :346-352.
- Fix: `w25-fix-component-parser`, lane tip `203f325c0`, merged PR
  #756 at `f290658c52a29dcbffd3c8d79f492ef18a19ec29` (parents
  `44415e001` prior tip + `203f325c0` lane tip; lane merge-base
  `143c4ad80`). Fix doc `docs/tracku/FIX_W25_COMPONENT_PARSER.md`,
  pin `r_fix_w25_component_parser.rs` (11 tests).
- Integrator merge-time work: F-CP-1..7 OPEN->MERGED (PR #756) in the
  ledger; audit-pin `defect_cp*` asserts re-aimed to healed shapes;
  TRACK-U fix row appended; lib.rs x3 admits; .gitignore negations.

## VERDICT: CLEAN -- 0c / 0M / 0m / 1n / 1nn

All seven heals survive hostile re-reading at the merged tip. The
merge union is byte-honest (every lane kernel/src file byte-identical
to lane tip; kernel/src contribution over the prior tip is exactly
the declared four-file grant). Two nit-class records defects found
(F-CPFX-REV-1..2 below), healable inline. No production-shape defect
remains reachable.

## Hostile method (nothing trusted)

- Merge identity, re-derived via git not the merge message:
  `f290658c5` parents are `44415e001` + `203f325c0`; `git diff
  --name-only P1 MERGE -- kernel/src/` = exactly
  consumer.rs/component_model.rs/ustar.rs/validator.rs; each of the
  four is byte-identical to lane tip `203f325c0` (zero union loss on
  the grant). The sched/* lines in the merge union belong to the
  ambient corr-w25-timer-genkey merge on the P1 side, not this lane.
  No `<<<<<<<`/`|||||||`/`>>>>>>>` residue rides any merge-touched
  file (the w25-fchmodat2.md diff3 residue exists at BOTH parents --
  base-carried, not authored here).
- F-CP-1 (m) re-read consumer.rs :221-247: `boot_parent_rights_ceiling`
  returns a real per-request ceiling -- `(SharedData, ReadWrite)` ->
  0, `(Internet, Listen)` -> 0, Device/Compute `Exclusive` -> 0, open
  classes -> `RIGHTS_READ | RIGHTS_WRITE`. `validate_declared_grants`
  (:316) takes `parent_rights_ceiling: fn(&CapabilityRequest) -> u32`
  and the step-7 call site passes the boot ceiling (:424) BEFORE the
  BootSpec entry assembly (:441). `RIGHTS_ALL` is gone from the file.
- F-CP-2 re-read: both `resolve_binary_with_pins` arms return the
  typed `ManifestError::UnsupportedEntrypoint` (:564 V1/V2, :572
  linux); the per-variant `component_id()` re-match is now an
  exhaustive V1/V2/V3 match (:429-431) with no `_ => InternalInvariant`
  leg; every surviving `InternalInvariant` site (:674,:682,:706,:740,
  :770,:781,:806) sits inside `mod spawn` (:609) on PMM/cap-table
  internals, unreachable from manifest shape. Variant + reason
  `"cm-unsupported-entrypoint"` present in validator.rs.
- F-CP-3 re-read `map_parse_error` (:195-210): size kinds ->
  ManifestTooLarge; UnsupportedManifestVersion -> UnsupportedVersion;
  MissingField + UnterminatedString/ArrayUnterminated details ->
  ManifestTruncated; else ManifestMalformed. Both parse sites (single
  consume :395, collection dep-pass :990) share the map; the dead
  post-parse `validate_manifest_version` gate is deleted (variant
  survives in validator.rs for validator-internal use, test-only).
- F-CP-4 re-read entry assembly (:441-447): `grants:
  declared_cap_grants(&parsed)?`, `runtime:
  declared_runtime_spec(&parsed)`, `isolation:
  declared_isolation_policy(component_id)` -- the empty/default/null
  placeholders are gone from the whole file. RuntimeSpec gained
  memory/cpu/storage `OptionalLimit` fields (component_model.rs);
  isolation domain is an FNV-1a fold biased `hash % (u32::MAX - 1) +
  1` (:304); `spawn_component(elf, &ComponentEntry)` (:658) consumes
  the entry; exactly one `ComponentEntry` construction site exists
  (the shared core).
- F-CP-5 re-read `consume_collection_and_spawn` (:914+): shared
  validators run before the SPAWN phase marker (:1025) --
  `validate_root_task_uniqueness` (:972), `validate_name_uniqueness`
  (:973), `validate_acyclic` (:1023); the open-coded
  seen_names/root_count legs are deleted file-wide; the dep-pass
  re-parse shares `map_parse_error` (:990) and unresolvable targets
  land on the `count` sentinel (:91-94 in fn) which validator.rs
  maps to DanglingGrant (`dep >= deps.len()`). The
  memory_quota/ipc_allowlist deferral is documented in place
  (:41-47): both have no consume-path inputs in any manifest
  version -- the audit's own conditional scope.
- F-CP-6 re-read the rights map (:161-190): `RIGHTS_LISTEN =
  RIGHTS_READ` named const (:73); Connect -> R|W / Listen ->
  RIGHTS_LISTEN; Device+Compute Shared -> R / Exclusive -> R|W;
  Service Invoke -> R|W / Subscribe -> R; Filesystem RO -> R /
  RW -> R|W. No shared==exclusive merged arm survives.
- F-CP-7 re-read `ustar::find_file`: the full-block zero check
  `header.iter().all(|b| *b == 0)` skips-and-continues (no early
  halt on a fake-EoA block); a duplicate pinned name on regular
  members returns None (`found.is_some()` fail-closed); the
  `data_end > archive.len()` bound and checked_add advance stand;
  the two-byte `header[0]==0 && header[1]==0` probe is gone.
- Hostile probes re-derived (see `hostile-probes.txt`): closed-class
  requests compose to rejection (nonzero child rights vs zero
  ceiling -> `child & !parent != 0` -> RightsNotSubset); the grants
  mint is reachable only after the gate inside the shared core; a
  missing dep target maps to DanglingGrant via the sentinel; a
  self-edge revisits state 1 -> DependencyCycle; trailing non-ustar
  junk fails the magic gate; the ceiling's outer match names all
  five CapabilityRequest variants (2 inner `_ => OPEN` arms only),
  so a future variant is a compile error not a silent open.
- Records surfaces opened and cross-checked: TRACK-U rows, lib.rs
  x3 admits, .gitignore negations, both sidecars, fix evidence
  (own-pins 11/11 per the lane's verbatim tail), ledger MERGED
  flips, integrator re-aims live-true (scope census 12,702 lines /
  32 files, kernel/src 168,290, InternalInvariant site count 7,
  TRACK-U rows 1,171, pub mod decls 1,383 -- all re-counted live).

## Findings

- **F-CPFX-REV-1 (n)** -- TRACK-U-NATIVE-USERLAND.md `|
  w25-fix-component-parser |` row (:1617) restates the pin module's
  count as "10 tests" (twice: "bookkeeping; 10 tests" and the gate
  tail "(10/10)"), but `r_fix_w25_component_parser.rs` carries 11
  `#[test]` fns and the lane's own sidecar verbatim tail reads
  "running 11 tests ... 11 passed". Doc-drift only -- the module is
  green at 11/11; the ledger under-counts. Pin
  `defect_n_cpfxrev1_fix_row_test_count` asserts the corrected
  restatement.
- **F-CPFX-REV-2 (nn)** -- `r_audit_component_parser::
  findings_rows_present` (:174) asserts every F-CP row ends `| OPEN
  |`, but this merge itself flipped the rows to `| MERGED (PR #756)
  |`: the audit module is 15/16 at the merged tip while the merge
  message claims 16/16. The integrator's re-aim covered the defect
  verbatim pins and censuses but not this row-tail assert (the
  F-UR-REV-3 class -- pin-file heal, no production edit). Pin
  `defect_nn_cpfxrev2_audit_open_assert_stale` asserts the
  post-merge attribution shape.

## Residuals (disclosed, not charged)

- Paired-suite ambient: at this lane's HEAD the audit pin's
  `census_re_derived_at_pin_point` reads off-by-one (TRACK-U rows
  1,171 -> 1,172 from this lane's own END row) -- the standard
  rev-lane bookkeeping bump every sibling induces; the integrator
  re-aims it on merge. Distinct from F-CPFX-REV-2's stale-assert
  defect (which is red even at the bare merged tip).
- `validate_manifest_version` remains a defined (now dead-at-consume)
  validator in validator.rs for test/internal use; the parser's
  UnsupportedManifestVersion kind is the live gate. Harmless.
- `RIGHTS_LISTEN` aliases RIGHTS_READ -- the named const is the
  semantic marker pending a finer listen-rights bit; disclosed in
  the fix doc.
- The memory_quota/ipc_allowlist validators stay unwired by design
  (no consume-path inputs exist); documented in place at the call
  site.
- `w25-fchmodat2.md` carries diff3 residue at BOTH parents --
  ambient base-carried records drift, not authored by this merge.

## Pins

`kernel/tests/r01a-host/src/r_rev_w25_fix_component_parser.rs` -- 12
green re-derivation/bookkeeping pins + 2 expected-red `defect_*` pins
asserting the corrected shapes (red until an integrator heal lands
the records fixes). TRACK-U END row `| w25-fix-component-parser-rev |`;
AUDIT_FINDINGS rows `### rev-w25-fix-component-parser` (F-CPFX-REV-1/2,
Status OPEN). Gates, verbatim tails, and evidence pointers live in
`kernel/logs/solo-integration/rev-w25-fix-component-parser.cmd.txt`
+ `kernel/logs/rev-w25-fix-component-parser/`.
