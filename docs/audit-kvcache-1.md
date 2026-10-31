# audit-kvcache-1 — the 35th external audit cycle (microtensor-kv-cache: the model's memory ring)

**Engagement:** lane `audit/kvcache-1`, the 35th external adversarial
audit cycle for VeridianOS — the **first-ever dedicated cycle on
`crates/microtensor-kv-cache`** (1,992 LoC / 11 files — the KV-cache
layer the assistant's model path reads and writes per generated token:
the flat `RingKvCache` the shipped domain runs, the block-mapped
`BlockKvCache`, the multi-sequence `MultiSeqKvCache` with block-shared
prefix forking, the memory planners, and the `VeridianKvRuntime` ring-3
adapter seam). The eighth cycle (audit-llm-1) covered the *consumers*
and touched this crate's `len_tokens`/`pos_head` contract through them
(F-LLM-1-2, F-LLM-1-8); this cycle reads the cache itself — every file
end-to-end — against the contract its docs and callers claim.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`, HEAD
`d3739da2`. Branch `audit/kvcache-1`. All file:line cites are at
`d3739da2`, re-derived by content search — the pin file
(`kernel/tests/r01a-host/src/r_kvcache_audit1.rs`) re-derives each
load-bearing anchor at whatever HEAD it runs on.

**Adversary:** a caller inside the designed caller set — the Ring-3
agent's decode loop driving `push_token`/`get_key`/`get_value` per
(layer, head), the host planner consuming `KvMemoryPlan`/
`MultiSeqMemoryPlan` byte bounds, and the sequence-layer adversary at
the `VeridianKvRuntime` seam: crafted `SequenceId`s, cross-end/start
handle reuse, prefix forks on wrapped sources, sliding-window eviction
into shared blocks, and model-derived `(layers, kv_heads, head_dim,
capacity_tokens)` shapes. Boundary: caller-provided buffers
(`keys`/`values`/`sequence_block_table`/`sequence_states`/
`free_block_stack`/`block_ref_counts`) — any write outside the planned
extent, any read returning another sequence's or another token's bytes
without error, any panic where the surface promises a typed refusal.

**Method:** adversarial+fidelity, read-only on source (the lane
authors report + host pins + ledger row + sidecar only). All 11 files'
production code walked end-to-end; class sweep (unchecked indexing
inside the layout/offset path, `%` wrap arithmetic, `as` truncations,
partial-write visibility windows, generation/handle reuse, refcount
symmetry, panic surface) run crate-wide after the per-file pass;
caller census run tree-wide.

**Verdict: `findings-filed`** — 0 critical, **3 major**, **4 minor**,
**4 notes**. The record moves to `audit: cycle delivered —
findings-filed (0c/3M/4m/4n)`.

The crate's *bounds* are honest: every public input is validated to a
typed `KvCacheError`, `required_len`/`KvMemoryPlan` run checked
arithmetic, the offset engine's unchecked products are provably
bounded by the checked total, and `#![forbid(unsafe_code)]` holds with
zero `unwrap`/`assert!`/`panic!` on any production path. What remains
is at the seam semantics: the ring's whole-token commit convention is
invisible to the per-layer readers it was built for (the in-flight
token is unreadable for layers `0..L-2` on every decode step, and at
wrap the oldest token is evicted one layer-slice at a time while its
other slices stay live), `SequenceId` is a bare index with no
generation so an end/start cycle silently aliases a stale handle onto
a new conversation's memory, and `MultiSeqKvCache::push_full_token`
still returns a stored-count index where its sibling caches return the
physical slot written.

## A. Surfaces table

