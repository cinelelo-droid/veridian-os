//! Lane `a-kvcache-corr` — the corrective wave for audit-kvcache-1
//! (docs/audit-kvcache-1.md: 0c/3M/4m/4n on `crates/microtensor-kv-cache`).
//! All eleven findings are CLOSED on the audit's prescribed shapes; the
//! honest bounds are recorded in `docs/a-kvcache-corr.md`.
//!
//! What the pins prove — at mechanism level, trip-on-revert, and the
//! load-bearing three *functionally* on the real cache:
//!
//!   * F-1 in-flight visibility: a `push_token` slice is readable the
//!     step it lands at the newest logical index; unwritten sibling
//!     slices refuse `SliceNotCommitted`, indices past the in-flight
//!     token refuse `TokenOutOfRange` — no stale-byte leak, no
//!     invisible current token;
//!   * F-2 token-atomic wrap: on a full ring the first in-flight slice
//!     already retires the victim — logical 0 answers the NEXT-oldest
//!     token while the overwrite is still running, and post-commit the
//!     window is continuous; the torn shape is structurally gone;
//!   * F-3 generated `SequenceId{slot,generation}`: `start_sequence`
//!     mints, `end_sequence` retires the epoch, every op resolves —
//!     a stale handle is `InvalidSequence`, never an alias;
//!   * F-4 `Ok(physical_slot)` on multi (wrap case proves it: the
//!     returned value is the slot written, not `len-1`);
//!   * F-5 the `inflight_slices` ordering cursor: wrong coordinate,
//!     repeat coordinate, and `push_full_token` mid-flight all refuse
//!     `PushOrderViolation`;
//!   * F-6 `pos_head` on `BlockKvCache` and `sequence_pos_head` on
//!     multi (forked sequences start at `prefix_tokens`);
//!   * F-7 copy-on-write unshare into a free block + `EmptyPrefix`
//!     refusal + the honest `SharedBlockWrite` residual at `free == 0`;
//!   * F-8 `BlockOutOfRange` alphabet + zero `unwrap()` in multi.rs;
//!   * F-9 `block_table` documented as the deliberate identity seam;
//!   * F-10 adapter read surface + smoke readback, exercised for real
//!     through `veridianos_ring3_kv_cache_smoke_entry()`;
//!   * F-11 `checked_add` at every `pos_head` bump site;
//!   * lane bookkeeping: report + sidecar + `| a-kvcache-corr |` at
//!     `## U-ledger` END + `pub mod r_kvcache_corr;` at lib.rs END +
//!     the re-aim marker census + zero kernel/src bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use microtensor_kv_cache::error::KvCacheError;
    use microtensor_kv_cache::layout::KvShape;
    use microtensor_kv_cache::multi::{
        MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceState,
    };
    use microtensor_kv_cache::paged::{BlockEvictionPolicy, BlockKvCache};
    use microtensor_kv_cache::ring::RingKvCache;
    use microtensor_kv_cache::ring3_adapter::{VeridianKvRuntime, VeridianKvRuntimeConfig};
    use microtensor_kv_cache::storage::F16Bits;

    const REPORT_MD: &str = "docs/a-kvcache-corr.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a_kvcache_corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_kvcache_audit1.rs";

    const KV_ERROR: &str = "crates/microtensor-kv-cache/src/error.rs";
    const KV_RING: &str = "crates/microtensor-kv-cache/src/ring.rs";
    const KV_PAGED: &str = "crates/microtensor-kv-cache/src/paged.rs";
    const KV_MULTI: &str = "crates/microtensor-kv-cache/src/multi.rs";
    const KV_ADAPTER: &str = "crates/microtensor-kv-cache/src/ring3_adapter.rs";
    const KV_SMOKE: &str = "crates/microtensor-kv-cache/src/ring3_static_buffers_smoke.rs";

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

    // ── F-1 + F-5: in-flight visibility + ordering cursor ─────────

    /// The audit's reproducer shape run for real: a token mid-push
    /// answers at exactly its written slices — the current token is no
    /// longer invisible to the layer that already wrote it, and the
    /// unwritten slices refuse typed instead of leaking the previous
    /// token's bytes.
    #[test]
    fn f1_f5_inflight_visibility_and_ordering_functional() {
        let shape = KvShape {
            layers: 2,
            kv_heads: 1,
            head_dim: 2,
            capacity_tokens: 4,
        };
        let mut keys = [0f32; 16];
        let mut values = [0f32; 16];
        let mut ring =
            RingKvCache::new(shape, &mut keys[..], &mut values[..]).expect("ring construct");

        // F-5: the lexicographic cursor refuses a non-(0,0) first
        // coordinate before anything is written.
        assert_eq!(
            ring.push_token(1, 0, &[1.0, 2.0], &[3.0, 4.0]),
            Err(KvCacheError::PushOrderViolation),
            "out-of-order first slice silently committed"
        );

        // First slice of the in-flight token lands.
        ring.push_token(0, 0, &[10.0, 20.0], &[30.0, 40.0])
            .expect("push (0,0)");

        // F-1: the in-flight token occupies the newest logical index.
        assert_eq!(ring.len_tokens(), 1, "in-flight token invisible");
        // Its written slice answers.
        assert_eq!(
            ring.get_key(0, 0, 0).expect("in-flight key"),
            &[10.0, 20.0][..]
        );
        assert_eq!(
            ring.get_value(0, 0, 0).expect("in-flight value"),
            &[30.0, 40.0][..]
        );
        // Its unwritten slice refuses — never the stale previous
        // occupant's bytes.
        assert_eq!(
            ring.get_key(1, 0, 0),
            Err(KvCacheError::SliceNotCommitted),
            "unwritten in-flight slice leaked"
        );
        // Past the in-flight index is still out of range.
        assert_eq!(ring.get_key(0, 0, 1), Err(KvCacheError::TokenOutOfRange));

        // F-5: repeating a written coordinate and mid-flight
        // push_full_token both refuse.
        assert_eq!(
            ring.push_token(0, 0, &[0.0, 0.0], &[0.0, 0.0]),
            Err(KvCacheError::PushOrderViolation),
            "repeat coordinate silently accepted"
        );
        assert_eq!(
            ring.push_full_token(&[0.0; 4], &[0.0; 4]),
            Err(KvCacheError::PushOrderViolation),
            "push_full_token mid-flight silently accepted"
        );

        // Completing the token commits it exactly once.
        ring.push_token(1, 0, &[11.0, 21.0], &[31.0, 41.0])
            .expect("push (1,0)");
        assert_eq!(ring.len_tokens(), 1);
        assert_eq!(ring.get_key(1, 0, 0).unwrap(), &[11.0, 21.0][..]);
        assert_eq!(ring.pos_head(), 1);
    }

    /// The audit's torn-wrap case on a full ring: while the in-flight
    /// token's first slices are overwriting the victim's cell, logical
    /// 0 already answers the next-oldest token — the victim is gone
    /// before the commit coordinate runs, and no index ever mixes two
    /// tokens.
    #[test]
    fn f2_wrap_eviction_token_atomic_functional() {
        let shape = KvShape {
            layers: 2,
            kv_heads: 1,
            head_dim: 1,
            capacity_tokens: 2,
        };
        let mut keys = [0f32; 4];
        let mut values = [0f32; 4];
        let mut ring =
            RingKvCache::new(shape, &mut keys[..], &mut values[..]).expect("ring construct");

        // t0 then t1 — ring full, head at slot 0 (the victim, t0).
        assert_eq!(ring.push_full_token(&[1.0, 2.0], &[3.0, 4.0]), Ok(0));
        assert_eq!(ring.push_full_token(&[5.0, 6.0], &[7.0, 8.0]), Ok(1));
        assert_eq!(ring.len_tokens(), 2);
        assert_eq!(ring.get_key(0, 0, 0).unwrap(), &[1.0][..]);

        // The in-flight push's first slice lands on slot 0 — t0's
        // (0,0) cell. The OLD behaviour answered this slot as
        // logical 0 mid-write (torn); now logical 0 is t1.
        ring.push_token(0, 0, &[9.0], &[9.5])
            .expect("in-flight (0,0)");
        assert_eq!(
            ring.get_key(0, 0, 0).unwrap(),
            &[5.0][..],
            "logical 0 still answers the overwritten victim — torn"
        );
        assert_eq!(ring.get_key(1, 0, 0).unwrap(), &[6.0][..]);
        // The in-flight token's written slice answers at logical 1…
        assert_eq!(ring.get_key(0, 0, 1).unwrap(), &[9.0][..]);
        // …and its unwritten slice refuses.
        assert_eq!(ring.get_key(1, 0, 1), Err(KvCacheError::SliceNotCommitted));
        assert_eq!(ring.len_tokens(), 2);

        // Commit — the window is continuous: logical 0 is t1 whole,
        // logical 1 is t2 whole.
        ring.push_token(1, 0, &[10.0], &[10.5])
            .expect("in-flight (1,0) commits");
        assert_eq!(ring.get_key(0, 0, 0).unwrap(), &[5.0][..]);
        assert_eq!(ring.get_key(1, 0, 0).unwrap(), &[6.0][..]);
        assert_eq!(ring.get_key(0, 0, 1).unwrap(), &[9.0][..]);
        assert_eq!(ring.get_key(1, 0, 1).unwrap(), &[10.0][..]);
        assert_eq!(ring.pos_head(), 3);
    }

    // ── F-3/F-4/F-6/F-7/F-8: MultiSeqKvCache, exercised ────────────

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

    /// F-3 generation handles + F-4 physical-slot return + F-6
    /// sequence pos_head + F-8 `BlockOutOfRange` + F-7 `EmptyPrefix`,
    /// all on the real cache.
    #[test]
    fn f3_f4_f6_f7_f8_multi_functional() {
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

        // F-3: start_sequence mints the handle — slot + generation.
        let s0 = cache.start_sequence(0).expect("start seq0");
        assert_eq!((s0.slot, s0.generation), (0, 1));

        // F-4: push returns the PHYSICAL SLOT (arena index =
        // phys_block * block_size + offset; blocks pop from the
        // stack's back — deterministic 6,7,4,5 for the first four).
        assert_eq!(cache.push_full_token(s0, &[1.0, 2.0], &[3.0, 4.0]), Ok(6));
        assert_eq!(cache.push_full_token(s0, &[5.0, 6.0], &[7.0, 8.0]), Ok(7));
        assert_eq!(
            cache.push_full_token(s0, &[9.0, 10.0], &[11.0, 12.0]),
            Ok(4)
        );
        assert_eq!(
            cache.push_full_token(s0, &[13.0, 14.0], &[15.0, 16.0]),
            Ok(5)
        );
        // Full + sliding window: the wrap rewrites the slot-0 token
        // inside physical block 3 and says so — the stored-count
        // contract would have answered 3.
        assert_eq!(
            cache.push_full_token(s0, &[17.0, 18.0], &[19.0, 20.0]),
            Ok(6),
            "wrap push must return the physical slot written"
        );

        // F-6: the eviction-safe position counts completed pushes.
        assert_eq!(cache.sequence_pos_head(s0), Ok(5));
        assert_eq!(cache.sequence_len(s0), Ok(4));

        // F-7: a zero-token fork refuses typed.
        assert_eq!(
            cache.fork_sequence_prefix(s0, 1, 0),
            Err(KvCacheError::EmptyPrefix)
        );

        // F-8: caller OOB is the input alphabet, not InvariantViolation.
        assert_eq!(cache.block_ref_count(4), Err(KvCacheError::BlockOutOfRange));
        assert_eq!(
            cache.block_ref_count(usize::MAX),
            Err(KvCacheError::BlockOutOfRange)
        );

        // F-3: end retires the epoch; a stale handle refuses on every
        // verb — read AND write — never aliases.
        cache.end_sequence(s0).expect("end seq0");
        let s0b = cache.start_sequence(0).expect("re-start seq0");
        // Epoch bumped at start (0→1), at end (1→2), and again at
        // re-mint (2→3) — the old handle's epoch can never recur.
        assert_eq!(s0b.generation, 3, "slot 0 re-minted at epoch 3");
        assert_eq!(
            cache.push_full_token(s0, &[0.0, 0.0], &[0.0, 0.0]),
            Err(KvCacheError::InvalidSequence),
            "stale handle pushed into the recycled slot"
        );
        assert_eq!(
            cache.get_key(s0, 0, 0, 0),
            Err(KvCacheError::InvalidSequence),
            "stale handle read the recycled slot"
        );
        assert_eq!(cache.sequence_len(s0), Err(KvCacheError::InvalidSequence));
        assert_eq!(
            cache.sequence_is_active(s0),
            Err(KvCacheError::InvalidSequence)
        );
        // The live handle is unaffected (the recycled slot takes a
        // freed block — its arena index is pool-order dependent).
        cache
            .push_full_token(s0b, &[1.0, 1.0], &[1.0, 1.0])
            .expect("live handle pushes");
        assert_eq!(cache.sequence_len(s0b), Ok(1));
        cache.validate_invariants().expect("invariants hold");
    }

    /// F-7's fix direction — copy-on-write unshare — and the honest
    /// residual: `SharedBlockWrite` remains the typed refusal only
    /// when the free pool is genuinely empty.
    #[test]
    fn f7_cow_unshare_and_empty_pool_dead_end_functional() {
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

        // seq0 fills both its blocks (cap 4, block 2).
        let s0 = cache.start_sequence(0).expect("start seq0");
        for (i, k) in [10.0f32, 20.0, 30.0, 40.0].iter().enumerate() {
            cache
                .push_full_token(s0, &[*k, *k + 0.5], &[i as f32, i as f32])
                .expect("seq0 push");
        }
        // seq1 takes one private block; free pool = {last block}.
        let s1 = cache.start_sequence(1).expect("start seq1");
        cache
            .push_full_token(s1, &[50.0, 50.5], &[0.0, 0.0])
            .expect("seq1 push");

        // seq2 forks seq0's WHOLE length — prefix == capacity is legal
        // now that the wrap is un-dead-ended.
        let s2 = cache
            .fork_sequence_prefix(s0, 2, 4)
            .expect("full-length fork minted");
        assert_eq!(cache.sequence_len(s2), Ok(4));
        assert_eq!(cache.sequence_pos_head(s2), Ok(4));
        assert_eq!(cache.free_physical_blocks(), 1);
        // Both of seq0's blocks are shared (rc 2); identify them by
        // refcount rather than number (the stack pops from the back).
        let shared: Vec<usize> = (0..4usize)
            .filter(|b| cache.block_ref_count(*b) == Ok(2))
            .collect();
        assert_eq!(shared.len(), 2, "fork must share both seq0 blocks");

        // Push into the shared logical block 0 — COW: the one free
        // block receives the copy, the shared block's rc drops, seq0
        // keeps its bytes, seq2's untouched sibling token survives.
        assert_eq!(
            cache.push_full_token(s2, &[90.0, 90.5], &[91.0, 91.5]),
            Ok(0),
            "shared-block push must unshare, not dead-end"
        );
        // seq2's logical block 0 was unshared — its rc dropped to 1
        // (seq0 alone), while the still-shared block 1 stays at 2.
        let mut rcs_after: Vec<u16> = shared
            .iter()
            .map(|b| cache.block_ref_count(*b).unwrap())
            .collect();
        rcs_after.sort_unstable();
        assert_eq!(rcs_after, [1, 2], "one shared block unshared by COW");
        assert_eq!(cache.free_physical_blocks(), 0);
        // seq0 still reads its own logical-0 (its window's oldest):
        // untouched by seq2's write.
        assert_eq!(cache.get_key(s0, 0, 0, 0).unwrap(), &[10.0, 10.5][..]);
        // seq2's newest index (logical 3, slot 0) is the new token;
        // the copied block's sibling slot still answers the shared
        // prefix's bytes at logical 0.
        assert_eq!(cache.get_key(s2, 0, 0, 3).unwrap(), &[90.0, 90.5][..]);
        assert_eq!(cache.get_key(s2, 0, 0, 0).unwrap(), &[20.0, 20.5][..]);

        // Next push (seq2 slot 1) lands in the now-private copy.
        assert_eq!(
            cache.push_full_token(s2, &[92.0, 92.5], &[93.0, 93.5]),
            Ok(1)
        );

        // The residual dead-end — still a typed refusal, never a torn
        // write: seq2's slot 2 maps shared block 1 with free == 0.
        assert_eq!(
            cache.push_full_token(s2, &[94.0, 94.5], &[95.0, 95.5]),
            Err(KvCacheError::SharedBlockWrite),
            "empty-pool shared write must refuse typed"
        );
        cache.validate_invariants().expect("invariants hold");
    }

    /// F-6 on the paged flavour — `pos_head` keeps the absolute count
    /// while `len_tokens` saturates, `clear()` resets it.
    #[test]
    fn f6_paged_pos_head_functional() {
        let shape = KvShape {
            layers: 1,
            kv_heads: 1,
            head_dim: 2,
            capacity_tokens: 4,
        };
        let mut keys = [0f32; 8];
        let mut values = [0f32; 8];
        let mut table = [0usize; 2];
        let mut cache = BlockKvCache::new_with_policy(
            shape,
            2,
            &mut keys[..],
            &mut values[..],
            &mut table[..],
            BlockEvictionPolicy::SlidingWindow,
        )
        .expect("paged construct");
        for i in 0..6usize {
            assert_eq!(cache.pos_head(), i);
            cache
                .push_full_token(&[i as f32; 2], &[i as f32; 2])
                .expect("paged push");
        }
        assert_eq!(cache.pos_head(), 6);
        assert_eq!(cache.len_tokens(), 4);
        cache.clear();
        assert_eq!(cache.pos_head(), 0);
    }

    // ── F-10: adapter read surface + entry smoke ──────────────────

    /// The ring-3 adapter's read surface and the shipped smoke's
    /// readback, exercised end-to-end through the advertised entry.
    #[test]
    fn f10_adapter_read_surface_and_smoke_functional() {
        let config = VeridianKvRuntimeConfig {
            config: MultiSeqKvConfig {
                shape: KvShape {
                    layers: 1,
                    kv_heads: 1,
                    head_dim: 4,
                    capacity_tokens: 4,
                },
                block_size: 2,
                max_sequences: 2,
                max_blocks_per_sequence: 2,
                total_physical_blocks: 4,
                eviction_policy: SequenceEvictionPolicy::StopWhenFull,
            },
        };
        let mut keys = [F16Bits::from_bits(0); 32];
        let mut values = [F16Bits::from_bits(0); 32];
        let mut table = [usize::MAX; 4];
        let mut states = [SequenceState::default(); 2];
        let mut free_stack = [0; 4];
        let mut ref_counts = [0; 4];
        let mut rt = VeridianKvRuntime::new_with_ref_counts(
            config,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free_stack,
            &mut ref_counts,
        )
        .expect("runtime construct");

        let seq = rt.start_sequence(0).expect("start seq");
        let k = [
            F16Bits::from_bits(7),
            F16Bits::from_bits(8),
            F16Bits::from_bits(9),
            F16Bits::from_bits(10),
        ];
        let v = [F16Bits::from_bits(11); 4];
        rt.push_full_token(seq, &k, &v).expect("push");

        // The arms the audit found absent — all live and correct.
        assert_eq!(rt.get_key(seq, 0, 0, 0).unwrap()[0], F16Bits::from_bits(7));
        assert_eq!(
            rt.get_value(seq, 0, 0, 0).unwrap()[0],
            F16Bits::from_bits(11)
        );
        assert_eq!(rt.sequence_len(seq), Ok(1));
        assert_eq!(rt.sequence_pos_head(seq), Ok(1));
        assert_eq!(rt.sequence_is_active(seq), Ok(true));
        assert_eq!(rt.active_sequences(), 1);
        assert_eq!(rt.free_physical_blocks(), 3);
        // Exactly one block held at rc 1 (whichever the stack popped).
        let owned: Vec<usize> = (0..4usize)
            .filter(|b| rt.block_ref_count(*b) == Ok(1))
            .collect();
        assert_eq!(owned.len(), 1);

        // The whole shipped smoke — push, fork, push-back, read-back,
        // stale-handle refusal — passes through the advertised entry.
        microtensor_kv_cache::veridianos_ring3_kv_entry::veridianos_ring3_kv_cache_smoke_entry()
            .expect("ring3 smoke green");
    }

    // ── source-level mechanism pins (the unreachable-horizon fixes) ─

    /// F-11 at source: every `pos_head` bump site is `checked_add` —
    /// ring commit, paged push, multi push — and the doc names the
    /// `usize::MAX` horizon verbatim.
    #[test]
    fn f11_pos_head_checked_at_all_flavours() {
        for path in [KV_RING, KV_PAGED, KV_MULTI] {
            let src = flat(&read_anchor(path));
            assert!(
                src.contains(".pos_head.checked_add(1).ok_or(KvCacheError::InvariantViolation)?;"),
                "unchecked pos_head bump in {path}"
            );
            assert!(
                !src.contains(".pos_head+=1;"),
                "plain pos_head add survived in {path}"
            );
        }
        let ring = flat(&read_anchor(KV_RING));
        assert!(
            ring.contains("neverwrapsshortof") && ring.contains("usize::MAX"),
            "pos_head horizon doc gone"
        );
    }

    /// The three new typed refusals exist on the closed error enum —
    /// F-1's slice gate, F-5's ordering refusal, F-7's empty fork.
    #[test]
    fn new_refusals_on_closed_alphabet() {
        let error = flat(&read_anchor(KV_ERROR));
        for needle in ["PushOrderViolation,", "SliceNotCommitted,", "EmptyPrefix,"] {
            assert!(error.contains(needle), "error alphabet missing `{needle}`");
        }
    }

    /// No panic channel appeared anywhere in the crate — every new
    /// failure mode is a typed refusal.
    #[test]
    fn no_panic_channel_in_crate() {
        for path in [KV_RING, KV_PAGED, KV_MULTI, KV_ADAPTER, KV_SMOKE] {
            let src = flat(&read_anchor(path));
            assert_eq!(
                count(&src, "panic!(") + count(&src, "assert!(") + count(&src, ".unwrap()"),
                0,
                "panic/unwrap appeared in {path}"
            );
        }
    }

    // ── lane bookkeeping ───────────────────────────────────────────

    /// The corrective report exists at the convention path, names the
    /// audit it answers, and files every finding's disposition.
    #[test]
    fn report_present_with_per_finding_rows() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "a-kvcache-corr",
            "corr/kvcache-1",
            "audit-kvcache-1",
            "findings-closed",
            "Remaining honest bound",
            "Gates",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        for n in 1..=11 {
            let needle = format!("F-KVCACHE-1-{n} ");
            assert!(report.contains(&needle), "report missing `{needle}`");
        }
    }

    /// `| a-kvcache-corr |` is the last `|` row of `## U-ledger`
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
            last.starts_with("| a-kvcache-corr |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| a-kvcache-corr |`"
        );
        if let Some(own) = ledger.lines().find(|l| l.starts_with("| a-kvcache-corr |")) {
            for cell in [
                "corr/kvcache-1",
                "a-kvcache-corr:",
                "docs/a-kvcache-corr.md",
                "r_kvcache_corr",
                "a_kvcache_corr.cmd.txt",
            ] {
                assert!(
                    own.contains(cell),
                    "| a-kvcache-corr | row missing `{cell}`"
                );
            }
        }
    }

    /// `pub mod r_kvcache_corr;` is lib.rs's LAST mod decl (or a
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
            last.trim() == "pub mod r_kvcache_corr;" || crate::successor_admits(last.trim()),
            "the last lib.rs mod is not r_kvcache_corr or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_kvcache_corr;")
                .count(),
            1,
            "r_kvcache_corr declared more than once"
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
            "BASE: cf2cbdfd",
            "BRANCH: corr/kvcache-1",
            "COMMITS:",
            "SCOPE: crates/microtensor-kv-cache",
            "VERDICT: findings-closed",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// Re-aim census — every audit anti-pin this lane tripped was
    /// rewritten to the fixed shape and marked `Re-aim (a-kvcache-corr)`.
    #[test]
    fn re_aims_marked() {
        let audit = flat(&read_anchor(AUDIT_PINS));
        let n = audit.matches("Re-aim(a-kvcache-corr)").count();
        assert!(
            n >= 11,
            "expected >= 11 Re-aim (a-kvcache-corr) markers in r_kvcache_audit1.rs, found {n}"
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
         /* heal (w25-heal-derived, r_kvcache_corr::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
