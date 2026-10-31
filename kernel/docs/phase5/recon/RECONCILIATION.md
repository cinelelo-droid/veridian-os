# RECONCILIATION.md — Phase 5 Reconciliation (campaign: recon)

Date: 2026-08-29
Worktree: `veridian-r0-recon-wt`
Branch: `phase5-reconciled` (created by this campaign)
Campaign artifacts root: `kernel/docs/phase5/recon/` + `kernel/logs/phase5/recon/`

## 1. Objective

Create `phase5-reconciled` from the Phase 4 closure HEAD and merge `master`
(ead32314) into it, resolving every conflict per the architect's conflict
policy, then run a full regression to unlock C1–C4 kernel work.

## 2. Inputs (verified pre-merge)

| Item | Value |
|---|---|
| Phase 4 closure HEAD (`phase4-user-space-sandboxing`) | `5aa1543a828a569c6779fc2a87d61518af7957a7` |
| master HEAD | `ead3231485e1cc04a70b025ba235541449540508` (ead32314) |
| merge-base(phase4, master) | `c63927e9c89fafd6459b513454129693ce4eff02` |
| phase4-only commits | 119 |
| master-only commits | 2 (`ead3231`, `c024279`) |
| seal r02b-i3b-head | `4d69764b517be78eac1305c93c4fa8737abf8f5a` |
| seal r02b-i3ar2-evidence | `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f` |
| frozen/phase4-inflight | `0956f7229b19813e8000e05fa6ece3698e1814a3` (not ancestor of master) |
| Cargo.lock SHA-256 (pre-merge) | `e7d0116162460d97e0943e3f30e567c2053d4685a8d3dbac61ec80349b99a5af` |
| AP_ONLINE_TIMEOUT | `250_000` (kernel/src/arch/x86_64/smp.rs:232) |

## 3. Merge operation

```
git worktree add .../veridian-r0-recon-wt -b phase5-reconciled phase4-user-space-sandboxing
# HEAD = 5aa1543 (== phase4 HEAD)
git merge --no-ff master -m "phase5-recon: merge master (ead32314) into phase4 HEAD — reconciliation"
```

Merge commit: `9482467` (merge made by the 'ort' strategy).

### 3.1 Files brought in by master

| Status | File | Lines |
|---|---|---|
| A | `LICENSE` | +5 |
| A | `README.md` | +33 |
| A | `docs/PUBLICATION-1.md` | +58 |

Total: 3 files, +96 insertions, 0 deletions. **All are new files disjoint from
the Phase 4 tree** (no file touched by both sides).

## 4. Conflict policy and resolutions

Architect policy: *reliability work wins on reliability files; integration wins
on platform/virtio/iommu files; every resolution documented.*

**Result: ZERO conflicts.** master's two commits are documentation/publication
ledger entries only (`docs/PUBLICATION-1.md`, `LICENSE`, `README.md`). They
touch no reliability, platform, virtio, iommu, kernel, or Cargo files. The
'ort' three-way merge applied cleanly with no manual resolution required.

| Path | Conflict? | Disposition |
|---|---|---|
| `LICENSE` | No | Added verbatim from master (publication metadata). |
| `README.md` | No | Added verbatim from master. |
| `docs/PUBLICATION-1.md` | No | Added verbatim from master. |
| All other paths | No | Unchanged from phase4 HEAD (master introduced no other deltas). |

## 5. Invariant preservation (verified post-merge)

| Invariant | Pre-merge | Post-merge | Status |
|---|---|---|---|
| Cargo.lock SHA-256 (C-6) | e7d01161…99a5af | e7d01161…99a5af | UNCHANGED ✓ |
| AP_ONLINE_TIMEOUT | 250_000 | 250_000 | UNCHANGED ✓ |
| refs/seals/r02b-i3b-head | 4d69764b… | 4d69764b… | UNCHANGED ✓ |
| refs/seals/r02b-i3ar2-evidence | 552c5e7d… | 552c5e7d… | UNCHANGED ✓ |
| frozen/phase4-inflight | 0956f722… | 0956f722… | UNCHANGED ✓ |
| phase4-user-space-sandboxing | 5aa1543a… | 5aa1543a… | UNCHANGED ✓ |
| master | ead32314… | ead32314… | UNCHANGED ✓ |

No new dependencies were introduced (Cargo.lock unchanged ⇒ C-6 satisfied).
No request to the architect for a dependency decision was needed.

## 6. Phase 4 closure evidence inherited

`phase5-reconciled` descends linearly from the Phase 4 closure HEAD, so the
entire Phase 4 evidence set under `kernel/logs/phase4/` is present and
unchanged. TASK 0.1 independently re-verified:

- `.claude/APPROVED` — explicit Phase 4 content, dated 2026-08-29.
- `kernel/logs/phase4/SUBMISSION-PHASE4.md` and `REVIEW-PHASE4-IMPL.md` — committed.
- `tools/validate_phase4.{sh,ps1}` outputs — 13/13 PASS, exit 0 (both committed).
- `matrix/WS4-CANON-1/MANIFEST.sha256` — `sha256sum -c` 116/116 OK.
- `fuzz/MANIFEST.sha256` — `sha256sum -c` 3/3 OK.

### 6.1 Discrepancy flagged (non-blocking, reported for architect)

`kernel/logs/phase4/boot/matrix/MANIFEST.sha256` does NOT verify: 7 `.log`
checksums mismatch and 16 `.log` files are absent. This directory is **not**
listed in the authoritative evidence inventory (`MANIFEST-PHASE4.md`) and is
**not** checked by any validator CHECK (the authoritative 23/23 matrix is
`matrix/WS4-CANON-1`, 116/116 OK). It appears to be a stray/older artifact.
Reported, not self-waived; no action taken on the phase4 branch.

## 7. Regression

See `kernel/logs/phase5/recon/` for full regression evidence (recorded as the
regression executes). Summary will be appended here once complete.