| surface | anchors (file:line) | verdict |
|---|---|---|
| `lib.rs` — module decls :1-14 | `#![no_std]` + `#![forbid(unsafe_code)]`; all modules pub | **CONFORMANT** |
| `error.rs` — `KvCacheError` alphabet :1-31 | 30-variant closed alphabet incl. `SharedBlockWrite`/`RefCountOverflow`/`OutOfPhysicalBlocks` | **CONFORMANT** — typed refusal channel exists everywhere the surface needs one |
| `layout.rs` — `KvShape`/`KvLayout`/`LlmAttentionShape` :5-117 | `required_len` all `checked_mul`; `offset` unchecked products provably `< required_len`; GQA divisibility enforced (`kv_heads <= query_heads`, `query_heads % kv_heads == 0`) | **CONFORMANT** — verified: no offset constructible past the checked total |
| `storage.rs` — `KvElement` impls + F16/BF16/I8/U8 wrappers :1-83 | transparent newtypes, `BYTES_PER_ELEMENT` consistent with `KvStorageType::bytes_per_element` | **CONFORMANT** |
| `planner.rs` — `KvMemoryPlan`/`MultiSeqMemoryPlan`/`block_table_bytes` :14-289 | every product/sum `checked_*`; saturating ceil helpers (F-LLM-1-8 fix verified holding); `with_ref_counts` re-totals honestly | **CONFORMANT** — plan arithmetic cannot wrap |
| `ring.rs` — `RingKvCache` :9-194 | `push_token` per-(layer,head) micro-write with commit at the `(L-1,H-1)` coordinate :111-117; `pos_head` monotonic counter present (F-LLM-1-2 fix verified); wrap map `(head + logical) % cap` :159 | **findings-filed** (F-KVCACHE-1-1 commit-vs-read granularity gap; F-KVCACHE-1-2 wrap tearing; F-KVCACHE-1-5 implicit ordering contract; F-KVCACHE-1-11 `pos_head` boundary edge) |
| `paged.rs` — `BlockKvCache` :6-220 | token-atomic `push_full_token` only; `Ok(physical_slot)` return per ring contract (F-LLM-1-8 fix verified); `block_table` written once to identity at init :65-67 and never remapped | **findings-filed** (F-KVCACHE-1-6 no `pos_head`; F-KVCACHE-1-9 vestigial indirection) |
| `multi.rs` — `MultiSeqKvCache`/`SequenceId`/`fork_sequence_prefix`/`validate_invariants` :6-830 | `push_full_token` returns `Ok(next_len - 1)` :501 — a stored count, divergent from the sibling physical-slot contract; `SequenceId(usize)` bare index, active-bit only; refcount dec→pool ordering correct; `validate_invariants` is a real O(N²) oracle | **findings-filed** (F-KVCACHE-1-3 sequence-handle ABA; F-KVCACHE-1-4 return-contract divergence; F-KVCACHE-1-6 no `pos_head`; F-KVCACHE-1-7 fork+wrap SharedBlockWrite dead-end; F-KVCACHE-1-8 error-alphabet drift) |
| `ring3_adapter.rs` — `VeridianKvRuntime` :8-111 | forwards new/push/fork/start/end/validate; **no read surface** (no `get_key`/`get_value`/`sequence_len`/`active_sequences`) | **findings-filed** (F-KVCACHE-1-10) |
| `ring3_static_buffers_smoke.rs` — `run_ring3_smoke_test` :16-89 | exercises push→fork→push→end + invariant validation on static F16 buffers; never reads KV data back | **findings-filed** (F-KVCACHE-1-10 — read path unexercised) |
| `veridianos_ring3_kv_entry.rs` — smoke entry :12-14 | `#[path]`-mounted module chain, no logic | **CONFORMANT** |
| `Cargo.toml`/`README.md`/`PORT_MANIFEST.txt` | feature table `default=[]`, `std=[]`; README honestly disclaims C ABI/FFI/COW/threading | **CONFORMANT** — docs undersell rather than oversell |

## B. Findings

### F-KVCACHE-1-1 (major) — whole-token commit at `(L-1,H-1)` vs per-layer readers: for layers `0..L-2` the in-flight token is invisible to `get_*`, so attention silently excludes the current token despite the caller's "includes this token" intent

`RingKvCache::push_token` is the per-(layer, head) write door. A token
only *exists* for readers once the last coordinate lands:

```rust
// ring.rs:105-117 — the commit gate is positional, not counted:
let slot = self.head_token;
let range = self.layout.vector_range(layer, head, slot)?;
self.keys[range.clone()].copy_from_slice(key);
self.values[range].copy_from_slice(value);
if layer == self.layout.shape.layers - 1 && head == self.layout.shape.kv_heads - 1 {
    if self.len_tokens < self.capacity_tokens() {
        self.len_tokens += 1;
    }
    self.head_token = (self.head_token + 1) % self.capacity_tokens();
    self.pos_head += 1;
}
```

