# Validation Sandbox Integration — V0 Baseline

> V0.R1 reconciliation on top of V0 commit `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`.
> BASELINE.md is preserved against the V0 text except for three
> **factual corrections** required by V0.R1:
> (1) `crates/` (not `.crates/`) in §2 — preserves the typo fix from V0.R1;
> (2) `FINAL_GATES.txt` measurements → 422 lines / 15,603 bytes — was 425-lines reduction at V0, which is the line-count drift; the byte count reconciliation is a documented note;
> (3) the sandbox branches/heads are unchanged from V0.

V0 is strictly documentary. This file records the verified state of both
repositories at the moment V0 integration analysis began.

Authoritative source for the Validation Sandbox in this integration:
`validation-v7.3r7-final @ e2cf8307c5d952d06d2a2f751511cf4a827b1779`.

---

## 1. Repository roles

| Role | Path | Branch | HEAD | Status |
|---|---|---|---|---|
| **Integration target** (VeridianOS) | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os/` | `master` | `c63927e9c89fafd6459b513454129693ce4eff02` | dirty worktree (unowned, preserved) |
| **Source of truth** (Validation Sandbox) | `/mnt/c/Users/leo1l/veridian-validation-sandbox/` | `validation-v7.3r7-final` | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` | read-only via dedicated worktree |

Read-only artefacts produced at the start of Round 1:

