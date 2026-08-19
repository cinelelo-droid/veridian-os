# LEDGER-PHASE4 — Phase 4 running ledger

| ID | Date | Type | Entry |
|---|---|---|---|
| MSIX-DEFER-1 | 2026-08-18 | hardening-follow-up | **VirtIO PCI MSI-X interrupt routing deferred.** PCI-VirtIO transport implements INTx and status polling only (`intx_polling_contract`). Thin transport bounded proof does not require MSI-X vector allocation. **Risk statement:** throughput under high concurrent queue traffic is bounded by single-vector INTx / polling dispatch; functionality and safety invariants are fully preserved. |
| MULTISCOPE-REDUCTION-1 | 2026-08-17 | hardening-follow-up | **Carried from Phase 3.** Multi-scope reduction fail-closed to first scope remains in effect. Devices in secondary scopes resolve to `DeviceProtection::Blocked` (unprotected-deny). |
| VIRTIO-RING3-DMA-CONFINEMENT-1 | 2026-08-18 | verified-invariant | **Ring-3 VirtIO DMA is strictly confined to authorized IOVA ranges via IOMMU.** The user-space synthetic driver operates with memory domain isolation; descriptor buffers are translated by the kernel IOMMU subsystem where `IOVA != HPA`. Mappings outside the authorized `DmaDomain` are rejected with `DmaError::OutOfBounds` / `AccessViolation`. Revocation clean shutdown defuses DMA before process exit. |
