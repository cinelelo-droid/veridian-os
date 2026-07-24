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
| contract rules | 46 unique stable RAC-* rules in REAL-VFS-ADAPTER-CONTRACT.tsv (incl. RAC-LIVE-01, RAC-REPLAY-01, RAC-TX-01, RAC-CLN-01) |
| model operation coverage | 12/12 exactly mapped (OPERATION-MAPPING.tsv) |
| live opcode coverage | 18/18 (3 mapped + 15 policy; six delivery opcodes individual) |
| error/outcome coverage | 40/40 VfsError variants exactly once; 12/12 model outcomes covered |
| fault points | 5 canonical points; 2 implementable (adapter layer), 3 REQUIRES-INSTRUMENTATION with named future surfaces |
| rollback/commit coverage | 12/12 operations classified (C1/C2/C3); five failure categories distinguished |
| D3 dependency interfaces | 10 (D3-IF-001..010) — required snapshot interface; D3 still FAIL |
| D4 dependency interfaces | 10 (D4-IF-001..010) — required ID-mapping interface; D4 still FAIL |
| ignored-field policy | 19 grouped rows / 32 atomic fields / 20 verification obligations (CleanupReport split per RAC-CLN-01; counts deterministic and verifier-checked) |
| verifier (V3C.R2 strict) | positive PASS 22/22 (C1–C22: strict schemas for all 15 normative TSVs, domains, exact fault-binding equality across four surfaces with canonical labels, live entry-point availability from SOURCE-SURFACE, source-backed replay rules, transaction classifications vs ordered writes, cleanup semantics, source-reference span identity); 29/29 negative controls reject with expected checks |
| SOURCE-SURFACE | SOURCE-SURFACE.json + SOURCE-SURFACE.sha256 committed at pinned commits (7d459be / e2cf8307); deterministic; verified from Git reconstruction and audit ZIP |
| schemas | CONTRACT-SCHEMAS.json (V3C.R2-1) — exact headers/required cells/unique columns/enum domains for all 15 normative TSVs + canonical fault labels |
| **D2 contract decision** | **CONTRACT-COMPLETE** at V3C.R2 (implementation NOT authorized — BLOCKED-ON-D3 + BLOCKED-ON-D4 + BLOCKED-ON-LIVE-SURFACE/INSTRUMENTATION) |
| D3 / D4 | FAIL / FAIL |
| Plane B | **BLOCKED** |
| next authorized phase | D3 normalized snapshot contract definition |

## Material tools committed (TOOLS_HASHES.sha256)

- `tools/extract-sources.py` — pinned-commit fact extractor with marker-validated entry points
- `tools/entry-points-data.py` — curated live entry-point facts (validated at the pinned commit)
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
