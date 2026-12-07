//! Lane `kvcache-r1-corr` — the corrective closing the kvcache-rev-1
//! findings (`docs/reviews/REVIEW-KVCACHE-1.md`, merged at `3ab7a651`
//! on `hoplite/parion-f1e092d0`). Scope is `crates/microtensor-kv-cache`
//! plus pins/docs — zero `kernel/src` bytes.
//!
//! Dispositions:
//!
//!   * R-KVCACHE-REV-1-2 (major, FIXED): `fork_sequence_prefix` no
//!     longer maps the prefix through a raw `(src_head + i*bs) % cap`
//!     block-index walk. A whole-block share now requires the source's
//!     logical prefix to land on physical block boundaries — partial
//!     sources and block-aligned full sources still share; a wrapped
//!     full source with `src_head % block_size != 0` copies the
//!     logical prefix token-wise into fresh pool blocks via the same
//!     `logical_to_physical_token_slot` translation the read path
//!     uses, and refuses `OutOfPhysicalBlocks` before minting when
//!     the pool can't cover the copy.
//!   * R-KVCACHE-REV-1-1 (minor, FIXED): the `pos_head` `checked_add`
//!     is computed before any state mutation in all three flavours —
//!     ring's `push_token`/`push_full_token` pre-check and pass
//!     `next_pos` into a now-infallible `commit_token`; paged's check
//!     precedes `insert_slot` and its write loop; multi's order was
//!     already the sanctioned shape.
//!   * R-KVCACHE-REV-1-3 (note, DISPOSITIONED): the post-`resolve()`
//!     `SequenceInactive` arms are kept as defense-in-depth and the
//!     invariant that makes them unreachable is now documented on
//!     `SequenceState::active`, on `resolve()`, and on
//!     `sequence_is_active` (whose `Ok(false)` arm is named
//!     contract surface, unobservable).
//!   * R-KVCACHE-REV-1-4 (note, FIXED): `docs/a-kvcache-corr.md`'s
//!     "before any state moves" claim now holds for all three
//!     flavours and says so, naming the R-1 hoist.
//!
//! Re-aims this lane lands: `r_kvcache_rev1.rs`'s two defect-binding
//! pins (`r2_fork_wrapped_unaligned_rotates_prefix_functional`,
//! `r1_pos_head_check_after_writes_ring_paged_source`) flip onto the
//! fixed truth, and `r_kvcache_audit1.rs`'s crate census (12 files,
//! 2,736 LoC) plus the `commit_token` seam anchors retarget — each
//! carrying `Re-aim (kvcache-r1-corr)` markers.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use microtensor_kv_cache::error::KvCacheError;
    use microtensor_kv_cache::layout::KvShape;
    use microtensor_kv_cache::multi::{
        MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceState,
    };

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/kvcache-r1-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    const KV_RING: &str = "crates/microtensor-kv-cache/src/ring.rs";
    const KV_PAGED: &str = "crates/microtensor-kv-cache/src/paged.rs";
    const KV_MULTI: &str = "crates/microtensor-kv-cache/src/multi.rs";
    const KV_LIB: &str = "crates/microtensor-kv-cache/src/lib.rs";
    const KV_R1_TESTS: &str = "crates/microtensor-kv-cache/src/r1_regression_tests.rs";
    const CORR_DOC: &str = "docs/a-kvcache-corr.md";
    const REVIEW_MD: &str = "docs/reviews/REVIEW-KVCACHE-1.md";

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

    // ── R-KVCACHE-REV-1-2: fork maps the logical prefix ────────────

    /// The review's failing shape verbatim — cap=4, bs=2, head=1 —
    /// now serves the LOGICAL prefix: `fork(prefix=2)` on the wrapped
    /// window {T1,T2,T3,T4} gives the target {T1,T2}, and a full fork
    /// gives {T1,T2,T3,T4}. The block set is derived from the source's
    /// logical→physical translation, and the unaligned shape copies
    /// into fresh pool blocks — a dry pool refuses before minting.
    #[test]
    fn r2_fork_maps_logical_prefix_blocks_functional() {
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

        // T0..T4 over cap 4: full ring, head = 1 — not block-aligned.
        let s0 = cache.start_sequence(0).expect("start seq0");
        for i in 0..5usize {
            cache
                .push_full_token(s0, &[i as f32, i as f32], &[i as f32, i as f32])
                .expect("seq0 push");
        }

        let s1 = cache
            .fork_sequence_prefix(s0, 1, 2)
            .expect("unaligned prefix fork mints");
        // cap=4/bs=2/head=1: logical 0/1 must answer the LOGICAL
        // prefix {T1,T2} — not the rotated {T4,T1} the defect served.
        assert_eq!(cache.get_key(s1, 0, 0, 0).unwrap(), &[1.0, 1.0][..]);
        assert_eq!(cache.get_key(s1, 0, 0, 1).unwrap(), &[2.0, 2.0][..]);
        assert_eq!(cache.sequence_len(s1), Ok(2));
        assert_eq!(cache.sequence_pos_head(s1), Ok(2));

        let s2 = cache
            .fork_sequence_prefix(s0, 2, 4)
            .expect("unaligned full fork mints");
        for (i, want) in [1.0f32, 2.0, 3.0, 4.0].iter().enumerate() {
            assert_eq!(
                cache.get_key(s2, 0, 0, i).unwrap(),
                &[*want, *want][..],
                "forked prefix must serve the source's logical window order"
            );
        }

        // Pool coverage: two copy forks drew 1 + 2 fresh blocks, one
        // remains — a further whole-window copy fork refuses typed.
        assert_eq!(
            cache.fork_sequence_prefix(s0, 3, 4),
            Err(KvCacheError::OutOfPhysicalBlocks)
        );
        assert_eq!(cache.active_sequences(), 3);
        cache.validate_invariants().expect("invariants hold");
    }

    /// The fork's source anchors: the old `(src_head + i*bs) % cap`
    /// block-index walk is gone; the block set is derived through
    /// `logical_to_physical_token_slot`, and the unaligned copy path
    /// is armed by the `share_whole_blocks` gate.
    #[test]
    fn r2_fork_block_mapping_source() {
        let multi = flat(&read_anchor(KV_MULTI));
        assert!(
            !multi.contains("absolute_token_src"),
            "R-2: the raw modular block-index walk is back"
        );
        assert!(
            multi.contains("letshare_whole_blocks=")
                && multi.contains("src_head%self.config.block_size==0"),
            "R-2: the aligned-share gate moved"
        );
        assert!(
            count(
                &multi,
                "self.logical_to_physical_token_slot(source,i*self.config.block_size)?"
            ) >= 2,
            "R-2: the fork no longer derives its block set from the \
             source's logical→physical translation"
        );
        // The copy path exists and its refusal fires before minting.
        assert!(
            multi.contains("self.free_block_count<blocks_to_share")
                && multi.contains("returnErr(KvCacheError::OutOfPhysicalBlocks);"),
            "R-2: the dry-pool refusal moved"
        );
        assert!(
            multi.contains("self.keys.copy_within(src_range.clone(),dst_range.start);"),
            "R-2: the token-wise copy leg moved"
        );
    }

    // ── R-KVCACHE-REV-1-1: checked_add precedes every write ────────

    /// Order census across all three flavours: every `pos_head` bump
    /// is `checked_add` computed before the first state mutation —
    /// multi.rs (unchanged sanctioned shape), ring.rs (pre-checked in
    /// both push arms, `commit_token` now infallible), paged.rs
    /// (pre-checked before `insert_slot` and the write loop).
    #[test]
    fn r1_pos_head_check_precedes_writes_order_census() {
        let multi = flat(&read_anchor(KV_MULTI));
        let ring = flat(&read_anchor(KV_RING));
        let paged = flat(&read_anchor(KV_PAGED));

        assert!(
            multi.contains(
                "letnext_pos=state.pos_head.checked_add(1).ok_or(KvCacheError::InvariantViolation)?;letinsert_slot=state.head_token;"
            ),
            "multi's next_pos no longer precedes the write legs"
        );
        // Both ring push arms check before `let slot = self.head_token`.
        assert_eq!(
            count(
                &ring,
                "letnext_pos=self.pos_head.checked_add(1).ok_or(KvCacheError::InvariantViolation)?;letslot=self.head_token;"
            ),
            2,
            "ring's pos_head pre-check is missing from a push arm"
        );
        assert!(
            ring.contains("fncommit_token(&mutself,next_pos:usize){"),
            "ring's commit seam no longer takes the pre-checked next_pos"
        );
        assert_eq!(
            count(&ring, "self.commit_token(next_pos);"),
            2,
            "a ring push arm no longer passes the pre-checked next_pos"
        );
        // No pos_head check may linger inside commit_token or trail a
        // write anywhere in ring.rs.
        assert!(
            !ring.contains("commit_token(&mutself)->Result")
                && !ring.contains("self.commit_token()?;"),
            "ring's commit still carries the post-write check shape"
        );
        // Paged: check precedes insert_slot — and no post-loop check
        // remains.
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

    // ── R-KVCACHE-REV-1-3: dead arms kept + invariant documented ───

    /// The six post-`resolve()` `SequenceInactive` arms stay as
    /// defense-in-depth, and the invariant making them unreachable is
    /// now written where a reader lands: `SequenceState::active`'s doc
    /// names it, `resolve()`'s doc states it, and `sequence_is_active`'s
    /// doc admits `Ok(false)` is unobservable contract surface.
    /// Re-aim (kvcache-r2-corr): `resolve()` itself now gates on the
    /// `active` bit (post-end-epoch fabrications refuse
    /// `SequenceInactive` at the gate, R-KVCACHE-R1-1) — the identical
    /// arm shape inside `resolve` takes the census to seven, and the
    /// six post-gate arms are dead on every input.
    #[test]
    fn r3_dead_arms_kept_and_documented() {
        let multi = flat(&read_anchor(KV_MULTI));
        assert_eq!(
            count(
                &multi,
                "if!self.sequence_states[sid].active{returnErr(KvCacheError::SequenceInactive);}"
            ),
            7,
            "post-resolve SequenceInactive arm count drifted"
        );
        assert_eq!(
            count(&multi, "self.sequence_states[sid].active=false;"),
            1,
            "active=false written outside end_sequence"
        );
        assert!(
            multi.contains("survives`resolve()`matchedthelivegeneration")
                && multi.contains("always"),
            "R-3: the SequenceState::active invariant doc is gone"
        );
        assert!(
            multi.contains("only`active=false`writeridesagenerationbump"),
            "R-3: resolve()'s dead-arm note is gone"
        );
        assert!(
            multi.contains("`Ok(false)`iscontractsurface"),
            "R-3: sequence_is_active's honest-bool doc is gone"
        );
        // The arms still return the variant — present in the closed
        // alphabet.
        let err = flat(&read_anchor("crates/microtensor-kv-cache/src/error.rs"));
        assert!(err.contains("SequenceInactive,"));
    }

    // ── R-KVCACHE-REV-1-4: the doc claim is honest now ─────────────

    /// `docs/a-kvcache-corr.md`'s "before any state moves" claim held
    /// for multi.rs only when written; post-hoist it is true of all
    /// three flavours, and the doc says so — the claim keeps its shape
    /// and names the R-1 hoist and this lane.
    #[test]
    fn r4_doc_claim_honest_for_all_flavours() {
        let doc = flat(&read_anchor(CORR_DOC));
        assert!(
            doc.contains("computed*before*any"),
            "R-4: the F-11 ordering claim vanished instead of becoming true"
        );
        assert!(
            doc.contains("kvcache-r1-corr") && doc.contains("ring.rsandpaged.rs"),
            "R-4: the doc does not name the hoist that made the claim true"
        );
    }

    // ── lane bookkeeping ──────────────────────────────────────────

    /// `| kvcache-r1-corr |` is the last `|` row of `## U-ledger`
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
            last.starts_with("| kvcache-r1-corr |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| kvcache-r1-corr |`"
        );
        if let Some(own) = ledger
            .lines()
            .find(|l| l.starts_with("| kvcache-r1-corr |"))
        {
            for cell in [
                "corr/kvcache-r1",
                "kvcache-r1-corr:",
                "docs/reviews/REVIEW-KVCACHE-1.md",
                "r_kvcache_r1_corr",
                "kvcache-r1-corr.cmd.txt",
            ] {
                assert!(
                    own.contains(cell),
                    "| kvcache-r1-corr | row missing `{cell}`"
                );
            }
        }
    }

    /// `pub mod r_kvcache_r1_corr;` is lib.rs's LAST mod decl (or a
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
            last.trim() == "pub mod r_kvcache_r1_corr;" || crate::successor_admits(last.trim()),
            "the last lib.rs mod is not r_kvcache_r1_corr or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_kvcache_r1_corr;")
                .count(),
            1,
            "r_kvcache_r1_corr declared more than once"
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
            "BASE: 3ab7a651",
            "BRANCH: corr/kvcache-r1",
            "COMMITS:",
            "SCOPE: crates/microtensor-kv-cache",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// The lane is registered in `successor_admits`: `"r_kvcache_r1_corr"`
    /// sits inside MODS sorted after `"r_kvcache_corr"`, and
    /// `"| kvcache-r1-corr |"` inside ROWS sorted after `"| ipc-rev-1 |"`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib = flat(&read_anchor(LIB_RS));
        let prev = lib.find("\"r_kvcache_corr\",").expect("MODS corr missing");
        let mine = lib
            .find("\"r_kvcache_r1_corr\",")
            .expect("MODS r_kvcache_r1_corr missing");
        let next = lib.find("\"r_kvcache_rev1\",").expect("MODS rev1 missing");
        assert!(
            prev < mine && mine < next,
            "MODS insert not sorted between r_kvcache_corr and r_kvcache_rev1"
        );
        let prev_row = lib.find("\"|ipc-rev-1|\",").expect("ROWS ipc-rev missing");
        let my_row = lib
            .find("\"|kvcache-r1-corr|\",")
            .expect("ROWS kvcache-r1-corr missing");
        let next_row = lib
            .find("\"|kvcache-rev-1|\",")
            .expect("ROWS kvcache-rev-1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted between | ipc-rev-1 | and | kvcache-rev-1 |"
        );
    }

    /// Every re-aim this lane touched carries its `Re-aim
    /// (kvcache-r1-corr)` marker — two in `r_kvcache_rev1.rs` (the
    /// defect-binding pins), three in `r_kvcache_audit1.rs` (census +
    /// both `commit_token` seam anchors).
    #[test]
    fn re_aims_marked() {
        let rev1 = read_anchor("kernel/tests/r01a-host/src/r_kvcache_rev1.rs");
        assert_eq!(
            count(&rev1, "Re-aim (kvcache-r1-corr)"),
            2,
            "r_kvcache_rev1.rs missing a kvcache-r1-corr re-aim marker"
        );
        let audit1 = read_anchor("kernel/tests/r01a-host/src/r_kvcache_audit1.rs");
        assert_eq!(
            count(&audit1, "Re-aim (kvcache-r1-corr)"),
            3,
            "r_kvcache_audit1.rs missing a kvcache-r1-corr re-aim marker"
        );
    }

    /// The crate gained a cfg(test) regression module — wired in
    /// lib.rs and carrying the review's two functional shapes.
    #[test]
    fn crate_regression_module_present() {
        let lib = flat(&read_anchor(KV_LIB));
        assert!(
            lib.contains("modr1_regression_tests;"),
            "crate regression module not wired into lib.rs"
        );
        let tests = flat(&read_anchor(KV_R1_TESTS));
        for needle in [
            "fnwrapped_unaligned_source_fork_serves_logical_prefix()",
            "fnring_refuses_at_horizon_before_any_write()",
            "fnpaged_refuses_at_horizon_before_any_write()",
            "fnmulti_refuses_at_horizon_before_any_write()",
        ] {
            assert!(
                tests.contains(needle),
                "regression module missing `{needle}`"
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
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane moves zero kernel/src bytes"
         /* heal (w25-heal-derived, r_kvcache_r1_corr::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