| Artefact | Path |
|---|---|
| **Source worktree (detached, read-only)** | `/mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative` |
| **Target integration worktree (sibling)** | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-validation-worktree` |
| Target branch (created) | `validation-integration`, tip `c63927e9…` |

---

## 2. Canonical Sandbox top-level layout (verbatim at `e2cf830`)

```
Cargo.toml                                # 8 workspace members
Cargo.lock
ARCHITECTURE.md
INVARIANTS.md                             # 15 VFS invariants VFS-I001..VFS-I015
PHASE_STATUS.md                           # V7.3A–V7.3G CONCLUÍDO at e2cf830
README.md
RELEASE_NOTES.md
FINAL_GATES.txt                           # 422 lines / 15,603 bytes / sha256 339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836 (§6.2 of INVENTORY-SANDBOX.md)
LOCKED_TESTS.sha256                       # 3 sha256 digests (sha256 55517085ed9e4ff06f0e1eda41b48c38e07ab682f4cd75e803d2215aa5a1aeac)
src/lib.rs                                # one-line `// root`
tests/                                    # 6 root integration tests
tools/run-final-gates.ps1                 # self-checking gate runner
docs/                                     # 6 names: DESIGN_PRINCIPLES, FAULT_INJECTION, INTEGRATION_PLAN, MODEL_LIMITATIONS, TRACE_FORMAT, VFS_EVIDENCE_MATRIX
crates/                                   # 8 microcrates (verbatim names in INVENTORY-SANDBOX.md §3)
```

V0 had a `crates/` listing with `.crates/` typo; V0.R1 corrects it.

> Documentation Note. V0 §6.2 listed `FINAL_GATES.txt` as
> `15,665` bytes. The authoritative measurement at `e2cf830`
> (`git --git-dir=...show e2cf830:FINAL_GATES.txt > /tmp/...; wc -l -c`)
> yields **15,603 bytes**. The ground-truth value (15,603) supersedes
> the prior note; this §2 carries 15,603 forward.

---

## 3. Last 5 commits per side (unchanged from V0)

### 3.1 VeridianOS — `master`

| Hash | Date | Author | Subject |
|---|---|---|---|
| `c63927e` | 2026-07-17 | Leonardo Martins | docs: hand off I.3A post-init reliability corrective |
| `d50e7b5` | 2026-07-17 | Leonardo Martins | docs: record I.3B entry gate rejection |
| `0de6d36` | 2026-07-17 | Leonardo Martins | docs: close I.LC and adopt legacy validation policy |
| `e686246` | 2026-07-17 | Leonardo Martins | R0.2B-I.LC: derive A.1 AP targets from selected snapshot |
| `6affc24` | 2026-07-17 | Leonardo Martins | docs: hand off A.1 selected-target cardinality corrective |

### 3.2 Validation Sandbox — `validation-v7.3r7-final` (canonical)

| Hash | Date | Subject |
|---|---|---|
| `e2cf830` | 2026-07-14 | V7.3R7.11: transcript from the unified verified gate runner |
| `90fe1ee` | 2026-07-14 | phase V7.3R7.11: execute every gate through one verified process runner |
| `05d80b4` | 2026-07-14 | phase V7.3R7.11: execute every gate through one verified process runner |
| `d1e3b0a` | 2026-07-14 | phase V7.3R7.11: execute every gate through one verified process runner |
| `a2a6c83` | 2026-07-14 | phase V7.3R7.11: execute every gate through one verified process runner |

### 3.3 Validation Sandbox — V8 reference (`validation-v8-adapter-sdk @ 4a058aa`)

Reference only; never imported.

### 3.4 Rejected refs

`master @ 3aee093`; dirty `c9b88a7`; `validation-v8-r2-lock-check @ 1cf1595`; separate product `validation-integration @ 629b0af`.

---

## 4. Sandbox provenance classes (unchanged)

| Class | Ref | Status |
|---|---|---|
| **Canonical** | `validation-v7.3r7-final @ e2cf830` | Sole authoritative pin |
| **Reference** | `validation-v8-adapter-sdk @ 4a058aa` | Informational only; no import |
| **Rejected** | dirty `c9b88a7`; `master @ 3aee093`; `validation-v8-r2-lock-check @ 1cf1595`; `validation-integration @ 629b0af` | Not used |

---

## 5. Pre-existing modifications in the parent VeridianOS worktree (unchanged)

These are unowned and **must not** be deleted, reset, or imported by V0 or V0.R1:

| Path | State | Reason preserved |
|---|---|---|
| `.cargo/config.toml` | tracked, modified (added `-C no-redzone=yes`) | Required by the linearizable post-init admission handoff contract |
| `docs/ring0/RING0_ROADMAP.md` | tracked, modified | Ring0 hardening handoff still in progress, paused |
| `docs/ring0/R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md` | untracked | `NOT STARTED` handoff-only doc |
| `docs/ring0/R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md` | untracked | `NOT STARTED` handoff-only doc |

The integration worktree on `validation-integration @ c63927e`
**does not** carry these modifications; it mounts the underlying commit
immutably.

---

## 6. Protected / paused subsystems (unchanged)

| Subsystem | Branch / files | State |
|---|---|---|
| SMP / AP bootstrap | `r02b-i3a*`, `r02bi3af*` | paused, rejected |
| HPET temporary enable | `r02b-i3af0e-hpet-temp-enable` | handoff only |
| Linearizable post-init | `r02b-i3ar2-linearizable-admission` | handoff only |
| Locked tests | `tests/{replay,shrinking,fault_rollback}.rs` (canonical V7.3R7) | preserved |
| Rejected branches | `r02bi3af0w-clean`, `r02bi3af-reviewed`, etc. | review only |

---

## 7. Files NOT created by V0 or V0.R1 (prohibited paths)

```
Cargo.toml
Cargo.lock
.cargo/
.github/
src/
crates/        (? removed ".crates/" typo)
kernel/
bootloader/
tools/
scripts/
tests/
ci/
.github/workflows/**
*.toml (workspace)
*_GATES.txt (added by V0 in transcripts only — not new)
*_LOCKED_TESTS.sha256 (V0.R1 records verbatim from upstream; not new)
docs/ring0/**
```

V0 and V0.R1 write only under `docs/integrations/validation-sandbox/V0/`.

---

## 8. Verification commands run in V0 and V0.R1

| Purpose | Command |
|---|---|
| Discover target branch existence | `git -C <veridian-os> rev-parse --verify --quiet refs/heads/validation-integration` |
| Create source worktree | `git -C <vsandbox> worktree add --detach <v7.3r7-source> e2cf830` |
| Create target worktree | `git -C <veridios> worktree add -b validation-integration <wt> c63927e` |
| Confirm clean trunk | `git -C <wt> status --short` (empty) |
| Compute V8-only diff | `git -C <vsandbox> diff --name-only e2cf830..4a058aa` |
| Compute `FINAL_GATES.txt` exact line/byte | `git --git-dir=... show e2cf830:FINAL_GATES.txt > /tmp/...; wc -l -c /tmp/...` |
| Compute `FINAL_GATES.txt` cumulative sha256 | `sha256sum /tmp/...` |
| Verify doc scope | `git diff` over staged changes filtered to `docs/integrations/validation-sandbox/V0/` |
| Pre-commit `git diff --check` | `git -C <wt> diff --check HEAD` (and `--cached --check`) |
| Forbidden-phrase audit | `rg -n "<forbidden patterns>" docs/integrations/validation-sandbox/V0/`. Expected: empty |

The full command set is recorded in the V0.R1 commit message and in
this V0.R1 final response.
