# SUBMISSION-PHASE5-RECON — VeridianOS Phase 5 Reconciliation

## Status: REQUESTING PHASE5_VERIFIED

This submission requests `PHASE5_VERIFIED` for the `phase5-reconciled` branch,
which reconciles `master` (ead32314) into `phase4-user-space-sandboxing` HEAD
(5aa1543a) via a clean merge (9482467).

## Branch Provenance

| Item | Value |
|------|-------|
| Branch | `phase5-reconciled` |
| Worktree | `veridian-r0-recon-wt` |
| Base | `phase4-user-space-sandboxing` HEAD (5aa1543a) |
| Merge | `master` (ead32314) → merge commit 9482467 |
| Merge files | 3 (LICENSE, README.md, docs/PUBLICATION-1.md) |
| Conflicts | 0 (clean merge) |
| Kernel code changes | 0 (master added only documentation) |
| Cargo.lock | UNCHANGED |
| AP_ONLINE_TIMEOUT | UNCHANGED (250_000) |
| Sealed refs | UNCHANGED (r02b-i3b-head, r02b-i3ar2-evidence) |
| frozen/phase4-inflight | UNCHANGED (0956f722, not ancestor of master) |

## Regression Evidence Summary

All regression checks PASS. Validator: 13/13 PASS (bash + PS1 byte-identical).

