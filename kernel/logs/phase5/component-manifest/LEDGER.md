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

### PHASE-A-DESIGN-APPROVED
- **Class:** Architect approval (Phase A → Phase B gate cleared).
- **Decision:** `PHASE5_C4_DESIGN_APPROVED` — all 5 open questions (Q1-Q5) adjudicated.
- **Commit:** `4d9c010` — DESIGN.md moved to `kernel/docs/phase5/component-manifest/DESIGN.md`,
  SANDBOX-DRIFT-1 report recorded.
- **Status:** CLOSED — Phase B authorized.

### SANDBOX-DRIFT-1-REPORTED
- **Class:** R4 evidence-only drift report (not adopted).
- **Sandbox commit inspected:** `12d9ae2d` — README.md +22 lines, no code changes.
- **Artifact:** `kernel/logs/phase5/component-manifest/SANDBOX-DRIFT-1.md`
- **Status:** CLOSED — reported per R4, not adopted (evidence-only).

### PHASE-B-STEP2-PORT-CRATES
- **Class:** Phase B deliverable (7 production crates ported).
- **Commit:** `fc90cfe` — 7 crates ported into `kernel/src/component/`:
  types, parse, validate, canonical, policy, lifecycle, update_assessment.
- **C-6:** `Cargo.lock` +78 lines (sha2 tree: 9 packages), 0 deletions. Only
  authorized addition (architect Q2).
- **Status:** CLOSED — kernel `cargo check` passes.

### PHASE-B-STEP3-HOST-TESTS
- **Class:** Phase B deliverable (649 host tests mounted, all pass).
- **Commit:** `9cbc66a` — host test harness at `kernel/tests/phase5-component-manifest/`.
- **Tests:** 196 inline + 453 integration = 649 total, 0 failures.
- **Corpus:** 610 corpus files + golden vectors copied from sandbox.
- **Status:** CLOSED — all 649 tests pass.

### PHASE-B-STEP4-FUZZ-HARNESSES
- **Class:** Phase B deliverable (libfuzzer harnesses added).
- **Commit:** `6c4a8c3` — two fuzz harnesses at `kernel/tests/phase5-component-manifest/fuzz/`:
  `fuzz_parse` (parser panic-freedom) and `fuzz_validate` (full pipeline).
- **Verification (CLARIFICATION 2):** Extended to gate: >=1M runs OR 300s per harness.
  - fuzz_parse: 907,238,401 runs in 301s, 0 panics.
  - fuzz_validate: 867,037,356 runs in 301s, 0 panics.
  - Raw logs: `kernel/logs/phase5/component-manifest/fuzz/fuzz_{parse,validate}_300s.log`
  - Stats: `kernel/logs/phase5/component-manifest/FUZZ-STATS.md`
- **Status:** CLOSED — both harnesses >>1M runs, 0 panics.

### PHASE-B-STEP5-CONSUMER-VALIDATOR
- **Class:** Phase B deliverable (boot-time consumer + validator skeleton).
- **Commit:** `eab80b6` — `kernel/src/component/validator.rs` + `consumer.rs`.
- **Validator:** ManifestError enum with `reason()` pattern, all §5.2/§5.3 invariants.
- **Consumer:** `consume()` entry point (§4.2 skeleton), fail-closed, no alloc.
- **Tests:** 28 new unit tests (all pass). Total: 677 tests, 0 failures.
- **Status:** CLOSED — skeleton complete; full spawn pipeline gated on Phase 6.

### PHASE-B-STEP6-GATE-EXECUTION (CLARIFICATION 1: numbering error)
- **Class:** Phase B gate execution (was folded into Step 7 commit, not separately committed).
- **Original plan:** "Create validators + run all gates (649 tests, WS4-CANON-1, C-6)"
- **What happened:** Validators were created in Step 5; gates were run and results
  verified but folded into the Step 7 final-report commit (`28421d6`) without a
  separate Step 6 commit. This is a **numbering error (c)**: the work was done
  but the commit numbering skipped 6.
- **Resolution:** Documented here. No separate commit needed — the gate results
  are recorded in the PHASE-B-GATE-SUMMARY below and in the Step 7 commit.
- **Status:** CLOSED — numbering error documented and corrected.

### PHASE-B-GATE-SUMMARY
- **WS4-CANON-1:** 23/23 GREEN (from phase5-recon, unchanged).
- **C-6:** `Cargo.lock` +78 lines (sha2 only), 0 deletions. Compliant.
- **Host tests:** 684 pass (231 lib + 453 integration), 0 failures.
- **Fuzz (CLARIFICATION 2):** 907M + 867M runs (301s each), 0 panics. Gate: >=1M OR 300s.
- **Kernel `cargo check`:** passes (warnings only, no errors).
- **Policy invariants (CLARIFICATION 3):** all 8 mapped to validator
  functions and unit-tested; only invariant 8 (boundedness) is on an
  executable path. Invariants 1, 3, 4, 6, 7 are not constructible from
  parser output in Phase 5; 2 and 5 are implemented-not-wired.
  See INVARIANT-MAP.md.
- **consume() fail-closed (CLARIFICATION 3):** proven pure, no state on Err; see INVARIANT-MAP.md.
- **Status:** ALL PHASE-B GATES GREEN (build, host tests, fuzz, `x86_64-unknown-none` check). These gates do **not** cover policy-invariant enforcement: `validator.rs` is implemented and unit-tested but is not on the `consume()` path. See *Deferment debt - Phase 5 / C4* at the end of this file and the Status column of `INVARIANT-MAP.md`.

### CLARIFICATION-RESOLUTION
- **CLARIFICATION 1 (missing Etapa 6):** Numbering error (c). Step 6 work (gate
  execution) was done but folded into Step 7 commit. Documented in STEP6 entry above.
