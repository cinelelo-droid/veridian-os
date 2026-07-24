# D2 Contract Decision

**D2 contract definition: CONTRACT-COMPLETE.**
**D2 implementation: NOT COMPLETE and NOT AUTHORIZED.**

The distinction is mandatory: a complete, authoritative, internally
consistent contract with no implementation choice left to invent is not
the same as an implemented adapter. V3C achieved the former and
deliberately did not attempt the latter.

## Evidence of contract completion

- Normative contract `REAL-VFS-ADAPTER-CONTRACT.md/.tsv` — 41 rules with
  stable unique IDs (RAC-SCOPE/OP/OUT/ACT/FLT/RB/DET/D3/D4/IGN/STA),
  each with source rationale, affected operations, required behavior and
  verification obligation.
- All 12 model operations mapped exactly (`OPERATION-MAPPING.tsv`, no
  placeholders; blocked rows name exact D3/D4 dependencies).
- All 18 live opcodes classified (`LIVE-ONLY-OPCODE-POLICY.tsv`: 15
  live-only policies + 3 mapped; six delivery opcodes each individual).
- All 40 `VfsError` variants mapped exactly once and all 12 model
  outcomes covered (`OUTCOME-ERROR-MAPPING.tsv`).
- Actor/rights, fault-point, rollback/commit-point, determinism and
  ignored-field contracts complete (companion TSVs/MDs).
- D3/D4 dependency interfaces fully specified
  (`D3-REQUIRED-SNAPSHOT-INTERFACE.tsv` 10 interfaces;
  `D4-REQUIRED-ID-INTERFACE.tsv` 10 interfaces) with the hard gate: D2
  implementation cannot begin until D3/D4 supply their interfaces
  authoritatively.
- Verifier: positive run PASS 11/11 (`logs/v3c-verify-positive`, exit 0);
  seven negative controls each reject with the expected check
  (missing operation → C1; missing opcode → C2; missing error → C3;
  duplicate rule id → C6; unresolved D3 dep → C8; unresolved D4 dep → C9;
  forbidden TBD → C7).

## What remains blocked and why

- **D3 = FAIL.** The contract specifies the snapshot interface it
  requires (fields, ordering, terminal/delivery/epoch visibility, digest,
  version) but the authoritative normalized snapshot itself does not
  exist. A test helper, debug dump or trace DTO is insufficient (V3B D3
  audit). RAC-D3-01 is BLOCKED-ON-D3.
- **D4 = FAIL.** The contract specifies the ID-mapping interface it
  requires per class (lookup direction, scope, creation/retirement,
  stale behavior, generation, serialization, collision, error) but the
  authoritative deterministic mapping does not exist; the model object-id
  class question (D4-IF-010) is unresolved. Equal widths/casts are
  insufficient (V3B D4 audit). RAC-D4-01/02 are BLOCKED-ON-D4.
- **Plane B = BLOCKED** (requires D1 PASS ∧ D2 PASS ∧ D3 PASS ∧ D4 PASS;
  D2's implementation pass is itself gated on D3/D4).
- **Validation V3 implementation = NOT AUTHORIZED.**

## Authorization boundary after V3C

Next authorized phase: **D3 normalized snapshot contract definition**
(the next item of the D2–D4 contract-definition sequence authorized by
V3B). Explicitly NOT authorized: RealVfsAdapter implementation, model
import, root tests, validation CLI, ABI checker, V8, real/kernel
transport, marking Plane B passed.
