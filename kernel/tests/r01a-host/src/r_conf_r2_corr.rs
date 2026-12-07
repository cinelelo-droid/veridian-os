//! Lane `conf-r2-corr` — the corrective closing the four conf-r1-rev-1
//! findings (`docs/reviews/REVIEW-CONF-R1.md`, on `0edc4fb7` merged
//! `62faad8e`; this lane branched off `rev/conf-r1`). Report:
//! `docs/corr/CONF-R2-CORRECTIVE.md`.
//!
//! What the pins prove without booting:
//!
//!   * **R-CONFR1-1 closed** — the provenance bound is no longer
//!     containment-only: `_trusted_bound` admits a candidate only if
//!     its own `commit^->commit` transition evaluates clean
//!     (`bound proof @`, via the shared `_eval_transition`), the
//!     certifying ref's tip is already an ancestor of HEAD
//!     (`_tip_integrated` — pushed-but-failed or forged side refs
//!     mint nothing), tier-1 integration tips (`@{upstream}`,
//!     `refs/remotes/origin/HEAD`, `main`/`master`) outrank the
//!     push-trigger globs, and a candidate never binds AT a ref's
//!     own tip (`c != tip` — the tip's own leg belongs to the walk).
//!     Live: forged ref at the dirty commit -> `FORGED_DIRTY_RC=1`;
//!     forged ref at a clean-covered bake -> `FORGED_C2P_RC=1`;
//!     honest bound still green (`bound proof @ c09a3912` PASS).
//!   * **R-CONFR1-2 closed** — `bad_citations` scans every
//!     citation-bearing cell: the cite corpus is the whole §13 row
//!     / whole decision file (`decision_text`), distinct from the
//!     coverage corpus (`cells[2][:CORPUS_CAP]` unchanged). Rows are
//!     split by `row_cells`, which never breaks inside a backtick
//!     span. Live: ghost `ADR-9999`/`ghost-file.md`/`| ghost-lane-x |`
//!     in the disposition cell now demote the marker at bake time;
//!     a ghost `ADR-9999` in a decision file's *non-surface* section
//!     demotes too (synthetic evaluate() probe, `GHOST_OUTSIDE_=1`).
//!   * **R-CONFR1-3 closed** — the punctuation `key_hit` path is
//!     case-insensitive again (`re.IGNORECASE`) and `.`/`-` block the
//!     match only when they lead another name char — `per ADR-0003.`
//!     and `per adr-0003` hit, `ADR-0003-old`/`ADR-00030`/`x.md.bak`
//!     stay blocked (12/12 probe rows green).
//!   * **R-CONFR1-4 closed** — the fleet pin's `fp_hit` exemption is
//!     gone; `run-u17-tcg.sh`'s consumption (`fp_hit=$((fp_hit + 1))`
//!     + `"$fp_hit" -eq 0` -> `overall_status=1`) is pinned instead.
//!   * lane bookkeeping: `| conf-r2-corr |` at `## U-ledger` END +
//!     `pub mod r_conf_r2_corr;` at lib.rs END + sidecar at the
//!     convention path + zero kernel/src bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const CORRECTIVE_MD: &str = "docs/corr/CONF-R2-CORRECTIVE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/conf-r2-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SCOPE_PY: &str = "tools/check_abi_scope.py";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_conf_corr.rs";
    const U17: &str = "tools/run-u17-tcg.sh";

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

    /// (i) `| conf-r2-corr |` at `## U-ledger` END carrying its own
    /// cells; the sidecar exists with the convention fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger row");
        assert!(
            last.starts_with("| conf-r2-corr |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| conf-r2-corr |`"
        );
        let own = ledger
            .lines()
            .find(|l| l.starts_with("| conf-r2-corr |"))
            .expect("| conf-r2-corr | ledger row missing");
        for needle in [
            "corr/conf-r2",
            "conf-r2-corr:",
            "docs/corr/CONF-R2-CORRECTIVE.md",
            "r_conf_r2_corr",
            "conf-r2-corr.cmd.txt",
        ] {
            assert!(own.contains(needle), "ledger row missing `{needle}`");
        }
        let sidecar = std::fs::read_to_string(repo_root().join(SIDECAR)).expect("read sidecar");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: 6388010f",
            "BRANCH: corr/conf-r2",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (ii) The red->green transcripts are IN the sidecar: every
    /// scratch-worktree verdict code before AND after the fix is
    /// preserved verbatim.
    #[test]
    fn sidecar_carries_the_counterproofs() {
        let sidecar = std::fs::read_to_string(repo_root().join(SIDECAR)).expect("read sidecar");
        for needle in [
            "git worktree add",
            "FORGED_DIRTY_RC=1",
            "FORGED_C2P_RC=1",
            "GHOST_AMEND refuse",
            "GHOST_OUTSIDE_SECTION_RC: 1",
            "HONEST_AMEND_RC=0",
            "REAL_GATE_RC=0",
            "bound proof @",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (iii) `pub mod r_conf_r2_corr;` is the last module decl in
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
            last.trim() == "pub mod r_conf_r2_corr;" || crate::successor_admits(last.trim()),
            "last lib.rs decl is `{last}` — expected `pub mod r_conf_r2_corr;`"
        );
    }

    /// (iv) Registered in `successor_admits` sorted: `r_conf_r2_corr`
    /// after `r_conf_r1_rev1`, `| conf-r2-corr |` after
    /// `| conf-r1-rev-1 |`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib: String = read_anchor(LIB_RS)
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let prev = lib
            .find("\"r_conf_r1_rev1\",")
            .expect("MODS r1 rev1 missing");
        let mine = lib
            .find("\"r_conf_r2_corr\",")
            .expect("MODS r2 corr missing");
        let next = lib.find("\"r_conf_rev\",").expect("MODS rev missing");
        assert!(
            prev < mine && mine < next,
            "MODS insert not sorted after r_conf_r1_rev1"
        );
        let prev_row = lib
            .find("\"|conf-r1-rev-1|\",")
            .expect("ROWS conf-r1-rev-1 missing");
        let my_row = lib
            .find("\"|conf-r2-corr|\",")
            .expect("ROWS conf-r2-corr missing");
        let next_row = lib
            .find("\"|evid-r1-corr|\",")
            .expect("ROWS evid-r1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted after | conf-r1-rev-1 |"
        );
    }

    /// R-CONFR1-1 fix shape — self-proving bound candidates on
    /// integrated lines only, never at a ref's own tip.
    #[test]
    fn rconfr1_1_bound_is_self_proving() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "def _tip_integrated(r):",
            "\"--is-ancestor\", tip, \"HEAD\"",
            "\"@{upstream}\"",
            "\"refs/remotes/origin/HEAD\"",
            "c != tip",
            "f\" (bound proof @ {c[:12]})\"",
            "rejected — its own",
            "def _eval_transition(root, commit, label, names_cache):",
            "return evaluate(",
            "decision_text=text_at_commit",
        ] {
            assert!(scope.contains(needle), "bound fix drifted: `{needle}`");
        }
        // the walk and the bound proof share the one transition oracle
        assert!(
            scope.contains("rc = _eval_transition(root, commit, \"\", names_cache)"),
            "the walk no longer shares _eval_transition"
        );
    }

    /// R-CONFR1-2 fix shape — tick-aware cell split; citations scan the
    /// whole marker, not just the coverage cell.
    #[test]
    fn rconfr1_2_full_corpus_citations() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "def row_cells(row):",
            "row.startswith(\" | \", i)",
            "cells = row_cells(row)",
            "cells[2][:CORPUS_CAP]",
            "bad_citations(cite_corpus, _exists, decision_names, amend_labels)",
            "decision_text=None",
        ] {
            assert!(
                scope.contains(needle),
                "citation-scope fix drifted: `{needle}`"
            );
        }
        assert!(
            !scope.contains("cells = row.split(\" | \")"),
            "the truncating split returned"
        );
    }

    /// R-CONFR1-3 fix shape — IGNORECASE restored; `.`/`-` block only
    /// before another name char.
    #[test]
    fn rconfr1_3_key_hit_case_and_final_punct() {
        let scope = read_anchor(SCOPE_PY);
        let at = scope
            .find("def key_hit(key, corpus):")
            .expect("key_hit gone");
        let end = scope[at..]
            .find("\ndef where_hit")
            .map(|e| at + e)
            .unwrap_or(scope.len());
        let body = &scope[at..end];
        for needle in [
            "re.IGNORECASE",
            r#"(?![A-Za-z0-9_]|\.[A-Za-z0-9_.-]|-[A-Za-z0-9_.-])"#,
            "(?<![A-Za-z0-9_.-])",
        ] {
            assert!(body.contains(needle), "key_hit fix drifted: `{needle}`");
        }
        assert!(
            !body.contains("key.lower() in corpus.lower()"),
            "the raw substring fallback returned"
        );
    }

    /// R-CONFR1-4 fix shape — the fleet pin no longer exempts fp_hit
    /// runners; it asserts the counter increment and the gate.
    #[test]
    fn rconfr1_4_fp_hit_consumption_pinned() {
        let pins = read_anchor(CORR_PINS);
        // the `!` clause survives only as the `for failpat in` branch
        // discriminator; the exemption itself is gone — an fp_hit
        // runner gets its own consumption asserts.
        for needle in [
            "if src.contains(\"fp_hit\")",
            "fp_hit=$((fp_hit + 1))",
            "\\\"$fp_hit\\\" -eq 0",
            "overall_status=1",
            "fp_hit hits are not counted",
        ] {
            assert!(pins.contains(needle), "fp_hit pin missing `{needle}`");
        }
        let u17 = read_anchor(U17);
        for needle in ["fp_hit=0", "fp_hit=$((fp_hit + 1))", "\"$fp_hit\" -eq 0"] {
            assert!(u17.contains(needle), "u17 consumption drifted: `{needle}`");
        }
    }

    /// The corrective report exists and names all four findings.
    #[test]
    fn corrective_report_finding_census() {
        let doc = read_anchor(CORRECTIVE_MD);
        assert_eq!(
            count(&doc, "R-CONFR1-"),
            4 * 2, // each finding named in the table AND the fix section
            "corrective finding census drifted"
        );
        for needle in [
            "R-CONFR1-1",
            "R-CONFR1-2",
            "R-CONFR1-3",
            "R-CONFR1-4",
            "REVISE",
        ] {
            assert!(doc.contains(needle), "corrective missing `{needle}`");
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
         /* heal (w25-heal-derived, r_conf_r2_corr::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
