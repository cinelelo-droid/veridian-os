//! Lane `audit/mtcore-1` (r_mtcore_audit1): the 34th external
//! adversarial cycle — the FIRST dedicated cycle on
//! `crates/microtensor-core` (2,953 LoC / 18 files): the tensor engine
//! under the assistant's model path — int4 weight-only matmul
//! primitives (scalar reference + portable cache-tiled + feature-gated
//! AVX2/AVX-512 backends), the `quant::int4` nibble pack/unpack family,
//! `quant::vnni`'s VNNI-emulation helpers, the dispatch/policy layer,
//! and `backends::x86`'s raw CPUID+XGETBV feature detector. The
//! eighth cycle (audit-llm-1) covered the *consumers*; this one reads
//! the shared numeric layer underneath them against its own
//! `VERIDIANOS_INTEGRATION_CONTRACT.md` ("unbreakable" §2 surface;
//! §9.3's kernel-proxy / no-raw-CPUID mandate).
//!
//! Verdict `findings-filed` — **0c/0M/5m/5n**. Audit lanes fix nothing
//! outside their own pins file; the finding pins stand on the offending
//! shapes verbatim so a fix (or a drift) flips them.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audit-mtcore-1.md`, names the
//!     audited tree `8da2f1eb`, carries the mandated sections
//!     (engagement/adversary/method/verdict, surfaces table, findings
//!     F-MTCORE-1-1..10, class cross-check, verified-conformant,
//!     reproductions, pins, gates) and files the honest verdict
//!     `0c/0M/5m/5n`;
//!   * the crate's conformant anchors hold verbatim — the
//!     exact-length validators over `checked_mul_len`, the
//!     `groups_per_row` zero-size typed refusal, the AVX2
//!     `runtime_x86_avx2_fma_available()` re-gate inside
//!     `*_after_validation`, the leaf-7-gated CPUID and
//!     osxsave-gated XGETBV sequence;
//!   * **F-MTCORE-1-1..10** stand on their offending shapes verbatim:
//!     the quant-family `assert!` length-panics + raw `packed[i]`
//!     indexing, the non-saturating `sum +=`/`result +=` i32
//!     accumulators, the per-call `__cpuid_count`/`_xgetbv` pair on
//!     the auto-dispatch path, the `debug_assert!`-only nibble range
//!     gate, the assert-before-`groups_per_row` ordering, the
//!     infallible `checked_packed_len` body + `.unwrap()` sites, the
//!     README phantom exports + the manifest's unexecutable
//!     "prefers AVX-512 VNNI" Auto claim, and the three decorative
//!     `portable`/`int4`/`cache-tiling` features with zero cfg gates.
//!     Re-aimed (a-mtcore-corr): all ten findings resolved — the pins
//!     below now stand on the FIXED shapes verbatim (typed refusals,
//!     saturating accumulators, the AtomicU64 detection cache, real
//!     range gates, groups_per_row-first ordering, honest signatures,
//!     truthful docs, label-only features) so a regression flips them
//!     back to RED;
//!   * the `| audit-mtcore-1 |` row is the last row of `## U-ledger`,
//!     the sidecar exists at the convention path, and
//!     `pub mod r_mtcore_audit1;` is lib.rs's last decl.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit-mtcore-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit_mtcore_1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    const CARGO: &str = "crates/microtensor-core/Cargo.toml";
    const README: &str = "crates/microtensor-core/README.md";
    const MANIFEST: &str = "crates/microtensor-core/PORT_MANIFEST.txt";
    const CONTRACT: &str = "crates/microtensor-core/VERIDIANOS_INTEGRATION_CONTRACT.md";
    const MTC_LIB: &str = "crates/microtensor-core/src/lib.rs";
    const DISPATCH: &str = "crates/microtensor-core/src/dispatch.rs";
    const SCALAR: &str = "crates/microtensor-core/src/kernels/scalar.rs";
    const TILED: &str = "crates/microtensor-core/src/kernels/tiled.rs";
    const GROUPS: &str = "crates/microtensor-core/src/quant/groups.rs";
    const INT4: &str = "crates/microtensor-core/src/quant/int4.rs";
    const VNNI: &str = "crates/microtensor-core/src/quant/vnni.rs";
    const X86: &str = "crates/microtensor-core/src/backends/x86.rs";
    const AVX2: &str = "crates/microtensor-core/src/backends/avx2.rs";
    const AVX512: &str = "crates/microtensor-core/src/backends/avx512_vnni.rs";
    const SMOKE: &str = "crates/microtensor-core/src/smoke.rs";
    const STUB: &str = "assist_engine/decode/src/stub.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Slice `src` between two verbatim markers (inclusive of neither).
    fn between<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
        let start = src
            .find(from)
            .unwrap_or_else(|| panic!("marker `{from}` missing"));
        let rest = &src[start + from.len()..];
        let end = rest
            .find(to)
            .unwrap_or_else(|| panic!("marker `{to}` missing"));
        &rest[..end]
    }

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    /// (i) The report exists at the convention path, names the audited
    /// tree, carries the mandated sections + all 10 finding blocks, and
    /// files the honest verdict counts.
    #[test]
    fn report_present_with_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "8da2f1eb",
            "findings-filed",
            "0c/0M/5m/5n",
            "audit/mtcore-1",
            "F-MTCORE-1-1",
            "F-MTCORE-1-5",
            "F-MTCORE-1-10",
            "Surfaces table",
            "Class cross-check",
            "Verified CONFORMANT",
            "Reproduction notes",
            "## ",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        // All 10 finding blocks present.
        for n in 1..=10 {
            let needle = format!("F-MTCORE-1-{n} ");
            assert!(report.contains(&needle), "report missing `{needle}`");
        }
    }

    /// (ii) `| audit-mtcore-1 |` is the last `|` row of `## U-ledger`
    /// and the sidecar carries the run fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger row");
        assert!(
            last.starts_with("| audit-mtcore-1 |") || crate::successor_admits(last), /* Re-aim (a-vfscore-r1-corr) */
            "last U-ledger row is `{last}` — expected `| audit-mtcore-1 |`"
        );
        // a-conf-corr/F-CONF-1-7: the lane's own row is looked up wherever
        // it sits — the cell checks never admit-then-skip.
        let own = ledger
            .lines()
            .find(|l| l.starts_with("| audit-mtcore-1 |"))
            .expect("| audit-mtcore-1 | ledger row missing");
        for needle in [
            "audit/mtcore-1",
            "audit-mtcore-1:",
            "docs/audit-mtcore-1.md",
            "r_mtcore_audit1",
            "audit_mtcore_1.cmd.txt",
        ] {
            assert!(own.contains(needle), "ledger row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "sidecar missing at {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("read sidecar");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: 8da2f1eb",
            "BRANCH: audit/mtcore-1",
            "COMMITS:",
            "SCOPE: crates/microtensor-core",
            "VERDICT: findings-filed",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (iii) `pub mod r_mtcore_audit1;` is the last module decl in
    /// lib.rs.
    #[test]
    fn own_mod_last_in_lib_rs() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last.trim() == "pub mod r_mtcore_audit1;" || crate::successor_admits(last.trim()), /* Re-aim (a-vfscore-r1-corr) */
            "last lib.rs decl is `{last}` — expected `pub mod r_mtcore_audit1;`"
        );
    }

    /// (iv) Crate census — all 18 source files present at their
    /// audited LoC counts (2,953 total).
    #[test]
    fn crate_source_census() {
        // Re-aim (a-mtcore-corr): the corrective grew error.rs (+3 typed
        // variants), dispatch.rs (AtomicU64 detection cache +
        // Deterministic + regression tests), int4.rs (typed refusals +
        // regression tests), vnni.rs (i64 saturating refs + long-row
        // tests) / avx2.rs / avx512_vnni.rs, and shrank lib.rs (dead
        // `extern crate alloc` removed). 18 files, 3,369 LoC.
        // Re-aim (mtcore-r1-corr): review corrective moved vnni.rs
        // (+101: per-lane dpbusds machine + 2 probe tests), avx512_vnni.rs
        // (+4: cache-routed gate), smoke.rs (+4: typed refusals), and
        // shrank features.rs (-18: std detector deleted). 18 files,
        // 3,460 LoC.
        // Re-aim (mtcore-r2-corr): vnni.rs +28 (doc cite fix +
        // sign-correct Err arm + both-signs clamp probe). 18 files,
        // 3,488 LoC.
        let files: [(&str, usize); 18] = [
            (MTC_LIB, 22),
            ("crates/microtensor-core/src/error.rs", 163),
            ("crates/microtensor-core/src/api.rs", 108),
            ("crates/microtensor-core/src/features.rs", 138),
            ("crates/microtensor-core/src/kernel.rs", 197),
            (DISPATCH, 344),
            (SMOKE, 111),
            ("crates/microtensor-core/src/kernels/mod.rs", 2),
            (SCALAR, 290),
            (TILED, 325),
            ("crates/microtensor-core/src/quant/mod.rs", 3),
            (GROUPS, 27),
            (INT4, 524),
            (VNNI, 375),
            ("crates/microtensor-core/src/backends/mod.rs", 3),
            (AVX2, 340),
            (AVX512, 217),
            (X86, 299),
        ];
        let mut total = 0usize;
        for (path, want) in files {
            let src = read_anchor(path);
            let got = src.lines().count();
            assert_eq!(got, want, "{path} line count {got} != audited {want}");
            total += got;
        }
        assert_eq!(total, 3488, "crate LoC census drifted: {total}");
    }

    /// (v) Conformant anchors — the verified-SOUND machinery keeps its
    /// shape: exact-length validators over `checked_mul_len`, the
    /// `groups_per_row` zero refusal, the AVX2 runtime re-gate, and the
    /// spec-order CPUID/XGETBV sequence.
    #[test]
    fn conformant_anchors_hold() {
        let scalar = flat(&read_anchor(SCALAR));
        for needle in [
            "checked_mul_len(m,k,\"m*kforX\")",
            "checked_mul_len(n,packed_k,",
            "checked_mul_len(m,n,\"m*nforC\")",
            "ifx.len()!=expected_x",
            "ifpacked_w.len()!=expected_w",
            "ifc.len()!=expected_c",
        ] {
            assert!(
                scalar.contains(needle),
                "scalar validator drifted: `{needle}`"
            );
        }

        let groups = flat(&read_anchor(GROUPS));
        for needle in [
            "ifgroup_size==0{",
            "returnErr(MicroTensorError::InvalidGroupSize",
            "k/group_size+usize::from(k%group_size!=0)",
        ] {
            assert!(
                groups.contains(needle),
                "groups_per_row drifted: `{needle}`"
            );
        }

        // AVX2 re-gate: the runtime check is inside the entry body, so a
        // forged PlatformFeatures cannot reach the target_feature fns.
        let avx2 = flat(&read_anchor(AVX2));
        assert!(
            count(&avx2, "if!runtime_x86_avx2_fma_available(){") >= 2,
            "avx2 runtime re-gate missing"
        );
        assert!(
            count(&avx2, "#[target_feature(enable=\"avx2,fma\")]") >= 2,
            "avx2 target_feature arms drifted"
        );

        // CPUID/XGETBV legality ordering in the detector.
        let x86 = flat(&read_anchor(X86));
        for needle in [
            "letmax_leaf=__cpuid_count(0,0).eax;",
            "ifmax_leaf>=7{",
            "letxcr0=unsafe{_xgetbv(0)};",
            "self.x86_xsave&&self.x86_osxsave",
        ] {
            assert!(
                x86.contains(needle),
                "x86 detect sequence drifted: `{needle}`"
            );
        }
    }

    /// (vi) F-MTCORE-1-1 — the contract-sanctioned `quant::int4::*`
    /// family panics on length miscounts: `assert!`s plus raw indexing
    /// in `get_i4`/`set_i4`, vs the matmul door's typed errors.
    /// Re-aimed (a-mtcore-corr): resolved — every public entry point
    /// refuses miscounts with typed `InvalidLength`/`InvalidIndex`/
    /// `InvalidValue` errors and no `assert!`/raw-indexing panic channel
    /// remains on the production input path.
    #[test]
    fn f1_quant_int4_panic_surface() {
        let int4 = flat(&read_anchor(INT4));
        // Typed refusals stand where the panic-channel asserts stood.
        for needle in [
            "ifpacked.len()<required{returnErr(MicroTensorError::InvalidLength{name:\"packed\",",
            "ifout.len()<k{returnErr(MicroTensorError::InvalidLength{name:\"out\",",
            "ifscales.len()<groups{returnErr(MicroTensorError::InvalidLength{name:\"scales\",",
            "pubfnquantize_row_symmetric_i4(row:&[f32],packed:&mut[u8])->MicroTensorResult<f32>{",
        ] {
            assert!(int4.contains(needle), "F-1 closure anchor gone: `{needle}`");
        }
        // The leaf accessors bounds-check via `get`/`get_mut` into
        // `InvalidIndex` instead of raw `packed[i]` panics.
        for needle in [
            "letbyte=*packed.get(index/2).ok_or(MicroTensorError::InvalidIndex{",
            "packed.get_mut(index/2).ok_or(MicroTensorError::InvalidIndex{",
        ] {
            assert!(
                int4.contains(needle),
                "F-1 checked-access anchor gone: `{needle}`"
            );
        }
        // The unbreakable-surface claim the panic channel contradicted —
        // it is now actually true.
        let contract = read_anchor(CONTRACT);
        assert!(
            contract.contains("quant::int4::*") && contract.contains("unbreakable"),
            "contract §2 unbreakable-surface anchor drifted"
        );
        // No assert!/raw-index panic channel remains in production code.
        let prod = int4
            .split("#[cfg(test)]")
            .next()
            .expect("int4 test module gone");
        assert!(
            !prod.contains("assert!("),
            "F-1 reopened: assert! returned to the int4 input path"
        );
        for needle in [
            "letbyte=packed[index/2];",
            "letbyte=&mutpacked[byte_index];",
        ] {
            assert!(
                !prod.contains(needle),
                "F-1 reopened: raw indexing back at `{needle}`"
            );
        }
    }

    /// (vii) F-MTCORE-1-2 — the VNNI reference accumulators run
    /// non-saturating `i32` adds while documenting `dpbusds` parity.
    /// Re-aimed (a-mtcore-corr): resolved — the references accumulate in
    /// saturating `i64` and clamp to `i32`, so the documented
    /// `_mm512_dpbusds_epi32` parity holds on long rows.
    /// Re-aimed (mtcore-r1-corr): the i64-clamp regime was falsified by
    /// REVIEW-MTCORE-1 R-1 — the references now run the exact per-lane
    /// `dpbusds` machine (`dpbusds_lane_fold`) and are bit-for-bit
    /// identical to the hardware arm.
    #[test]
    fn f2_vnni_reference_wrapping_i32() {
        let vnni = flat(&read_anchor(VNNI));
        for needle in [
            "fndpbusds_lane_fold(len:usize,product:implFn(usize)->i32)->i32",
            "letmutlanes=[0i32;16];",
            "*acc=acc.saturating_add(quad);",
            "result=result.saturating_add(product(i));",
            "i64::from(raw_dot)-correction",
            "_mm512_dpbusds_epi32",
        ] {
            assert!(vnni.contains(needle), "F-2 closure anchor gone: `{needle}`");
        }
        // The wrapping i32 accumulators are gone — and the
        // single-accumulator i64 regime is gone too.
        for needle in [
            "sum+=(x_valasi32)*(w_valasi32);",
            "sum+=vasi32;",
            "letmutsum:i64=0;",
            ".clamp(i32::MINasi64,i32::MAXasi64)",
        ] {
            assert!(
                !vnni.contains(needle),
                "F-2/R-1 reopened: divergent accumulator back at `{needle}`"
            );
        }
        // The default-build fallback arm that reaches the reference.
        let avx512 = flat(&read_anchor(AVX512));
        assert!(
            avx512.contains("dot_u8_i8_reference"),
            "F-2 fallback anchor gone"
        );
    }

    /// (viii) F-MTCORE-1-3 — `dot_u8_i8_vnni_unchecked` mixes regimes:
    /// saturating lanes, wrapping reduce, non-saturating tail.
    /// Re-aimed (a-mtcore-corr): resolved — the horizontal reduce is a
    /// saturating manual lane fold and the scalar tail saturates, so the
    /// whole function runs the dpbusds accumulate regime.
    #[test]
    fn f3_vnni_unchecked_mixed_saturation() {
        let avx512 = flat(&read_anchor(AVX512));
        for needle in [
            "_mm512_dpbusds_epi32(acc,x_vec,w_vec);",
            "acc_lane.saturating_add(lane)",
            "result=result.saturating_add((x_u8[i]asi32)*(w_i8[i]asi32));",
        ] {
            assert!(
                avx512.contains(needle),
                "F-3 closure anchor gone: `{needle}`"
            );
        }
        // The wrapping reduce + non-saturating tail are gone.
        for needle in [
            "_mm512_reduce_add_epi32(acc)",
            "result+=(x_u8[i]asi32)*(w_i8[i]asi32);",
        ] {
            assert!(
                !avx512.contains(needle),
                "F-3 reopened: mixed regime back at `{needle}`"
            );
        }
    }

    /// (ix) F-MTCORE-1-4 — per-call raw CPUID+XGETBV on the
    /// auto-dispatch path; contract §9.3 mandates a kernel proxy and
    /// names the wrong mechanism.
    #[test]
    fn f4_raw_cpuid_on_dispatch_path() {
        let x86 = flat(&read_anchor(X86));
        for needle in [
            "__cpuid_count(0,0)",
            "__cpuid_count(1,0)",
            "__cpuid_count(7,0)",
            "_xgetbv(0)",
        ] {
            assert!(x86.contains(needle), "F-4 detector anchor gone: `{needle}`");
        }
        let dispatch = flat(&read_anchor(DISPATCH));
        // Re-aimed (a-mtcore-corr): the auto doors still route through
        // `detect_runtime_platform_features()` — now backed by a
        // benign-once AtomicU64 cache (one CPUID+XGETBV probe per
        // process, Acquire/Release publication).
        assert!(
            count(&dispatch, "detect_runtime_platform_features()") >= 3,
            "F-4 auto-dispatch detector callsites drifted"
        );
        for needle in [
            "staticDETECTED_PLATFORM_FEATURES:AtomicU64",
            "FEATURES_VALID",
            "Ordering::Acquire",
            "crate::backends::x86::detect_x86_runtime_features()",
        ] {
            assert!(
                dispatch.contains(needle),
                "F-4 cache anchor gone: `{needle}`"
            );
        }
        // Contract §9.3 now names the real mechanism honestly.
        let contract = flat(&read_anchor(CONTRACT));
        for needle in [
            "detect_runtime_platform_features()",
            "is_x86_feature_detected!",
            "cachedonceperprocess",
            "AtomicU64",
            "noper-callprobinginRing3",
        ] {
            assert!(
                contract.contains(needle),
                "F-4 contract anchor gone: `{needle}`"
            );
        }
    }

    /// (x) F-MTCORE-1-5 — `DispatchPolicy::Auto` silently swaps FP
    /// accumulation order: AVX2 lane-parallel vs scalar sequential.
    #[test]
    fn f5_auto_semantic_switch() {
        let dispatch = flat(&read_anchor(DISPATCH));
        assert!(
            dispatch.contains(
                "DispatchPolicy::Auto=>{ifkernel::is_dispatchable(kernel::AVX2_INT4_INFO,features){kernel::AVX2_INT4_INFO"
            ),
            "F-5 Auto-prefers-AVX2 arm gone"
        );
        let avx2 = flat(&read_anchor(AVX2));
        for needle in [
            "acc_vec=_mm256_fmadd_ps(x_vec,w_vec,acc_vec);",
            "horizontal_sum_f32x8(acc_vec)",
        ] {
            assert!(
                avx2.contains(needle),
                "F-5 AVX2 lane-sum anchor gone: `{needle}`"
            );
        }
        let scalar = flat(&read_anchor(SCALAR));
        assert!(
            scalar.contains("acc+=x_row[col_k]*w;"),
            "F-5 scalar sequential anchor gone"
        );
        // Re-aimed (a-mtcore-corr): the silent order swap is now
        // documented on the enum + README, and `Deterministic` pins the
        // sequential scalar kernel explicitly.
        assert!(
            dispatch.contains("DispatchPolicy::Deterministic"),
            "F-5 Deterministic policy variant gone"
        );
        let readme = flat(&read_anchor(README));
        assert!(
            readme.contains("bit-exact") && readme.contains("Deterministic"),
            "F-5 README determinism disclosure gone"
        );
    }

    /// (xi) F-MTCORE-1-6 — `encode_i4`/`set_i4` gate the range check
    /// behind `debug_assert!` and mask with `& 0x0f` in release.
    /// Re-aimed (a-mtcore-corr): resolved — `encode_i4` refuses
    /// out-of-range values with typed `InvalidValue` and no
    /// `debug_assert!` gate remains in production code.
    #[test]
    fn f6_i4_range_gate_debug_only() {
        let int4 = flat(&read_anchor(INT4));
        let prod = int4
            .split("#[cfg(test)]")
            .next()
            .expect("int4 test module gone");
        for needle in [
            "pubfnencode_i4(value:i8)->MicroTensorResult<u8>{",
            "if!(INT4_MIN..=INT4_MAX).contains(&value){returnErr(MicroTensorError::InvalidValue{",
            "Ok((valueasu8)&0x0f)",
        ] {
            assert!(prod.contains(needle), "F-6 closure anchor gone: `{needle}`");
        }
        assert!(
            !prod.contains("debug_assert!"),
            "F-6 reopened: debug_assert!-only gate returned"
        );
    }

    /// (xii) F-MTCORE-1-7 — grouped quantize/dequantize assert on
    /// buffer lengths BEFORE the typed `groups_per_row` refusal.
    #[test]
    fn f7_grouped_check_ordering() {
        let int4 = flat(&read_anchor(INT4));
        // In the grouped quantize door: assert(packed) precedes
        // groups_per_row(...) — panic shadows InvalidGroupSize.
        let body = between(
            &int4,
            "pubfnquantize_row_symmetric_i4_grouped(",
            "pubfndequantize_row_i4_grouped(",
        );
        // Re-aimed (a-mtcore-corr): resolved — the typed
        // `groups_per_row` refusal runs FIRST in both grouped doors and
        // no `assert!` remains in either body.
        let gpos = body
            .find("groups_per_row(row.len(),group_size)?;")
            .expect("F-7 groups_per_row callsite gone");
        let len_pos = body
            .find("ifpacked.len()<required{")
            .expect("F-7 grouped length check gone");
        assert!(
            gpos < len_pos,
            "F-7 reopened: buffer-length check shadows the group_size refusal"
        );
        assert!(
            !body.contains("assert!("),
            "F-7 reopened: assert! returned to grouped quantize"
        );
        // Same ordering in the grouped dequantize door.
        let dbody = between(&int4, "pubfndequantize_row_i4_grouped(", "#[cfg(test)]");
        let dgpos = dbody
            .find("groups_per_row(k,group_size)?;")
            .expect("F-7 dequant groups_per_row gone");
        let dout = dbody
            .find("ifout.len()<k{")
            .expect("F-7 dequant length check gone");
        assert!(
            dgpos < dout,
            "F-7 reopened: dequant buffer check shadows group_size refusal"
        );
        assert!(
            !dbody.contains("assert!("),
            "F-7 reopened: assert! returned to grouped dequantize"
        );
    }

    /// (xiii) F-MTCORE-1-8 — `checked_packed_len` is infallible; dead
    /// `?`/`.unwrap()` at the callsites.
    /// Re-aimed (a-mtcore-corr): resolved — the function is retired;
    /// `packed_len` is an honest infallible `pub const fn` and every
    /// caller uses it directly.
    #[test]
    fn f8_checked_packed_len_infallible() {
        let int4 = flat(&read_anchor(INT4));
        assert!(
            int4.contains("pubconstfnpacked_len(values:usize)->usize{"),
            "F-8 honest packed_len signature gone"
        );
        assert!(
            !int4.contains("checked_packed_len"),
            "F-8 reopened: infallible checked_packed_len returned"
        );
        let avx2 = flat(&read_anchor(AVX2));
        assert!(
            count(&avx2, "packed_len(k)") >= 2,
            "F-8 avx2 packed_len sites drifted"
        );
        for src in [SCALAR, TILED] {
            let body = flat(&read_anchor(src));
            assert!(
                !body.contains("checked_packed_len"),
                "F-8 reopened: checked_packed_len back in {src}"
            );
        }
    }

    /// (xiv) F-MTCORE-1-9 — doc drift: README phantom exports + the
    /// manifest's unexecutable "Auto prefers AVX-512 VNNI" claim.
    #[test]
    fn f9_doc_drift_phantom_api_and_512_preference() {
        // Re-aimed (a-mtcore-corr): resolved — the phantom API surface
        // is gone from the README; the pins now forbid its return.
        let readme = flat(&read_anchor(README));
        for needle in [
            "TensorView",
            "TensorMut",
            "QuantizedInt4",
            "matmul_f32,",
            "matmul_int4",
        ] {
            assert!(
                !readme.contains(needle),
                "F-9 reopened: README phantom `{needle}` back"
            );
        }
        let lib = flat(&read_anchor(MTC_LIB));
        assert!(
            !lib.contains("TensorView")
                && !lib.contains("matmul_f32,")
                && !lib.contains("matmul_int4"),
            "F-9 closed? the phantom API was actually implemented"
        );
        let manifest = flat(&read_anchor(MANIFEST));
        assert!(
            !manifest.contains("prefersAVX-512VNNIif:"),
            "F-9 reopened: the unexecutable 512-preference claim returned"
        );
        assert!(
            manifest.contains("NEVERselectsAVX-512VNNI"),
            "F-9 manifest never-selects disclosure gone"
        );
        // Auto's selection set has no 512 arm.
        let dispatch = flat(&read_anchor(DISPATCH));
        let auto_arm = between(
            &dispatch,
            "DispatchPolicy::Auto=>{",
            "DispatchPolicy::PortableTiled=>",
        );
        assert!(
            !auto_arm.contains("AVX512"),
            "F-9 closed? Auto gained an AVX-512 selection"
        );
        // smoke.rs self-test failures now carry their own variant.
        let smoke = flat(&read_anchor(SMOKE));
        assert!(
            smoke.contains("MicroTensorError::SelfTest"),
            "F-9 smoke SelfTest variant gone"
        );
        assert!(
            !smoke.contains("MicroTensorError::UnsupportedKernel"),
            "F-9 reopened: UnsupportedKernel mislabel returned to smoke"
        );
    }

    /// (xv) F-MTCORE-1-10 — the `portable`/`int4`/`cache-tiling`
    /// features gate nothing; `alloc` is an unused extern.
    #[test]
    fn f10_decorative_features() {
        let cargo = flat(&read_anchor(CARGO));
        for needle in [
            "portable=[]",
            "int4=[]",
            "cache-tiling=[]",
            "alloc=[]",
            "default=[\"portable\",\"int4\",\"cache-tiling\"]",
        ] {
            assert!(
                cargo.contains(needle),
                "F-10 feature anchor gone: `{needle}`"
            );
        }
        // Zero cfg-gates on the three decorative features crate-wide.
        let mut gated = 0usize;
        for path in [
            MTC_LIB, DISPATCH, SCALAR, TILED, GROUPS, INT4, VNNI, X86, AVX2, AVX512, SMOKE,
        ] {
            gated += count(&read_anchor(path), "feature = \"portable\"");
            gated += count(&read_anchor(path), "feature = \"int4\"");
            gated += count(&read_anchor(path), "feature = \"cache-tiling\"");
        }
        assert_eq!(gated, 0, "F-10 closed? a decorative feature now gates code");
        // Re-aimed (a-mtcore-corr): resolved — the unused alloc extern is
        // removed and Cargo.toml documents the labels as no-ops.
        let lib = flat(&read_anchor(MTC_LIB));
        assert!(
            !lib.contains("externcratealloc"),
            "F-10 reopened: dead alloc extern returned"
        );
        assert!(
            cargo.contains("compatibilitylabel"),
            "F-10 Cargo.toml label-features disclosure gone"
        );
    }

    /// (xvi) Caller census — the in-tree callers keep their audited
    /// shape: stub.rs's matvec slices arena ranges then calls the
    /// dispatch door; the crate is not on the GGUF path.
    #[test]
    fn caller_census_stub_dispatch_and_quantize() {
        let stub = flat(&read_anchor(STUB));
        for needle in [
            "matmul_f32_i4_rows_dispatch_into(",
            "quantize_row_symmetric_i4(",
            "packed_len(",
        ] {
            assert!(
                stub.contains(needle),
                "caller census anchor gone: `{needle}`"
            );
        }
        let gguf = read_anchor("assist_engine/decode/src/gguf_model.rs");
        assert!(
            !gguf.contains("microtensor_core"),
            "caller census drifted — GGUF path now calls the audited crate"
        );
    }
}