and every read is bounded by that count:

```rust
// ring.rs:152-160
if logical_token_index >= self.len_tokens {
    return Err(KvCacheError::TokenOutOfRange);
}
```

Both real `ForwardModel` impls use the crate the way a per-layer
transformer must — push this layer's K/V, then run this layer's
attention over the ring:

```rust
// gguf_model.rs:642-664 (stub.rs:386-402 identical):
for kh in 0..cfg.kv_heads {
    kv.push_token(l, kh, &scratch.k_all[..], &scratch.v_all[..])?;
}
let len = kv.len_tokens();          // excludes the in-flight token for l < L-1
for h in 0..cfg.n_heads {
    ...
    for t in 0..len {
        let k = kv.get_key(l, kh, t)?;   // TokenOutOfRange at t == len
```

`stub.rs:396` comments the intent — *"multi-head attention over the
ring (includes this token)"* — but the inclusion is true only for the
**last** layer: during layer `l`'s attention, `len_tokens` counts only
tokens fully committed, and the current token commits at `(L-1,H-1)`,
i.e. while layer `L-1` is being written. For `n_layers > 1`, layers
`0..L-2` attend over the previous tokens only — the current token's
own K/V contribution is silently absent at every non-final layer of
every decode step. That diverges from reference causal decode (each
layer attends over positions `0..=p`) and produces plausible but wrong
attention distributions — silent wrong output, not an error.

Reach bound: **live today** — `assistant` runs `RingKvCache` through
`gguf_model::forward`/`stub::forward` on every token; any multi-layer
model (`n_layers > 1`) hits this on every step regardless of wrap
(`fail_on_context_full` is irrelevant to it). Not memory-unsafe. Fix
sketch: either give the ring a per-layer visibility channel — e.g.
`get_key_inflight`/`len_tokens_including_current` that exposes the
`head_token` slot for layers already written this step — or flip the
caller to a two-phase pattern (stage `k_all`/`v_all` per layer into an
atomic `push_full_token`, then attend); the crate must choose whether
"commit" is a coordinate or a count and publish the ordering contract
on `push_token`.

### F-KVCACHE-1-2 (major) — wrap-mode eviction is per-(layer, head) tearing: on a full ring each micro-push overwrites the oldest token's `(l,kh)` slice while that slot still answers as logical 0, so mid-forward each layer attends over a differently ordered token set

When `len_tokens == capacity_tokens`, `head_token` is the oldest
committed token's slot. `push_token` writes there *before* the slot is
logically evicted — the eviction only happens when the commit gate
advances `head_token` at `(L-1,H-1)`:

```rust
// ring.rs:156-160 — while full, logical 0 IS the slot being overwritten:
Ok((self.head_token + logical_token_index) % self.capacity_tokens())
```

So mid-forward on a wrapped ring: after `push_token(l, kh, …)` for
`l < L-1`, `get_key(l, kh, 0)` returns the **current** token's layer-l
data presented at logical index 0 (the oldest position), and the true
oldest token's layer-l slice is destroyed while its `(l',kh')` slices
for `l' != l` still answer as committed — a torn token readable across
layer boundaries. Each layer's attention then sees a different set and
a different order: layers `0..L-2` see `{current @ pos 0, minus oldest
@ this layer}`; layer `L-1` (post-commit) sees `{oldest gone, current
@ last}` — the only correctly ordered read of the pass.

Reach bound: the shipped `assistant` domain pins
`fail_on_context_full: true` (`assistant/src/main.rs:658`), so the
wrap never happens in the shipped posture — but the wrap is the
crate's own advertised sliding-window mode (explicitly enabled by
`engine.rs`'s `fail_on_context_full: false` arm and exercised by
`decode/tests/generate.rs:189`), and the tearing is silent wrong data,
not an error. Same advertised-mode reach class as F-LLM-1-2. Fix
sketch: same seam fix as F-KVCACHE-1-1 — if commit/visibility becomes
a count (not a coordinate), eviction can be made token-atomic: hold
the victim slot's logical membership until the whole token's slices
are replaced, or evict at `push` entry rather than at the commit
coordinate.

