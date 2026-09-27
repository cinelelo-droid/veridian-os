//! Lane `audit/conformance-1` (r_conformance_audit1): the 36th
//! external adversarial cycle — the FIRST cycle aimed at the
//! evidence machinery itself: `conformance/` (the 49-case ASSIST-CONF
//! table + the 28-case BLK-CONF table), `tools/run-*.sh` (the 87 QEMU
//! TCG runners' verdict algebra), the evidence-gate trio
//! (`check-abi-freeze.sh` + `check_abi_scope.py` +
//! `freeze_manifest.py` — audit-evid-1/evid-rev-1 fixes re-verified),
//! and the pin-farm mechanics (`successor_admits`, census/pin
//! conventions, re-aim markers, host-suite integrity). Every prior
//! cycle proved findings THROUGH this surface; this one asks whether
//! the harness can lie.
//!
//! Verdict `findings-filed` — **1c/3M/3m/4n**. Audit lanes fix
//! nothing outside their own pins file; the finding pins stand on the
//! offending shapes verbatim so a fix (or a drift) flips them.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audit-conformance-1.md`, names the
//!     audited tree `1704cfae`, carries the mandated sections and the
//!     honest verdict `1c/3M/3m/4n`;
//!   * **F-CONF-1-1..11** stand on their offending shapes verbatim:
//!     the `cmp -s` identical-manifest PASS short-circuit ordered
//!     BEFORE the scope check; the stale-marker `new_markers`
//!     construction + the manifest's unbaked `a-wave4-corr` row; the
//!     `mod.rs` where-alts `"syscall/mod.rs"`/`"dispatch"` extras; the
//!     existential `any(key_hit …)` coverage step; the decisions-kind
//!     where-group that carries the filename; the EOF-extending
//!     `marker_surface_decision`; the ROWS separator/generic admits
//!     (`| --- |`, `| Item |`, …) + the admit-then-skip own-row guard;
//!     the TCG advisory fail-pattern write + `xn`'s `END {exit found}`
//!     fail-open + unanchored `/TOOL_SPLICED/` close; `scan_chain`'s
//!     `chain_ok=1` init + `head -n1` first-occurrence binding; the
//!     13 link-free `_l` cases; and the deriver's `field_done`
//!     trailing-comma + `{head} ;` unit-row shapes;
//!   * conformant anchors hold verbatim — the byte-pinned
//!     `expected/model.txt` table, the `Mutation` self-checks, the
//!     fail-closed `lost_markers`, `key_hit`'s word-boundary regex,
//!     `CASE_COUNT` 49/28 matching `run_case!` site counts, the
//!     chain-flag zero-init verdict algebra, and the documented
//!     `#[ignore]` inventory;
//!   * the `| audit-conformance-1 |` row is the last row of
//!     `## U-ledger`, the sidecar exists at the convention path, and
//!     `pub mod r_conformance_audit1;` is lib.rs's last decl.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit-conformance-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/audit-conformance-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    const GATE_SH: &str = "tools/check-abi-freeze.sh";
    const SCOPE_PY: &str = "tools/check_abi_scope.py";
    const FREEZE_PY: &str = "tools/freeze_manifest.py";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const ASSIST_CASES: &str = "conformance/assist/src/cases.rs";
    const ASSIST_TESTS: &str = "conformance/assist/src/tests.rs";
    const BLK_CASES: &str = "conformance/blk/src/cases.rs";
    const RUN_G27: &str = "tools/run-g27-tcg.sh";
    const KVCACHE_PINS: &str =
        "kernel/tests/r01a-host/src/r_kvcache_audit1.rs";

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .find("## U-ledger")
            .expect("## U-ledger heading missing");
        doc[pos..].to_string()
    }

    /// (i) the report exists, names the audited tree, carries the
    /// mandated sections, and files the honest verdict.
    #[test]
    fn report_present_with_sections_and_verdict() {
        let r = read_anchor(REPORT_MD);
        for needle in [
            "audit-conformance-1",
            "1704cfae",
            "hoplite/parion-f1e092d0",
            "**Verdict: `findings-filed`**",
            "1c/3M/3m/4n",
            "## A. Surfaces table",
            "## B. Findings",
            "F-CONF-1-1",
            "F-CONF-1-2",
            "F-CONF-1-3",
            "F-CONF-1-4",
            "F-CONF-1-5",
            "F-CONF-1-6",
            "F-CONF-1-7",
            "F-CONF-1-8",
            "F-CONF-1-9",
            "F-CONF-1-10",
            "F-CONF-1-11",
            "## C. Class cross-check",
            "Verified CONFORMANT",
            "## E. Reproduction notes",
            "## F. Pins",
            "## G. Gates",
        ] {
            assert!(r.contains(needle), "report missing `{needle}`");
        }
    }

    /// (ii) the `| audit-conformance-1 |` row lands at `## U-ledger`
    /// END (or a successor row does), its cell needles hold when it is
    /// last, and the sidecar carries the convention fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger row");
        assert!(
            last.starts_with("| audit-conformance-1 |")
                || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| audit-conformance-1 |`"
        );
        if last.starts_with("| audit-conformance-1 |") {
            for needle in [
                "audit/conformance-1",
                "audit-conformance-1:",
                "docs/audit-conformance-1.md",
                "r_conformance_audit1",
                "audit-conformance-1.cmd.txt",
            ] {
                assert!(last.contains(needle), "ledger row missing `{needle}`");
            }
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "sidecar missing at {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("read sidecar");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: 1704cfae",
            "BRANCH: audit/conformance-1",
            "COMMITS:",
            "SCOPE: conformance/",
            "VERDICT: findings-filed",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (iii) `pub mod r_conformance_audit1;` is the last module decl
    /// in lib.rs.
    #[test]
    fn own_mod_last_in_lib_rs() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last.trim() == "pub mod r_conformance_audit1;"
                || crate::successor_admits(last.trim()),
            "last lib.rs decl is `{last}` — expected `pub mod r_conformance_audit1;`"
        );
    }

    /// F-CONF-1-1 — the identical-manifest PASS short-circuit runs
    /// BEFORE the marker scope check: drift + regen in one commit
    /// passes with zero amendment (proven in worktree at 1704cfae).
    #[test]
    fn f1_atomic_regen_bypass_shape() {
        let sh = read_anchor(GATE_SH);
        let pass_at = sh
            .find("PASS: frozen surface identical to committed manifest")
            .expect("identical-PASS line missing");
        let scope_at = sh
            .find("$ROOT/tools/check_abi_scope.py")
            .expect("scope check missing");
        assert!(
            pass_at < scope_at,
            "the identical-manifest PASS no longer precedes the scope check"
        );
        for needle in ["cmp -s \"$MANIFEST\" \"$DERIVED\"", "if cmp -s"] {
            assert!(sh.contains(needle), "gate shape drifted: `{needle}`");
        }
    }

    /// F-CONF-1-2 — stale-marker standing cover: the gate's
    /// `new_markers` come from derived-minus-committed §13 rows and are
    /// never retired by a forced regen; at 1704cfae the committed
    /// manifest was already 2 amendments stale (`u4`, `a-wave4-corr`).
    /// The staleness needle is the observed defect at this HEAD — a
    /// bake that lands it flips the pin for re-aim.
    #[test]
    fn f2_stale_marker_standing_cover() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "new_markers.append(",
            "§13 row `",
            "if not drift:",
            "if not new_markers:",
        ] {
            assert!(scope.contains(needle), "scope mechanism drifted: `{needle}`");
        }
        let manifest = read_anchor(MANIFEST);
        let doc = read_anchor(FREEZE_DOC);
        assert!(
            doc.contains("a-wave4-corr"),
            "a-wave4-corr row left the §13 record"
        );
        assert!(
            !manifest.contains("a-wave4-corr"),
            "the a-wave4-corr amendment row is now baked — re-derive F-CONF-1-2's staleness"
        );
    }

    /// F-CONF-1-3 — `mod.rs` where-alternatives admit bare `mod` /
    /// `dispatch` substrings, so a marker need never name
    /// `kernel/src/syscall/mod.rs`.
    #[test]
    fn f3_mod_dispatch_where_alts() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "if base == \"mod.rs\":",
            "out += [\"syscall/mod.rs\", \"dispatch\"]",
            "base.removesuffix(\".rs\")",
        ] {
            assert!(scope.contains(needle), "where_alts drifted: `{needle}`");
        }
    }

    /// F-CONF-1-4 — coverage is existential over the drifted row's
    /// token set: one named `SYS_*` member covers a whole-arm
    /// membership drift (proven: `SYS_DEVICE_RESERVED_72` added to the
    /// DMA arm, covered by a marker naming only `SYS_DMA_RESERVED_67`).
    #[test]
    fn f4_existential_any_arm_rows() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "if row.startswith((\"arm \", \"body \", \"stub \", \"tail \", \"cfg-block \")):",
            "SYS_TOK_RE.findall(row)",
            "any(key_hit(k, corpus) for k in what)",
        ] {
            assert!(scope.contains(needle), "coverage step drifted: `{needle}`");
        }
    }

    /// F-CONF-1-5 — decisions-kind drift's where group carries the
    /// filename itself, and `what_keys` is the filename ± .md: a
    /// marker merely mentioning `ADR-XXXX.md` covers rewriting it.
    #[test]
    fn f5_decision_where_degenerates() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "where = [[DECISIONS_DIR, \"decisions/\", row.split(\" \", 1)[0]]]",
            "return [name, name.removesuffix(\".md\")]",
        ] {
            assert!(scope.contains(needle), "decision where/what drifted: `{needle}`");
        }
    }

    /// F-CONF-1-6 — `marker_surface_decision`'s corpus runs to EOF
    /// when no next ATX heading exists (`**bold**` pseudo-headings
    /// accepted, `^#{1,6}` termination only): an unbounded self-serve
    /// corpus.
    #[test]
    fn f6_decision_corpus_eof_extension() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "def marker_surface_decision",
            "end = re.search(r\"(?m)^#{1,6}\\s\", rest)",
            "return rest[: end.start()] if end else rest",
            "surface[^\\n]*touched|referenced[^\\n]*rows|rows[^\\n]*referenced|touched[^\\n]*surface",
        ] {
            assert!(scope.contains(needle), "decision-corpus rule drifted: `{needle}`");
        }
    }

    /// F-CONF-1-7 — `successor_admits`' ROWS admits separator and
    /// generic table labels, and the lane shape that checks its own
    /// row's cells runs those checks ONLY when its own row is last —
    /// the admit path passes with the lane's row absent.
    #[test]
    fn f7_successor_admits_vacuity() {
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"| --- |\"",
            "\"| ------ |\"",
            "\"| Item |\"",
            "\"| README |\"",
            "\"| Step |\"",
            "\"| Need |\"",
            "\"| Option |\"",
            "\"| CI |\"",
            "MODS.contains(&n.trim())",
            "ROWS.iter().any(|r| l.starts_with(r))",
            "concat!(\"pub\", \" mod \")",
        ] {
            assert!(lib.contains(needle), "successor_admits shape drifted: `{needle}`");
        }
        let kv = read_anchor(KVCACHE_PINS);
        for needle in [
            "|| crate::successor_admits(last)",
            "if last.starts_with(\"| audit-kvcache-1 |\")",
        ] {
            assert!(kv.contains(needle), "admit-then-skip shape drifted: `{needle}`");
        }
    }

    /// F-CONF-1-8 — TCG fail-pattern scan is advisory-only (hits go
    /// to the sidecar, never `overall_status`), `xn` absence windows
    /// fail open (`END {exit found}` — a never-opened or early-truncated
    /// window exits 0), and `/TOOL_SPLICED/` closes a window
    /// unanchored across both domains.
    #[test]
    fn f8_tcg_advisory_and_xn_failopen() {
        let run = read_anchor(RUN_G27);
        for needle in [
            "cap && /TOOL_SPLICED/ {cap=0}",
            "END {exit found}",
            "END {exit !found}",
            "iter${i}_fail_pattern=${failpat}:${hit}\" >> \"$cmd_side\"",
        ] {
            assert!(run.contains(needle), "TCG harness shape drifted: `{needle}`");
        }
        // The fail-pattern writes never touch overall_status — the
        // loop's only sink is the sidecar.
        let loop_start = run.find("for failpat in").expect("failpat loop missing");
        let loop_end = run[loop_start..]
            .find("done")
            .map(|i| loop_start + i)
            .expect("failpat loop unterminated");
        let body = &run[loop_start..loop_end];
        assert!(
            !body.contains("overall_status"),
            "fail-pattern loop now gates overall_status — F-CONF-1-8 landed a fix"
        );
    }

    /// F-CONF-1-9 — `scan_chain` initializes `chain_ok=1` so an empty
    /// chain attests vacuously, and binds `head -n1` (first
    /// occurrence) so a stale pre-window marker satisfies the chain.
    #[test]
    fn f9_scan_chain_vacuity_and_first_occurrence() {
        let run = read_anchor(RUN_G27);
        for needle in [
            "local prev_line=0 chain_ok=1",
            "grep -anF \"$m\" \"$log\" | head -n1",
            "first-occurrence gate can bind a stale",
        ] {
            assert!(run.contains(needle), "scan_chain shape drifted: `{needle}`");
        }
    }

    /// F-CONF-1-10 — the link-free assist legs: 13 cases take
    /// `_l: &mut L` and exercise only the shared convention tables.
    #[test]
    fn f10_link_free_cases_census() {
        let cases = read_anchor(ASSIST_CASES);
        assert_eq!(
            count(&cases, "_l: &mut L"),
            13,
            "link-free case census drifted — re-derive F-CONF-1-10"
        );
        assert!(cases.contains("pub const CASE_COUNT: usize = 49"));
    }

    /// F-CONF-1-11 — deriver latent gaps: `field_done` requires a
    /// trailing `,` (a comma-less last field drops from the row), and
    /// a `pub struct` whose `{` rides a later line emits a
    /// `{head} ;` unit row hiding member drift.
    #[test]
    fn f11_deriver_latent_gaps() {
        let fz = read_anchor(FREEZE_PY);
        for needle in [
            "def field_done(acc):",
            "if not acc.endswith(\",\"):",
            "rows[\"structs\"].append(f\"{head} ;\")",
        ] {
            assert!(fz.contains(needle), "deriver shape drifted: `{needle}`");
        }
    }

    /// Conformant anchors — the mechanisms verified holding.
    #[test]
    fn conformant_anchors_hold() {
        let tests = read_anchor(ASSIST_TESTS);
        for needle in [
            "include_str!(\"../expected/model.txt\")",
            "fn run_with_mutation(mutation: Mutation)",
            "Mutation::StrictClose",
            "Mutation::NoBusyOnForeign",
            "Mutation::StickyPull",
            "Mutation::SaveOnV1",
            "Mutation::LooseHelloFlags",
            "Mutation::DropToolTurns",
        ] {
            assert!(tests.contains(needle), "assist self-check drifted: `{needle}`");
        }
        let blk = read_anchor(BLK_CASES);
        assert!(blk.contains("pub const CASE_COUNT: usize = 28"));
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "FAIL: committed amendment/decision record was removed or rewritten",
            "(?<![A-Za-z0-9_])",
            "FAIL: drifted rows are not named by any new amendment marker",
            "FAIL: frozen surface drifted with NO amendment marker",
        ] {
            assert!(scope.contains(needle), "fail-closed shape drifted: `{needle}`");
        }
        let run = read_anchor(RUN_G27);
        for needle in [
            "a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; s_ok=0; g27_ok=0; o_ok=0",
            "iter${i}_marker_chains=BROKEN",
            "exit \"$overall_status\"",
        ] {
            assert!(run.contains(needle), "verdict algebra drifted: `{needle}`");
        }
    }
}
