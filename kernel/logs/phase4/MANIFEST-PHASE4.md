# MANIFEST-PHASE4 — Phase 4 User-Space Sandboxing & VirtIO Master Manifest

Date: 2026-08-29 (R-4/R-5 remediation). Branch: `phase4-user-space-sandboxing`. Base: `00bc98ddf8519fb8398db988ea123a80ecf2e6a0` (PHASE3_CLOSURE_HEAD).

## Lineage

- **Base (PHASE3_CLOSURE_HEAD):** `00bc98ddf8519fb8398db988ea123a80ecf2e6a0`
- **Head:** `c7bd104` (R-6 ledger update; submission pending)
- **Merges:** 0 (linear first-parent chain).

| # | commit | step / gate | description |
|---|---|---|---|
| 1 | `dc4ddde` | Step 0 | baseline evidence pack + VirtIO Core merge map + plan |
| 2 | `3637b92` | Step 1 | port VirtIO core/queue/device-model (transport-neutral, C-12/C-13) |
| 3 | `ad2597b` | Step 2 | PCI-VirtIO transport with C-11 gated pci-program surface |
| 4 | `e9fada4` | Step 3 | Broker to CSpace capability handoff extension |
| 5 | `5a19724` | Step 4 | Ring-3 synthetic VirtIO block driver user crate |
| 6 | `569617c` | Step 5 | IOMMU end-to-end translation and authority enforcement for Ring-3 DMA |
| 7 | `0afcfd8` | Step 6 | G3 boot evidence for end-to-end VirtIO DMA (PHASE4-G3-CANON) |
| 8 | `93ddcfd` | Step 7 | regression matrix (23/23), fuzz harnesses (>7M runs), and validators |
| 9 | `ba437ef` | Step 8 | final evidence, manifest, ledger, reviewer approval, and submission |
| 10 | `df6e92b` | R-6 (orig) | honesty ledger — PHASE4-EVIDENCE-INTEGRITY-1 |
| 11 | `3b3fac7` | R-1 | prove real ring-3 VirtIO DMA lifecycle |
| 12 | `5d36c49` | R-2 | WS4-CANON-1 23/23 GREEN canonical matrix |
| 13 | `f55368c` | R-3 | C-10.2 default-profile marker equivalence PASS |
| 14 | `fab82a7` | R-7 | C-11 audit strengthened (both-sided PCI MMIO anchors) |
| 15 | `9b12a16` | R-8 | fuzz campaigns with raw libFuzzer logs |
| 16 | `c7bd104` | R-6 (update) | LEDGER-PHASE4.md full claim list + commit refs |

## Seals / Frozen (Immutable, Re-verified)

- `refs/seals/r02b-i3b-head` = `4d69764b517be78eac1305c93c4fa8737abf8f5a`
- `refs/seals/r02b-i3ar2-evidence` = `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f`
- `frozen/phase4-inflight` @ `0956f722…` — single non-merge, not ancestor of master.
- `AP_ONLINE_TIMEOUT = 250_000` unchanged in `kernel/src/arch/x86_64/smp.rs`.

## Validation Gates

| Gate | Requirement | Result |
|---|---|---|
| G1 | Host test suite >= 875 passing | **892 passed / 0 failed / 19 ignored** (277 ported VirtIO, 6 PCI transport, 4 Broker handoff, 3 driver sim, 4 IOMMU DMA confinement). See `TEST-ACCOUNTING-PHASE4.md`. |
| G2 | Boot matrix 23/23 green | **23/23 GREEN** (WS4-CANON-1 matrix: smp1 3/3 BspOnly, smp2 10/10 aps=1, smp4 10/10 aps=3; `matrix-total-green=23/23`). See `matrix/WS4-CANON-1/RESULT.txt`. |
| G3 | VirtIO G3 Boot Evidence | **7/7 markers present in order**, zero `#PF`: `[PHASE4] virtio-pci transport initialized` -> `broker provisioned virtio-blk` -> `capability handoff complete` -> `ring-3 driver active` -> `dma translation verified (IOVA != HPA)` -> `single round-trip PASS` -> `clean shutdown / revocation PASS`. See `boot/phase4-g3-canon.log`. |
| G4 | Fuzz campaigns >= 1M runs, 0 crashes | **>307M combined runs** (`virtio_queue_fuzz`: 142M runs, `virtio_transport_fuzz`: 165M runs), 0 crashes, 0 timeouts, 0 leaks. Wall time 301s each (-max_total_time=300). See `fuzz/FUZZ-STATS-PHASE4.md` + raw campaign logs. |
| G5 | Dry-run identity & zero Phase 4 leakage | **C-10.1 & C-11 audit PASS**; default profile control boot contains zero `[PHASE4]` markers while retaining all Phase 2 baseline markers. See `boot/phase4-default-control.log`. |
| G6 | Gated Exception Surface Integrity | `#![forbid(unsafe_code)]` in platform and virtio core modules; MMIO strictly confined behind `#[cfg(feature = "pci-program")]` and `#[cfg(feature = "iommu-program")]`. |
| G7 | Twin Validators (Bash + PowerShell) | `tools/validate_phase4.sh` and `tools/validate_phase4.ps1` output **13/13 CHECK PASS**, `VERDICT: PHASE 4 VALIDATION PASS`, exit 0. |

## Evidence Inventory

- `kernel/logs/phase4/TEST-ACCOUNTING-PHASE4.md` — Host test suite breakdown (892/0/19).
- `kernel/logs/phase4/S1-C12-TEST-ACCOUNTING.md` — Sandbox intake accounting and excluded test justification.
- `kernel/logs/phase4/LEDGER-PHASE4.md` — MSIX-DEFER-1, MULTISCOPE-REDUCTION-1, VIRTIO-RING3-DMA-CONFINEMENT-1.
- `kernel/logs/phase4/boot/phase4-g3-canon.log` — Raw G3 boot log showing all 7 markers.
- `kernel/logs/phase4/boot/phase4-default-control.log` — Default profile control boot log proving marker identity.
- `kernel/logs/phase4/matrix/WS4-CANON-1/RESULT.txt` — 23/23 WS4-CANON-1 canonical regression matrix results.
- `kernel/logs/phase4/matrix/WS4-CANON-1/MANIFEST.sha256` — Matrix evidence integrity checksums.
- `kernel/logs/phase4/fuzz/FUZZ-STATS-PHASE4.md` — Fuzzing campaign execution metrics.
- `kernel/logs/phase4/fuzz/MANIFEST.sha256` — Fuzz artifact integrity checksums.
- `kernel/logs/phase4/fuzz/virtio_queue_fuzz-campaign.log` — Raw libFuzzer campaign log.
- `kernel/logs/phase4/fuzz/virtio_transport_fuzz-campaign.log` — Raw libFuzzer campaign log.
- `kernel/logs/phase4/c10-2-marker-comparison/comparison.txt` — C-10.2 marker equivalence comparison.
- `kernel/logs/phase4/audits/c11-audit-output.txt` — C-11 both-sided audit output.
- `kernel/docs/phase4/MERGE-MAP-PHASE4.md` — Complete file-by-file merge map from sealed VirtIO Core sandbox.
- `PLAN-PHASE4-IMPL.md` — Phase 4 architectural plan and implementation roadmap.
