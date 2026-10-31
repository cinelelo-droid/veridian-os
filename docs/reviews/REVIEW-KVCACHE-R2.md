# REVIEW-KVCACHE-R2 — adversarial review of the kvcache-r2-corr corrective

Date: 2026-09-27. Branch `rev/kvcache-r2` off `hoplite/parion-f1e092d0`
tip `6388010f` (the corrective merge itself: `a0aba07c`, merging
`corr/kvcache-r2` = `e7662ed0` "kvcache-r2-corr: ×3" into `5697bb55`).
Review lane — findings filed, no code fixed (pin file + this report +
ledger row + sidecar only; zero kernel/src bytes moved).

Under review: `git diff 5697bb55..a0aba07c` on
`crates/microtensor-kv-cache` (multi.rs + lib.rs + new cfg(test)
`r2_regression_tests.rs`; crate stays 13 files / 3,072 LoC). Claims
under test: **R-KVCACHE-R1-1 FIXED** (generation 0 is the never-minted
sentinel — a `SequenceId{slot, generation:0}` fabrication refuses
`InvalidSequence` at `resolve()`; a fabrication carrying an inactive
slot's current post-end epoch is refused `SequenceInactive` inside
`resolve()`; the six post-resolve `SequenceInactive` arms are now dead
defense-in-depth, census 7), **R-KVCACHE-R1-2 FIXED** (the
`p_block >= total_physical_blocks → InvariantViolation` bound is
restored on every table→`ref_counts` index the fork derives, plus the
copy leg's pop set), **R-KVCACHE-R1-3 FIXED** (the copy leg is
transactional — whole-range token probe + pop-set bound run before the
`// Mutation pass.` marker).

Verdict: **REVISE** — `0c/0M/2m/1n` (0 critical / 0 major / 2 minor /
1 note). All three claimed closures verify on every healthy path and
on every corruption class the shipped harness can drive; both minors
are boundary seams the corrective introduced or inherited — the
restored bound consumes l2p's *wrapped product* rather than the raw
table entry, so wrap-crafted entries evade it, and the new gen-0
sentinel collides with the `wrapping_add` generation epoch at the
u64::MAX horizon it itself names. The note records a non-compositional
refcount bound under intra-set duplicate corruption.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|---------------------------|------------------|
| R-KVCACHE-R2-1 | **minor** | `crates/microtensor-kv-cache/src/multi.rs:474-488` (per-block probe: `slot = l2p(...)`, `p_block = slot / block_size` :477, bound :478-480), `:503-508` (copy token probe), `:522-531` (share mutation), `logical_to_physical_token_slot` `:757-789` (only `usize::MAX` refused :784; unchecked `physical_block_index * block_size` :788); read-path consumers `get_key`/`get_value` :798-801 | **The restored bound validates `slot / block_size` — l2p's *wrapped product* — not the raw `sequence_block_table` entry, so a wrap-crafted entry evades it.** `l2p` refuses only `usize::MAX`; an entry `p` with `p * block_size ≥ 2^64` (e.g. `p = 1<<63`, `bs = 2` → product wraps to `0`, `p_block = 0`) hits the unchecked multiply at :788 first: in **debug** the probe panics `attempt to multiply with overflow` — the promised `InvariantViolation` never runs (a panic, not a typed refusal; pre-mutation, so at least not torn); in **release** the product wraps to an in-range slot, `p_block < total` passes, and the mutation leg installs + refbumps the wrong physical block — verified in `/tmp/kvscratch` (release): share fork installed free block 0 into the target table and left `ref_counts[0] = 1` while the block stayed on the free stack (a double-alloc seed `validate_invariants` flags only post-hoc); the copy leg commits pops + a mint built on wrapped source slots (wrong-arena reads). The same wrap aliases **reads**: `get_key`/`get_value` on a wrap-crafted entry return a valid-but-wrong K/V range — `vector_range` bounds the *wrapped* `token_slot` against `physical_capacity_tokens` (`layout.rs`), so no refusal fires. Reach: host-owned-memory corruption only (`sequence_block_table` is `&'a mut` borrowed for the cache's life; the state is reachable through `corrupt_state_for_testing`-class channels) — the same envelope R-1-2's bound exists for, so the claim "a corrupt entry answers `InvariantViolation`, never an unchecked `ref_counts` index" is falsified for this value class. | Bound the raw `physical_block_index` inside `l2p` before the multiply (`p_block >= total_physical_blocks → BlockOutOfRange`/`InvariantViolation`): one check closes the fork probes, both mutation legs, and the read verbs; the :478/:505 bounds then become redundant-or-defense. |
| R-KVCACHE-R2-2 | **minor** | `crates/microtensor-kv-cache/src/multi.rs:285-287` (gen-0 sentinel), `:312` (`start_sequence` mint `wrapping_add(1)`), `:331-332` (`end_sequence` bump), `:565` (fork-target mint); sentinel doc claim :281-284; `validate_invariants` :819+ (never probes generations) | **The new sentinel collides with the generation epoch's `wrapping_add` at `u64::MAX` — a wrap mints a dead-on-arrival handle and wedges the slot.** At `sequence_states[sid].generation == u64::MAX`: (a) `start_sequence` mints `{slot, generation: 0}` — the returned handle instantly fails the :285 sentinel on every resolved verb (`InvalidSequence`), `start_sequence` answers `SequenceAlreadyActive` on the slot forever, `validate_invariants` stays `Ok` — the slot is permanently active-and-unreachable, a real leak of the slot and its blocks; (b) `fork_sequence_prefix` target mint (:565) runs the same wrap AFTER the mutation legs committed (shared refbumps/pops/copies) — mutations land for a handle that can never resolve (verified in `/tmp/kvscratch`: shared `ref_counts` bumped, target minted `generation: 0`, every verb on it `InvalidSequence`); (c) `end_sequence`'s bump lands epoch 0 on an inactive slot, collapsing the documented distinction — a `{slot, 0}` fabrication on that slot now answers `InvalidSequence` (sentinel fires first), not the `SequenceInactive` R-1-1 promises a post-end-epoch fabrication. The doc claim "Generation 0 is the never-minted sentinel — the first mint bumps the slot to 1" (:281-284) holds only below the wrap horizon it names; the same `wrapping_add` also means a `MAX→0` bump can alias a very old stale handle forward (epoch 0 reissued is unreachable-alive only because the sentinel refuses it — so the sentinel is load-bearing at the horizon, and it is also what wedges the slot). Reach: `2^64` mints/ends on one slot (runtime-infeasible) **or** a host-written `sequence_states[slot].generation` — the slices are host-owned `&'a mut` memory and `new_with_ref_counts` does not gate generation values, so a fresh cache over host-written states mints gen 0 on first start; same channel class as the corrupt-table findings. | `checked_add(1).ok_or(InvariantViolation)?` at the three bump sites — kills the wrap class entirely (no dead handle, no epoch-0 collapse, no stale-alias-forward) at one cold-path branch each; or reserve epoch `u64::MAX` upstream and document the sentinel's horizon exemption. |
| R-KVCACHE-R2-3 | note | `crates/microtensor-kv-cache/src/multi.rs:481-487` (per-probe `ref_counts[p_block] == u16::MAX → RefCountOverflow`), `:522-531` (share mutation `ref_counts[p_block] += 1` :529) | **The share-leg overflow bound is per-entry, not compositional — intra-set duplicate corruption slips past it.** Validation probes each `i` independently and never mutates `ref_counts`, so two source-table entries naming the *same* physical block at `ref = u16::MAX - 1` both pass `== MAX` (evaluated on the unchanged array); the mutation leg then bumps the cell twice — `MAX-1 → MAX → 0` in release (verified in `/tmp/kvscratch`: `ref_counts[5] == 0` with four table refs installed — a silent under-count that walks `clear_sequence` toward double-free shapes) or `add with overflow` mid-leg in debug (partial share committed, target unminted — the R-1-3 atomicity class, inside the leg the bound was meant to cover). Reach: two-corruption envelope (duplicated table entries + a near-saturated refcount) — deeper than R-2-1's single-entry corruption; recorded for honesty. | Count duplicates per `p_block` in the probe pass and bound `ref_counts[p_block].checked_add(dup_count)`, or reject a share set that is not distinct (`validate_invariants` already flags duplicate refs post-hoc — the bound just needs to precede mutation). |

