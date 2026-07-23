# VFS-1D Target Invariants

The complete functional delta of VFS-1D (f2c7e7b..a7da5b5) is exactly:

```
crates/veridian-vfs-core/Cargo.toml            (replaced with canonical manifest)
crates/veridian-vfs-core/examples/sizes.rs     (new canonical example)
crates/veridian-vfs-core/src/inprocess_transport.rs  (new canonical module)
crates/veridian-vfs-core/src/lib.rs            (replaced with canonical full lib.rs)
```

Machine-readable: `TARGET-INVARIANTS.tsv` (30 unchanged rows, 5 absence
proofs, 0 CHANGED, 0 PRESENT-BAD).

## Unchanged (0 diff bytes, baseline → candidate)

- root `Cargo.toml` (blob `fc625b1d…`, sha256 `142a3e4e…`),
  root `Cargo.lock` (blob `54dae316…`, sha256 `2f7fd7c1…`),
  `.cargo/config.toml`;
- the 13 prior canonical source modules (client, error, fd_table, fs_mock,
  ipc, memory, mock_transport, mount, namespace, path, security, server,
  types) — each 0 diff bytes, and each remains byte-identical to the
  source-freeze (CANONICAL-CRATE-CLOSURE.tsv);
- `kernel/`, `bootloader/`, `init/`, `shared/`, `libveridian/`, `tests/`,
  `scripts/`, `.github/`, `docs/ring0/`,
  `docs/integrations/validation-sandbox/`, and the earlier evidence
  directories `docs/integrations/vfs-sandbox/{V0,V1A,V1B,V1C}/`;
- no V8 path and no hardening path was touched (the complete delta is the
  four functional paths above — nothing else).

Note on the lib.rs replacement: the VFS-1C staged shell (blob `a73792dc…`)
was replaced by the canonical full lib.rs (blob `c9b06a32…`). The canonical
lib.rs declares `inprocess_transport`, carries all canonical re-exports,
contains zero `dead_code` allowances, and preserves the canonical crate
documentation + doctest. This is the only src/ file that changed, and it
is an allowed functional path.

## Absence proofs (candidate commit a7da5b5)

NOT present anywhere in the workspace member:

- real VeridianOS IPC transport (`src/real_transport.rs` absent);
- kernel IPC adapter (`src/kernel_adapter.rs`, `src/kernel_ipc.rs` absent);
- service startup integration (`src/service.rs` absent; no `fn main` in
  `src/` — the only `fn main` in the crate is the host-only placeholder
  example `examples/sizes.rs`);
- libveridian transport adapter (`src/libveridian_adapter.rs` absent);
- nested `Cargo.lock`, nested `.cargo/`, `.gitignore`, `README.md`,
  `VFS_PROTO.md`, `PORT_MANIFEST.md` (all six excluded source-package
  files verified absent — CANONICAL-CRATE-CLOSURE.md).

The crate's complete tracked inventory is exactly the canonical 17 files.
Occurrences of the words "kernel"/"libveridian" inside the crate are
canonical `//!`/`//` documentation comments in freeze-byte-identical files
(lib.rs, memory.rs, mock_transport.rs, server.rs) — contract prose, not
code; they pre-date VFS-1D in the source freeze and cannot represent new
functionality.
