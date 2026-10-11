# CORR-W25-IOMMU2 -- corrective leg

Lane `corr-w25-iommu2` (branch `corr/w25-iommu2`), forked at
`wave1-integration` tip `df9d10963` (the w25-audit-iommu2 merge,
PR #888), healing the five OPEN findings minted by
`w25-audit-iommu2` on `kernel/src/iommu/` (verdict
0c/0M/1m/4n). PR base `wave1-integration`.

## Closures

| id | severity | closure |
|----|----------|---------|
| F-IOM2-1 | m | CLOSED -- `qi_submit_sync` (`kernel/src/iommu/intel_vtd.rs`) no longer polls the shared status dword for a fixed constant: `qi_wait_marker()` issues the nonzero template byte (`const MARKER = 0x51_00_0000`) OR-ed with a strictly-increasing per-submission ticket (`QI_WAIT_TICKET.fetch_add(1)`, low 24 bits), bound as `let MARKER` per submission. A straggler wait-completion from a timed-out submission can still land in the re-armed dword but carries its own already-issued marker, never the live one -- an invalidation can no longer return Ok before its own descriptors drain. The r26_10-pinned QI spine (re-arm, IQH read, wait index, IQT tail write, timeout) stands verbatim. |
| F-IOM2-2 | n | CLOSED -- `verify_domain_translation`, `verify_iova_translation` and the `revoke_domain_mappings` post-walk leak proof (`kernel/src/iommu/mod.rs`) test leaf presence via the architected perm mask `leaf & 0x3` instead of the Read bit alone: an architected write-only leaf (`SLPT_RW`, minted by `encode_slpt_leaf_entry(hpa,false,true)`) is now correctly judged present. The mask is Intel SLPT R|W and a superset of AMD's P bit (AMD leaves are always written P=1); `intel_encoding.rs`'s comments now state the R|W present rule honestly. |
| F-IOM2-3 | n | CLOSED -- `create_authorized_domain`'s orphan-reclaim gate (`kernel/src/iommu/mod.rs`) adds `domain.fl_mappings.is_empty()` to the reclaim predicate, so a refused-attach orphan carrying first-level claims is never re-issued under a fresh authority: stale FL claims can no longer transplant into a reclaimed issuance. |
| F-IOM2-4 | n | CLOSED -- `revoke_domain_mappings` (`kernel/src/iommu/mod.rs`) now drains the FL ledger's OWN `(gpa,len)` claim tuples via a dedicated `fl_snapshot` fed into the gpa-keyed `unmap_fl`; every miss, refusal and residue count is serial-logged like the map-unwind siblings, and the drain runs before the SL-empty early return so an FL-only domain still drains. The `(iova,len)`-fed feed and the `let _ =` discard are gone. |
| F-IOM2-5 | n | CLOSED -- `attach_and_program_device` and `attach_gate_program_irte` (`kernel/src/iommu/mod.rs`) bind `program_device_irte`'s Err inside `if let Err(err)` and run `unprogram_irte_under_lease` -- the same provenance-gated teardown consult the attach_device arm runs -- before the refusal propagates. A post-note_sid failure (IEC timeout) no longer leaves the gate-created sid claim + written IRTE surviving a refused attach; the lease capture still precedes program (provenance before `note_sid`). |

## Discipline kept

- Minimal production heals on `kernel/src/iommu/mod.rs`,
  `kernel/src/iommu/intel_vtd.rs` and
  `kernel/src/iommu/intel_encoding.rs` (+103 lines net); no
  speculative refactors; every heal is the shape the armed
  defect pin names (verified: all five `defect_iommu2_*` flip
  GREEN via real literals).
- Frozen surfaces verbatim: the `defect_iommu2_*` fn bodies in
  `r_audit_iommu2.rs`, the 25 frozen needle-family pins
  (`r26_10`'s QI spine incl. `encode_qi_wait_sw(.., MARKER)` +
  the nonzero `const MARKER` template, `r_iommu_audit1` /
  `r_iommu_rev1` / `r_iommu_r1_corr`'s QI bound +
  signature-order asserts, `r_audit_iommu`'s
  `fl_mappings.clear()` + zero unprogram-`let _` census,
  `r_rev_corr_io_irte`'s `if let Err(err)` unprogram census, the
  w9 FL-ledger surface in `domain.rs`), and all prior finding
  texts are byte-untouched. Sanctioned
  `Re-aim (corr-w25-iommu2)` edits inside the paired audit pin
  only: `defective_sites_verbatim_at_pin` (healed-site
  literals), `lexical_spine_recount` and
  `census_re_derived_at_pin_point` (live counts).
- Ledger: the five `| F-IOM2-* |` rows flipped
  `| fix lane pending | OPEN |` -> `| corr-w25-iommu2 | MERGED |`
  (assignee + status cells only).
- Audit doc closes append-only via `## Corrective addendum
  (corr-w25-iommu2)` in `docs/tracku/AUDIT_IOMMU2.md`.
- Residual disclosed: ambient live-census cells asserting stale
  `dir_loc(kernel/src)` / `dir_loc(kernel/src/iommu)` counts in
  sibling pins read stale under the heal (+103 kernel/src /
  +103 iommu lines) -- per lane convention those ambient cells
  are re-aimed by the integrator's follow-up pass, not inside
  this lane's frozen window.

## Gates (verbatim tails in the sidecar)

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<iso> cargo test
  --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_corr_w25_iommu2` AND `--lib r_audit_iommu2`.
- `cargo check -p veridian-kernel --target
  x86_64-unknown-none --features iommu-program` -- exit 0.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the pin file only; US-ASCII on
  every authored surface; marker scan clean.