Residuals carried (not counted — pre-existing posture this diff does
not move): `clear_sequence`'s `ref_counts[p_block]` :350/:353 and
`push_full_token`'s :669 index + :704 `physical_block_index * bs`
multiply stay unchecked against the same corrupt-table channel (the
OOB *index* panics before the multiply for out-of-range entries, so
the wrap-craft class matters there only via `ref_counts`-disabled
caches, which cannot fork); the sentinel doc (:281-284) names "the
first mint" but three `wrapping_add` sites exist (:312, :331-332,
:565).

## Axis dispositions

**Axis 1 — R-1-1 closure (sentinel + fabrication split): VERIFIED**
below the wrap horizon; finding R-KVCACHE-R2-2 at it. Enumerated on
the live API: a `generation: 0` fabrication refuses `InvalidSequence`
on `sequence_is_active`, `sequence_len`, `sequence_pos_head`,
`push_full_token`, `get_key`/`get_value`, `end_sequence`,
`clear_sequence`, and `fork_sequence_prefix`-as-source — nine verbs,
none reaching `Ok(false)`; a fabrication carrying an inactive slot's
current post-end epoch answers `SequenceInactive` inside `resolve()`;
a stale real handle stays `InvalidSequence`; minted traffic is
untouched (re-mint reuses the slot, generation monotonic). The gate
order is pinned sentinel → slot-range → generation-match → active →
`Ok(sid)`; the six post-resolve `SequenceInactive` arms are now
genuinely dead (the identical arm inside `resolve` takes the census
to 7) — the R-1-1 disposition's "defense-in-depth" story is now
literally true. `Ok(false)` is unobservable. The wrap-horizon
collision is R-2-2.

