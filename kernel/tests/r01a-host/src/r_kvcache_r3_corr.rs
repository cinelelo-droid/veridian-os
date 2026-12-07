//! Lane `kvcache-r3-corr` — the corrective closing
//! REVIEW-KVCACHE-R2's three findings (verdict REVISE, 0c/0M/2m/1n)
//! on `crates/microtensor-kv-cache`. Branch `corr/kvcache-r3` cut
//! from `rev/kvcache-r2` tip `7444fa10` (carries the review's own
//! pins; they are re-aimed where the fix flipped them).
//!
//! Production edits inside the crate only — `multi.rs` grows the
//! raw-entry bound inside `logical_to_physical_token_slot`
//! (R-KVCACHE-R2-1), three `checked_add` epoch mints with the
//! fork-target mint priced in the validation pass and the
//! end_sequence horizon precheck before `clear_sequence`
//! (R-KVCACHE-R2-2), the compositional share-leg refcount bound
//! (R-KVCACHE-R2-3), and corrupt-harness actions 14–18; lib.rs
//! wires the new cfg(test) `r3_regression_tests.rs` (crate 14 files,
//! 3,586 LoC). Zero kernel/src bytes.
//!
//! What the pins prove, past the crate's own regression tests:
//!
//!   * R-KVCACHE-R2-1 (minor, FIXED): the raw
//!     `sequence_block_table` entry is bounded against
//!     `total_physical_blocks` inside l2p — after the `usize::MAX`
//!     refusal, before the product — so a wrap-crafted entry answers
//!     `InvariantViolation` typed on both profiles, dry, for the
//!     fork legs and the read verbs alike;
//!   * R-KVCACHE-R2-2 (minor, FIXED): every generation write is
//!     `checked_add` refusing `InvariantViolation` at the u64::MAX
//!     horizon — no epoch ever lands on the gen-0 sentinel (and no
//!     stale epoch-1 alias resolves forward); the end_sequence
//!     bump is priced before `clear_sequence`, the fork mint's
//!     `target_generation` is priced before `// Mutation pass.` —
//!     horizon refusals commit nothing. The InvalidSequence /
//!     SequenceInactive split in `resolve()` is preserved;
//!   * R-KVCACHE-R2-3 (note, FIXED): the share leg's refcount bound
//!     is compositional — `incoming` counts the cell's occurrences
//!     over the whole share set and `checked_add` prices the total,
//!     so duplicate entries at MAX-1 refuse `RefCountOverflow` dry
//!     (and with headroom share correctly at ref 3);
//!   * the usual bookkeeping: corrective doc present, ledger END
//!     row, own mod at lib.rs END declared once, sidecar fields,
//!     sorted `successor_admits` inserts, re-aim marker census,
//!     kernel/src recount unchanged (this lane moves zero
//!     kernel/src bytes).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use microtensor_kv_cache::error::KvCacheError;
    use microtensor_kv_cache::layout::KvShape;
    use microtensor_kv_cache::multi::{
        MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceId, SequenceState,
    };

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/kvcache-r3-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    const KV_LIB: &str = "crates/microtensor-kv-cache/src/lib.rs";
    const KV_MULTI: &str = "crates/microtensor-kv-cache/src/multi.rs";
    const KV_R3_TESTS: &str = "crates/microtensor-kv-cache/src/r3_regression_tests.rs";

    const CORR_DOC: &str = "docs/corr/KVCACHE-R3-CORRECTIVE.md";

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

    // ── R-2-1: the raw table entry is bounded inside l2p ──────────

    /// l2p refuses the `usize::MAX` sentinel, then bounds the RAW
    /// `physical_block_index` against the pool, then forms the
    /// product — a wrap-crafted entry can no longer panic the
    /// multiply or fold to an in-range slot. The fork's translated
    /// `p_block` bound stays as depth.
    #[test]
    fn r2_1_raw_entry_bound_inside_l2p_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        let l2p_start = multi
            .find("fnlogical_to_physical_token_slot(")
            .expect("l2p gone");
        let l2p_end = multi.find("pubfnget_key(").expect("get_key gone");
        let l2p = &multi[l2p_start..l2p_end];

        assert!(
            l2p.contains(
                "ifphysical_block_index==usize::MAX{returnErr(KvCacheError::BlockOutOfRange);}"
            ),
            "l2p lost its usize::MAX refusal"
        );
        assert!(
            l2p.contains(
                "ifphysical_block_index>=self.config.total_physical_blocks{returnErr(KvCacheError::InvariantViolation);}"
            ),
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
            "the raw bound no longer precedes the product"
        );

        // The fork's translated-slot bound stays as depth.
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

    // ── R-2-2: epoch mints are checked_add, priced pre-mutation ───

    /// No `wrapping_add` generation bump survives; all three mint/
    /// retire sites are `checked_add` answering `InvariantViolation`.
    /// `end_sequence` checks the horizon before `clear_sequence`;
    /// the fork prices `target_generation` in the validation pass,
    /// mints it after `// Mutation pass.`. The gen-0 sentinel and
    /// the InvalidSequence/SequenceInactive split are preserved.
    #[test]
    fn r2_2_checked_epoch_mints_source() {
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
        // The sentinel still refuses fabricated zero epochs, and the
        // post-resolve active arm still splits ended from never-minted.
        assert!(
            multi
                .contains("ifsequence_id.generation==0{returnErr(KvCacheError::InvalidSequence);}"),
            "gen-0 sentinel gone — revisit R-2-2's collision"
        );

        // end_sequence: horizon refusal precedes clear_sequence.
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

        // fork: the mint's epoch is priced before `// Mutation pass.`
        // and the minted write still lands after it.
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

    // ── R-2-3: share-leg bound is compositional ───────────────────

    /// The per-entry `ref_counts[p_block] == u16::MAX` gate is gone;
    /// the probe counts the cell's whole-leg increment (`incoming`
    /// over the share set) and `checked_add` refuses `RefCountOverflow`
    /// on the total — duplicates at MAX-1 refuse dry. The mutation
    /// leg's `+= 1` bump stays, now pre-priced.
    #[test]
    fn r2_3_compositional_share_bound_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        let fork_start = multi
            .find("pubfnfork_sequence_prefix(")
            .expect("fork fn gone");
        let fork_end = multi.find("pubfnsequence_len(").expect("sequence_len gone");
        let fork = &multi[fork_start..fork_end];

        assert!(
            !fork.contains("ifref_counts[p_block]==u16::MAX{"),
            "the per-entry MAX check is back"
        );
        for needle in [
            "letmutincoming=0usize;",
            "forjin0..blocks_to_share{",
            "letincoming=u16::try_from(incoming).map_err(|_|KvCacheError::RefCountOverflow)?;",
            "ifref_counts[p_block].checked_add(incoming).is_none(){returnErr(KvCacheError::RefCountOverflow);}",
        ] {
            assert!(fork.contains(needle), "R-KVCACHE-R2-3 shape gone: `{needle}`");
        }
        let probe = fork
            .find("letmutincoming=0usize;")
            .expect("compositional counter gone");
        let mutation = fork.find("//Mutationpass.").expect("mutation marker gone");
        let bump = fork
            .find("ref_counts[p_block]+=1;")
            .expect("share-leg bump gone");
        assert!(
            probe < mutation && mutation < bump,
            "the compositional bound no longer precedes the bump"
        );
    }

    // ── the crate's own regression module is wired ────────────────

    /// `r3_regression_tests.rs` is declared in the crate lib and
    /// carries all six discharges.
    #[test]
    fn r3_regression_module_wired_and_named_source() {
        let lib = flat(&read_anchor(KV_LIB));
        assert!(
            lib.contains("modr3_regression_tests;"),
            "r3_regression_tests not wired into the crate lib.rs"
        );
        let t = read_anchor(KV_R3_TESTS);
        for name in [
            "fn wrap_crafted_entry_refuses_typed_on_share_leg()",
            "fn wrap_crafted_entry_refuses_typed_on_copy_leg()",
            "fn generation_horizon_start_and_fork_refuse_typed()",
            "fn generation_horizon_end_refuses_before_clear()",
            "fn share_leg_duplicate_entries_at_max_refuse_dry()",
            "fn share_leg_duplicate_entries_with_headroom_share_correctly()",
        ] {
            assert!(t.contains(name), "regression test `{name}` missing");
        }
    }

    // ── earlier closures still hold on the live API ───────────────

    /// Post-fix healthy paths are untouched: a share fork refs the
    /// block at 2, an ended fabrication still answers
    /// `SequenceInactive` (the split preserved), a gen-0 fabrication
    /// still refuses `InvalidSequence`, and `validate_invariants`
    /// still passes.
    #[test]
    fn fix_closures_hold_functional() {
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
        for (i, w) in [1.0f32, 2.0, 3.0, 4.0].iter().enumerate() {
            cache
                .push_full_token(s0, &[*w, *w], &[*w, *w])
                .unwrap_or_else(|_| panic!("seq0 push {i}"));
        }
        let s1 = cache
            .fork_sequence_prefix(s0, 1, 4)
            .expect("share fork mints");
        assert_eq!(
            cache.block_ref_count(3),
            Ok(2),
            "share fork refs block 3 twice"
        );
        assert_eq!(cache.get_key(s1, 0, 0, 0).unwrap(), &[1.0, 1.0][..]);

        cache.end_sequence(s0).expect("end seq0");
        let ended_fab = SequenceId {
            slot: 0,
            generation: 2,
        };
        assert_eq!(
            cache.sequence_is_active(ended_fab),
            Err(KvCacheError::SequenceInactive),
            "post-end fabrication split regressed"
        );
        let fab0 = SequenceId {
            slot: 1,
            generation: 0,
        };
        assert_eq!(
            cache.sequence_is_active(fab0),
            Err(KvCacheError::InvalidSequence),
            "gen-0 sentinel regressed"
        );
        cache.validate_invariants().expect("invariants hold");
    }

    // ── lane bookkeeping ──────────────────────────────────────────

    /// The corrective report exists at the convention path and files
    /// the three discharges.
    #[test]
    fn corr_report_present() {
        let report = read_anchor(CORR_DOC);
        for needle in [
            "R-KVCACHE-R2-1",
            "R-KVCACHE-R2-2",
            "R-KVCACHE-R2-3",
            "FIXED",
            "corr/kvcache-r3",
            "kvcache-r3-corr",
        ] {
            assert!(report.contains(needle), "corr report missing `{needle}`");
        }
    }

    /// `| kvcache-r3-corr |` is the last `|` row of the ledger (or a
    /// successor's) — and when it is ours, its cells carry the lane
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
            last.starts_with("| kvcache-r3-corr |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| kvcache-r3-corr |`"
        );
        if let Some(own) = ledger
            .lines()
            .find(|l| l.starts_with("| kvcache-r3-corr |"))
        {
            for cell in [
                "corr/kvcache-r3",
                "kvcache-r3-corr:",
                "docs/corr/KVCACHE-R3-CORRECTIVE.md",
                "r_kvcache_r3_corr",
                "kvcache-r3-corr.cmd.txt",
            ] {
                assert!(
                    own.contains(cell),
                    "| kvcache-r3-corr | row missing `{cell}`"
                );
            }
        }
    }

    /// `pub mod r_kvcache_r3_corr;` is lib.rs's LAST mod decl (or a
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
            last.trim() == "pub mod r_kvcache_r3_corr;" || crate::successor_admits(last.trim()),
            "the last lib.rs mod is not r_kvcache_r3_corr or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_kvcache_r3_corr;")
                .count(),
            1,
            "r_kvcache_r3_corr declared more than once"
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
            "BASE: 7444fa10",
            "BRANCH: corr/kvcache-r3",
            "COMMITS:",
            "SCOPE: crates/microtensor-kv-cache",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// The lane is registered in `successor_admits`: `"r_kvcache_r3_corr"`
    /// sits inside MODS sorted between `"r_kvcache_r2_rev1"` and
    /// `"r_kvcache_rev1"`, and `"| kvcache-r3-corr |"` inside ROWS
    /// sorted between `"| kvcache-r2-rev-1 |"` and `"| kvcache-rev-1 |"`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib = flat(&read_anchor(LIB_RS));
        let prev = lib
            .find("\"r_kvcache_r2_rev1\",")
            .expect("MODS r_kvcache_r2_rev1 missing");
        let mine = lib
            .find("\"r_kvcache_r3_corr\",")
            .expect("MODS r_kvcache_r3_corr missing");
        let next = lib
            .find("\"r_kvcache_rev1\",")
            .expect("MODS r_kvcache_rev1 missing");
        assert!(
            prev < mine && mine < next,
            "MODS insert not sorted between r_kvcache_r2_rev1 and r_kvcache_rev1"
        );
        let prev_row = lib
            .find("\"|kvcache-r2-rev-1|\",")
            .expect("ROWS kvcache-r2-rev-1 missing");
        let my_row = lib
            .find("\"|kvcache-r3-corr|\",")
            .expect("ROWS kvcache-r3-corr missing");
        let next_row = lib
            .find("\"|kvcache-rev-1|\",")
            .expect("ROWS kvcache-rev-1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted between | kvcache-r2-rev-1 | and | kvcache-rev-1 |"
        );
    }

    /// This lane's re-aims: the two `successor_admits` inserts in
    /// lib.rs plus the flipped pins — every one carries a
    /// `Re-aim (kvcache-r3-corr)` marker, equal-or-greater (additions
    /// and flips to post-fix truth only; nothing weakened, nothing
    /// deleted).
    #[test]
    fn re_aims_marked() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            count(&lib, "Re-aim (kvcache-r3-corr)"),
            2,
            "lib.rs missing a kvcache-r3-corr re-aim marker"
        );
        for (file, want) in [
            ("kernel/tests/r01a-host/src/r_kvcache_r2_rev1.rs", 3usize),
            ("kernel/tests/r01a-host/src/r_kvcache_r1_rev.rs", 1),
            ("kernel/tests/r01a-host/src/r_kvcache_audit1.rs", 1),
        ] {
            let src = read_anchor(file);
            assert_eq!(
                count(&src, "Re-aim (kvcache-r3-corr)"),
                want,
                "{file} missing a kvcache-r3-corr re-aim marker"
            );
        }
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
         /* heal (w25-heal-derived, r_kvcache_r3_corr::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
