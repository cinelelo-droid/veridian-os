# Generated Stage-1 Shell Contract

Two files of the imported crate are GENERATED staging artefacts (not canonical
source bytes). Their exact bytes are the approved feasibility-package bytes,
verified by SHA256 at import.

## crates/veridian-vfs-core/Cargo.toml

- SHA256 `867a36c6fd357955cfa895966ab7305560b56f10faea8944f1c0fd867dfe87c6`
  (required = actual)
- package name = `veridian-vfs-proto` (byte-exact-mandated by the lib.rs
  doctest of the FULL crate; renaming broke the doctest in V0.R3 evidence,
  exit 101)
- version = 0.1.0; edition = 2021
- dependencies = none; default features = none; `[lib] test = true`

## crates/veridian-vfs-core/src/lib.rs

- SHA256 `b529d47b71382c7f4160cafbd190811c419b070506582b52fc170d7fc11c99e9`
  (required = actual)
- module shell (comments preserved exactly as approved):

```rust
#![no_std]

pub mod error;
pub mod ipc;
// V0.R3 staged-import shell: HandleDelivery* items are pub(crate) in security.rs
// and consumed by server.rs (a later stage in the SAME crate). Until server.rs is
// added, those items are unused, so a MODULE-SCOPED (not crate-level) dead_code
// allowance is applied. This narrow allowance is removed in the full state.
#[allow(dead_code)]
pub mod security;
pub mod types;
```

## Contract

- the temporary lint allowance is MODULE-SCOPED (`#[allow(dead_code)]` on
  `pub mod security;` only); the crate-level form `#![allow(dead_code)]` is
  PROHIBITED and absent;
- this is NOT evidence of a valid cross-crate boundary — it only silences the
  "unused" lint while `server.rs` (the crate-private consumer of security.rs's
  four `pub(crate)` handle-delivery items, 117 sites) is absent;
- the allowance self-retires: VFS-1B adds the remaining modules to the SAME
  crate and removes it;
- the canonical full `src/lib.rs` (freeze blob `c9b06a32…`) was deliberately
  NOT imported.
