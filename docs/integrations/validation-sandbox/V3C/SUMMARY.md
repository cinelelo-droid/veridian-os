# Validation Integration V3C.R3 Summary

## Outcome

V3C.R3 documentation and evidence updates are prepared under
`docs/integrations/validation-sandbox/V3C/**`. No implementation changes were
made. The exact canonical provenance objects are restored externally, but the
branch remains blocked on source-surface regeneration divergence.

| item | value |
|---|---|
| baseline branch | validation-plane-b-readiness |
| baseline HEAD | df01e428114d482392e259f1c5a7f382af5469c6 |
| live VFS source | 7d459be6b6fc12d21cf55dab697d3dff1cd805b2 |
| model operations | 12/12 mapped with exact DIRECT/COMPOSED/FUTURE bindings |
| verifier | 32 checks; positive run is 32/32 against restored provenance |
| new R3 surfaces | composed operation, shared context, InsertHandle future, receipt lifecycle, replay, cancel branches |
| negative controls | retained controls plus 13 new R3 mutations; all new controls reject |
| implementation | NOT AUTHORIZED |
| D3 / D4 / Plane B | BLOCKED |

## Restored provenance and remaining divergence

The required objects `c04034e238a4b1acb800988eaacff9fd91543059` and
`e2cf8307c5d952d06d2a2f751511cf4a827b1779` are restored under the external
provenance root. C11/C15 pass against the restored source store. The extractor
regenerates a different source surface (39 vs 27 entry points and missing
V3C.R3 extension fields); see `SOURCE-SURFACE-DIVERGENCE.tsv`.

## Material tools

- `tools/extract-sources.py` and `tools/entry-points-data.py` define exact source catalogues.
- `tools/verify-d2-contract.py` enforces C1-C32 and mutation controls.
- `SOURCE-SURFACE.json` and its SHA-256 manifest include 12 operation bindings and 29 exact live symbols.

## Next gate

Reconcile the extractor/source-surface divergence without silently rewriting
the contract, then rerun the complete controls and final package gates. Until
then, the V3C.R3 closure cannot be marked complete.
