# REVIEW-KVCACHE-R1 — adversarial review of the kvcache-r1-corr corrective

Date: 2026-09-27. Branch `rev/kvcache-r1` off `hoplite/parion-f1e092d0`
tip `896906f0` (the corrective merge itself: `corr/kvcache-r1` =
`a1b5256c` "kvcache-r1-corr: ×4"). Review lane — findings filed, no
code fixed (pin file + this report + ledger row + sidecar only; zero
kernel/src bytes moved).

Under review: `git diff 3ab7a651..896906f0` on
`crates/microtensor-kv-cache` (2,373→2,736 LoC, incl. new cfg(test)
module `r1_regression_tests.rs`). Claims under test: **R-2 FIXED**
(fork derives its block set from `logical_to_physical_token_slot`;
`share_whole_blocks` gates sharing to partial + block-aligned full
sources; unaligned full sources copy token-wise into fresh pool
blocks with `OutOfPhysicalBlocks` before minting), **R-1 FIXED**
(`checked_add` precedes the first mutation in ring/paged/multi;
`commit_token` infallible), **R-3 dispositioned** (dead arms kept as
defense-in-depth + documented `resolve() ⇒ active` invariant),
**R-4 FIXED** (the "before any state moves" doc claim true of all
three flavours).

Verdict: **REVISE** — `0c/0M/2m/1n` (0 critical / 0 major / 2 minor /
1 note). The R-2 fix is correct in every fork shape and R-1's
ordering holds in all three flavours; both minors are honesty
regressions the corrective introduced — a documented invariant that
is falsified (the "dead" arms are the fabricated-handle refusal
path), and a bound that was silently dropped from the share path.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|---------------------------|------------------|
| R-KVCACHE-R1-1 | **minor** | `crates/microtensor-kv-cache/src/multi.rs:70` (`derive(Default)`), `:260-269` (resolve), `:533-536` (`sequence_is_active`); doc claims at `:72-78`, `:256-259`, `:528-532`; arms at `:308-309,:388-390,:511-512,:522-523,:554-555,:689-690` | **The R-3 disposition's documented invariant — "a resolved handle always observes `active == true`" — is falsified.** `SequenceState` derives `Default` (:70), so a never-minted slot carries `generation: 0`; a fabricated `SequenceId{slot:0, generation:0}` passes `resolve()` (slot in range :262, generation matches :265) and `sequence_is_active` returns **`Ok(false)`** — the bool :530-532 names "contract surface, unobservable while the `SequenceState::active` invariant holds". Verified empirically: all six `SequenceInactive` arms fire on the fabricated handle (`sequence_len`, `sequence_pos_head`, `push_full_token`, `get_key`/`get_value` via l2p :689-690, `clear_sequence`/`end_sequence`, `fork_sequence_prefix`-as-source) — they are the fabricated-handle refusal path, **live code, not dead code**; after the slot mints (generation 1) the same fabrication goes stale → `InvalidSequence`. The behavioural posture is safe — every arm still refuses correctly — but the disposition's invariant is wrong as stated, and `SequenceId`'s doc (:11-13) admits only the copied-live-generation fabrication, not the gen-0-default hole. | Reword the invariant ("a *minted* handle that resolves observes `active`"; name the arms the fabricated/default-generation refusal path), or close the hole (initialise generations nonzero at construction, or have `resolve`/`sequence_is_active` consult `active`). |
| R-KVCACHE-R1-2 | **minor** | `crates/microtensor-kv-cache/src/multi.rs:435-446` (validation leg: `slot = logical_to_physical_token_slot(...)`, `p_block = slot / block_size` :439, `ref_counts[p_block]` :441) and `:453-461` (mutation leg :456-459); l2p `:683-715` (only `usize::MAX` refused :710-711) | **The fork's share path dropped the pre-corr `p_block >= total_physical_blocks → InvariantViolation` bound** (present at `3ab7a651` multi.rs:415-416 in the same validation loop). `logical_to_physical_token_slot` refuses only `usize::MAX` table entries; a corrupt `sequence_block_table` entry ≥ `total_physical_blocks` maps to `slot / block_size ≥ total` and indexes `ref_counts` unchecked → **index-out-of-bounds panic** (validation leg :441 clean-panic; mutation leg :459 mid-mutation panic after `table[tgt+i]` writes at :457) where the old code returned a typed `InvariantViolation`. Reachability: `sequence_block_table` is host-owned `&'a mut` memory exclusively borrowed while the cache lives, so the state is reachable only via corruption (`corrupt_state_for_testing`, cfg(test)) — the bound existed for exactly that state; `clear_sequence`'s unchecked `ref_counts[p_block]` (:316-321) carries the same posture pre-existing, but inside this diff the local guarantee regressed. | Restore `if p_block >= self.config.total_physical_blocks { return Err(InvariantViolation) }` after `p_block = slot / block_size` in the validation leg (the mutation leg then inherits it), or bound inside l2p. |
| R-KVCACHE-R1-3 | note | `crates/microtensor-kv-cache/src/multi.rs:431-434` (claim), `:435-449` (validation), `:463-490` (copy legs), `:493-501` (mint) | **"A copy fork refuses dry before any mutation runs" holds for every healthy state — but is not transactional under corrupt input.** All `?`s in the copy legs are unreachable absent corruption: `resolve`/active/`TokenOutOfRange` are pre-guarded (source active + `prefix ≤ len`), `vector_range` bounds `token_slot ≥ physical_capacity → TokenOutOfRange` (`layout.rs:56-58`), and the pool check :447-449 runs before the `// Mutation pass.` marker :451. Under a corrupt source-table entry ≥ `total_physical_blocks` the validation probes return `Ok` (l2p only refuses `usize::MAX`), then `vector_range` refuses mid-copy (:483/:485): popped blocks + a half-written, never-minted target table leak — undetectable except via `validate_invariants`. Corrupt-state only; recorded for honesty, not as a blocking defect. | Either a one-line honesty qualifier on the comment, or the same bound from R-KVCACHE-R1-2 applied to `slot`/`p_block` in the probes (which also restores dry-refusal under corruption). |