### F-KVCACHE-1-3 (major) — `SequenceId` is a bare index with no generation: `end_sequence` + `start_sequence` recycles the slot and a stale handle silently aliases the new sequence's KV — cross-sequence memory bleed at the advertised ring-3 seam

```rust
// multi.rs:6-7 — the public handle is a raw index, nothing else:
pub struct SequenceId(pub usize);

// multi.rs:59-65 — SequenceState carries no generation/epoch either:
pub struct SequenceState {
    pub active: bool,
    pub len_tokens: usize,
    pub head_token: usize,
    pub block_count: usize,
}
```

Every operation gates on `sequence_states[sid].active` alone
(`start_sequence` :228, `push_full_token` :433, `get_key`'s chain
:513). `end_sequence` frees the blocks and clears the bit
(:242-246); `start_sequence` re-mints the identical index. A caller
holding `SequenceId(3)` for conversation A, ending it, then starting a
new conversation that lands slot 3, reads and writes the **new**
sequence's KV through the stale handle with no error — the attention
memory of one conversation bleeds into another. This is exactly the
lane's "generation counter gaps — a recycled slot answering as the
wrong sequence" axis: there is no counter to gap.

Reach bound: latent in-tree — no production caller of
`MultiSeqKvCache` exists yet (census: only `llm_agent`'s smoke via
`veridianos_ring3_kv_entry`); but `VeridianKvRuntime` is the
*designed* ring-3 door and hands raw `SequenceId`s to whoever drives
it, and a session-pool/restart pattern is the obvious consumer. Filed
major because the defect is in the seam's contract, not in a distant
caller's misuse: any multi-tenant assistant that ends and restarts
sequence slots gets silent aliasing by default. Fix sketch: widen
`SequenceId` to `(slot, generation)` with a per-slot `generation: u64`
in `SequenceState`, bumped at `start_sequence`/`end_sequence` and
checked at every entry; `InvalidSequence` on mismatch. Alternatively
document `SequenceId` as single-shot-with-pool-discipline and put the
generation on the adapter — but then the adapter, not the cache, must
be the only door.

### F-KVCACHE-1-4 (minor) — `MultiSeqKvCache::push_full_token` returns `Ok(next_len - 1)` — a stored-count index where both siblings return the physical slot written; under wrap it is a constant `capacity - 1`

```rust
// multi.rs:497-501 — the divergent return arm:
self.sequence_states[sid].len_tokens = next_len;
self.sequence_states[sid].head_token =
    (state.head_token + 1) % self.config.shape.capacity_tokens;
Ok(next_len - 1)
```

vs. the contract the paged twin was fixed to match (F-LLM-1-8):

```rust
// paged.rs:172-175 — "Physical slot, matching the ring's return
// contract — under wrap `len_tokens - 1` was a stored-count index,
// not the slot just written"
Ok(physical_slot)
// ring.rs:119 — Ok(slot), the physical slot
```

The multi return is wrong in *both* directions: pre-wrap it returns
the logical append index while the physical slot is block-mapped
elsewhere (`p_block * block_size + offset` with `p_block` drawn from
the free stack); at wrap it degenerates to `capacity - 1` on every
push. The F-LLM-1-8 corrective aligned `paged.rs` and missed the same
arm in `multi.rs` — the defect class persisted inside the same crate.

Reach bound: latent — no in-tree caller of `MultiSeqKvCache` reads the
return today. Any future caller that treats the return as "the slot I
just wrote" (e.g. a read-back or bookkeeping) gets silently wrong
indices. Fix sketch: return the computed `physical_slot` and, if the
logical index is wanted, expose it separately (or document the
`Ok(next_len - 1)` semantics on the signature — but divergent
contracts across three same-named methods is the defect itself).

### F-KVCACHE-1-5 (minor) — `push_token`'s commit-by-coordinate convention is implicit and unasserted: a caller that reaches `(L-1,H-1)` early commits a half-written token; one that never reaches it never commits — nothing distinguishes either

The gate at ring.rs:111 trusts that callers iterate
`(layer, head)` lexicographically and completely. There is no doc on
`push_token` stating the ordering requirement, no per-token write
bitmap, and no assertion. Failure modes available to any caller:

