# V3C Source Provenance

## Integrated live VFS (contract target)

| item | value | verified |
|---|---|---|
| VFS-1D final checkpoint (live API surface) | 7d459be6b6fc12d21cf55dab697d3dff1cd805b2 | ✓ (baseline) |
| production crate | crates/veridian-vfs-core, package veridian-vfs-proto | ✓ |
| canonical source-freeze | c04034e238a4b1acb800988eaacff9fd91543059 / tree 3a350c5bd48b3025d849ce2c6793c30bebeafbb3 | ✓ (VFS-1D D1, restated) |
| canonical crate files / tests / opcodes | 17 files; 1169 unit tests + 1 doctest; 18 live opcodes | ✓ (VFS-1D evidence) |

All live citations in the contract tables were extracted from the
checkpoint by `tools/extract-sources.py` (capture
`logs/v3c-extract-sources.*`) and validated by verifier check C11
(42 path/line references exist at the pinned commits).

## Canonical Validation source (audit reference only)

| item | value | verified |
|---|---|---|
| repository | /mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative | ✓ |
| HEAD | e2cf8307c5d952d06d2a2f751511cf4a827b1779 | ✓ exact (`logs/v3c-valsrc-head`) |
| status | empty | ✓ (`logs/v3c-valsrc-status`) |

NOT used: dirty detached sandbox `c9b88a7…`; rejected master `3aee093…`.
Model citations (operations.rs, entities.rs, state.rs, reference.rs) come
from e2cf8307 via the extractor.

## V3B re-audit findings consumed

D1 = PASS (VFS-1D checkpoint exact); D2/D3/D4 = FAIL with gap evidence
(`docs/integrations/validation-sandbox/V3B/`, unedited). V3C discharges
the D2 contract-definition item of the V3B-authorized sequence.

## Extracted fact base (sources.json)

40 VfsError variants (error.rs:68-146); 38 ipc request/response structs
with all fields; 18 typed VfsServer handlers (server.rs:3847-5068); 30
administrative entry points; 12 model reference arms with per-arm
outcome sets; 12 model outcomes; 12 model operations. Regenerable via
`tools/extract-sources.py` at the pinned commits.
