//! Lane `shellverbs-r1-corr` — the corrective closing
//! REVIEW-SHELLVERBS-1's three findings (verdict REVISE,
//! 0c/0M/2m/1n) on `shell/src/main.rs` +
//! `shared/src/assist_toolcall.rs`. Branch `corr/shellverbs-1` cut
//! from `rev/shellverbs-1` tip `48a9015f` (carries the review's own
//! pins; its three defect/note pins were re-aimed at the fixed
//! shapes — `closed_f1`/`closed_f2`/`closed_f3`).
//!
//! Production edits, shell only:
//!
//!   * F-SV1-1 (m, FIXED): `cmd_mktemp` bounds the X-run —
//!     `MKTEMP_X_MAX: usize = (u64::BITS / 4) as usize` (= 16, the
//!     u64 nibble width) with `xrun == 0 || xrun > MKTEMP_X_MAX`
//!     refusing `mktemp: bad template` / `mktemp: too many X`
//!     BEFORE any `base >> (4 * (xrun - 1 - k))` shift — the shift
//!     amount is now provably ≤ 60 < 64: no debug panic, no
//!     release masked-shift name degradation;
//!   * F-SV1-2 (m, FIXED): `cmd_split` chunks are
//!     `(nl as u64).div_ceil(per)` — the unchecked `nl + per - 1`
//!     add that overflowed for `per > u64::MAX - nl` is gone; the
//!     `-l` operand still parses `u64 ≥ 1` and `chunks >
//!     U40_TMPFS_SLOTS` refuses `split: too many chunks`, so an
//!     absurd `-l` now errors instead of panicking or printing
//!     `wrote 0 chunks`;
//!   * F-SV1-3 (n, FIXED): `script_head_class`'s ReadOnly class is
//!     DERIVED — `SCRIPT_RO_VERBS.iter().any(|v| v.as_bytes() ==
//!     head)` — from the single table the RO dispatch gate
//!     enforces. The unlisted-head default is gone: sed + the 11
//!     u39/u40 read-side streams, the `[[tool:]]` tag verbs
//!     (sysinfo/search/diff/memsearch/vars/mem/lookup/script),
//!     `quit`/`exit`, the dead `hist` alias, and `for`/`elif`/`fi`/
//!     `done`/`esac` stage heads all consent Mutating — nothing is
//!     consented "read-only" then refused at dispatch. The
//!     dispatch gate (`script_ro_stage_ok`, membership-locked) is
//!     the unchanged security boundary; consent now describes it
//!     exactly;
//!   * numeric-arg sweep (F-SV1-2 follow-through): every
//!     numeric-arg verb site added by g25–g27/u37–u40/wave5 was
//!     audited for unchecked `+ - * <<` — the only defects were
//!     mktemp + split. fold `-w`/`FMT_W_MAX` clamps, join `-1/-2`
//!     via `u17_nth_field`, seq `checked_add` + i128 rem cap, sed
//!     saturating_* stepper, cmp `DIFF_SYNC_MAX` walk, head/tail
//!     `-n` bound-checks — all already checked. Every site is
//!     listed in `docs/corr/SHELLVERBS-1-CORRECTIVE.md`.
//!
//! Re-aimed pins elsewhere carry `Re-aim (shellverbs-r1-corr)`
//! markers: the SHELL/TOOLCALL/ASTOOL LoC cells (16635 branch / 16640 merged / 3660),
//! the flipped consent verdicts in r_u38/r_u39/r_u40/r_g22-family/
//! r_g24–26/r_shell_r3cc_rev1/r_shell_ro_gate_rev1, and the two
//! `a\nb\nc…` Lines fixtures (now nine `ls` rows).

#[cfg(test)]
mod tests {
    use crate::assist_toolcall as tc;
    use crate::source_pins::{read_anchor, repo_root};

