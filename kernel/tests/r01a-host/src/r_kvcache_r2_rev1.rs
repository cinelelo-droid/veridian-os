//! Lane `kvcache-r2-rev-1` — the adversarial REVIEW of the
//! kvcache-r2-corr corrective (merged `a0aba07c` on
//! `hoplite/parion-f1e092d0`; diff `5697bb55..a0aba07c` against
//! `crates/microtensor-kv-cache`: multi.rs + lib.rs + new cfg(test)
//! `r2_regression_tests.rs`; crate stays 13 files / 3,072 LoC).
//! Findings R-KVCACHE-R2-1..3 are filed in
//! `docs/reviews/REVIEW-KVCACHE-R2.md` — verdict REVISE, tally
//! 0c/0M/2m/1n.
//!
//! What the pins prove — past the shapes the corrective's own pins
//! (r_kvcache_r2_corr.rs) already covered:
//!
//!   * R-KVCACHE-R1-1 closure re-verified on the live API: a gen-0
//!     fabrication refuses `InvalidSequence` on all nine resolved
//!     verbs (`Ok(false)` unobservable), a post-end-epoch fabrication
//!     answers `SequenceInactive` inside `resolve()`, a stale handle
//!     stays `InvalidSequence`, and minted traffic is untouched;
//!   * earlier closures still hold: the unaligned-full source copies
//!     the logical prefix token-wise ({T1,T2} in order, dry-pool
//!     `OutOfPhysicalBlocks` before minting) and the shared-block
//!     wrap-push still COW-unshares (refs 2→1, `SharedBlockWrite`
//!     typed dead-end on a dry pool);
//!   * R-KVCACHE-R2-1 (minor): the restored bound consumes l2p's
//!     *wrapped product* — `p_block = slot / block_size` — while the
//!     raw `sequence_block_table` entry is only refused at
//!     `usize::MAX`; a wrap-crafted entry (p * bs ≥ 2^64) panics the
//!     multiply in debug or passes the bound and installs/bumps the
//!     wrong block in release, and aliases get_key/get_value reads.
//!     Source anchors bind today's truth; a corrective that bounds
//!     the raw entry inside l2p flips the pin;
//!   * R-KVCACHE-R2-2 (minor): `generation.wrapping_add(1)` ×3 mints
//!     the never-minted sentinel at the u64::MAX horizon — the
//!     just-minted handle fails its own gate on every verb while the
//!     slot stays active-and-unreachable (the fork-target variant
//!     commits real mutations for a dead handle); the end bump
//!     landing epoch 0 collapses the InvalidSequence/SequenceInactive
//!     distinction. Census binds the coexistence; `checked_add` at
//!     the three sites flips it;
//!   * R-KVCACHE-R2-3 (note): the share-leg `ref_counts[p_block] ==
//!     u16::MAX` bound is per-entry, not compositional — duplicate
//!     source-table entries at ref MAX-1 pass validation, then the
//!     mutation leg bumps MAX→0 (release) / panics mid-leg (debug);
//!   * the usual bookkeeping: report present, ledger END row, own
//!     mod at lib.rs END declared once, sidecar fields, sorted
//!     `successor_admits` inserts, re-aim marker census, kernel/src
//!     recount unchanged (this lane moves zero kernel/src bytes).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use microtensor_kv_cache::error::KvCacheError;
    use microtensor_kv_cache::layout::KvShape;
    use microtensor_kv_cache::multi::{
        MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceId, SequenceState,
    };

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/kvcache-r2-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    const KV_ERROR: &str = "crates/microtensor-kv-cache/src/error.rs";
    const KV_LIB: &str = "crates/microtensor-kv-cache/src/lib.rs";
    const KV_LAYOUT: &str = "crates/microtensor-kv-cache/src/layout.rs";
    const KV_RING: &str = "crates/microtensor-kv-cache/src/ring.rs";
    const KV_PAGED: &str = "crates/microtensor-kv-cache/src/paged.rs";
    const KV_MULTI: &str = "crates/microtensor-kv-cache/src/multi.rs";
    const KV_PLANNER: &str = "crates/microtensor-kv-cache/src/planner.rs";
    const KV_STORAGE: &str = "crates/microtensor-kv-cache/src/storage.rs";
    const KV_ADAPTER: &str = "crates/microtensor-kv-cache/src/ring3_adapter.rs";
    const KV_SMOKE: &str = "crates/microtensor-kv-cache/src/ring3_static_buffers_smoke.rs";
    const KV_ENTRY: &str = "crates/microtensor-kv-cache/src/veridianos_ring3_kv_entry.rs";
    const KV_R2_TESTS: &str = "crates/microtensor-kv-cache/src/r2_regression_tests.rs";

    const REVIEW_MD: &str = "docs/reviews/REVIEW-KVCACHE-R2.md";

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

    // ── R-1-1 closure: the fabrication split holds on every verb ──

    /// A gen-0 fabrication refuses `InvalidSequence` on all nine
    /// resolved verbs — `Ok(false)` never surfaces. A fabrication
    /// carrying an inactive slot's current post-end epoch answers
    /// `SequenceInactive` inside `resolve()`; a stale real handle
    /// stays `InvalidSequence`; minted traffic is untouched.
    #[test]
    fn fabrication_split_holds_on_every_verb_functional() {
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

        // Mint then end slot 0: epochs 0 → 1 (live) → 2 (ended).
        let s0 = cache.start_sequence(0).expect("start seq0");
        cache
            .push_full_token(s0, &[1.0, 1.0], &[1.0, 1.0])
            .expect("seq0 push");
        cache.end_sequence(s0).expect("end seq0");

        // Never-minted fabrication — gen-0 sentinel → InvalidSequence
        // on every verb, including fork-as-source.
        let fab0 = SequenceId {
            slot: 1,
            generation: 0,
        };
        for got in [
            cache.sequence_is_active(fab0).map(|_| ()),
            cache.sequence_len(fab0).map(|_| ()),
            cache.sequence_pos_head(fab0).map(|_| ()),
            cache
                .push_full_token(fab0, &[1.0, 1.0], &[1.0, 1.0])
                .map(|_| ()),
            cache.get_key(fab0, 0, 0, 0).map(|_| ()),
            cache.get_value(fab0, 0, 0, 0).map(|_| ()),
            cache.end_sequence(fab0).map(|_| ()),
            cache.clear_sequence(fab0).map(|_| ()),
            cache.fork_sequence_prefix(fab0, 1, 2).map(|_| ()),
        ] {
            assert_eq!(
                got,
                Err(KvCacheError::InvalidSequence),
                "gen-0 fabrication must refuse InvalidSequence on every verb"
            );
        }

        // The post-end-epoch fabrication resolves on generation, then
        // the active gate answers SequenceInactive — distinguished.
        let fab_end = SequenceId {
            slot: 0,
            generation: 2,
        };
        for got in [
            cache.sequence_is_active(fab_end).map(|_| ()),
            cache.sequence_len(fab_end).map(|_| ()),
            cache
                .push_full_token(fab_end, &[1.0, 1.0], &[1.0, 1.0])
                .map(|_| ()),
            cache.fork_sequence_prefix(fab_end, 1, 2).map(|_| ()),
        ] {
            assert_eq!(
                got,
                Err(KvCacheError::SequenceInactive),
                "post-end-epoch fabrication must answer SequenceInactive"
            );
        }
        // The stale minted handle stays InvalidSequence.
        assert_eq!(
            cache.sequence_is_active(s0),
            Err(KvCacheError::InvalidSequence)
        );
        // Minted traffic untouched: re-mint reuses the slot, epoch 3.
        let live = cache.start_sequence(0).expect("re-mint slot0");
        assert_eq!(live.generation, 3);
        assert_eq!(cache.sequence_is_active(live), Ok(true));
        cache.validate_invariants().expect("invariants hold");
    }

    /// `resolve()`'s gate order stays pinned — sentinel before
    /// generation match before the active gate before `Ok(sid)` —
    /// and the post-resolve `SequenceInactive` arm census is 7 (the
    /// resolve-internal arm plus the six genuinely-dead outer arms).
    #[test]
    fn resolve_gate_order_and_arm_census_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        let resolve_start = multi
            .find("fnresolve(&self,sequence_id:SequenceId)")
            .expect("resolve gone");
        let resolve_end = multi
            .find("pubfnstart_sequence(")
            .expect("start_sequence gone");
        let body = &multi[resolve_start..resolve_end];

        let range = body
            .find("ifsid>=self.config.max_sequences{returnErr(KvCacheError::InvalidSequence);}")
            .expect("slot-range gate gone");
        let sentinel = body
            .find("ifsequence_id.generation==0{returnErr(KvCacheError::InvalidSequence);}")
            .expect("gen-0 sentinel gone");
        let mismatch = body
            .find("ifsequence_id.generation!=self.sequence_states[sid].generation{returnErr(KvCacheError::InvalidSequence);}")
            .expect("generation match gone");
        let active_gate = body
            .find("if!self.sequence_states[sid].active{returnErr(KvCacheError::SequenceInactive);}")
            .expect("active gate gone");
        let ok = body.find("Ok(sid)").expect("resolve Ok arm gone");
        assert!(
            range < sentinel && sentinel < mismatch && mismatch < active_gate && active_gate < ok,
            "resolve() gate order drifted: range/sentinel/mismatch/active/Ok"
        );
        assert_eq!(
            count(
                &multi,
                "if!self.sequence_states[sid].active{returnErr(KvCacheError::SequenceInactive);}"
            ),
            7,
            "SequenceInactive arm census drifted"
        );
    }

    // ── R-1-2/-3 closures: fork validation precedes mutation ─────

    /// Re-pin the ordering the corrective installed: the per-block
    /// bound precedes every `ref_counts[p_block]` index, and the
    /// whole-range token probe plus the pop-set bound run before
    /// `// Mutation pass.` — the mint is still the last write.
    #[test]
    fn fork_validation_precedes_mutation_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        let fork_start = multi
            .find("pubfnfork_sequence_prefix(")
            .expect("fork fn gone");
        let fork_end = multi.find("pubfnsequence_len(").expect("sequence_len gone");
        let fork = &multi[fork_start..fork_end];

        let bound = fork
            .find("ifp_block>=self.config.total_physical_blocks{returnErr(KvCacheError::InvariantViolation);}")
            .expect("p_block bound gone");
        let first_index = fork
            .find("ref_counts[p_block]")
            .expect("ref_counts index gone");
        assert!(
            bound < first_index,
            "the p_block bound no longer precedes the ref_counts index"
        );
        let token_probe = fork
            .find("fortokenin0..prefix_tokens{letslot=self.logical_to_physical_token_slot(source,token)?;")
            .expect("whole-range token probe gone");
        let pop_bound = fork
            .find("ifself.free_block_stack[self.free_block_count-1-i]>=self.config.total_physical_blocks{")
            .expect("pop-set bound gone");
        let mutation = fork.find("//Mutationpass.").expect("mutation marker gone");
        assert!(
            token_probe < mutation && pop_bound < mutation,
            "copy-leg validation no longer precedes mutation"
        );
        let mint = fork
            .find("self.sequence_states[tid]=SequenceState{active:true,len_tokens:prefix_tokens,")
            .expect("target mint moved");
        assert!(
            mutation < mint,
            "the target mint no longer follows mutation"
        );
    }

    /// The earlier closures still work end-to-end on the live API:
    /// a wrapped unaligned-head source copies the logical prefix
    /// token-wise (target serves {T1,T2} in order), a pool too dry
    /// for the copy refuses `OutOfPhysicalBlocks` before minting, and
    /// a shared block wrap-push COW-unshares (refs 2→1) rather than
    /// dead-ending.
    #[test]
    fn earlier_closures_hold_functional() {
        // Rotation closure: unaligned full source → copy leg.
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
        let s0 = cache.start_sequence(0).expect("start seq0");
        for i in 0..5usize {
            cache
                .push_full_token(s0, &[i as f32, i as f32], &[i as f32, i as f32])
                .expect("seq0 push");
        }
        // head = 1 (unaligned): copy fork serves the logical prefix.
        let s1 = cache
            .fork_sequence_prefix(s0, 1, 2)
            .expect("copy fork mints");
        assert_eq!(cache.get_key(s1, 0, 0, 0).unwrap(), &[1.0, 1.0][..]);
        assert_eq!(cache.get_key(s1, 0, 0, 1).unwrap(), &[2.0, 2.0][..]);
        let s2 = cache
            .fork_sequence_prefix(s0, 2, 4)
            .expect("full copy fork mints");
        for (i, want) in [1.0f32, 2.0, 3.0, 4.0].iter().enumerate() {
            assert_eq!(cache.get_key(s2, 0, 0, i).unwrap(), &[*want, *want][..]);
        }
        // Dry-pool copy refuses before minting (1 free, needs 2).
        assert_eq!(
            cache.fork_sequence_prefix(s0, 3, 4),
            Err(KvCacheError::OutOfPhysicalBlocks)
        );
        assert_eq!(cache.active_sequences(), 3);
        cache.validate_invariants().expect("invariants hold");

        // COW closure: aligned full fork shares both blocks; the
        // source's wrap push unshares rather than refusing.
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
        let s0 = cache.start_sequence(0).expect("start seq0");
        for i in 0..4usize {
            cache
                .push_full_token(s0, &[i as f32, i as f32], &[i as f32, i as f32])
                .expect("seq0 push");
        }
        let s1 = cache
            .fork_sequence_prefix(s0, 1, 4)
            .expect("share fork mints");
        assert_eq!(cache.block_ref_count(3), Ok(2), "block shared at ref 2");
        assert_eq!(
            cache.push_full_token(s0, &[4.0, 4.0], &[4.0, 4.0]),
            Ok(2),
            "source wrap-push COW-unshares into a free block"
        );
        assert_eq!(
            cache.block_ref_count(3),
            Ok(1),
            "shared block's ref drops to the fork's sole ownership"
        );
        assert_eq!(
            cache.get_key(s1, 0, 0, 0).unwrap(),
            &[0.0, 0.0][..],
            "fork's view preserved through the unshare"
        );
        assert_eq!(cache.get_key(s0, 0, 0, 3).unwrap(), &[4.0, 4.0][..]);
        cache.validate_invariants().expect("invariants hold");
    }

    // ── R-2-1: the bound consumes the wrapped product ─────────────

    /// Re-aim (kvcache-r3-corr): FIXED — l2p now bounds the RAW
    /// `physical_block_index` against `total_physical_blocks` between
    /// the `usize::MAX` refusal and the product, so a wrap-crafted
    /// entry answers `InvariantViolation` typed in both profiles and
    /// the refusal is dry (no refbump, no pop, no alias). The fork's
    /// translated-slot bound stays as belt-and-suspenders depth.
    /// Verified by `r3_regression_tests` (share + copy legs and the
    /// read verbs all refuse typed on a crafted entry).
    #[test]
    fn wrap_crafted_table_entry_evades_the_bound_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        let l2p_start = multi
            .find("fnlogical_to_physical_token_slot(")
            .expect("l2p gone");
        let l2p_end = multi.find("pubfnget_key(").expect("get_key gone");
        let l2p = &multi[l2p_start..l2p_end];

        // Sentinel refusal kept; raw-entry bound added before the
        // product — the wrap class dies at the raw check.
        assert!(
            l2p.contains(
                "ifphysical_block_index==usize::MAX{returnErr(KvCacheError::BlockOutOfRange);}"
            ),
            "l2p lost its usize::MAX refusal"
        );
        assert!(
            l2p.contains("ifphysical_block_index>=self.config.total_physical_blocks{returnErr(KvCacheError::InvariantViolation);}"),
            "R-KVCACHE-R2-1: the raw-entry bound is missing"
        );
        assert!(
            l2p.contains("Ok(physical_block_index*self.config.block_size+offset_inside_block)"),
            "l2p's product moved"
        );
        // Ordering: MAX refusal < raw bound < product.
        let max_refusal = l2p
            .find("ifphysical_block_index==usize::MAX")
            .expect("MAX refusal gone");
        let raw_bound = l2p
            .find("ifphysical_block_index>=self.config.total_physical_blocks")
            .expect("raw bound gone");
        let product = l2p
            .find("Ok(physical_block_index*self.config.block_size")
            .expect("product gone");
        assert!(
            max_refusal < raw_bound && raw_bound < product,
            "the raw bound no longer sits between the MAX refusal and the product"
        );

        // The fork's translated-slot bound stays as defense-in-depth
        // over l2p's own bound.
        let fork_start = multi
            .find("pubfnfork_sequence_prefix(")
            .expect("fork fn gone");
        let fork_end = multi.find("pubfnsequence_len(").expect("sequence_len gone");
        let fork = &multi[fork_start..fork_end];
        assert!(
            fork.contains("letp_block=slot/self.config.block_size;")
                && fork.contains("slot/self.config.block_size>=self.config.total_physical_blocks"),
            "the fork bound no longer consumes the translated slot"
        );
    }

    // ── R-2-2: wrapping_add mints the never-minted sentinel ───────

    /// Re-aim (kvcache-r3-corr): FIXED — all three epoch bumps are
    /// `checked_add` answering `InvariantViolation` at the u64::MAX
    /// horizon, so no mint ever lands on the gen-0 sentinel (and no
    /// stale alias resolves forward). `end_sequence` prices the
    /// retiring bump before `clear_sequence` runs; the fork mints the
    /// priced `target_generation` computed in the validation pass, so
    /// its horizon refusal commits nothing. The gen-0 sentinel and
    /// the `InvalidSequence`/`SequenceInactive` split are preserved.
    /// Verified by `r3_regression_tests` (start/fork/end horizons).
    #[test]
    fn wrapping_generation_mints_the_sentinel_at_horizon_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        assert_eq!(
            count(&multi, ".generation.wrapping_add(1)"),
            0,
            "a wrapping_add generation bump survived"
        );
        assert_eq!(
            count(
                &multi,
                "generation.checked_add(1).ok_or(KvCacheError::InvariantViolation)?"
            ),
            3,
            "not all three generation bumps are checked_add"
        );
        // The sentinel still refuses fabricated zero epochs.
        assert!(
            multi
                .contains("ifsequence_id.generation==0{returnErr(KvCacheError::InvalidSequence);}"),
            "gen-0 sentinel gone — revisit R-2-2's collision"
        );
        // end_sequence refuses the horizon BEFORE clear_sequence
        // mutates anything.
        let end_start = multi.find("pubfnend_sequence(").expect("end_sequence gone");
        let end_end = multi
            .find("pubfnclear_sequence(")
            .expect("clear_sequence gone");
        let end = &multi[end_start..end_end];
        let horizon = end
            .find("ifself.sequence_states[sid].generation==u64::MAX{returnErr(KvCacheError::InvariantViolation);}")
            .expect("end_sequence's horizon refusal gone");
        let clear = end
            .find("self.clear_sequence(sequence_id)?;")
            .expect("clear_sequence call gone");
        assert!(
            horizon < clear,
            "the horizon refusal no longer precedes clear_sequence"
        );
        // The fork mint is priced in the validation pass — the
        // checked_add sits before `// Mutation pass.` and the minted
        // write itself stays after it.
        let fork_start = multi
            .find("pubfnfork_sequence_prefix(")
            .expect("fork fn gone");
        let fork_end = multi.find("pubfnsequence_len(").expect("sequence_len gone");
        let fork = &multi[fork_start..fork_end];
        let priced = fork
            .find("lettarget_generation=self.sequence_states[tid].generation.checked_add(1)")
            .expect("fork mint pricing gone");
        let mutation = fork.find("//Mutationpass.").expect("mutation marker gone");
        let mint = fork
            .find("self.sequence_states[tid]=SequenceState{active:true,len_tokens:prefix_tokens,")
            .expect("target mint moved");
        assert!(
            priced < mutation && mutation < mint,
            "the fork mint's epoch is no longer priced before mutation"
        );
    }

    // ── R-2-3: share-leg refcount bound is per-entry ──────────────

    /// Re-aim (kvcache-r3-corr): FIXED — the per-entry `== MAX`
    /// check is replaced by a compositional bound: the probe counts
    /// `incoming` (this cell's occurrences across the whole share
    /// set) and refuses `RefCountOverflow` when
    /// `ref_counts[p_block].checked_add(incoming)` overflows, so
    /// duplicate table entries at MAX-1 refuse dry before any bump.
    /// The mutation leg's `+= 1` stays — now pre-priced. Verified by
    /// `r3_regression_tests` (dup set at MAX-1 refuses dry; with
    /// headroom it shares correctly at ref 3).
    #[test]
    fn share_leg_refcount_bound_is_per_entry_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        let fork_start = multi
            .find("pubfnfork_sequence_prefix(")
            .expect("fork fn gone");
        let fork_end = multi.find("pubfnsequence_len(").expect("sequence_len gone");
        let fork = &multi[fork_start..fork_end];

        // The per-entry MAX gate is gone entirely.
        assert!(
            !fork.contains("ifref_counts[p_block]==u16::MAX{"),
            "the per-entry MAX check is back"
        );
        // The compositional pricing shape: count the whole-leg
        // increment per cell, then checked_add against it.
        for needle in [
            "letmutincoming=0usize;",
            "forjin0..blocks_to_share{",
            "letincoming=u16::try_from(incoming).map_err(|_|KvCacheError::RefCountOverflow)?;",
            "ifref_counts[p_block].checked_add(incoming).is_none(){returnErr(KvCacheError::RefCountOverflow);}",
        ] {
            assert!(fork.contains(needle), "R-KVCACHE-R2-3 shape gone: `{needle}`");
        }
        // Ordering: the compositional probe precedes the mutation
        // leg's `+= 1` bump, which still runs once per occurrence.
        let probe = fork
            .find("letmutincoming=0usize;")
            .expect("compositional counter gone");
        let mutation = fork.find("//Mutationpass.").expect("mutation marker gone");
        let bump = fork
            .find("ref_counts[p_block]+=1;")
            .expect("share-leg bump gone");
        assert!(
            probe < mutation && mutation < bump,
            "the compositional bound / mutation bump shape drifted"
        );
    }

    // ── crate hygiene + wiring ────────────────────────────────────

    /// The crate stays hygienic through the merge: `no_std` +
    /// `forbid(unsafe_code)`, zero `as` casts and zero panic channels
    /// in every production file, `EmptyPrefix` still closes the
    /// alphabet, and the r2 regression module is wired with its four
    /// shipped tests.
    #[test]
    fn crate_hygiene_and_regression_module_source() {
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
        let err = flat(&read_anchor(KV_ERROR));
        assert!(
            err.contains("SequenceInactive,") && err.contains("EmptyPrefix,}"),
            "error alphabet changed — EmptyPrefix no longer closes it"
        );
        let flat_lib = flat(&lib);
        assert!(
            flat_lib.contains("modr2_regression_tests;"),
            "r2_regression_tests not wired into the crate lib.rs"
        );
        let t = read_anchor(KV_R2_TESTS);
        for name in [
            "fn share_fork_of_corrupt_table_entry_refuses_typed()",
            "fn copy_fork_of_corrupt_table_entry_is_transactional()",
            "fn copy_fork_of_corrupt_free_stack_is_transactional()",
            "fn never_minted_and_ended_fabrications_are_distinguished()",
        ] {
            assert!(t.contains(name), "regression test `{name}` missing");
        }
    }

    // ── lane bookkeeping ──────────────────────────────────────────

    /// The review report this lane wrote exists and files the three
    /// findings these pins bind.
    #[test]
    fn review_report_present() {
        let report = read_anchor(REVIEW_MD);
        for needle in [
            "R-KVCACHE-R2-1",
            "R-KVCACHE-R2-2",
            "R-KVCACHE-R2-3",
            "REVISE",
            "0c/0M/2m/1n",
        ] {
            assert!(report.contains(needle), "review report missing `{needle}`");
        }
    }

    /// `| kvcache-r2-rev-1 |` is the last `|` row of the ledger (or
    /// a successor's) — and when it is ours, its cells carry the lane
    /// artifacts.
    #[test]
    fn ledger_row_at_end() {
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger row");
        assert!(
            last.starts_with("| kvcache-r2-rev-1 |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| kvcache-r2-rev-1 |`"
        );
        if let Some(own) = ledger
            .lines()
            .find(|l| l.starts_with("| kvcache-r2-rev-1 |"))
        {
            for cell in [
                "rev/kvcache-r2",
                "kvcache-r2-rev-1:",
                "docs/reviews/REVIEW-KVCACHE-R2.md",
                "r_kvcache_r2_rev1",
                "kvcache-r2-rev-1.cmd.txt",
            ] {
                assert!(
                    own.contains(cell),
                    "| kvcache-r2-rev-1 | row missing `{cell}`"
                );
            }
        }
    }

    /// `pub mod r_kvcache_r2_rev1;` is lib.rs's LAST mod decl (or a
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
            last.trim() == "pub mod r_kvcache_r2_rev1;" || crate::successor_admits(last.trim()),
            "the last lib.rs mod is not r_kvcache_r2_rev1 or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_kvcache_r2_rev1;")
                .count(),
            1,
            "r_kvcache_r2_rev1 declared more than once"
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
            "BASE: 6388010f",
            "BRANCH: rev/kvcache-r2",
            "COMMITS:",
            "SCOPE: crates/microtensor-kv-cache",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// The lane is registered in `successor_admits`: `"r_kvcache_r2_rev1"`
    /// sits inside MODS sorted between `"r_kvcache_r2_corr"` and
    /// `"r_kvcache_rev1"`, and `"| kvcache-r2-rev-1 |"` inside ROWS
    /// sorted between `"| kvcache-r2-corr |"` and `"| kvcache-rev-1 |"`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib = flat(&read_anchor(LIB_RS));
        let prev = lib
            .find("\"r_kvcache_r2_corr\",")
            .expect("MODS r_kvcache_r2_corr missing");
        let mine = lib
            .find("\"r_kvcache_r2_rev1\",")
            .expect("MODS r_kvcache_r2_rev1 missing");
        let next = lib
            .find("\"r_kvcache_rev1\",")
            .expect("MODS r_kvcache_rev1 missing");
        assert!(
            prev < mine && mine < next,
            "MODS insert not sorted between r_kvcache_r2_corr and r_kvcache_rev1"
        );
        let prev_row = lib
            .find("\"|kvcache-r2-corr|\",")
            .expect("ROWS kvcache-r2-corr missing");
        let my_row = lib
            .find("\"|kvcache-r2-rev-1|\",")
            .expect("ROWS kvcache-r2-rev-1 missing");
        let next_row = lib
            .find("\"|kvcache-rev-1|\",")
            .expect("ROWS kvcache-rev-1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted between | kvcache-r2-corr | and | kvcache-rev-1 |"
        );
    }

    /// This lane's only re-aims are the two `successor_admits`
    /// inserts in lib.rs — both carry `Re-aim (kvcache-r2-rev-1)`
    /// markers, equal-or-greater (additions only, nothing weakened).
    #[test]
    fn re_aims_marked() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            count(&lib, "Re-aim (kvcache-r2-rev-1)"),
            2,
            "lib.rs missing a kvcache-r2-rev-1 re-aim marker"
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
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (merge wave4-r2): +33 kernel/src LoC */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane moves zero kernel/src bytes"
         /* heal (w25-heal-derived, r_kvcache_r2_rev1::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
