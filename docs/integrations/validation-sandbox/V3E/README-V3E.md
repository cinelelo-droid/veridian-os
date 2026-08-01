# Validation Integration V3E — Gate D4 Authoritative Deterministic Model/Live ID-Mapping Contract

Phase V3E is a docs/tools/evidence-only phase based strictly on commit
08e6615b048de8a2df106924c184fcf9a4974bf2 (V3D HEAD) on branch
validation-plane-b-rb1.  Functional code delta is zero: no production Rust
code is authored, and no prior phase artefact (V3C, V3C-RB1, V3D) is
modified.

## What this contract defines

How every model identifier maps deterministically to and from live VFS
identifiers, across six normative surfaces:

| Surface | Rows | Role |
|---|---|---|
| contracts/D4-ID-MAPPING-CATALOGUE.tsv | 16 | every ID mapping class: primary keys, directionality, generation class, live owners |
| contracts/D4-ALLOCATION-GENERATION-RULES.tsv | 13 | generation counters, increment/overflow semantics, reuse and wraparound rules, reboot/recycle isolation |
| contracts/D4-STALE-HANDLE-MAP.tsv | 22 | stale/revoked/retired translation to exact live VfsError codes or CONTRACT-VIOLATION/FATAL-INFRASTRUCTURE |
| contracts/D4-INTERFACE-SPEC.tsv | 10 | D4-IF-001..010 trait and DTO obligations, byte-verbatim aligned with V3C D4-REQUIRED-ID-INTERFACE.tsv |
| schemas/D4-SCHEMAS.json | 5 tables | strict schemas, closed enums, canonical serialization |
| surfaces/V3E-ID-SURFACE-INVENTORY.tsv | 17 | pinned-commit L0/L1 ID surface facts (re-derived by the survey tool) |

## Authority model (VAL-INV-010)

* L0: git facts at the pinned target commit 7d459be6 (file set and blob shas).
* L1: deterministic source-derived facts recorded by tools/survey-d4-sources.py
  (authority ids V3E-SURVEY-<blob8>), plus sanctioned V3C SOURCE-SURFACE ids.
* L2: contract judgments (L2-D4-CONTRACT-JUDGMENT).  L2 rows never assert
  live symbol spans.

## Directive token alignment (honesty note)

The phase directive named four example stale-translation codes: NotFound,
BadFileDescriptor, StaleHandle, PermissionDenied.  The live VfsError domain
(error.rs, 40 variants, re-derived by the survey and by verifier check
V3E-C13) contains NotFound (-1) and PermissionDenied (-2) but has no
BadFileDescriptor or StaleHandle variants.  Per the L0-before-directive
rule, schemas/D4-SCHEMAS.json records the alignment BadFileDescriptor ->
InvalidFd (-15) and StaleHandle -> BadHandle (-17), and D4-STALE-HANDLE-MAP
rows translate stale conditions only through variants that actually exist
in the pinned source.

## VAL-INV-036 enforcement

No raw cast of a numeric value, and no positional index, substitutes for
the authoritative ID mapping contract: verifier check V3E-C11 scans every
normative artefact for cast patterns and positional-substitution patterns,
and every counter-backed mapping class is bound to an allocation-generation
rule that names the authoritative registry mechanism.  Internal slot
indices (security context slots, fd slots, delegation/delivery/open-file
slots) are recording media only; identity is always the mapped key.
Divergent live counter semantics (MountRegistry wrapping_add,
NamespaceTable saturating advance) are recorded as L1 facts and
contractually forbidden from serving as identity sources.

## Verification

* tools/verify-d4-contract.py: checks V3E-C01..V3E-C20; exit 0 only at 20/20.
* tools/verify-d4-schemas.py: standalone strict schema check.
* tools/run-d4-negative-controls.py: authentic mutation matrix (sandboxed
  copies, real byte mutations, copied verifier, expected-gate rejection).

## Invariants preserved

VAL-INV-002 (strict baseline), VAL-INV-005 (Plane B BLOCKED until D1-D4 all
PASS), VAL-INV-010 (L0/L1 vs L2 separation), VAL-INV-036 (no cast or
positional-index identity substitutes), VAL-INV-040/041 (five-tuple
evidence and exit-code integrity), VAL-INV-044 (no pycache/pyc),
VAL-INV-048 (canonical ZIP modes).

## Stop condition

D4 contract completion is not implementation authorization.  Do not proceed
to Plane B unblocking or RealVfsAdapter implementation.  Wait for formal
adversarial adjudication.
