# PLAN.md — C2-VFS Campaign (Phase 5, campaign: vfs)

Date: 2026-08-29
Worktree: `veridian-c2-vfs-wt`
Branch: `phase5-vfs` (forked from `phase5-reconciled` @ `bfe2b2f`)
Campaign artifacts root: `kernel/docs/phase5/vfs/` + `kernel/logs/phase5/vfs/`

## 1. Identity / scope

- **Campaign:** C2-VFS
- **Worktree:** `veridian-c2-vfs-wt` (only worktree owned)
- **Branch:** `phase5-vfs` (only branch owned)
- **Source (sealed):** `vfs-proto-sandbox` detached @ `8babec25` (`phase-4h-complete`)
- **Starting point (architect-approved):** `vfs-integration @ 7d459be6`
- **Integration pattern:** workspace crate `crates/veridian-vfs-core/`
  (userland protocol crates are workspace crates, NOT `kernel/src` modules)
- **Discipline:** `#![no_std]`, no-alloc (alloc/std confined to `#[cfg(test)]`)

## 2. Architect decisions (binding for this campaign)

| Q | Decision | Rationale |
|---|---|---|
| Q1 | A w/ condition: use `vfs-integration @ 7d459be6` as base | Drift `c04034e` already imported canonically (byte-identical, 17/17). Condition: Step-1 verifies IMPORT-MANIFEST.tsv — DONE in Step-0 (17/17 OK). |
| Q2 | C: accounting 825 (seal) + 344 (drift) = 1169, per-file provenance | Gate = 1169 `#[test]` host-only |
| Q3 | A: authorize `veridian-vfs-proto 0.1.0` entry in Cargo.lock, zero external deps | Minimal C-6 change |
| Q4 | A: keep crate name `veridian-vfs-proto` | Preserves V1D evidence hashes |

## 3. Gates (from campaign spec + architect decisions)

| Gate | Target | Evidence location |
|---|---|---|
| `#[test]` mounted host-only | 1169 passed; 0 failed | `kernel/logs/phase5/vfs/step1/host-test-result.txt` |
| WS4-CANON-1 | 23/23 PASS | `kernel/logs/phase5/vfs/step2/ws4-canon1-output.txt` |
| Capability-based access negative tests | unauthorized fd/mount rejected | `kernel/logs/phase5/vfs/step3/capability-negative-tests.txt` |
| Fuzz harness (path/mount/fd_table) | >=1M execs / 300s, 0 crashes | `kernel/logs/phase5/vfs/step4/fuzz-output.txt` |
| C-6 (Cargo.lock) | only `veridian-vfs-proto 0.1.0` added; zero external deps | `kernel/logs/phase5/vfs/step1/cargo-lock-diff.txt` |

## 4. Step plan

### Step-0 — Drift classification + IMPORT-MANIFEST verification + PLAN
- Inspect sandbox seal `8babec25` + drift `c04034e`; classify (CODE).
- Independently verify IMPORT-MANIFEST.tsv byte-identical claims (17/17).
- Capture raw evidence under `kernel/logs/phase5/vfs/step0/`.
- Write `SANDBOX-DRIFT-1.md`, `PLAN.md`, `RECONCILIATION.md` (ledger).
- Write validator skeletons `tools/validate_phase5_vfs.{sh,ps1}`.
- **Commit 1:** `phase5-vfs: Step-0 drift classification + IMPORT-MANIFEST verification + PLAN`

### Step-1 — Port canonical crate onto phase5-vfs
- `git checkout vfs-integration -- crates/veridian-vfs-core/` (17 files, byte-identical to drift `c04034e`).
- Add `crates/veridian-vfs-core` to workspace `Cargo.toml` members.
- Regenerate `Cargo.lock` (only new entry: `veridian-vfs-proto 0.1.0`).
- Verify Cargo.lock diff = exactly one new package, zero external deps.
- Run `cargo check -p veridian-vfs-proto --lib --target x86_64-unknown-none` (bare-metal, no_std).
- Run `cargo test -p veridian-vfs-proto` host-only; capture result (expect 1169 passed).
- Build per-file provenance table `PROVENANCE-PER-FILE.tsv`.
- **Commit 2:** `phase5-vfs: Step-1 port canonical VFS crate onto phase5-vfs (1169 tests host-only)`

### Step-2 — WS4-CANON-1 regression
- Run WS4-CANON-1 matrix (23/23 PASS) with VFS crate present.
- Capture raw output.
- **Commit 3:** `phase5-vfs: Step-2 WS4-CANON-1 23/23 PASS with VFS crate`

### Step-3 — Capability-based access negative tests
- Add/run negative tests: unauthorized fd rejected, unauthorized mount rejected.
- Capture raw output.
- **Commit 4:** `phase5-vfs: Step-3 capability-based access negative tests (unauthorized fd/mount rejected)`

### Step-4 — Fuzz harness (path/mount/fd_table)
- Add/run fuzz harness for path normalization, mount table, fd_table.
- Target: >=1M execs / 300s, 0 crashes.
- Capture raw output + corpus hashes.
- **Commit 5:** `phase5-vfs: Step-4 fuzz harness path/mount/fd_table >=1M/300s 0 crashes`

### Step-5 — Final report
- Per-step table (step|commit|gates|evidence).
- Condition compliance list (R1–R13).
- Deviations list.
- Explicit "did NOT self-close; PHASE5_2_VERIFIED requested".
- **Commit 6:** `phase5-vfs: Step-5 final report (PHASE5_2_VERIFIED requested, did NOT self-close)`

## 5. Rules compliance (binding)

- R1: only `veridian-c2-vfs-wt` / `phase5-vfs`.
- R2: never modify `refs/seals/*`, `frozen/phase4-inflight`, `master`,
  `phase4-user-space-sandboxing`, or other campaigns' branches.
- R3: never merge; produce clean branch; architect merges.
- R4: drift inspected, classified (CODE), reported; adopted only via
  architect-approved `vfs-integration` starting point.
- R5: stop-on-red; no self-waivers; no rerun shopping; session-interrupted
  runs re-run whole.
- R6: no self-close; no `*_VERIFIED` declaration; submit report + STOP.
- R7: one commit per step; message cites gates + rule compliance.
- R8: raw logs committed; SHA-256 full-length; `sha256sum -c` 100% OK;
  validators run natively on bash AND PowerShell 5.1.
- R9: artifacts under `kernel/logs/phase5/vfs/` + `kernel/docs/phase5/vfs/`;
  no shared file edits (main ledger, shared MANIFEST, shared validators,
  unrelated Cargo.toml).
- R10: own validators `tools/validate_phase5_vfs.{sh,ps1}`.
- R11: Cargo.lock change = only `veridian-vfs-proto 0.1.0` (architect-approved Q3);
  any other change => stop and ask.
- R12: all git/build/QEMU/fuzz from WSL; durable run-root on Windows fs.
- R13: markers data-verified; no unconditional PASS prints.
