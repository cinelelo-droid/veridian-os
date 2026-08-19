# TEST-ACCOUNTING-PHASE4 — Phase 4 Host Suite Accounting (G1/G7)

Date: 2026-08-18 · Phase 4 Closure · Branch: `phase4-user-space-sandboxing`
Invocation: `(cd /mnt/c/Users/leo1l && CARGO_TARGET_DIR=/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase4-wt/target-phase4 cargo test --manifest-path /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase4-wt/kernel/tests/r01a-host/Cargo.toml -- --test-threads=1)`

## 1. Complete Progression Summary

| Step | Milestone | Passed | Failed | Ignored | Total |
|---|---|---|---|---|---|
| S0 | Baseline (Phase 3 closure 017977a) | 598 | 0 | 1 | 599 |
| S1 | VirtIO Core + Queue port | 875 (+277) | 0 | 19 (+18) | 894 |
| S2 | PCI-VirtIO Transport (C-11) | 881 (+6) | 0 | 19 | 900 |
| S3 | Broker Handoff & Syscall Routing | 885 (+4) | 0 | 19 | 904 |
| S4 | Ring-3 Synthetic Driver Simulation | 888 (+3) | 0 | 19 | 907 |
| S5 | End-to-End IOMMU DMA Confinement | **892** (+4) | **0** | **19** | **911** |

## 2. Test Breakdown by Domain

- **Pre-Phase 4 Kernel Base:** 598 passed (PMM, VMM, ACPI DMAR/IVRS, APIC, Sched, CDT, Caps, IPC, ELF).
- **VirtIO Core:** 277 passed (Endian, Access, Address, Error, Features, Status, Memory, Split Queue, Packed Queue).
- **VirtIO PCI Transport:** 6 passed (`transport_discover_success`, `transport_unsupported_device_type`, `transport_bar_out_of_bounds`, `transport_vendor_cap_walk_overflow`, `transport_intx_polling_contract`, `transport_gated_mmio_isolation`).
- **Capability Handoff & Syscall ABI:** 4 passed (`device_registration_and_cap_minting`, `lawful_order_revocation`, `dma_map_without_write_rights_rejected`, `syscall_dispatch_unregistered_cap_rejected`).
- **Ring-3 Driver Simulation:** 3 passed (`synthetic_driver_full_lifecycle`, `synthetic_driver_device_error_recovery`, `synthetic_driver_invalid_token_fail_closed`).
- **IOMMU DMA Confinement:** 4 passed (`iommu_ring3_dma_translation_enforced`, `iommu_ring3_dma_out_of_bounds_rejected`, `iommu_ring3_permission_elevation_rejected`, `iommu_ring3_domain_isolation_confined`).

## 3. C-12 Sandbox Accounting Reconciliation

From sealed sandbox intake `veridian-virtio-core-sandbox` @ `11b09fe3` (323 total tests):
- **277** mounted and passing directly in `kernel/tests/r01a-host/src/virtio_tests/`.
- **46** accounted for and documented in `kernel/logs/phase4/S1-C12-TEST-ACCOUNTING.md` (34 verifier/tooling tests + 12 repo-layout string greps).

## 4. Final Verdict

**892 passed; 0 failed; 19 ignored**
Reconciliation: 598 + 277 + 6 + 4 + 3 + 4 = 892 ✓
