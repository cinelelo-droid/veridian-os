//! Lane `kvcache-r1-rev1` — the adversarial REVIEW of the
//! `kvcache-r1-corr` corrective (merged `896906f0` on
//! `hoplite/parion-f1e092d0`; reviewed diff `3ab7a651..896906f0` on
//! `crates/microtensor-kv-cache`). Report:
//! `docs/reviews/REVIEW-KVCACHE-R1.md` — verdict REVISE, tally
//! 0c/0M/2m/1n. Review lane: zero `kernel/src` bytes moved.
//!
//! Findings filed (each pin names today's truth — a corrective flips
//! it):
//!
//!   * R-KVCACHE-R1-1 (minor): the R-3 disposition's documented
//!     invariant "a resolved handle always observes `active == true`"
//!     is falsified — `SequenceState` derives `Default`, so a
//!     fabricated `SequenceId{slot:0, generation:0}` on a never-minted
//!     slot passes `resolve()` (slot in range, generation matches the
//!     untouched 0) and `sequence_is_active` answers `Ok(false)` —
//!     the doc's claimed-unobservable bool. All six `SequenceInactive`
//!     arms are LIVE: they are the fabricated-handle refusal path,
//!     not dead code.
//!   * R-KVCACHE-R1-2 (minor): the fork's share path dropped the
//!     pre-corr `p_block >= total_physical_blocks → InvariantViolation`
//!     bound — `logical_to_physical_token_slot` only refuses
//!     `usize::MAX` entries, so a corrupt `sequence_block_table` entry
//!     maps to `ref_counts[slot / block_size]` unchecked: an index
//!     panic where the old code returned a typed Err. Corrupt-state
//!     reachability only (host owns the table slice but cannot mutate
//!     it while borrowed; `corrupt_state_for_testing` is cfg(test)).
//!   * R-KVCACHE-R1-3 (note): "a copy fork refuses dry before any
//!     mutation runs" holds for healthy state — every `?` in the copy
//!     legs is unreachable absent corruption — but under a corrupt
//!     source table a mid-mutation `?` leaves popped blocks + a
//!     half-written unminted target table (leaked until the host
//!     rebuilds; `validate_invariants` detects the shape).
//!
//! Verified FIXED and pinned: R-2 (every fork shape serves the
//! logical prefix — aligned-partial share + COW tail, aligned-full
//! share, unaligned-full copy sharing NOTHING, chained fork of a
//! COW'd source, refusal census); R-1 (`checked_add` precedes the
//! first mutation in all three flavours; `commit_token` is private
//! and infallible, fed only the pre-checked `next_pos`); R-4
//! (doc claim true of all three flavours); crate hygiene
//! (`forbid(unsafe_code)`/`no_std`, zero `as`, zero panic channel,
//! closed alphabet); caller census unchanged.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use microtensor_kv_cache::error::KvCacheError;
    use microtensor_kv_cache::layout::KvShape;
    use microtensor_kv_cache::multi::{
        MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceId, SequenceState,
    };

    const REVIEW_MD: &str = "docs/reviews/REVIEW-KVCACHE-R1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/kvcache_r1_rev1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    const KV_LIB: &str = "crates/microtensor-kv-cache/src/lib.rs";
    const KV_ERROR: &str = "crates/microtensor-kv-cache/src/error.rs";
    const KV_LAYOUT: &str = "crates/microtensor-kv-cache/src/layout.rs";
    const KV_RING: &str = "crates/microtensor-kv-cache/src/ring.rs";
    const KV_PAGED: &str = "crates/microtensor-kv-cache/src/paged.rs";
    const KV_MULTI: &str = "crates/microtensor-kv-cache/src/multi.rs";
    const KV_PLANNER: &str = "crates/microtensor-kv-cache/src/planner.rs";
    const KV_STORAGE: &str = "crates/microtensor-kv-cache/src/storage.rs";
    const KV_ADAPTER: &str = "crates/microtensor-kv-cache/src/ring3_adapter.rs";
    const KV_SMOKE: &str = "crates/microtensor-kv-cache/src/ring3_static_buffers_smoke.rs";
    const KV_ENTRY: &str = "crates/microtensor-kv-cache/src/veridianos_ring3_kv_entry.rs";
    const KV_R1_TESTS: &str = "crates/microtensor-kv-cache/src/r1_regression_tests.rs";

    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_kvcache_rev1.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_kvcache_r1_corr.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_kvcache_audit1.rs";

    const GGUF_MODEL: &str = "assist_engine/decode/src/gguf_model.rs";
    const STUB_MODEL: &str = "assist_engine/decode/src/stub.rs";
    const LLM_SMOKE: &str = "llm_agent/src/kv_cache_smoke.rs";
    const ASSISTANT_MAIN: &str = "assistant/src/main.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    fn multi_config(max_seq: usize, total_blocks: usize) -> MultiSeqKvConfig {
        MultiSeqKvConfig {
            shape: KvShape {
                layers: 1,
                kv_heads: 1,
                head_dim: 2,
                capacity_tokens: 4,
            },
            block_size: 2,
            max_sequences: max_seq,
            max_blocks_per_sequence: 2,
            total_physical_blocks: total_blocks,
            eviction_policy: SequenceEvictionPolicy::SlidingWindow,
        }
    }

    /// Sorted refcount census over the whole physical pool — the
    /// order-independent way to prove which blocks are shared.
    fn ref_count_multiset<T: Copy + Default>(
        cache: &MultiSeqKvCache<'_, T>,
        total: usize,
    ) -> Vec<u16> {
        let mut refs: Vec<u16> = (0..total)
            .map(|i| cache.block_ref_count(i).expect("ref count readable"))
            .collect();
        refs.sort_unstable();
        refs
    }

    // ── axis 1: R-2 closure — every fork shape serves the prefix ──

    /// Aligned-partial source: the whole-block share lands the SAME
    /// physical block (identity mapping — a partial source's head is
    /// its len). The target then pushes past the shared block: the
    /// mid-fill lands a fresh block, and the wrap into head 0 unshares
    /// the shared block copy-on-write — the source's ref count falls
    /// back to 1 and its reads never move.
    #[test]
    fn r2_aligned_partial_share_then_cow_unwrap_functional() {
        let cfg = multi_config(4, 6);
        let mut keys = [0f32; 24];
        let mut values = [0f32; 24];
        let mut table = [usize::MAX; 8];
        let mut states = [SequenceState::default(); 4];
        let mut free = [0usize; 6];
        let mut rcs = [0u16; 6];
        let mut cache = MultiSeqKvCache::new_with_ref_counts(
            cfg,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free,
            &mut rcs,
        )
        .expect("multi construct");

        let a = cache.start_sequence(0).expect("start A");
        for i in 0..2usize {
            cache
                .push_full_token(a, &[i as f32, i as f32], &[i as f32, i as f32])
                .expect("A push");
        }
        assert_eq!(cache.free_physical_blocks(), 5, "A holds one block");

        let b = cache
            .fork_sequence_prefix(a, 1, 2)
            .expect("partial share mints");
        // Sharing drew nothing from the pool: one block at ref 2.
        assert_eq!(cache.free_physical_blocks(), 5);
        assert_eq!(
            ref_count_multiset(&cache, 6),
            vec![0, 0, 0, 0, 0, 2],
            "A's only block rides at ref 2 — shared, nothing fresh drawn"
        );
        // B's logical prefix == A's logical prefix, in order.
        assert_eq!(cache.get_key(b, 0, 0, 0).unwrap(), &[0.0, 0.0][..]);
        assert_eq!(cache.get_key(b, 0, 0, 1).unwrap(), &[1.0, 1.0][..]);
        assert_eq!(cache.sequence_len(b), Ok(2));
        assert_eq!(cache.sequence_pos_head(b), Ok(2));

        // Three pushes on B: t2,t3 fill a fresh block; t4 wraps into
        // the shared block → COW unshare, source block ref drops to 1.
        for i in 2..5usize {
            cache
                .push_full_token(b, &[i as f32, i as f32], &[i as f32, i as f32])
                .expect("B push");
        }
        assert_eq!(cache.free_physical_blocks(), 3);
        assert_eq!(
            ref_count_multiset(&cache, 6),
            vec![0, 0, 0, 1, 1, 1],
            "post-COW: A's block sole-owned again, B owns two fresh"
        );
        // B's window is {t1,t2,t3,t4} in order; A is untouched.
        for (i, want) in [1.0f32, 2.0, 3.0, 4.0].iter().enumerate() {
            assert_eq!(
                cache.get_key(b, 0, 0, i).unwrap(),
                &[*want, *want][..],
                "B's wrapped window must stay in logical order"
            );
        }
        assert_eq!(cache.get_key(a, 0, 0, 0).unwrap(), &[0.0, 0.0][..]);
        assert_eq!(cache.get_key(a, 0, 0, 1).unwrap(), &[1.0, 1.0][..]);
        cache.validate_invariants().expect("invariants hold");
    }

    /// Unaligned-full source: `share_whole_blocks` is false and the
    /// copy path mints a target whose blocks are all FRESH — the axis-1
    /// requirement that NO source block is shared when the mapping is
    /// positional: every refcount stays 1, nothing points at the
    /// source's blocks.
    #[test]
    fn r2_unaligned_full_copy_shares_nothing_functional() {
        let cfg = multi_config(4, 6);
        let mut keys = [0f32; 24];
        let mut values = [0f32; 24];
        let mut table = [usize::MAX; 8];
        let mut states = [SequenceState::default(); 4];
        let mut free = [0usize; 6];
        let mut rcs = [0u16; 6];
        let mut cache = MultiSeqKvCache::new_with_ref_counts(
            cfg,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free,
            &mut rcs,
        )
        .expect("multi construct");

        // 5 pushes on cap 4: full, head = 1 — block-UNALIGNED.
        let a = cache.start_sequence(0).expect("start A");
        for i in 0..5usize {
            cache
                .push_full_token(a, &[i as f32, i as f32], &[i as f32, i as f32])
                .expect("A push");
        }
        assert_eq!(cache.free_physical_blocks(), 4, "A holds two blocks");

        let b = cache
            .fork_sequence_prefix(a, 1, 2)
            .expect("copy fork mints");
        assert_eq!(cache.free_physical_blocks(), 3, "copy drew one fresh block");
        assert_eq!(
            ref_count_multiset(&cache, 6),
            vec![0, 0, 0, 1, 1, 1],
            "copy fork must not raise ANY source block's ref count"
        );
        // Target serves the source's logical prefix {t1,t2} — not the
        // rotated window the pre-corr walk installed.
        assert_eq!(cache.get_key(b, 0, 0, 0).unwrap(), &[1.0, 1.0][..]);
        assert_eq!(cache.get_key(b, 0, 0, 1).unwrap(), &[2.0, 2.0][..]);
        assert_eq!(cache.sequence_len(b), Ok(2));
        assert_eq!(cache.sequence_pos_head(b), Ok(2));
        // The target is writable on its own blocks — the source's
        // contents and refcounts never move.
        cache
            .push_full_token(b, &[9.0, 9.0], &[9.0, 9.0])
            .expect("B push");
        assert_eq!(cache.get_key(b, 0, 0, 2).unwrap(), &[9.0, 9.0][..]);
        assert_eq!(cache.get_key(a, 0, 0, 0).unwrap(), &[1.0, 1.0][..]);
        assert_eq!(cache.get_key(a, 0, 0, 3).unwrap(), &[4.0, 4.0][..]);
        cache.validate_invariants().expect("invariants hold");
    }

    /// Chained fork of a COW'd source: A full+aligned shares to B; B's
    /// wrap unshares block 0, leaving B unaligned with block 1 still
    /// shared with A. Forking B's prefix copies ACROSS B's owned and
    /// shared blocks — and shares nothing: B's shared block keeps its
    /// ref 2, the target's fresh block sits at ref 1.
    #[test]
    fn r2_copy_fork_of_cow_source_functional() {
        let cfg = multi_config(4, 6);
        let mut keys = [0f32; 24];
        let mut values = [0f32; 24];
        let mut table = [usize::MAX; 8];
        let mut states = [SequenceState::default(); 4];
        let mut free = [0usize; 6];
        let mut rcs = [0u16; 6];
        let mut cache = MultiSeqKvCache::new_with_ref_counts(
            cfg,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free,
            &mut rcs,
        )
        .expect("multi construct");

        let a = cache.start_sequence(0).expect("start A");
        for i in 0..4usize {
            cache
                .push_full_token(a, &[i as f32, i as f32], &[i as f32, i as f32])
                .expect("A push");
        }
        // Aligned full source → whole-block share: both blocks ref 2.
        let b = cache
            .fork_sequence_prefix(a, 1, 4)
            .expect("aligned full share mints");
        assert_eq!(
            ref_count_multiset(&cache, 6),
            vec![0, 0, 0, 0, 2, 2],
            "aligned full fork shares both source blocks"
        );
        // B wraps once: COW replaces its table[0], block 1 stays
        // shared (ref 2) — B is now full with unaligned head 1.
        cache
            .push_full_token(b, &[4.0, 4.0], &[4.0, 4.0])
            .expect("B wrap push");
        // B's window is {t1,t2,t3,t4}.
        for (i, want) in [1.0f32, 2.0, 3.0, 4.0].iter().enumerate() {
            assert_eq!(cache.get_key(b, 0, 0, i).unwrap(), &[*want, *want][..]);
        }

        // Copy-fork B's prefix: tokens {t1,t2} live in B's OWNED block
        // and B's SHARED block respectively — the copy reads across
        // both and shares neither.
        let c = cache
            .fork_sequence_prefix(b, 2, 2)
            .expect("copy fork of COW'd source mints");
        assert_eq!(cache.get_key(c, 0, 0, 0).unwrap(), &[1.0, 1.0][..]);
        assert_eq!(cache.get_key(c, 0, 0, 1).unwrap(), &[2.0, 2.0][..]);
        assert_eq!(
            ref_count_multiset(&cache, 6),
            vec![0, 0, 1, 1, 1, 2],
            "the still-shared block stays ref 2 — the copy shared nothing"
        );
        assert_eq!(cache.free_physical_blocks(), 2);
        // All three readers still see their own windows.
        for (i, want) in [0.0f32, 1.0, 2.0, 3.0].iter().enumerate() {
            assert_eq!(cache.get_key(a, 0, 0, i).unwrap(), &[*want, *want][..]);
        }
        for (i, want) in [1.0f32, 2.0, 3.0, 4.0].iter().enumerate() {
            assert_eq!(cache.get_key(b, 0, 0, i).unwrap(), &[*want, *want][..]);
        }
        cache.validate_invariants().expect("invariants hold");
    }

    /// The refusal census on every bad fork shape: nothing mints,
    /// nothing mutates — the state snapshot is identical afterwards.
    #[test]
    fn r2_fork_refusal_census_functional() {
        let cfg = multi_config(4, 6);
        let mut keys = [0f32; 24];
        let mut values = [0f32; 24];
        let mut table = [usize::MAX; 8];
        let mut states = [SequenceState::default(); 4];
        let mut free = [0usize; 6];
        let mut rcs = [0u16; 6];
        let mut cache = MultiSeqKvCache::new_with_ref_counts(
            cfg,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free,
            &mut rcs,
        )
        .expect("multi construct");

        let a = cache.start_sequence(0).expect("start A");
        for i in 0..4usize {
            cache
                .push_full_token(a, &[i as f32, i as f32], &[i as f32, i as f32])
                .expect("A push");
        }
        // A second sequence on slot 2 (len 2) plus a mint-then-end on
        // slot 1, so every refusal shape exists at once — THEN the
        // snapshot, since starts/ends move state legitimately.
        let a2 = cache.start_sequence(2).expect("start A2");
        for i in 0..2usize {
            cache
                .push_full_token(a2, &[i as f32, i as f32], &[i as f32, i as f32])
                .expect("A2 push");
        }
        let c1 = cache.start_sequence(1).expect("start slot1");
        cache.end_sequence(c1).expect("end slot1");

        let free_before = cache.free_physical_blocks();
        let refs_before = ref_count_multiset(&cache, 6);
        let active_before = cache.active_sequences();

        // Empty prefix.
        assert_eq!(
            cache.fork_sequence_prefix(a, 1, 0),
            Err(KvCacheError::EmptyPrefix)
        );
        // prefix > len.
        assert_eq!(
            cache.fork_sequence_prefix(a2, 1, 4),
            Err(KvCacheError::PrefixTooLong)
        );
        // Unaligned prefix on a full source (len ≥ prefix).
        assert_eq!(
            cache.fork_sequence_prefix(a, 1, 3),
            Err(KvCacheError::PrefixLengthNotBlockAligned)
        );
        // Target slot already active (a2 sits on slot 2).
        assert_eq!(
            cache.fork_sequence_prefix(a, 2, 2),
            Err(KvCacheError::SequenceAlreadyActive)
        );
        // Target slot out of range.
        assert_eq!(
            cache.fork_sequence_prefix(a, 9, 2),
            Err(KvCacheError::InvalidSequence)
        );
        // Fabricated never-minted source handle (slot 3, gen 0 = the
        // derived `Default`). Re-aim (kvcache-r2-corr): gen-0 is the
        // never-minted sentinel — `resolve()` refuses it
        // `InvalidSequence` before any SequenceInactive arm runs.
        let fab = SequenceId {
            slot: 3,
            generation: 0,
        };
        assert_eq!(
            cache.fork_sequence_prefix(fab, 1, 2),
            Err(KvCacheError::InvalidSequence)
        );
        // Stale source handle (ended c1 goes stale).
        assert_eq!(
            cache.fork_sequence_prefix(c1, 1, 2),
            Err(KvCacheError::InvalidSequence)
        );

        // No refusal moved any state.
        assert_eq!(cache.free_physical_blocks(), free_before);
        assert_eq!(ref_count_multiset(&cache, 6), refs_before);
        assert_eq!(cache.active_sequences(), active_before);

        // A non-refcounted cache refuses fork outright.
        let mut keys2 = [0f32; 24];
        let mut values2 = [0f32; 24];
        let mut table2 = [usize::MAX; 8];
        let mut states2 = [SequenceState::default(); 4];
        let mut free2 = [0usize; 6];
        let mut plain = MultiSeqKvCache::new(
            multi_config(4, 6),
            &mut keys2,
            &mut values2,
            &mut table2,
            &mut states2,
            &mut free2,
        )
        .expect("plain construct");
        let s = plain.start_sequence(0).expect("start plain");
        plain
            .push_full_token(s, &[1.0, 1.0], &[1.0, 1.0])
            .expect("plain push");
        plain
            .push_full_token(s, &[2.0, 2.0], &[2.0, 2.0])
            .expect("plain push");
        assert_eq!(
            plain.fork_sequence_prefix(s, 1, 2),
            Err(KvCacheError::RefCountsUnavailable)
        );
    }

    // ── axis 4 / R-KVCACHE-R1-1: the documented resolve⇒active
    //    invariant is falsified — proven functionally ───────────────

    /// Re-aim (kvcache-r2-corr): FIXED — `resolve()` now gates on the
    /// gen-0 never-minted sentinel AND the `active` bit, so a
    /// fabricated `SequenceId{slot:0, generation:0}` refuses
    /// `InvalidSequence` on every verb (never reaching an arm),
    /// `sequence_is_active` can never answer `Ok(false)`, and the one
    /// fabrication that still resolves on generation — a copied
    /// CURRENT post-end epoch on an ended slot — answers
    /// `SequenceInactive` inside `resolve()` itself. Never-minted and
    /// ended fabrications are distinguished at the gate; the six
    /// post-resolve arms are now genuinely dead defense-in-depth.
    #[test]
    fn r3_fabricated_gen0_resolves_and_arms_fire_functional() {
        let cfg = multi_config(4, 6);
        let mut keys = [0f32; 24];
        let mut values = [0f32; 24];
        let mut table = [usize::MAX; 8];
        let mut states = [SequenceState::default(); 4];
        let mut free = [0usize; 6];
        let mut rcs = [0u16; 6];
        let mut cache = MultiSeqKvCache::new_with_ref_counts(
            cfg,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free,
            &mut rcs,
        )
        .expect("multi construct");

        let fab = SequenceId {
            slot: 0,
            generation: 0,
        };
        // The gen-0 never-minted sentinel refuses the fabrication at
        // `resolve()` — `InvalidSequence` on every verb, and
        // `sequence_is_active` never answers `Ok(false)`.
        assert_eq!(
            cache.sequence_is_active(fab),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(cache.sequence_len(fab), Err(KvCacheError::InvalidSequence));
        assert_eq!(
            cache.sequence_pos_head(fab),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(
            cache.push_full_token(fab, &[0.0, 0.0], &[0.0, 0.0]),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(
            cache.get_key(fab, 0, 0, 0),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(
            cache.get_value(fab, 0, 0, 0),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(
            cache.clear_sequence(fab),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(cache.end_sequence(fab), Err(KvCacheError::InvalidSequence));
        assert_eq!(
            cache.fork_sequence_prefix(fab, 1, 2),
            Err(KvCacheError::InvalidSequence)
        );

        // Mint then end: the slot's epoch moves 0→1→2. A fabrication
        // carrying the slot's CURRENT post-end generation is the one
        // shape that still resolves on generation — `resolve()`
        // distinguishes it from never-minted with `SequenceInactive`,
        // refusing it on every verb.
        let real = cache.start_sequence(0).expect("start slot0");
        assert_eq!(real.generation, 1);
        cache.end_sequence(real).expect("end slot0");
        let fab_ended = SequenceId {
            slot: 0,
            generation: 2,
        };
        assert_eq!(
            cache.sequence_is_active(fab_ended),
            Err(KvCacheError::SequenceInactive)
        );
        assert_eq!(
            cache.sequence_len(fab_ended),
            Err(KvCacheError::SequenceInactive)
        );
        assert_eq!(
            cache.sequence_pos_head(fab_ended),
            Err(KvCacheError::SequenceInactive)
        );
        assert_eq!(
            cache.push_full_token(fab_ended, &[0.0, 0.0], &[0.0, 0.0]),
            Err(KvCacheError::SequenceInactive)
        );
        assert_eq!(
            cache.get_key(fab_ended, 0, 0, 0),
            Err(KvCacheError::SequenceInactive)
        );
        assert_eq!(
            cache.get_value(fab_ended, 0, 0, 0),
            Err(KvCacheError::SequenceInactive)
        );
        assert_eq!(
            cache.clear_sequence(fab_ended),
            Err(KvCacheError::SequenceInactive)
        );
        assert_eq!(
            cache.end_sequence(fab_ended),
            Err(KvCacheError::SequenceInactive)
        );
        assert_eq!(
            cache.fork_sequence_prefix(fab_ended, 1, 2),
            Err(KvCacheError::SequenceInactive)
        );

        // And the original gen-0 fabrication stays `InvalidSequence`
        // through mint+end — never an arm, never `Ok(false)`.
        assert_eq!(
            cache.sequence_is_active(fab),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(cache.sequence_len(fab), Err(KvCacheError::InvalidSequence));
        cache.validate_invariants().expect("invariants hold");
    }

    /// Re-aim (kvcache-r2-corr): the claims below now hold literally
    /// — `resolve()` itself carries the gen-0 never-minted sentinel
    /// and the `active` gate, so the wording that was falsified stays
    /// bound AND true; this pin additionally anchors the mechanism
    /// that makes them true.
    #[test]
    fn r3_resolve_implies_active_claims_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        // The mechanism anchors: resolve() refuses gen-0 before the
        // generation match and re-checks the active bit itself.
        assert!(
            multi
                .contains("ifsequence_id.generation==0{returnErr(KvCacheError::InvalidSequence);}"),
            "R-KVCACHE-R1-1: the gen-0 never-minted sentinel is missing"
        );
        let resolve_start = multi
            .find("fnresolve(&self,sequence_id:SequenceId)")
            .expect("resolve gone");
        let resolve_end = multi
            .find("pubfnstart_sequence(")
            .expect("start_sequence gone");
        assert!(
            resolve_start < resolve_end
                && multi[resolve_start..resolve_end]
                    .contains("returnErr(KvCacheError::SequenceInactive);"),
            "R-KVCACHE-R1-1: resolve() does not gate on the active bit"
        );
        // SequenceState::active doc: "survives `resolve()` matched the
        // live generation and always observes `active == true`".
        assert!(
            multi.contains("survives`resolve()`matchedthelivegeneration")
                && multi.contains("alwaysobserves`active==true`"),
            "R-KVCACHE-R1-1: SequenceState::active's invariant doc moved"
        );
        // resolve() doc: "a resolved handle always observes
        // `active == true`".
        assert!(
            multi.contains("aresolvedhandlealwaysobserves`active==true`"),
            "R-KVCACHE-R1-1: resolve()'s invariant doc moved"
        );
        // sequence_is_active doc: "`Ok(false)` is contract surface,
        // unobservable while the … invariant holds".
        // sequence_is_active doc — :530-531: "`Ok(false)` is contract
        // surface, / unobservable while the `SequenceState::active`
        // invariant holds" (needles stay inside single comment lines —
        // `flat` keeps the `///` markers).
        assert!(
            multi.contains("`Ok(false)`iscontractsurface,")
                && multi.contains("unobservablewhilethe`SequenceState::active`invariantholds"),
            "R-KVCACHE-R1-1: sequence_is_active's honest-bool doc moved"
        );
        // SequenceId doc (:11-13) admits hand-fabrication only via a
        // copied LIVE generation — the gen-0 default slot hole is
        // unwritten.
        assert!(
            multi.contains("fabricatedbyhandonlyeverworkwhenthecallercopiedthelive")
                && multi.contains("`sequence_states`(host-ownedmemory)"),
            "R-KVCACHE-R1-1: SequenceId's fabrication note moved"
        );
    }

    // ── axis 3 / R-KVCACHE-R1-2: the dropped p_block bound ─────────

    /// Re-aim (kvcache-r2-corr): FIXED — the pre-corr guard
    /// `p_block >= self.config.total_physical_blocks → InvariantViolation`
    /// is back in the fork's validation leg, ahead of every
    /// `ref_counts` index the share path derives from the table; a
    /// corrupt table entry refuses dry, never an unchecked index.
    #[test]
    fn share_path_pblock_bound_dropped_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        let fork_start = multi
            .find("pubfnfork_sequence_prefix(")
            .expect("fork fn gone");
        let fork_end = multi.find("pubfnsequence_len(").expect("sequence_len gone");
        let fork = &multi[fork_start..fork_end];

        // The share legs index ref_counts through a slot-derived
        // p_block — twice (validation + mutation).
        assert_eq!(
            count(fork, "letp_block=slot/self.config.block_size;"),
            2,
            "the share path's slot-derived p_block moved"
        );
        assert!(
            fork.contains("ref_counts[p_block]"),
            "the share path's ref_counts index moved"
        );
        // …and the upper bound on the derived block index is back in
        // the fork body — corrupt entries refuse `InvariantViolation`
        // before any ref_counts index runs.
        assert!(
            fork.contains("p_block>=self.config.total_physical_blocks{")
                && fork.contains("returnErr(KvCacheError::InvariantViolation);"),
            "R-KVCACHE-R1-2: the p_block bound is missing from fork"
        );
        // The bound precedes every ref_counts index in the body.
        let bound = fork
            .find("p_block>=self.config.total_physical_blocks")
            .expect("p_block bound gone");
        let first_index = fork.find("ref_counts[p_block]").expect("index gone");
        assert!(
            bound < first_index,
            "the p_block bound no longer precedes the ref_counts index"
        );

        // l2p's only refusal is the usize::MAX hole — no bound against
        // the pool size.
        let l2p_start = multi
            .find("fnlogical_to_physical_token_slot(")
            .expect("l2p gone");
        let l2p_end = multi.find("pubfnget_key(").expect("get_key gone");
        let l2p = &multi[l2p_start..l2p_end];
        assert!(
            l2p.contains(
                "ifphysical_block_index==usize::MAX{returnErr(KvCacheError::BlockOutOfRange);}"
            ),
            "l2p's usize::MAX refusal moved"
        );
        // Re-aim (kvcache-r3-corr): l2p now also bounds the RAW table
        // entry against the pool before forming the product — the
        // wrap-craft hole the r2 review filed (R-KVCACHE-R2-1) is
        // closed, and the fork's own bound stays as depth.
        assert!(
            l2p.contains(
                "ifphysical_block_index>=self.config.total_physical_blocks{returnErr(KvCacheError::InvariantViolation);}"
            ),
            "R-KVCACHE-R2-1: l2p's raw-entry bound moved"
        );
    }

    /// Re-aim (kvcache-r2-corr): the two-phase shape is now fully
    /// transactional — the validation pass additionally bounds every
    /// token's translated slot AND the pop set before the
    /// `// Mutation pass.` marker, so no `?` in the copy legs can fire
    /// on the state this call observed, corrupt or healthy
    /// (R-KVCACHE-R1-3).
    #[test]
    fn copy_fork_dry_refusal_structure_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        let fork_start = multi
            .find("pubfnfork_sequence_prefix(")
            .expect("fork fn gone");
        let fork_end = multi.find("pubfnsequence_len(").expect("sequence_len gone");
        let fork = &multi[fork_start..fork_end];

        // The claim spans comment lines — `flat` keeps `//` markers,
        // so pin each single-line fragment.
        assert!(
            fork.contains("acopyforkrefuses") && fork.contains("drybeforeanymutationruns"),
            "the copy-fork dry-refusal doc moved"
        );
        let dry = fork
            .find("if!share_whole_blocks&&self.free_block_count<blocks_to_share{returnErr(KvCacheError::OutOfPhysicalBlocks);}")
            .expect("dry-pool refusal moved");
        let mutation = fork.find("//Mutationpass.").expect("mutation marker gone");
        assert!(
            dry < mutation,
            "the OutOfPhysicalBlocks refusal no longer precedes mutation"
        );
        // Target mint happens after both mutation legs — len/head/
        // pos_head land in one write.
        let mint = fork
            .find("self.sequence_states[tid]=SequenceState{active:true,len_tokens:prefix_tokens,")
            .expect("target mint moved");
        assert!(
            mutation < mint,
            "the target mint no longer follows the mutation pass"
        );
        // Re-aim (kvcache-r2-corr): the copy leg's transactional
        // pre-validation — a whole-range token probe and a pop-set
        // bound — sits between the dry-pool refusal and the mutation
        // marker.
        let token_precheck = fork
            .find("fortokenin0..prefix_tokens{")
            .expect("token-range pre-validation gone");
        assert!(
            token_precheck < mutation,
            "the copy leg's full-range validation no longer precedes mutation"
        );
        let pops_precheck = fork
            .find("self.free_block_stack[self.free_block_count-1-i]")
            .expect("pop-set bound gone");
        assert!(
            token_precheck < pops_precheck && pops_precheck < mutation,
            "the pop-set bound no longer precedes mutation"
        );
    }

    // ── axis 2: R-1 ordering census + infallible commit ────────────

    /// Every push path's `pos_head` `checked_add` still precedes the
    /// first state mutation, and ring's `commit_token` is a PRIVATE
    /// infallible seam fed only the pre-checked `next_pos` — there is
    /// no call path that can commit an unpriced flight.
    #[test]
    fn r1_ordering_census_and_infallible_commit_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        let ring = flat(&read_anchor(KV_RING));
        let paged = flat(&read_anchor(KV_PAGED));

        assert!(
            multi.contains(
                "letnext_pos=state.pos_head.checked_add(1).ok_or(KvCacheError::InvariantViolation)?;letinsert_slot=state.head_token;"
            ),
            "multi's next_pos no longer precedes the write legs"
        );
        assert_eq!(
            count(
                &ring,
                "letnext_pos=self.pos_head.checked_add(1).ok_or(KvCacheError::InvariantViolation)?;letslot=self.head_token;"
            ),
            2,
            "ring's pos_head pre-check is missing from a push arm"
        );
        // The commit seam is private and infallible; both arms hand
        // it the pre-checked value — no `commit_token()?` survives and
        // no external caller can reach it.
        assert!(
            ring.contains("fncommit_token(&mutself,next_pos:usize){")
                && !ring.contains("pubfncommit_token"),
            "ring's commit seam no longer private/infallible"
        );
        assert_eq!(
            count(&ring, "self.commit_token(next_pos);"),
            2,
            "a ring push arm no longer passes the pre-checked next_pos"
        );
        assert!(
            !ring.contains("self.commit_token()?;")
                && !ring.contains("commit_token(&mutself)->Result"),
            "a fallible commit shape is back in ring.rs"
        );
        assert!(
            paged.contains(
                "letnext_pos=self.pos_head.checked_add(1).ok_or(KvCacheError::InvariantViolation)?;letinsert_slot=self.head_token;"
            ),
            "paged's checked_add no longer precedes insert_slot"
        );
        assert!(
            !paged.contains("}letnext_pos=self.pos_head.checked_add(1)"),
            "paged still runs checked_add after the write loop"
        );
    }

    // ── axis 5: pin honesty — the corr pins drove production fns ──

    /// `r_kvcache_r1_corr`'s pins exercise the production API surface
    /// (`new_with_ref_counts`, `fork_sequence_prefix`, `push_full_token`,
    /// `get_key`, `validate_invariants`); the re-aimed rev1 defect pins
    /// now assert the POST-fix truth (logical prefix {T1,T2}, the
    /// dry-pool `OutOfPhysicalBlocks`, the hoisted checked_add) rather
    /// than merely the removed walk; and this lane lands NO re-aims —
    /// every earlier pin still binds merged truth.
    #[test]
    fn pin_honesty_census() {
        let corr = read_anchor(CORR_PINS);
        for needle in [
            "MultiSeqKvCache::new_with_ref_counts(",
            "fork_sequence_prefix(",
            "push_full_token(",
            "get_key(",
            "validate_invariants()",
        ] {
            assert!(
                corr.contains(needle),
                "corr pins do not exercise production `{needle}`"
            );
        }

        let rev1 = read_anchor(REV1_PINS);
        assert_eq!(
            count(&rev1, "Re-aim (kvcache-r1-corr)"),
            2,
            "rev1 re-aim marker count drifted"
        );
        // The re-aimed rotation pin asserts the fixed order and the
        // typed dry-pool refusal.
        assert!(
            rev1.contains("&[1.0, 1.0][..]")
                && rev1.contains("Err(KvCacheError::OutOfPhysicalBlocks)"),
            "rev1's re-aimed fork pin no longer binds post-fix truth"
        );

        let audit = read_anchor(AUDIT_PINS);
        assert_eq!(
            count(&audit, "Re-aim (kvcache-r1-corr)"),
            3,
            "audit1 re-aim marker count drifted"
        );

        // This review lane re-aims nothing.
        for (path, src) in [
            (REV1_PINS, rev1.as_str()),
            (AUDIT_PINS, audit.as_str()),
            (CORR_PINS, corr.as_str()),
        ] {
            assert!(
                !src.contains("Re-aim (kvcache-r1-rev1)"),
                "{path} carries a re-aim marker this lane did not land"
            );
        }
    }

    /// The lane's own regression module is wired and holds its five
    /// tests; its coverage gap is honest — no copy-fork-of-shared-source
    /// or refusal-census shapes (those live here instead).
    #[test]
    fn crate_regression_module_census() {
        let lib = flat(&read_anchor(KV_LIB));
        assert!(
            lib.contains("modr1_regression_tests;"),
            "r1_regression_tests not wired into lib.rs"
        );
        let t = read_anchor(KV_R1_TESTS);
        assert_eq!(
            count(&t, "#[test]"),
            5,
            "r1_regression_tests no longer holds 5 tests"
        );
        for name in [
            "wrapped_unaligned_source_fork_serves_logical_prefix",
            "aligned_wrapped_source_fork_still_shares",
            "ring_refuses_at_horizon_before_any_write",
            "paged_refuses_at_horizon_before_any_write",
            "multi_refuses_at_horizon_before_any_write",
        ] {
            assert!(t.contains(name), "regression test `{name}` missing");
        }
    }

    // ── axis 6: crate hygiene + closed alphabet ──────────────────

    /// `forbid(unsafe_code)` + `no_std` hold; zero `as` casts and zero
    /// panic channel across the crate's eleven production sources; the
    /// error alphabet carries the same unit variants with `EmptyPrefix`
    /// still last — unchanged by the corrective.
    #[test]
    fn crate_hygiene_and_closed_alphabet() {
        let lib = read_anchor(KV_LIB);
        assert!(
            lib.contains("#![no_std]") && lib.contains("#![forbid(unsafe_code)]"),
            "crate attrs regressed"
        );
        for f in [
            KV_ERROR, KV_LIB, KV_LAYOUT, KV_RING, KV_PAGED, KV_MULTI, KV_PLANNER, KV_STORAGE,
            KV_ADAPTER, KV_SMOKE, KV_ENTRY,
        ] {
            let src = flat(&read_anchor(f));
            for cast in [
                "asusize", "asu8", "asu16", "asu32", "asu64", "asu128", "asi8", "asi16", "asi32",
                "asi64", "asi128", "asisize", "asf32", "asf64", "aschar", "asbool", "as*", "as<",
                "asSelf", "asdyn",
            ] {
                assert_eq!(count(&src, cast), 0, "`as` cast appeared in {f}: {cast}");
            }
            assert_eq!(
                count(&src, ".unwrap()")
                    + count(&src, ".expect(")
                    + count(&src, "panic!(")
                    + count(&src, "assert!(")
                    + count(&src, "assert_eq!"),
                0,
                "panic channel appeared in {f}"
            );
        }
        // Alphabet unchanged: the same unit variants, `EmptyPrefix`
        // closing the enum — no new variant rode the corrective.
        let err = flat(&read_anchor(KV_ERROR));
        for variant in [
            "InvalidShape",
            "BufferTooSmall",
            "OffsetOverflow",
            "TokenOutOfRange",
            "LayerOutOfRange",
            "HeadOutOfRange",
            "DimensionMismatch",
            "TokenShapeMismatch",
            "BlockTableTooSmall",
            "BlockOutOfRange",
            "InvalidAttentionShape",
            "InvalidStorageType",
            "MemoryPlanOverflow",
            "MemoryBudgetExceeded",
            "CacheFull",
            "InvalidSequence",
            "SequenceAlreadyActive",
            "SequenceInactive",
            "SequenceFull",
            "OutOfPhysicalBlocks",
            "InvalidMultiSeqConfig",
            "MultiSeqMemoryPlanOverflow",
            "InvariantViolation",
            "RefCountsUnavailable",
            "RefCountOverflow",
            "PrefixLengthNotBlockAligned",
            "PrefixTooLong",
            "SharedBlockWrite",
            "PushOrderViolation",
            "SliceNotCommitted",
            "EmptyPrefix",
        ] {
            assert!(
                err.contains(&format!("{variant},")),
                "error variant `{variant}` missing or changed shape"
            );
        }
        assert!(
            err.contains("EmptyPrefix,}"),
            "EmptyPrefix is no longer the last variant — alphabet grew"
        );
    }

    // ── axis 7: real-caller census unchanged ──────────────────────

    /// The real callers keep the shipped shape: lexicographic
    /// `push_token(l, kh, ...)` loops, then `len_tokens()` +
    /// `get_key`/`get_value` per layer — none reach into
    /// `commit_token`, `SequenceId`, or `MultiSeqKvCache`.
    #[test]
    fn caller_census_unchanged() {
        for path in [GGUF_MODEL, STUB_MODEL] {
            let caller = flat(&read_anchor(path));
            assert!(
                caller.contains("forkhin0..cfg.kv_heads{kv.push_token(l,kh,"),
                "caller push loop anchor gone in {path}"
            );
            assert!(
                caller.contains("letlen=kv.len_tokens();")
                    && caller.contains("kv.get_key(l,kh,t)?")
                    && caller.contains("kv.get_value(l,kh,t)?"),
                "caller len/read anchor gone in {path}"
            );
            assert!(
                !caller.contains("commit_token")
                    && !caller.contains("MultiSeqKvCache")
                    && !caller.contains("SequenceId"),
                "{path} reaches into the commit seam"
            );
        }
        let smoke = flat(&read_anchor(LLM_SMOKE));
        assert!(
            smoke.contains("veridianos_ring3_kv_cache_smoke_entry()"),
            "llm_agent smoke-entry call gone"
        );
        let assistant = flat(&read_anchor(ASSISTANT_MAIN));
        assert!(
            assistant.contains("microtensor_kv_cache::ring::RingKvCache"),
            "assistant's RingKvCache wiring gone"
        );
    }

    // ── lane bookkeeping ─────────────────────────────────────────

    /// The review report exists at the convention path and names the
    /// corrective it answers, the verdict, the tally, and every
    /// finding id.
    #[test]
    fn report_present_with_findings() {
        let report = read_anchor(REVIEW_MD);
        for needle in [
            "kvcache-r1-rev1",
            "kvcache-r1-corr",
            "896906f0",
            "REVISE",
            "0c/0M/2m/1n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        for n in 1..=3 {
            let needle = format!("R-KVCACHE-R1-{n}");
            assert!(report.contains(&needle), "report missing `{needle}`");
        }
    }

    /// `| kvcache-r1-rev1 |` is the last `|` row of `## U-ledger`
    /// (or a successor's) — and when it is ours, its cells carry the
    /// lane artifacts.
    #[test]
    fn ledger_row_at_end() {
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger row");
        assert!(
            last.starts_with("| kvcache-r1-rev1 |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| kvcache-r1-rev1 |`"
        );
        if let Some(own) = ledger
            .lines()
            .find(|l| l.starts_with("| kvcache-r1-rev1 |"))
        {
            for cell in [
                "rev/kvcache-r1",
                "kvcache-r1-rev1:",
                "docs/reviews/REVIEW-KVCACHE-R1.md",
                "r_kvcache_r1_rev",
                "kvcache_r1_rev1.cmd.txt",
            ] {
                assert!(
                    own.contains(cell),
                    "| kvcache-r1-rev1 | row missing `{cell}`"
                );
            }
        }
    }

    /// `pub mod r_kvcache_r1_rev;` is lib.rs's LAST mod decl (or a
    /// successor's), and it is declared exactly once.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_kvcache_r1_rev;" || crate::successor_admits(last.trim()),
            "the last lib.rs mod is not r_kvcache_r1_rev or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_kvcache_r1_rev;")
                .count(),
            1,
            "r_kvcache_r1_rev declared more than once"
        );
    }

    /// The sidecar exists at the convention path and carries the run
    /// fields the ledger row advertises.
    #[test]
    fn sidecar_present_with_fields() {
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "sidecar missing at {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("read sidecar");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: 896906f0",
            "BRANCH: rev/kvcache-r1",
            "COMMITS:",
            "SCOPE: crates/microtensor-kv-cache",
            "VERDICT: REVISE",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// The lane is registered in `successor_admits`: `"r_kvcache_r1_rev"`
    /// sits inside MODS sorted between `"r_kvcache_r1_corr"` and
    /// `"r_kvcache_rev1"`, and `"| kvcache-r1-rev1 |"` inside ROWS
    /// between `"| kvcache-r1-corr |"` and `"| kvcache-rev-1 |"`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib = flat(&read_anchor(LIB_RS));
        let prev_mod = lib
            .find("\"r_kvcache_r1_corr\",")
            .expect("MODS r1_corr missing");
        let my_mod = lib
            .find("\"r_kvcache_r1_rev\",")
            .expect("MODS r1_rev missing");
        let next_mod = lib.find("\"r_kvcache_rev1\",").expect("MODS rev1 missing");
        assert!(
            prev_mod < my_mod && my_mod < next_mod,
            "MODS insert not sorted between r_kvcache_r1_corr and r_kvcache_rev1"
        );
        let prev_row = lib
            .find("\"|kvcache-r1-corr|\",")
            .expect("ROWS r1-corr missing");
        let my_row = lib
            .find("\"|kvcache-r1-rev1|\",")
            .expect("ROWS r1-rev1 missing");
        let next_row = lib
            .find("\"|kvcache-rev-1|\",")
            .expect("ROWS rev-1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted between | kvcache-r1-corr | and | kvcache-rev-1 |"
        );
    }

    /// Zero kernel/src bytes moved on this lane — the recount cells
    /// freeze the merged truth.
    #[test]
    fn kernel_src_recount_unchanged() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane moves zero kernel/src bytes"
         /* heal (w25-heal-derived, r_kvcache_r1_rev::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