## Axis dispositions

**Axis 1 — R-2 closure truth: VERIFIED.** Enumerated every fork
shape on the live API (`r2_aligned_partial_share_then_cow_unwrap_functional`,
`r2_unaligned_full_copy_shares_nothing_functional`,
`r2_copy_fork_of_cow_source_functional`,
`r2_fork_refusal_census_functional`):

- **partial source** (`len < cap` ⇒ `head == len`, identity block
  map): shares the exact blocks; forked target's logical prefix
  serves the source's tokens in order; the target's own pushes
  COW-unshare correctly on wrap (source's ref returns to 1).
- **aligned-full** (`head % bs == 0`): `slot / bs` lands exactly on
  the physical block — `abs % bs == 0` makes the whole-block
  translation sound; both blocks shared, refs 2.
- **unaligned-full** (`head % bs != 0`): `share_whole_blocks` false →
  token-wise copy through the same l2p the read path uses; NO source
  block is shared (refcount multiset stays ≤1 — the positional-alias
  failure mode the bug lived in is now impossible); target mints
  `head = prefix % cap`, `pos_head = prefix` — canonical form.
- **chained**: fork of a COW'd (partially-shared, unaligned) source
  copies across its owned+shared blocks and shares neither; the
  still-shared block keeps ref 2.
- **refusals**: `EmptyPrefix` (prefix 0, :396-400), `PrefixTooLong`
  (prefix > len :403-405; the `prefix > capacity` arm :407-409 is
  dead — `prefix ≤ len ≤ cap` always — harmless), empty source →
  `PrefixTooLong`, unaligned prefix → `PrefixLengthNotBlockAligned`
  (:411-413), active target → `SequenceAlreadyActive` (:391-393),
  target OOB → `InvalidSequence` (:384-386), fabricated/stale source
  → `SequenceInactive`/`InvalidSequence`, non-refcounted cache →
  `RefCountsUnavailable` (:377-379). No refusal moved state
  (free-count / refcount multiset / active count identical).
- `blocks_to_share ≤ max_blocks_per_sequence` holds structurally
  (`validate()` :57 forces `mbps == cap / bs`) — no cross-slot table
  write is possible.
- `OutOfPhysicalBlocks` fires before any mutation for the copy shape
  (:447-449) — the claim's dry-refusal is ordered correctly (see
  R-KVCACHE-R1-3 for the corrupt-state caveat).