- push `(L-1,H-1)` first (reversed or head-major iteration): the token
  commits with only that slice written — `len_tokens` advances and
  every other `(l,h)` slice reads as the *evicted* occupant's stale
  data; subsequent pushes for the same token land in the **next** slot
  (one logical token now straddles two physical slots).
- push only a subset of heads/layers and stop: all writes sit in one
  slot, never committed — dead bytes that get silently overwritten by
  the next real token; reads under-report `len_tokens` forever.
- push `(L-1,H-1)` twice: mints a phantom committed token whose only
  fresh data is one slice.

Reach bound: both in-tree callers (gguf/stub) iterate `l`-outer,
`kh`-inner, complete — conformant today; the hole is that nothing in
the API says they must, and a partial push (early `?`-return mid-loop,
a future per-head-computed model) corrupts by shape, not by bounds.
Fix sketch: document the lexicographic-all-slices precondition on
`push_token` and preferably enforce it — carry `expected_layer`/
`expected_head` cursors that refuse a `push_token` whose coordinate
isn't the next expected one (`InvariantViolation`), which also makes
F-KVCACHE-1-1's visibility story explicit.

### F-KVCACHE-1-6 (minor) — `pos_head` exists only on `RingKvCache`: the F-LLM-1-2 fix never reached `BlockKvCache`/`MultiSeqKvCache`, whose `len_tokens` is still the only position signal — the frozen-RoPE class reopens for their wrap-mode consumers

`ring.rs:20` carries the monotonic `pos_head` added by the a-llm-corr
corrective precisely because `len_tokens` saturates at capacity and
cannot derive an eviction-safe RoPE position. `BlockKvCache` offers
`SlidingWindow` wrap but no `pos_head`/`head_token` read (its
`head_token` is private, `len_tokens` saturates identically
:97-99,170); `MultiSeqKvCache` likewise (per-sequence `head_token`
private, `sequence_len` saturates). A wrap-mode consumer of either
flavour re-derives `pos` from `len_tokens` and freezes at capacity —
the exact defect F-LLM-1-2 closed on the ring. Latent: no wrap-mode
consumer of either flavour exists in-tree. Fix sketch: add `pos_head`
to both structs with the same "absolute sequence index of the next
completed token" contract.

### F-KVCACHE-1-7 (minor) — fork + sliding-window is a dead-end posture: once a sequence carrying shared blocks wraps, every push lands `SharedBlockWrite` with no unshare/copy path; and `prefix_tokens == 0` mints an active empty sequence

`push_full_token` refuses writes into a shared block
(multi.rs:461-465 `ref_counts[physical_block_index] > 1 →
SharedBlockWrite`). After `fork_sequence_prefix`, a target whose head
wraps into the shared prefix — which happens exactly when it reaches
capacity under `SlidingWindow` — can never push again: the error is
typed (not corruption) but permanent, and the crate offers no
unshare/copy-on-write operation (README disclaims COW by design). A
`prefix_tokens == shape.capacity_tokens` fork therefore mints a
sequence that is unwritable on its very next post-wrap push. Also,
`fork_sequence_prefix(…, 0)` passes every check (`0 % block_size ==
0`, `blocks_to_share == 0`) and activates a zero-block sequence —
legal but undocumented. Fix sketch: state the dead-end on the
function's docs (a fully-shared sequence under `SlidingWindow` is
terminal), or make wrap-mode `push_full_token` allocate a fresh block
into the table slot when the mapped one is shared (real COW-lite), or
refuse `prefix_tokens == 0`/`== capacity` upfront.

### F-KVCACHE-1-8 (nit) — `block_ref_count` reports an out-of-range physical block as `InvariantViolation`, and the crate's only `unwrap()` lives in `validate_invariants`

```rust
// multi.rs:291-294 — caller-visible OOB mislabeled as internal corruption:
if physical_block >= self.config.total_physical_blocks {
    return Err(KvCacheError::InvariantViolation);
}
```

`InvariantViolation` is the error the O(N²) integrity checker uses for
*broken internal state*; a caller passing `physical_block >= total` is
an input error — the alphabet has `BlockOutOfRange` for it. And
multi.rs:641's `self.block_ref_counts.as_ref().unwrap()` is the only
unwrap in the crate — provably safe (guarded by `ref_counts_enabled()`
one line up) but stylistically off-convention for a
typed-error-everywhere crate. Fix sketch: `BlockOutOfRange` +
`let Some(ref_counts) = self.block_ref_counts else { … }`.

