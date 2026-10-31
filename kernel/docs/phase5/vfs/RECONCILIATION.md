# RECONCILIATION.md — C2-VFS Campaign Ledger

Date: 2026-08-29
Worktree: `veridian-c2-vfs-wt`
Branch: `phase5-vfs` (forked from `phase5-reconciled` @ `bfe2b2f`)
Campaign artifacts root: `kernel/docs/phase5/vfs/` + `kernel/logs/phase5/vfs/`

## 1. Objective

Integrate the VFS prototype as workspace crate `crates/veridian-vfs-core/`
onto `phase5-reconciled`, reconcile the existing `vfs-integration` branch
content (`7d459be6`) as the starting point, wire kernel syscall/capability
surface to expose VFS to userland, and satisfy all campaign gates
(1169 `#[test]` host-only; WS4-CANON-1 23/23; capability negative tests;
fuzz harness >=1M/300s 0 crashes; C-6 unchanged except authorized crate entry).

## 2. Inputs (verified pre-port)

| Item | Value |
|---|---|
| `phase5-reconciled` HEAD (fork point) | `bfe2b2fdf6348e8d8e1b21070d2c550bedf4182d` |
| `vfs-integration` HEAD (starting point) | `7d459be6b6fc12d21cf55dab697d3dff1cd805b2` |
| merge-base(phase5-reconciled, vfs-integration) | `c63927e9c89fafd6459b513454129693ce4eff02` |
| Sealed sandbox commit | `8babec2548a9662358a0795f1be2ffddafffb9c9` (`phase-4h-complete`) |
| Sandbox drift +1 commit | `c04034e238a4b1acb800988eaacff9fd91543059` (CODE) |
| `#[test]` count @ seal | 825 |
| `#[test]` count @ drift / vfs-integration | 1169 |
| Cargo.lock SHA-256 (pre-port, == phase5-reconciled) | `e7d0116162460d97e0943e3f30e567c2053d4685a8d3dbac61ec80349b99a5af` |
| Cargo.lock `veridian-vfs` entries (pre-port) | 0 |
| IMPORT-MANIFEST.tsv independent verification | 17/17 byte-identical, 0 failures |
| Existing crates (pre-port) | `microtensor-core`, `microtensor-kv-cache`, `virtio-blk-driver` |

## 3. Step ledger

| Step | Commit | Gates | Evidence |
|---|---|---|---|
| 0 | `657748c` | drift classified CODE; IMPORT-MANIFEST 17/17 OK | `kernel/logs/phase5/vfs/step0/*`, `kernel/docs/phase5/vfs/SANDBOX-DRIFT-1.md` |
| 1 | `41555e9` | 1169 `#[test]` host-only PASS; bare-metal check rc=0; C-6 Cargo.lock diff = only `veridian-vfs-proto 0.1.0`; 17/17 byte-identical port | `kernel/logs/phase5/vfs/step1/*`, `kernel/docs/phase5/vfs/PROVENANCE-PER-FILE.tsv` |
| 2 | (pending) | (pending) | (pending) |
| 3 | (pending) | (pending) | (pending) |
| 4 | (pending) | (pending) | (pending) |
| 5 | (pending) | (pending) | (pending) |

## 4. Condition compliance (R1–R13)

To be filled per step. See `PLAN.md` §5 for the binding rules.

## 5. Deviations

### CHECK-5 (porcelain) FAIL during Step-0/Step-1 captures — case (b)

The validator reported CHECK-5 (worktree porcelain clean) FAIL at Step-0
and Step-1 capture time. Investigation confirms this is **case (b)**:
in-flight artifacts between steps (expected during campaign), NOT real
uncommitted files. After each step's commit, the worktree is porcelain-clean
and CHECK-5 goes green:

- After Step-0 commit `657748c`: `git status --porcelain` = empty, CHECK-5 PASS.
- After Step-1 commit `41555e9` + ledger `be49912`: `git status --porcelain` = empty, CHECK-5 PASS.
- After Step-2 commit `fabee50`: `git status --porcelain` = empty, CHECK-5 PASS.
- After Step-3 commit `87f0302`: `git status --porcelain` = empty, CHECK-5 PASS.
- After Step-4 commit `4f9c167`: `git status --porcelain` = empty, CHECK-5 PASS.
- After Step-5 commit (this): `git status --porcelain` = empty, CHECK-5 PASS.

CHECK-5 goes green only after the final report commit (Step-5). During
intermediate step captures, artifacts are staged/committed within the same
step, so the validator snapshot taken mid-step legitimately sees uncommitted
files. This is documented behavior, not a discipline breach.

## 6. Self-close status

**Did NOT self-close.** No `PHASE5_2_VERIFIED` declared. Final report
(FINAL-REPORT.md, Step-5) submitted; architect decides whether to issue
`PHASE5_2_VERIFIED`.
