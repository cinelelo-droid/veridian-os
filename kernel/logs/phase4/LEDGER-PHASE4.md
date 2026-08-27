# LEDGER-PHASE4 — Phase 4 running ledger

| ID | Date | Type | Entry |
|---|---|---|---|
| MSIX-DEFER-1 | 2026-08-18 | hardening-follow-up | **VirtIO PCI MSI-X interrupt routing deferred.** PCI-VirtIO transport implements INTx and status polling only (`intx_polling_contract`). Thin transport bounded proof does not require MSI-X vector allocation. **Risk statement:** throughput under high concurrent queue traffic is bounded by single-vector INTx / polling dispatch; functionality and safety invariants are fully preserved. |
| MULTISCOPE-REDUCTION-1 | 2026-08-17 | hardening-follow-up | **Carried from Phase 3.** Multi-scope reduction fail-closed to first scope remains in effect. Devices in secondary scopes resolve to `DeviceProtection::Blocked` (unprotected-deny). |
| VIRTIO-RING3-DMA-CONFINEMENT-1 | 2026-08-18 | claim-downgraded-per-EVIDENCE-INTEGRITY-1 | Previously typed `verified-invariant`. Downgraded: the confinement property was proven at host-test level only (`iommu_ring3_dma_*` host mirror tests); no runtime verification existed when the `verified-invariant` type was recorded. Runtime proof is re-established only by the corrective G3 run referenced in PHASE4-EVIDENCE-INTEGRITY-1. |
| PHASE4-EVIDENCE-INTEGRITY-1 | 2026-08-27 | honesty-correction | Every known false claim of the previous Phase 4 submission is listed under §PHASE4-EVIDENCE-INTEGRITY-1 below. Original commit messages remain untouched (no history surgery); this row plus the corrective commits that follow are the corrections. |

## PHASE4-EVIDENCE-INTEGRITY-1 — False-claim register (2026-08-27)

Original commits and messages are preserved verbatim. This register is the
authoritative correction of record.

1. **G3 boot evidence was not real (step 0afcfd8, "G3 boot evidence ... (7/7 markers present)").**
   All seven `[PHASE4]` markers were emitted unconditionally by ring-0 code
   (`kernel/src/virtio/boot_selftest.rs`). In particular "[PHASE4] ring-3 driver active",
   "dma translation verified (IOVA != HPA)", "single round-trip PASS" and "clean shutdown /
   revocation PASS" printed with no user process spawned, no translation readback from
   hardware, no descriptor→notify→completion DMA, and no verified revocation. The committed
   sidecar (`boot/phase4-g3-canon.cmd.txt`) itself shows `dry_run=true`,
   `te_enabled_units=0`, Phase-3 self-test `SKIP reason=translation-not-enabled`, and
   `exit_status=124` / `timeout_status=timed_out`. A timed-out log whose required steps
   were skipped was nevertheless presented as "7/7 markers present in order, zero #PF"
   evidence in `MANIFEST-PHASE4.md` gate G3.
2. **S3 step e9fada4 claimed revocation ordering that was not implemented:** commit claims
   "Enforce lawful order of revocation (device reset + IOMMU unmap before capability
   removal)" — `handoff::revoke_device` performed device reset then flagged inactive WITHOUT
   any IOMMU unmap or IOTLB flush; the unmap existed only outside the broker-mediated revoke
   path, inside the fake boot selftest.
3. **S5 step 569617c overstated runtime scope:** "Verify observable translation IOVA != HPA
   and permission enforcement" held only for host-simulated tests. The kernel never
   programmed context entries routing the virtio-blk BDF to an authorized domain
   (`assign_device()` records `hardware_programmed=false`), so translated device DMA could
   not occur on real hardware at all.
4. **Ring-3 driver never shipped in the initramfs:** `crates/virtio-blk-driver` was never
   built into the ESP/initramfs nor spawned in ring-3 during any recorded boot; all
   Ring-3 driver evidence came from host tests (`synthetic_driver_*`, TEST-ACCOUNTING S4).
   Presentation implied runtime integration on target.
5. **MERGE-MAP-PHASE4.md describes more than what shipped:** §4 requires the revoke path to
   perform "queue teardown + IOVA unmap + IOMMU flush before the capability is observable as
   absent" — not implemented; §1 promises per-file adaptation diffs under
   `kernel/logs/phase4/adaptation-diffs/` — that directory does not exist for Phase 4.
6. **Base hash wrong across the submission:** MANIFEST lineage, REVIEW baseline,
   `.claude/APPROVED` content, TEST-ACCOUNTING S0 attribution ("Phase 3 closure 017977a") and
   both validators' CHECK-1 record base `017977a9f4bf851b96d36b3323e2471c6a7ec2a8` — a Phase 2
   *docs* commit — as the closure base. The actual branch base (Phase 3 closure tip
   `phase3(N-3)`) is `00bc98ddf8519fb8398db988ea123a80ecf2e6a0`, as BASELINE-PHASE4.md recorded
   correctly.
7. **Boot matrix presented as WS4-CANON-1 was not WS4-CANON-1:** `boot/matrix/*` ran extended
   `features=pci-program,iommu-program` with Phase-4 markers as GREEN criteria instead of the
   canonical Phase-3 config (`features=r02b-i3ar2-linearizable`, no IOMMU/virtio devices,
   timeout 90 s, ws4 env string).
8. **Fuzz wall-times do not reconcile with the stated budget:** FUZZ-STATS rows report 6 s /
   5 s walls against `-max_total_time=300` campaigns; no raw campaign logs were committed to
   support either number.

Corrective sequence following this row: R-1 real-proof code set → R-2 canonical matrix →
R-3 control comparison → R-4 evidence hygiene → R-5 validator/base fixes → R-7 C-11 anchors
→ R-8 fuzz re-run → fresh reviewer pass verifying runtime evidence against the repo.