- **CLARIFICATION 2 (fuzz below minimum):** Extended both harnesses to 301s each
  (907M + 867M runs). Raw logs + FUZZ-STATS committed.
- **CLARIFICATION 3 (consume() fail-closed):** Added IPC allowlist validator
  (invariant #7), 4 fail-closed negative tests, no-state-on-error proof in
  consumer.rs docs, INVARIANT-MAP.md with full 8-invariant mapping + deferral
  boundary documentation.


## Deferment debt - Phase 5 / C4 (Option B, decided 2026-09-01)

Scope decision: `kernel/docs/phase5/component-manifest/PHASE5-C4-SCOPE-DECISION.md`.
State vocabulary: see the *State vocabulary* note in `INVARIANT-MAP.md`.
The 8 policy invariants of `DESIGN.md` §5.2 are **not** applied by Phase 5;
`validator.rs` is implemented and unit-tested but is not on the `consume()` path.

| Inv | State (2026-09-01) | Phase 6 trigger |
|-----|--------------------|-----------------|
| 1 | NOT YET CONSTRUCTIBLE (see `INVARIANT-MAP.md` row 1) | multi-component model of `DESIGN.md` §3 (Identity, CapGrantSet, BootSet aggregation) |
| 2 | IMPLEMENTED - NOT WIRED (ELF image hash) | Phase 6 initramfs: ELF image available for hashing; then call from `consume()` |
| 3 | NOT YET CONSTRUCTIBLE (see row 3) | multi-component model, §3 |
| 4 | NOT YET CONSTRUCTIBLE (see row 4) | multi-component model, §3 |
| 5 | IMPLEMENTED - NOT WIRED (rights closure at spawn) | Phase 6 spawn path; **F-16 must be resolved first** (mint mask vs `validate_rights_subset` reject) |
| 6 | NOT YET CONSTRUCTIBLE (see row 6) | multi-component model, §3 |
| 7 | NOT YET CONSTRUCTIBLE (see row 7) | multi-component model, §3 |
| 8 | APPLIED | none - inherent to bounded parsing, already on the `consume()` path |

Additional Phase 6 prerequisites carried from the C4 audit:

- **F-16** - `Capability::mint` masks rights while `validate_rights_subset` rejects them.
  Divergent semantics; final semantics deferred to Phase 6. Analysis in the scope-decision document.
- **F-17a** - `consumer.rs:167,171` **previously** mapped every semantic rejection of `validate_manifest_v2/v3`
  to `ManifestError::InternalInvariant`, a variant documented at `validator.rs:74` as
  "should never happen". **REPAIRED 2026-09-01 (shard REP08):** `consumer.rs` now maps Schema V2
  rejection to `ManifestError::ServiceDependencyRejected` and Schema V3 rejection via
  `map_v3_rejection` (wildcard-free exhaustive `match`). `InternalInvariant` is no longer
  produced by `consumer.rs`; its only producer is `validator.rs:173`, where the
  "should never happen" doc comment is again accurate.
- **F-15/3b** - SHA-256 recomputation over the manifest body remains DEFERRED;
  Phase 5 verifies framing (magic + version) only.

Provenance: audit shards P02, P03, T5, REP01-REP05; raw captures in `phase5-audit-out/`.


### Follow-up residues after REP08 (recorded 2026-09-01)

- **F-17c** - `consumer.rs` collapses every `ParseError` from
  `parse_manifest_document_default` into `ManifestError::ManifestTruncated`,
  discarding `ParseErrorKind`/`SourceLocation`. Repairable; requires the
  `ParseErrorKind` taxonomy (`parse/error.rs:77`) to be mapped explicitly.
  Outside closure condition 2. **Phase 6 prerequisite.**
- **F-19b** - the reproduction procedure is documented in `TC/src/lib.rs:15-20`
  as "standalone workspace + neutral CWD": the test crate has its own
  `[workspace]` and tests run from a neutral CWD to avoid inheriting
  `.cargo/config.toml`'s `build-std` setting. This is correct and sufficient.
  The earlier finding mischaracterised the docs as "neutral CWD + build-std"
  and is **withdrawn**. The operative discriminator (manifest path, not CWD
  alone) was confirmed in REP08/Z4.2: `cargo test --manifest-path
  kernel/Cargo.toml` fails with `error[E0152] duplicate lang item
  panic_impl`, while `cargo test --manifest-path
  kernel/tests/phase5-component-manifest/Cargo.toml` passes (232 + 453 = 685,
  0 failures).
- **R-15** - the Schema V2 mapping uses a total-collapse closure
  (`map_err(|_| ...)`) and therefore has no compiler-enforced exhaustiveness,
  unlike V3. `ServiceDependencyValidationError` **is** publicly re-exported
  (`validate/mod.rs:44`), so a symmetric exhaustive `match` is available and
  cheap. Optional repair, does not block closure.
- **R-14** - no end-to-end proof that a real V3 rejection reaches the new
  variant: that requires a manifest fixture and a caller for `consume()`,
  neither of which exists before Phase 6.
- **R-13** - the per-variant producer census (shard REP07/Y2) is incomplete:
  the negative filter matched only the `mod tests` declaration line and the
  listing was truncated. Counts are not citable; the enum text is.
- **D-5** - cosmetic: `map_v3_rejection` sits between two `use` statements in
  `consumer.rs`. Compiles and passes; reposition when convenient.

Battery after REP08: 232 lib + 453 integration = 685 host tests, 0 failures
(verbatim `test result:` lines in `phase5-audit-out/REP09-battery.txt`).
Bare-metal `cargo check --target x86_64-unknown-none`: clean, 0 errors.
