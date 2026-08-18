# FMT-CHURN-2 — Step 9 fmt normalization + AP_ONLINE_TIMEOUT re-verification

Date: 2026-08-18. Phase 3, Step 9 evidence (B2).

## Files normalized by `cargo fmt --all` during Step 9 PREP (commit 2287c68)

These Phase 3 files were left fmt-dirty at the Step 9 PREP base (fmt had not
been run during Steps 3–8). `cargo fmt --all` (cosmetic-only, no semantic
change) normalized them so the "fmt clean" gate passes:

- `kernel/src/platform/broker/authority.rs` (Step 4 extension re-wrapped)
- `kernel/src/platform/iommu_wiring.rs` (Step 5 extension re-wrapped)

The remaining files in that commit (`kernel/src/iommu/{amd_vi,domain,intel_vtd,mod,selftest}.rs`,
`kernel/tests/r01a-host/src/phase3_tests.rs`, `phase3_tests/selftest.rs`) were
substantive Step 9 PREP edits, formatted as part of the same `cargo fmt --all`.

No file outside the Phase 3 surface (platform/broker, platform/iommu_wiring,
iommu/*, phase3 tests) was reformatted.

## AP_ONLINE_TIMEOUT re-verification

`cargo fmt` reformatted `kernel/src/platform/broker/authority.rs` and
`kernel/src/platform/iommu_wiring.rs` only — **neither is `smp.rs`**, so the
sealed AP bootstrap deadline constant is untouched. Re-verified:

- `kernel/src/arch/x86_64/smp.rs:232`:
  `const AP_ONLINE_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros(250_000);`
- No Phase 3 commit (Steps 1–9) modifies `kernel/src/arch/x86_64/smp.rs`
  (last change: Phase 2 commit `0c3e855`, fmt hygiene baseline).

`AP_ONLINE_TIMEOUT` is therefore unchanged from the Phase 2 closure baseline;
no SHA re-record is required (the file was not touched).
