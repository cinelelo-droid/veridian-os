# VFS Fault-Point Catalogue (normative companion to VFS-FAULT-POINTS.tsv)

Governing rules: RAC-FLT-01, RAC-FLT-02. Machine-readable twin:
`VFS-FAULT-POINTS.tsv`. The V3B audit found NO VFS-specific fault points;
this catalogue defines them authoritatively at adapter level WITHOUT
implementing them.

## The five canonical points (exhaustive — RAC-FLT-01)

| ID | point | implementable today? |
|---|---|---|
| FP-VFS-001 | BEFORE_REQUEST | YES — adapter layer (owns the call site) |
| FP-VFS-002 | AFTER_ADMISSION_BEFORE_MUTATION | REQUIRES-INSTRUMENTATION |
| FP-VFS-003 | AFTER_FIRST_MUTATION_BEFORE_COMMIT | REQUIRES-INSTRUMENTATION |
| FP-VFS-004 | AFTER_COMMIT_BEFORE_RESPONSE | REQUIRES-INSTRUMENTATION (collapses into FP-VFS-005 for single-mutation administrative ops) |
| FP-VFS-005 | AFTER_RESPONSE_BEFORE_SNAPSHOT | YES — adapter layer (owns the observation window) |

Every model operation names zero or more of exactly these five points
(verifier check C5; no other fault points exist).

## Instrumentation gaps (RAC-FLT-02)

The live typed handlers (`server.rs:3847-5068`) and allocation routines
(`security.rs:506-623`) expose NO hook between admission and mutation,
between first mutation and commit, or between commit and response.
Therefore:

- **FP-VFS-002** future surface: a per-handler admission-complete
  checkpoint in `crates/veridian-vfs-core/src/server.rs` handlers
  immediately before the first state write. Triggered behavior = clean
  semantic rejection identical to a natural admission failure; no rollback
  needed.
- **FP-VFS-003** future surface: checkpoints between the paired writes
  named per operation in `ROLLBACK-COMMIT-POINTS.tsv` (e.g. delivery
  record insert vs id advance; fd-table prepare vs commit; slot write vs
  counter advance). Rollback is MANDATORY: the instrumented
  implementation MUST restore the pre-operation state; expected outcome
  InternalError where the model arm admits it, else FATAL-INFRASTRUCTURE.
- **FP-VFS-004** future surface: response-assembly checkpoints for wire
  opcodes; handling = committed-mutation-with-lost-response per
  ROLLBACK-CONTRACT.md category C3 (reconcile via snapshot, never blind
  replay).

These points MUST NOT be claimed implementable or testable until the
named surfaces exist. FP-VFS-001 and FP-VFS-005 are implementable at the
adapter layer today (adapter-owned call site and observation window).

## Per-point contract elements

Each TSV row defines: stable FaultPointId; operation applicability (all
12 operations covered across the catalogue); live mutation state at the
point; rollback requirement; expected model outcome; expected snapshot;
retry/replay behavior; terminal/non-terminal classification.
