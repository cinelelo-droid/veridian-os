# KVCACHE-R3-CORRECTIVE — kvcache-r2-rev-1 findings discharge

Lane: `kvcache-r3-corr` · branch `corr/kvcache-r3` · cut from
`rev/kvcache-r2` tip `7444fa10` (the kvcache-r2-rev-1 review commit
itself, so the corrective carries the review's pins on board).
All three findings of `docs/reviews/REVIEW-KVCACHE-R2.md` (verdict
REVISE 0c/0M/2m/1n) are discharged by construction. Scope held:
production edits inside `crates/microtensor-kv-cache` only
(`multi.rs` + new cfg(test) `r3_regression_tests.rs` + lib.rs
module wiring); zero kernel/src bytes; `shared/` untouched
(`tools/check-abi-freeze.sh` PASS); zero new error variants — every
refusal reuses `InvariantViolation` / `RefCountOverflow`, and the
`InvalidSequence` vs `SequenceInactive` split is preserved.

## Dispositions

| finding | verdict | pre anchor | post anchor | what landed |
| --- | --- | --- | --- | --- |
| R-KVCACHE-R2-1 (minor) | **FIXED** | `logical_to_physical_token_slot` refused only `usize::MAX` entries, then returned `physical_block_index * block_size` through an unchecked multiply — a wrap-crafted entry (`p ≥ 2^64/bs`) panicked the multiply in debug or folded to an in-range slot in release (installed + refbumped the wrong block, aliased `get_key`/`get_value`) | l2p now bounds the RAW table entry: `if physical_block_index >= self.config.total_physical_blocks → InvariantViolation`, placed between the `usize::MAX` refusal and the product | The bound is inside the translation itself, so every caller — the fork's share/copy probes, the mutation legs, `get_key`/`get_value`, `push_full_token` — inherits it. Once the raw entry is below the pool size the product cannot wrap: `total_physical_blocks * block_size` was `checked_mul`-validated at construction (`new`/`new_with_ref_counts`), so the multiply is provably in-range. Typed refusal on both profiles; the refusal is dry — no refbump, no pop, no mint, no alias. The fork's own `slot / bs >= total` bound stays as belt-and-suspenders depth on the translated slot. |
| R-KVCACHE-R2-2 (minor) | **FIXED** | all three epoch writes were `generation.wrapping_add(1)` — at the u64::MAX horizon a mint landed epoch 0, the never-minted sentinel `resolve()` refuses on every verb → permanent active-and-unreachable wedge; the fork-target variant committed real mutations for a dead-on-arrival handle; a post-end epoch-0 slot collapsed the InvalidSequence/SequenceInactive split | all three bumps are `generation.checked_add(1).ok_or(KvCacheError::InvariantViolation)?` — the wrap class (including any stale-alias-forward edge) dies at the horizon; `end_sequence` prices the retiring bump BEFORE `clear_sequence` runs (explicit `u64::MAX` precheck + the checked write); the fork mints a `target_generation` computed in the validation pass, so the horizon refusal precedes `// Mutation pass.` and commits nothing | **Approach choice (as mandated): `checked_add` refusal, not skip-0.** A skip-0 mint (`wrapping_add`, then `if g == 0 { g = 1 }`) silently aliases epoch 1 — the very epoch the slot's first activation minted, so a stale handle from that activation resolves forward again. `checked_add` refuses the horizon typed instead: the slot wedges *inactive and refusing* (distinguishable, honest), no handle at the sentinel or an aliased epoch is ever handed out, and the whole wrap class — not just the sentinel cell — is dead. The gen-0 sentinel and the generation-mismatch/active split in `resolve()` are untouched: `InvalidSequence` still answers never-minted fabrications, `SequenceInactive` still answers post-end epochs. |
| R-KVCACHE-R2-3 (note) | **FIXED** | the share leg refused `ref_counts[p_block] == u16::MAX` per probe on an unchanged array — duplicate table entries naming one block each passed, then the mutation leg bumped the cell `+= 1` once per duplicate → release wrap MAX→0, debug mid-leg panic | the probe now counts `incoming` — this cell's occurrences across the whole share set (`for j in 0..blocks_to_share` re-running l2p, which itself bounds the raw entry) — `u16::try_from(incoming)` + `ref_counts[p_block].checked_add(incoming)` overflows → `RefCountOverflow` before a single bump | Compositional pricing: duplicates at MAX-1 refuse dry; with headroom the same duplicate set shares correctly at refcount 3 (source + two entries) — the bound is exact, not paranoid. The `+= 1` mutation bump stays, now fully pre-priced; cast-free via `u16::try_from` (the crate's no-`as` hygiene holds). |

## Verification

`src/r3_regression_tests.rs` (6 tests, cfg(test)) drives every
discharge through the public API plus harness actions 14–18:

- `wrap_crafted_entry_refuses_typed_on_share_leg` — action 14 writes
  `usize::MAX / bs + 1` into a live table entry: fork share probe and
  `get_key`/`get_value` all answer `InvariantViolation`; free pool,
  refcounts, and active census unchanged (dry).
- `wrap_crafted_entry_refuses_typed_on_copy_leg` — same craft under
  an unaligned-full source: the copy leg refuses typed before any
  pop (transactional).
- `generation_horizon_start_and_fork_refuse_typed` — action 15 parks
  inactive slots at u64::MAX: `start_sequence` refuses
  `InvariantViolation` (slot stays inactive — `SequenceInactive` on a
  MAX-epoch fabrication, never a minted gen-0 handle); a fresh arena
  then proves the fork-target mint refuses BEFORE mutation (refs,
  pool, and target untouched).
- `generation_horizon_end_refuses_before_clear` — action 18 drives
  the ACTIVE slot to MAX: `end_sequence` refuses before
  `clear_sequence` — sequence still live and refcounted at the MAX
  epoch, the displaced epoch-1 handle properly stale.
- `share_leg_duplicate_entries_at_max_refuse_dry` — actions 16+17:
  dup'd table entries at refcount MAX-1 → `RefCountOverflow`, dry.
- `share_leg_duplicate_entries_with_headroom_share_correctly` — the
  bound is exact: the same dup set at refcount 1 shares at ref 3 and
  serves the source bytes.

Corruption harness grew actions 14–18 (wrap-crafted table entry,
u64::MAX on every inactive slot, duplicated table entry, near-MAX
refcounts on used blocks, u64::MAX on the active slot) — documented
in `corrupt_state_for_testing`.

## Pin re-aims (equal-or-greater, all `Re-aim (kvcache-r3-corr)` marked)

- `r_kvcache_r2_rev1::wrap_crafted_table_entry_evades_the_bound_source`
  — the pin's own `// re-aim` trigger fired: now asserts the raw-entry
  bound sits between the `usize::MAX` refusal and the product; the
  fork's slot-derived bound pinned as retained depth.
- `r_kvcache_r2_rev1::wrapping_generation_mints_the_sentinel_at_horizon_source`
  — `wrapping_add` census 3→0, `checked_add` census 3; end_sequence
  horizon-precheck before `clear_sequence`; fork mint pricing before
  `// Mutation pass.`, minted write after.
- `r_kvcache_r2_rev1::share_leg_refcount_bound_is_per_entry_source`
  — per-entry `== u16::MAX` gate absent; compositional
  `incoming`-count + `checked_add` refusal shape pinned, ordered
  before the retained `+= 1` bump.
- `r_kvcache_r1_rev::share_path_pblock_bound_dropped_source` — the
  `!l2p.contains(total_physical_blocks)` tail flipped to assert
  l2p's raw-entry bound.
- `r_kvcache_audit1::crate_source_census` — 13→14 files,
  3,072→3,586 LoC, `KV_R3_TESTS` entry added.
- `successor_admits` — `"r_kvcache_r3_corr"` MODS insert between
  `"r_kvcache_r2_rev1"`/`"r_kvcache_rev1"`; `"| kvcache-r3-corr |"`
  ROWS insert between `"| kvcache-r2-rev-1 |"`/`"| kvcache-rev-1 |"`;
  `pub mod r_kvcache_r3_corr;` at lib.rs END.

## New pins (`kernel/tests/r01a-host/src/r_kvcache_r3_corr.rs`)

- `r2_1_raw_entry_bound_inside_l2p_source` — needle + ordering.
- `r2_2_checked_epoch_mints_source` — census, horizon prechecks,
  mint pricing order.
- `r2_3_compositional_share_bound_source` — shape + ordering.
- `r3_regression_module_wired_and_named_source` — `mod
  r3_regression_tests;` in crate lib.rs + all six test names.
- `fix_closures_hold_functional` — live-API smoke: share fork refs
  2, post-end fab `SequenceInactive`, gen-0 fab `InvalidSequence`,
  and the dup-with-headroom shape stays correct end-to-end.
- Bookkeeping: `corr_report_present`, `ledger_row_at_end`,
  `own_mod_at_lib_end`, `sidecar_present_with_fields`,
  `successor_admits_self_registered_sorted`, `re_aims_marked`,
  `kernel_src_recount_unchanged` (246/148,753/574/138 — zero
  kernel/src bytes moved).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib`
- `cd /tmp && cargo test -p microtensor-kv-cache --manifest-path
  ~/repos/veridian-os/Cargo.toml` (+ `--release` — the wrap-craft
  refusal is profile-independent)
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel -p veridian-shared -p shell
  -p userland_rt -p assistant`

Verbatim tails in `kernel/logs/solo-integration/kvcache-r3-corr.cmd.txt`.
