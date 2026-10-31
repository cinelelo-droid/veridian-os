# a-kvcache-corr — corrective wave for audit-kvcache-1

Base: `origin/hoplite/parion-f1e092d0` (post `audit/kvcache-1` merge `cf2cbdfd`).
Branch: `corr/kvcache-1`. Scope: `crates/microtensor-kv-cache` (11 files,
1992 → 2373 LoC), zero `kernel/src` bytes, zero wire ops.
Verdict: **findings-closed — 11/11 applied**, all tripped audit pins
re-aimed to the fixed shapes; bounds named below.

## Majors

- **F-KVCACHE-1-1 — in-flight token invisible to per-layer readers: CLOSED.**
  `RingKvCache` gained an `inflight_slices` cursor and a single
  `commit_token()` seam. Once its first slice lands, the token occupies
  the newest logical index (`len_tokens() - 1`) and answers reads at
  exactly the `(layer, head)` coordinates already pushed this step; a
  coordinate not yet written refuses `SliceNotCommitted` (new typed
  refusal) instead of answering with the previous occupant's bytes.
  The shipped callers (`gguf_model`, `stub`) push `(l, 0..H)` then read
  layer `l`'s `len_tokens()` — the current token's own slice is now
  included in that attention pass with zero caller changes.
  Verified: `r_kvcache_corr::f1_f5_inflight_visibility_and_ordering_functional`
  runs the reproducer for real — len includes the in-flight token,
  written slice reads back, unwritten slice and past-end index refuse
  typed.
- **F-KVCACHE-1-2 — wrap-mode per-slice tearing: CLOSED.** Eviction is
  now token-atomic: on a full ring the committed window's base is
  `head_token + 1` while a token is in flight — the victim slot stops
  answering as logical 0 the moment its first cell is overwritten, and
  the in-flight token sits at the newest logical index. Post-commit the
  mapping is continuous (no index ever moves at the commit seam), so no
  logical index can ever return one token's K/V beside another token's
  slice of the same cell. Verified:
  `f2_wrap_eviction_token_atomic_functional` — mid-write, logical 0
  already answers the next-oldest token and the in-flight written slice
  answers at the newest index.
- **F-KVCACHE-1-3 — `SequenceId` ABA: CLOSED.** `SequenceId` is now
  `{pub slot: usize, pub generation: u64}`; `SequenceState` carries the
  slot's `generation`. `start_sequence(slot)` and
  `fork_sequence_prefix(source, target_slot, prefix)` MINT handles —
  callers no longer fabricate them; the epoch bumps (wrapping) on both
  start and end, so a handle goes stale the instant its activation
  ends and can never recur in practice. Every verb resolves through
  `resolve()`: bad slot or mismatched generation → `InvalidSequence`,
  never an alias. Verified:
  `f3_f4_f6_f7_f8_multi_functional` — end+restart mints a new epoch and
  the stale handle refuses `InvalidSequence` on push, `get_key`,
  `sequence_len`, `sequence_is_active`; invariants validate.

## Minors

- **F-KVCACHE-1-4 — divergent `Ok(next_len - 1)` return: CLOSED.**
  `MultiSeqKvCache::push_full_token` returns `Ok(physical_slot)`, the
  same contract as `RingKvCache::Ok(slot)` and `BlockKvCache::
  Ok(physical_slot)` — under wrap the physical slot is provably not a
  stored-count index (verified: the wrapping fifth push returns `Ok(0)`,
  not `Ok(3)`).
- **F-KVCACHE-1-5 — implicit push ordering: CLOSED.** The `(L-1, H-1)` commit
  coordinate is gone; `inflight_slices` enforces strictly lexicographic
  `(layer, head)` pushes starting at `(0, 0)` — any other coordinate
  refuses `PushOrderViolation`, and `push_full_token` refuses the same
  while a per-slice token is in flight. A half-token can no longer be
  silently committed or abandoned (only `clear()` resets).
- **F-KVCACHE-1-6 — `pos_head` ring-only: CLOSED.** `BlockKvCache` gained
  `pos_head` (checked bump in `push_full_token`, reset in `clear()`);
  `MultiSeqKvCache` carries `pos_head` per `SequenceState` —
  `sequence_pos_head(seq)` exposes it, and a forked sequence starts at
  `prefix_tokens`. All three flavours now expose the eviction-safe
  absolute position a RoPE consumer needs. Verified functionally on
  paged (post-cap counting + clear) and multi (push/fork paths).