### F-KVCACHE-1-9 (nit) — `BlockKvCache`'s `block_table` is a write-once identity map: the "logical-to-physical" indirection is initialized `block_table[i] = i` and no API ever remaps it — vestigial machinery reading as functional paging

```rust
// paged.rs:65-67 — the only write the table ever gets:
for i in 0..block_count {
    block_table[i] = i;
}
```

Every lookup (`logical_to_physical_token_slot` :133,
`push_full_token` :149) resolves `block_table[i] == i` — the mapping
is permanent identity; there is no allocation, remap, or per-block
eviction anywhere in the file. Safe (the host can't mutate the
borrowed slice while the cache lives; every resolved slot is
in-bounds) but the mechanism is dead — the "paged" cache is a flat
ring wearing a table. Fix sketch: either implement real block
remapping (per-block eviction, relocation) or replace the table with
the arithmetic and drop `BlockTableTooSmall`/`block_table` parameter.

### F-KVCACHE-1-10 (nit) — `VeridianKvRuntime` exposes no read surface, and the smoke never reads back: the advertised ring-3 door can write, fork and free a sequence's KV but cannot answer a single attention read

The adapter (`ring3_adapter.rs:76-110`) forwards `start_sequence`,
`end_sequence`, `push_full_token`, `fork_sequence_prefix`,
`validate_invariants` — and nothing else: no `get_key`, `get_value`,
`sequence_len`, `sequence_is_active`, `free_physical_blocks`. A ring-3
model path written against the advertised door cannot perform the read
half of attention without dropping to the raw `MultiSeqKvCache` the
adapter wraps privately. The smoke
(`ring3_static_buffers_smoke.rs:16-89`) mirrors the gap: it pushes,
forks, validates, and ends — it never calls `get_key`/`get_value`, so
a broken read path would pass the advertised validation entry
(`veridianos_ring3_kv_cache_smoke_entry`) that `llm_agent` runs at
boot. Fix sketch: forward the read API and assert one value round-trip
in the smoke (write a known K, `get_key` it back).

### F-KVCACHE-1-11 (nit) — `pos_head += 1` is a plain add at the documented boundary: "never wraps short of `usize::MAX`" is true, but at `usize::MAX` itself it is a debug panic / release wrap, and the doc doesn't name the edge

```rust
// ring.rs:15-20 — the contract text:
// "a monotonic counter that never saturates and never wraps short of
//  usize::MAX"
// ring.rs:116 — the mechanism:
self.pos_head += 1;
```

Unreachable in practice (2^64 tokens is not a real context), but the
claim's edge is exactly where behaviour changes — debug builds panic
on overflow instead of the documented "never wraps". Same plain-add
family as `len_tokens += 1`/`head_token` (those are bounded by
`capacity_tokens`; `pos_head` is the unbounded one). Fix sketch:
`self.pos_head = self.pos_head.wrapping_add(1)` with the wrap contract
stated, or `checked_add` returning `InvariantViolation` — plus one
doc line naming the boundary.

## C. Class cross-check

