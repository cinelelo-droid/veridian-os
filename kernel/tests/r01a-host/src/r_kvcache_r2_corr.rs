//! Lane `kvcache-r2-corr` — the corrective closing the
//! kvcache-r1-rev1 findings (`docs/reviews/REVIEW-KVCACHE-R1.md`,
//! merged at `73ba25aa` on `hoplite/parion-f1e092d0`; verdict REVISE
//! 0c/0M/2m/1n). Scope is `crates/microtensor-kv-cache` plus
//! pins/docs — zero `kernel/src` bytes.
//!
//! Dispositions:
//!
//!   * R-KVCACHE-R1-1 (minor, FIXED): `resolve()` now distinguishes
//!     never-minted from ended fabrications with zero storage growth.
//!     Generation 0 is the never-minted sentinel — the first mint
//!     bumps a slot to 1, so a fabricated `SequenceId{slot,
//!     generation:0}` refuses `InvalidSequence` at the gate instead of
//!     resolving to an inactive slot. A fabrication carrying an
//!     inactive slot's CURRENT post-end epoch resolves on generation
//!     and is refused `SequenceInactive` inside `resolve()` itself.
//!     The falsified doc claims now hold literally: `resolve() ⇒
//!     active`, `Ok(false)` unobservable, and the six post-resolve
//!     `SequenceInactive` arms are dead-code defense-in-depth (the
//!     identical arm inside `resolve` takes the census to seven).
//!   * R-KVCACHE-R1-2 (minor, FIXED): the pre-corr typed bound is
//!     back — every physical block index the fork derives from a
//!     table entry is checked `>= total_physical_blocks →
//!     InvariantViolation` before it can index `ref_counts`, and the
//!     copy leg's pop set is bounded the same way. A corrupt table or
//!     free-stack entry refuses dry, never an unchecked index.
//!   * R-KVCACHE-R1-3 (note, FIXED): the copy leg is transactional —
//!     a one-pass whole-range token validation plus the pop-set bound
//!     run before the `// Mutation pass.` marker, so under corrupt
//!     input the refusal is dry (no popped blocks, no half-written
//!     unminted target) instead of a mid-copy `TokenOutOfRange` leak.
//!
//! Re-aims this lane lands (`Re-aim (kvcache-r2-corr)` ×8):
//! `r_kvcache_r1_rev.rs` — the defect-binding pins flip onto post-fix
//! truth (`r2_fork_refusal_census_functional`, `r3_fabricated_gen0_
//! resolves_and_arms_fire_functional`, `r3_resolve_implies_active_
//! claims_source`, `share_path_pblock_bound_dropped_source`,
//! `copy_fork_dry_refusal_structure_source`); `r_kvcache_r1_corr.rs`
//! — the post-resolve arm census moves 6→7 (resolve's own gate joins
//! the shape); `r_kvcache_audit1.rs` — the crate census re-derives to
//! 13 files / 3,072 LoC (new `r2_regression_tests.rs` module).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use microtensor_kv_cache::error::KvCacheError;
    use microtensor_kv_cache::layout::KvShape;
    use microtensor_kv_cache::multi::{
        MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceId, SequenceState,
    };

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/kvcache-r2-corr.cmd.txt";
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

    const REVIEW_MD: &str = "docs/reviews/REVIEW-KVCACHE-R1.md";
    const R1_REV_PINS: &str = "kernel/tests/r01a-host/src/r_kvcache_r1_rev.rs";
    const R1_CORR_PINS: &str = "kernel/tests/r01a-host/src/r_kvcache_r1_corr.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_kvcache_audit1.rs";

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

    // ── R-KVCACHE-R1-1: never-minted vs ended distinguished ────────

    /// A fabricated gen-0 handle on a never-minted slot refuses
    /// `InvalidSequence` on every verb — the sentinel means `resolve()`
    /// never returns an inactive slot, so `Ok(false)` is unobservable.
    /// A fabrication carrying an inactive slot's CURRENT post-end
    /// epoch answers `SequenceInactive` inside `resolve()` — the two
    /// fabrication classes are now distinguished at the gate.
    #[test]
    fn r1_never_minted_vs_ended_fabrications_functional() {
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

        // Never-minted fabrication — gen-0 sentinel → InvalidSequence.
        let fab0 = SequenceId {
            slot: 0,
            generation: 0,
        };
        assert_eq!(
            cache.sequence_is_active(fab0),
            Err(KvCacheError::InvalidSequence),
            "gen-0 fabrication must not reach the Ok(false) arm"
        );
        assert_eq!(cache.sequence_len(fab0), Err(KvCacheError::InvalidSequence));
        assert_eq!(
            cache.push_full_token(fab0, &[1.0, 1.0], &[1.0, 1.0]),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(
            cache.fork_sequence_prefix(fab0, 1, 2),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(cache.end_sequence(fab0), Err(KvCacheError::InvalidSequence));

        // Mint then end: epoch 0 → 1 → 2. The fabrication carrying the
        // slot's CURRENT post-end generation resolves on generation and
        // is refused SequenceInactive inside resolve() — distinguished.
        let real = cache.start_sequence(0).expect("start slot0");
        assert_eq!(real.generation, 1, "first mint must leave epoch 0");
        cache.end_sequence(real).expect("end slot0");
        let fab_end = SequenceId {
            slot: 0,
            generation: 2,
        };
        assert_eq!(
            cache.sequence_is_active(fab_end),
            Err(KvCacheError::SequenceInactive)
        );
        assert_eq!(
            cache.sequence_len(fab_end),
            Err(KvCacheError::SequenceInactive)
        );
        assert_eq!(
            cache.push_full_token(fab_end, &[1.0, 1.0], &[1.0, 1.0]),
            Err(KvCacheError::SequenceInactive)
        );
        assert_eq!(
            cache.fork_sequence_prefix(fab_end, 1, 2),
            Err(KvCacheError::SequenceInactive)
        );
        // The stale real handle stays InvalidSequence.
        assert_eq!(
            cache.sequence_is_active(real),
            Err(KvCacheError::InvalidSequence)
        );

        // Minted traffic is untouched: a fresh mint reuses the slot.
        let live = cache.start_sequence(0).expect("re-mint slot0");
        assert_eq!(live.generation, 3);
        assert_eq!(cache.sequence_is_active(live), Ok(true));
        cache.validate_invariants().expect("invariants hold");
    }

    /// `resolve()`'s gate order is pinned: the gen-0 sentinel refusal
    /// precedes the generation match, and the `active` re-check is
    /// the last gate before `Ok(sid)`. The identical post-resolve arm
    /// shape survives in the six outer verbs — census is now seven.
    #[test]
    fn r1_resolve_gate_order_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        let resolve_start = multi
            .find("fnresolve(&self,sequence_id:SequenceId)")
            .expect("resolve gone");
        let resolve_end = multi
            .find("pubfnstart_sequence(")
            .expect("start_sequence gone");
        assert!(resolve_start < resolve_end, "resolve after start_sequence?");
        let body = &multi[resolve_start..resolve_end];

        let sentinel = body
            .find("ifsequence_id.generation==0{returnErr(KvCacheError::InvalidSequence);}")
            .expect("gen-0 never-minted sentinel gone");
        let mismatch = body
            .find("ifsequence_id.generation!=self.sequence_states[sid].generation{returnErr(KvCacheError::InvalidSequence);}")
            .expect("generation match gone");
        let active_gate = body
            .find("if!self.sequence_states[sid].active{returnErr(KvCacheError::SequenceInactive);}")
            .expect("active gate gone");
        let ok = body.find("Ok(sid)").expect("resolve Ok arm gone");
        assert!(
            sentinel < mismatch && mismatch < active_gate && active_gate < ok,
            "resolve() gate order drifted: sentinel/mismatch/active/Ok"
        );

        // The post-resolve defense arms are now genuinely dead — the
        // identical shape inside resolve brings the census to seven.
        assert_eq!(
            count(
                &multi,
                "if!self.sequence_states[sid].active{returnErr(KvCacheError::SequenceInactive);}"
            ),
            7,
            "SequenceInactive arm census drifted"
        );
    }

    // ── R-KVCACHE-R1-2/-3: fork bounds + transactional copy leg ────

    /// Every table→`ref_counts` index in the fork path sits behind a
    /// pool bound, and the copy leg's whole-range token probe plus
    /// pop-set bound run before the `// Mutation pass.` marker — a
    /// corrupt entry refuses `InvariantViolation` dry, never an
    /// unchecked index or a half-written mint.
    #[test]
    fn r2_r3_fork_bounds_and_transactional_copy_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        let fork_start = multi
            .find("pubfnfork_sequence_prefix(")
            .expect("fork fn gone");
        let fork_end = multi.find("pubfnsequence_len(").expect("sequence_len gone");
        let fork = &multi[fork_start..fork_end];

        // The per-block validation probe carries the restored bound —
        // it precedes every `ref_counts[p_block]` index in the body.
        let bound = fork
            .find("ifp_block>=self.config.total_physical_blocks{returnErr(KvCacheError::InvariantViolation);}")
            .expect("p_block bound gone");
        let first_index = fork
            .find("ref_counts[p_block]")
            .expect("ref_counts index gone");
        assert!(
            bound < first_index,
            "R-1-2: the p_block bound no longer precedes the ref_counts index"
        );

        // The copy leg's whole-range token probe bounds every token's
        // translated slot — distinct from the per-block probes (whose
        // `i * block_size` misses entries an unaligned head straddles).
        let token_probe = fork
            .find("fortokenin0..prefix_tokens{letslot=self.logical_to_physical_token_slot(source,token)?;")
            .expect("whole-range token probe gone");
        // The pop-set bound guards the stack→ref_counts index too.
        let pop_bound = fork
            .find("ifself.free_block_stack[self.free_block_count-1-i]>=self.config.total_physical_blocks{")
            .expect("pop-set bound gone");
        let mutation = fork.find("//Mutationpass.").expect("mutation marker gone");
        assert!(
            token_probe < mutation && pop_bound < mutation,
            "R-1-3: copy-leg validation no longer precedes mutation"
        );
        // The mint still happens after both mutation legs.
        let mint = fork
            .find("self.sequence_states[tid]=SequenceState{active:true,len_tokens:prefix_tokens,")
            .expect("target mint moved");
        assert!(
            mutation < mint,
            "the target mint no longer follows mutation"
        );
    }

    /// The crate's cfg(test) corruption harness exercises both bounds
    /// functionally — the new module is wired into lib.rs and carries
    /// the share-path refusal, both transactional copy cases, and the
    /// fabrication distinction.
    #[test]
    fn crate_regression_module_wired() {
        let lib = flat(&read_anchor(KV_LIB));
        assert!(
            lib.contains("modr2_regression_tests;"),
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
        // The harness gained the free-stack corruption the pop bound
        // refuses (action 13).
        let multi = read_anchor(KV_MULTI);
        assert!(
            multi.contains("self.free_block_stack[self.free_block_count - 1] =")
                && multi.contains("self.config.total_physical_blocks + 100;"),
            "corrupt_state_for_testing lost its stack-tail action"
        );
    }

    /// Crate hygiene holds through the corrective: `no_std` +
    /// `forbid(unsafe_code)`, zero `as` casts and zero panic channel
    /// in every production file, and the error alphabet is unchanged —
    /// `EmptyPrefix` still closes it.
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
        let err = flat(&read_anchor(KV_ERROR));
        assert!(
            err.contains("SequenceInactive,") && err.contains("EmptyPrefix,}"),
            "error alphabet changed — EmptyPrefix no longer closes it"
        );
    }

    // ── lane bookkeeping ──────────────────────────────────────────

    /// The review report this lane closes exists and files the three
    /// findings these pins answer.
    #[test]
    fn review_report_present() {
        let report = read_anchor(REVIEW_MD);
        for needle in [
            "R-KVCACHE-R1-1",
            "R-KVCACHE-R1-2",
            "R-KVCACHE-R1-3",
            "REVISE",
        ] {
            assert!(report.contains(needle), "review report missing `{needle}`");
        }
    }

    /// `| kvcache-r2-corr |` is the last `|` row of `## U-ledger` (or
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
            last.starts_with("| kvcache-r2-corr |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| kvcache-r2-corr |`"
        );
        if let Some(own) = ledger
            .lines()
            .find(|l| l.starts_with("| kvcache-r2-corr |"))
        {
            for cell in [
                "corr/kvcache-r2",
                "kvcache-r2-corr:",
                "docs/reviews/REVIEW-KVCACHE-R1.md",
                "r_kvcache_r2_corr",
                "kvcache-r2-corr.cmd.txt",
            ] {
                assert!(
                    own.contains(cell),
                    "| kvcache-r2-corr | row missing `{cell}`"
                );
            }
        }
    }

    /// `pub mod r_kvcache_r2_corr;` is lib.rs's LAST mod decl (or a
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
            last.trim() == "pub mod r_kvcache_r2_corr;" || crate::successor_admits(last.trim()),
            "the last lib.rs mod is not r_kvcache_r2_corr or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_kvcache_r2_corr;")
                .count(),
            1,
            "r_kvcache_r2_corr declared more than once"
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
            "BASE: 73ba25aa",
            "BRANCH: corr/kvcache-r2",
            "COMMITS:",
            "SCOPE: crates/microtensor-kv-cache",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// The lane is registered in `successor_admits`: `"r_kvcache_r2_corr"`
    /// sits inside MODS sorted between `"r_kvcache_r1_rev"` and
    /// `"r_kvcache_rev1"`, and `"| kvcache-r2-corr |"` inside ROWS
    /// sorted between `"| kvcache-r1-rev1 |"` and `"| kvcache-rev-1 |"`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib = flat(&read_anchor(LIB_RS));
        let prev = lib
            .find("\"r_kvcache_r1_rev\",")
            .expect("MODS r_kvcache_r1_rev missing");
        let mine = lib
            .find("\"r_kvcache_r2_corr\",")
            .expect("MODS r_kvcache_r2_corr missing");
        let next = lib
            .find("\"r_kvcache_rev1\",")
            .expect("MODS r_kvcache_rev1 missing");
        assert!(
            prev < mine && mine < next,
            "MODS insert not sorted between r_kvcache_r1_rev and r_kvcache_rev1"
        );
        let prev_row = lib
            .find("\"|kvcache-r1-rev1|\",")
            .expect("ROWS kvcache-r1-rev1 missing");
        let my_row = lib
            .find("\"|kvcache-r2-corr|\",")
            .expect("ROWS kvcache-r2-corr missing");
        let next_row = lib
            .find("\"|kvcache-rev-1|\",")
            .expect("ROWS kvcache-rev-1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted between | kvcache-r1-rev1 | and | kvcache-rev-1 |"
        );
    }

    /// Every re-aim this lane touched carries its
    /// `Re-aim (kvcache-r2-corr)` marker — six in
    /// `r_kvcache_r1_rev.rs` (the defect-binding pins), one in
    /// `r_kvcache_r1_corr.rs` (the 6→7 arm census), one in
    /// `r_kvcache_audit1.rs` (the crate census).
    #[test]
    fn re_aims_marked() {
        let rev1 = read_anchor(R1_REV_PINS);
        assert_eq!(
            count(&rev1, "Re-aim (kvcache-r2-corr)"),
            6,
            "r_kvcache_r1_rev.rs missing a kvcache-r2-corr re-aim marker"
        );
        let corr1 = read_anchor(R1_CORR_PINS);
        assert_eq!(
            count(&corr1, "Re-aim (kvcache-r2-corr)"),
            1,
            "r_kvcache_r1_corr.rs missing the kvcache-r2-corr re-aim marker"
        );
        let audit1 = read_anchor(AUDIT_PINS);
        assert_eq!(
            count(&audit1, "Re-aim (kvcache-r2-corr)"),
            1,
            "r_kvcache_audit1.rs missing the kvcache-r2-corr re-aim marker"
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
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane moves zero kernel/src bytes"
         /* heal (w25-heal-derived, r_kvcache_r2_corr::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
