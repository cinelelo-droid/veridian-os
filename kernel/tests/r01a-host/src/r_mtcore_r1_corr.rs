//! Lane `mtcore-r1-corr` — the corrective closing the mtcore-rev-1
//! findings (`docs/reviews/REVIEW-MTCORE-1.md`, merged at `5697bb55`
//! on `hoplite/parion-f1e092d0`; verdict REVISE 0c/0M/1m/5n). Scope is
//! `crates/microtensor-core` + `assist_engine/decode/src/stub.rs` +
//! pins/docs — zero `kernel/src` bytes.
//!
//! Dispositions:
//!
//!   * R-MTCORE-1-1 (minor, FIXED — real parity, not a downgrade):
//!     `quant::vnni`'s reference arms ran one saturating `i64`
//!     accumulator + `i32` clamp, which the review falsified with a
//!     mixed-sign lane stream (reference −20,400,000 vs per-lane −1).
//!     The three arms now run `dpbusds_lane_fold` — sixteen `i32`
//!     lanes, one `saturating_add` of the exact four-product quad per
//!     64-byte chunk, a saturating 16-lane fold, and a saturating
//!     element-wise tail — bit-for-bit identical to
//!     `_mm512_dpbusds_epi32`'s regime (and to
//!     `dot_u8_i8_vnni_unchecked`'s fold+tail). The review's
//!     counterexample is pinned as a crate test
//!     (`dot_u8_i8_reference_matches_per_lane_dpbusds_saturation`
//!     answers −1), written red-first against the old arms.
//!   * R-MTCORE-1-2 (note, FIXED): `dispatch.rs`'s cache comment now
//!     counts ten `bool`s packed into bits 0..=9 (the pack writes bit
//!     9 = `x86_avx512_os_support`), bit 63 remains the valid flag.
//!   * R-MTCORE-1-3 (note, FIXED): `smoke.rs`'s production panic
//!     channels are gone — `groups_per_row` propagates via `?`, the
//!     group census is a typed `SelfTest{name:"smoke:groups-per-row"}`
//!     refusal, and the cfg(test) door returns `Result`. Zero
//!     `unwrap`/`expect`/`assert`/`panic` bytes file-wide.
//!   * R-MTCORE-1-4 (note, FIXED — routed): the residual
//!     `detect_host_features()` std-macro detector in `features.rs`
//!     (which fed the VNNI runtime gate outside the detect-once cache)
//!     is deleted; `runtime_x86_avx512_vnni_available()` reads
//!     `dispatch::detect_runtime_platform_features()` like every other
//!     gate. `is_x86_feature_detected!` count crate-wide is now
//!     literally 0 — the contract §9.3 claim is true, not aspirational.
//!   * R-MTCORE-1-5 (note, FIXED): `A-MTCORE-1-CORRECTIVE.md`'s F-8
//!     cell now says eight call sites (`scalar.rs` ×4, `tiled.rs` ×2,
//!     `avx2.rs` ×2) with the miscount named.
//!   * R-MTCORE-1-6 (note, FIXED — typed refusals):
//!     `WeightPlan::for_config` now `checked_*`-verifies every inner
//!     product (`nq`, `nkv`, each `rows * packed_len(k)` term, every
//!     accumulator, `dim * (2*n_layers + 1)`), and `fabricate`'s
//!     `quant_rows` closure returns `Result<(), DecodeError>` —
//!     `get_mut` + `checked_*` indexing instead of the
//!     `packed[p_off + r * row_packed ..]` slice panic leg and the
//!     `.expect("dst is packed_len(k)")`.
//!
//! Re-aims this lane lands: `r_mtcore_rev1.rs`'s six defect pins flip
//! onto the fixed truth (eight `mtcore-r1-corr` markers);
//! `r_mtcore_audit1.rs`'s crate census + F-2 anchors retarget (two
//! markers); `r_mtcore_corr.rs`'s F-2 anchors + stub caller census
//! retarget (two markers). The crate recount is now 18 files /
//! 3,460 LoC; `stub.rs` is 526 LoC.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/mtcore-r1-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_MD: &str = "docs/reviews/REVIEW-MTCORE-1.md";
    const CORR_MD: &str = "docs/corr/A-MTCORE-1-CORRECTIVE.md";

    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_mtcore_rev1.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_mtcore_audit1.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_mtcore_corr.rs";
    const LLM_AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_llm_audit1.rs";

    const VNNI: &str = "crates/microtensor-core/src/quant/vnni.rs";
    const DISPATCH: &str = "crates/microtensor-core/src/dispatch.rs";
    const FEATURES: &str = "crates/microtensor-core/src/features.rs";
    const AVX512_VNNI: &str = "crates/microtensor-core/src/backends/avx512_vnni.rs";
    const SMOKE: &str = "crates/microtensor-core/src/smoke.rs";
    const STUB: &str = "assist_engine/decode/src/stub.rs";
    const CONTRACT: &str = "crates/microtensor-core/VERIDIANOS_INTEGRATION_CONTRACT.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Everything below the `## U-ledger` heading.
    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    // ── R-1: true per-lane dpbusds parity ─────────────────────────

    /// The reference arms run the exact `_mm512_dpbusds_epi32`
    /// accumulation regime — per-lane saturating quads, saturating
    /// fold, saturating tail — and the review's −1 counterexample is
    /// pinned as a crate test. The falsified single-accumulator i64
    /// shapes are gone.
    #[test]
    fn r1_per_lane_dpbusds_parity_fixed() {
        let v = flat(&read_anchor(VNNI));
        for needle in [
            "fndpbusds_lane_fold(len:usize,product:implFn(usize)->i32)->i32",
            "letmutlanes=[0i32;16];",
            "letquad:i32=(0..4)",
            "*acc=acc.saturating_add(quad);",
            ".fold(0i32,|acc,lane|acc.saturating_add(*lane))",
            "result=result.saturating_add(product(i));",
            "Ok(dpbusds_lane_fold(x_u8.len(),|i|{i32::from(x_u8[i])*i32::from(w_i8[i])}))",
            "dpbusds_lane_fold(w_i8.len(),|i|i32::from(w_i8[i]))",
            "i64::from(x_zero_point)*i64::from(sum_w)",
            "clamp_i64_to_i32(i64::from(raw_dot)-correction)",
        ] {
            assert!(v.contains(needle), "per-lane arm anchor gone: `{needle}`");
        }
        for absent in [
            "letmutsum:i64=0",
            "sum=sum.saturating_add(",
            ".clamp(i32::MINasi64,i32::MAXasi64)",
            "(x_valasi64)",
            "(vasi64)",
        ] {
            assert!(
                !v.contains(absent),
                "R-1 reopened: single-accumulator shape back at `{absent}`"
            );
        }
        // The probe tests carrying the review's counterexample.
        let vraw = read_anchor(VNNI);
        for needle in [
            "fn dot_u8_i8_reference_matches_per_lane_dpbusds_saturation(",
            "fn sum_i8_and_zp_reference_track_per_lane_saturation(",
            "MAX.saturating_add(MIN) folds to -1",
        ] {
            assert!(vraw.contains(needle), "probe anchor gone: `{needle}`");
        }
        // Zero `as` casts in the new lane machine (typed conversions
        // only) — checked on the code lines (comments stripped).
        let raw = read_anchor(VNNI);
        let leg = raw
            .split("fn dpbusds_lane_fold")
            .nth(1)
            .expect("dpbusds_lane_fold missing");
        let leg = &leg[..leg
            .find("pub fn dot_u8_i8_reference")
            .expect("dot ref gone")];
        let code: String = leg
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect();
        assert!(
            !code.contains(" as "),
            "R-1: an `as` cast entered the per-lane machine"
        );
        // The corrective doc's F-2 cell tells the amended truth.
        let doc = read_anchor(CORR_MD);
        for needle in [
            "dpbusds_lane_fold",
            "bit-for-bit",
            "Amended (mtcore-r1-corr)",
            "20,400,000",
        ] {
            assert!(
                doc.contains(needle),
                "F-2 amendment anchor gone: `{needle}`"
            );
        }
        assert!(
            !doc.contains("parity holds at 70k-element rows"),
            "R-1 reopened: the falsified parity claim text returned"
        );
    }

    // ── R-2: the pack comment counts ten bools ────────────────────

    /// `detect_runtime_platform_features`' comment now matches
    /// `pack_platform_features` — ten bools, bits 0..=9 (bit 9 =
    /// `x86_avx512_os_support`), bit 63 the valid flag.
    #[test]
    fn r2_cache_comment_counts_ten_bools() {
        let d = flat(&read_anchor(DISPATCH));
        for needle in [
            "isten`bool`s",
            "bits0..=9holdthefields",
            "(f.x86_avx512_os_supportasu64)<<9",
            "bits&(1<<9)!=0",
            "constFEATURES_VALID:u64=1<<63",
        ] {
            assert!(d.contains(needle), "R-2 anchor gone: `{needle}`");
        }
        for absent in ["isnine`bool`s", "bits0..=8holdthefields"] {
            assert!(
                !d.contains(absent),
                "R-2 reopened: stale count back at `{absent}`"
            );
        }
    }

    // ── R-3: smoke.rs is panic-channel-free ───────────────────────

    /// `groups_per_row` propagates via `?`, the group census is a
    /// typed `SelfTest` refusal, and the cfg(test) door returns
    /// `Result` — zero panic bytes anywhere in the file.
    #[test]
    fn r3_smoke_typed_refusals() {
        let s = flat(&read_anchor(SMOKE));
        for needle in [
            "groups_per_row(k,group_size)?",
            "ifgroups!=3{returnErr(MicroTensorError::SelfTest{name:\"smoke:groups-per-row\",});}",
            "fnsmoke_test_passes()->Result<(),MicroTensorError>{run_microtensor_core_smoke()}",
        ] {
            assert!(
                s.contains(needle),
                "R-3 typed-refusal shape gone: `{needle}`"
            );
        }
        for absent in [".unwrap()", ".expect(", "assert!", "assert_eq!", "panic!"] {
            assert!(
                !s.contains(absent),
                "R-3 reopened: panic-channel `{absent}` back in smoke.rs"
            );
        }
    }

    // ── R-4: one detector, behind the one cache ───────────────────

    /// The `is_x86_feature_detected!` helper is deleted crate-wide and
    /// the VNNI runtime gate reads the shared detect-once cache —
    /// contract §9.3's "never used" clause is now literal.
    #[test]
    fn r4_single_cached_detector() {
        let feats = flat(&read_anchor(FEATURES));
        assert_eq!(
            count(&feats, "is_x86_feature_detected!"),
            0,
            "R-4 reopened: std detector back in features.rs"
        );
        assert!(
            !feats.contains("detect_host_features"),
            "R-4 reopened: uncached detector back in features.rs"
        );
        let a = flat(&read_anchor(AVX512_VNNI));
        assert!(
            a.contains(
                "crate::dispatch::detect_runtime_platform_features().supports_x86_avx512_vnni()"
            ),
            "R-4: VNNI runtime gate no longer reads the detect-once cache"
        );
        assert!(
            !a.contains("detect_host_features"),
            "R-4 reopened: VNNI gate re-routed off the cache"
        );
        // The dispatch cache itself keeps its verified shape.
        let d = flat(&read_anchor(DISPATCH));
        for needle in [
            "staticDETECTED_PLATFORM_FEATURES:AtomicU64",
            "Ordering::Acquire",
            "crate::backends::x86::detect_x86_runtime_features()",
        ] {
            assert!(
                d.contains(needle),
                "cache mechanism anchor gone: `{needle}`"
            );
        }
        // The contract wording is intact and now literally true.
        let contract = flat(&read_anchor(CONTRACT));
        assert!(
            contract.contains("is_x86_feature_detected!"),
            "contract §9.3 macro-name anchor gone"
        );
        let doc = read_anchor(CORR_MD);
        assert!(
            doc.contains("the crate never used `is_x86_feature_detected!`")
                && doc.contains("\"never used\" clause is literal"),
            "F-4 amendment anchor gone"
        );
    }

    // ── R-5: the F-8 census counts all eight sites ────────────────

    /// `A-MTCORE-1-CORRECTIVE.md`'s F-8 cell says eight sites with the
    /// true per-file split — and the source census it describes still
    /// measures 4/2/2.
    #[test]
    fn r5_site_census_doc_fixed() {
        let doc = read_anchor(CORR_MD);
        for needle in [
            "All eight call sites",
            "scalar.rs` ×4",
            "R-5 corrected this cell's census",
        ] {
            assert!(doc.contains(needle), "R-5 anchor gone: `{needle}`");
        }
        assert!(
            !doc.contains("All five call sites"),
            "R-5 reopened: the five-site miscount returned"
        );
        let scalar = read_anchor("crates/microtensor-core/src/kernels/scalar.rs");
        let tiled = read_anchor("crates/microtensor-core/src/kernels/tiled.rs");
        let avx2 = read_anchor("crates/microtensor-core/src/backends/avx2.rs");
        assert_eq!(
            (
                count(&scalar, "packed_len(k);"),
                count(&tiled, "packed_len(k);"),
                count(&avx2, "packed_len(k);")
            ),
            (4, 2, 2),
            "packed_len call-site census drifted off the documented eight"
        );
    }

    // ── R-6: WeightPlan checks every inner product ────────────────

    /// `for_config` verifies every `rows * packed_len(k)` term and
    /// every accumulator with `checked_*` into `WeightArenaTooSmall`,
    /// and the quantize closure is a `Result`-returning `get_mut` door
    /// — the slice-index panic leg and the `.expect` are both gone.
    #[test]
    fn r6_stub_fully_checked_plan() {
        let s = flat(&read_anchor(STUB));
        for needle in [
            "cfg.n_heads.checked_mul(cfg.head_dim)",
            "cfg.kv_heads.checked_mul(cfg.head_dim)",
            "rows.checked_mul(packed_len(k))",
            "per_layer_packed.checked_add(term?)",
            "cfg.n_layers.checked_mul(2).and_then(|l|l.checked_add(1)).and_then(|l|cfg.dim.checked_mul(l))",
            "->Result<(),DecodeError>{",
            ".get_mut(row_start..row_end)",
            "quantize_row_symmetric_i4(row_in,dst)?",
            "quant_rows(cfg.vocab,cfg.dim,&mutrng,packed,scales,tmp)?;",
            "ok_or(DecodeError::WeightArenaTooSmall)",
        ] {
            assert!(s.contains(needle), "R-6 checked-plan anchor gone: `{needle}`");
        }
        // `layer_offsets`/`head_w_packed` legitimately keep unchecked
        // closures — offset arithmetic into buffers `for_config`
        // already sized — so absence is asserted on the plan+fabricate
        // region only.
        let plan_prefix = &s[..s.find("fnlayer_offsets").expect("layer_offsets gone")];
        for absent in [
            ".expect(\"dstispacked_len(k)\")",
            "letpk=|k:usize,rows:usize|rows*packed_len(k);",
            "p_off+r*row_packed",
            "p_off+=rows*row_packed;",
            "letnq=cfg.n_heads*cfg.head_dim;",
        ] {
            assert!(
                !plan_prefix.contains(absent),
                "R-6 reopened: unchecked shape back at `{absent}`"
            );
        }
    }

    // ── lane bookkeeping ──────────────────────────────────────────

    /// `| mtcore-r1-corr |` is the last `|` row of `## U-ledger`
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
            last.starts_with("| mtcore-r1-corr |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| mtcore-r1-corr |`"
        );
        if let Some(own) = ledger.lines().find(|l| l.starts_with("| mtcore-r1-corr |")) {
            for cell in [
                "corr/mtcore-r1",
                "mtcore-r1-corr:",
                "docs/reviews/REVIEW-MTCORE-1.md",
                "r_mtcore_r1_corr",
                "mtcore-r1-corr.cmd.txt",
            ] {
                assert!(
                    own.contains(cell),
                    "| mtcore-r1-corr | row missing `{cell}`"
                );
            }
        }
    }

    /// `pub mod r_mtcore_r1_corr;` is lib.rs's LAST mod decl (or a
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
            last.trim() == "pub mod r_mtcore_r1_corr;" || crate::successor_admits(last.trim()),
            "the last lib.rs mod is not r_mtcore_r1_corr or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_mtcore_r1_corr;")
                .count(),
            1,
            "r_mtcore_r1_corr declared more than once"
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
            "BASE: 5697bb55",
            "BRANCH: corr/mtcore-r1",
            "COMMITS:",
            "SCOPE: crates/microtensor-core",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// The lane is registered in `successor_admits`:
    /// `"r_mtcore_r1_corr"` sits inside MODS sorted between
    /// `"r_mtcore_corr"` and `"r_mtcore_rev1"`, and
    /// `"| mtcore-r1-corr |"` inside ROWS sorted between
    /// `"| mem-rev-1 |"` and `"| mtcore-rev-1 |"`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib = flat(&read_anchor(LIB_RS));
        let prev = lib.find("\"r_mtcore_corr\",").expect("MODS corr missing");
        let mine = lib
            .find("\"r_mtcore_r1_corr\",")
            .expect("MODS r_mtcore_r1_corr missing");
        let next = lib.find("\"r_mtcore_rev1\",").expect("MODS rev1 missing");
        assert!(
            prev < mine && mine < next,
            "MODS insert not sorted between r_mtcore_corr and r_mtcore_rev1"
        );
        let prev_row = lib.find("\"|mem-rev-1|\",").expect("ROWS mem-rev missing");
        let my_row = lib
            .find("\"|mtcore-r1-corr|\",")
            .expect("ROWS mtcore-r1-corr missing");
        let next_row = lib
            .find("\"|mtcore-rev-1|\",")
            .expect("ROWS mtcore-rev-1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted between | mem-rev-1 | and | mtcore-rev-1 |"
        );
    }

    /// Every re-aim this lane touched carries its marker: nine
    /// `mtcore-r1-corr)` sites in `r_mtcore_rev1.rs` (the six defect
    /// pins + the recount + the header + the stub scope note), two in
    /// `r_mtcore_audit1.rs` (crate census + F-2 anchors), two in
    /// `r_mtcore_corr.rs` (F-2 anchors + stub caller census), two in
    /// `r_llm_audit1.rs` (stub cell + decode-cluster total).
    #[test]
    fn re_aims_marked() {
        for (path, want) in [
            (REV1_PINS, 9usize),
            (AUDIT_PINS, 2usize),
            (CORR_PINS, 2usize),
            (LLM_AUDIT_PINS, 2usize),
        ] {
            let src = read_anchor(path);
            assert_eq!(
                count(&src, "mtcore-r1-corr)"),
                want,
                "{path} missing an mtcore-r1-corr re-aim marker"
            );
        }
    }

    /// The crate recount after this lane: 18 sources / 3,460 lines
    /// under `crates/microtensor-core/src` (vnni +101, avx512 +4,
    /// smoke +4, features −18 vs the reviewed tree).
    /// Re-aim (mtcore-r2-corr): vnni.rs +28 (doc cite fix +
    /// sign-correct Err arm + both-signs clamp probe) — the recount
    /// is now 18 files / 3,488 LoC.
    #[test]
    fn mtcore_src_recount() {
        let root = repo_root().join("crates/microtensor-core/src");
        let (mut files, mut loc) = (0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("mtcore src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    loc += std::fs::read(&p)
                        .expect("rs unreadable")
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count();
                }
            }
        }
        assert_eq!(
            (files, loc),
            (18, 3_488),
            "microtensor-core recount drifted — re-derive if crates/ moved"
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
         /* heal (w25-heal-derived, r_mtcore_r1_corr::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
