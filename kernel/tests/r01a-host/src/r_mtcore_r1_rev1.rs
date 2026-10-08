//! Lane `mtcore-r1-rev-1` — adversarial REVIEW pins for the
//! mtcore-r1-corr corrective (`docs/reviews/REVIEW-MTCORE-R1.md`;
//! the merge under review is `6388010f` on `hoplite/parion-f1e092d0`,
//! corrective commit `8de5688a` "mtcore-r1-corr: ×6"). Scope is
//! `crates/microtensor-core` + `assist_engine/decode/src/stub.rs` +
//! pins/docs — zero `kernel/src`, zero `crates/`, zero
//! `assist_engine/` source bytes moved by this lane.
//!
//! Verified dispositions (all six claimed closures hold at mechanism
//! level — R-1 proven on real `_mm512_dpbusds_epi32` silicon, the
//! host carries `avx512_vnni` + OS ZMM state and rustc 1.97.1
//! stabilizes the intrinsics):
//!
//!   * R-MTCORE-1-1 (minor, CLOSED — real parity): the three
//!     `quant::vnni` reference arms run `dpbusds_lane_fold` —
//!     sixteen `i32` lanes, one saturating `quad` per 64-byte chunk,
//!     saturating fold + saturating element tail — bit-for-bit
//!     `_mm512_dpbusds_epi32`; the review's −1 counterexample is a
//!     permanent crate test, and a 1,316-case three-way
//!     differential (hardware path vs reference vs an independent
//!     spec model) is bit-identical including single-lane
//!     saturating streams.
//!   * R-MTCORE-1-2 (note, CLOSED): the pack comment counts ten
//!     bools / bits 0..=9.
//!   * R-MTCORE-1-3 (note, CLOSED): `smoke.rs` carries zero panic
//!     bytes — `?` propagation + typed `SelfTest` refusals + a
//!     `Result`-returning test door.
//!   * R-MTCORE-1-4 (note, CLOSED — routed): `detect_host_features`
//!     deleted; the VNNI gate reads the detect-once cache; the cache
//!     publishes in ONE `store(pack(..) | FEATURES_VALID, Release)` —
//!     no torn valid-before-payload window.
//!   * R-MTCORE-1-5 (note, CLOSED): the F-8 cell names eight sites
//!     (4/2/2), census verified against merged truth.
//!   * R-MTCORE-1-6 (note, CLOSED): `WeightPlan::for_config` and
//!     `quant_rows` are `checked_*`/`Result` end-to-end; crafted
//!     dims refuse typed `WeightArenaTooSmall`.
//!
//! Findings this lane files (2 notes, neither reachable from input):
//!
//!   * R1R-MTCORE-1 (note): `sum_i8_reference`'s doc claims identity
//!     with `sum_i8_vnni_unchecked` — a symbol that exists nowhere
//!     in-tree (only `dot_u8_i8_vnni_unchecked` exists).
//!   * R1R-MTCORE-2 (note): `clamp_i64_to_i32`'s unreachable Err arm
//!     `.unwrap_or(i32::MAX)` names the wrong-sign fallback for any
//!     hypothetical below-MIN value if the guards ever weakened.
//!
//! Re-aims this lane lands: none — zero prior pin files were edited;
//! `successor_admits` MODS/ROWS sorted inserts admit this lane's END
//! placements through the union.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/mtcore-r1-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_MD: &str = "docs/reviews/REVIEW-MTCORE-R1.md";
    const CORR_MD: &str = "docs/corr/A-MTCORE-1-CORRECTIVE.md";

    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_mtcore_rev1.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_mtcore_audit1.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_mtcore_corr.rs";
    const R1CORR_PINS: &str = "kernel/tests/r01a-host/src/r_mtcore_r1_corr.rs";
    const LLM_AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_llm_audit1.rs";

    const VNNI: &str = "crates/microtensor-core/src/quant/vnni.rs";
    const DISPATCH: &str = "crates/microtensor-core/src/dispatch.rs";
    const FEATURES: &str = "crates/microtensor-core/src/features.rs";
    const AVX512_VNNI: &str = "crates/microtensor-core/src/backends/avx512_vnni.rs";
    const SMOKE: &str = "crates/microtensor-core/src/smoke.rs";
    const STUB: &str = "assist_engine/decode/src/stub.rs";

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

    // ── R-1 verified: the per-lane machine persists ────────────────

    /// The verified shapes are pinned again by this lane so a future
    /// regression trips both the corrective's pins and the review's.
    /// The falsified single-accumulator shapes stay absent.
    #[test]
    fn r1_per_lane_machine_holds() {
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
            assert!(
                v.contains(needle),
                "verified per-lane anchor gone: `{needle}`"
            );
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
        // The review counterexample stays pinned as crate tests.
        let vraw = read_anchor(VNNI);
        for needle in [
            "fn dot_u8_i8_reference_matches_per_lane_dpbusds_saturation(",
            "fn sum_i8_and_zp_reference_track_per_lane_saturation(",
            "MAX.saturating_add(MIN) folds to -1",
        ] {
            assert!(
                vraw.contains(needle),
                "counterexample probe gone: `{needle}`"
            );
        }
        // The hardware path keeps the same regime: dpbusds per 64B
        // chunk, saturating fold of the spilled lanes, saturating
        // element tail.
        let a = flat(&read_anchor(AVX512_VNNI));
        for needle in [
            "_mm512_dpbusds_epi32(acc,x_vec,w_vec)",
            ".fold(0i32,|acc_lane,lane|acc_lane.saturating_add(lane))",
            "result=result.saturating_add(",
        ] {
            assert!(
                a.contains(needle),
                "hardware-regime anchor gone: `{needle}`"
            );
        }
    }

    // ── R-2 verified: comment counts ten bools ────────────────────

    #[test]
    fn r2_comment_census_holds() {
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

    // ── R-3 verified: smoke.rs panic-free ─────────────────────────

    #[test]
    fn r3_smoke_stays_typed() {
        let s = flat(&read_anchor(SMOKE));
        for needle in [
            "groups_per_row(k,group_size)?",
            "ifgroups!=3{returnErr(MicroTensorError::SelfTest{name:\"smoke:groups-per-row\",});}",
            "fnsmoke_test_passes()->Result<(),MicroTensorError>{run_microtensor_core_smoke()}",
        ] {
            assert!(s.contains(needle), "R-3 typed shape gone: `{needle}`");
        }
        for absent in [".unwrap()", ".expect(", "assert!", "assert_eq!", "panic!"] {
            assert!(
                !s.contains(absent),
                "R-3 reopened: panic-channel `{absent}` back in smoke.rs"
            );
        }
    }

    // ── R-4 verified: one detector behind the one cache ───────────

    /// Beyond the corrective's pins: the cache publishes in a single
    /// store that carries `FEATURES_VALID` — no window where a reader
    /// sees the valid bit over a zero payload.
    #[test]
    fn r4_single_cache_atomic_publish_holds() {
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
        let d = flat(&read_anchor(DISPATCH));
        for needle in [
            "staticDETECTED_PLATFORM_FEATURES:AtomicU64",
            "Ordering::Acquire",
            "Ordering::Release",
            "crate::backends::x86::detect_x86_runtime_features()",
            "|FEATURES_VALID,Ordering::Release)",
        ] {
            assert!(
                d.contains(needle),
                "cache mechanism anchor gone: `{needle}`"
            );
        }
        // No second store — exactly one store site publishes the word.
        assert_eq!(
            count(&d, ".store("),
            1,
            "R-4 reopened: a second store site could tear the publish"
        );
    }

    // ── R-5 verified: eight-site census ───────────────────────────

    #[test]
    fn r5_census_holds() {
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

    // ── R-6 verified: fully checked weight plan ───────────────────

    #[test]
    fn r6_checked_plan_holds() {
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

    // ── R1R-1 closed: the phantom `sum_i8_vnni_unchecked` cite ────

    /// Re-aim (mtcore-r2-corr): the doc now names the real symbol —
    /// `dot_u8_i8_vnni_unchecked` evaluated with an all-ones
    /// activation vector — and the phantom cite is gone. The
    /// `fn sum_i8_vnni_unchecked` absence census is kept so the cite
    /// can never silently re-point at vapor.
    #[test]
    fn r1r1_phantom_cite_truth_binding() {
        let v = read_anchor(VNNI);
        assert!(
            !v.contains("sum_i8_vnni_unchecked"),
            "R1R-1 reopened: phantom cite back in vnni.rs"
        );
        let vf = flat(&v);
        for needle in [
            "identicalto`dot_u8_i8_vnni_unchecked`",
            "evaluatedwithanall-onesactivationvector",
        ] {
            assert!(vf.contains(needle), "R1R-1 anchor gone: `{needle}`");
        }
        // The cited function still does not exist anywhere in-tree.
        let mut defs = 0usize;
        let root = repo_root().join("crates/microtensor-core/src");
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("mtcore src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    defs += count(
                        &flat(&read_anchor(
                            p.strip_prefix(repo_root()).unwrap().to_str().unwrap(),
                        )),
                        "fnsum_i8_vnni_unchecked",
                    );
                }
            }
        }
        assert_eq!(
            defs, 0,
            "R1R-1 truth drifted — `sum_i8_vnni_unchecked` now exists"
        );
    }

    // ── R1R-2 closed: the Err arm now fails sign-correctly ────────

    /// Re-aim (mtcore-r2-corr): the unreachable `try_from` Err arm now
    /// falls back by sign (`< 0` → `i32::MIN`, else `i32::MAX`) instead
    /// of a fixed `i32::MAX`, and the both-signs probe test is pinned.
    #[test]
    fn r1r2_dead_fallback_truth_binding() {
        let raw = read_anchor(VNNI);
        let leg = raw
            .split("fn clamp_i64_to_i32")
            .nth(1)
            .expect("clamp_i64_to_i32 gone");
        let leg = &leg[..leg.find("pub fn").expect("clamp leg unterminated")];
        let code = flat(leg);
        for needle in [
            "ifvalue>i64::from(i32::MAX){i32::MAX}",
            "elseifvalue<i64::from(i32::MIN){i32::MIN}",
            "i32::try_from(value).unwrap_or_else(|_|{ifvalue<0{i32::MIN}else{i32::MAX}})",
        ] {
            assert!(
                code.contains(needle),
                "R1R-2 closure anchor gone: `{needle}`"
            );
        }
        assert!(
            !code.contains("unwrap_or(i32::MAX)"),
            "R1R-2 reopened: fixed-MAX Err arm returned"
        );
        // The both-signs probe test is pinned too.
        let vraw = read_anchor(VNNI);
        for needle in [
            "fn clamp_i64_to_i32_saturates_by_sign(",
            "(i64::MIN, i32::MIN)",
            "(i64::MAX, i32::MAX)",
        ] {
            assert!(vraw.contains(needle), "R1R-2 probe anchor gone: `{needle}`");
        }
    }

    // ── report + lane bookkeeping ─────────────────────────────────

    /// The review report exists with the filed verdict, tally, and
    /// both finding ids.
    #[test]
    fn report_shape() {
        let doc = read_anchor(REVIEW_MD);
        for needle in [
            "REVIEW-MTCORE-R1",
            "REVISE",
            "0c/0M/0m/2n",
            "R1R-MTCORE-1",
            "R1R-MTCORE-2",
            "6388010f",
            "8de5688a",
            "_mm512_dpbusds_epi32",
            "sum_i8_vnni_unchecked",
        ] {
            assert!(doc.contains(needle), "report anchor gone: `{needle}`");
        }
    }

    /// `| mtcore-r1-rev-1 |` is the last `|` row of `## U-ledger`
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
            last.starts_with("| mtcore-r1-rev-1 |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| mtcore-r1-rev-1 |`"
        );
        if let Some(own) = ledger
            .lines()
            .find(|l| l.starts_with("| mtcore-r1-rev-1 |"))
        {
            for cell in [
                "rev/mtcore-r1",
                "mtcore-r1-rev-1:",
                "docs/reviews/REVIEW-MTCORE-R1.md",
                "r_mtcore_r1_rev1",
                "mtcore-r1-rev-1.cmd.txt",
            ] {
                assert!(
                    own.contains(cell),
                    "| mtcore-r1-rev-1 | row missing `{cell}`"
                );
            }
        }
    }

    /// `pub mod r_mtcore_r1_rev1;` is lib.rs's LAST mod decl (or a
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
            last.trim() == "pub mod r_mtcore_r1_rev1;" || crate::successor_admits(last.trim()),
            "the last lib.rs mod is not r_mtcore_r1_rev1 or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_mtcore_r1_rev1;")
                .count(),
            1,
            "r_mtcore_r1_rev1 declared more than once"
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
            "BRANCH: rev/mtcore-r1",
            "COMMITS:",
            "SCOPE: crates/microtensor-core",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// The lane is registered in `successor_admits`:
    /// `"r_mtcore_r1_rev1"` sits inside MODS sorted between
    /// `"r_mtcore_r1_corr"` and `"r_mtcore_rev1"`, and
    /// `"| mtcore-r1-rev-1 |"` inside ROWS sorted between
    /// `"| mtcore-r1-corr |"` and `"| mtcore-rev-1 |"`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib = flat(&read_anchor(LIB_RS));
        let prev = lib
            .find("\"r_mtcore_r1_corr\",")
            .expect("MODS r1_corr missing");
        let mine = lib
            .find("\"r_mtcore_r1_rev1\",")
            .expect("MODS r_mtcore_r1_rev1 missing");
        let next = lib.find("\"r_mtcore_rev1\",").expect("MODS rev1 missing");
        assert!(
            prev < mine && mine < next,
            "MODS insert not sorted between r_mtcore_r1_corr and r_mtcore_rev1"
        );
        let prev_row = lib
            .find("\"|mtcore-r1-corr|\",")
            .expect("ROWS mtcore-r1-corr missing");
        let my_row = lib
            .find("\"|mtcore-r1-rev-1|\",")
            .expect("ROWS mtcore-r1-rev-1 missing");
        let next_row = lib
            .find("\"|mtcore-rev-1|\",")
            .expect("ROWS mtcore-rev-1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted between | mtcore-r1-corr | and | mtcore-rev-1 |"
        );
    }

    /// This lane needed zero re-aims of prior pin files — the marker
    /// `Re-aim (mtcore-r1-rev-1)` appears nowhere outside this file
    /// and lib.rs's two registration comments.
    #[test]
    fn re_aims_none_needed() {
        for path in [
            REV1_PINS,
            AUDIT_PINS,
            CORR_PINS,
            R1CORR_PINS,
            LLM_AUDIT_PINS,
        ] {
            let src = read_anchor(path);
            assert_eq!(
                count(&src, "mtcore-r1-rev-1)"),
                0,
                "{path} carries an unexpected mtcore-r1-rev-1 marker — this lane claimed no re-aims"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            count(&lib, "Re-aim (mtcore-r1-rev-1)"),
            2,
            "lib.rs should carry exactly the MODS + ROWS registration markers"
        );
    }
}
