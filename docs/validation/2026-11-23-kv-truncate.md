# KV sequence truncation / copy-on-write validation

Date: 2026-11-23
Branch: `feat/five-agent-system-refresh-2026-11-23` (COW source worktree
`agent/cycle2-kv-cow`; deterministic-model source worktree
`agent/cycle3-kv-model-2026-11-23`).
Integration base: `af3ea64a5c07f9be35ed92562858031b49e84d84`.
Scope: `crates/microtensor-kv-cache`.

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
stays allocated; its stale tail is hidden by `len_tokens`. Truncation does not
copy or zero token data.

With reference counts enabled, the implementation checks each affected block's
actual table references before mutation, decrements one reference per removed
table entry, and returns a block to the free pool only when its count reaches
zero. Without reference counts, it requires the block to have exactly one table
reference before removal. Shared blocks and fork isolation are preserved in both
configurations.

`validate_invariants` also checks that the set of non-empty block-table entries
exactly matches the blocks intersected by the live logical interval, including
wrapped and partially retained sequences.

## Automatic copy-on-write

`MultiSeqKvCache::push_full_token` now handles a shared destination block when
reference counts are enabled:

1. If the destination block's reference count is greater than one, require a
   free physical block before changing any cache state.
2. Reserve the top free block and copy the complete source block payload: every
   layer, KV head, block token slot, and key/value element, including stale tail
   slots outside the source sequence's live prefix.
3. Decrement the source reference count, set the destination reference count to
   one, replace this sequence's table entry, and consume the free block. The
   sequence's `block_count` is unchanged.
4. Write the appended token into the private block and advance `len_tokens` and
   `head_token` normally.

If no free block exists, the append returns `KvCacheError::OutOfPhysicalBlocks`
with token payloads, sequence states, block tables, reference counts, free-stack
contents, and free count unchanged. Unshared blocks are written in place, and
newly allocated blocks are written directly without a payload copy. Caches
without reference counts retain their existing non-sharing behavior.

`KvCacheError::SharedBlockWrite` is retained as a public enum variant for API
compatibility, but `push_full_token` no longer returns it.

## Tests

`src/multi.rs` contains 19 tests: the original nine truncation tests (with the
fork/truncate expectation updated to successful COW), five focused COW tests,
two deterministic mixed-operation model tests, and three adapter instances:

- `cow_refcount_transitions_preserve_block_count`: verifies `2 -> 1` and
  `0 -> 1` transitions, unchanged `block_count`, in-place writes after a block
  becomes private, and direct allocation into a new block;
- `cow_no_free_block_is_atomic`: exhausts the pool and compares all payload and
  metadata bit-for-bit after `OutOfPhysicalBlocks`;
- `cow_repeated_forks_isolate_each_sequence`: exercises `3 -> 2 -> 1` reference
  transitions and independent writes after repeated forks;
- `cow_append_after_truncate_copies_full_shared_block`: uses a four-token block,
  two layers, and two KV heads to verify complete key/value copying, including
  stale tail slots, while the source blocks remain byte-identical;
- `cow_wrapped_sliding_window_preserves_source`: forks a full wrapped window and
  verifies COW on the overwritten block without changing the source sequence.

The updated `truncate_shared_blocks_preserves_fork_isolation` test also verifies
that appending after truncation into a shared partial block succeeds and leaves
the other sequence's physical block byte-identical.

`src/ring3_adapter.rs` verifies runtime forwarding, no-op, rollback, invalid
prefix rejection, append after rollback, full clear, and invariant validation.
The existing `#[path]` module inclusions compile this adapter test in three
module paths, so the reported test count includes those three instances.

### Deterministic logical model

The cycle-3 model keeps an independent fixed-size logical token sequence for
each cache sequence and compares key/value payloads, lengths, activity and
`validate_invariants` after every operation. A directed prologue exercises
repeated forks, shared-block truncation, COW, clear/end, full windows and pool
exhaustion. Each policy then runs four fixed PRNG seeds with 512 mixed
operations per seed, covering `start`, `push`, `truncate_sequence`,
`fork_sequence_prefix`, `clear_sequence` and `end_sequence`.

The model checks rejected operations and allocation exhaustion for bit-for-bit
atomicity, and asserts that COW, wraparound, repeated forks and shared
truncation were actually reached. It found no reproducible production defect.
The tests use fixed arrays, add no dependency and preserve `no_std` with
`deny(unsafe_code)`.

## Commands and results

Toolchain: `rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`, Cargo nightly, host
`x86_64-pc-windows-msvc`.

### Host invocation constraint

The repository `.cargo/config.toml` globally enables
`build-std = ["core", "alloc", "compiler_builtins"]`. The inherited
repository-root host invocation fails with duplicate `core` lang items on this
MSVC host. Therefore all host-test commands below were run from
`C:/Users/leo1l`, outside repository Cargo configuration discovery, using the
absolute manifest path.

### Baseline full crate suite

```text
cargo test --manifest-path C:/Users/leo1l/Haze/repos/cinelelo-droid/veridian-os-cycle2-kv-2026-11-23/crates/microtensor-kv-cache/Cargo.toml --locked
```

Result before the COW changes: exit 0; 12 passed, 0 failed, 0 ignored; 0
doctests.

### Focused COW tests

```text
cargo test --manifest-path C:/Users/leo1l/Haze/repos/cinelelo-droid/veridian-os-cycle2-kv-2026-11-23/crates/microtensor-kv-cache/Cargo.toml --locked cow_ -- --nocapture
```

Result: exit 0; 5 passed, 0 failed, 0 ignored, 12 filtered out.

### Final full crate suite

```text
cargo test --manifest-path C:/Users/leo1l/Haze/repos/cinelelo-droid/veridian-os-cycle3-kv-model-2026-11-23/crates/microtensor-kv-cache/Cargo.toml --locked
```

Result: exit 0.

```text
running 19 tests
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Doc-tests microtensor_kv_cache
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Cargo emitted the existing warnings that profiles for non-root workspace
packages are ignored.

### Bare-metal target check

From the repository root:

```text
cargo check -p microtensor-kv-cache --target x86_64-unknown-none --locked
```

Result: exit 0, `Finished dev profile [unoptimized + debuginfo] target(s) in
15.41s`. Cargo also reported a future-incompatibility warning for the nightly
`core` source; it did not fail this check.

### Formatting and diff checks

```text
rustfmt --edition 2021 --check C:/Users/leo1l/Haze/repos/cinelelo-droid/veridian-os-cycle3-kv-model-2026-11-23/crates/microtensor-kv-cache/src/multi.rs
git diff --check
```

Both exited 0. Git printed only its existing LF-to-CRLF working-copy notice for
`multi.rs`.

## Limitations

- COW requires reference counts and one free physical block per shared block
  that is first written. It does not evict, spill, or allocate host memory;
  exhaustion returns `OutOfPhysicalBlocks` without mutation.
- `fork_sequence_prefix` shares whole physical blocks without copying. If the
  source's current logical start is not block-aligned (possible after
  truncating a wrapped sliding-window sequence), it fails with
  `PrefixLengthNotBlockAligned` instead of selecting the wrong token prefix.
- Mutating truncation validates affected metadata and actual block references;
  its worst-case metadata work is quadratic in the block-table size. The no-op
  path performs only constant-time sequence-state checks.
- The crate remains `#![no_std]` and `#![deny(unsafe_code)]`; it performs no heap
  allocation and still relies on host-provided slices and external
  synchronization.
- Validation executed the tests on the Windows host and compiled the crate for
  `x86_64-unknown-none`; it did not execute the cache on bare metal, QEMU, KVM, or
  physical hardware.
