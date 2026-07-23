# Generated VFS-1C Shell Contract

The only generated file of VFS-1C is `crates/veridian-vfs-core/src/lib.rs`
(replacing the VFS-1B shell). It is NOT canonical source; the canonical full
`src/lib.rs` (freeze blob `c9b06a32…`) remains deferred to VFS-1D because it
also declares `inprocess_transport`.

## Final shell (committed in VFS-1C-A)

- SHA256 `d13d396af24e3784b94707bc00830c466ecb8ddaf4abb32cf56d1f06765dc458`
- Git blob `a73792dccb476344091393cccf79b43cf2ffa897`
- 228 bytes, 15 LF lines, no BOM

```rust
#![no_std]

pub mod client;
pub mod error;
pub mod fd_table;
pub mod fs_mock;
pub mod ipc;
pub mod memory;
pub mod mock_transport;
pub mod mount;
pub mod namespace;
pub mod path;
pub mod security;
pub mod server;
pub mod types;
```

## Contract

- all 13 staged modules are public; `inprocess_transport` is deliberately
  absent (arrives with the canonical full lib.rs in VFS-1D);
- ZERO `#[allow(dead_code)]` occurrences — both temporary module-scoped
  allowances (security, fd_table) RETIRED because server.rs now consumes the
  crate-private state (proof: ALLOWANCE-RETIREMENT.md);
- the crate-level form `#![allow(dead_code)]` remains PROHIBITED and absent;
- strict Clippy passes without any replacement allowance:
  `cargo clippy --all-targets -- -D warnings` exit 0 (clean-room,
  logs/v1c-cr-clippy) and `cargo clippy -p veridian-vfs-proto
  --target x86_64-unknown-none -- -D warnings` exit 0 (target workspace,
  logs/v1c-tg-clippy). Clippy was NOT weakened.
