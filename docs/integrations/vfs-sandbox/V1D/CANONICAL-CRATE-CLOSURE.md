# VFS-1D Canonical Crate Closure

After the functional commit (VFS-1D-A, `a7da5b5…`), the production crate
`crates/veridian-vfs-core` (package `veridian-vfs-proto`) was verified
byte-equal to the source-freeze `c04034e238a4b1acb800988eaacff9fd91543059`
for EXACTLY the canonical 17-file set.

**Result: 17/17 byte-identical, Git modes all 100644, missing 0,
mismatches 0** (machine-readable: `CANONICAL-CRATE-CLOSURE.tsv`).

| # | file | status |
|---|---|---|
| 1 | Cargo.toml | byte-identical (canonical manifest, blob e74f0c2f) |
| 2 | examples/sizes.rs | byte-identical (canonical example, blob c58a1c3f) |
| 3 | src/client.rs | byte-identical (unchanged since VFS-1C) |
| 4 | src/error.rs | byte-identical (unchanged since VFS-1B) |
| 5 | src/fd_table.rs | byte-identical (unchanged since VFS-1B) |
| 6 | src/fs_mock.rs | byte-identical (unchanged since VFS-1B) |
| 7 | src/inprocess_transport.rs | byte-identical (NEW in VFS-1D, blob 4a4cc226) |
| 8 | src/ipc.rs | byte-identical (unchanged since VFS-1A) |
| 9 | src/lib.rs | byte-identical (canonical full, blob c9b06a32; replaces VFS-1C shell) |
| 10 | src/memory.rs | byte-identical (unchanged since VFS-1B) |
| 11 | src/mock_transport.rs | byte-identical (unchanged since VFS-1C) |
| 12 | src/mount.rs | byte-identical (unchanged since VFS-1B) |
| 13 | src/namespace.rs | byte-identical (unchanged since VFS-1B) |
| 14 | src/path.rs | byte-identical (unchanged since VFS-1B) |
| 15 | src/security.rs | byte-identical (unchanged since VFS-1A) |
| 16 | src/server.rs | byte-identical (unchanged since VFS-1C) |
| 17 | src/types.rs | byte-identical (unchanged since VFS-1A) |

Each row of the TSV proves: freeze sha256 = target sha256, freeze blob =
target blob, Git mode 100644.

The crate's complete tracked inventory at the candidate commit is exactly
these 17 paths (`git ls-tree -r a7da5b5 -- crates/veridian-vfs-core` = 17
entries). The 13 module files that pre-date VFS-1D are also byte-unchanged
between baseline f2c7e7b and candidate a7da5b5 (0 diff bytes each —
TARGET-INVARIANTS.tsv).

## Deliberately excluded source-package files

The following files exist in the source-freeze package but are NOT imported
into the workspace member:

| source-package file | freeze blob | reason |
|---|---|---|
| Cargo.lock | 4ff86636dc3829842e56ab75f2a73f72a81c32bd | the root workspace owns Cargo.lock; a nested member lockfile is ignored by cargo and would be stale provenance |
| .cargo/config.toml | 7db903ae1f3982c1fe59adc3a62d87225d0d3ace | the workspace-root `.cargo/config.toml` owns build configuration (build-std for x86_64-unknown-none); a nested copy would shadow/conflict with workspace gating |
| .gitignore | ea8c4bf7f35f6f77f75d92ad8ce8349f6e81ddba | repository-level ignore rules belong to the host repository, not the imported crate |
| README.md | 42fbb9f7a147d6ac17722f251e370047c5e452d9 | sandbox documentation; remains provenance evidence in the source bundle, not a production crate file |
| VFS_PROTO.md | 32e60c3bc84a5f59049a8e07bf8872228cdaf7c7 | sandbox protocol documentation; provenance evidence, not a production crate file |
| PORT_MANIFEST.md | cc164e596c4b3a9e5a4dff8b71158e27dbb3c7c1 | sandbox port documentation; provenance evidence, not a production crate file |

All six are verified ABSENT from the workspace member at the candidate
commit (`git rev-parse a7da5b5:crates/veridian-vfs-core/<path>` fails for
each).
