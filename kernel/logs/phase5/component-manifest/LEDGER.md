# C4 Component-Manifest — Campaign Ledger (neutral-dir, Phase A)

Campaign: C4 — Component Manifest
Worktree (assigned, NOT yet created): `veridian-c4-compman-wt`
Branch (assigned, NOT yet created): `phase5-component-manifest`
Sealed source (assigned, NOT available): `component-manifest-sandbox @ 5d3c1a46`
Architect-adjusted scope authorization: Phase A (DESIGN.md) without sandbox; Phase B suspended.

This ledger is maintained in a neutral directory (`C:\Users\leo1l\tmp\phase5_prep\c4\`)
because the assigned worktree/branch cannot be created: the sealed sandbox source
is absent from this system (see AVAILABILITY-1). Per R9 the canonical ledger location
is `kernel/logs/phase5/component-manifest/`; this neutral-dir ledger is a temporary
Phase-A artifact and MUST be reconciled into the canonical location once the worktree
is established at Phase B.

## Entries

### COMPONENT-MANIFEST-AVAILABILITY-1
- **Class:** Infrastructure blocker (sandbox unavailable on this system).
- **Discovered:** 2026-08-29, during setup verification (pre-Phase-A).
- **Evidence:**
  - `git -C <repo> cat-file -t 5d3c1a46` -> `fatal: Not a valid object name`.
  - `git for-each-ref` (all refs) contains no `refs/seals/*`, no `phase5-*` branch,
    no `component-manifest-sandbox` ref, no `phase5-reconciled`.
  - `git worktree list` contains no `veridian-c4-compman-wt`.
  - `git log --all -i --grep=component --grep=manifest` shows only Phase 3/Phase 4
    manifest-ledger commits; no commit matching `5d3c1a4*` (closest: `5d36c49`,
    unrelated R-2 WS4-CANON-1).
  - `git ls-remote --heads origin` hung (>60s) — remote network unreachable; could
    not confirm whether the sealed ref exists remotely but unfetched.
- **Root cause (architect adjudication):** Modelo B authorized worktrees on distinct
  systems; sandboxes may not be present on all. `component-manifest-sandbox` is not
  available on the C4 system (refs/objects missing).
- **Decision (architect):** Phase A (DESIGN.md) authorized WITHOUT sandbox inspection.
  DESIGN.md is grounded in (a) general component-manifest system knowledge, (b) the
  VeridianOS kernel's actual architecture (no_std, seL4-inspired capability-based,
  fail-closed boot discipline), and (c) the concept of the original auditor's
  `CM4C_EVIDENCE_MANIFEST.md` (file not present on this system; referenced as a
  concept only). Phase B (port of 8 crates into `kernel/src/component/`) is SUSPENDED
  pending two gates: (1) architect approval of DESIGN.md, and (2) the sealed sandbox
  `component-manifest-sandbox @ 5d3c1a46` becoming accessible on this system.
- **Rule compliance:** No worktree/branch/ref created (R1/R2/R3). No file written
  inside the repo (R9). No Cargo.lock/shared-file change (R10/R11/C-6). No self-close
  and no `*_VERIFIED` issued (R6). DESIGN.md is a design doc, not kernel code, so the
  WAIT RULE ("kernel code ONLY after architect approves DESIGN DOC") is respected.
- **Status:** OPEN — awaits (a) architect DESIGN.md approval and (b) sandbox
  availability to proceed to Phase B.

### PHASE-A-DESIGN-DRAFT-1
- **Class:** Phase A deliverable (draft, submitted for approval).
- **Artifact:** `C:\Users\leo1l\tmp\phase5_prep\c4\DESIGN.md`
- **Status:** Submitted for architect approval. NOT self-closed.
