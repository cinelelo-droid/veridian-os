# V3C.R3 Authoritative Source Restoration

The exact authoritative objects were restored outside the project worktree:

| source | commit | tree | restored repository | result |
|---|---|---|---|---|
| Validation | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` | `bee39ea1090e8a99272ee48f8da1ff1030185b54` | `C:\Users\leo1l\veridian-authoritative-provenance\validation-e2cf8307` | object, clean detached worktree, fsck exit 0 |
| VFS canonical | `c04034e238a4b1acb800988eaacff9fd91543059` | `3a350c5bd48b3025d849ce2c6793c30bebeafbb3` | `C:\Users\leo1l\veridian-authoritative-provenance\vfs-c04034e2` | object, clean detached worktree, fsck exit 0 |

Neither restored repository has replacement refs or grafts. The canonical VFS
crate comparison against integrated commit `7d459be6b6fc12d21cf55dab697d3dff1cd805b2`
is 17/17 files byte-identical, all mode `100644`.

The Validation source object is genuine and C11/C15 pass when the verifier uses
the restored source store. Source-fact regeneration is not byte-identical to
the committed `SOURCE-SURFACE.json`; the exact differences are recorded in
`SOURCE-SURFACE-DIVERGENCE.tsv`. Per the recovery brief, the contract was not
rewritten automatically and V3C.R3 remains blocked on resolving that divergence.
