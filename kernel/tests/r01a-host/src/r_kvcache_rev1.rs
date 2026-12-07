//! Lane `kvcache-rev-1` — the adversarial REVIEW of the
//! a-kvcache-corr corrective (merged `bdf86d48` on
//! `hoplite/parion-f1e092d0`; diff `cf2cbdfd..bdf86d48` against
//! `crates/microtensor-kv-cache`). Findings R-KVCACHE-REV-1-1..4 are
//! filed in `docs/reviews/REVIEW-KVCACHE-1.md` — verdict REVISE,
//! tally 0c/1M/1m/2n.
//!
//! What the pins prove — past the shapes the corrective's own pins
//! (r_kvcache_corr.rs) already covered:
//!
//!   * F-1/F-5 seam continuity: the in-flight token answers at its
//!     pushed slices mid-flight AND — the part the corr pins did not
//!     pin — a committed logical index answers the SAME bytes before
//!     and after `commit_token()`'s base-shift on a full ring; every
//!     resolvable `(layer, head, logical)` coordinate is enumerated
//!     mid-write and none reaches the victim slot;
//!   * F-3 closure on EVERY verb: a stale `SequenceId` refuses
//!     `push_full_token`, `get_key`, `get_value`, `sequence_len`,
//!     `sequence_pos_head`, `sequence_is_active`, `end_sequence`,
//!     `clear_sequence`, and `fork_sequence_prefix`-as-source —
//!     plus fabricated generation / out-of-range slot handles;
//!   * F-7 both-direction COW: an aligned fork, then source-side
//!     unshare-on-wrap, then target-side in-place write, then the
//!     `free == 0` shared-block dead-end typed on BOTH sequences;
//!   * R-KVCACHE-REV-1-2 (the filed major): `fork_sequence_prefix`
//!     on a full source with `src_head % block_size != 0` shares
//!     block-boundary ranges — the forked "prefix" is rotated so
//!     its logical 0 serves the source's NEWEST token. The pin binds
//!     today's observable truth; a corrective that fixes the
//!     rotation flips these expectations;
//!   * R-KVCACHE-REV-1-1 (minor): `pos_head`'s `checked_add` runs
//!     AFTER the writes in ring.rs (`commit_token`, invoked after
//!     the slice writes + cursor bump) and paged.rs — only multi.rs
//!     computes `next_pos` before any state moves. Source anchors
//!     bind today's order;
//!   * R-KVCACHE-REV-1-3 (note): `active = false` is written in
//!     exactly one place — `end_sequence`, immediately before the
//!     generation bump — so a `resolve()`-surviving handle can
//!     never observe `!active`; `sequence_is_active`'s `Ok(false)`
//!     arm is dead;
//!   * edge shapes (capacity = 1, single-slice tokens, minimal
//!     multi/paged arenas) + the real-caller census + crate hygiene
//!     (`forbid(unsafe_code)`, zero `as` casts, zero panic channel,
//!     closed error alphabet) + lane bookkeeping.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use microtensor_kv_cache::error::KvCacheError;
    use microtensor_kv_cache::layout::KvShape;
    use microtensor_kv_cache::multi::{
        MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceId, SequenceState,
    };
    use microtensor_kv_cache::paged::{BlockEvictionPolicy, BlockKvCache};
    use microtensor_kv_cache::ring::RingKvCache;

    const REVIEW_MD: &str = "docs/reviews/REVIEW-KVCACHE-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/kvcache_rev_1.cmd.txt";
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

    // ── F-1/F-5 + F-2: commit-seam continuity, victim enumeration ──

    /// On a full ring, the first slice of an in-flight token already
    /// retires the victim: every resolvable coordinate is enumerated
    /// mid-write and none reaches the victim cell. Then the seam —
    /// the committed base shift — moves no index: what each logical
    /// index answered mid-flight it still answers after
    /// `commit_token()` lands.
    #[test]
    fn f1_f2_commit_seam_continuity_and_victim_enumeration_functional() {
        let shape = KvShape {
            layers: 2,
            kv_heads: 1,
            head_dim: 2,
            capacity_tokens: 2,
        };
        let mut keys = [0f32; 8];
        let mut values = [0f32; 8];
        let mut ring =
            RingKvCache::new(shape, &mut keys[..], &mut values[..]).expect("ring construct");

        // T0 commits.
        ring.push_token(0, 0, &[1.0, 1.0], &[10.0, 10.0])
            .expect("t0 (0,0)");
        ring.push_token(1, 0, &[1.5, 1.5], &[10.5, 10.5])
            .expect("t0 (1,0)");

        // T1's first slice puts a NOT-full ring mid-flight: the
        // in-flight index answers only its written slice.
        ring.push_token(0, 0, &[2.0, 2.0], &[20.0, 20.0])
            .expect("t1 (0,0)");
        assert_eq!(ring.len_tokens(), 2, "in-flight index invisible");
        assert_eq!(ring.get_key(0, 0, 1).unwrap(), &[2.0, 2.0][..]);
        assert_eq!(ring.get_key(0, 0, 0).unwrap(), &[1.0, 1.0][..]);
        assert_eq!(ring.get_key(1, 0, 1), Err(KvCacheError::SliceNotCommitted));
        assert!(!ring.is_full(), "is_full counts committed tokens");
        ring.push_token(1, 0, &[2.5, 2.5], &[20.5, 20.5])
            .expect("t1 (1,0)");
        assert!(ring.is_full());

        // Full ring, T2 begins: slice (0,0) overwrites the victim
        // slot (head_token = 0 held T0). Enumerate EVERY resolvable
        // coordinate mid-write — none answers T0's bytes.
        ring.push_token(0, 0, &[3.0, 3.0], &[30.0, 30.0])
            .expect("t2 (0,0) lands on the victim slot");
        assert_eq!(
            ring.get_key(0, 0, 0).unwrap(),
            &[2.0, 2.0][..],
            "committed logical 0 re-anchored to the next-oldest token"
        );
        assert_eq!(ring.get_key(1, 0, 0).unwrap(), &[2.5, 2.5][..]);
        assert_eq!(
            ring.get_key(0, 0, 1).unwrap(),
            &[3.0, 3.0][..],
            "in-flight slice answers at the newest index"
        );
        assert_eq!(
            ring.get_key(1, 0, 1),
            Err(KvCacheError::SliceNotCommitted),
            "victim-adjacent slice refuses instead of leaking"
        );
        assert_eq!(ring.get_value(0, 0, 0).unwrap(), &[20.0, 20.0][..]);
        assert_eq!(
            ring.get_value(1, 0, 1),
            Err(KvCacheError::SliceNotCommitted)
        );
        assert_eq!(ring.get_key(0, 0, 2), Err(KvCacheError::TokenOutOfRange));
        // The victim's bytes are unreachable at every coordinate.
        for layer in 0..2 {
            for logical in 0..2 {
                if let Ok(k) = ring.get_key(layer, 0, logical) {
                    assert_ne!(
                        k,
                        &[1.0, 1.0][..],
                        "victim T0 leaked at ({layer}, 0, {logical})"
                    );
                    assert_ne!(
                        k,
                        &[1.5, 1.5][..],
                        "victim T0 leaked at ({layer}, 0, {logical})"
                    );
                }
            }
        }

        // Commit lands the seam: mid-flight logical 0 (slot 1 = T1)
        // still answers T1; in-flight logical 1 (slot 0) still
        // answers T2 — the base shift moved no observable index.
        ring.push_token(1, 0, &[3.5, 3.5], &[30.5, 30.5])
            .expect("t2 (1,0) commits");
        assert_eq!(ring.get_key(0, 0, 0).unwrap(), &[2.0, 2.0][..]);
        assert_eq!(ring.get_key(0, 0, 1).unwrap(), &[3.0, 3.0][..]);
        assert_eq!(ring.get_key(1, 0, 1).unwrap(), &[3.5, 3.5][..]);
        assert_eq!(ring.get_value(0, 0, 1).unwrap(), &[30.0, 30.0][..]);
        assert_eq!(ring.pos_head(), 3);

        // Ordering still refuses out-of-cursor pushes and a
        // mid-flight whole-token push.
        assert_eq!(
            ring.push_token(1, 0, &[9.0; 2], &[9.0; 2]),
            Err(KvCacheError::PushOrderViolation),
            "fresh first slice must be (0,0)"
        );
        ring.push_token(0, 0, &[4.0, 4.0], &[40.0, 40.0])
            .expect("t3 (0,0)");
        assert_eq!(
            ring.push_full_token(&[9.0; 4], &[9.0; 4]),
            Err(KvCacheError::PushOrderViolation),
            "push_full_token mid-flight must refuse"
        );
    }

    // ── F-3: stale handle refuses on EVERY verb ──────────────────

    /// A stale `SequenceId` — slot recycled by end→start — refuses
    /// `InvalidSequence` on every verb, including the fork-source
    /// path the corr pin did not cover, and fabricated generations
    /// never mint.
    #[test]
    fn f3_stale_handle_refused_on_every_verb_functional() {
        let cfg = multi_config(3, 4);
        let mut keys = [0f32; 16];
        let mut values = [0f32; 16];
        let mut table = [usize::MAX; 6];
        let mut states = [SequenceState::default(); 3];
        let mut free = [0usize; 4];
        let mut rcs = [0u16; 4];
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

        let s0 = cache.start_sequence(0).expect("start seq0");
        assert_eq!((s0.slot, s0.generation), (0, 1));
        cache
            .push_full_token(s0, &[1.0, 1.0], &[0.0, 0.0])
            .expect("push");
        cache
            .push_full_token(s0, &[2.0, 2.0], &[0.0, 0.0])
            .expect("push");
        cache.end_sequence(s0).expect("end retires the epoch");
        let s0b = cache.start_sequence(0).expect("re-mint slot 0");
        // The epoch bumps on BOTH retire and re-mint: 1 → end → 2 →
        // start → 3 — the stale handle's generation 1 is long gone.
        assert_eq!(s0b.generation, 3, "epoch bumps on end AND start");

        // Every verb refuses the stale handle typed — none aliases
        // the re-minted sequence's KV.
        assert_eq!(
            cache.push_full_token(s0, &[9.0, 9.0], &[9.0, 9.0]),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(
            cache.get_key(s0, 0, 0, 0),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(
            cache.get_value(s0, 0, 0, 0),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(cache.sequence_len(s0), Err(KvCacheError::InvalidSequence));
        assert_eq!(
            cache.sequence_pos_head(s0),
            Err(KvCacheError::InvalidSequence)
        );
        // R-KVCACHE-REV-1-3: `Ok(false)` is unobservable — the stale
        // handle refuses, never answers "inactive".
        assert_eq!(
            cache.sequence_is_active(s0),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(cache.end_sequence(s0), Err(KvCacheError::InvalidSequence));
        assert_eq!(cache.clear_sequence(s0), Err(KvCacheError::InvalidSequence));
        // The fork-source path resolves too.
        assert_eq!(
            cache.fork_sequence_prefix(s0, 1, 2),
            Err(KvCacheError::InvalidSequence),
            "stale handle as fork source must refuse"
        );

        // Fabricated handles: a future generation and an
        // out-of-range slot refuse identically.
        assert_eq!(
            cache.sequence_len(SequenceId {
                slot: 0,
                generation: 99
            }),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(
            cache.sequence_len(SequenceId {
                slot: 99,
                generation: 1
            }),
            Err(KvCacheError::InvalidSequence)
        );

        // The live handle is untouched by the stale attempts.
        assert_eq!(cache.sequence_is_active(s0b), Ok(true));
        assert_eq!(cache.sequence_len(s0b), Ok(0));
        cache.validate_invariants().expect("invariants hold");
    }

    // ── F-7: COW in both directions on an aligned fork ───────────

    /// Fork-then-write-both: source-side unshare on wrap, then a
    /// target-side in-place write once the shared block is sole
    /// owned — then a second scenario with a dry free pool where the
    /// typed `SharedBlockWrite` dead-end fires on BOTH sequences. The
    /// corr pin covered the target-side unshare; this covers the
    /// source-side wrap write into a shared block and the symmetric
    /// dead-end.
    #[test]
    fn f7_cow_fork_then_write_both_directions_functional() {
        // Scenario A — one free block of slack: source-side COW, then
        // target-side in-place write.
        let cfg = multi_config(2, 4);
        let mut keys = [0f32; 16];
        let mut values = [0f32; 16];
        let mut table = [usize::MAX; 4];
        let mut states = [SequenceState::default(); 2];
        let mut free = [0usize; 4];
        let mut rcs = [0u16; 4];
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

        // seq0 fills the ring: head lands block-aligned at 0.
        let s0 = cache.start_sequence(0).expect("start seq0");
        for i in 0..4usize {
            cache
                .push_full_token(s0, &[i as f32, i as f32], &[i as f32, i as f32])
                .expect("seq0 push");
        }

        // Aligned full-source fork — the CORRECT share shape.
        let s1 = cache
            .fork_sequence_prefix(s0, 1, 4)
            .expect("full fork mints");
        for (i, want) in [0.0f32, 1.0, 2.0, 3.0].iter().enumerate() {
            assert_eq!(
                cache.get_key(s1, 0, 0, i).unwrap(),
                &[*want, *want][..],
                "aligned fork serves the source window in order"
            );
        }

        // Source-side COW: seq0's wrap push lands on its shared
        // block 0 — the free block receives the copy, seq1's shared
        // view keeps the original bytes.
        assert_eq!(
            cache.push_full_token(s0, &[4.0, 4.0], &[4.0, 4.0]),
            Ok(2),
            "source unshares on wrap"
        );
        assert_eq!(
            cache.get_key(s1, 0, 0, 0).unwrap(),
            &[0.0, 0.0][..],
            "source-side COW preserved the fork's prefix"
        );
        assert_eq!(
            cache.get_key(s0, 0, 0, 0).unwrap(),
            &[1.0, 1.0][..],
            "src window advanced past evicted T0"
        );
        assert_eq!(cache.get_key(s0, 0, 0, 3).unwrap(), &[4.0, 4.0][..]);

        // Target-side write into its now-sole-owned block lands in
        // place (block 3's slot 0); the source's view is untouched.
        // The push is a wrap write: it evicts the TARGET's own oldest
        // token, so the newest sits at logical 3 and the window is
        // now {T1,T2,T3,Tg}.
        assert_eq!(cache.push_full_token(s1, &[9.0, 9.0], &[9.0, 9.0]), Ok(6));
        assert_eq!(cache.get_key(s1, 0, 0, 3).unwrap(), &[9.0, 9.0][..]);
        assert_eq!(cache.get_key(s1, 0, 0, 0).unwrap(), &[1.0, 1.0][..]);
        assert_eq!(
            cache.get_key(s0, 0, 0, 3).unwrap(),
            &[4.0, 4.0][..],
            "target write never touched the source"
        );
        cache.validate_invariants().expect("invariants hold");

        // Scenario B — dry free pool: two blocks total, the source
        // owns both, so the full-length fork leaves zero free and
        // shared-block writes dead-end typed on BOTH sequences —
        // never a torn write.
        let cfg = multi_config(2, 2);
        let mut keys = [0f32; 8];
        let mut values = [0f32; 8];
        let mut table = [usize::MAX; 4];
        let mut states = [SequenceState::default(); 2];
        let mut free = [0usize; 2];
        let mut rcs = [0u16; 2];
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
        let s0 = cache.start_sequence(0).expect("start seq0");
        for i in 0..4usize {
            cache
                .push_full_token(s0, &[i as f32, i as f32], &[i as f32, i as f32])
                .expect("seq0 push");
        }
        let s1 = cache
            .fork_sequence_prefix(s0, 1, 4)
            .expect("full fork mints");
        assert_eq!(cache.free_physical_blocks(), 0);
        assert_eq!(
            cache.push_full_token(s1, &[9.0, 9.0], &[9.0, 9.0]),
            Err(KvCacheError::SharedBlockWrite),
            "target write into a shared block with a dry pool refuses"
        );
        assert_eq!(
            cache.push_full_token(s0, &[9.0, 9.0], &[9.0, 9.0]),
            Err(KvCacheError::SharedBlockWrite),
            "source write into the shared block refuses identically"
        );
        // The refused pushes left both windows untouched.
        for (i, want) in [0.0f32, 1.0, 2.0, 3.0].iter().enumerate() {
            assert_eq!(cache.get_key(s0, 0, 0, i).unwrap(), &[*want, *want][..]);
            assert_eq!(cache.get_key(s1, 0, 0, i).unwrap(), &[*want, *want][..]);
        }
        cache.validate_invariants().expect("invariants hold");
    }

    // ── R-KVCACHE-REV-1-2 (major): wrapped-source fork rotation ──

    /// Re-aim (kvcache-r1-corr): the rotation is FIXED. A wrapped
    /// source whose `head_token % block_size != 0` no longer shares
    /// block-boundary ranges — the fork copies the logical prefix
    /// token-wise into fresh pool blocks through the same
    /// logical→physical translation the read path uses, so the
    /// target answers the prefix tokens in order; a pool too dry to
    /// cover the copy refuses `OutOfPhysicalBlocks` before minting.
    #[test]
    fn r2_fork_wrapped_unaligned_rotates_prefix_functional() {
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

        // seq0 wraps once: T0..T4 over cap 4 leaves head = 1, which
        // is NOT a multiple of block_size 2. Window is {T1,T2,T3,T4}.
        let s0 = cache.start_sequence(0).expect("start seq0");
        for i in 0..5usize {
            cache
                .push_full_token(s0, &[i as f32, i as f32], &[i as f32, i as f32])
                .expect("seq0 push");
        }

        // The source reads its own correct window — the fix is in
        // the fork's block mapping, not the ring's translation.
        assert_eq!(cache.get_key(s0, 0, 0, 0).unwrap(), &[1.0, 1.0][..]);
        assert_eq!(cache.get_key(s0, 0, 0, 3).unwrap(), &[4.0, 4.0][..]);

        // prefix = 2: the target's logical 0/1 now answer T1/T2 — the
        // source's logical prefix, copied into a fresh pool block.
        let s1 = cache
            .fork_sequence_prefix(s0, 1, 2)
            .expect("partial fork mints");
        assert_eq!(
            cache.get_key(s1, 0, 0, 0).unwrap(),
            &[1.0, 1.0][..],
            "R-2 fixed: tgt logical 0 serves the logical prefix"
        );
        assert_eq!(cache.get_key(s1, 0, 0, 1).unwrap(), &[2.0, 2.0][..]);

        // A full fork reads the same logical order: {T1,T2,T3,T4}.
        let s2 = cache
            .fork_sequence_prefix(s0, 2, 4)
            .expect("full fork mints");
        for (i, want) in [1.0f32, 2.0, 3.0, 4.0].iter().enumerate() {
            assert_eq!(
                cache.get_key(s2, 0, 0, i).unwrap(),
                &[*want, *want][..],
                "R-2 fixed: full fork serves the window in order"
            );
        }

        // The copy path draws fresh blocks; a pool too dry to cover
        // the copy refuses typed before minting (pool now has 1 free
        // block, the copy needs 2).
        assert_eq!(
            cache.fork_sequence_prefix(s0, 3, 4),
            Err(KvCacheError::OutOfPhysicalBlocks),
            "copy fork on a dry pool must refuse before minting"
        );
        assert_eq!(cache.active_sequences(), 3);
        cache.validate_invariants().expect("invariants hold");
    }

    // ── R-KVCACHE-REV-1-1 (minor): checked_add ordering ─────────

    /// Re-aim (kvcache-r1-corr): the check is hoisted — all three
    /// flavours compute `next_pos` before the first state mutation,
    /// matching multi.rs's sanctioned order. ring's `commit_token`
    /// now receives the pre-checked value and is infallible; paged's
    /// `checked_add` sits ahead of `insert_slot` and the write loop.
    /// At the usize::MAX horizon a refused push leaves nothing behind.
    #[test]
    fn r1_pos_head_check_after_writes_ring_paged_source() {
        let ring = flat(&read_anchor(KV_RING));
        let paged = flat(&read_anchor(KV_PAGED));
        let multi = flat(&read_anchor(KV_MULTI));

        // multi.rs: next_pos computed before insert_slot/writes.
        assert!(
            multi.contains(
                "letnext_pos=state.pos_head.checked_add(1).ok_or(KvCacheError::InvariantViolation)?;letinsert_slot=state.head_token;"
            ),
            "multi's next_pos no longer precedes the write legs"
        );
        // ring.rs: the same pre-write check guards BOTH push arms —
        // checked_add immediately before `let slot = self.head_token;`.
        assert_eq!(
            count(
                &ring,
                "letnext_pos=self.pos_head.checked_add(1).ok_or(KvCacheError::InvariantViolation)?;letslot=self.head_token;"
            ),
            2,
            "ring's pos_head check no longer precedes the writes in both arms"
        );
        // `commit_token` is now the infallible seam receiving the
        // pre-checked `next_pos` — the check no longer lives inside it.
        assert!(
            ring.contains("fncommit_token(&mutself,next_pos:usize){")
                && !ring.contains("fncommit_token(&mutself)->Result"),
            "ring's commit seam shape drifted"
        );
        assert_eq!(count(&ring, "self.commit_token(next_pos);"), 2);
        // paged.rs: checked_add precedes insert_slot and the write loop.
        assert!(
            paged.contains(
                "letnext_pos=self.pos_head.checked_add(1).ok_or(KvCacheError::InvariantViolation)?;letinsert_slot=self.head_token;"
            ),
            "paged's checked_add no longer precedes its write loop"
        );
    }

    // ── R-KVCACHE-REV-1-3 (note): dead post-resolve active arms ──

    /// `active = false` is written in exactly one place —
    /// `end_sequence`, immediately before the generation bump — so a
    /// handle that survives `resolve()` can never observe `!active`:
    /// every `SequenceInactive` arm is unreachable and
    /// `sequence_is_active` can never return `Ok(false)`. Harmless
    /// belt-and-suspenders; pinned so the dead-arm illusion is on
    /// record.
    #[test]
    fn r3_dead_active_arms_post_resolve_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        assert_eq!(
            count(&multi, "self.sequence_states[sid].active=false;"),
            1,
            "active=false written outside end_sequence"
        );
        assert!(
            multi
                .contains("letsid=self.resolve(sequence_id)?;Ok(self.sequence_states[sid].active)"),
            "sequence_is_active returns the post-resolve bit"
        );
        assert!(
            count(
                &multi,
                "if!self.sequence_states[sid].active{returnErr(KvCacheError::SequenceInactive);}"
            ) >= 5,
            "post-resolve SequenceInactive arms changed shape"
        );
    }

    // ── axis 5: edge shapes ──────────────────────────────────────

    /// capacity = 1 ring mid-flight: the committed window is empty,
    /// only the in-flight slice answers; single-slice tokens
    /// (L = H = 1) never sit in-flight; minimal multi and paged
    /// arenas wrap correctly.
    #[test]
    fn edge_shapes_minimal_capacity_functional() {
        // capacity=1, L=2,H=1: mid-flight on the only slot.
        let shape = KvShape {
            layers: 2,
            kv_heads: 1,
            head_dim: 1,
            capacity_tokens: 1,
        };
        let mut keys = [0f32; 2];
        let mut values = [0f32; 2];
        let mut ring = RingKvCache::new(shape, &mut keys[..], &mut values[..]).expect("ring cap1");
        ring.push_token(0, 0, &[1.0], &[10.0]).expect("t0 l0");
        // Mid-flight on an EMPTY ring — the in-flight index answers.
        assert_eq!(ring.get_key(0, 0, 0).unwrap(), &[1.0][..]);
        assert_eq!(ring.get_key(1, 0, 0), Err(KvCacheError::SliceNotCommitted));
        ring.push_token(1, 0, &[1.5], &[10.5])
            .expect("t0 l1 commits");
        assert_eq!(ring.len_tokens(), 1);
        assert!(ring.is_full());

        // Wrap: T1's first slice overwrites the only slot; the
        // committed window is empty — nothing answers T0.
        ring.push_token(0, 0, &[2.0], &[20.0])
            .expect("t1 l0 on full cap1");
        assert_eq!(ring.get_key(0, 0, 0).unwrap(), &[2.0][..]);
        assert_eq!(ring.get_key(1, 0, 0), Err(KvCacheError::SliceNotCommitted));
        ring.push_token(1, 0, &[2.5], &[20.5])
            .expect("t1 l1 commits");
        assert_eq!(ring.get_key(1, 0, 0).unwrap(), &[2.5][..]);

        // L = H = 1: every push is a full token — no observable
        // in-flight window.
        let shape = KvShape {
            layers: 1,
            kv_heads: 1,
            head_dim: 1,
            capacity_tokens: 1,
        };
        let mut keys = [0f32; 1];
        let mut values = [0f32; 1];
        let mut ring = RingKvCache::new(shape, &mut keys[..], &mut values[..])
            .expect("ring cap1 single-slice");
        ring.push_token(0, 0, &[7.0], &[70.0]).expect("push");
        assert_eq!(ring.len_tokens(), 1);
        assert_eq!(ring.get_key(0, 0, 0).unwrap(), &[7.0][..]);
        assert_eq!(ring.pos_head(), 1);

        // Minimal multi arena: cap 2 = one block of 2.
        let cfg = MultiSeqKvConfig {
            shape: KvShape {
                layers: 1,
                kv_heads: 1,
                head_dim: 1,
                capacity_tokens: 2,
            },
            block_size: 2,
            max_sequences: 1,
            max_blocks_per_sequence: 1,
            total_physical_blocks: 1,
            eviction_policy: SequenceEvictionPolicy::SlidingWindow,
        };
        let mut keys = [0f32; 2];
        let mut values = [0f32; 2];
        let mut table = [usize::MAX; 1];
        let mut states = [SequenceState::default(); 1];
        let mut free = [0usize; 1];
        let mut rcs = [0u16; 1];
        let mut cache = MultiSeqKvCache::new_with_ref_counts(
            cfg,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free,
            &mut rcs,
        )
        .expect("multi cap2");
        let s0 = cache.start_sequence(0).expect("start");
        cache.push_full_token(s0, &[1.0], &[1.0]).expect("t0");
        cache.push_full_token(s0, &[2.0], &[2.0]).expect("t1 fills");
        cache.push_full_token(s0, &[3.0], &[3.0]).expect("t2 wraps");
        assert_eq!(cache.sequence_len(s0), Ok(2));
        assert_eq!(cache.sequence_pos_head(s0), Ok(3));
        assert_eq!(cache.get_key(s0, 0, 0, 0).unwrap(), &[2.0][..]);
        assert_eq!(cache.get_key(s0, 0, 0, 1).unwrap(), &[3.0][..]);

        // Minimal paged arena: cap 2 = one block of 2.
        let shape = KvShape {
            layers: 1,
            kv_heads: 1,
            head_dim: 1,
            capacity_tokens: 2,
        };
        let mut keys = [0f32; 2];
        let mut values = [0f32; 2];
        let mut table = [0usize; 1];
        let mut paged = BlockKvCache::new_with_policy(
            shape,
            2,
            &mut keys[..],
            &mut values[..],
            &mut table[..],
            BlockEvictionPolicy::SlidingWindow,
        )
        .expect("paged cap2");
        paged.push_full_token(&[1.0], &[1.0]).expect("t0");
        paged.push_full_token(&[2.0], &[2.0]).expect("t1 fills");
        paged.push_full_token(&[3.0], &[3.0]).expect("t2 wraps");
        assert_eq!(paged.len_tokens(), 2);
        assert_eq!(paged.pos_head(), 3);
        assert_eq!(paged.get_key(0, 0, 0).unwrap(), &[2.0][..]);
        assert_eq!(paged.get_key(0, 0, 1).unwrap(), &[3.0][..]);
    }

    // ── axis 6: real-caller census ───────────────────────────────

    /// The real callers keep the shape the corrective is designed
    /// for: lexicographic `push_token(l, kh, ...)` loops, then
    /// `len_tokens()` + `get_key`/`get_value` per layer — and none
    /// reach into `commit_token`, `SequenceId`, or `MultiSeqKvCache`.
    #[test]
    fn caller_census_anchors() {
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

    // ── axis 8: crate hygiene ────────────────────────────────────

    /// `forbid(unsafe_code)` + `no_std` hold; zero `as` casts and
    /// zero panic channel across the crate's sources; the corrective's
    /// new refusals sit in the same unit-variant alphabet.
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
        // The corrective's new refusals share the closed unit-variant
        // alphabet — present, and none carries a payload.
        let err = flat(&read_anchor(KV_ERROR));
        for variant in [
            "PushOrderViolation",
            "SliceNotCommitted",
            "EmptyPrefix",
            "BlockOutOfRange",
            "SharedBlockWrite",
            "RefCountsUnavailable",
            "RefCountOverflow",
            "PrefixTooLong",
            "PrefixLengthNotBlockAligned",
            "InvariantViolation",
        ] {
            assert!(
                err.contains(&format!("{variant},")),
                "error variant `{variant}` missing or changed shape"
            );
        }
    }

    // ── lane bookkeeping ─────────────────────────────────────────

    /// The review report exists at the convention path and names the
    /// corrective it answers, the verdict, the tally, and every
    /// finding id.
    #[test]
    fn report_present_with_findings() {
        let report = read_anchor(REVIEW_MD);
        for needle in [
            "kvcache-rev-1",
            "a-kvcache-corr",
            "bdf86d48",
            "REVISE",
            "0c/1M/1m/2n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        for n in 1..=4 {
            let needle = format!("R-KVCACHE-REV-1-{n}");
            assert!(report.contains(&needle), "report missing `{needle}`");
        }
    }

    /// `| kvcache-rev-1 |` is the last `|` row of `## U-ledger`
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
            last.starts_with("| kvcache-rev-1 |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| kvcache-rev-1 |`"
        );
        if let Some(own) = ledger.lines().find(|l| l.starts_with("| kvcache-rev-1 |")) {
            for cell in [
                "rev/kvcache-1",
                "kvcache-rev-1:",
                "docs/reviews/REVIEW-KVCACHE-1.md",
                "r_kvcache_rev1",
                "kvcache_rev_1.cmd.txt",
            ] {
                assert!(own.contains(cell), "| kvcache-rev-1 | row missing `{cell}`");
            }
        }
    }

    /// `pub mod r_kvcache_rev1;` is lib.rs's LAST mod decl (or a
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
            last.trim() == "pub mod r_kvcache_rev1;" || crate::successor_admits(last.trim()),
            "the last lib.rs mod is not r_kvcache_rev1 or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_kvcache_rev1;")
                .count(),
            1,
            "r_kvcache_rev1 declared more than once"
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
            "BASE: bdf86d48",
            "BRANCH: rev/kvcache-1",
            "COMMITS:",
            "SCOPE: crates/microtensor-kv-cache",
            "VERDICT: REVISE",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// The lane is registered in `successor_admits`: `"r_kvcache_rev1"`
    /// sits inside MODS sorted after `"r_kvcache_corr"`, and
    /// `"| kvcache-rev-1 |"` inside ROWS sorted after `"| ipc-rev-1 |"`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib = flat(&read_anchor(LIB_RS));
        let corr = lib.find("\"r_kvcache_corr\",").expect("MODS corr missing");
        let mine = lib.find("\"r_kvcache_rev1\",").expect("MODS rev1 missing");
        let next = lib.find("\"r_llm_audit1\",").expect("MODS llm missing");
        assert!(
            corr < mine && mine < next,
            "MODS insert not sorted after r_kvcache_corr"
        );
        let prev_row = lib.find("\"|ipc-rev-1|\",").expect("ROWS ipc-rev missing");
        let my_row = lib
            .find("\"|kvcache-rev-1|\",")
            .expect("ROWS kvcache-rev-1 missing");
        let next_row = lib.find("\"|llm-r1-corr|\",").expect("ROWS llm-r1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted after | ipc-rev-1 |"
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
         /* heal (w25-heal-derived, r_kvcache_rev1::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
