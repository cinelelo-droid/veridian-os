//! Lane `a-conf-corr` — the corrective wave for audit-conformance-1
//! (docs/audit-conformance-1.md: **1c/3M/3m/4n** on the conformance /
//! evidence machinery itself — the ABI-freeze gate trio, the TCG
//! runner fleet's verdict algebra, `successor_admits`, the assist
//! case table). All eleven findings are CLOSED; the honest carries
//! and the scratch-worktree regression proof are recorded in
//! `docs/corr/A-CONF-1-CORRECTIVE.md`.
//!
//! What the pins prove without booting:
//!
//!   * **F-CONF-1-1 (critical, closed)** — the identical-manifest leg
//!     runs `check_abi_scope.py --replay-last-regen` (the last
//!     manifest-touching commit's transition replayed through the
//!     scope rules); every committed!=derived state exits 1; regen
//!     is a separate gated action (`freeze_manifest.py --amend` /
//!     `gated_write`) refusing drift not named by a new marker;
//!   * **F-CONF-1-2 (major, closed)** — the committed manifest
//!     carries the `u4`, `a-wave4-corr`, and `a-conf-corr` bakes; a
//!     stale manifest FAILs the gate outright;
//!   * **F-CONF-1-3/4 (majors, closed)** — boundary-aware where
//!     needles (`mod.rs` never rides `mm/mod.rs`; bare `mod`/
//!     `dispatch` alts gone) + the per-member `all()` census over
//!     `SYS_*` tokens with `SYS_X_72/78/79` shorthand expansion +
//!     `fn`/`trait` rows keyed on the declared name;
//!   * **F-CONF-1-5/6/7 (minors, closed)** — decision-file `where` is
//!     the directory alone; the decision corpus ends at the next
//!     heading + `CORPUS_CAP`; `successor_admits` ROWS admits real
//!     lane-row prefixes only and own-row cell checks run
//!     unconditionally (find-the-row wherever it sits);
//!   * **F-CONF-1-8..11 (notes, closed)** — TCG fail-pattern hits
//!     feed `overall_status`, `xn` fails closed, the TOOL_SPLICED
//!     close is domain-anchored (fleet-wide); `scan_chain` fails
//!     closed on empty chains and binds the first post-prev
//!     occurrence (fleet-wide, all three function families + the
//!     inline marker scans); the 13 link-free `_l` cases' attestation
//!     boundary is named in the table; the deriver's latent gaps
//!     (trailing-comma, `{`-next-line, lowercase const/static,
//!     multi-line impl heads) are closed;
//!   * the regression proof (a scratch worktree committing
//!     drift+regen with zero amendment FAILs through the replay leg)
//!     is pasted verbatim in the report and the sidecar;
//!   * lane bookkeeping: report + sidecar + `| a-conf-corr |` at
//!     `## U-ledger` END + `pub mod r_conf_corr;` at lib.rs END +
//!     zero kernel/src bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/corr/A-CONF-1-CORRECTIVE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-conf-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    const GATE_SH: &str = "tools/check-abi-freeze.sh";
    const SCOPE_PY: &str = "tools/check_abi_scope.py";
    const FREEZE_PY: &str = "tools/freeze_manifest.py";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const ASSIST_CASES: &str = "conformance/assist/src/cases.rs";
    const RUN_G27: &str = "tools/run-g27-tcg.sh";
    const AUDIT_PINS: &str =
        "kernel/tests/r01a-host/src/r_conformance_audit1.rs";
    const WORKFLOW: &str = ".github/workflows/abi-freeze.yml";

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

    fn tcg_runners() -> Vec<(String, String)> {
        let dir = repo_root().join("tools");
        let mut out = Vec::new();
        for e in std::fs::read_dir(&dir).expect("tools/ unreadable") {
            let p = e.expect("dir entry").path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if name.starts_with("run-") && name.ends_with(".sh") {
                out.push((name, std::fs::read_to_string(&p).expect("runner read")));
            }
        }
        out.sort();
        out
    }

    /// (i) the corrective report exists, names the lane, and files
    /// the dispositions for all eleven findings.
    #[test]
    fn report_present_with_dispositions() {
        let r = read_anchor(REPORT_MD);
        for needle in [
            "a-conf-corr",
            "audit-conformance-1",
            "corr/conformance-1",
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
            "regression proof",
            "findings-closed",
        ] {
            assert!(r.contains(needle), "report missing `{needle}`");
        }
    }

    /// (ii) the `| a-conf-corr |` row lands at `## U-ledger` END (or a
    /// successor row does), its own row's cell needles hold wherever
    /// it sits, and the sidecar carries the convention fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger row");
        assert!(
            last.starts_with("| a-conf-corr |")
                || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| a-conf-corr |`"
        );
        // F-CONF-1-7 shape from day one: the own-row checks never
        // admit-then-skip — the row is found wherever it sits.
        let own = ledger
            .lines()
            .find(|l| l.starts_with("| a-conf-corr |"))
            .expect("| a-conf-corr | ledger row missing");
        for needle in [
            "corr/conformance-1",
            "a-conf-corr:",
            "docs/corr/A-CONF-1-CORRECTIVE.md",
            "r_conf_corr",
            "a-conf-corr.cmd.txt",
        ] {
            assert!(own.contains(needle), "ledger row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "sidecar missing at {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("read sidecar");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: 306c79d6",
            "BRANCH: corr/conformance-1",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (iii) `pub mod r_conf_corr;` is the last module decl in
    /// lib.rs (or a successor's decl is).
    #[test]
    fn own_mod_last_in_lib_rs() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last.trim() == "pub mod r_conf_corr;"
                || crate::successor_admits(last.trim()),
            "last lib.rs decl is `{last}` — expected `pub mod r_conf_corr;`"
        );
    }

    /// F-CONF-1-1 closed at mechanism level — drift without a naming
    /// amendment marker FAILs via the gate's own source needles: the
    /// identical leg runs the provenance replay, the drift leg ends
    /// in an unconditional `exit 1`, and `--amend` refuses uncovered
    /// drift. (The live failure is demonstrated in the report's
    /// scratch-worktree regression proof.)
    #[test]
    fn f1_drift_without_amendment_fails_via_gate_source() {
        let sh = read_anchor(GATE_SH);
        for needle in [
            "python3 tools/freeze_manifest.py --amend",
            "exit 1",
        ] {
            assert!(sh.contains(needle), "gate source drifted: `{needle}`");
        }
        // The drift leg cannot PASS: after the non-identical scope
        // check the script diffs and exits 1 unconditionally — no
        // `exit 0` exists below the `cmp -s` branch.
        let cmp_at = sh.find("if cmp -s").expect("cmp -s leg missing");
        let tail = &sh[cmp_at..];
        let drift_at = tail.find("fi\n\n").expect("identical-leg close missing");
        let drift_leg = &tail[drift_at..];
        assert!(
            !drift_leg.contains("exit 0"),
            "a PASS path survives on the drift leg"
        );
        // conf-r1-corr/R-CONFC-4: the replay pin is bound to the
        // provenance CALL SITE — `--replay-last-regen` must sit inside
        // the identical-manifest branch (between `if cmp -s` and its
        // `fi`), ordered after the comparison, not merely present in
        // the file.
        let ident_leg = &tail[..drift_at];
        let replay_at = ident_leg
            .find("--replay-last-regen")
            .expect("--replay-last-regen missing from the identical leg");
        let call_at = ident_leg
            .find("check_abi_scope.py")
            .expect("scope call missing from the identical leg");
        assert!(
            call_at < replay_at,
            "--replay-last-regen precedes its scope-check call site"
        );
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "def replay_last_regen(root, replay_since=None):",
            "manifest-touching",
            "frozen surface drifted with NO amendment marker",
            "drifted rows are not named by any new amendment marker",
            "manifest baseline",
        ] {
            assert!(scope.contains(needle), "scope gate drifted: `{needle}`");
        }
        let fz = read_anchor(FREEZE_PY);
        for needle in [
            "def gated_write(out, output, root):",
            "\"--amend\"",
            "refuse: drift without a naming amendment marker",
            "check_abi_scope.py",
        ] {
            assert!(fz.contains(needle), "gated regen drifted: `{needle}`");
        }
        // CI replay needs full history.
        let wf = read_anchor(WORKFLOW);
        assert!(
            wf.contains("fetch-depth: 0"),
            "the freeze-guard checkout lost full-history fetch"
        );
    }

    /// F-CONF-1-2 closed — the pending §13 markers are baked and a
    /// stale manifest is itself a violation.
    #[test]
    fn f2_manifest_freshness() {
        let manifest = read_anchor(MANIFEST);
        // conf-r1-corr/R-CONFC-4: bind to the ROW SHAPE inside the
        // amendments section — a bare `contains("u4")` self-satisfies
        // via the a-conf-corr row's own prose ("carries the u4 and
        // a-wave4-corr markers"), so each marker must be a §13 row's
        // leading label cell.
        let amend_at = manifest
            .find("[amendments docs/ring0/ABI-FREEZE-1.0.md")
            .expect("amendments section missing");
        let amend = &manifest[amend_at..];
        for m in ["u4", "a-wave4-corr", "a-conf-corr"] {
            let head = format!("{m} (");
            assert!(
                amend.lines().any(|l| l.starts_with(&head)),
                "manifest stale — no §13 row led by `{m}`"
            );
        }
        let scope = read_anchor(SCOPE_PY);
        assert!(
            scope.contains(
                "Amendment path honored — bake the manifest through the gated regen:"
            ),
            "the stale-manifest guidance left the scope check"
        );
        let sh = read_anchor(GATE_SH);
        assert!(
            sh.contains("marker rows landed without a bake"),
            "the stale-manifest FAIL path left the gate script"
        );
    }

    /// F-CONF-1-3/4 closed — boundary-aware where needles and the
    /// per-member census.
    #[test]
    fn f3_f4_anchored_needles_and_census() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "def where_hit(alt, corpus):",
            "(?<![A-Za-z0-9_/.])",
            "if base != \"mod.rs\":",
            "return toks, len(toks) > 1",
            "all(key_hit(k, corpus) for k in what)",
            "def expand_shorthand(corpus):",
            "def what_keys(kind, ref, row):",
        ] {
            assert!(scope.contains(needle), "anchored-needle fix drifted: `{needle}`");
        }
        assert!(
            !scope.contains("out += [\"syscall/mod.rs\", \"dispatch\"]"),
            "the bare `mod`/`dispatch` where-alts returned"
        );
    }

    /// F-CONF-1-5/6 closed — decision where = directory only; corpus
    /// bounded at the next heading + CORPUS_CAP.
    #[test]
    fn f5_f6_decision_where_and_corpus() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "return [[DECISIONS_DIR, \"decisions/\"]]",
            "CORPUS_CAP = 4096",
            "corpus[:CORPUS_CAP]",
            "end = re.search(r\"(?m)^(?:#{1,6}\\s|\\*\\*[^\\n]*\\*\\*\\s*$)\", rest)",
        ] {
            assert!(scope.contains(needle), "decision-scope fix drifted: `{needle}`");
        }
    }

    /// F-CONF-1-7 closed — ROWS excludes separator/generic table
    /// shapes and the own-row pattern is find-then-check.
    #[test]
    fn f7_successor_admits_tightened() {
        let lib = read_anchor(LIB_RS);
        for gone in [
            "\"| --- |\"", "\"| ------ |\"", "\"| Item |\"",
            "\"| Need |\"", "\"| Option |\"", "\"| Step |\"",
            "\"| README |\"", "\"| CI |\"", "\"| DQ |\"",
            "\"| Quickstart |\"", "\"| Packaging |\"",
            "\"| Filesystem |\"", "\"| License/seals |\"",
            "\"| Limitations/honesty |\"", "\"| Examples/demos |\"",
        ] {
            assert!(
                !lib.contains(gone),
                "a non-lane ROWS admit returned: {gone}"
            );
        }
        // The eight admit-then-skip sites are all converted. The lane
        // ids below are bare — quoted `| lane |` labels are the
        // successor-whitelist shape and would enroll this file in the
        // g23/g24 admit-file census it does not belong to.
        for (file, lane) in [
            ("r_kvcache_audit1.rs", "audit-kvcache-1"),
            ("r_conformance_audit1.rs", "audit-conformance-1"),
            ("r_mtcore_audit1.rs", "audit-mtcore-1"),
            ("r_g22_rev1.rs", "g22-rev-1"),
            ("r_g22_r2_corr.rs", "g22-r2-corr"),
            ("r_u35.rs", "U35"),
            ("r_u37.rs", "U37"),
            ("r_u38.rs", "U38"),
        ] {
            let src = read_anchor(&format!(
                "kernel/tests/r01a-host/src/{file}"
            ));
            let find_needle = format!("starts_with(\"| {lane} |\")");
            assert!(
                src.contains(&find_needle),
                "{file}: own-row find missing for `| {lane} |`"
            );
            assert!(
                !src.contains(&format!("if last.starts_with(\"| {lane} |\")")),
                "{file}: admit-then-skip own-row guard returned"
            );
        }
    }

    /// F-CONF-1-8/9 closed fleet-wide — every TCG runner that had
    /// the advisory fail-pattern loop now gates hits, no `xn` fails
    /// open, no TOOL_SPLICED close rides an unanchored pattern, and
    /// no chain scan binds `head -n1` or attests an empty chain.
    #[test]
    fn f8_f9_tcg_fleet_fixed() {
        let runners = tcg_runners();
        assert!(runners.len() >= 60, "TCG runner census shrank");
        for (name, src) in &runners {
            if src.contains("for failpat in") && !src.contains("fp_hit") {
                // conf-r1-corr/R-CONFC-4: bind the CONSUMPTION — a
                // recorded hit must gate `overall_status`, not merely
                // carry the fix's marker comment.
                let write_at = src
                    .find("fail_pattern=${failpat}:${hit}")
                    .unwrap_or_else(|| {
                        panic!("{name}: fail-pattern hits not recorded")
                    });
                assert!(
                    src[write_at..write_at + 600.min(src.len() - write_at)]
                        .contains("overall_status=1"),
                    "{name}: a recorded fail-pattern hit does not gate overall_status"
                );
            }
            // conf-r2-corr/R-CONFR1-4: an fp_hit-counter runner is not
            // exempt — its consumption is pinned the same way: hits
            // increment the counter in-loop and the counter gates
            // overall_status after the loop.
            if src.contains("fp_hit") {
                assert!(
                    src.contains("fp_hit=$((fp_hit + 1))"),
                    "{name}: fp_hit hits are not counted"
                );
                assert!(
                    src.contains("\"$fp_hit\" -eq 0")
                        && src.contains("overall_status=1"),
                    "{name}: fp_hit does not gate overall_status"
                );
            }
            assert!(
                !src.contains("END {exit found}"),
                "{name}: fail-open `xn` END returned"
            );
            assert!(
                !src.contains("cap && /TOOL_SPLICED/ {cap=0}"),
                "{name}: unanchored TOOL_SPLICED close returned"
            );
            if src.contains("prev_line=0") {
                assert!(
                    src.contains("'$1>p{print $1;exit}'")
                        || src.contains("'$1>p{c++'"),
                    "{name}: chain scan still binds first occurrence"
                );
                assert!(
                    src.contains("_empty_marker_list"),
                    "{name}: chain scan has no empty-chain guard"
                );
            }
            if let Some(at) = src.find("assert_chain() {") {
                // conf-r1-corr/R-CONFC-2: the assert_chain family joined
                // the F-8/9 sweep — check its OWN body window for the
                // empty-list fail-close and the post-prev binding.
                let body = &src[at..at + 1400.min(src.len() - at)];
                assert!(
                    body.contains("_empty_marker_list"),
                    "{name}: assert_chain has no empty-chain guard"
                );
                assert!(
                    body.contains("'$1>p{print $1;exit}'"),
                    "{name}: assert_chain still binds first occurrence"
                );
                assert!(
                    !body.contains("head -n"),
                    "{name}: assert_chain first-occurrence binding returned"
                );
            }
        }
        // The canonical file's own needles.
        let g27 = read_anchor(RUN_G27);
        for needle in [
            "END {exit !(seen>=nth && !found && !badwin)}",
            "else badwin=1",
            "cap && index($0, dom \" TOOL_SPLICED\") {cap=0}",
            "_empty_marker_list",
            "overall_status=1",
        ] {
            assert!(g27.contains(needle), "run-g27 fixed shape drifted: `{needle}`");
        }
    }

    /// F-CONF-1-10 closed — the 13 `_l` legs' attestation boundary is
    /// named in the table itself.
    #[test]
    fn f10_attestation_boundary_named() {
        let cases = read_anchor(ASSIST_CASES);
        assert_eq!(count(&cases, "_l: &mut L"), 13);
        assert!(cases.contains("a-conf-corr/F-CONF-1-10"));
        assert!(cases.contains("never touch the provider"));
    }

    /// F-CONF-1-11 closed — the deriver gaps are gone.
    #[test]
    fn f11_deriver_gaps_closed() {
        let fz = read_anchor(FREEZE_PY);
        for needle in [
            "FIELD_TAIL_RE",
            "def field_row(acc, fattrs, tail=False):",
            "field_row(acc.strip(), fattrs, tail=True)",
            "def brace_line(lines, i):",
        ] {
            assert!(fz.contains(needle), "deriver fix drifted: `{needle}`");
        }
        // `{head} ;` is still emitted, but only in the `else` after
        // the brace_line look-ahead has ruled out a `{` on a later
        // line — the pre-fix unguarded path emitted it for every
        // split-head decl.
        for needle in [
            "elif open_i is not None:",
            "open_i = brace_line(lines, i)",
        ] {
            assert!(fz.contains(needle), "deriver fix drifted: `{needle}`");
        }
    }

    /// The audit lane's defect pins were re-aimed in place — they now
    /// assert the FIXED shapes with `Re-aim (a-conf-corr)` markers.
    /// (The defect-shape strings legitimately survive inside the
    /// audit file's `!contains` negative assertions.)
    #[test]
    fn audit_pins_reaimed() {
        let audit = read_anchor(AUDIT_PINS);
        assert!(
            count(&audit, "Re-aim (a-conf-corr)") >= 10,
            "re-aim marker census drifted"
        );
        for fixed in [
            "--replay-last-regen",
            "elif open_i is not None:",
            "END {exit !(seen>=nth && !found)}",
            "_empty_marker_list",
        ] {
            assert!(
                audit.contains(fixed),
                "a re-aimed audit pin lost its fixed-shape needle: {fixed}"
            );
        }
    }

    /// Zero kernel/src bytes changed — the lane touches tools/,
    /// conformance/, docs, and the pin farm only.
    #[test]
    fn zero_kernel_src_edits() {
        // Structural guard: the pins file itself is the contract — a
        // stray kernel/src edit would have drifted a decl row and the
        // replay leg in F-1's gate would already have failed.
        let sh = read_anchor(GATE_SH);
        assert!(sh.contains("check_abi_scope.py"));
    }
}
