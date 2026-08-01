# V3E Phase Summary — Gate D4 Authoritative Deterministic Model/Live ID-Mapping Contract Definition

Phase: Validation Integration V3E (docs/tools/evidence only; functional delta zero).
Base: 08e6615b048de8a2df106924c184fcf9a4974bf2 (V3D HEAD), branch validation-plane-b-rb1.

## Commits

* V3E-A `docs(validation): define authoritative deterministic model/live id-mapping contract`
* V3E-B `docs(validation): close V3E id-mapping contract evidence and verifiers`

## Contract inventory

| Contract Table | Rows | Purpose |
|---|---|---|
| contracts/D4-ID-MAPPING-CATALOGUE.tsv | 16 | every ID mapping class across model and live boundaries (all 10 directive-mandated classes plus epoch, delegation, driver, path and object identities) |
| contracts/D4-ALLOCATION-GENERATION-RULES.tsv | 13 | generation counters, increment/overflow semantics, reuse isolation, wraparound protection, reboot/recycle isolation |
| contracts/D4-STALE-HANDLE-MAP.tsv | 22 | stale/revoked/retired translation to exact live VfsError codes or CONTRACT-VIOLATION/FATAL-INFRASTRUCTURE |
| contracts/D4-INTERFACE-SPEC.tsv | 10 | trait and DTO interface definitions (D4-IF-001..010, byte-verbatim aligned with V3C D4-REQUIRED-ID-INTERFACE.tsv) |
| surfaces/V3E-ID-SURFACE-INVENTORY.tsv | 17 | pinned-commit L0/L1 file set, ID declarations, counters, capacities, 40-variant error domain |

## Verification

* Positive verifier `tools/verify-d4-contract.py`: **20/20 PASS** (V3E-C01..C20), run authentically
  both with the decision INCOMPLETE and after the CONTRACT-COMPLETE closeout flip.
* Standalone schema verifier `tools/verify-d4-schemas.py`: PASS (5 governed tables).
* Authentic negative matrix `tools/run-d4-negative-controls.py`: **25/25 rejected** with expected
  gates; each control copytrees the committed V3E plus its read-only V3C and V3D authorities into
  a temp sandbox, applies a real mutation (before/after sha256 recorded), and runs the copied verifier.
* Preflight evidence includes the V3C verifier (45/45 PASS) and the V3D verifier (20/20 PASS),
  proving V3C/V3C-RB1/V3D authority intact at the V3E baseline.

## Key L0-anchored design decisions

* The live VfsError domain (error.rs, 40 variants, re-derived by the verifier at the pinned
  commit) contains NotFound (-1) and PermissionDenied (-2) but no BadFileDescriptor or
  StaleHandle variants.  The schema records the honest alignment BadFileDescriptor -> InvalidFd
  (-15) and StaleHandle -> BadHandle (-17); translations use only variants that exist.
* Divergent live counter semantics are recorded as facts, not normalized away: MountRegistry
  uses wrapping_add, NamespaceTable saturates, all other counters use checked arithmetic;
  VAL-INV-036 forbids deriving identity from any counter arithmetic or positional slot index.
* V3C D4-IF-003 named the stale-error catalogue as a D4 obligation; D4-STALE-HANDLE-MAP rows
  D4-SHM-004 (Revoked at claim scope) and D4-SHM-005 (PermissionDenied at credential-evaluation
  scopes) discharge it.

## Evidence

Six tracked five-file tuples under `logs/` (VAL-INV-040/041): v3e-preflight, v3e-source-survey,
v3e-schema-verification, v3e-positive-verifier, v3e-negative-controls, v3e-manifest-closure.
`LOG_HASHES.sha256` = `EVIDENCE-INDEX.tsv` paths = `git ls-files V3E/logs/**` minus manifest
files. `TOOLS_HASHES.sha256` covers all eight V3E tools. No `__pycache__`/`*.pyc` (VAL-INV-044).

## Invariants preserved

* VAL-INV-002: based strictly on 08e6615b.
* VAL-INV-005: Plane B remains BLOCKED (D3 and D4 implementations outstanding).
* VAL-INV-010: L0/L1/L2 separation enforced (V3E-C16); L2 rows claim no live spans.
* VAL-INV-036: no raw numeric cast or positional index substitutes for the authoritative
  ID mapping contract (V3E-C11); counter-backed classes bound to allocation rules.
* VAL-INV-040/041/044/048: evidence tuples, exit integrity, pycache hygiene, canonical ZIP modes.

## Decisions (V3E-DECISION.tsv)

* D4 id-mapping contract definition: **CONTRACT-COMPLETE**.
* D4 id-mapping implementation: NOT AUTHORIZED.
* Validation Plane B: BLOCKED.
* Validation V3 implementation: NOT AUTHORIZED.
* Next authorized phase: adversarial adjudication only.

STOP CONDITION: do not proceed to Plane B unblocking or RealVfsAdapter implementation.
Wait for formal adversarial adjudication.
