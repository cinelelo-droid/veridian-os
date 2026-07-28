# V3C.R3 Source Provenance

The exact authoritative objects are now restored outside the V3C project
worktree. The restoration details and source inventories are recorded in
`AUTHORITATIVE-SOURCE-RESTORATION.*`, `VALIDATION-SOURCE-INVENTORY.tsv` and
`VFS-SOURCE-INVENTORY.tsv`.

| item | value | local result |
|---|---|---|
| live VFS source commit | 7d459be6b6fc12d21cf55dab697d3dff1cd805b2 | present in live VFS worktree |
| canonical VFS source-freeze | c04034e238a4b1acb800988eaacff9fd91543059 | restored; tree `3a350c5bd48b3025d849ce2c6793c30bebeafbb3` |
| canonical Validation source | e2cf8307c5d952d06d2a2f751511cf4a827b1779 | restored; tree `bee39ea1090e8a99272ee48f8da1ff1030185b54` |
| restored provenance root | C:\Users\leo1l\veridian-authoritative-provenance | external to project worktree |

Both restored repositories are detached, clean, fsck-valid and have no replace
refs or grafts. The canonical VFS 17-file crate is byte-identical to the
integrated 7d459be6 source surface.

With the restored source object store, C11 and C15 both pass and the positive
verifier reports 32/32. However, source-fact regeneration is not byte-identical
to the committed `SOURCE-SURFACE.json`; the exact four differences are recorded
in `SOURCE-SURFACE-DIVERGENCE.tsv`. Per the provenance recovery rule, the
contract source surface was not rewritten automatically and V3C.R3 remains
blocked until that divergence is explicitly reconciled.

## Evidence policy

All source-backed V3C.R3 claims retain explicit paths, line spans, source
symbols and the required commit identifiers. D3, D4 and Plane B remain
blocked. Implementation remains unauthorized until the source-surface
divergence and all remaining evidence/package gates pass.
