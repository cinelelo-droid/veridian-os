# Validation Plane B — Post-VFS Re-Audit Decision

Re-audit base: `7d459be6b6fc12d21cf55dab697d3dff1cd805b2` (VFS-1D final),
branch `validation-plane-b-readiness`. The four mandatory activation
conditions were audited INDEPENDENTLY; D1 completion was NOT assumed to
satisfy D2–D4. Machine-readable: `D1-D4-DECISION.tsv`.

## Decisions

| condition | verdict | one-line basis |
|---|---|---|
| **D1** — final live VFS checkpoint exists | **PASS** | VFS-1D checkpoint exact and committed: 17/17 canonical files vs c04034e, 18 opcodes, six delivery opcodes, COPY/MOVE, HandleDeliveryId/states, 1169 tests + 1 doctest, in-process transport; real/kernel transport absent as a recorded boundary |
| **D2** — exact RealVfsAdapter contract | **FAIL** | only an empty marker trait exists (canonical source, not integrated); no authoritative operation/outcome/fault/rollback/snapshot/epoch/determinism/ignored-field mapping |
| **D3** — authoritative normalised live-VFS snapshot contract | **FAIL** | only raw getters, test tuples, rights-at-open fields, a generic trace DTO and model-only state exist; no normalisation guarantee |
| **D4** — deterministic model/live ID-mapping contract | **FAIL** | 16 ID classes: shared-width classes have no contract; 9 live classes and 1 model class have no counterpart; only cast-based test mocks exist |

## Plane B verdict

```
Plane B = BLOCKED
(D1 PASS, D2 FAIL, D3 FAIL, D4 FAIL — unblocking requires all four PASS)
Validation V3 implementation = NOT AUTHORIZED
```

## What is authorized next

Because D1 passed while D2–D4 failed, the rules authorize ONLY the next
**contract-definition sequence** — NOT model/test import:

1. **D2 contract definition:** author an authoritative RealVfsAdapter
   contract binding the canonical model's 12 operations to the live 18
   opcodes at this checkpoint (operation/outcome-error/fault/rollback/
   determinism/ignored-field policies), resolving the 15 unmapped live
   opcodes by explicit mapping or scoped exclusion.
2. **D3 contract definition:** author the authoritative normalised
   live-VFS snapshot contract (extraction from VfsServer public getters,
   included/excluded policy, canonical ordering/encoding, nondeterminism
   policy, version, digest semantics).
3. **D4 contract definition:** author the deterministic ID-mapping
   contract for all 16 ID classes (allocation/lifetime/reuse/generation/
   collision/serialization/stale-error rules and cardinality proofs).

Explicitly NOT authorized by V3B:

- importing or implementing veridian-vfs-model, RealVfsAdapter,
  normalised snapshot code, the ID mapper, root VFS tests, the validation
  CLI, the ABI checker, V8, or real/kernel VFS transport;
- starting the Validation V3 implementation;
- marking Plane B as passed.

## Boundaries preserved by this re-audit

No validation model, root test, V8, kernel, real transport or hardening
path changed; the Generic Foundation (four crates) remains byte-exact vs
e2cf8307; the closed V3A/VFS evidence was not edited; functional delta = 0
(docs/integrations/validation-sandbox/V3B/** only).
