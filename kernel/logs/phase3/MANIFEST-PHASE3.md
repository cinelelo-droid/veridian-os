# MANIFEST-PHASE3 — IOMMU Realization (implementation) master manifest

Date: 2026-08-18. Branch: `phase3-iommu-realization`.

## Lineage

- **Base (PHASE2_CLOSURE_HEAD):** `017977a9f4bf851b96d36b3323e2471c6a7ec2a8`
  (`017977a docs(phase2): N-1 final-tree boot spot-check + N-2 C-4 citation ...`)
- **Head:** closure commit on `phase3-iommu-realization` — full lineage via
  `git log --first-parent 017977a..HEAD`.
- **Merges:** 0 (linear first-parent chain). The table below lists the
  implementation and Step 12 evidence commits; the final entry is this
  manifest's last content commit.

| # | commit | step / gate |
|---|---|---|
| 1 | `5ba0c3c` | docs: commit Phase 3 plan (documentary first step) |
| 2 | `66cd211` | baseline build + harness evidence (017977a) |
| 3 | `6a539b7` | chore: ignore phase3 dedicated CARGO_TARGET_DIR |
| 4 | `1cbbccb` | DMAR/IVRS total parse + golden/negative host tests (Obj 3) |
| 5 | `31c4338` | port DMA-domain authority semantics (pinned/bounce, fail-closed) (Obj 2) |
| 6 | `36df88b` | broker IOMMU-unit ownership — concrete directive 5.1 (C-8, Obj 4) |
| 7 | `d041fc4` | authority-enforced IOMMU boundary (Obj 5) |
| 8 | `7926c8d` | Intel VT-d second-level page tables + real map/unmap/flush (Obj 1) |
| 9 | `28ff18f` | AMD-Vi page tables + command-buffer flush (Obj 1) |
| 10 | `147002c` | C-9 multi-scope reduction fail-closed + ledger row |
| 11 | `ca49f1c` | C-10.1 compile-level dry-run identity proof |
| 12 | `2287c68` | bounded boot-time IOMMU self-test + host mirrors (Step 9 PREP) |
| 13 | `7237f99` | AMD-EN: AMD-Vi device-table programming + translation enable |
| 14 | `0597efe` | Step 9 BOOTS: B1(b) C-10.2 + B1(c) 23/23 matrix + B2 evidence |
| 15 | `88ba3fb` | Step 10: DMAR/IVRS + domain-authority libFuzzer harnesses (G3) |
| 16 | `6f8d3ac` | Step 11: validate_phase3.sh/.ps1 byte-identical twin validators (G4) |
| 17 | `98b3ab3` | Step 12: G6 manifest + full lineage + reviewer APPROVED |
| 18 | `a100cdd` | Step 12: full validator run evidence (13/13 PASS, exit 0) |
| 19 | `74b982a` | Step 12: record final lineage in manifest |
| 20 | `7c8c6bd` | Step 12: finalize manifest lineage (this document) |

## Seals / frozen (immutable, re-verified)

- `refs/seals/r02b-i3b-head` = `4d69764b517be78eac1305c93c4fa8737abf8f5a`
- `refs/seals/r02b-i3ar2-evidence` = `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f`
- `frozen/phase4-inflight` @ `0956f722…` — single non-merge, not ancestor of master.
- `AP_ONLINE_TIMEOUT = 250_000` unchanged (smp.rs untouched by fmt).

## Validation gates

| Gate | Requirement | Result |
|---|---|---|
| G1 | host suite >= 523 + DMAR/IVRS/authority tests | **598 passed / 0 failed / 1 ignored** (C-3 invocation: `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml -- --test-threads=1`). See `TEST-ACCOUNTING.md`. |
| G2 | boot matrix 23/23 + IOMMU-enabled boots | **23/23 GREEN** (WS4-CANON-1) + **AMD + Intel** IOMMU boots: `[IOMMU] backend=… units=N`, identity/setup trace, `[PHASE3] iommu roundtrip PASS`, `[PHASE3] iommu fault-path PASS`, `te_enabled_units=1`, zero `#PF`. See `boots/STEP9-BOOTS.md` + `boots/MANIFEST.sha256`. |
| G3 | fuzz >= 1M runs or 300 s/harness, 0 crashes | **dmar_ivrs_fuzz 51.8M runs / domain_authority_fuzz 54.3M runs**, 300 s each, 0 crashes. See `fuzz/FUZZ-STATS-PHASE3.md`. |
| G4 | validate_phase3.sh/.ps1 byte-identical incl. seals/frozen/forbidden | **13/13 CHECK PASS**, `VERDICT: PHASE 3 VALIDATION PASS`, exit 0. `.sh`/`.ps1` emit byte-identical labels (13/13 match). See `step12/validate_phase3.out.txt`. |
| G5 | dry-run identity (no iommu-program => Phase 2 behavior) | **C-10.1 audit PASS** (symbol/section split); **C-10.2** default-profile markers identical to Phase 2 closure; Phase 3 markers strictly additive. See `c10/c10-dry-run-identity.txt` + `boots/C10.2-README.md`. |
| G6 | manifest + ledger + reviewer APPROVED + architect gate | This manifest; `LEDGER-PHASE3.md` (MULTISCOPE-REDUCTION-1, AMD-ENABLE-STUB-1 closed); `REVIEW-PHASE3-IMPL.md`; `.claude/APPROVED`. Architect PHASE3_VERIFIED remains **separate/architect-gated** (this campaign does not self-close). |

## Evidence inventory

- `kernel/logs/phase3/TEST-ACCOUNTING.md` — host suite 598/0/1.
- `kernel/logs/phase3/LEDGER-PHASE3.md` — MULTISCOPE-REDUCTION-1, AMD-ENABLE-STUB-1 (closed).
- `kernel/logs/phase3/FEATURE-CONFIRM-1.md` — `iommu-program-confirm` feature confirmation (B2).
- `kernel/logs/phase3/FMT-CHURN-2.md` — Step 9 fmt normalization + AP_ONLINE_TIMEOUT re-verify (B2).
- `kernel/logs/phase3/boots/` — AMD/Intel IOMMU boots, C-10.2 boots, 23/23 matrix (MANIFEST.sha256 per set).
- `kernel/logs/phase3/c10/` — C-10.1 compile-level dry-run identity evidence.
- `kernel/logs/phase3/fuzz/` — G3 fuzz stats + manifest.
- `kernel/logs/phase3/step12/validate_phase3.out.txt` — full validator run (exit 0).
- `tools/audit_iommu_cfg_split.sh`, `tools/run-iommu-kvm.sh`, `tools/fuzz-phase3.sh`,
  `tools/validate_phase3.sh`, `tools/validate_phase3.ps1`.

## Constraints honored

- Sandbox adapted, not rewritten; fuzz harnesses preserved (r02bi3ar2-fuzz untouched).
- All new MMIO writes live inside `iommu-program`-gated modules (`intel_vtd.rs`, `amd_vi.rs`).
- `platform` crate stays `forbid(unsafe_code)` (2/2 modules verified).
- PlatformManifest immutability + DeviceBroker typestates preserved.
- VirtIO Core sandbox untouched (reference-only).
- No Phase 4 work (no ring-3 migration, no vCPU ABI).
