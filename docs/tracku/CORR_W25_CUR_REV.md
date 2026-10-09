# CORR-W25-CUR-REV -- corrective closure of rev-w25-corr-untyped-rev's OPEN findings

LANE: `corr-w25-cur-rev` (branch `corr/w25-cur-rev`).
BASE: `wave1/integration` tip `2d46a7cf6` -- the
`rev-w25-corr-untyped-rev` merge itself (PR #766), verdict
REVISE -- 0c/0M/2m/1n/2nn, report
`docs/tracku/reviews/corr-w25-untyped-rev.md`.

## Findings healed

### F-CUR-REV-2 (nn) -- IVRS-armed MMIO pages mintable as foreign Untyped -- CLOSED

`register_kernel_mmio_from_acpi` in `kernel/src/cap/space.rs`
registered DMAR DRHD `register_base` pages, the HPET mapping
window, and MCFG ECAM spans into `KERNEL_PROGRAMMED_MMIO` but
never read `tables.ivrs`. On AMD hosts the AMD-Vi IVHD
`iommu_base` page is programmed via `AmdRegs::map`
(`kernel/src/iommu/amd_vi.rs`, `iommu-program`) yet stayed
unregistered, so the slot-20 foreign-untyped scan's
`kernel_programmed_mmio_overlaps()` guard did not refuse it.

Heal: the fn gains a `#[cfg(feature = "iommu")]`-gated IVRS
leg -- `tables.ivrs` parsed via `crate::acpi::ivrs::parse`,
every IVHD `iommu_base` pushed as one 4 KiB register page and
every IVMD `memory_base`/`memory_length` device-range window
pushed at its parsed span, through the same dedup'd `push`
closure and failing closed (`if let Ok(ivrs)`) the same way
the DMAR arm does. The IVMD windows arrive already validated
page-aligned, nonzero, non-wrapping by `parse_ivmd`
(F-ACPI-6). The registry bound grew
`MAX_KERNEL_PROGRAMMED_MMIO: usize = 32 -> 48` so the proven
worst case (8 DRHD + 8 MCFG + 1 HPET + 8 IVHD + 8 IVMD = 33)
stays strictly below it -- a denied push remains impossible
by construction.

`kernel/src/acpi/ivrs.rs` needed no edit: `IvrsTable.ivhds`/
`.ivmds` and the `IvhdBlock.iommu_base`/`IvmdBlock` fields are
already `pub` -- the dispatch's accessor caveat did not
materialize.

### F-CUR-REV-4 (nn) -- abi-freeze embedded marker cite-shape FAIL -- CLOSED

`tools/check-abi-freeze.sh` prints an embedded
`FAIL (regen provenance @ 240cc1078e09): amendment marker(s)
cite evidence that does not resolve` inside an overall PASS
when the provenance window reaches `240cc1078e09`: the
`wording` table cell inside the "Referenced rows" table of
`docs/ring0/decisions/A-IPC5-1-ABSOLUTE-DEADLINE.md`
mis-parses as a lane-label citation on that commit's
immutable bytes.

The live cite shape was already healed by `b88e748fc` (the
`ipc-fase5-decision-cite-fix` amendment demoted the cell to a
backticked literal); no un-backticked `wording` pipe-cite
survives at HEAD. What remained un-recorded is the residual:
the replayed cite lives inside `240cc1078e09`'s committed
marker corpora, which the gate treats as immutable -- a
content edit cannot retro-heal it. This lane lands the section-13
record-class errata row adjudicating exactly that residual
(the FAIL line self-recovers on the same transition; the
final verdict stays PASS) and rebakes
`conformance/abi-freeze-1.0.manifest.txt` through the gated
`python3 tools/freeze_manifest.py --amend` path: +1
amendments row, no other drift.

## Not re-aimed

- The review pin's four `defect_*` asserts stand byte-
  verbatim (the integrator post-merges them);
  `defect_nn_w25curx_rev2_ivrs_arm_unregistered` flips green
  on the healed surface by construction.
- Tagged re-aims this lane DID make inside
  `kernel/tests/r01a-host/src/r_rev_w25_corr_untyped_rev.rs`,
  both structural literals its own heal moves:
  `fur_rev1_guard_coverage`'s bound literal 32 -> 48 and
  `hostile_probes_hold`'s push-site census 3 -> 5
  (`Re-aim (corr-w25-cur-rev)` tags on both).

## Pins

`kernel/tests/r01a-host/src/r_corr_w25_cur_rev.rs` --
`corr_rev2_ivrs_arm_registered`,
`corr_rev2_ivrs_block_shapes`,
`corr_rev4_cite_shape_healed`, `corr_defect_pins_verbatim`,
`corr_review_doc_addendum`, `corr_window_scope`,
`corr_bookkeeping` -- 7 tests, healed literals asserted
verbatim.

## Gates

See `kernel/logs/solo-integration/corr-w25-cur-rev.cmd.txt`
for verbatim tails; evidence under
`kernel/logs/corr-w25-cur-rev/`:

- `bash tools/check-abi-freeze.sh` -- PASS.
- pin suite `cargo test --lib r_corr_w25_cur_rev` -- green.
- `cargo check -p veridian-kernel --features iommu` spot-
  check of the healed arm.
- `rustfmt --edition 2021 --check` on the pin file.
- US-ASCII on authored surfaces (pin, this doc, sidecar,
  TRACK-U row, addendum lines).
