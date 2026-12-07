//! Lane `mtcore-rev-1` — the adversarial REVIEW of the a-mtcore-corr
//! corrective (merged `306c79d6` on `hoplite/parion-f1e092d0`, corrective
//! commit `1f8eeac3`; branch `rev/mtcore-1` cut at `516ccf44`).
//! Findings R-MTCORE-1-1..6 are filed in
//! `docs/reviews/REVIEW-MTCORE-1.md` — verdict REVISE, tally
//! 0c/0M/1m/5n.
//!
//! What the pins prove — source anchors over the merged tree (the host
//! suite carries no `microtensor-core` dependency; the functional half
//! of the review ran in the crate's own harness — `/tmp/mtcore-test`,
//! 8 adversarial probes + the crate's 60-test suite, all green):
//!
//!   * F-1/F-6/F-7 closures hold: `quant::int4` has zero
//!     `assert!`/`panic!`/`unwrap`/`expect` bytes, `encode_i4`/`set_i4`
//!     refuse `InvalidValue{name:"i4",min:-8,max:7}`, `get_i4`/`set_i4`
//!     route through `.get`/`.get_mut`+`ok_or(InvalidIndex)`,
//!     `packed_len` is an infallible `pub const fn`, and
//!     `groups_per_row` is the FIRST statement of both grouped doors —
//!     before every `InvalidLength` buffer check;
//!   * F-2/F-3 mechanisms hold and the parity claim does not
//!     (R-MTCORE-1-1, minor): the reference arms saturate a single i64
//!     accumulator then clamp to i32, while `dpbusds` saturates per
//!     i32 lane — the constructed mixed-sign stream answers -20,400,000
//!     under the reference and -1 under per-lane semantics. Both pins
//!     bind today's shapes so a corrective collapses or documents the
//!     gap;
//!   * F-4/F-5 hold: the `AtomicU64`+`FEATURES_VALID` detect-once cache
//!     is the dispatcher-visible mechanism (Acquire/Release, benign-once)
//!     and `Deterministic` selects `SCALAR_REFERENCE_INFO` — but the
//!     "nine `bool`s / bits 0..=8" comment miscounts (R-2) and a second
//!     detector survives in `features.rs` feeding the VNNI runtime gate
//!     (R-4, the corrective's "never used `is_x86_feature_detected!`"
//!     is literally false);
//!   * F-8 substance holds, census miscounted (R-5): eight bare
//!     `packed_len(k)` call sites (scalar ×4, tiled ×2, avx2 ×2), not
//!     "five (scalar ×3)" as the doc's F-8 cell says;
//!   * R-3: `smoke.rs` keeps `.unwrap()` + `assert_eq!` in
//!     non-`#[cfg(test)]` production code — dead panic channels on
//!     constant args, the only panic bytes left crate-wide;
//!   * R-6: `stub.rs:175`'s slice index panics on crafted dims before
//!     the unreachable `.expect("dst is packed_len(k)")` at :176 —
//!     `pk`/`p_off`/`s_off` accumulate unchecked while only the outer
//!     products are `checked_*`;
//!   * lane bookkeeping: `| mtcore-rev-1 |` at `## U-ledger` END,
//!     `pub mod r_mtcore_rev1;` at lib.rs END, sidecar at the
//!     convention path, `successor_admits` sorted inserts.
//!
//! Re-aimed (mtcore-r1-corr): all six findings resolved — the defect
//! pins below now stand on the FIXED shapes verbatim (per-lane
//! `dpbusds` saturating references, the ten-bool/bit-9 comment, a
//! panic-free smoke.rs, the single cached detector, the eight-site
//! census, and stub.rs's fully-checked `WeightPlan` + `get_mut`
//! closure), so a regression flips them back to RED.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REVIEW_MD: &str = "docs/reviews/REVIEW-MTCORE-1.md";
    const CORR_MD: &str = "docs/corr/A-MTCORE-1-CORRECTIVE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/mtcore_rev_1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_mtcore_audit1.rs";

    const INT4: &str = "crates/microtensor-core/src/quant/int4.rs";
    const VNNI: &str = "crates/microtensor-core/src/quant/vnni.rs";
    const GROUPS: &str = "crates/microtensor-core/src/quant/groups.rs";
    const DISPATCH: &str = "crates/microtensor-core/src/dispatch.rs";
    const FEATURES: &str = "crates/microtensor-core/src/features.rs";
    const AVX512_VNNI: &str = "crates/microtensor-core/src/backends/avx512_vnni.rs";
    const AVX2: &str = "crates/microtensor-core/src/backends/avx2.rs";
    const SCALAR: &str = "crates/microtensor-core/src/kernels/scalar.rs";
    const TILED: &str = "crates/microtensor-core/src/kernels/tiled.rs";
    const SMOKE: &str = "crates/microtensor-core/src/smoke.rs";
    const MT_LIB: &str = "crates/microtensor-core/src/lib.rs";
    const STUB: &str = "assist_engine/decode/src/stub.rs";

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

    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let rest = &src[start..];
        let end = rest[1..]
            .find("\npub fn ")
            .or_else(|| rest[1..].find("\nfn "))
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// The report exists at the convention path and carries the lane's
    /// verdict, tally, finding ids, and the reviewed SHAs.
    #[test]
    fn report_present_with_verdict_tally_findings() {
        let report = read_anchor(REVIEW_MD);
        for needle in [
            "REVIEW-MTCORE-1",
            "Verdict: **REVISE**",
            "0c/0M/1m/5n",
            "516ccf44",
            "306c79d6",
            "1f8eeac3",
            "docs/audit-mtcore-1.md",
            "A-MTCORE-1-CORRECTIVE.md",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        for n in 1..=6 {
            let id = format!("R-MTCORE-1-{n}");
            assert!(report.contains(&id), "report missing finding `{id}`");
        }
    }

    /// F-1/F-6/F-7 verified shapes: `quant/int4.rs` is panic-channel
    /// free and every checked door carries its typed refusal; both
    /// grouped doors consult `groups_per_row` BEFORE the buffer checks.
    #[test]
    fn int4_typed_refusals_and_zero_panic_surface() {
        let i4 = read_anchor(INT4);
        // Production code only — the `#[cfg(test)]` module legitimately
        // uses assert/unwrap.
        let prod = flat(&i4[..i4.find("#[cfg(test)]").expect("int4 cfg(test) moved")]);
        for absent in ["assert!", "panic!", ".unwrap()", ".expect("] {
            assert!(
                !prod.contains(absent),
                "quant/int4.rs still carries panic-channel `{absent}`"
            );
        }
        let f = flat(&i4);
        for needle in [
            "pubconstfnpacked_len(values:usize)->usize",
            "InvalidValue{name:\"i4\"",
            "min:INT4_MINasi64",
            "max:INT4_MAXasi64",
            ".ok_or(MicroTensorError::InvalidIndex",
            ".get_mut(index/2)",
            "MicroTensorError::InvalidIndex{name:\"i4\"",
        ] {
            assert!(f.contains(needle), "int4.rs missing `{needle}`");
        }
        // F-7 ordering: groups_per_row is the first statement in both
        // grouped doors — before every InvalidLength buffer check.
        for sig in [
            "pub fn quantize_row_symmetric_i4_grouped(",
            "pub fn dequantize_row_i4_grouped(",
        ] {
            let body = fn_body(&i4, sig);
            let g = body
                .find("groups_per_row(")
                .unwrap_or_else(|| panic!("{sig} lacks groups_per_row consult"));
            let l = body
                .find("MicroTensorError::InvalidLength")
                .unwrap_or_else(|| panic!("{sig} lacks InvalidLength check"));
            assert!(
                g < l,
                "{sig}: groups_per_row must precede the buffer checks"
            );
        }
        let g = flat(&read_anchor(GROUPS));
        assert!(
            g.contains("MicroTensorError::InvalidGroupSize{group_size}")
                && g.contains("group_size==0"),
            "groups_per_row lost its zero-group refusal"
        );
    }

    /// F-2/F-3 mechanisms verified — and R-MTCORE-1-1 binds the
    /// residual overclaim: single-accumulator i64 clamp vs per-lane
    /// dpbusds saturation are NOT parity; both shapes coexist today.
    /// Re-aim (mtcore-r1-corr): resolved — the reference arms run the
    /// real `dpbusds` regime through `dpbusds_lane_fold` (sixteen i32
    /// lanes, one saturating add per exact four-product quad per
    /// 64-byte chunk, saturating fold, saturating tail) and the probe
    /// test pins the review's counterexample at the per-lane answer -1.
    #[test]
    fn saturating_mechanisms_verified_parity_overclaim_filed() {
        let v = flat(&read_anchor(VNNI));
        for needle in [
            "fndpbusds_lane_fold(len:usize,product:implFn(usize)->i32)->i32",
            "letmutlanes=[0i32;16];",
            "*acc=acc.saturating_add(quad);",
            "acc.saturating_add(*lane)",
            "result=result.saturating_add(product(i));",
            "i32::from(x_u8[i])*i32::from(w_i8[i])",
        ] {
            assert!(v.contains(needle), "vnni.rs per-lane arm gone: `{needle}`");
        }
        // The single-accumulator i64 regime is gone.
        for needle in [
            "letmutsum:i64=0",
            ".clamp(i32::MINasi64,i32::MAXasi64)",
            "sum=sum.saturating_add(",
        ] {
            assert!(
                !v.contains(needle),
                "R-1 reopened: single-accumulator clamp back at `{needle}`"
            );
        }
        // The probe test carrying the review's counterexample (-1).
        let vraw = read_anchor(VNNI);
        for needle in [
            "fn dot_u8_i8_reference_matches_per_lane_dpbusds_saturation(",
            "fn sum_i8_and_zp_reference_track_per_lane_saturation(",
        ] {
            assert!(vraw.contains(needle), "vnni.rs probe test gone: `{needle}`");
        }
        let a = flat(&read_anchor(AVX512_VNNI));
        for needle in [
            "_mm512_dpbusds_epi32",
            "_mm512_storeu_si512",
            "fold(0i32,", // per-lane saturating fold, not wrapping reduce
            "saturating_add(",
        ] {
            assert!(a.contains(needle), "avx512_vnni.rs missing `{needle}`");
        }
        // Call-form absence — the name survives inside a comment.
        assert!(
            !a.contains("_mm512_reduce_add_epi32("),
            "wrapping lane reduce is back"
        );
        // R-MTCORE-1-1 closed: the corrective doc now describes the
        // per-lane machine honestly (the falsified 70k-clamp wording is
        // gone, the amendment names this lane and the counterexample).
        let doc = read_anchor(CORR_MD);
        for needle in [
            "dpbusds_lane_fold",
            "bit-for-bit",
            "mtcore-r1-corr",
            "20,400,000",
        ] {
            assert!(
                doc.contains(needle),
                "F-2 amendment anchor gone: `{needle}`"
            );
        }
        assert!(
            !doc.contains("parity holds at 70k-element rows"),
            "R-1 reopened: falsified parity claim text returned"
        );
    }

    /// F-4/F-5 verified: detect-once atomic cache + Deterministic arm.
    /// R-MTCORE-1-2 (comment miscount) and R-MTCORE-1-4 (second
    /// detector + false "never used" claim) pinned alongside.
    #[test]
    fn detect_once_cache_and_deterministic_arm() {
        let d = flat(&read_anchor(DISPATCH));
        for needle in [
            "staticDETECTED_PLATFORM_FEATURES:AtomicU64",
            "FEATURES_VALID:u64=1<<63",
            "Ordering::Acquire",
            "Ordering::Release",
            "DispatchPolicy::Deterministic=>kernel::SCALAR_REFERENCE_INFO",
        ] {
            assert!(d.contains(needle), "dispatch.rs missing `{needle}`");
        }
        // R-MTCORE-1-2 resolved (Re-aim mtcore-r1-corr): the comment
        // now counts ten bools / bits 0..=9, matching the pack writes
        // through bit 9.
        assert!(
            d.contains("isten`bool`s") && d.contains("bits0..=9holdthefields"),
            "R-2 fixed comment gone — expected ten bools / bits 0..=9"
        );
        for needle in ["isnine`bool`s", "bits0..=8holdthefields"] {
            assert!(
                !d.contains(needle),
                "R-2 reopened: stale count back at `{needle}`"
            );
        }
        assert!(
            d.contains("(f.x86_avx512_os_supportasu64)<<9"),
            "bit-9 field moved — recount the comment"
        );
        // R-MTCORE-1-4 resolved (Re-aim mtcore-r1-corr): the residual
        // `is_x86_feature_detected!` helper is deleted from
        // features.rs and the VNNI runtime gate reads the shared
        // detect-once cache like every other gate.
        let feats = flat(&read_anchor(FEATURES));
        assert_eq!(
            count(&feats, "is_x86_feature_detected!"),
            0,
            "features.rs std detector returned"
        );
        assert!(
            !feats.contains("detect_host_features"),
            "features.rs uncached detector returned"
        );
        let a = flat(&read_anchor(AVX512_VNNI));
        assert!(
            a.contains("detect_runtime_platform_features()"),
            "avx512_vnni runtime gate no longer reads the cache"
        );
        assert!(
            !a.contains("detect_host_features"),
            "avx512_vnni runtime gate re-routed off the cache"
        );
        let doc = read_anchor(CORR_MD);
        assert!(
            doc.contains("the crate never used `is_x86_feature_detected!`")
                && doc.contains("\"never used\" clause is literal"),
            "F-4 cell reworded — re-aim R-4"
        );
    }

    /// F-8 verified substance + R-MTCORE-1-5 census miscount:
    /// eight bare `packed_len(k)` sites exist (scalar ×4, tiled ×2,
    /// avx2 ×2) — the doc claims five (scalar ×3).
    #[test]
    fn packed_len_infallible_and_site_census() {
        let i4 = flat(&read_anchor(INT4));
        assert!(i4.contains("pubconstfnpacked_len"));
        for path in [INT4, SCALAR, TILED, AVX2, MT_LIB] {
            let f = read_anchor(path);
            assert!(
                !f.contains("checked_packed_len"),
                "{path} still references the retired checked_packed_len"
            );
        }
        let scalar = read_anchor(SCALAR);
        let tiled = read_anchor(TILED);
        let avx2 = read_anchor(AVX2);
        assert_eq!(
            (
                count(&scalar, "packed_len(k);"),
                count(&tiled, "packed_len(k);"),
                count(&avx2, "packed_len(k);")
            ),
            (4, 2, 2),
            "packed_len call-site census drifted"
        );
        // Re-aim (mtcore-r1-corr): the F-8 cell now carries the true
        // eight-site census.
        let doc = read_anchor(CORR_MD);
        assert!(
            doc.contains("All eight call sites") && doc.contains("scalar.rs` ×4"),
            "F-8 census cell changed — re-aim R-5"
        );
        assert!(
            !doc.contains("All five call sites"),
            "R-5 reopened: the five-site miscount returned"
        );
    }

    /// R-MTCORE-1-3: `smoke.rs` keeps production-code panic channels
    /// — `.unwrap()` on `groups_per_row` and `assert_eq!` inside the
    /// non-`#[cfg(test)]` `test_grouped_scales`.
    /// Re-aim (mtcore-r1-corr): resolved — `groups_per_row` propagates
    /// via `?`, the group count is a typed `SelfTest` refusal, and the
    /// cfg(test) door returns `Result` — zero panic bytes file-wide.
    #[test]
    fn smoke_residual_panic_channels_filed() {
        let s = flat(&read_anchor(SMOKE));
        for needle in [
            "groups_per_row(k,group_size)?",
            "MicroTensorError::SelfTest{name:\"smoke:groups-per-row\",}",
            "fnsmoke_test_passes()->Result<(),MicroTensorError>",
        ] {
            assert!(
                s.contains(needle),
                "smoke typed-refusal shape gone: `{needle}`"
            );
        }
        for absent in [".unwrap()", ".expect(", "assert!", "assert_eq!", "panic!"] {
            assert!(
                !s.contains(absent),
                "R-3 reopened: panic-channel `{absent}` back in smoke.rs"
            );
        }
    }

    /// R-MTCORE-1-6: stub.rs's `.expect` is structurally unreachable
    /// but its sibling panic leg is live — `pk`/`p_off`/`s_off` use
    /// unchecked `usize` arithmetic inside `WeightPlan::for_config`.
    /// Re-aim (mtcore-r1-corr): resolved — every inner product/sum in
    /// `for_config` is `checked_*` into `WeightArenaTooSmall`, and the
    /// quantize closure returns `Result` over `get_mut`/`checked_*`
    /// indexing — the `.expect` and the slice panic leg are both gone.
    #[test]
    fn stub_expect_unreachable_but_unchecked_plan_filed() {
        let s = flat(&read_anchor(STUB));
        for needle in [
            "rows.checked_mul(packed_len(k))",
            "->Result<(),DecodeError>",
            ".get_mut(row_start..row_end)",
            "quantize_row_symmetric_i4(row_in,dst)?",
            "quant_rows(cfg.vocab,cfg.dim,&mutrng,packed,scales,tmp)?;",
        ] {
            assert!(
                s.contains(needle),
                "stub checked-plan shape gone: `{needle}`"
            );
        }
        // Re-aim (mtcore-r1-corr): the unchecked closures legitimately
        // persist in `layer_offsets`/`head_w_packed` — offset arithmetic
        // into buffers `for_config` already sized — so absence is
        // asserted on the plan+fabricate region only.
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

    /// Pin honesty: `r_mtcore_audit1` is declared in lib.rs (not an
    /// orphan), carries the 12 `Re-aim (a-mtcore-corr)` markers, and
    /// the corrective's own pin file exists as a module.
    #[test]
    fn audit_and_corr_pins_honest() {
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.lines().any(|l| l.trim() == "pub mod r_mtcore_audit1;"),
            "r_mtcore_audit1 orphaned — not declared in lib.rs"
        );
        assert!(
            lib.lines().any(|l| l.trim() == "pub mod r_mtcore_corr;"),
            "r_mtcore_corr not declared in lib.rs"
        );
        let audit = read_anchor(AUDIT_PINS);
        assert_eq!(
            count(&audit, "a-mtcore-corr"),
            12,
            "audit-pin re-aim census drifted"
        );
    }

    /// The crate's reviewed revision is frozen: 18 sources / 3,369
    /// lines under `crates/microtensor-core/src` — a follow-up
    /// corrective flips this and re-aims.
    #[test]
    fn mtcore_src_recount_unchanged() {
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
        // Re-aim (mtcore-r1-corr): the corrective GREW the crate —
        // vnni.rs per-lane machine + probes, smoke.rs typed refusals,
        // features.rs detector deleted, avx512_vnni.rs cache-routed
        // gate, dispatch.rs comment recount. 18 files, 3,460 LoC.
        // Re-aim (mtcore-r2-corr): vnni.rs +28 (doc cite fix +
        // sign-correct Err arm + both-signs clamp probe).
        // 18 files, 3,488 LoC.
        assert_eq!(
            (files, loc),
            (18, 3_488),
            "microtensor-core recount drifted — re-derive if crates/ moved"
        );
    }

    /// `| mtcore-rev-1 |` is the last `|` row of `## U-ledger` (or a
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
            last.starts_with("| mtcore-rev-1 |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| mtcore-rev-1 |`"
        );
        if let Some(own) = ledger.lines().find(|l| l.starts_with("| mtcore-rev-1 |")) {
            for cell in [
                "rev/mtcore-1",
                "mtcore-rev-1:",
                "docs/reviews/REVIEW-MTCORE-1.md",
                "r_mtcore_rev1",
                "mtcore_rev_1.cmd.txt",
            ] {
                assert!(own.contains(cell), "| mtcore-rev-1 | row missing `{cell}`");
            }
        }
    }

    /// `pub mod r_mtcore_rev1;` is lib.rs's LAST mod decl (or a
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
            last.trim() == "pub mod r_mtcore_rev1;" || crate::successor_admits(last.trim()),
            "the last lib.rs mod is not r_mtcore_rev1 or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_mtcore_rev1;")
                .count(),
            1,
            "r_mtcore_rev1 declared more than once"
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
            "BASE: 516ccf44",
            "BRANCH: rev/mtcore-1",
            "COMMITS:",
            "SCOPE: crates/microtensor-core",
            "VERDICT: REVISE",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// The lane is registered in `successor_admits`: `"r_mtcore_rev1"`
    /// sits inside MODS sorted after `"r_mtcore_corr"`, and
    /// `"| mtcore-rev-1 |"` inside ROWS sorted after `"| mem-rev-1 |"`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib = flat(&read_anchor(LIB_RS));
        let corr = lib.find("\"r_mtcore_corr\",").expect("MODS corr missing");
        let mine = lib.find("\"r_mtcore_rev1\",").expect("MODS rev1 missing");
        let next = lib.find("\"r_cnode_audit1\",").expect("MODS cnode missing");
        assert!(
            corr < mine && mine < next,
            "MODS insert not sorted after r_mtcore_corr"
        );
        let prev_row = lib.find("\"|mem-rev-1|\",").expect("ROWS mem-rev missing");
        let my_row = lib
            .find("\"|mtcore-rev-1|\",")
            .expect("ROWS mtcore-rev-1 missing");
        let next_row = lib.find("\"|pci-r1-corr|\",").expect("ROWS pci-r1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted after | mem-rev-1 |"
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
         /* heal (w25-heal-derived, r_mtcore_rev1::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
