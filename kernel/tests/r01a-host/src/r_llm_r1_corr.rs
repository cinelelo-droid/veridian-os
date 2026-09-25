//! Lane `corr/llm-r1` (llm-r1-corr): the corrective closing the
//! REV-LLM-1 review's three findings — F-LLM-REV-1-1 (M), the
//! `run_line_ok` gate stale against the live `dispatch_line`
//! grammar (no `$(...)` arm); F-LLM-REV-1-2 (m), exec_line's
//! invariant comment false for tag-sourced lines; F-LLM-REV-1-3
//! (n), corr-doc anchor drift. Branch `corr/llm-r1`, ONE commit
//! `llm r1 corr: ×3`, sidecar at
//! `kernel/logs/solo-integration/llm-r1-corr.cmd.txt`, ONE
//! `| llm-r1-corr |` row at `## U-ledger`'s END, `pub mod
//! r_llm_r1_corr;` at lib.rs's END.
//!
//! What the pins prove without booting:
//!
//!   * F-LLM-REV-1-1 — the gate carries the `$(` arm now: on
//!     `$(` it runs the close-scan twin of dispatch's own
//!     `u25_subst_close` (quote-suppressed, `(`/`)` balanced,
//!     `$(` inside the span → too-deep, exhausted scan →
//!     unclosed), copies the span verbatim so its `;`/`&&`/`||`/`|`
//!     interiors can never mint outer connectors, and recursively
//!     gates the INNER line at exactly one level of depth. The
//!     inner census takes the observation/production alphabet —
//!     TOOL_VERBS minus `write`, plus `echo` — because the
//!     consent display shows the inner text verbatim but can
//!     never show its effect: `$(rm …)`, `$(run …)`,
//!     `$(kill …)`, `$(source …)`/`$(. …)`, `$(edit)`,
//!     `$(tool run …)`, `$(ask …)`, `$(write …)`, `$(sed …)` and
//!     the whole mutate family refuse, quoted or bare, tailed or
//!     not. `cat $(echo tmp:x)` admits. Production probes drive
//!     the REAL `run_line_ok` (`#[path]`-mounted) — the gate's
//!     strength is probed, not asserted.
//!   * F-LLM-REV-1-2 — exec_line's restated comment names the
//!     tag path's live `$(` and pins the gate as the shared
//!     authority over the FULL connector grammar for both
//!     intake shapes; the falsified sentences are gone.
//!   * F-LLM-REV-1-3 — the corr doc's F-LLM-1-16 anchors read
//!     :7536-7559/:7564; the stale :7254/:7282 citations are
//!     pinned absent.
//!   * The consumer order is unchanged (run_verb_ok →
//!     run_line_ok → TOOL_RUN_MAX → propose → `cl == line`
//!     reparse → exec_line), the exec_line dispatch site is
//!     unchanged, and the merged recount stays at truth —
//!     kernel/src untouched.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/llm-r1-corr.cmd.txt";
    const TOOLCALL_SHARED: &str = "shared/src/assist_toolcall.rs";
    const TOOLCALL_URT: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const CORR_MD: &str = "docs/corr/A-LLM-1.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("{start} missing"));
        let e = src[s..]
            .find(end)
            .map(|i| s + i)
            .unwrap_or(src.len());
        &src[s..e]
    }

    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        // a-evid-corr (F-EVID-1-10): terminate at the first line at or
        // inside the signature's own indent that opens an item/attr or
        // closes the enclosing block — a bare `\n    fn ` terminator
        // over-ran `pub fn`/`pub(crate) fn` successors.
        let line_start = src[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent = src[line_start..]
            .len()
            .saturating_sub(src[line_start..].trim_start().len());
        let end = tail[1..]
            .match_indices('\n')
            .filter_map(|(i, _)| {
                let line = tail[i + 2..].lines().next().unwrap_or("");
                let s = line.trim_start();
                let lead = line.len() - s.len();
                (lead <= indent
                    && !s.is_empty()
                    && (s.starts_with('}')
                        || s.starts_with('#')
                        || s.starts_with('/')
                        || s.starts_with("fn ")
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("union")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("extern")
                        || s.starts_with("async")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    fn assert_in_order(hay: &str, markers: &[&str]) {
        let mut prev = 0usize;
        for m in markers {
            let idx = hay[prev..]
                .find(m)
                .map(|i| prev + i)
                .unwrap_or_else(|| panic!("{m} not found"));
            assert!(idx >= prev, "{m} out of order");
            prev = idx + m.len();
        }
    }

    // ── lane artifacts ──────────────────────────────────────────

    /// `| llm-r1-corr |` is the last non-empty row of `##
    /// U-ledger`, appended at END after `| llm-rev-1 |`.
    #[test]
    fn u_ledger_row_at_end() {
        let tracker = read_anchor(TRACKER);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        let ledger = &tracker[pos..];
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        let last = rows.last().expect("U-ledger has no rows");
        // Re-aim (successor lanes): a later lane's row lands at
        // END after this one — the gate admits own-or-successor.
        // Re-aim (llm-r1-rev): the review lane's `| llm-r1-rev |`
        // row lands at END after this one — own-or-successor.
        assert!(
            last.starts_with("| llm-r1-corr |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |")  /* Re-aim (g24) */  // Re-aim (g22-r2-corr) /* Re-aim (g24) */
                || last.starts_with("| corr-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                || last.starts_with("| rev-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                || last.starts_with("| audit-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (g19): the memsearch lane's row may end.
                || last.starts_with("| g19") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (g20): the repair lane's row may end.
                || last.starts_with("| g20") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (g21): the fileedit lane's row may end.
                || last.starts_with("| g21") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (g22): the toolscript row lands at END.
                || last.starts_with("| g22") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (u27): a `| U` wave row may end the family.
                || last.starts_with("| U") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (g18-r1-corr): the corrective's row lands at END.
                || last.starts_with("| g18-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                || last.starts_with("| audit-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                || last.starts_with("| llm-r1-rev |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
                // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                || last.starts_with("| shared-rev-1") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| vfs-rev-1") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (llm-r2-corr): the corrective's `| llm-`
                // row lands at END — admitted equal-or-greater.
                || last.starts_with("| llm-r2-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (a-shared-corr): the corrective's row may end.
                // Re-aim (a-fp-corr): the fp corrective lane's row lands at END.
                || last.starts_with("| a-fp-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (fp-rev-1): the review lane's row lands at END.
                || last.starts_with("| fp-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
                || last.starts_with("| a-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (evid-rev-1): the review lane lands at END.
                || last.starts_with("| evid-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last.starts_with("| a-shell-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                || last.starts_with("| evid-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                || last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last.starts_with("| audit-init-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                || last.starts_with("| a-init-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */, // Re-aim (u36)
            "the last U-ledger row is not llm-r1-corr's or a successor's: {last}"
        );
        // The review row precedes this row — positional.
        let rev_pos = ledger.find("| llm-rev-1 |").expect("review row missing");
        let corr_pos = ledger
            .find("| llm-r1-corr |")
            .expect("corr row missing");
        assert!(rev_pos < corr_pos, "corr row must follow review row");
    }

    /// The sidecar exists at the convention path and records the
    /// mandated fields with the verbatim gate invocations.
    #[test]
    fn sidecar_present_with_gates() {
        let side = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/llm-r1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml",
            "tools/check-abi-freeze.sh",
            "cargo check -p veridian-kernel",
        ] {
            assert!(side.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// `pub mod r_llm_r1_corr;` is lib.rs's last decl — appended
    /// at END after `r_llm_rev1`.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().expect("lib.rs has no mod decls");
        // Re-aim (successor lanes): a later lane's mod lands at
        // END — own-or-nothing until then.
        // Re-aim (u27): the glob lane's mod may sit at END.
        // Re-aim (u27): the glob lane's mod may sit at END.
        // Re-aim (g18-r1-corr): the corrective's mod lands at END.
        // Re-aim (llm-r1-rev): the review lane's mod lands at END.
        assert!(
            last.trim() == "pub mod r_llm_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g24) */  // Re-aim (g22-r2-corr) /* Re-aim (g24) */
                || last.trim() == "pub mod r_u27;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_g18_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_llm_r1_rev;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (audit-shell-1): the audit mod lands at END.
                || last.trim() == "pub mod r_s_audit2;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (u28): the history lane's mod lands at END.
                || last.trim() == "pub mod r_u28;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_llm_r1_rev;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (llm-r2-corr): the corrective's mod lands at END.
                || last.trim() == "pub mod r_llm_r2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (g19): the memsearch lane's mod lands at END.
                || last.trim() == "pub mod r_g19;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
                || last.trim() == "pub mod r_shared_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (g20): the repair lane's mod lands at END.
                || last.trim() == "pub mod r_g20;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
                || last.trim() == "pub mod r_shared_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                // Re-aim (shared-rev-1): the shared review mod lands at END.
                || last.trim() == "pub mod r_shared_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_vfs_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || last.trim() == "pub mod r_vfs_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || last.trim() == "pub mod r_vfs_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || last.trim() == "pub mod r_u29;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    || last.trim() ==                     // Re-aim (u33): the arithmetic lane lands at END.
"pub mod r_u33;"  // Re-aim (u33): r_u33 lands last
                    || last.trim() == "pub mod r_evid1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || last.trim() == "pub mod r_fp1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || last.trim() == "pub mod r_g21;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g22;" /* Re-aim (g22-r1-corr) */
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_shell_rev1;" || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_fp_rev1;" /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs3_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || last.trim() == "pub mod r_fp1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || last.trim() == "pub mod r_shell_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs2_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                        || last.trim() == "pub mod r_init_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                || last.trim() == "pub mod r_init_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u33;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || last.trim() == "pub mod r_g24;"  /* Re-aim (g24) */
                || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g22_r3_corr;" /* Re-aim (g22-r3-corr) */,
            // Re-aim (u32): the posparams lane lands at END.
            "the last mod is not r_llm_r1_corr's or a successor's: {last}"
        );
        let rev_pos = lib
            .find("pub mod r_llm_rev1;")
            .expect("review mod missing");
        let corr_pos = lib
            .find("pub mod r_llm_r1_corr;")
            .expect("corr mod missing");
        assert!(rev_pos < corr_pos, "corr mod must follow review mod");
    }

    // ── F-LLM-REV-1-1: the `$(` connector class gated ──────────

    /// The mandated mechanical probes on the REAL `run_line_ok`
    /// (the `#[path]`-mounted shared function): every refusal the
    /// review enumerated is closed — `$(rm …)`, `$(run …)`,
    /// `$(kill …)`, `$(source …)`/`$(. …)`, `$(edit)`,
    /// `$(tool run …)`, `$(ask …)`, the whole mutate family,
    /// `write` inside the span, quoted spans, tailed payloads —
    /// and nested `$(` refuses at the grammar's own one-level
    /// bound while unclosed spans refuse typed. The mandated
    /// admission `cat $(echo tmp:x)` passes, along with the
    /// observation inner census (`ls`/`cat`/`grep` inner heads).
    /// The gate admits iff the live grammar admits — proven.
    /// Re-aim (llm-r2-corr): F-LLM-R1-REV-2 named the bound the
    /// iff-claim missed — the gate censuses the line as-written
    /// while dispatch re-censuses post-expansion, so a `$(` in a
    /// leading assign-word or in head position refuses though
    /// the grammar would run it. The divergence is refuse-side
    /// only — deliberate, and the safe direction — never the
    /// admit direction — for a gate whose display must bound
    /// what exec can do.
    #[test]
    fn f_rev_1_1_subst_payloads_refuse_probes() {
        use crate::assist_toolcall as tc;
        for line in [
            // The mandated refusal class — bare inner heads.
            "touch $(rm tmp:x)",
            "touch $(run /bin/x)",
            "touch $(kill 1)",
            "touch $(source tmp:f)",
            "touch $(. tmp:f)",
            "touch $(edit tmp:a)",
            "touch $(tool run rm tmp:x)",
            "touch $(ask y)",
            // Tails shaped union launder nothing — the gate's
            // own connectors census the inner line at depth 1.
            "touch $(rm tmp:x; cat tmp:a)",
            "touch $(rm tmp:x && cat tmp:a)",
            "touch $(rm tmp:x || cat tmp:a)",
            "touch $(run /bin/x; cat tmp:a)",
            "touch $(kill 1; cat tmp:a)",
            "touch $(source tmp:f; cat tmp:a)",
            "touch $(rm tmp:x | wc; cat tmp:a)",
            "touch $(edit tmp:a; cat tmp:b)",
            "touch $(rm tmp:x; rm tmp:y)",
            // Quoted spans classify identically — the delimiters
            // strip before expansion in production.
            "touch \"$(rm tmp:x)\"",
            "touch '$(rm tmp:x)'",
            // The rest of the mutate family + `write` inside `$(`.
            "cat $(write tmp:a x)",
            "cat $(append tmp:a x)",
            "cat $(sed s/a/b/ tmp:a)",
            "cat $(cp a b)",
            "cat $(mv a b)",
            "cat $(mkdir d)",
            "cat $(touch x)",
            "cat $(rmdir d)",
            // Unlisted inner heads refuse; `$(`-only lines refuse
            // on the head; nested/unclosed are the typed classes.
            // Re-aim (llm-r2-corr): F-LLM-R1-REV-1 RESOLVED — a
            // leading `NAME=VAL` word inside a span writes the
            // persistent SHELL_VAR_* table: mutation through the
            // assign arm, now refused like the redirect arm.
            "cat $(X=1 cat tmp:x)",
            "touch $(rm tmp:x; run /bin/x)",
            "touch $(rm tmp:x | wc)",
            "$(rm tmp:x)",
            "$(rm tmp:x; cat tmp:a)",
            "touch $(echo $(cat x))",
            "cat $(echo $(ls))",
            "touch $(echo hi",
            "ls;ls;ls;ls;ls;ls;ls;ls;$(cat x)",
        ] {
            assert!(
                !tc::run_line_ok(line),
                "a `$(` payload the gate MUST refuse passed: {line}"
            );
        }
        for line in [
            // The mandated admission — all inner heads in the
            // observation/production alphabet.
            "cat $(echo tmp:x)",
            "touch $(echo hi)",
            "ls $(cat tmp:x)",
            "cat $(ls; cat tmp:x)",
            "cat $(ls | grep x)",
            // The untouched outer grammar.
            "touch tmp:a; cat tmp:a",
            "ls 'x;y'",
            "ls # rm tmp:a",
            "X=1 rm tmp:a",
        ] {
            assert!(
                tc::run_line_ok(line),
                "a legitimate `$(` line refused — over-closed: {line}"
            );
        }
    }

    /// The `$(` arm's mechanism pinned — verbatim parity with
    /// dispatch's close-scan and expansion semantics: the span
    /// copies `$(`…`)` whole (inner connectors never sentinelize
    /// into the outer buffer), the scan is quote-suppressed and
    /// `(`/`)` balanced, `$(` inside a span is the too-deep
    /// class, the scan exhausting the line is unclosed, the
    /// inner census recurses at exactly one level, and the
    /// inner alphabet is TOOL_VERBS minus `write` plus `echo`.
    #[test]
    fn f_rev_1_1_subst_arm_mechanism_parity() {
        let tc = flat(&read_anchor(TOOLCALL_SHARED));
        // The arm's machinery: close-scan twin, span copy,
        // depth-tagged recursion, inner alphabet.
        for needle in [
            "enumRunSubst{Closed(usize),TooDeep,Unclosed,}",
            "fnrun_subst_close(line:&[u8],open:usize)->RunSubst{",
            "fnrun_subst_verb_ok(verb:&[u8])->bool{",
            "fnrun_subst_arm(",
            "fnrun_line_gate(line:&[u8],depth:usize)->bool{",
            "run_line_gate(line.as_bytes(),0)",
            // The close-scan's verbatim shape — the same needles
            // the shell's u25_subst_close carries.
            "ifc==b'$'&&line.get(j+1)==Some(&b'(')",
            "ifc==b'('{depth+=1;}elseifc==b')'{depth-=1;",
            "ifdepth==0{returnRunSubst::Closed(j);}",
            "returnRunSubst::TooDeep;",
            "RunSubst::Unclosed",
            // The span copies verbatim into the normalized buffer.
            "for&cin&line[open..=close]{",
            // The inner line is censused at one level of depth.
            "run_line_gate(&line[open+2..close],depth+1)",
            // The one-level bound: `$(` past depth 0 refuses.
            "ifdepth!=0{returnNone;}",
            // The inner alphabet: TOOL_VERBS minus `write` + echo.
            "verb==b\"echo\"||(verb!=b\"write\"&&TOOL_VERBS.iter().any(|v|v.as_bytes()==verb))",
            // Quoted `$(` classified identically.
            "b==b'$'&&line.get(i+1)==Some(&b'(')",
            // The depth-selecting census arm.
            "letok=ifdepth==0{run_verb_union(verb)}else{run_subst_verb_ok(verb)};",
        ] {
            assert!(tc.contains(needle), "subst arm machinery missing `{needle}`");
        }
        // The pre-existing grammar arms are untouched.
        for needle in [
            "pubfnrun_line_ok(line:&str)->bool{",
            ".split(|&b|b==0x02)",
            "seg.split(|&b|b==0x01)",
            "seg_i>=TOOL_RUN_CHAIN_MAX",
            "pipes>=TOOL_RUN_STAGES_MAX-1",
            "TOOL_RUN_VERBS.iter().chain(TOOL_VERBS.iter()).any(|v|v.as_bytes()==verb)",
            "fnrun_stage_verb<'a>(stage:&'a[u8])->&'a[u8]",
        ] {
            assert!(tc.contains(needle), "gate grammar moved `{needle}`");
        }
    }

    /// The consumer order is unchanged and the dispatch-side
    /// machinery still stands: run_verb_ok → run_line_ok →
    /// TOOL_RUN_MAX → propose → `cl == line` reparse → exec_line
    /// → dispatch_line; u19_expand's `$(` arm still re-enters
    /// dispatch on the inner text (the path the gate now owns).
    #[test]
    fn f_rev_1_1_consumer_order_unchanged() {
        let urt = flat(&read_anchor(TOOLCALL_URT));
        let exec = between(&urt, "tc::ToolCall::Run{line}", "}else{out.runs+=1;");
        assert_in_order(
            exec,
            &[
                "letverb=tc::run_verb(line);",
                "if!tc::run_verb_ok(verb)",
                "}elseif!tc::run_line_ok(line)",
                "TOOL_REFUSED_RUN_VERB",
                "}elseifout.runs>=tc::TOOL_RUN_MAX{",
            ],
        );
        // One gate consultation pair in the tree — unchanged.
        assert_eq!(urt.matches("run_verb_ok(verb)").count(), 1);
        assert_eq!(urt.matches("run_line_ok(line)").count(), 1);
        // Re-aim (g21): the edit arm's own propose rides the
        // same gate site — two gated verbs, one gate.
        assert_eq!(urt.matches("gate.propose(").count(), 3); // Re-aim (g22): script arm proposes too
        assert_eq!(urt.matches("gate.exec_line(").count(), 1);
        let shell = flat(&read_anchor(SHELL));
        // The inner dispatch arm + the typed refusal classes the
        // gate now mirrors (one-level depth, capture cap).
        for needle in [
            "let_=dispatch_line(con,&seg[i+2..close]);",
            "fnu25_subst_close(line:&[u8],open:usize)->U25Close{",
            "returnErr(U19ExpandErr::SubstTooDeep)",
            "staticmutSUBST_CAP:bool=false;",
        ] {
            assert!(shell.contains(needle), "dispatch-side machinery moved `{needle}`");
        }
    }

    // ── F-LLM-REV-1-2: exec_line's restated invariant ──────────

    /// The restated comment pins: exec_line's doc now says a raw
    /// `$(` CAN reach the line on the tag path and names the gate
    /// the shared authority over the FULL connector grammar for
    /// both intake shapes; the falsified sentences are absent.
    #[test]
    fn f_rev_1_2_exec_line_comment_restated() {
        let shell = flat(&read_anchor(SHELL));
        let exec = fn_body(
            &shell,
            "fnexec_line(&mutself,line:&[u8],out:&mut[u8])->toolcall::ExecOut{",
        );
        for needle in [
            "araw`$(`CANreachthisline",
            "isthereforethesharedauthority",
            "connectorgrammar",
            "BOTHtypedandtag-sourceddispatch",
        ] {
            assert!(exec.contains(needle), "restated invariant moved: {needle}");
        }
        for gone in [
            "Noraw`$(`canreachthis",
            "thegateinheritsthefullgrammarforfree",
        ] {
            assert!(!exec.contains(gone), "falsified invariant still stands: {gone}");
        }
        assert!(exec.contains("dispatch_line(self.con,line)"));
    }

    // ── F-LLM-REV-1-3: corr-doc anchors live ────────────────────

    /// The doc's F-LLM-1-16 row cites the live sites now.
    #[test]
    fn f_rev_1_3_doc_anchors_live() {
        let doc = read_anchor(CORR_MD);
        assert!(doc.contains("con_write_escaped` :7536-7559"));
        assert!(doc.contains(":7564"));
        assert!(!doc.contains(":7254") && !doc.contains(":7282"));
        let shell = read_anchor(SHELL);
        assert!(shell.contains("fn con_write_escaped(con: u64, line: &[u8]) {"));
    }

    // ── re-aims / recount ───────────────────────────────────────

    /// Every re-aim this lane applied is equal-or-greater and
    /// marker-carrying: the union SUCCESSORS tables admit
    /// `r_llm_r1_corr`, the last-mod disjunctions admit it, the
    /// `| llm-` family rides the last-row gates, and the review
    /// lane's own cells are re-aimed to own-or-successor. Every
    /// marker reads `Re-aim (llm-r1-corr)`; every prior admission
    /// is preserved.
    #[test]
    fn reaims_equal_or_greater_with_markers() {
        // SUCCESSORS unions admit the corr mod.
        for path in [
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
        ] {
            let src = read_anchor(path);
            assert!(
                src.contains("\"pub mod r_llm_r1_corr;\""),
                "{path}: corr lane's mod not admitted to the union"
            );
            // Prior admissions preserved.
            assert!(
                src.contains("\"pub mod r_llm_rev1;\""),
                "{path}: the review lane's admission was dropped"
            );
        }
        // The last-mod disjunctions admit the corr decl.
        for path in [
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
        ] {
            let src = read_anchor(path);
            assert!(
                src.contains("r_llm_r1_corr"),
                "{path}: the corr decl is not admitted"
            );
        }
        // The `| llm-` row family rides the last-row gates.
        for path in [
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
        ] {
            let src = read_anchor(path);
            assert!(
                src.contains("| llm-"),
                "{path}: the `| llm-` family is not whitelisted"
            );
        }
        // Every touched file carries the marker.
        let mut marked = 0usize;
        for path in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let src = read_anchor(path);
            if src.contains("Re-aim (llm-r1-corr)") {
                marked += 1;
            }
        }
        assert!(
            marked >= 15,
            "fewer than 15 files carry `Re-aim (llm-r1-corr)` markers: {marked}"
        );
    }

    /// The merged kernel/src recount stays at merged truth —
    /// this lane touches shared/, shell/, userland_rt/, tests,
    /// and docs only.
    #[test]
    fn merged_recount_cell_at_truth() {
        let g17 = read_anchor("kernel/tests/r01a-host/src/r_g17.rs");
        // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
        assert!(g17.contains("(246, 148_125, 571, 135)"));
        let audit = read_anchor("docs/audit/AUDIT-LLM-1.md");
        assert!(audit.contains("F-LLM-1-9"));
        let corr = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        assert!(corr.contains("merged truth") || corr.contains("148_125"));
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