**Axis 2 — R-1 ordering + infallible commit: VERIFIED.** All three
flavours compute `pos_head.checked_add(1)` before the first state
mutation — ring `push_token` (:169-173 → writes :178-179 →
`inflight_slices += 1` :181 → `commit_token` :183), ring
`push_full_token` (:201-205 → writes :211-220 → `commit_token` :222),
paged (:174-177 → `insert_slot` :179 → write loop :187-197), multi
(:567-570 → first mutation :638-641). `commit_token` (`ring.rs:233-240`)
is a private infallible seam: both call sites pass the pre-checked
`next_pos`, no `commit_token()?` survives, and nothing outside the
module can invoke it — there is no path that commits an unpriced
flight (a hypothetical un-checked caller could only mint a wrong
`pos_head`, never panic). The horizon refusal is now clean: refused
pushes leave no written cells and no wedged `inflight_slices`.

**Axis 3 — new-code defects: findings R-KVCACHE-R1-2/3.** The copy
loop's `?`s are unreachable on healthy inputs (each refusal class is
pre-guarded); the dropped `p_block` bound and the corrupt-state
mid-mutation leak are filed above. `r1_regression_tests.rs` covers
the wrapped-unaligned copy shape, the aligned-wrapped share shape,
and three horizon refusals — it does NOT cover a copy-fork of a
still-shared source or the refusal census; those live in this lane's
pins instead.

**Axis 4 — R-3 disposition honesty: finding R-KVCACHE-R1-1.** The
"kept as defense-in-depth" story is wrong in a precise way: the arms
are live — they are how fabricated (incl. default-generation)
handles are refused — and the claimed `resolve() ⇒ active` invariant
fails for never-minted slots. Behaviour is safe; the documentation
overclaims.

**Axis 5 — pin honesty: VERIFIED.** `r_kvcache_r1_corr` pins drive the
production API (`new_with_ref_counts`, `fork_sequence_prefix`,
`push_full_token`, `get_key`, `sequence_len`, `sequence_pos_head`,
`active_sequences`, `validate_invariants`); the two re-aimed
`r_kvcache_rev1` defect pins assert post-fix truth (logical prefix
`{T1,T2}`, full-fork order `{T1,T2,T3,T4}`, `OutOfPhysicalBlocks` on
a dry pool, hoisted `checked_add` anchors) — `Re-aim (kvcache-r1-corr)`
markers: 2 in rev1, 3 in audit1. This lane re-aims nothing.

**Axis 6 — crate hygiene: VERIFIED.** `#![no_std]` +
`#![forbid(unsafe_code)]` intact; zero `as` casts and zero
`unwrap`/`expect`/`panic!`/`assert!` across the eleven production
sources; every wrap is `% capacity`-guarded; `error.rs` untouched —
the alphabet is the same 30 unit variants, `EmptyPrefix` still last
(`git diff 3ab7a651..896906f0 -- error.rs` empty).

**Axis 7 — caller census: VERIFIED.** `gguf_model.rs`/`stub.rs` keep
the lexicographic `push_token` loops + `len_tokens`/`get_key`/
`get_value` reads; `kv_cache_smoke.rs` still calls
`veridianos_ring3_kv_cache_smoke_entry()`; `assistant/src/main.rs`
keeps `RingKvCache` wiring. No caller reaches `commit_token`,
`SequenceId`, or `MultiSeqKvCache`; the diff touches no caller file.

## Re-aims

None required: `successor_admits` MODS/ROWS sorted inserts
(`"r_kvcache_r1_rev"` between `"r_kvcache_r1_corr"` and
`"r_kvcache_rev1"`; `"| kvcache-r1-rev1 |"` between
`"| kvcache-r1-corr |"` and `"| kvcache-rev-1 |"`) admit this lane's
END placements through the union. This lane's finding pins
(`r3_resolve_implies_active_claims_source`,
`share_path_pblock_bound_dropped_source`,
`r3_fabricated_gen0_resolves_and_arms_fire_functional`) deliberately
bind *current* defect truth — a corrective that rewords the
invariant or restores the bound flips them and re-aims.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel`
- `cargo test -p microtensor-kv-cache` (neutral cwd — the workspace's
  `-Zbuild-std` collides with the test harness sysroot, E0152)

Results and the commit SHA are recorded in the sidecar
`kernel/logs/solo-integration/kvcache_r1_rev1.cmd.txt`.
