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
//!   * **F-CONF-1-1..11** now stand on the FIXED shapes verbatim
//!     (Re-aim, a-conf-corr): the identical-manifest leg runs the
//!     `--replay-last-regen` provenance check and committed!=derived
//!     FAILs unconditionally; the manifest carries the `u4` /
//!     `a-wave4-corr` / `a-conf-corr` bake; `where_alts` emits
//!     path-boundary-aware alternatives only (no bare `mod`/
//!     `dispatch` substrings); arm-row coverage is the per-member
//!     `all()` census over `SYS_*` tokens + shorthand expansion; the
//!     decisions-kind where-group is the directory alone; the
//!     decision corpus ends at the next heading + `CORPUS_CAP`;
//!     ROWS is restricted to real lane-row prefixes and the own-row
//!     cell checks run unconditionally; the TCG fail-pattern hits
//!     feed `overall_status` + `xn` fails closed + the TOOL_SPLICED
//!     close is domain-anchored; `scan_chain` guards the empty chain
//!     and binds the first post-prev occurrence; the 13 link-free
//!     `_l` cases' attestation boundary is named; and the deriver's
//!     trailing-comma/next-line-`{` gaps are closed;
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
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-conformance-1.cmd.txt";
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
    const KVCACHE_PINS: &str = "kernel/tests/r01a-host/src/r_kvcache_audit1.rs";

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
            last.starts_with("| audit-conformance-1 |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| audit-conformance-1 |`"
        );
        // a-conf-corr/F-CONF-1-7: the lane's own row is looked up wherever
        // it sits — the cell checks never admit-then-skip.
        let own = ledger
            .lines()
            .find(|l| l.starts_with("| audit-conformance-1 |"))
            .expect("| audit-conformance-1 | ledger row missing");
        for needle in [
            "audit/conformance-1",
            "audit-conformance-1:",
            "docs/audit-conformance-1.md",
            "r_conformance_audit1",
            "audit-conformance-1.cmd.txt",
        ] {
            assert!(own.contains(needle), "ledger row missing `{needle}`");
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
            last.trim() == "pub mod r_conformance_audit1;" || crate::successor_admits(last.trim()),
            "last lib.rs decl is `{last}` — expected `pub mod r_conformance_audit1;`"
        );
    }

    /// F-CONF-1-1 FIXED — the identical-manifest leg no longer
    /// self-attests: it runs the `--replay-last-regen` provenance
    /// check (the last manifest-touching commit's transition replayed
    /// through the scope rules), every committed!=derived state
    /// FAILs unconditionally, and regen is a separate gated action
    /// (`freeze_manifest.py --amend`) that refuses drift without a
    /// naming amendment marker.
    // Re-aim (a-conf-corr): the pins now stand on the fixed shapes.
    #[test]
    fn f1_atomic_regen_bypass_shape() {
        let sh = read_anchor(GATE_SH);
        for needle in [
            "if cmp -s \"$MANIFEST\" \"$DERIVED\"",
            "--replay-last-regen",
            "diff -u \"$MANIFEST\" \"$DERIVED\" | head -60",
            "FAIL: committed manifest is stale or the surface drifted",
            "python3 tools/freeze_manifest.py --amend",
        ] {
            assert!(sh.contains(needle), "gate fixed shape drifted: `{needle}`");
        }
        // The drift leg ends in an unconditional exit 1 — no path
        // from `!cmp -s` to PASS survives.
        let diff_at = sh.find("!cmp -s").unwrap_or(usize::MAX);
        assert_eq!(diff_at, usize::MAX, "a !cmp -s branch reappeared");
        let scope = read_anchor(SCOPE_PY);
        // Re-aim (conf-r1-corr): R-CONFC-1 — the provenance leg is a
        // bounded range walk now (`git log --reverse <bound>..HEAD`),
        // not the depth-1 `-n1` last-toucher selection.
        for needle in [
            "def replay_last_regen(root, replay_since=None):",
            "\"--format=%H\", \"--reverse\"",
            "f\"{commit}^:{MANIFEST_REL}\"",
            "shallow history cannot prove regen provenance",
        ] {
            assert!(scope.contains(needle), "replay leg drifted: `{needle}`");
        }
        let fz = read_anchor(FREEZE_PY);
        for needle in [
            "def gated_write(out, output, root):",
            "\"--amend\"",
            "refuse: drift without a naming amendment marker",
        ] {
            assert!(fz.contains(needle), "gated regen drifted: `{needle}`");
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
            assert!(
                scope.contains(needle),
                "scope mechanism drifted: `{needle}`"
            );
        }
        let manifest = read_anchor(MANIFEST);
        let doc = read_anchor(FREEZE_DOC);
        assert!(
            doc.contains("a-wave4-corr"),
            "a-wave4-corr row left the §13 record"
        );
        // Re-aim (a-conf-corr): the pending markers are baked — the
        // manifest carries all three amendment rows, and the gate's
        // fresh state fails on any committed!=derived drift (stale
        // manifests are violations, not standing cover).
        for m in ["u4", "a-wave4-corr", "a-conf-corr"] {
            assert!(
                manifest.contains(m),
                "manifest is stale — the `{m}` marker is unbaked"
            );
        }
        assert!(
            scope.contains("Amendment path honored — bake the manifest through the gated regen:"),
            "the stale-manifest guidance vanished from the scope check"
        );
    }

    /// F-CONF-1-3 FIXED — `mod.rs` where-alternatives no longer
    /// emit the bare `mod`/`dispatch` substrings; hits are
    /// boundary-aware (`mod.rs` never rides `mm/mod.rs`).
    // Re-aim (a-conf-corr): the pins now stand on the fixed shapes.
    #[test]
    fn f3_mod_dispatch_where_alts() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "if base != \"mod.rs\":",
            "out.append(\"/\".join(parts[-2:]))",
            "base.removesuffix(\".rs\")",
            "(?<![A-Za-z0-9_/.])",
            "def where_hit(alt, corpus):",
        ] {
            assert!(
                scope.contains(needle),
                "where_alts fixed shape drifted: `{needle}`"
            );
        }
        assert!(
            !scope.contains("out += [\"syscall/mod.rs\", \"dispatch\"]"),
            "the bare `mod`/`dispatch` where-alts returned"
        );
    }

    /// F-CONF-1-4 FIXED — arm-family rows with >1 `SYS_*` member
    /// tokens run a per-member census (`all(key_hit …)`), shorthand
    /// `SYS_X_72/78/79` expands to member tokens, and `fn`/`trait`
    /// rows key on the declared name — never the keyword.
    // Re-aim (a-conf-corr): the pins now stand on the fixed shapes.
    #[test]
    fn f4_existential_any_arm_rows() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "def what_keys(kind, ref, row):",
            "row.startswith((\"arm \", \"body \", \"stub \", \"tail \", \"cfg-block \"))",
            "SYS_TOK_RE.findall(row)",
            "return toks, len(toks) > 1",
            "all(key_hit(k, corpus) for k in what)",
            "def expand_shorthand(corpus):",
            "SHORTHAND_RE",
            "fn\\s+([A-Za-z_][A-Za-z0-9_]*)",
        ] {
            assert!(
                scope.contains(needle),
                "census fixed shape drifted: `{needle}`"
            );
        }
    }

    /// F-CONF-1-5 FIXED — decisions-kind drift locates on the
    /// `docs/ring0/decisions` directory alone; the filename stays the
    /// `what` key and never serves both predicates.
    // Re-aim (a-conf-corr): the pins now stand on the fixed shapes.
    #[test]
    fn f5_decision_where_degenerates() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "return [[DECISIONS_DIR, \"decisions/\"]]",
            "return [name, name.removesuffix(\".md\")]",
        ] {
            assert!(
                scope.contains(needle),
                "decision where/what drifted: `{needle}`"
            );
        }
        assert!(
            !scope.contains("row.split(\" \", 1)[0]]]"),
            "the filename-in-where-group degeneracy returned"
        );
    }

    /// F-CONF-1-6 FIXED — `marker_surface_decision`'s corpus ends at
    /// the next heading (ATX or a bold-only pseudo-heading line) and
    /// is length-capped at `CORPUS_CAP` — it never runs to EOF.
    // Re-aim (a-conf-corr): the pins now stand on the fixed shapes.
    #[test]
    fn f6_decision_corpus_eof_extension() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "def marker_surface_decision",
            "end = re.search(r\"(?m)^(?:#{1,6}\\s|\\*\\*[^\\n]*\\*\\*\\s*$)\", rest)",
            "corpus[:CORPUS_CAP]",
            "CORPUS_CAP = 4096",
            "surface[^\\n]*touched|referenced[^\\n]*rows|rows[^\\n]*referenced|touched[^\\n]*surface",
        ] {
            assert!(scope.contains(needle), "decision-corpus rule drifted: `{needle}`");
        }
        assert!(
            !scope.contains("return rest[: end.start()] if end else rest"),
            "the unbounded EOF-extension corpus returned"
        );
    }

    /// F-CONF-1-7 FIXED — `successor_admits`' ROWS is restricted to
    /// real lane-row prefixes (the `| --- |`/`| Item |`/table-shape
    /// admits are gone), and the lane shape checks its own row's cells
    /// unconditionally — the own row is found wherever it sits.
    // Re-aim (a-conf-corr): the pins now stand on the fixed shapes.
    #[test]
    fn f7_successor_admits_vacuity() {
        let lib = read_anchor(LIB_RS);
        for gone in [
            "\"| --- |\"",
            "\"| ------ |\"",
            "\"| Item |\"",
            "\"| README |\"",
            "\"| Step |\"",
            "\"| Need |\"",
            "\"| Option |\"",
            "\"| CI |\"",
            "\"| Quickstart |\"",
            "\"| Packaging |\"",
            "\"| Filesystem |\"",
            "\"| License/seals |\"",
            "\"| Limitations/honesty |\"",
            "\"| Examples/demos |\"",
            "\"| DQ |\"",
        ] {
            assert!(
                !lib.contains(gone),
                "a non-lane ROWS admit returned: {gone}"
            );
        }
        for needle in [
            "MODS.contains(&n.trim())",
            "ROWS.iter().any(|r| l.starts_with(r))",
            "concat!(\"pub\", \" mod \")",
            "real lane-row prefixes only",
        ] {
            assert!(
                lib.contains(needle),
                "successor_admits shape drifted: `{needle}`"
            );
        }
        let kv = read_anchor(KVCACHE_PINS);
        for needle in [
            "|| crate::successor_admits(last)",
            "find(|l| l.starts_with(\"| audit-kvcache-1 |\"))",
            "the cell checks never admit-then-skip",
        ] {
            assert!(
                kv.contains(needle),
                "admit-then-skip fix drifted: `{needle}`"
            );
        }
        assert!(
            !kv.contains("if last.starts_with(\"| audit-kvcache-1 |\")"),
            "the own-row-conditional cell checks returned"
        );
    }

    /// F-CONF-1-8 FIXED — TCG fail-pattern hits feed
    /// `overall_status` (a PANIC mid-iteration is a verdict, not a
    /// note), `xn` fails closed (`END {exit !(seen>=nth && !found)}`
    /// — the window must have opened AND the want stayed absent), and
    /// the splice close is anchored to the emit line's own domain.
    // Re-aim (a-conf-corr): the pins now stand on the fixed shapes.
    // Re-aim (conf-r1-corr): R-CONFC-7 — a domain-less emit line no
    // longer leaves `dom=""` to match any splice close; it poisons the
    // window (`badwin`) and both END legs fail closed on it.
    #[test]
    fn f8_tcg_advisory_and_xn_failopen() {
        let run = read_anchor(RUN_G27);
        for needle in [
            "cap && index($0, dom \" TOOL_SPLICED\") {cap=0}",
            "else badwin=1",
            "END {exit !(seen>=nth && !found && !badwin)}",
            "END {exit !(found && !badwin)}",
            "iter${i}_fail_pattern=${failpat}:${hit}\" >> \"$cmd_side\"",
            "overall_status=1",
        ] {
            assert!(
                run.contains(needle),
                "TCG harness fixed shape drifted: `{needle}`"
            );
        }
        // The fail-pattern loop now gates the verdict.
        let loop_start = run.find("for failpat in").expect("failpat loop missing");
        // the loop carries an inner `done` inside its $(...) subshell
        // — the outer `done` is the one alone on its line.
        let loop_end = run[loop_start..]
            .find("\n    done\n")
            .map(|i| loop_start + i)
            .expect("failpat loop unterminated");
        let body = &run[loop_start..loop_end];
        assert!(
            body.contains("overall_status"),
            "fail-pattern loop no longer gates overall_status — F-CONF-1-8 regressed"
        );
        assert!(
            !run.contains("END {exit found}"),
            "the fail-open xn END returned"
        );
        assert!(
            !run.contains("cap && /TOOL_SPLICED/ {cap=0}"),
            "the unanchored TOOL_SPLICED close returned"
        );
    }

    /// F-CONF-1-9 FIXED — `scan_chain` fails closed on an empty
    /// marker list and binds each marker's first occurrence AFTER the
    /// previous marker's line (a stale pre-window copy cannot satisfy
    /// the chain).
    // Re-aim (a-conf-corr): the pins now stand on the fixed shapes.
    #[test]
    fn f9_scan_chain_vacuity_and_first_occurrence() {
        let run = read_anchor(RUN_G27);
        for needle in [
            "local prev_line=0 chain_ok=1",
            "_empty_marker_list",
            "awk -F: -v p=\"$prev_line\" '$1>p{print $1;exit}'",
        ] {
            assert!(
                run.contains(needle),
                "scan_chain fixed shape drifted: `{needle}`"
            );
        }
        assert!(
            !run.contains("grep -anF \"$m\" \"$log\" | head -n1"),
            "the head -n1 first-occurrence binding returned in scan_chain"
        );
    }

    /// F-CONF-1-10 — the link-free assist legs: 13 cases take
    /// `_l: &mut L` and exercise only the shared convention tables —
    /// the attestation boundary is now named in the table itself.
    // Re-aim (a-conf-corr): the census stays 13 and the boundary note
    // rides the table.
    #[test]
    fn f10_link_free_cases_census() {
        let cases = read_anchor(ASSIST_CASES);
        assert_eq!(
            count(&cases, "_l: &mut L"),
            13,
            "link-free case census drifted — re-derive F-CONF-1-10"
        );
        assert!(cases.contains("pub const CASE_COUNT: usize = 49"));
        assert!(
            cases.contains("never touch the provider"),
            "the `_l` attestation-boundary note left the table"
        );
    }

    /// F-CONF-1-11 FIXED — `field_done`'s trailing-comma requirement
    /// is gone (a comma-less last field flushes through `FIELD_TAIL_RE`
    /// via `tail=True`), a `pub struct` whose `{` rides a later line
    /// is resolved by `brace_line` look-ahead instead of emitting a
    /// `{head} ;` unit row, and `CONST_RE`/`STATIC_RE` accept the
    /// lowercase-name shapes.
    // Re-aim (a-conf-corr): the pins now stand on the fixed shapes.
    #[test]
    fn f11_deriver_latent_gaps() {
        let fz = read_anchor(FREEZE_PY);
        for needle in [
            "def field_done(acc):",
            "FIELD_TAIL_RE",
            "def field_row(acc, fattrs, tail=False):",
            "field_row(acc.strip(), fattrs, tail=True)",
            "def brace_line(lines, i):",
            "def gated_write(out, output, root):",
        ] {
            assert!(
                fz.contains(needle),
                "deriver fixed shape drifted: `{needle}`"
            );
        }
        // `{head} ;` is still emitted, but only in the `else` after
        // the brace_line look-ahead has ruled out a `{` on a later
        // line — the pre-fix unguarded path emitted it for every
        // split-head decl.
        for needle in ["elif open_i is not None:", "open_i = brace_line(lines, i)"] {
            assert!(fz.contains(needle), "deriver fix drifted: `{needle}`");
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
            assert!(
                tests.contains(needle),
                "assist self-check drifted: `{needle}`"
            );
        }
        let blk = read_anchor(BLK_CASES);
        assert!(blk.contains("pub const CASE_COUNT: usize = 28"));
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "committed amendment/decision record was removed or rewritten",
            "(?<![A-Za-z0-9_])",
            "drifted rows are not named by any new amendment marker",
            "frozen surface drifted with NO amendment marker",
        ] {
            assert!(
                scope.contains(needle),
                "fail-closed shape drifted: `{needle}`"
            );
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