| # | Check | Result |
|---|-------|--------|
| 1 | Lineage (phase5-reconciled + closure ancestor + master merged) | PASS |
| 2 | Sealed refs resolve MAIN+WT | PASS |
| 3 | frozen/phase4-inflight integrity | PASS |
| 4 | no_std builds (4 configs: default, virtio, pci-program, pci-program+iommu-program) | PASS (4/4 rc=0) |
| 5 | Worktree porcelain clean | PASS |
| 6 | AP_ONLINE_TIMEOUT=250_000 unchanged | PASS |
| 7 | C-10.1 & C-11 cfg-split audit (no iommu/pci in default binary) | PASS |
| 8 | Forbidden-token MMIO scan + forbid(unsafe_code) in 4 modules | PASS |
| 9 | Intel IOMMU G3 roundtrip boot (7/7 markers, 0 #PF) | PASS |
| 10 | C-10.2 default-profile markers + zero Phase 4 leakage | PASS |
| 11 | WS4-CANON-1 boot matrix 23/23 green | PASS (3 smp1 + 10 smp2 + 10 smp4) |
| 12 | Host suite accounting 894/0/19 | PASS (894 ≥ 892 baseline) |
| 13 | Fuzz 0 crashes + manifest verified | PASS (27M + 32M runs, 60s each) |

## Detailed Evidence

### Builds (CHECK-4)
4 kernel configurations compiled successfully with
`CARGO_TARGET_DIR=/home/leo1l/phase5-recon-build` (fast ext4 cache):
- default: rc=0
- virtio: rc=0
- pci-program: rc=0
- pci-program,iommu-program: rc=0

### C-10/C-11 Audit (CHECK-7)
`tools/audit_iommu_cfg_split.sh` — all CHECK-1/2/2b/3 passed:
- C-10.1: default profile contains no iommu-program code paths
- C-11: PCI MMIO symbols absent from default, present in pci-program
Evidence: `kernel/logs/phase5/recon/audits/c10-c11-audit-output.txt`

### Intel IOMMU G3 Roundtrip (CHECK-9)
Feature: `pci-program,iommu-program,iommu-program-confirm,virtio`
QEMU: `-device intel-iommu,dma-translation=on` + `virtio-blk-pci,iommu_platform=on`
7/7 markers in canonical order:
1. `[PHASE4] virtio-pci transport initialized`
2. `[PHASE4] broker provisioned virtio-blk`
3. `[PHASE4] capability handoff complete`
4. `[PHASE4] ring-3 driver active`
5. `[PHASE4] dma translation verified (IOVA != HPA)`
6. `[PHASE4] single round-trip PASS`
7. `[PHASE4] clean shutdown / revocation PASS`
Plus: `[PHASE4] iommu fault verified` (intentional post-revocation fault-path test)
0 #PF. Exit 124 (expected idle-boot timeout after roundtrip).
Evidence: `kernel/logs/phase5/recon/boot/intel-g3-roundtrip.log`

### AMD IOMMU Roundtrip (supplementary)
Feature: same as Intel. QEMU: `-device amd-iommu`.
Result: 5/7 markers (deterministic across 3 attempts). Reaches "dma translation
verified" but the ring-3 driver notify/roundtrip does not complete. 0 #PF.
**Note:** Phase 4 never validated AMD IOMMU roundtrip (G3 canon was Intel-only).
This is a pre-existing limitation, not a regression from the master merge
(which added only 3 documentation files). The AMD IOMMU self-test (PHASE3
roundtrip PASS) and fault-path PASS are verified. The gap is in the G3
driver's notify path under AMD IOMMU, which requires future investigation.

### WS4-CANON-1 SMP Matrix (CHECK-11)
Feature: `r02b-i3ar2-linearizable`. 23 boots, 90s timeout each (exit 124 expected).
- smp1 (3 runs): BspOnly, mask=0x1, zero AP targets — 3/3 PASS
- smp2 (10 runs): Success, aps=1, mask=0x3 — 10/10 PASS
- smp4 (10 runs): Success, aps=3, mask=0xf — 10/10 PASS
MANIFEST.sha256 verified.
Evidence: `kernel/logs/phase5/recon/matrix/WS4-CANON-1/`

### Host Suite (CHECK-12)
Run from neutral CWD (`/mnt/c/Users/leo1l`) with
`CARGO_TARGET_DIR=/home/leo1l/phase5-recon-host` (R12: avoids repo-root
build-std config conflict).
- 894 passed, 0 failed, 19 ignored (894 ≥ 892 phase4 baseline)
- 19 doctests passed, 0 failed
Evidence: `kernel/logs/phase5/recon/host-test-result.txt`

### Fuzz (CHECK-13)
Two libFuzzer targets, 60s each, ASan + sancov:
- `virtio_queue_fuzz`: 27,163,708 runs, 445K exec/s, 0 crashes
- `virtio_transport_fuzz`: 32,413,391 runs, 531K exec/s, 0 crashes
MANIFEST.sha256 verified (3/3 OK).
Evidence: `kernel/logs/phase5/recon/fuzz/`

### C-10.2 Default-Profile Control (CHECK-10)
Feature: none (default profile). QEMU: no IOMMU, no virtio-blk.
- `[PMM] reservation self-test passed (17 ranges)`: present
- `[init] Initramfs loaded successfully at ring 3!`: present
- `[PHASE4]` leakage: 0 (zero Phase 4 markers in default profile)
Evidence: `kernel/logs/phase5/recon/boot/phase5-default-control.log`

## Sandbox Drift Inspection (TASK 0.3)

5 sealed sandbox adaptation sources inspected:

| # | Sandbox | Sealed HEAD | Current HEAD | Drift | Classification |
|---|---------|-------------|--------------|-------|----------------|
| 1 | veridian-platform-model-sandbox | 9ebc6700 | d602b8ea | 1 commit (docs) | NON-ISSUE |
| 2 | veridian-device-broker-sandbox | 143fb827 | 75533de2 | 1 commit (docs) | NON-ISSUE |
| 3 | veridian-virtio-core-sandbox | 11b09fe3 | 82fc3cb1 | 1 commit (docs) | NON-ISSUE |
| 4 | dma-domain | 82cea549 | N/A (not on disk) | N/A | N/A |
| 5 | component-manifest | 5d3c1a46 | N/A (not on disk) | N/A | N/A |

**SANDBOX-DRIFT-1 disposition: NON-ISSUE (no kernel drift)**
All 3 on-disk sandboxes have exactly 1 post-seal commit, all documentation-only
("docs: add private publication status and verification metadata"). No code drift.
Evidence: `kernel/docs/phase5/recon/SANDBOX-DRIFT-1.md`

## Validators

Twin validators (`tools/validate_phase5_recon.sh` + `.ps1`) produce
byte-identical output (SHA256 ada64d5c...):
```
VERIDIANOS PHASE 5 RECONCILIATION VALIDATOR
CHECK-1 through CHECK-13: all PASS
VERDICT: PHASE 5 RECONCILIATION VALIDATION PASS
EXIT: 0
```
Evidence: `kernel/logs/phase5/recon/validator-bash-output.txt`,
          `kernel/logs/phase5/recon/validator-ps1-output.txt`

## Commits

| Commit | Description |
|--------|-------------|
| 9482467 | Merge master into phase4-user-space-sandboxing (3 doc files, clean) |
| d2fa4eb | RECONCILIATION.md (provenance + merge record) |
| 1a01193 | Regression evidence, validators, drift report (47 files) |
| 3a4fb74 | Twin validator outputs (byte-identical, 13/13 PASS) |

## Request

**PHASE5_VERIFIED** — all 13 validator checks PASS, regression evidence is
complete and committed, sandbox drift is NON-ISSUE. No self-close; requesting
external verification.
