# STEP9-BOOTS — Phase 3 boot evidence (G2 + B1 + B2)

Date: 2026-08-18. Branch: phase3-iommu-realization.
Runner: tools/run-iommu-kvm.sh (IOMMU sets), tools/s10_matrix.sh (regression),
tools/run-r02bi3ar2-kvm.sh (default-profile). Durable run-roots under
/mnt/c/Users/leo1l/.gemini/antigravity/scratch/p3-runroot-* (build/ESP/OVMF
outputs, not committed); raw serial logs + cmd.txt sidecars + SHA-256 manifests
are committed here.

## B1(a) — IOMMU-enabled boots (iommu-program-confirm)

| set | device | result | te_enabled_units | roundtrip | fault-path | #PF |
|---|---|---|---|---|---|---|
| amd/run01 | q35 `-device amd-iommu` | exit-124 | 1 | PASS | PASS (method=unit-level, documented substitution) | 0 |
| intel/run01 | q35 `-device intel-iommu,dma-translation=on` | exit-124 | 1 | PASS | PASS (method=unit-level, documented substitution) | 0 |

- AMD: `[ACPI] table IVRS found` -> `[IOMMU] backend=AmdVi units=1` (two QEMU
  IVHD blocks 0x10+0x11 deduped to one unit) -> `device table programmed ...
  state=Blocked` -> `translation enabled unit=0` -> roundtrip PASS.
- Intel: `[ACPI] table DMAR found` -> `[IOMMU] backend=IntelVtd units=1` ->
  root table -> context/iotlb invalidation -> `translation enabled` ->
  roundtrip PASS.
- Fault-path is unit-level (register read + log). The deterministic
  hardware fault (test-device DMA into an unmapped IOVA recorded in hardware
  fault registers) proved non-deterministic under QEMU, so the documented
  unit-level substitution stands — no silent substitution (marker
  `[PHASE3] iommu fault-path substitution=unit-level ...`).

## B1(b) — C-10.2 default-profile boot (marker equivalence)

`c102/run01.log` boots the default WS4-CANON-1 profile (`r02b-i3ar2-linearizable`,
no `iommu`). The complete Phase 1/2 semantic marker set is byte-identical to the
canonical Phase 2 closure baseline (`kernel/logs/phase2/s10/matrix/smp1/run01.log`);
`diff` over the marker-filtered logs is empty. Zero `#PF`, exit-124. See
`C10.2-README.md` for the full accounting (including the expected runtime
nondeterminism that is NOT a marker divergence).

## B1(c) — 23/23 WS4-CANON-1 regression matrix (modern profile)

`matrix/RESULT.txt`: 3x smp1 + 10x smp2 + 10x smp4, all GREEN (see
`matrix-total-green=23/23 rc=0`). Base image built once (identical kernel
binary), iterations 2+ reuse the staged ESP (`--skip-build`); only QEMU `-smp`
differs, exactly like the sealed Phase 1/2 matrix profile.

## B2 — FEATURE-CONFIRM-1 + FMT-CHURN-2

- `../FEATURE-CONFIRM-1.md`: purpose, surface, and no-default/no-iommu-program
  impact of `iommu-program-confirm`.
- `../FMT-CHURN-2.md`: Step 9 fmt normalization file list +
  AP_ONLINE_TIMEOUT re-verification (smp.rs untouched; no SHA re-record).

## B3 — discipline

Zero #PF across all sets; stop-on-red never triggered (no red run in any set);
no rerun shopping (each set run once); no TCG fallback (all boots `-accel kvm`
on the svm-capable host, WSL2-KVM); durable run-root; raw logs + SHA-256 +
sidecars committed per set (MANIFEST.sha256).
