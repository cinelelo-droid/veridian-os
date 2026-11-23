# KV sequence truncation / rollback validation

Date: 2026-11-23
Branch: `agent/kv-sequence-truncate`
Base: `8cbf93b780a727636dc5e2c29fdc61c4bae1ca94`
Scope: `crates/microtensor-kv-cache` only; changes are intentionally uncommitted.

## API semantics

Both `MultiSeqKvCache` and `VeridianKvRuntime` expose:

```rust
pub fn truncate_sequence(
    &mut self,
    sequence_id: SequenceId,
    keep_tokens: usize,
) -> Result<usize, KvCacheError>
```

The operation keeps exactly the requested logical prefix, including when a
sliding-window sequence is full and its live tokens wrap around the physical
capacity. It returns `old_len - keep_tokens`.

- `keep_tokens == current_len`: returns `Ok(0)` without changing token data,
  sequence metadata, block tables, reference counts, or the free stack.
- `keep_tokens == 0`: removes every token but leaves the sequence active, so a
  subsequent append starts at logical token zero. `clear_sequence` delegates to
  this operation; `end_sequence` then deactivates it.
- `keep_tokens > current_len`: `KvCacheError::PrefixTooLong`.
- Unknown sequence ID: `KvCacheError::InvalidSequence`.
- Inactive sequence: `KvCacheError::SequenceInactive`.
- Inconsistent sequence metadata, table coverage, free-stack membership, or
  reference counts on a mutating request: `KvCacheError::InvariantViolation`,
  with no mutation performed.

Only physical blocks that do not intersect the retained logical token interval
are removed from the sequence table. A partial block at the retained boundary
stays allocated; its stale tail is hidden by `len_tokens` and is overwritten by
later appends. No token data is copied or zeroed by truncation.

With reference counts enabled, the implementation checks each affected block's
actual table references before mutation, decrements one reference per removed
table entry, and returns a block to the free pool only when its count reaches
zero. Without reference counts, it requires the block to have exactly one table
reference before removal. Shared blocks and fork isolation are therefore
preserved in both configurations.

`validate_invariants` now also checks that the set of non-empty block-table
entries exactly matches the blocks intersected by the live logical interval.
This covers wrapped and partially retained sequences as well as ordinary linear
sequences.

## Tests added

`src/multi.rs` contains nine focused tests covering:

- no-op state preservation, including reference counts and free-stack contents;
- full clear with `keep_tokens == 0`, continued activity, and append;
- partial-block retention and two post-truncate appends, including allocation
  from a released block;
- exact block-boundary release;
- invalid ID, inactive sequence, and oversized prefix without mutation;
- forked/shared blocks, reference-count transitions, `SharedBlockWrite` on a
  shared partial tail, and final cleanup;
- wrapped sliding-window prefix retention, append, and repeated truncation;
- rejection of prefix sharing when a wrapped source starts inside a block;
- every prefix length from eight down to zero with reference counts enabled and
  invariant validation after each step.

`src/ring3_adapter.rs` verifies runtime forwarding, no-op, rollback, invalid
prefix rejection, append after rollback, full clear, and invariant validation.
The existing `#[path]` module inclusions compile this adapter test in three
module paths, so the reported test count includes those three instances.

## Commands and results

Toolchain: `rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`, Cargo nightly, host
`x86_64-pc-windows-msvc`.

### Inherited host-test failure (reproduced, not hidden)

From the repository root:

```text
cargo test --manifest-path crates/microtensor-kv-cache/Cargo.toml --locked
```

Result: exit 101. The repository `.cargo/config.toml` globally enables
`build-std = ["core", "alloc", "compiler_builtins"]`; on the MSVC host this
builds a second `core` alongside the host sysroot and fails with:

```text
error[E0152]: duplicate lang item in crate `core`: `sized`
```

An attempted explicit empty override,
`--config 'unstable.build-std=[]' --config 'unstable.build-std-features=[]'`,
also exited 101 with the same duplicate-`core` error because the configuration
arrays were merged rather than replacing the repository values.

### Host-compatible focused tests

Run from `C:/Users/leo1l`, outside repository Cargo configuration discovery,
with the absolute manifest path:

```text
cargo test --manifest-path C:/Users/leo1l/Haze/repos/cinelelo-droid/veridian-os-agent-kv-2026-11-23/crates/microtensor-kv-cache/Cargo.toml --locked truncate_ -- --nocapture
```

Result: exit 0.

```text
running 12 tests
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

### Host-compatible full crate suite

```text
cargo test --manifest-path C:/Users/leo1l/Haze/repos/cinelelo-droid/veridian-os-agent-kv-2026-11-23/crates/microtensor-kv-cache/Cargo.toml --locked
```

Result: exit 0.

```text
running 12 tests
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Doc-tests microtensor_kv_cache
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The workspace emits pre-existing warnings that profiles for non-root packages
are ignored.

### Bare-metal target check

From the repository root:

```text
cargo check -p microtensor-kv-cache --target x86_64-unknown-none --locked
```

Result: exit 0, `Finished dev profile [unoptimized + debuginfo] target(s) in
18.01s`. Cargo also reported a future-incompatibility warning for the nightly
`core` source; it did not fail this check.

### Formatting and diff checks

```text
rustfmt --edition 2021 --check <absolute multi.rs path> <absolute ring3_adapter.rs path>
git diff --check
```

Both exited 0. Git printed only its existing LF-to-CRLF working-copy notice for
`multi.rs`.

## Limitations

- Truncation does not implement automatic copy-on-write. Appending into a
  retained partial block still shared with another sequence returns
  `KvCacheError::SharedBlockWrite`; callers must avoid that write or use an
  existing independent block path.
- `fork_sequence_prefix` shares whole physical blocks without copying. If the
  source's current logical start is not block-aligned (possible after
  truncating a wrapped sliding-window sequence), it now fails with
  `PrefixLengthNotBlockAligned` instead of silently selecting the wrong token
  prefix.
- Mutating truncation validates affected metadata and actual block references;
  its worst-case metadata work is quadratic in the block-table size. The
  no-op path performs only constant-time sequence-state checks.
- The crate remains `#![no_std]` and `#![deny(unsafe_code)]`; it performs no heap
  allocation and still relies on host-provided slices and external
  synchronization.
- Validation executed the tests on the Windows host and compiled the crate for
  `x86_64-unknown-none`; it did not execute the cache on bare metal, QEMU, or
  physical hardware.
