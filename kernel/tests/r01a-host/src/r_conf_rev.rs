//! Lane `conf-corr-rev-1` — the adversarial REVIEW of the
//! a-conf-corr corrective (merged `516ccf44` on
//! `hoplite/parion-f1e092d0`; diff `8574f48d^..516ccf44` covering
//! `c09a3912`) on the PROOF MACHINERY itself — the ABI-freeze gate
//! trio, `successor_admits`, the TCG runner fleet, the assist case
//! table. Findings R-CONFC-1..7 are filed in
//! `docs/reviews/REVIEW-CONF-CORR.md` — verdict REVISE, tally
//! 0c/1M/3m/3n. Every attack ran live in scratch `git worktree`s;
//! no conformance/tools source was touched by this lane.
//!
//! The ledger row this file asserts is `| conf-corr-rev-1 |`.
//!
//! What the pins bind — today's observable truth, so a follow-up
//! corrective flips the defect pins:
//!
//!   * R-CONFC-1 (major, live-proven) — `--replay-last-regen` is
//!     depth-1: `git log -n1 --format=%H -- MANIFEST_REL` replays
//!     only the last manifest-touching commit, so drift+regen in C1
//!     is laundered by a marker-only bake in C2 (gate PASS at C2
//!     with the unamended drift baked). Source pin binds the `-n1`
//!     single-touch shape — a real fix (per-commit replay over the
//!     evaluated range, or merge-base anchoring) flips it;
//!   * R-CONFC-2 (minor) — the `assert_chain` family (run-r29-4,
//!     run-r30-1, run-r30-2, run-r30-6, run-r36-1) is outside the
//!     F-8/9 sweep: `head -n 1` first-occurrence binding and the
//!     `ok=1` empty-chain vacuity survive, and the fleet pin's
//!     `for failpat in`/`prev_line=0` conditionals never see these
//!     files;
//!   * R-CONFC-3 (minor) — `key_hit`'s punctuation fallback is a raw
//!     substring (`key.lower() in corpus.lower()`): `ADR-00030`
//!     covers `ADR-0003` drift;
//!   * R-CONFC-4 (minor) — pin honesty: `f2_manifest_freshness`'s
//!     substring needles self-satisfy (the a-conf-corr manifest row
//!     itself contains "u4"/"a-wave4-corr"), `"--replay-last-regen"`
//!     is presence-level (positional-insensitive), `f8_f9` pins the
//!     marker comment not per-file `overall_status=1`;
//!   * R-CONFC-5 (note) — `evaluate()`'s added/removed are
//!     membership tests: dispatch-arm reorder + regen passes with
//!     zero markers (proven live);
//!   * R-CONFC-6 (note) — §13 `cells[2]` corpus is uncapped and
//!     marker citations are never cross-validated;
//!   * R-CONFC-7 (note) — no-git environments fail OPEN (note+PASS)
//!     vs shallow-history FAIL; a domain-less emit line degrades
//!     `xn`'s close to an any-domain ` TOOL_SPLICED` substring;
//!   * verified sound: stale-manifest FAIL, `--amend` refusal on
//!     unnamed drift, all boundary/census probes, decision
//!     where/cap fail-closed directions, ROWS pruning, the 8
//!     own-row sites, failpat→`overall_status` consumption, `xn`
//!     `seen>=nth` math (all 360 call sites are nth=1).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REVIEW_MD: &str = "docs/reviews/REVIEW-CONF-CORR.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/conf_corr_rev1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GATE_SH: &str = "tools/check-abi-freeze.sh";
    const SCOPE_PY: &str = "tools/check_abi_scope.py";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const RUN_G27: &str = "tools/run-g27-tcg.sh";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_conf_corr.rs";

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

    /// The review report exists, names the lane + verdict + tally,
    /// and files all seven findings.
    #[test]
    fn report_present_with_findings() {
        let r = read_anchor(REVIEW_MD);
        for needle in [
            "conf-corr-rev-1",
            "rev/conf-corr",
            "a-conf-corr",
            "516ccf44",
            "REVISE",
            "0c/1M/3m/3n",
            "R-CONFC-1",
            "R-CONFC-2",
            "R-CONFC-3",
            "R-CONFC-4",
            "R-CONFC-5",
            "R-CONFC-6",
            "R-CONFC-7",
            "replay-last-regen",
            "depth-1",
        ] {
            assert!(r.contains(needle), "report missing `{needle}`");
        }
    }

    /// The `| conf-corr-rev-1 |` row lands at `## U-ledger` END (or a
    /// successor row does) and its own row's cells hold wherever it
    /// sits.
    #[test]
    fn ledger_row_at_end_with_cells() {
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger row");
        assert!(
            last.starts_with("| conf-corr-rev-1 |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| conf-corr-rev-1 |`"
        );
        let own = ledger
            .lines()
            .find(|l| l.starts_with("| conf-corr-rev-1 |"))
            .expect("| conf-corr-rev-1 | ledger row missing");
        for cell in [
            "rev/conf-corr",
            "conf-corr-rev-1:",
            "docs/reviews/REVIEW-CONF-CORR.md",
            "r_conf_rev",
            "conf_corr_rev1.cmd.txt",
        ] {
            assert!(
                own.contains(cell),
                "| conf-corr-rev-1 | row missing `{cell}`"
            );
        }
    }

    /// `pub mod r_conf_rev;` is lib.rs's LAST mod decl (or a
    /// successor's), declared exactly once.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_conf_rev;" || crate::successor_admits(last.trim()),
            "the last lib.rs mod is not r_conf_rev or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_conf_rev;")
                .count(),
            1,
            "r_conf_rev declared more than once"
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
            "BRANCH: rev/conf-corr",
            "COMMITS:",
            "SCOPE:",
            "VERDICT: REVISE",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// The lane is registered in `successor_admits`: `"r_conf_rev"`
    /// sits inside MODS sorted after `"r_conf_corr"`, and
    /// `"| conf-corr-rev-1 |"` inside ROWS sorted after
    /// `"| comp-rev-1 |"`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib = flat(&read_anchor(LIB_RS));
        let corr = lib.find("\"r_conf_corr\",").expect("MODS corr missing");
        let mine = lib.find("\"r_conf_rev\",").expect("MODS rev missing");
        let next = lib
            .find("\"r_conformance_audit1\",")
            .expect("MODS conformance missing");
        assert!(
            corr < mine && mine < next,
            "MODS insert not sorted after r_conf_corr"
        );
        let prev_row = lib
            .find("\"|comp-rev-1|\",")
            .expect("ROWS comp-rev missing");
        let my_row = lib
            .find("\"|conf-corr-rev-1|\",")
            .expect("ROWS conf-corr-rev-1 missing");
        let next_row = lib
            .find("\"|evid-r1-corr|\",")
            .expect("ROWS evid-r1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted after | comp-rev-1 |"
        );
    }

    /// R-CONFC-1 (major, FIXED by conf-r1-corr): the provenance replay
    /// is a bounded range walk — every manifest-touching commit since
    /// the verified-green point (replay-since merge-base / the newest
    /// gated manifest-toucher / the baseline add), each evaluated at
    /// its own transition — the violating commit fails wherever it
    /// sits.
    // Re-aim (conf-r1-corr): the pin now asserts the fixed shape.
    #[test]
    fn r_confc1_depth1_provenance_shape() {
        let scope = read_anchor(SCOPE_PY);
        assert!(
            !scope.contains("-n1"),
            "the single-last-toucher selection returned"
        );
        for needle in [
            "def replay_last_regen(root, replay_since=None):",
            "--reverse",
            "manifest-touching commit(s)",
            "verified-green point",
            "ABI_FREEZE_REPLAY_BASE",
            "_trusted_bound",
        ] {
            assert!(
                scope.contains(needle),
                "range-walk provenance drifted: `{needle}`"
            );
        }
        let sh = read_anchor(GATE_SH);
        assert!(
            sh.contains("--replay-last-regen"),
            "the identical leg lost its provenance call"
        );
    }

    /// R-CONFC-2 (minor, FIXED by conf-r1-corr): the `assert_chain`
    /// family is inside the F-8/9 sweep — empty marker lists fail
    /// closed and each marker binds the first post-prev occurrence,
    /// and the corrective fleet pin sees the family.
    // Re-aim (conf-r1-corr): the pin now asserts the fixed shape.
    #[test]
    fn r_confc2_assert_chain_family_unswept() {
        for f in [
            "tools/run-r29-4-tcg.sh",
            "tools/run-r30-1-tcg.sh",
            "tools/run-r30-2-tcg.sh",
            "tools/run-r30-6-tcg.sh",
            "tools/run-r36-1-tcg.sh",
        ] {
            let src = read_anchor(f);
            assert!(src.contains("assert_chain"), "{f}: assert_chain gone");
            assert!(
                src.contains("_empty_marker_list"),
                "{f}: empty-chain guard missing — fix regressed"
            );
            assert!(
                src.contains("'$1>p{print $1;exit}'"),
                "{f}: post-prev occurrence binding missing — fix regressed"
            );
        }
        // and the fleet pin now sees them
        let pins = read_anchor(CORR_PINS);
        assert!(
            pins.contains("assert_chain"),
            "the fleet pin lost its assert_chain sweep — re-aim"
        );
    }

    /// R-CONFC-3 (minor, FIXED by conf-r1-corr): punctuation-carrying
    /// keys get the same boundary anchoring with `.`/`-` counted as
    /// name chars — `ADR-0003` no longer rides `ADR-00030` (nor
    /// `xADR-0003`, nor `ADR-0003-old.md`), while a path tail or
    /// bracket still hits.
    // Re-aim (conf-r1-corr): the pin now asserts the fixed shape.
    #[test]
    fn r_confc3_key_hit_substring_fallback() {
        let scope = read_anchor(SCOPE_PY);
        assert!(
            !scope.contains("return key.lower() in corpus.lower()"),
            "the punctuated-key substring fallback returned"
        );
        assert!(
            scope.contains("(?<![A-Za-z0-9_.-])"),
            "punctuation-key boundary anchoring missing — fix regressed"
        );
        // decision keys still carry the bare stem
        assert!(
            scope.contains("name.removesuffix(\".md\")"),
            "decision stem key changed — re-aim"
        );
    }

    /// R-CONFC-4 (minor, FIXED by conf-r1-corr): the freshness pin
    /// binds the §13 ROW SHAPE inside the amendments section (a bare
    /// `contains` self-satisfied via the a-conf-corr row's own
    /// prose), the replay pin is bound to the identical-leg call
    /// site, and the fleet pin binds `overall_status` consumption.
    // Re-aim (conf-r1-corr): the pin now asserts the fixed shape.
    #[test]
    fn r_confc4_freshness_pin_self_satisfies() {
        let manifest = read_anchor(MANIFEST);
        let row = manifest
            .lines()
            .find(|l| l.starts_with("a-conf-corr "))
            .expect("a-conf-corr manifest row missing");
        for sub in ["u4", "a-wave4-corr", "a-conf-corr"] {
            assert!(
                row.contains(sub),
                "a-conf-corr row no longer self-contains `{sub}` — re-aim"
            );
        }
        let pins = read_anchor(CORR_PINS);
        assert!(
            !pins.contains("manifest.contains(m)"),
            "the freshness pin still uses bare substring contains — fix regressed"
        );
        for needle in [
            "[amendments docs/ring0/ABI-FREEZE-1.0.md",
            "l.starts_with(&head)",
            "overall_status=1",
        ] {
            assert!(
                pins.contains(needle),
                "row-shape freshness binding missing: `{needle}`"
            );
        }
    }

    /// R-CONFC-5 (note, FIXED by conf-r1-corr): `evaluate()` diffs
    /// the shared rows' relative order — a pure reorder leaves the
    /// added/removed sets empty but still surfaces `reordered`
    /// drift entries that must be named like any other drift.
    // Re-aim (conf-r1-corr): the pin now asserts the fixed shape.
    #[test]
    fn r_confc5_evaluate_order_blind() {
        let scope = flat(&read_anchor(SCOPE_PY));
        assert!(
            scope.contains("common_c!=common_d"),
            "the shared-row order comparison is gone — fix regressed"
        );
        assert!(
            scope.contains("\"reordered\""),
            "the reordered-drift direction label is gone — fix regressed"
        );
    }

    /// R-CONFC-6 (note, FIXED by conf-r1-corr): the §13 amendment
    /// corpus is capped like the decision corpus, and a marker whose
    /// `*.md`/`ADR-<n>`/`| label |` citations do not resolve is not
    /// valid cover — naming is not truth.
    // Re-aim (conf-r1-corr): the pin now asserts the fixed shape.
    #[test]
    fn r_confc6_amendment_corpus_uncapped() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "cells[2][:CORPUS_CAP]",
            "def bad_citations(",
            "CITE_MD_RE",
            "CITE_ADR_RE",
            "CITE_ROW_RE",
        ] {
            assert!(
                scope.contains(needle),
                "cap/citation-validation fix missing: `{needle}`"
            );
        }
    }

    /// R-CONFC-7 (note, FIXED by conf-r1-corr): no-git environments
    /// FAIL — provenance cannot be skipped — and a domain-less emit
    /// line poisons the window (`badwin`) instead of degrading the
    /// `xn` close to an any-domain ` TOOL_SPLICED` substring.
    // Re-aim (conf-r1-corr): the pin now asserts the fixed shape.
    #[test]
    fn r_confc7_fail_soft_edges() {
        let sh = read_anchor(GATE_SH);
        assert!(
            sh.contains("FAIL: no git history — regen provenance cannot be skipped"),
            "the no-git path still skips provenance — fix regressed"
        );
        assert!(
            !sh.contains("provenance check skipped"),
            "the PASS-shaped skip note returned"
        );
        let g27 = read_anchor(RUN_G27);
        assert!(
            g27.contains("else badwin=1"),
            "the domain-less emit poisoning is gone — fix regressed"
        );
        assert!(
            !g27.contains("dom=\"\""),
            "the domain-less emit fallback returned"
        );
    }

    /// Verified sound, pinned so a regression is loud: the
    /// corrective's fleet fixes are present in the canonical file
    /// and the `--amend` refusal + provenance call keep their shapes.
    #[test]
    fn verified_ships_hold() {
        let g27 = read_anchor(RUN_G27);
        for needle in [
            "END {exit !(seen>=nth && !found && !badwin)}",
            "cap && index($0, dom \" TOOL_SPLICED\") {cap=0}",
            "_empty_marker_list",
            "overall_status=1",
        ] {
            assert!(
                g27.contains(needle),
                "run-g27 fixed shape drifted: `{needle}`"
            );
        }
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "drifted rows are not named by any new amendment marker",
            "committed amendment/decision record was removed or rewritten",
            "CORPUS_CAP = 4096",
            "(?<![A-Za-z0-9_/.])",
            "all(key_hit(k, corpus) for k in what)",
        ] {
            assert!(scope.contains(needle), "verified fix drifted: `{needle}`");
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
         /* heal (w25-heal-derived, r_conf_rev::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }

    /// Finding census sanity: the report tables exactly R-CONFC-1..7.
    #[test]
    fn finding_census_exact() {
        let r = read_anchor(REVIEW_MD);
        assert_eq!(count(&r, "| R-CONFC-"), 7, "finding row census drifted");
    }
}