| hunting axis | result |
|---|---|
| wrap-around index arithmetic (the classic ring OOB) | **clean on bounds** — every wrap is `% capacity`/`% block_size` on values validated `> 0` at construction; `logical_to_physical*` is `head + logical` where `head < cap` and `logical < len ≤ cap` — no OOB constructible. The *semantic* wrap defects are F-KVCACHE-1-1/-2 (ordering/visibility), not bounds |
| eviction races / stale-slot reads | **F-KVCACHE-1-2** — single-threaded (`&mut`), so no race, but the wrap evicts per-slice mid-forward leaving a torn token; stale logical-index reads post-wrap are the documented contract (no generation on logical indices — `pos_head` provided as the absolute source) |
| generation counter gaps (recycled slot answering as wrong sequence) | **F-KVCACHE-1-3** — `SequenceId`/`SequenceState` carry no generation; ring logical indices intentionally have none (documented); recycled *physical* blocks do alias new owners' data by design (fresh push overwrites before any read of it can happen — reads are table-gated) |
| capacity bounds vs claimed bounds | **clean** — `required_len`/`KvMemoryPlan`/`MultiSeqMemoryPlan` all `checked_*`; buffer-sufficiency checked at every constructor; `len_tokens ≤ capacity` invariant holds by construction |
| truncation `as` on seq/len | **clean** — zero `as` casts in the entire crate (grep-verified: only `as` occurrences are `as_ref()`/`as_mut()` method calls) |
| partial-write visibility (reader sees half a slot) | **F-KVCACHE-1-1/-2** — the crate's own design: `push_token` is per-slice and commits by coordinate, so interleaved `get_*` between micro-pushes reads a torn slot (and a full ring's logical-0 slot *is* the in-flight slot); `push_full_token` on all three caches is token-atomic — key/value lengths are gated before any copy, so a rejected input writes nothing |
| aliasing between read/write views | **clean** — `&mut` exclusivity on all buffers makes host aliasing impossible while the cache lives; `get_*` return `&[T]` bounded by `vector_range` |
| panic-on-input reachable from model-side dims | **clean** — every public door returns `KvCacheError`; no `assert!`/`panic!`/`unwrap`/`expect` on any non-test path (the one `unwrap` sits inside `validate_invariants` guarded by `ref_counts_enabled()`); shape/dim/coordinate/sequence inputs all typed-refused |
| assistant/tool seam handing sequence ids | **F-KVCACHE-1-3/-10** — `SequenceId` has no generation; the advertised adapter door omits the read surface entirely |
| refcount/free-stack symmetry | **mostly clean** — dec-then-pool ordering correct (shared block returns to pool only at last ref); `free_block_count` can't exceed `total_physical_blocks` by construction; edge cases (zero-rc mapped block → pooled; OOB query mislabeled) filed as F-KVCACHE-1-8 class nits |
| doc claims vs code | **F-KVCACHE-1-5/-9/-10/-11** — `push_token`'s ordering contract unwritten; `paged` advertises mapping that is identity; adapter/smoke surface incomplete; `pos_head` doc's boundary unnamed. README/manifest disclaimers (no COW/FFI/threading) are honest |

## D. Verified CONFORMANT (honest negatives)

- **No OOB anywhere in the layout engine** — `KvLayout::offset`'s
  unchecked `layer*layer_stride + head*head_stride + slot*stride +
  dim` is provably `< required_len` because every coordinate is
  bounds-checked first and `required_len` itself is `checked_mul`'d at
  construction; `vector_range`'s `start + head_dim` ≤ `required_len`
  by the same argument. All indexing into `keys`/`values` goes through
  these ranges against buffers sized `>= required_len`.
- **F-LLM-1-2's fix holds** — `ring.rs:20,70-72,116` carry `pos_head`
  as the monotonic absolute position; both real callers use it for
  RoPE (`gguf_model.rs:607`, `stub.rs:349`).
- **F-LLM-1-8's fix holds** — `paged.rs:172-175` returns
  `Ok(physical_slot)` per the ring contract, and the planner's
  `total_kib`/`total_mib_ceil` use `saturating_add` (the noted
  `+1023` wrap is closed).
- **No panic path from model inputs** — shape/dim/coordinate/sequence
  errors are all typed `KvCacheError`; `corrupt_state_for_testing` is
  `#[cfg(test)]`-gated; the single `unwrap` (multi.rs:641) is guarded.
- **Key/value writes are length-gated before any copy** — both
  `push_full_token` arms check `keys.len() == per_token_len` and
  `values.len() == per_token_len` up front; `push_token` checks
  `head_dim` equality before `copy_from_slice`. A rejected call writes
  nothing.
- **`fork_sequence_prefix` is transactional** — a full validation pass
  (bounds + `RefCountOverflow`) precedes the mutation pass; source
  wrapped order is correctly linearised into the target via
  `(src_head + logical) % cap`; target `head_token = prefix % cap`
  appends after the shared prefix.
- **Free-stack + refcount accounting is symmetric** —
  `clear_sequence`'s dec-then-pool ordering returns a shared block only
  when the last owner drops it; `free_block_count` is bounded by
  `total_physical_blocks`; `validate_invariants` cross-checks table,
  counts, and stack for dups/orphans — and its own corrupt battery
  exercises all 12 break classes.