**Axis 2 — R-1-2 closure (share-path bound): VERIFIED** for every
corruption representable without product wrap; findings R-2-1
(wrap-craft) and R-2-3 (intra-set duplicates) bound the residue. The
per-block probe :478 bounds `p_block` before any `ref_counts` index;
the pop-set bound :509-515 covers `ref_counts[p_block] = 1` writes;
`free_block_stack[free_block_count - 1 - i]` cannot underflow
(`blocks_to_share ≤ free_block_count` is pre-gated :489-490) nor
index out of range (`free_block_count ≤ stack.len()` holds by
construction — the push at :358-359 panics at the boundary, never
overshoots). Every corrupt value the shipped door drives — table
entry `total+100`, free-stack tail `total+100`, the MAX-entries —
refuses `InvariantViolation` dry, mutations unstarted (verified
functionally against the shipped `r2_regression_tests.rs` and by
scratch probes).

**Axis 3 — R-1-3 closure (transactional copy): VERIFIED** on observed
state; the wrap-craft caveat lives in R-2-1. The whole-range token
probe :503-508 plus the pop-set bound run strictly before
`// Mutation pass.` :518, so every `?` in the copy legs — `l2p`'s
`TokenOutOfRange`/`BlockOutOfRange`/`SequenceInactive`/`InvalidSequence`
and `vector_range`'s `TokenOutOfRange` — is dead code on the state the
call observed: no popped-block leak, no half-written unminted target.
The share leg installs nothing before its own bound. Mint is the last
write (:565-573). The probe-vs-mutation ordering is pinned in
`r_kvcache_r2_corr` and re-pinned here.

**Axis 4 — earlier closures still hold: VERIFIED.** R-2's fork
logical-prefix mapping is unchanged — `share_whole_blocks` still
gates whole-block sharing to partial + block-aligned full sources,
and the unaligned-full source still copies the logical prefix
token-wise into fresh pool blocks (re-verified functionally: cap 4,
bs 2, head 1 → target serves {T1,T2} in order; dry pool refuses
`OutOfPhysicalBlocks` before minting). COW unshare is intact
(aligned fork → source wrap push unshares into a fresh block,
`ref_counts` 2→1, target view preserved; `SharedBlockWrite` typed
dead-end on a dry pool in both directions). R-1's pos_head ordering
is unchanged: `checked_add(1)` at :641-644 still precedes the first
mutation (arena writes :714+, COW block copy :697); ring and paged
are untouched by the diff (`git diff 5697bb55..a0aba07c` on the
crate touches only `multi.rs`, `lib.rs`, `r2_regression_tests.rs`).

**Axis 5 — pin honesty: VERIFIED.** `r_kvcache_r2_corr`'s pins assert
the post-fix shapes it claims — gate order `sentinel < mismatch <
active < Ok(sid)`, arm census 7, `p_block` bound before the first
`ref_counts` index, token probe + pop bound before `// Mutation
pass.`, mint after — and `r2_regression_tests.rs` drives all three
closures functionally (corrupt-table share refusal, transactional
copy on corrupt table and corrupt free-stack tail, fabrication
split). Its re-aim census is accurate (6 in `r_kvcache_r1_rev.rs`,
1 in `r_kvcache_r1_corr.rs`, 1 in `r_kvcache_audit1.rs`, all marked
`Re-aim (kvcache-r2-corr)`). Its ledger row and sidecar are present
and consistent. This lane's own defect pins bind *current* truth —
a corrective that bounds the raw entry inside l2p, switches the
bumps to `checked_add`, or composes the refcount bound flips them
and re-aims.

**Axis 6 — hygiene + census: VERIFIED.** `#![no_std]` +
`#![forbid(unsafe_code)]` intact; zero `as` casts and zero
`unwrap`/`expect`/`panic!`/`assert!`/`assert_eq!` across the eleven
production sources; `error.rs` untouched — the alphabet is the same
30 unit variants, `EmptyPrefix` still last (`git diff
5697bb55..a0aba07c -- error.rs` empty). kernel/src recount is
unchanged at 246 files / 148,753 LoC / 574 `unsafe` / 138 `asm!` —
this lane also moves zero kernel/src bytes. Caller census: the diff
is crate-internal; `gguf_model.rs`/`stub.rs`/`kv_cache_smoke.rs`/
`assistant/src/main.rs` carry no `MultiSeqKvCache` or `SequenceId`
construction, unchanged.

## Re-aims

None required: `successor_admits` MODS/ROWS sorted inserts
(`"r_kvcache_r2_rev1"` between `"r_kvcache_r2_corr"` and
`"r_kvcache_rev1"`; `"| kvcache-r2-rev-1 |"` between
`"| kvcache-r2-corr |"` and `"| kvcache-rev-1 |"`) admit this lane's
END placements through the union; every prior END-reaching reader
already carries the `|| crate::successor_admits(...)` hatch. Both
inserts carry `Re-aim (kvcache-r2-rev-1)` markers.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib`
- `cargo test -p microtensor-kv-cache` (neutral cwd — the workspace's
  `-Zbuild-std` collides with the test harness sysroot, E0152)
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel`

Results and the commit SHA are recorded in the sidecar
`kernel/logs/solo-integration/kvcache-r2-rev-1.cmd.txt`.
