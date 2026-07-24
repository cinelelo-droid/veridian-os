# D2 Contract Decision (regenerated at V3C.R1)

**D2 contract definition: CONTRACT-COMPLETE.**
**D2 implementation: NOT COMPLETE and NOT AUTHORIZED.**

The distinction is mandatory: a complete, authoritative, internally
consistent, schema-valid contract with no implementation choice left to
invent is not the same as an implemented adapter. V3C defined the
contract; V3C.R1 corrected its normative tables, resolved the two
semantic contradictions, and made schema integrity a verifier gate.

## What V3C.R1 repaired

- ACTOR-RIGHTS-CONTRACT.tsv: the three short rows now have exactly 11
  cells with separate fallback_policy / id_dependency /
  verification_obligation fields (FORBIDDEN fallback policies; D4-IF-001/
  002/003; ACT-01..ACT-06 obligations all present).
- VFS-FAULT-POINTS.tsv: the three short rows now have exactly 12 cells;
  FP-VFS-002/003/004 name exact future hooks, pure operation-name
  applicability lists, state (not rollback) in the mutation-state field,
  explicit YES/NO rollback rules, outcome/classification (not snapshot)
  in expected_model_outcome, state in expected_snapshot, defined retry,
  and terminal classifications from the exact enum.
- FP-VFS-002 semantics: Resolution A — INJECTED-FAULT-NO-MUTATION,
  grounded in the canonical fault controller (FaultDecision::Fail at a
  PreCommitRollbackRequired FaultPointId with zero mutations; compared as
  InjectedFault metadata; exact retry under FailAtOccurrence). The
  contradiction (after-admission injection pretending a natural admission
  failure) is removed and verifier-enforced as invariant C16/RAC-FLT-03.
- ROLLBACK-COMMIT-POINTS.tsv: SetProcessCreds now has exactly 12 fields
  with the contracted values and C1-SINGLE-MUTATION-ATOMIC.
- SetupSecurityContext rollback authority: the invalid claim that
  synchronous execution grants the adapter slot/counter rollback is
  removed across OPERATION-MAPPING, ROLLBACK-COMMIT-POINTS,
  VFS-FAULT-POINTS/CONTRACT and the contract rules; the contract now
  states NO public rollback API, REQUIRES-INSTRUMENTATION with the named
  future transactional/checkpoint surface, and MUST-NOT-access-internals.
- IGNORED-FIELDS: three distinct verifier-checked counts (16 grouped
  rows / 32 atomic fields / 17 verification obligations) replace the
  unsupported "17 fields" claim; atomic counts are a committed column,
  two derived from SOURCE-SURFACE.json.
- SOURCE-SURFACE.json + SOURCE-SURFACE.sha256 committed at the pinned
  commits (deterministic formatting; verified from Git reconstruction and
  audit ZIP extraction); the verifier consumes the committed file (C15).
- CONTRACT-SCHEMAS.json defines exact headers, required cells, unique
  columns and enum domains for all 12 normative TSVs; the verifier parses
  strictly (no silent dict(zip) acceptance of malformed rows).

## Evidence of contract completion

- Strict verifier: positive PASS 16/16 (C1–C16), exit 0.
- Sixteen negative controls each reject with the expected check:
  missing operation (C1), missing opcode (C2), missing error (C3),
  duplicate rule id (C12), unresolved D3 dep (C8), unresolved D4 dep (C9),
  forbidden TBD (C12), short actor row (C12), long rollback row (C12),
  short/shifted fault row (C12), blank verification obligation (C12),
  invalid commit classification (C13), unknown operation in fault
  applicability (C14), missing terminal classification (C12), incorrect
  SOURCE-SURFACE commit (C15), after-admission semantic contradiction
  (C16).
- 42 contract rules (incl. RAC-FLT-03 after-admission invariant); 12/12
  operations; 18/18 opcodes; 40/40 errors exactly once; 12/12 outcomes;
  5 fault points; 12/12 rollback classifications; 10 D3-IF + 10 D4-IF
  interfaces.

## What remains blocked and why

- **D3 = FAIL** — the required snapshot interface (D3-IF-001..010) is
  specified, but no authoritative normalized snapshot contract exists;
  test helpers, debug dumps and trace DTOs are insufficient.
- **D4 = FAIL** — the required ID-mapping interface (D4-IF-001..010) is
  specified, but no authoritative deterministic mapping exists; equal
  widths/casts are insufficient; D4-IF-010 (object-id class) unresolved.
- **Plane B = BLOCKED** (requires all four PASS).
- **Validation V3 implementation = NOT AUTHORIZED.**

## Authorization boundary after V3C.R1

Next authorized phase: **D3 normalized snapshot contract definition**.
Explicitly NOT authorized: RealVfsAdapter implementation, model import,
root tests, validation CLI, ABI checker, V8, real/kernel transport,
marking Plane B passed, beginning D3 implementation.
