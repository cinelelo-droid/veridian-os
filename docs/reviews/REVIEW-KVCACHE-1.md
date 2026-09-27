# REVIEW-KVCACHE-1 — adversarial review of the a-kvcache-corr corrective

Date: 2026-09-27. Branch `rev/kvcache-1` off `hoplite/parion-f1e092d0`
tip `bdf86d48` (the corrective merge itself: `corr/kvcache-1` =
`05feba3b` "a-kvcache-corr: ×11"). Review lane — findings filed, no
code fixed (pin file + this report + ledger row + sidecar only; zero
kernel/src bytes moved).

Under review: the a-kvcache-corr corrective's claim list
(`docs/a-kvcache-corr.md`) — 11/11 findings closed on
`crates/microtensor-kv-cache` (1992→2373 LoC): `inflight_slices`
cursor + `commit_token()` seam (F-1/F-5), token-atomic wrap eviction
(F-2), `SequenceId{slot,generation}` + `resolve()` (F-3),
physical-slot return parity (F-4), `pos_head` on block/multi (F-6),
COW unshare + `EmptyPrefix` (F-7), `BlockOutOfRange` + let-else (F-8),
`block_table` disposition (F-9), adapter read surface (F-10), checked
`pos_head` ×3 (F-11).

Audit under closure: `docs/audit-kvcache-1.md` (0c/3M/4m/4n).