- **F-KVCACHE-1-7 — fork+wrap dead-end / 0-prefix mint: CLOSED.** A push landing
  on a shared block (`ref_counts[b] > 1`) now unshares it
  copy-on-write: a free block is popped, the old block's contents are
  `copy_within`ed, the sequence's ref on the shared block drops, and
  the fresh block is installed in-place (`block_count` unchanged).
  `SharedBlockWrite` remains — as the typed refusal it was meant to be —
  only when the free pool is genuinely empty. `prefix_tokens == 0`
  refuses `EmptyPrefix` (new variant); a full-length
  (`prefix == capacity`) fork is legal because COW un-dead-ends its
  wrap. Verified: `f7_cow_unshare_and_empty_pool_dead_end_functional`
  exercises the COW copy (shared rc drops, sibling bytes preserved,
  source untouched) and the empty-pool `SharedBlockWrite` residual.
- **F-KVCACHE-1-8 — `InvariantViolation` mislabel + sole `unwrap()`: CLOSED.**
  `block_ref_count` OOB is `BlockOutOfRange` (caller-input alphabet);
  `validate_invariants` binds `block_ref_counts` with a `let-else` →
  `InvariantViolation`. `multi.rs` carries zero `unwrap()`/`panic!`/
  `assert!` (pinned by `no_panic_channel_in_crate` across the crate).

## Notes

- **F-KVCACHE-1-9 — identity `block_table`: dispositioned, documented.** No
  remap/relocate API was added — the host passes exactly one arena and
  nothing today moves a block. The struct doc now names the indirection
  a deliberate vestigial seam: every read/write resolves through it, so
  a future remap lands without touching the lookup path. The audit's
  alternative (strip it) was rejected — removing the indirection would
  re-shape `new`'s buffer contract for zero behavior gain.
- **F-KVCACHE-1-10 — adapter read surface: CLOSED.** `VeridianKvRuntime` exposes
  `get_key`, `get_value`, `sequence_len`, `sequence_pos_head`,
  `sequence_is_active`, `active_sequences`, `block_ref_count`,
  `free_physical_blocks` — the bounded surface a consumer needs. The
  ring-3 smoke now reads back every written token (plus forked-prefix
  bytes, post-push isolation, and stale-handle refusal), failing typed
  on any mismatch — verified end-to-end: the pin runs
  `veridianos_ring3_kv_cache_smoke_entry()` for real.
- **F-KVCACHE-1-11 — `pos_head += 1` plain add: CLOSED.** All three flavours bump
  via `checked_add(1).ok_or(InvariantViolation)` computed *before* any
  state moves (a refused push leaves the cache untouched); the docs
  name the `usize::MAX` horizon verbatim. The "before any state moves"
  ordering was multi-only when this was first claimed — kvcache-r1-corr
  hoisted the same check ahead of the writes in ring.rs and paged.rs,
  so it now holds for all three flavours (REVIEW-KVCACHE-1 R-1/R-4).
  Still unreachable in practice — the refusal is the honest edge, not
  a claim anyone can hit it.

## Remaining honest bounds

- `push_token`'s ordering is total-order-lexicographic only; a caller
  that legitimately pushes a different order (e.g. head-major) is now
  *refused* rather than silently torn — the in-tree callers conform.
- The COW unshare copies a whole block per shared-block write (bounded
  `block_size × layers × kv_heads` slices); it runs once per shared
  block per sequence, not per token.
- `SliceNotCommitted` fires only when a caller reads the in-flight
  token's unwritten slice — a per-layer read pattern is safe; a
  whole-token read mid-flight is a typed refusal by design.
- `SequenceId` fabrication is still physically possible (pub fields) —
  but a fabricated handle only ever resolves if the caller copied the
  live epoch out of the host-owned `sequence_states`, i.e. only with
  knowledge a correct handle already encodes.

## Re-aims

All 11 tripped `r_kvcache_audit1.rs` finding pins rewritten to assert
the FIXED shapes with `Re-aim (a-kvcache-corr)` markers — they now bind
the fix's mechanism (the cursor, the shifted wrap base, the generated
handle, `Ok(physical_slot)`, per-flavour `pos_head`, the COW path +
`EmptyPrefix`, the `BlockOutOfRange` alphabet + `let-else`, the
documented identity table, the read arms + smoke readback, the
`checked_add` bump). `r_llm_corr.rs`/`r_llm_audit1.rs` `pos_head`
increment anchors re-aimed to the checked shape. `r_kvcache_corr` +
`| a-kvcache-corr |` admitted via `successor_admits` MODS/ROWS sorted
inserts; the audit file's own END placements already resolve through
the union. Zero kernel/src bytes (recount pinned 246/148754/574/138).

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib   → GREEN
bash tools/check-abi-freeze.sh                                                                          → PASS
cargo check -p veridian-kernel                                                                          → clean
```
