# Validation Integration V3C Summary

## Outcome

The authoritative RealVfsAdapter contract (D2) is DEFINED and FROZEN
against the committed VFS-1D live API (`7d459be…`) and the canonical
Validation model (`e2cf8307…`). Contract definition only — no
implementation, no import, functional delta = 0.

| item | value |
|---|---|
| base / branch | 2b15e90576b383626441c52978f412403e3c3a60 / validation-plane-b-readiness |
| V3C commit | docs(validation): define authoritative RealVfsAdapter contract — V3C/** only |
| contract rules (original count line) | 42 unique stable RAC-* rules in REAL-VFS-ADAPTER-CONTRACT.tsv (see verifier row above) |
| model operation coverage | 12/12 exactly mapped (OPERATION-MAPPING.tsv) |
| live opcode coverage | 18/18 (3 mapped + 15 policy; six delivery opcodes individual) |
| error/outcome coverage | 40/40 VfsError variants exactly once; 12/12 model outcomes covered |
| fault points | 5 canonical points; 2 implementable (adapter layer), 3 REQUIRES-INSTRUMENTATION with named future surfaces |
| rollback/commit coverage | 12/12 operations classified (C1/C2/C3); five failure categories distinguished |
| D3 dependency interfaces | 10 (D3-IF-001..010) — required snapshot interface; D3 still FAIL |
| D4 dependency interfaces | 10 (D4-IF-001..010) — required ID-mapping interface; D4 still FAIL |
| ignored-field policy | 16 grouped rows / 32 atomic fields / 17 verification obligations (COMPARE/NORMALIZE/IGNORE-WITH-PROOF/FORBIDDEN/D3-DEPENDENT/D4-DEPENDENT; counts deterministic and verifier-checked) |
| verifier (V3C.R1 strict) | positive PASS 16/16 (C1–C16: strict schemas, domains, cross-table integrity, pinned SOURCE-SURFACE provenance, after-admission invariant); 16/16 negative controls reject with expected checks |
| contract rules | 42 unique stable RAC-* rules (incl. RAC-FLT-03 after-admission invariant) |
| SOURCE-SURFACE | SOURCE-SURFACE.json + SOURCE-SURFACE.sha256 committed at pinned commits (7d459be / e2cf8307); deterministic; verified from Git reconstruction and audit ZIP |
| schemas | CONTRACT-SCHEMAS.json — exact headers/required cells/unique columns/enum domains for all 12 normative TSVs |
| **D2 contract decision** | **CONTRACT-COMPLETE** (implementation NOT authorized) |
| D3 / D4 | FAIL / FAIL |
| Plane B | **BLOCKED** |
| next authorized phase | D3 normalized snapshot contract definition |

## Material tools committed (TOOLS_HASHES.sha256)

- `tools/extract-sources.py` — pinned-commit fact extractor (sources.json)
- `tools/verify-d2-contract.py` — contract completeness verifier with
  mutation-based negative controls

## Evidence

self-describing captures in `logs/` (v3c-preflight-*, v3c-valsrc-*,
v3c-extract-sources, v3c-verify-positive, v3c-verify-negative-×7);
LOG_HASHES/EVIDENCE-INDEX/TOOLS_HASHES closed and verified.

## Artefacts

`validation-integration-v3c-evidence.patch`,
`validation-integration-v3c-final-cumulative.patch`,
`validation-integration-v3c-final-audit.zip`,
`validation-integration-v3c-log-bundle.zip`
(hashes/sizes in the final report; `C:\Users\leo1l\v3c-work\artefacts\`).
