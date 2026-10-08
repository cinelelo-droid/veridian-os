//! Lane `a/mtcore-corr` (r_mtcore_corr): the audit-mtcore-1 corrective —
//! closes all ten findings of `docs/audit-mtcore-1.md` against
//! `crates/microtensor-core` (the int4 weight-only tensor core under the
//! assistant's model path):
//!
//!   * F-MTCORE-1-1 (minor): `quant::int4::*` panic-on-input surface —
//!     every public entry point now refuses caller miscounts with typed
//!     `InvalidLength`/`InvalidIndex`/`InvalidValue` (`get`/`get_mut` +
//!     `ok_or`, never `assert!`/raw indexing); the contract §2
//!     "unbreakable" claim is now literally true.
//!   * F-MTCORE-1-2 (minor): `dot_u8_i8_*_reference`/`sum_i8_reference`
//!     accumulate in saturating `i64` + clamp to `i32` — the documented
//!     `_mm512_dpbusds_epi32` parity holds on long rows.
//!   * F-MTCORE-1-3 (minor): `dot_u8_i8_vnni_unchecked` runs one regime —
//!     saturating manual lane fold (`storeu` + `saturating_add` fold) and
//!     a saturating scalar tail; `_mm512_reduce_add_epi32` is gone.
//!   * F-MTCORE-1-4 (minor): `detect_runtime_platform_features()` is a
//!     benign-once probe — the CPUID+XGETBV result is published in an
//!     `AtomicU64` (Acquire/Release) and every later call reads the
//!     cache; contract §9.3/§9.1 reworded to the real mechanism.
//!   * F-MTCORE-1-5 (minor): `DispatchPolicy::Auto`'s accumulation-order
//!     swap is documented on the enum + README, and a new
//!     `DispatchPolicy::Deterministic` pins the sequential scalar kernel.
//!   * F-MTCORE-1-6 (nit): `encode_i4`/`set_i4` range check is a real
//!     typed `InvalidValue` refusal — the `debug_assert!` gate is gone.
//!   * F-MTCORE-1-7 (nit): grouped quantize/dequantize consult
//!     `groups_per_row` FIRST — `group_size == 0` refuses
//!     `InvalidGroupSize` before any buffer-length check.
//!   * F-MTCORE-1-8 (nit): `checked_packed_len` retired — `packed_len`
//!     is an honest infallible `pub const fn`; the five dead
//!     `?`/`.unwrap()` sites call it directly.
//!   * F-MTCORE-1-9 (nit): README phantom exports (`TensorView`/
//!     `matmul_f32`/…) and the manifest's unexecutable "Auto prefers
//!     AVX-512 VNNI" claim are replaced by the real surface; smoke.rs
//!     self-test failures carry `MicroTensorError::SelfTest`.
//!   * F-MTCORE-1-10 (nit): `portable`/`int4`/`cache-tiling`/`alloc`
//!     documented as compatibility labels (gate no code); the dead
//!     `extern crate alloc` is removed.
//!   * lane bookkeeping: `| a-mtcore-corr |` at `## U-ledger` END,
//!     `pub mod r_mtcore_corr;` at lib.rs END, sidecar at the
//!     convention path, `a-mtcore-corr` re-aim census on
//!     r_mtcore_audit1.rs, report at `docs/corr/A-MTCORE-1-CORRECTIVE.md`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    /// `a-mtcore-corr` mentions inside the audit pin file (re-aim notes).
    const REAIM_COUNT_AUDIT_FILE: usize = 12;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-mtcore-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CORR_MD: &str = "docs/corr/A-MTCORE-1-CORRECTIVE.md";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_mtcore_audit1.rs";

    const CARGO: &str = "crates/microtensor-core/Cargo.toml";
    const README: &str = "crates/microtensor-core/README.md";
    const MANIFEST: &str = "crates/microtensor-core/PORT_MANIFEST.txt";
    const CONTRACT: &str = "crates/microtensor-core/VERIDIANOS_INTEGRATION_CONTRACT.md";
    const MTC_LIB: &str = "crates/microtensor-core/src/lib.rs";
    const ERRORS: &str = "crates/microtensor-core/src/error.rs";
    const DISPATCH: &str = "crates/microtensor-core/src/dispatch.rs";
    const SCALAR: &str = "crates/microtensor-core/src/kernels/scalar.rs";
    const TILED: &str = "crates/microtensor-core/src/kernels/tiled.rs";
    const INT4: &str = "crates/microtensor-core/src/quant/int4.rs";
    const VNNI: &str = "crates/microtensor-core/src/quant/vnni.rs";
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

    /// Everything below the `## U-ledger` heading.
    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    // ---------------------------------------------------------------
    // F-MTCORE-1-1 + F-MTCORE-1-6 + F-MTCORE-1-7 — closed: the int4
    // family refuses caller miscounts with typed errors; zero panic
    // channels and zero debug-only gates remain in production code.
    // ---------------------------------------------------------------
    #[test]
    fn f1_f6_f7_int4_typed_refusals_and_ordering() {
        let int4 = flat(&read_anchor(INT4));
        let prod = int4
            .split("#[cfg(test)]")
            .next()
            .expect("int4 test module gone");

        // Result-returning public surface.
        for needle in [
            "pubfnquantize_row_symmetric_i4(row:&[f32],packed:&mut[u8])->MicroTensorResult<f32>{",
            "pubfndequantize_row_i4(packed:&[u8],k:usize,scale:f32,out:&mut[f32],)->MicroTensorResult<()>{",
            "pubfnget_i4(packed:&[u8],index:usize)->MicroTensorResult<i8>{",
            "pubfnset_i4(packed:&mut[u8],index:usize,value:i8)->MicroTensorResult<()>{",
            "pubfnencode_i4(value:i8)->MicroTensorResult<u8>{",
        ] {
            assert!(prod.contains(needle), "F-1 Result signature gone: `{needle}`");
        }
        // Typed refusals (F-1) + the InvalidIndex leaf checks.
        for needle in [
            "MicroTensorError::InvalidLength{name:\"packed\"",
            "MicroTensorError::InvalidLength{name:\"out\"",
            "MicroTensorError::InvalidLength{name:\"scales\"",
            "packed.get(index/2).ok_or(MicroTensorError::InvalidIndex{",
            "packed.get_mut(index/2).ok_or(MicroTensorError::InvalidIndex{",
        ] {
            assert!(prod.contains(needle), "F-1 typed refusal gone: `{needle}`");
        }
        // F-6: the real range gate + no debug-only gate anywhere.
        assert!(
            prod.contains("if!(INT4_MIN..=INT4_MAX).contains(&value){returnErr(MicroTensorError::InvalidValue{"),
            "F-6 InvalidValue range gate gone"
        );
        assert!(
            !prod.contains("debug_assert!"),
            "F-6 reopened: debug_assert!-only gate returned"
        );
        // No panic channel remains anywhere in the production body.
        assert!(
            !prod.contains("assert!(") && !prod.contains("packed[index/2]"),
            "F-1 reopened: panic-on-input channel returned"
        );
        // F-7: groups_per_row precedes the buffer checks in both doors.
        let qbody = between(
            &int4,
            "pubfnquantize_row_symmetric_i4_grouped(",
            "pubfndequantize_row_i4_grouped(",
        );
        assert!(
            qbody.find("groups_per_row(row.len(),group_size)?;")
                < qbody.find("ifpacked.len()<required{"),
            "F-7 reopened: quantize buffer check shadows group_size refusal"
        );
        let dbody = between(&int4, "pubfndequantize_row_i4_grouped(", "#[cfg(test)]");
        assert!(
            dbody.find("groups_per_row(k,group_size)?;") < dbody.find("ifout.len()<k{"),
            "F-7 reopened: dequant buffer check shadows group_size refusal"
        );
        // The new error variants exist.
        let errors = flat(&read_anchor(ERRORS));
        for needle in ["InvalidIndex{name:", "InvalidValue{name:", "SelfTest{name:"] {
            assert!(errors.contains(needle), "error variant `{needle}` gone");
        }
    }

    // ---------------------------------------------------------------
    // F-MTCORE-1-2 + F-MTCORE-1-3 — closed: saturating accumulators in
    // the references and in the feature-gated VNNI kernel.
    // Re-aim (mtcore-r1-corr): the i64-clamp references were falsified
    // by REVIEW-MTCORE-1 R-1 — they now run the exact per-lane
    // `dpbusds` machine (`dpbusds_lane_fold`).
    // ---------------------------------------------------------------
    #[test]
    fn f2_f3_saturating_vnni_paths() {
        let vnni = flat(&read_anchor(VNNI));
        for needle in [
            "fndpbusds_lane_fold(len:usize,product:implFn(usize)->i32)->i32",
            "letmutlanes=[0i32;16];",
            "*acc=acc.saturating_add(quad);",
            "acc.saturating_add(*lane)",
            "result=result.saturating_add(product(i));",
            "i64::from(raw_dot)-correction",
        ] {
            assert!(
                vnni.contains(needle),
                "F-2 per-lane accumulator gone: `{needle}`"
            );
        }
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

        let avx512 = flat(&read_anchor(AVX512));
        for needle in [
            "_mm512_dpbusds_epi32(acc,x_vec,w_vec);",
            "acc_lane.saturating_add(lane)",
            "result=result.saturating_add((x_u8[i]asi32)*(w_i8[i]asi32));",
        ] {
            assert!(
                avx512.contains(needle),
                "F-3 saturating arm gone: `{needle}`"
            );
        }
        for needle in [
            "_mm512_reduce_add_epi32(acc)",
            "result+=(x_u8[i]asi32)*(w_i8[i]asi32);",
        ] {
            assert!(
                !avx512.contains(needle),
                "F-3 reopened: mixed-saturation regime back at `{needle}`"
            );
        }
    }

    // ---------------------------------------------------------------
    // F-MTCORE-1-4 + F-MTCORE-1-5 — closed: once-per-process cached
    // detection + documented determinism + explicit Deterministic arm.
    // ---------------------------------------------------------------
    #[test]
    fn f4_f5_detection_cache_and_determinism() {
        let dispatch = flat(&read_anchor(DISPATCH));
        for needle in [
            "staticDETECTED_PLATFORM_FEATURES:AtomicU64",
            "constFEATURES_VALID:u64",
            "Ordering::Acquire",
            "Ordering::Release",
            "fnpack_platform_features(",
            "fnunpack_platform_features(",
        ] {
            assert!(
                dispatch.contains(needle),
                "F-4 cache mechanism gone: `{needle}`"
            );
        }
        // Exactly one raw-probe call site — inside the detector fn.
        assert_eq!(
            count(
                &dispatch,
                "crate::backends::x86::detect_x86_runtime_features()"
            ),
            1,
            "F-4 reopened: a second raw-CPUID call site appeared"
        );
        // F-5: Deterministic arm + documented non-bit-exactness.
        assert!(
            dispatch.contains("DispatchPolicy::Deterministic=>kernel::SCALAR_REFERENCE_INFO"),
            "F-5 Deterministic arm gone"
        );
        let readme = flat(&read_anchor(README));
        assert!(
            readme.contains("bit-exact") && readme.contains("Deterministic"),
            "F-5 README determinism disclosure gone"
        );
        // Contract §9.3 names the cache mechanism honestly.
        let contract = flat(&read_anchor(CONTRACT));
        for needle in [
            "cachedonceperprocess",
            "AtomicU64",
            "noper-callprobinginRing3",
        ] {
            assert!(
                contract.contains(needle),
                "F-4 contract wording gone: `{needle}`"
            );
        }
    }

    // ---------------------------------------------------------------
    // F-MTCORE-1-8 — closed: `packed_len` is the honest infallible
    // const fn; `checked_packed_len` is gone crate-wide and every
    // caller uses the plain name.
    // ---------------------------------------------------------------
    #[test]
    fn f8_packed_len_honest_infallible() {
        let int4 = flat(&read_anchor(INT4));
        assert!(
            int4.contains("pubconstfnpacked_len(values:usize)->usize{"),
            "F-8 honest packed_len signature gone"
        );
        for path in [
            INT4, SCALAR, TILED, AVX2, AVX512, DISPATCH, SMOKE, ERRORS, MTC_LIB,
        ] {
            let src = flat(&read_anchor(path));
            assert!(
                !src.contains("checked_packed_len"),
                "F-8 reopened: checked_packed_len back in {path}"
            );
        }
        for path in [SCALAR, TILED, AVX2] {
            let src = flat(&read_anchor(path));
            assert!(
                count(&src, "packed_len(k)") >= 2,
                "F-8 caller drifted in {path}: plain packed_len site gone"
            );
        }
    }

    // ---------------------------------------------------------------
    // F-MTCORE-1-9 + F-MTCORE-1-10 — closed: docs match the real
    // export/feature truth; decorative features are documented labels;
    // the dead alloc extern is removed.
    // ---------------------------------------------------------------
    #[test]
    fn f9_f10_doc_truth_and_feature_labels() {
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
                "F-9 reopened: README phantom export `{needle}` back"
            );
        }
        assert!(
            readme.contains("neverselectsAVX-512VNNI") || readme.contains("neverauto-selected"),
            "F-9 README never-selects disclosure gone"
        );

        let manifest = flat(&read_anchor(MANIFEST));
        assert!(
            !manifest.contains("prefersAVX-512VNNIif:"),
            "F-9 reopened: unexecutable 512-preference claim back"
        );
        assert!(
            manifest.contains("NEVERselectsAVX-512VNNI"),
            "F-9 manifest never-selects disclosure gone"
        );

        let smoke = flat(&read_anchor(SMOKE));
        assert!(
            smoke.contains("MicroTensorError::SelfTest"),
            "F-9 smoke SelfTest variant gone"
        );
        assert!(
            !smoke.contains("UnsupportedKernel"),
            "F-9 reopened: UnsupportedKernel mislabel back in smoke"
        );

        // F-10: labels documented + gates remain absent.
        let cargo = flat(&read_anchor(CARGO));
        for needle in [
            "portable=[]",
            "int4=[]",
            "cache-tiling=[]",
            "alloc=[]",
            "compatibilitylabel",
        ] {
            assert!(
                cargo.contains(needle),
                "F-10 Cargo label anchor gone: `{needle}`"
            );
        }
        let lib = flat(&read_anchor(MTC_LIB));
        assert!(
            !lib.contains("externcratealloc"),
            "F-10 reopened: dead alloc extern returned"
        );
        let mut gated = 0usize;
        for path in [
            MTC_LIB, ERRORS, DISPATCH, SCALAR, TILED, INT4, VNNI, AVX2, AVX512, SMOKE,
        ] {
            let src = read_anchor(path);
            gated += count(&src, "feature = \"portable\"");
            gated += count(&src, "feature = \"int4\"");
            gated += count(&src, "feature = \"cache-tiling\"");
        }
        assert_eq!(gated, 0, "a label feature now gates code");
    }

    // ---------------------------------------------------------------
    // Regression coverage — the crate's own suite gained the mandated
    // cases: typed refusals (not panics), long-row saturation parity,
    // ordering-before-indexing, idempotent cached detection.
    // ---------------------------------------------------------------
    #[test]
    fn regression_tests_present_in_crate_suite() {
        let int4 = read_anchor(INT4);
        for needle in [
            "fn encode_i4_refuses_out_of_range_values(",
            "fn get_i4_refuses_index_past_extent(",
            "fn set_i4_refuses_index_past_extent_and_bad_value(",
            "fn quantize_refuses_short_packed_with_typed_error(",
            "fn dequantize_refuses_short_buffers_with_typed_errors(",
            "fn grouped_quantize_group_size_wins_over_buffer_lengths(",
            "fn grouped_dequantize_group_size_wins_over_buffer_lengths(",
            "fn grouped_quantize_refuses_short_scales_with_typed_error(",
        ] {
            assert!(
                int4.contains(needle),
                "int4 regression test gone: `{needle}`"
            );
        }
        let vnni = read_anchor(VNNI);
        for needle in [
            "fn dot_u8_i8_reference_saturates_on_long_rows(",
            "fn sum_i8_reference_saturates_on_long_rows(",
            "fn zero_point_correction_saturates_instead_of_wrapping(",
            "fn dot_u8_i8_reference_refuses_length_mismatch(",
        ] {
            assert!(
                vnni.contains(needle),
                "vnni regression test gone: `{needle}`"
            );
        }
        let dispatch = read_anchor(DISPATCH);
        for needle in [
            "fn detected_platform_features_cache_is_idempotent(",
            "fn deterministic_selects_scalar_reference_on_any_features(",
            "fn packed_platform_features_roundtrips(",
        ] {
            assert!(
                dispatch.contains(needle),
                "dispatch regression test gone: `{needle}`"
            );
        }
    }

    // ---------------------------------------------------------------
    // Caller drift — the sole in-tree caller kept its audited shape:
    // stub.rs calls the dispatch door + quantize and the GGUF path
    // stays clean. Re-aim (mtcore-r1-corr): REVIEW-MTCORE-1 R-6 —
    // `for_config` checks every inner product and the quantize closure
    // is a typed `WeightArenaTooSmall` refusal (526 LoC, no `.expect`,
    // no slice-index panic leg).
    // ---------------------------------------------------------------
    #[test]
    fn caller_census_stub_shape_held() {
        let stub = read_anchor(STUB);
        assert_eq!(stub.lines().count(), 526, "stub.rs LoC drifted");
        let flat_stub = flat(&stub);
        for needle in [
            "matmul_f32_i4_rows_dispatch_into(",
            "quantize_row_symmetric_i4(row_in,dst)?",
            "packed_len(",
            "rows.checked_mul(packed_len(k))",
            ".get_mut(row_start..row_end)",
        ] {
            assert!(
                flat_stub.contains(needle),
                "caller census anchor gone: `{needle}`"
            );
        }
        for absent in [".expect(\"dstispacked_len(k)\")", "&mutpacked[p_off"] {
            assert!(
                !flat_stub.contains(absent),
                "R-6 reopened: panic leg back at `{absent}`"
            );
        }
        let gguf = read_anchor("assist_engine/decode/src/gguf_model.rs");
        assert!(
            !gguf.contains("microtensor_core"),
            "caller census drifted — GGUF path now calls the crate"
        );
    }

    // ---------------------------------------------------------------
    // Audit-file re-aim census — every flipped pin carries an
    // `a-mtcore-corr` marker; count held exact.
    // ---------------------------------------------------------------
    #[test]
    fn re_aim_markers_census() {
        let audit = read_anchor(AUDIT_PINS);
        assert_eq!(
            count(&audit, "a-mtcore-corr"),
            REAIM_COUNT_AUDIT_FILE,
            "re-aim marker census drifted in r_mtcore_audit1.rs"
        );
    }

    // ---------------------------------------------------------------
    // Lane bookkeeping — corrective report, sidecar fields, ledger row
    // at END, own mod at lib.rs END, successor_admits coverage.
    // ---------------------------------------------------------------
    #[test]
    fn corrective_report_present() {
        let rep = read_anchor(CORR_MD);
        for needle in [
            "a-mtcore-corr",
            "findings-closed",
            "audit-mtcore-1",
            "F-MTCORE-1-1",
            "F-MTCORE-1-5",
            "F-MTCORE-1-10",
            "FIXED",
        ] {
            assert!(rep.contains(needle), "corrective report missing `{needle}`");
        }
        // All 10 finding dispositions present.
        for n in 1..=10 {
            let needle = format!("F-MTCORE-1-{n}");
            assert!(rep.contains(&needle), "report missing `{needle}`");
        }
    }

    #[test]
    fn sidecar_and_ledger_row_at_end() {
        let side = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: 1704cfae",
            "BRANCH: a/mtcore-corr",
            "COMMITS:",
            "SCOPE: crates/microtensor-core",
            "VERDICT:",
        ] {
            assert!(side.contains(needle), "sidecar missing `{needle}`");
        }

        let led = u_ledger();
        let last = led
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger rows");
        assert!(
            last.starts_with("| a-mtcore-corr |") || crate::successor_admits(last),
            "a-mtcore-corr row not at U-ledger END (last: {last:.60})"
        );
        // Own-row cells — rebind to our row if successors landed.
        let own = if !last.starts_with("| a-mtcore-corr |") {
            led.lines()
                .rev()
                .find(|l| l.starts_with("| a-mtcore-corr |"))
                .expect("a-mtcore-corr row gone")
        } else {
            last
        };
        for needle in [
            "a/mtcore-corr",
            "a-mtcore-corr:",
            "docs/corr/A-MTCORE-1-CORRECTIVE.md",
            "r_mtcore_corr",
            "a-mtcore-corr.cmd.txt",
        ] {
            assert!(own.contains(needle), "ledger row missing `{needle}`");
        }
        assert_eq!(
            led.lines()
                .filter(|l| l.starts_with("| a-mtcore-corr |"))
                .count(),
            1,
            "a-mtcore-corr ledger row duplicated"
        );
    }

    #[test]
    fn own_mod_last_in_lib_rs() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_mtcore_corr;" || crate::successor_admits(last.trim()),
            "r_mtcore_corr not the last pub mod (last: {last})"
        );
        assert_eq!(
            count(&lib, "pub mod r_mtcore_corr;"),
            1,
            "r_mtcore_corr declared more than once"
        );
        assert!(
            crate::successor_admits("pub mod r_mtcore_corr;"),
            "MODS missing r_mtcore_corr"
        );
        assert!(
            crate::successor_admits("| a-mtcore-corr | x"),
            "ROWS missing | a-mtcore-corr |"
        );
    }
}
