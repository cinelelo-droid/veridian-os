# LEDGER-PHASE4 — Phase 4 running ledger

| ID | Date | Type | Entry |
|---|---|---|---|
| MSIX-DEFER-1 | 2026-08-18 | hardening-follow-up | **VirtIO PCI MSI-X interrupt routing deferred.** PCI-VirtIO transport implements INTx and status polling only (`intx_polling_contract`). Thin transport bounded proof does not require MSI-X vector allocation. **Risk statement:** throughput under high concurrent queue traffic is bounded by single-vector INTx / polling dispatch; functionality and safety invariants are fully preserved. |
| MULTISCOPE-REDUCTION-1 | 2026-08-17 | hardening-follow-up | **Carried from Phase 3.** Multi-scope reduction fail-closed to first scope remains in effect. Devices in secondary scopes resolve to `DeviceProtection::Blocked` (unprotected-deny). |
| VIRTIO-RING3-DMA-CONFINEMENT-1 | 2026-08-18 | claim-downgraded-per-EVIDENCE-INTEGRITY-1 | Previously typed `verified-invariant`. Downgraded: the confinement property was proven at host-test level only (`iommu_ring3_dma_*` host mirror tests); no runtime verification existed when the `verified-invariant` type was recorded. Runtime proof is re-established only by the corrective G3 run referenced in PHASE4-EVIDENCE-INTEGRITY-1. |
| PHASE4-EVIDENCE-INTEGRITY-1 | 2026-08-27 | honesty-correction | Every known false claim of the previous Phase 4 submission is listed under §PHASE4-EVIDENCE-INTEGRITY-1 below. Original commit messages remain untouched (no history surgery); this row plus the corrective commits that follow are the corrections. |
| INVOCATION-RED-1 | 2026-08-28 | process-note | The initial host-suite red was an invocation/environment error: running from the worktree reused an incompatible build-std/core target. The sealed C-3 invocation was rerun from neutral cwd `/mnt/c/Users/leo1l` with the absolute manifest path and `-- --test-threads=1`; it passed **913/0/20**, versus the sealed 892/0/19 baseline (**+21 passed, +1 ignored**, C-12 accounting delta). Graphify was unavailable in this environment (`graphify: command not found`); no graphify output is used or claimed. |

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

Corrective sequence following this row (commit hashes in full form):

| R-item | Commit | Description |
|---|---|---|
| R-1 | `3b3fac773fa56fcee5e675ac958e8d74d26f10e5` | Real ring-3 VirtIO DMA lifecycle proof (code set + G3 boot) |
| R-2 | `5d36c49af7d001f1b850fd0d44c82b70a132b5e7` | WS4-CANON-1 23/23 GREEN canonical matrix |
| R-3 | `f55368cec03c24c442368248b543f22e8602b2d3` | C-10.2 default-profile marker equivalence PASS |
| R-7 | `fab82a7edd98bcb7b993db6ca9b7337d0693b464` | C-11 audit strengthened (both-sided PCI MMIO anchors) |
| R-8 | `9b12a16c692dbb4991082a78fd39387675004464` | Fuzz campaigns with raw libFuzzer logs (-max_total_time=300) |
| R-6 | `c7bd104bf9f75b5dbfdc6d8cabeb593c9e6e8b58` | LEDGER-PHASE4.md PHASE4-EVIDENCE-INTEGRITY-1 full claim list |
| R-4/R-5 | `ccabc1741431d05c8a37059dfbf49205b9d654b1` | Evidence hygiene + base correction 017977a→00bc98d + validator fixes |
| Validators | `5b7e166719ce7ca801fdcc3b19085f585e29824e` | Native validator outputs (13/13 PASS both bash + PowerShell) |
| Reviewer | pending | Fresh reviewer pass verifying runtime evidence against the repo |
| Submission | pending | SUBMISSION-PHASE4.md → architect review |

Root cause: markers were decoupled from runtime outcomes; the same process
generated and approved evidence without independent verification. All corrections
are new commits — no history surgery. Original commit messages preserved.
