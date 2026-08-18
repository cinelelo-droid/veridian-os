# FEATURE-CONFIRM-1 — `iommu-program-confirm` feature confirmation

Date: 2026-08-18. Phase 3, Step 9 evidence (B2).

## Purpose

`iommu-program-confirm` is the one-bit gate between **dry-run** IOMMU
programming and **real translation-enable (TE)**. With `iommu-program` alone,
`program_blocked_unit` writes the fail-closed RAM tables (Intel root/context
tables; AMD BLOCKED device table) but stops before any MMIO enable sequence,
emitting `dry-run complete, TE not enabled` and leaving `translation_enabled`
false. With `iommu-program-confirm` on top, the same function proceeds to the
MMIO enable sequence (VT-d: RTADDR + SRTP + context/iotlb invalidation + GCMD_TE
with bounded GSTS polls; AMD-Vi: device-table/cmd/event base + Control
IommuEn|EvtLogEn|CmdBufEn + bounded CMD_BUF_RUN wait) and then sets
`translation_enabled = true`, which is what arms the `[PHASE3] iommu self-test`.

## Surface

- `kernel/Cargo.toml`: `iommu-program-confirm = ["iommu-program"]`.
- Consumed in exactly one place: `iommu::program()` sets
  `IommuProgramOptions { confirm_te: cfg!(feature = "iommu-program-confirm") }`.
  That single bool is threaded into `program_blocked_unit` (Intel + AMD).
- No other code path, module, or `cfg` branch observes the feature.

## No default / iommu-program impact

- `default = []` does **not** include `iommu-program-confirm` (nor `iommu`),
  so the default kernel profile never compiles any IOMMU programming path
  (C-10.1: zero iommu-program symbols in the default binary).
- `iommu-program` **without** `iommu-program-confirm` is byte-for-byte the
  dry-run path: RAM table preparation only, no MMIO writes, no TE. The
  G5 dry-run preservation target is unaffected.

## Verification

- `cargo build -p veridian-kernel --target x86_64-unknown-none` (default): rc=0.
- `... --features iommu-program` (dry-run real-path compile): rc=0.
- `... --features iommu-program,iommu-program-confirm` (boot/confirm profile):
  rc=0; this is the profile used by `tools/run-iommu-kvm.sh` and the G2
  IOMMU-enabled boot evidence.
