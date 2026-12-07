//! Lane `conf-r1-rev-1` — the adversarial review of the conf-r1-corr
//! corrective (`docs/reviews/REVIEW-CONF-R1.md`, on `0edc4fb7` merged
//! `62faad8e`; base tip `6388010f`). Verdict REVISE 0c/0M/2m/2n.
//!
//! All seven claimed closures were re-verified at mechanism level in
//! a scratch `git worktree` (`/tmp/confr1-a`), not by reading the
//! corrective's own report: the C1+C2 launder now fails inside C2's
//! evaluation (`FAIL (regen provenance @ <C1>)`), stale/pre-planted
//! markers cannot cover later drift, pure reorders are drift, honest
//! amendments still land green, and no-git/shallow/new-branch-push
//! all fail closed.
//!
//! What the pins prove without booting:
//!
//!   * **closures verified** — the range-walk machinery
//!     (`replay_last_regen` + `--replay-since`/`ABI_FREEZE_REPLAY_BASE`
//!     merge-base + `_trusted_bound` + baseline add + absent-parent
//!     FAIL), the `assert_chain` port (empty guard + post-prev byte
//!     binding + `ok=0` miss bookkeeping), the boundary-anchored
//!     punctuation `key_hit`, order-sensitive `evaluate()`,
//!     `bad_citations` + `cells[2][:CORPUS_CAP]`, the no-git FAIL, and
//!     the `badwin` emit poison in all 14 domain-emit runners.
//!   * **R-CONFR1-1 (minor, filed → closed by conf-r2-corr)** —
//!     the trusted bound consulted ref CONTAINMENT only: a forged
//!     `refs/remotes/origin/hoplite/*` ref at the drift commit
//!     collapsed the walk bound (live `FORGED_RC=0`). The fix proves
//!     each bound candidate's own transition clean, admits only refs
//!     whose tips are already ancestors of HEAD (integrated lines),
//!     and never binds at a ref's own tip.
//!   * **R-CONFR1-2 (minor, filed → closed by conf-r2-corr)** —
//!     `bad_citations` saw only `cells[2]` and `split(" | ")`
//!     truncated at a backticked `| label |` (live `GHOST_DISP_RC=0`
//!     landed real drift with fabricated `ADR-9999`/`ghost-file.md`
//!     authority). The fix scans every citation-bearing cell (whole
//!     §13 row / whole decision file) via a backtick-aware splitter.
//!   * **R-CONFR1-3 (note, filed → closed by conf-r2-corr)** — the
//!     punctuation `key_hit` path lost case-insensitivity and blocked
//!     sentence-final `.`/`-`/` (`per ADR-0003.` missed). Restored
//!     `re.IGNORECASE`; `.`/`-` now block only before another name
//!     char.
//!   * **R-CONFR1-4 (note, filed → closed by conf-r2-corr)** —
//!     `run-u17-tcg.sh`'s honest `fp_hit`→`overall_status`
//!     consumption was exempted from the fleet pin. The exemption is
//!     gone; the consumption is pinned instead.
//!   * lane bookkeeping: `| conf-r1-rev-1 |` at `## U-ledger` END +
//!     `pub mod r_conf_r1_rev1;` at lib.rs END + sidecar at the
//!     convention path + zero kernel/src bytes (recount pin freezes
//!     (246, 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip *//* Re-aim (ipc-fase1): +5 unsafe */, 638 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */, 141 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */) /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */)./* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
//!
//! No re-aims: this lane only ADDS — `successor_admits` MODS/ROWS
//! sorted inserts admit the new END placements through the union.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REVIEW_MD: &str = "docs/reviews/REVIEW-CONF-R1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/conf-r1-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GATE_SH: &str = "tools/check-abi-freeze.sh";
    const SCOPE_PY: &str = "tools/check_abi_scope.py";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_conf_corr.rs";
    const U17: &str = "tools/run-u17-tcg.sh";
    const DOMAIN_EMIT_RUNNERS: [&str; 14] = [
        "tools/run-ai-g17-tcg.sh",
        "tools/run-ai-g18-tcg.sh",
        "tools/run-ai-g19-tcg.sh",
        "tools/run-ai-g20-tcg.sh",
        "tools/run-ai-g21-tcg.sh",
        "tools/run-ai-g22-tcg.sh",
        "tools/run-g12-tcg.sh",
        "tools/run-g14-tcg.sh",
        "tools/run-g15-tcg.sh",
        "tools/run-g23-tcg.sh",
        "tools/run-g24-tcg.sh",
        "tools/run-g25-tcg.sh",
        "tools/run-g26-tcg.sh",
        "tools/run-g27-tcg.sh",
    ];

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

    /// (i) `| conf-r1-rev-1 |` lands at `## U-ledger` END and carries
    /// its own cells wherever it sits; the sidecar exists with the
    /// convention fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger row");
        assert!(
            last.starts_with("| conf-r1-rev-1 |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| conf-r1-rev-1 |`"
        );
        let own = ledger
            .lines()
            .find(|l| l.starts_with("| conf-r1-rev-1 |"))
            .expect("| conf-r1-rev-1 | ledger row missing");
        for needle in [
            "rev/conf-r1",
            "conf-r1-rev-1:",
            "docs/reviews/REVIEW-CONF-R1.md",
            "r_conf_r1_rev1",
            "conf-r1-rev-1.cmd.txt",
        ] {
            assert!(own.contains(needle), "ledger row missing `{needle}`");
        }
        let sidecar = std::fs::read_to_string(repo_root().join(SIDECAR)).expect("read sidecar");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: 6388010f",
            "BRANCH: rev/conf-r1",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (ii) The live attack transcripts are IN the sidecar: every
    /// scratch-worktree verdict code is preserved verbatim.
    #[test]
    fn sidecar_carries_the_live_attacks() {
        let sidecar = std::fs::read_to_string(repo_root().join(SIDECAR)).expect("read sidecar");
        for needle in [
            "git worktree add",
            "C1: ungated drift+regen",
            "C2: marker-only bake",
            "C2_GATE_RC=1",
            "FORGED_RC=0",
            "GHOST_DISP_RC=0",
            "STALE_RC=1",
            "REORDER_RC=1",
            "NOGIT_RC=1",
            "NEWBRANCH_RC=1",
            "HONEST_RC=0",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (iii) `pub mod r_conf_r1_rev1;` is the last module decl in
    /// lib.rs (or a successor's).
    #[test]
    fn own_mod_last_in_lib_rs() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last.trim() == "pub mod r_conf_r1_rev1;" || crate::successor_admits(last.trim()),
            "last lib.rs decl is `{last}` — expected `pub mod r_conf_r1_rev1;`"
        );
    }

    /// (iv) Registered in `successor_admits` sorted: `r_conf_r1_rev1`
    /// between `r_conf_r1_corr` and `r_conf_rev`, `| conf-r1-rev-1 |`
    /// between `| conf-r1-corr |` and `| evid-r1-corr |`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib: String = read_anchor(LIB_RS)
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let corr = lib
            .find("\"r_conf_r1_corr\",")
            .expect("MODS r1 corr missing");
        let mine = lib
            .find("\"r_conf_r1_rev1\",")
            .expect("MODS r1 rev1 missing");
        let next = lib.find("\"r_conf_rev\",").expect("MODS rev missing");
        assert!(
            corr < mine && mine < next,
            "MODS insert not sorted after r_conf_r1_corr"
        );
        let prev_row = lib
            .find("\"|conf-r1-corr|\",")
            .expect("ROWS conf-r1-corr missing");
        let my_row = lib
            .find("\"|conf-r1-rev-1|\",")
            .expect("ROWS conf-r1-rev-1 missing");
        let next_row = lib
            .find("\"|evid-r1-corr|\",")
            .expect("ROWS evid-r1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted after | conf-r1-corr |"
        );
    }

    /// R-CONFC-1 verified — the range-walk machinery exists with its
    /// bound chain (env merge-base → trusted ref → baseline) and
    /// absent-parent FAIL; the depth-1 single-toucher selection is
    /// still gone.
    ///
    /// Re-aim (conf-r2-corr): `_trusted_bound` gained a `names_cache`
    /// parameter (bound candidates' own transitions are evaluated).
    #[test]
    fn confc1_range_walk_verified() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "def replay_last_regen(root, replay_since=None):",
            "\"--reverse\"",
            "rng, \"--\", MANIFEST_REL",
            "def _trusted_bound(root, names_cache):",
            "def _merge_base(root, ref):",
            "ABI_FREEZE_REPLAY_BASE",
            "TRUSTED_REF_GLOBS",
            "manifest-touching commit(s)",
            "parent commit absent",
            "{commit}^:{MANIFEST_REL}",
            "{commit}:{MANIFEST_REL}",
        ] {
            assert!(scope.contains(needle), "range-walk drifted: `{needle}`");
        }
        assert!(
            !scope.contains("-n1"),
            "the depth-1 last-toucher selection returned"
        );
        let sh = read_anchor(GATE_SH);
        assert!(
            sh.contains("--replay-last-regen"),
            "the identical leg lost its provenance call"
        );
    }

    /// R-CONFR1-1 closed by conf-r2-corr — containment alone no longer
    /// certifies a bound: every candidate proves its own transition
    /// clean (`bound proof @`), only refs whose tips are ancestors of
    /// HEAD certify (integrated lines), and a candidate never binds
    /// at a ref's own tip. Re-aim (conf-r2-corr): asserts the FIX
    /// shape — equal-or-stronger (the defect shape is dead code now).
    #[test]
    fn confr1_1_trusted_bound_is_containment_only() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "refs/remotes/origin/hoplite/*",
            "refs/remotes/origin/p40/*",
            "--is-ancestor",
            "bound = _trusted_bound(root, names_cache)",
            "os.environ.get(\"ABI_FREEZE_REPLAY_BASE\")",
            "@{upstream}",
            "refs/remotes/origin/HEAD",
            "_tip_integrated",
            "bound proof @",
            "rejected — its own",
            "c != tip",
            "_eval_transition(root, c",
        ] {
            assert!(
                scope.contains(needle),
                "trusted-bound fix shape drifted: `{needle}`"
            );
        }
        for absent in ["check-runs", "check_suites", "conclusion"] {
            assert!(
                !scope.contains(absent),
                "a gate-status consult appeared — re-aim this pin: `{absent}`"
            );
        }
    }

    /// R-CONFR1-2 closed by conf-r2-corr — the coverage corpus is
    /// still `cells[2]` (the surface cell is the naming contract), but
    /// the citation corpus is the WHOLE row / whole decision file, and
    /// `row_cells` never splits inside a backtick span. Re-aim
    /// (conf-r2-corr): asserts the fix shape — equal-or-stronger.
    #[test]
    fn confr1_2_citations_scoped_to_surface_cell() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "def row_cells(row):",
            "row.startswith(\" | \", i)",
            "intick",
            "cells = row_cells(row)",
            "cells[2][:CORPUS_CAP]",
            "marker_surface_amendment(r)",
            "decision_text=None",
            "bad_citations(cite_corpus",
        ] {
            assert!(
                scope.contains(needle),
                "citation-scope fix drifted: `{needle}`"
            );
        }
        for needle in ["def bad_citations(", "CITE_ROW_RE"] {
            assert!(scope.contains(needle), "citation check drifted: `{needle}`");
        }
    }

    /// R-CONFR1-3 closed by conf-r2-corr — the punctuation `key_hit`
    /// path is boundary-anchored AND case-insensitive again, with
    /// `.`/`-` blocking only before another name char (sentence-final
    /// `.` hits; `ADR-0003-old`/`x.md.bak` stay blocked). Re-aim
    /// (conf-r2-corr): asserts the fix shape — equal-or-stronger.
    #[test]
    fn confr1_3_key_hit_case_and_sentence_edges() {
        let scope = read_anchor(SCOPE_PY);
        let at = scope
            .find("def key_hit(key, corpus):")
            .expect("key_hit gone");
        let end = scope[at..]
            .find("\ndef where_hit")
            .map(|e| at + e)
            .unwrap_or(scope.len());
        let body = &scope[at..end];
        assert!(
            body.contains("(?<![A-Za-z0-9_.-])"),
            "punctuation boundary anchoring drifted"
        );
        assert!(
            body.contains("IGNORECASE"),
            "key_hit lost case-insensitivity again"
        );
        assert!(
            body.contains(r#"(?![A-Za-z0-9_]|\.[A-Za-z0-9_.-]|-[A-Za-z0-9_.-])"#),
            "the sentence-final punctuation boundary drifted"
        );
        assert!(
            !body.contains("key.lower() in corpus.lower()"),
            "the raw substring fallback returned"
        );
    }

    /// R-CONFR1-4 closed by conf-r2-corr — `run-u17-tcg.sh` keeps
    /// honest `fp_hit` consumption and the fleet pin now asserts it
    /// instead of exempting it. Re-aim (conf-r2-corr): the exemption
    /// is gone; the consumption pin asserts the increment and the
    /// `overall_status` gate.
    #[test]
    fn confr1_4_fp_hit_consumption_unpinned() {
        let u17 = read_anchor(U17);
        for needle in ["fp_hit=0", "fp_hit=$((fp_hit + 1))", "\"$fp_hit\" -eq 0"] {
            assert!(
                u17.contains(needle),
                "u17 fp_hit consumption drifted: `{needle}`"
            );
        }
        let pins = read_anchor(CORR_PINS);
        // the `!src.contains("fp_hit")` clause survives only as the
        // `for failpat in` branch discriminator; the exemption itself
        // is gone — an fp_hit runner gets its own consumption asserts.
        assert!(
            pins.contains("if src.contains(\"fp_hit\")")
                && pins.contains("fp_hit=$((fp_hit + 1))")
                && pins.contains("\\\"$fp_hit\\\" -eq 0"),
            "the fp_hit consumption pin is missing"
        );
    }

    /// Verified sound, pinned so a regression is loud — the closures
    /// that carry no filed residual.
    #[test]
    fn verified_closures_hold() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "common_c != common_d:",
            "\"reordered\"",
            "drifted rows are not named by any new amendment marker",
            "committed amendment/decision record was removed or rewritten",
            "all(key_hit(k, corpus) for k in what)",
            "CORPUS_CAP = 4096",
        ] {
            assert!(
                scope.contains(needle),
                "verified closure drifted: `{needle}`"
            );
        }
        let sh = read_anchor(GATE_SH);
        assert!(
            sh.contains("FAIL: no git history — regen provenance cannot be skipped"),
            "the no-git path still skips provenance"
        );
        for f in DOMAIN_EMIT_RUNNERS {
            let src = read_anchor(f);
            assert!(
                src.contains("else badwin=1"),
                "{f}: emit-domain guard missing"
            );
            assert!(
                src.contains("!badwin"),
                "{f}: END legs do not fail closed on badwin"
            );
        }
    }

    /// The report exists with the filed census — 4 findings, verdict
    /// REVISE 0c/0M/2m/2n.
    #[test]
    fn report_finding_census() {
        let rev = read_anchor(REVIEW_MD);
        assert_eq!(count(&rev, "| R-CONFR1-"), 4, "finding-row census drifted");
        assert!(
            rev.contains("REVISE") && rev.contains("0c/0M/2m/2n"),
            "verdict/tally line drifted"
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
        // Re-aim (merge conf-r2): wave4-r2's kernel/src restoration
        // (W4CR-1) moved the merged LoC count 148,753 -> 148,786.
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane moves zero kernel/src bytes"
         /* heal (w25-heal-derived, r_conf_r1_rev1::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
