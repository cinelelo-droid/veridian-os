# Validation Sandbox Integration — V0 Baseline

> **V0 is strictly documental.** This file records the verified state of both
> repositories at the moment integration analysis begins. It does **not** import
> code, modify manifests, alter CI, or touch prod / hardening code.
>
> Authoritative source for the Validation Sandbox in this integration:
> `validation-v7.3r7-final @ e2cf8307c5d952d06d2a2f751511cf4a827b1779`.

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

## 2. Last 5 commits per side

### 2.1 VeridianOS — `master`

| Hash | Date | Author | Subject |
|---|---|---|---|
| `c63927e` | 2026-07-17 | Leonardo Martins | docs: hand off I.3A post-init reliability corrective |
| `d50e7b5` | 2026-07-17 | Leonardo Martins | docs: record I.3B entry gate rejection |
| `0de6d36` | 2026-07-17 | Leonardo Martins | docs: close I.LC and adopt legacy validation policy |
| `e686246` | 2026-07-17 | Leonardo Martins | R0.2B-I.LC: derive A.1 AP targets from selected snapshot |
| `6affc24` | 2026-07-17 | Leonardo Martins | docs: hand off A.1 selected-target cardinality corrective |

### 2.2 Validation Sandbox — `validation-v7.3r7-final` (canonical)

| Hash | Date | Subject |
|---|---|---|
| `e2cf830` | 2026-07-14 | V7.3R7.11: transcript from the unified verified gate runner |
| `90fe1ee` | 2026-07-14 | phase V7.3R7.11: execute every gate through one verified process runner |
| `05d80b4` | 2026-07-14 | phase V7.3R7.11: execute every gate through one verified process runner |
| `d1e3b0a` | 2026-07-14 | phase V7.3R7.11: execute every gate through one verified process runner |
| `a2a6c83` | 2026-07-14 | phase V7.3R7.11: execute every gate through one verified process runner |

### 2.3 Validation Sandbox — `validation-v8-adapter-sdk @ 4a058aa` (reference)

- Head: `4a058aa` (2026-07-17) — `D-C-R — close V8B.2.R2B.R1 phase documentation`.
- Treated **only** as a secondary informational source in V0.
- Diff vs canonical: **+114 files / +36,138 / -564 lines**, but `RELEASE_NOTES.md`
  on the V8 branch explicitly marks **VFS integration: Not started** and the
  V8 limitations docs admit absent VFS / corpus / crypto provenance.

### 2.4 Validation Sandbox — `master @ 3aee093` (rejected)

- `V7.3R6: add audited FINAL_GATES.txt` — superseded by V7.3R7. Not used.

### 2.5 Validation Sandbox — detached `c9b88a7` (rejected, dirty)

- Working tree has uncommitted modifications **and deletions** to several V8B
  crates. Not pinned, not authoritative. Not read.

---

## 3. Sandbox provenance classes (used throughout V0)

| Class | Ref | Status |
|---|---|---|
| **Canonical** | `validation-v7.3r7-final @ e2cf830` | Sole authoritative pin |
| **Reference** | `validation-v8-adapter-sdk @ 4a058aa` | Informational only; no import |
| **Rejected** | dirty `c9b88a7`; `master @ 3aee093`; `validation-integration @ 629b0af` (separate product); `validation-v8-r2-lock-check @ 1cf1595` | Not used |

---

## 4. Pre-existing modifications in the main VeridianOS worktree

These are unowned and **must not be deleted, reset or imported** by V0:

| Path | State | Reason preserved |
|---|---|---|
| `.cargo/config.toml` | tracked, modified (added `-C no-redzone=yes`) | Required by the linearizable post-init admission handoff contract. |
| `docs/ring0/RING0_ROADMAP.md` | tracked, modified | Ring0 hardening handoff still in progress, paused. |
| `docs/ring0/R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md` | untracked | `NOT STARTED` handoff-only doc. |
| `docs/ring0/R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md` | untracked | `NOT STARTED` handoff-only doc. |

The new sibling worktree mounted on `validation-integration` does **not** carry
or rely on these modifications: integration starts from the same `c63927e` tree
HEAD, without diffing the dirty parent.

---

## 5. Protected / paused subsystems (must not be touched)

| Subsystem | Branch / files | State | Rule |
|---|---|---|---|
| SMP / AP bootstrap | `r02b-i3a*`, `r02bi3af*` | paused, rejected | Don't fix SMP in this round. |
| HPET temporary enable | `r02b-i3af0e-hpet-temp-enable` | handoff only | Don't import. |
| Linearizable post-init | `r02b-i3ar2-linearizable-admission` | handoff only | Don't import. |
| Locked tests | `kernel/tests/*` (pre-existing) | preserved | Don't relax. |
| Rejected branches | `r02bi3af0w-clean`, `r02bi3af-reviewed`, etc. | review only | Not in scope. |

---

## 6. Files NOT created by V0 (prohibited paths)

V0 declares and respects the following freeze **inside the target worktree**:

```
Cargo.toml
Cargo.lock
.cargo/
.github/
src/
crates/
kernel/
bootloader/
tools/
scripts/
tests/
ci/
.github/workflows/**
*.toml (workspace)
*_GATES.txt
*_LOCKED_TESTS.sha256
docs/ring0/**
```

V0 writes only under `docs/integrations/validation-sandbox/V0/`.

---

## 7. Verification commands run during V0

| Purpose | Command |
|---|---|
| Discover target branch existence | `git -C <veridian-os> rev-parse --verify --quiet refs/heads/validation-integration` |
| Create source worktree | `git -C <vsandbox> worktree add --detach <v7.3r7-source> e2cf830` |
| Create target worktree | `git -C <veridios> worktree add -b validation-integration <wt> c63927e` |
| Confirm clean trunk | `git -C <wt> status --short` (empty) |
| Compute V8-only diff | `git -C <vsandbox> diff --name-only e2cf830..4a058aa` |

The full commands run are listed in `RISKS-AND-BLOCKERS.md` (final report).
