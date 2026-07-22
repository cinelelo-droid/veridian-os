# Generated VFS-1B Shell Contract

The only generated file of VFS-1B is `crates/veridian-vfs-core/src/lib.rs`
(replacing the VFS-1A stage-1 shell). It is NOT canonical source.

## Final shell (committed in VFS-1B-A)

- SHA256 `23006a9d403a05b6cb02466f2ccd86fa8e99d5a90a66b631674d97a56d2da9d1`
- 649 bytes, 20 LF lines, no BOM

```rust
#![no_std]

pub mod error;
#[allow(dead_code)]
pub mod fd_table;
pub mod fs_mock;
pub mod ipc;
pub mod memory;
pub mod mount;
pub mod namespace;
pub mod path;
// VFS-1A/VFS-1B staged-import shell: HandleDelivery* items are pub(crate) in security.rs
// and consumed by server.rs (a later stage in the SAME crate); fd_table.rs likewise
// contains pub(crate) reservation/move items consumed only by server.rs. Until
// server.rs is added, those items are unused, so a MODULE-SCOPED (not crate-level)
// dead_code allowance is applied to both modules. This narrow allowance is removed
// in VFS-1C.
#[allow(dead_code)]
pub mod security;
pub mod types;
```

## Deviation from the initially frozen bytes (user-approved)

The mandate first froze this shell to the exact bytes with SHA256
`ac8cefc046d5e903de62e912238fbd9a47eaef11f82f7b46f9d91628f0783750` (515
bytes), which placed the module-scoped `#[allow(dead_code)]` on `security`
ONLY. That shell was written and hash-verified, but it made the mandated
clean-room gate `cargo clippy --all-targets -- -D warnings` exit **101**:
`fd_table.rs` holds `pub(crate)` items consumed only by `server.rs` (which
is not imported until VFS-1C) — the `FdSlot` move variants
(`CopyOfferUncertain`, `MoveOfferUncertain`, `MovePending`, `MoveResolving`,
`ClaimResolving`), `PreparedFdMove`, `PreparedFdOfferRecovery`, and the
`prepare_*` methods — producing 4 dead_code errors (lib) + 2 (lib-test).

The constraints (byte-frozen shell; no source edits; no source-level lint
attributes; no crate-level `#![allow(dead_code)]`; all gates exit 0) were
mutually unsatisfiable. The user was asked and chose: **extend the same
module-scoped allowance to `fd_table`** (the shell's own stated rationale —
items unused until server.rs arrives — applies identically to fd_table).

Consequences, all transparent:

- final shell SHA256 = `23006a9d403a05b6cb02466f2ccd86fa8e99d5a90a66b631674d97a56d2da9d1`
  (649 bytes), differing from the initially frozen `ac8cefc0…`;
- VFS-1B-A was amended ONCE, before the evidence commit, to carry the
  corrected shell (documented in BASELINE.md and in the commit message);
- canonical source bytes are untouched — no source-level lint attribute was
  added to any canonical file;
- the crate-level form `#![allow(dead_code)]` remains PROHIBITED and absent;
- both allowances self-retire: VFS-1C adds server.rs/client.rs to the SAME
  crate and removes them.

With the corrected shell, all mandated gates pass (clean-room clippy
`--all-targets -- -D warnings` exit 0; target clippy
`x86_64-unknown-none -- -D warnings` exit 0).

## VFS-1B.R1 exact conflict evidence

The conflict is now backed by reproducible indexed evidence (no functional
source touched): `ORIGINAL-SHELL-CONFLICT.md` + `ORIGINAL-SHELL-MANIFEST.tsv`
and logs `v1b-r1-conflict-setup.*` (disposable clean-room at
`/mnt/c/Users/leo1l/veridian-vfs-v1b-r1-original-shell` with the exact
`ac8cefc0…` shell — 515 B, 17 LF — plus the ten canonical files
byte-identical to the target crate) and `v1b-r1-conflict-clippy.*`
(`cargo clippy --all-targets -- -D warnings` exit **101**; dead-code groups:
FdSlot move variants @60, PreparedFdMove @95, PreparedFdOfferRecovery @103,
nine FileDescriptorTable prepare/commit/lookup/restore methods @157-299 — all
in fd_table.rs; zero errors reference any other module). The corrected shell
(`23006a9d…`) is re-verified by `v1b-r1-corrected-verify.*` from the
committed gate logs (both clippy exits 0), not rerun. Both module-scoped
allowances (security and fd_table) retire together in VFS-1C.

The canonical full `src/lib.rs` (freeze blob `c9b06a32…`) remains NOT
imported.