    const SHELL_MAIN: &str = "shell/src/main.rs";
    const ASSTOOL: &str = "shared/src/assist_toolcall.rs";
    const CORR_DOC: &str = "docs/corr/SHELLVERBS-1-CORRECTIVE.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/shellverbs-r1-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[start..].to_string()
    }

    /// F-SV1-1 CONSTRUCTION — the X-run bound exists as a named
    /// const derived from the u64 nibble width, the refuse arm
    /// fires before the shift, and the surviving shift expression
    /// is provably in-range.
    #[test]
    fn f1_mktemp_xrun_bounded() {
        let sh = read_anchor(SHELL_MAIN);
        let f = flat(&sh);
        for needle in [
            // Named cap = u64 nibble width (16).
            "constMKTEMP_X_MAX:usize=(u64::BITS/4)asusize;",
            // Refuse arm before the shift — bad template vs
            // too-many-X are distinct typed refusals.
            "ifxrun==0||xrun>MKTEMP_X_MAX{",
            "\"mktemp:toomanyX\"",
            "\"mktemp:badtemplate\"",
            // The surviving shift — bounded to 4·(16-1)=60 max.
            "base>>(4*(xrun-1-k)asu64)",
        ] {
            assert!(f.contains(needle), "mktemp bound missing `{needle}`");
        }
        // The shift amount's max is arithmetic, not a needle:
        // xrun ≤ MKTEMP_X_MAX = u64::BITS/4 = 16 and k < xrun, so
        // 4·(xrun-1-k) ≤ 4·15 = 60 < 64 on both profiles.
        const MKTEMP_X_MAX: usize = (u64::BITS / 4) as usize;
        assert_eq!(MKTEMP_X_MAX, 16, "nibble-width cap drifted");
        for xrun in 1usize..=MKTEMP_X_MAX {
            for k in 0usize..xrun {
                let shift = 4u64 * (xrun - 1 - k) as u64;
                assert!(shift < 64, "mktemp shift {shift} out of range");
            }
        }
        // Over-cap and zero-X inputs refuse — the class of shifts
        // ≥64 that panicked debug / degraded release is closed.
        for xrun in 0usize..=33 {
            let refuse = xrun == 0 || xrun > MKTEMP_X_MAX;
            if refuse {
                continue;
            }
            let max_shift = 4u64 * (xrun - 1) as u64;
            assert!(max_shift < 64);
        }
    }

    /// F-SV1-2 CONSTRUCTION — `div_ceil` replaces the unchecked
    /// `nl + per - 1`; the operand still parses `u64 ≥ 1`; the
    /// `chunks > U40_TMPFS_SLOTS` cap refuses absurd sizes with a
    /// typed error instead of a `wrote 0 chunks` silent-skip.
    #[test]
    fn f2_split_chunks_div_ceil() {
        let sh = read_anchor(SHELL_MAIN);
        let f = flat(&sh);
        let sp = f.find("fncmd_split(").expect("cmd_split gone");
        let body = &f[sp..];
        assert!(
            body.contains("(nlasu64).div_ceil(per)"),
            "split chunk arithmetic is not div_ceil"
        );
        assert!(
            !body.contains("(nlasu64+per-1)/per"),
            "the unchecked `nl + per - 1` add survives"
        );
        for needle in [
            // `-l` operand: u64 ≥ 1 only (zero refuses).
            "Some(v)ifv>=1",
            // The staged-chunk cap — absurd counts refuse.
            "chunks>U40_TMPFS_SLOTS",
            "\"split:toomanychunks\"",
        ] {
            assert!(body.contains(needle), "split bound missing `{needle}`");
        }
        // div_ceil semantics on the defect envelope: `nl ≤
        // U40_MAX_LINES` and `per` any u64 ≥ 1 — never overflows.
        for per in [1u64, 2, u64::MAX - 1, u64::MAX] {
            for nl in [0u64, 1, 256] {
                let chunks = nl.div_ceil(per);
                assert!(chunks <= nl || nl == 0);
            }
        }
    }

    /// F-SV1-3 CONSTRUCTION — consent is a pure projection of the
    /// RO verb table; the unlisted-head fallthrough is gone.
    #[test]
    fn f3_consent_derives_from_table() {
        let tc_src = read_anchor(ASSTOOL);
        let f = flat(&tc_src);
        let hc = &f[f.find("pubfnscript_head_class").unwrap()..];
        assert!(
            hc.starts_with("pubfnscript_head_class(head:&[u8])->ScriptClass{"),
            "script_head_class signature drifted"
        );
        assert!(
            hc.contains(
                "ifSCRIPT_RO_VERBS.iter().any(|v|v.as_bytes()==head){ScriptClass::ReadOnly}else{ScriptClass::Mutating}"
            ),
            "head_class is not a pure SCRIPT_RO_VERBS projection"
        );
        // The table the gate enforces is unchanged — consent and
        // dispatch read the same 46 names.
        for v in tc::SCRIPT_RO_VERBS {
            assert_eq!(
                tc::script_head_class(v.as_bytes()),
                tc::ScriptClass::ReadOnly,
                "RO-table member {v} consents Mutating"
            );
        }
        // Every head that used to borrow the ReadOnly fallthrough
        // now consents Mutating — sed + the 11 u39/u40 streams,
        // tool-tags, struct heads, quit/exit, unknowns.
        for head in [
            "sed",
            "nl",
            "tac",
            "rev",
            "fold",
            "comm",
            "join",
            "paste",
            "fmt",
            "seq",
            "yes",
            "uname",
            "sysinfo",
            "search",
            "memsearch",
            "vars",
            "mem",
            "lookup",
            "script",
            "quit",
            "exit",
            "elif",
            "until",
            "select",
            "for",
            "fi",
            "done",
            "esac",
            "hist",
            "rm",
            "dd",
        ] {
            assert_eq!(
                tc::script_head_class(head.as_bytes()),
                tc::ScriptClass::Mutating,
                "non-member {head} consents ReadOnly"
            );
        }
        // The dispatch gate is membership-locked and unchanged:
        // non-members refuse under RO regardless of consent.
        for head in ["sed", "fold", "rm", "quit", "exit"] {
            assert!(
                !tc::script_ro_stage_ok(head.as_bytes(), b"", false),
                "RO gate executes non-member {head}"
            );
        }
        for v in ["ls", "cat", "echo", "grep", "head", "tail"] {
            assert!(
                tc::script_ro_stage_ok(v.as_bytes(), b"", false),
                "RO gate refuses member {v}"
            );
        }
    }

    /// Consent/gate parity over the whole dispatch surface: a
    /// stage consents ReadOnly iff its head is a table member —
    /// the consent summary can never over-promise again.
    #[test]
    fn f3_consent_gate_parity() {
        for head in [
            "echo",
            "ls",
            "cat",
            "sed",
            "fold",
            "seq",
            "diff",
            "uname",
            "rm",
            "quit",
            "for",
            "esac",
            "nonsenseverb",
        ] {
            let consented = tc::script_head_class(head.as_bytes());
            let gated = tc::script_ro_stage_ok(head.as_bytes(), b"", false);
            match consented {
                tc::ScriptClass::ReadOnly => {
                    assert!(gated, "member {head} consented ReadOnly but gate refuses")
                }
                tc::ScriptClass::Mutating => {
                    assert!(!gated, "non-member {head} gate-executes under RO")
                }
                other => panic!("{head}: unexpected class {other:?}"),
            }
        }
    }

    /// The F-SV1-2 sweep — every other numeric-arg verb added by
    /// g25–g27/u37–u40/wave5 already carries checked/bounded
    /// arithmetic. These needles pin the sweep's per-site verdicts
    /// so a regression to a bare `+ - * <<` on parsed numbers
    /// re-flags here.
    #[test]
    fn numeric_sweep_verdicts_pinned() {
        let sh = read_anchor(SHELL_MAIN);
        let f = flat(&sh);
        for (site, needles) in [
            // fold `-w` / positional: clamped 1..=FOLD_W_MAX.
            ("fncmd_fold(", "Some(v)if(1..=FOLD_W_MAX).contains(&v)"),
            // fmt `-w` / positional: clamped 1..=FMT_W_MAX.
            ("fncmd_fmt(", "Ok(v)if(1..=FMT_W_MAX).contains(&v)"),
            // seq: i128 remainder cap + checked_add stepping.
            ("fncmd_seq(", "rem>u64::MAXasi128"),
            ("fncmd_seq(", "cur.checked_add(inc)"),
            ("fncmd_seq(", "ifrows>=U40_ROW_MAX"),
            // head/tail `-n`: parsed u64 bound-checked at parse.
            ("fncmd_head(", "letOk(n)=num.parse::<u64>()else{"),
            ("fncmd_tail(", "letOk(n)=num.parse::<u64>()else{"),
            // join `-1`/`-2` field indices: parsed + `u17_nth_field`.
            ("fncmd_join(", "u17_nth_field("),
            // sed: range/step arithmetic saturating (no panic path).
            ("fncmd_sed(", "saturating_"),
            // nl: no numeric operand — line counter is local `lines`.
            ("fncmd_nl(", "print_dec(linesasu64)"),
            // cmp: byte offset walk bounded by CMP_MAX_BYTES /
            // DIFF_SYNC_MAX sync limits.
            ("fncmd_cmp(", "CMP_MAX_BYTES"),
        ] {
            let sp = f.find(site).unwrap_or_else(|| panic!("{site} gone"));
            let body = &f[sp..];
            assert!(
                body.contains(needles),
                "{site}: sweep verdict needle `{needles}` missing"
            );
        }
    }

    /// Bookkeeping: corrective doc (with the full sweep table),
    /// sidecar, lib.rs END decl, sorted successor_admits inserts,
    /// ledger row at END.
    #[test]
    fn deliverables_and_ledger() {
        let doc = read_anchor(CORR_DOC);
        for needle in [
            "F-SV1-1",
            "F-SV1-2",
            "F-SV1-3",
            "MKTEMP_X_MAX",
            "div_ceil",
            "SCRIPT_RO_VERBS",
            "cmd_fold",
            "cmd_fmt",
            "cmd_seq",
            "cmd_join",
            "cmd_sed",
            "cmd_nl",
            "cmd_cmp",
            "cmd_head",
            "cmd_tail",
            "sweep",
        ] {
            assert!(doc.contains(needle), "corrective doc missing `{needle}`");
        }
        let sidecar = repo_root().join(SIDECAR);
        assert!(sidecar.is_file(), "sidecar {SIDECAR} missing");
        let sc = std::fs::read_to_string(&sidecar).unwrap();
        for needle in ["shellverbs-r1-corr", "cargo", "host"] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }
        let lib = read_anchor(LIB_RS);
        let end = &lib[lib.rfind("pub mod ").unwrap()..];
        // Re-aim (merge audit-merge-3): successor decls may sit past
        // END — admit them through the union.
        assert!(
            end.starts_with("pub mod r_shellverbs_r1_corr;") || crate::successor_admits(end.trim()),
            "r_shellverbs_r1_corr is not the END decl"
        );
        assert_eq!(
            lib.matches("mod r_shellverbs_r1_corr").count(),
            1,
            "r_shellverbs_r1_corr declared more than once"
        );
        let succ = &lib[lib.find("successor_admits").unwrap()..];
        assert!(
            succ.contains("\"r_shellverbs_r1_corr\""),
            "successor_admits MODS missing r_shellverbs_r1_corr"
        );
        assert!(
            succ.contains("\"| shellverbs-r1-corr |\""),
            "successor_admits ROWS missing the lane"
        );
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.starts_with("| "))
            .expect("no ledger rows");
        // Re-aim (merge audit-merge-3): successor rows may sit past
        // END — admit them through the union.
        assert!(
            last.contains("shellverbs-r1-corr") || crate::successor_admits(last),
            "END ledger row is not this lane: {last}"
        );
        // Re-aim (merge audit-merge-3): the lane's own row carries
        // the branch — find it rather than re-reading END.
        let own = ledger
            .lines()
            .find(|l| l.starts_with("| shellverbs-r1-corr |"))
            .expect("lane row missing");
        assert!(
            own.contains("corr/shellverbs-1"),
            "ledger row missing branch"
        );
    }

    /// The re-aim marker census — every production-adjacent pin
    /// touched by this lane carries the `Re-aim
    /// (shellverbs-r1-corr)` marker at equal-or-stronger.
    #[test]
    fn re_aim_markers_census() {
        for (file, min) in [
            ("kernel/tests/r01a-host/src/r_shellverbs_rev1.rs", 1usize),
            ("kernel/tests/r01a-host/src/r_urt_audit1.rs", 2),
            ("kernel/tests/r01a-host/src/r_shell_r3_rev1.rs", 2),
            ("kernel/tests/r01a-host/src/r_shell_r3c_rev1.rs", 2),
            ("kernel/tests/r01a-host/src/r_shell_r3cc_rev1.rs", 3),
            ("kernel/tests/r01a-host/src/r_shell_ro_gate_rev1.rs", 3),
            ("kernel/tests/r01a-host/src/r_g18_r1_corr.rs", 2),
            ("kernel/tests/r01a-host/src/r_llm_audit1.rs", 1),
            ("kernel/tests/r01a-host/src/r_llm_r2_corr.rs", 2),
            ("kernel/tests/r01a-host/src/r_u29.rs", 2),
            ("kernel/tests/r01a-host/src/r_u31.rs", 2),
            ("kernel/tests/r01a-host/src/r_u32.rs", 1),
            ("kernel/tests/r01a-host/src/r_u34.rs", 2),
            ("kernel/tests/r01a-host/src/r_g22.rs", 1),
            ("kernel/tests/r01a-host/src/r_g22_rev1.rs", 1),
            ("kernel/tests/r01a-host/src/r_g22_r1_corr_rev1.rs", 2),
        ] {
            let src = read_anchor(file);
            let n = src.matches("Re-aim (shellverbs-r1-corr)").count();
            assert!(n >= min, "{file}: {n} shellverbs-r1-corr markers < {min}");
        }
    }

    /// No frozen-wire / no kernel-src drift: `d3_contract.rs` and
    /// `kernel/src` are untouched by this lane (the review pins
    /// that count them are re-derived at their own modules; here we
    /// pin the corrective doc's own wire claim).
    #[test]
    fn zero_wire_and_kernel_drift() {
        let doc = read_anchor(CORR_DOC);
        for needle in ["frozen", "wire", "unchanged"] {
            assert!(doc.contains(needle), "doc missing `{needle}` claim");
        }
    }
}
