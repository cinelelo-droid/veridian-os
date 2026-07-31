# V3D Phase Summary — Gate D3 Authoritative Normalized Live-VFS Snapshot Contract Definition

Phase: Validation Integration V3D (docs/tools/evidence only; functional delta zero).
Base: c64c4f9a13fcca95a151d569c609b5b745741ff8 (V3C-RB1.R1 HEAD), branch validation-plane-b-rb1.

## Commits

* V3D-A `docs(validation): define authoritative normalized live-vfs snapshot contract`
* V3D-B `docs(validation): close V3D snapshot contract evidence and verifiers`

## Contract inventory

| Contract Table | Rows | Purpose |
|---|---|---|
| contracts/SNAPSHOT-STATE-COMPONENTS.tsv | 38 | live VFS state component mapping across all 17 pinned source files |
| contracts/SNAPSHOT-NORMALIZATION-RULES.tsv | 24 | volatile field scrubbing and canonicalization |
| contracts/SNAPSHOT-OBSERVATION-POINTS.tsv | 10 | consistency observation boundaries (VAL-INV-035 anchored) |
| contracts/SNAPSHOT-DIFFERENTIAL-RULES.tsv | 14 | equivalence predicates, one per sanctioned snapshot section |
| contracts/D3-SNAPSHOT-INTERFACE-SPEC.tsv | 10 | trait and DTO interface definitions (D3-IF-001..010, V3C-aligned) |
| surfaces/V3D-SOURCE-INVENTORY.tsv | 17 | pinned-commit L0/L1 file set and type inventory |

## Verification

* Positive verifier `tools/verify-d3-contract.py`: **20/20 PASS** (V3D-C01..C20), run authentically
  both with the decision INCOMPLETE and after the CONTRACT-COMPLETE closeout flip.
* Standalone schema verifier `tools/verify-d3-schemas.py`: PASS (6 governed tables).
* Authentic negative matrix `tools/run-d3-negative-controls.py`: **25/25 rejected** with expected
  gates; each control copytrees the committed V3D plus its read-only V3C authority into a temp
  sandbox, applies a real mutation (before/after sha256 recorded), and runs the copied verifier.
* Preflight evidence includes a full V3C verifier run (45/45 PASS) proving V3C/V3C-RB1
  authority intact at the V3D baseline.

## Evidence

Six tracked five-file tuples under `logs/` (VAL-INV-040/041): v3d-preflight, v3d-source-survey,
v3d-schema-verification, v3d-positive-verifier, v3d-negative-controls, v3d-manifest-closure.
`LOG_HASHES.sha256` = `EVIDENCE-INDEX.tsv` paths = `git ls-files V3D/logs/**` minus manifest
files. `TOOLS_HASHES.sha256` covers all eight V3D tools. No `__pycache__`/`*.pyc` (VAL-INV-044).

## Invariants preserved

* VAL-INV-002: based strictly on c64c4f9a.
* VAL-INV-005: Plane B remains BLOCKED (D3 implementation and D4 outstanding).
* VAL-INV-010: L0/L1/L2 separation enforced (V3D-C16); L2 rows claim no live spans.
* VAL-INV-035: no observation point requires post-state the source deletes before the point
  (V3D-C13; pre-delete anchor SOP-006, closed deletion-event vocabulary).
* VAL-INV-040/041/044/048: evidence tuples, exit integrity, pycache hygiene, canonical ZIP modes.

## Decisions (V3D-DECISION.tsv)

* D3 snapshot contract definition: **CONTRACT-COMPLETE**.
* D3 snapshot capture implementation: NOT AUTHORIZED.
* D4 id-mapping contract: BLOCKED.
* Validation Plane B: BLOCKED.
* Validation V3 implementation: NOT AUTHORIZED.
* Next authorized phase: D4 authoritative id-mapping contract-definition only.

STOP CONDITION: do not proceed to D4 implementation or Plane B unblocking.
Wait for formal adversarial adjudication.