- **`MultiSeqKvConfig::validate` is closed** — zero-rejection on every
  dim, `capacity % block_size == 0`, `max_blocks_per_sequence ==
  capacity / block_size`, `total_physical_blocks >=
  max_blocks_per_sequence` — the table geometry it promises is the one
  `new_internal` sizes.
- **`LlmAttentionShape::kv_shape` enforces real GQA** — `kv_heads ≤
  query_heads` and exact divisibility; a malformed attention shape
  fails before any allocation arithmetic.
- **No `as` truncations, no `unsafe`, no heap** — `#![forbid(unsafe_code)]`,
  zero `as` casts on indices/lens, zero allocation; all buffers are
  caller-supplied slices.
- **Caller census is small and known** — in-tree: `assistant` (ring,
  `fail_on_context_full: true`), `assist_engine/decode` engine +
  `gguf_model`/`stub` forward impls + tests (incl. one
  `fail_on_context_full: false` arm), `llm_agent` smoke via the ring3
  entry. `BlockKvCache`, `MultiSeqKvCache`, and `VeridianKvRuntime`
  have **no** non-smoke in-tree callers — their seams are designed but
  unwired, which is why F-KVCACHE-1-3/-4/-6/-7 read latent.

## E. Reproduction notes

- **F-KVCACHE-1-1 (host arithmetic):** `RingKvCache::new(shape{L=2,
  H=1,D=1,cap=4}, k, v)`; `push_token(0,0,…)` (layer 0 only) →
  `len_tokens() == 0` and `get_key(0,0,0)` → `TokenOutOfRange` — the
  just-written slice is unreadable until `(1,0)` lands. The decode
  callers' `let len = kv.len_tokens()` after a non-final layer's
  pushes therefore excludes the current token by construction.
- **F-KVCACHE-1-2 (host arithmetic):** fill a cap-2/L=2 ring to full,
  then `push_token(0,0,new)` — `get_key(0,0,0)` now returns `new`'s
  data (the in-flight token) presented as the oldest token while
  `get_key(1,0,0)` still returns the true oldest's layer-1 slice:
  cross-layer tear observable in one call each.
- **F-KVCACHE-1-3 (host arithmetic):** `start_sequence(SequenceId(0))`,
  push, `end_sequence`, `start_sequence(SequenceId(0))`, push A-data —
  a held `SequenceId(0)` now reads/writes the new sequence; no error,
  no distinguishing signal.
- **F-KVCACHE-1-4..11 (source pins):** anchors asserted verbatim in
  `r_kvcache_audit1.rs`; no state change required.

## F. Pins

`kernel/tests/r01a-host/src/r_kvcache_audit1.rs` (+`pub mod
r_kvcache_audit1;` at lib.rs END) — code-verbatim pins: report shape +
verdict cells + all eleven finding ids; `| audit-kvcache-1 |`
ledger-END row + sidecar fields; own-mod-LAST; the 11-file/1,992-LoC
census; the F-KVCACHE-1-1 commit gate + caller read pattern;
F-KVCACHE-1-2's `slot = self.head_token` + wrap map pair; F-3's bare
`SequenceId`/`SequenceState` shape; F-4's `Ok(next_len - 1)` beside
the siblings' `Ok(physical_slot)`/`Ok(slot)`; F-5's single
coordinate-gate site; F-6's `pos_head` presence/absence census across
the three caches; F-7's `SharedBlockWrite` gate + absent unshare;
F-8's `InvariantViolation` mislabel + guarded `unwrap`; F-9's
`block_table[i] = i` write-once + read sites; F-10's adapter `pub fn`
census without a read arm; F-11's `self.pos_head += 1` + docstring
anchor; and the conformant anchors (`forbid(unsafe_code)`, checked
planner arithmetic, F-LLM-1-2/-8 fix shapes, caller `fail_on_context_full`
posture, in-tree caller census).

## G. Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — green at
  baseline and post-pins (counts in the sidecar).
- `tools/check-abi-freeze.sh` — PASS.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` —
  clean; **zero kernel/src bytes moved** (report + pins + ledger +
  sidecar only — audit lane).
- Verbatim tails in the sidecar
  `kernel/logs/solo-integration/audit_kvcache_1.cmd.txt`.