Verdict: **REVISE** — `0c/1M/1m/2n` (0 critical / 1 major / 1 minor /
2 notes). All eleven claimed fixes verify in merged truth; the major
is a pre-existing fork-mapping defect the corrective made reachable
end-to-end (full-source forks are now legal and COW-writable), and
the minor is the F-11 ordering claim holding in one of three
implementations.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|---------------------------|------------------|
| R-KVCACHE-REV-1-1 | **minor** | `crates/microtensor-kv-cache/src/ring.rs:170-175,203-208,218-229` + `crates/microtensor-kv-cache/src/paged.rs:180-195` vs `crates/microtensor-kv-cache/src/multi.rs:511-517` | **`pos_head`'s `checked_add` runs after the writes in two of three implementations.** The report claims the bumps are "computed *before* any state moves (a refused push leaves the cache untouched)" (`docs/a-kvcache-corr.md:106-107`) — true only in `multi.rs`, where `next_pos` is computed at :511-514 before `insert_slot` is even read (:517) and the write loop (:578-588). In `ring.rs` the check lives inside `commit_token()` (:218-222), invoked at :175 and :208 — i.e. after the slice writes (:170-171, :203-204) and after `inflight_slices += 1` (:173). In `paged.rs` `checked_add` (:193-195) follows the whole write loop (:180-190). At the `pos_head == usize::MAX` horizon a refused push is not clean: `ring.push_full_token` and `paged.push_full_token` leave the victim cell overwritten while it still maps a committed logical index (head/len unbumped → old index serves new bytes); `ring.push_token` leaves `inflight_slices == layers*kv_heads`, wedging the cursor — every later `push_token` returns `PushOrderViolation` and `len_tokens()` reports a phantom in-flight index answering only its written slices until `clear()`. Unreachable horizon (2^64 tokens) → minor; the dishonesty is the ordering claim, not a reachable hole. | Compute `next_pos` before the write legs in ring (`push_token`/`push_full_token` pre-check `pos_head`) and paged, matching multi's order; or narrow the doc claim to multi. |
| R-KVCACHE-REV-1-2 | **major** | `crates/microtensor-kv-cache/src/multi.rs:402-441` (`src_is_full` :402, `src_head` :403, `(src_head + logical_token) % capacity` :408-411/:428-431, `logical_block_idx_src = absolute_token_src / block_size` :433) | **A fork of a wrapped source whose `src_head % block_size != 0` shares the wrong physical blocks — the forked "prefix" is rotated by `src_head % block_size`.** The share loop translates window-logical block starts to absolute tokens correctly (`(src_head + i*block_size) % capacity`), but then installs the *block containing* that token (`abs / block_size`) — when `src_head` isn't block-aligned the block boundary and the window boundary diverge: block `floor(src_head/bs)` holds the window's newest overwritten tokens in its low slots and the window start mid-block. Concrete run (cap=4, bs=2, source pushes T0..T4 → head=1, len=4, window {T1,T2,T3,T4}): `fork_sequence_prefix(src, tgt, 2)` shares src `table[0]` (absolute slots 0-1 = {T4,T1}) — the target's logical 0 answers **T4, the source's newest token**, and logical 1 answers T1; the correct prefix is {T1,T2}. `prefix = capacity` rotates the whole window: target reads {T4,T1,T2,T3}. Silent wrong KV — the same defect class the audit filed major on F-1/F-3 (data served at the wrong logical position). Reach: the mapping is pre-existing (unchanged context lines in the diff), but F-7 is what made this path live — `prefix == len_tokens` on a full source is now legal (:386-397) and the shared blocks became writable via COW (:527-547), so a wrapped fork both exists and keeps generating. Still latent: `fork_sequence_prefix` has no in-tree production caller (census: only the ring-3 smoke and pins, all on non-wrapped or block-aligned sources). | Refuse `src_is_full && src_head % block_size != 0` (extend the `PrefixLengthNotBlockAligned` refusal class), or share the prefix token-granular; either way the refusal/fix must pin the wrapped-source shape. |
| R-KVCACHE-REV-1-3 | note | `crates/microtensor-kv-cache/src/multi.rs:249-258` (resolve), `:284-293` (end_sequence), `:478-481` (sequence_is_active), SequenceInactive arms :298,:372,:462,:473,:500,:635 | **Post-`resolve()` active-bit arms are unreachable.** `active = false` is written in exactly one place — `end_sequence` :287 — immediately before the generation bump :291-292. A handle that survives `resolve()` matched the live generation, and the only path that flips `active` bumps that generation first: `resolve() ⇒ active == true`. So `sequence_is_active` can never return `Ok(false)` (stale handles get `InvalidSequence`, live ones `Ok(true)` — the smoke's `.is_ok()` check at ring3_static_buffers_smoke.rs:113 exercises the Err arm, never Ok(false)), and all six `SequenceInactive` arms are dead belt-and-suspenders. Harmless; the note records that the bool in `sequence_is_active`'s contract is unobservable. | Either accept as defense-in-depth (fine) or collapse the arms; if kept, a comment naming the invariant would stop a future reader hunting for the live path. |
| R-KVCACHE-REV-1-4 | note | `docs/a-kvcache-corr.md:106-107` vs `ring.rs:170-175` / `paged.rs:180-195` | **Doc drift riding R-1**: "computed *before* any state moves (a refused push leaves the cache untouched)" is asserted of all three flavours; it holds for `multi.rs` only. | Retitle the claim to multi, or land the R-1 hoist. |

## Axis dispositions

**Axis 1 — F-1/F-5 closure truth: VERIFIED.** `push_token(0,0)` then
`get_key(0,0, len_tokens()-1)` answers the just-pushed slice
(ring.rs:241-253: in-flight index = `len_tokens()-1` → `head_token`
with slice-gate `layer*kv_heads + head >= inflight_slices →
SliceNotCommitted` :252). Push-order violations refuse typed
(`PushOrderViolation` :163) and `push_full_token` mid-flight refuses
(:185-187). No path reads a stale committed bound: the only bound is
`len_tokens()` (the accessor, :104-109 — includes the in-flight token
when not full), and `is_full()` (:131-133) deliberately counts
committed tokens only, matching its doc (:99-102). New coverage in
the pins: `len_tokens()-1` cannot underflow (`inflight != 0` ⇒
`len_tokens() ≥ 1` since capacity ≥ 1 is layout-validated); the
in-flight branch is checked before the `len < cap` identity map so a
fresh ring mid-flight can't leak slot-0 garbage.

**Axis 2 — F-2 atomicity: VERIFIED.** Enumerated every resolvable
`(layer, head, logical)` coordinate mid-write on a full ring:
committed indices `0..cap-1` map to `(head+1+i) % capacity`
(ring.rs:263-271) — the slots `head+1 .. head+cap-1`, none of which
is `head`; the in-flight index `cap-1` maps to `head` with
slice-gating. The victim cell is unreachable the moment its first
slice is overwritten, and unpushed in-flight coordinates refuse
`SliceNotCommitted` rather than leaking torn bytes. Seam continuity
verified functionally: `(head+1)+i` mid-flight ≡ `head'+i` after
commit — no committed index moves at the commit boundary (pin
`f1_f2_commit_seam_continuity_and_victim_enumeration_functional`).

**Axis 3 — F-3 ABA closure: VERIFIED.** Every verb resolves:
`push_full_token` (:498), `get_key`/`get_value` (via
`logical_to_physical_token_slot` :628-636), `sequence_len` (:459),
`sequence_pos_head` (:470), `sequence_is_active` (:479),
`end_sequence`/`clear_sequence` (:284→:295-296), and
`fork_sequence_prefix` on the source (:363) — the last being the one
the corr pin didn't cover; pinned here. Generation bumps on both mint
(start :271, fork :443) and retire (:291-292) via `wrapping_add` —
the honest bound is a u64 wrap after 2^64 re-mints, documented in the
report; unreachable, not "checked". Fabricated `SequenceId{slot,
generation}` can't mint: the pub fields let you copy a live epoch,
not invent one (report :121-124 names this bound). Only
`corrupt_state_for_testing` bypasses `resolve()` — `cfg(test)`-gated,
intended. (R-3 records the consequence: post-resolve `!active` arms
are dead.)

**Axis 4 — F-7 COW: VERIFIED with one adjacent defect (R-2).**
Unshare pops a free block, `copy_within`s the whole shared block
across all layers×heads×block_size slots (:550-573), writes the
token, then drops the shared ref and installs the fresh block
in-place (:596-606) — `block_count` unchanged, `free==0` →
`SharedBlockWrite` typed refusal (:539-543). Orderings verified: COW
before write, refcount deltas after write, symmetric dead-end on both
sequences. Source-side wrap-write into a shared block (the direction
the corr pin didn't cover) unshares correctly and preserves the
fork's view — pinned. The defect is not the COW but what the fork
shares (R-2).

**Axis 5 — new-code defects.** R-1 (post-write `checked_add`, above)
plus clean edges: `inflight_slices` can't overflow (commit resets at
`== layers*kv_heads`, order-check binds `inflight < total`); the
cursor wedges only at the usize::MAX horizon (part of R-1);
`capacity=1` mid-flight leaves an empty committed window with only
the in-flight index answering — verified functionally; `commit_token`
on an empty flight is a no-op through the private helper (only the
`== total` arm calls it); `n_layers=1`/`kv_heads=1` single-slice
tokens commit atomically — pinned.

**Axis 6 — caller census: VERIFIED.** `gguf_model.rs:643-676` and
`stub.rs:387-421` push lexicographically per layer (`for kh in
0..kv_heads { kv.push_token(l, kh, …) }`) then read `len_tokens()` +
`get_key`/`get_value` — under the new contract the in-flight token's
written slices answer exactly the per-layer pattern they run.
`assistant/src/main.rs` drives the same `RingKvCache` path;
`llm_agent/src/kv_cache_smoke.rs` calls only the entry. No
out-of-crate `SequenceId`/`MultiSeqKvCache`/`commit_token` users.
No caller relied on the old commit-coordinate semantics (the old
order implicitly required the same push sequence — it just didn't
enforce it).

**Axis 7 — pin honesty: VERIFIED.** `r_kvcache_corr.rs` functional
pins drive the real `RingKvCache`/`MultiSeqKvCache`/`BlockKvCache`/
adapter/smoke-entry APIs — no re-implementation. The audit re-aims in
`r_kvcache_audit1.rs` are source anchors over flattened code (the
farm's convention for mechanism pins) backed by `contains`/`!contains`
mechanism needles, not vacuous `x >= N` counts; `re_aims_marked` pins
the marker census, which is a bookkeeping count, not a behavior
assert. My pin file adds the functional cases the corr pins left
unexercised (seam continuity, victim enumeration, all-verb stale
refusals, source-side COW, the R-2 rotation demonstration).

**Axis 8 — crate-level: VERIFIED.** `#![no_std]` +
`#![forbid(unsafe_code)]` intact (`lib.rs:1-2`); zero `as` casts and
zero `unwrap`/`expect`/`panic!`/`assert!` across all 11 crate sources
(enumerated in `crate_hygiene_and_closed_alphabet`); wrap arithmetic
is `% capacity`/`% capacity_tokens`-guarded everywhere and capacity ≥
1 is layout-validated (`layout.rs` `required_len`); the three new
refusals (`PushOrderViolation`, `SliceNotCommitted`, `EmptyPrefix`)
are appended unit variants matching the existing alphabet's style.

## Re-aims

No prior pin file tripped — `successor_admits` MODS/ROWS sorted
inserts (`"r_kvcache_rev1"` after `"r_kvcache_corr"`;
`"| kvcache-rev-1 |"` after `"| ipc-rev-1 |"`) admit this lane's END
placements through the union, so `r_kvcache_corr.rs`'s END pins stay
green untouched. Two pins in `r_kvcache_rev1.rs` deliberately bind
*current* observable defect truth (the R-2 rotation values, the R-1
check order anchors): a follow-up corrective fixing either flips
those expectations and re-aims them.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel`
- `cargo test -p microtensor-kv-cache`

Results and the commit SHA are recorded in the sidecar
`kernel/logs/solo-integration/kvcache_rev_1.cmd.txt`.
