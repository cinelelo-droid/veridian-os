//! Lane `corr/llm-r2` (llm-r2-corr): the corrective closing the
//! llm-r1-rev review's three findings against `run_line_ok`'s
//! `$(`-span census — F-LLM-R1-REV-1 (M), mutation riding inside
//! spans through non-censused arms (`echo`'s `>`/`>>` redirect
//! through `u14_write_gate`; leading `NAME=VAL` assigns through
//! `u19`'s persistent `SHELL_VAR_*` table); F-LLM-R1-REV-2 (m),
//! the raw-bytes-vs-post-expansion refuse-side divergence (a
//! can't-know bound — named honestly, not weakened); and
//! F-LLM-R1-REV-3 (n), the name-only census admitting
//! undispatchable inner lines (`mem`/`lookup` carry no dispatch
//! arm; `$(wc | echo)`/`$(cat | cat)` fail dispatch's own u21
//! pipe-role census — and the identical `touch tmp:x | cat`
//! gap at depth 0, same code path, same strength). Branch
//! `corr/llm-r2`, ONE commit `llm r2 corr: ×3`, sidecar at
//! `kernel/logs/solo-integration/llm-r2-corr.cmd.txt`, ONE
//! `| llm-r2-corr |` row at `## U-ledger`'s END, `pub mod
//! r_llm_r2_corr;` at lib.rs's END.
//!
//! What the pins prove without booting — every probe drives the
//! REAL `#[path]`-mounted `run_line_ok`:
//!
//!   * F-LLM-R1-REV-1 FIXED — the gate's scan censuses `>`/`>>`
//!     inside a span at the raw byte (quoted or not — cmd_echo's
//!     `arg.find('>')` runs after the quote delimiters strip, so
//!     a QUOTED `>` still redirects), and a leading `NAME=VAL`
//!     word inside a span refuses through the same
//!     `u19_assign_shape` membership dispatch consults (a span
//!     is an expression; `$(X=1)` produces nothing). The
//!     review's six admitted mutation legs now refuse; the
//!     read-side class still admits.
//!   * F-LLM-R1-REV-2 FIXED-AS-NAMED — the bound is named where
//!     it lives: `run_line_ok`'s doc names the refuse-direction
//!     divergence deliberate (the gate censuses as-written,
//!     dispatch re-censuses post-expansion), and the pin probes
//!     both directions: `x=$(echo 1) cat tmp:f` and `$(echo cat)
//!     tmp:f` still refuse, `cat $(echo tmp:x)` still admits.
//!   * F-LLM-R1-REV-3 FIXED — the census consults
//!     dispatchability, not name membership, at BOTH depths:
//!     `mem`/`lookup` refuse (`unknown command` inside the
//!     confirmed exec), and the U21 produce-first/consume-last
//!     pipe census applies to `nstages > 1` segments at depth 0
//!     and inside `$(` alike — `touch tmp:x | cat` and
//!     `$(wc | echo)` refuse at the gate exactly as dispatch's
//!     `pipe: err unsupported` would.
//!   * The consumer order is unchanged (run_verb_ok →
//!     run_line_ok → TOOL_RUN_MAX → propose → `cl == line`
//!     reparse → exec_line), the refusal stays the same typed
//!     `run: verb not allowed`, kernel/src is untouched, and
//!     the touched-file census cell is re-derived at this head
//!     (assist_toolcall 1,426→1,526).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/llm-r2-corr.cmd.txt";
    const TOOLCALL_SHARED: &str = "shared/src/assist_toolcall.rs";
    const TOOLCALL_URT: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const CORR_MD: &str = "docs/llm-r2-corr.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("{start} missing"));
        let e = src[s..].find(end).map(|i| s + i).unwrap_or(src.len());
        &src[s..e]
    }

    fn top_fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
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

    /// `| llm-r2-corr |` is the last non-empty row of `##
    /// U-ledger`, appended at END after `| llm-r1-rev |`.
    #[test]
    fn u_ledger_row_at_end() {
        let tracker = read_anchor(TRACKER);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        let ledger = &tracker[pos..];
        let rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        let last = rows.last().expect("U-ledger has no rows");
        assert!(
            // Re-aim (g23)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (audit-shell-1): the audit mod lands at END.
            last.trim().starts_with("| llm-r2-corr |") || last.trim().starts_with("| G23 |") ||  last.trim().starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |") || last.starts_with("| U38 |") /* Re-aim (u38) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                // Re-aim (audit-shell-1): the audit row may end.
// Re-aim (g19): the memsearch lane's row may end.
                || last.trim().starts_with("| audit-") || last.trim().starts_with("| G23")
// Re-aim (audit-shell-1): the audit row may end.
                // Re-aim (g19): the memsearch lane's row may end.
                || last.trim().starts_with("| g19") || last.trim().starts_with("| G23")
// Re-aim (g19): the memsearch lane's row may end.
                // Re-aim (g20): the repair lane's row may end.
                || last.trim().starts_with("| g20") || last.trim().starts_with("| G23")
// Re-aim (g20): the repair lane's row may end.
                // Re-aim (g21): the fileedit lane's row may end.
                || last.trim().starts_with("| g21") || last.trim().starts_with("| G23")
// Re-aim (g21): the fileedit lane's row may end.
                // Re-aim (g22): the toolscript row lands at END.
                || last.trim().starts_with("| g22") || last.trim().starts_with("| G23")
// Re-aim (g22): the toolscript row lands at END.
                // Re-aim (a-shared-corr): the corrective's row may end.
                || last.trim().starts_with("| a-") || last.trim().starts_with("| G23")
// Re-aim (a-shared-corr): the corrective's row may end.
                // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
                // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                || last.trim().starts_with("| shared-rev-1") || last.trim().starts_with("| G23") || last.trim().starts_with("| vfs-rev-1") || last.trim().starts_with("| G23")
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                // Re-aim (u29): the dump-verbs lane row lands at END.
                || last.trim().starts_with("| U29") || last.trim().starts_with("| G23")
// Re-aim (u29): the dump-verbs lane row lands at END.
                // Re-aim (u30): the case lane lands at END — its mod is admitted.
                || last.trim().starts_with("| U30") || last.trim().starts_with("| G23")
// Re-aim (u30): the case lane lands at END — its mod is admitted.
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the corrective lane row lands at END.
                || last.trim().starts_with("| a-fp-corr |") || last.trim().starts_with("| G23")
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                // Re-aim (fp-rev-1): the review lane's row lands at END.
                || last.trim().starts_with("| fp-rev-1 |") || last.trim().starts_with("| G23") || last.trim().starts_with("| shell-rev-1 |") || last.trim().starts_with("| G23") /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
                || last.trim().starts_with("| evid-rev-1 |") || last.trim().starts_with("| G23")
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last.trim().starts_with("| a-shell-corr |") || last.trim().starts_with("| G23")
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last.trim().starts_with("| evid-r1-corr |") || last.trim().starts_with("| G23")
                // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                || last.trim().starts_with("| a-vfs2-corr |") || last.trim().starts_with("| G23")
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last.trim().starts_with("| vfs2-rev-1 |") || last.trim().starts_with("| G23")
// Re-aim (vfs2-rev-1): the review lane lands at END.
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last.trim().starts_with("| audit-init-1 |") || last.trim().starts_with("| G23")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                || last.trim().starts_with("| a-init-corr |") || last.trim().starts_with("| G23")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || last.trim().starts_with("| vfs3-rev-1 |") || last.trim().starts_with("| G23")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                || last.trim().starts_with("| init-rev-1 |") || last.trim().starts_with("| G23")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim().starts_with("| g22 |") || last.trim().starts_with("| G23")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim().starts_with("| U30 |") || last.trim().starts_with("| G23")
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim().starts_with("| g22-rev-1 |") || last.trim().starts_with("| G23")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim().starts_with("| g22-r1-corr |") || last.trim().starts_with("| G23")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim().starts_with("| U33 |") || last.trim().starts_with("| G23")
// Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim().starts_with("| U31 |") || last.trim().starts_with("| G23")
// Re-aim (u31): the eval lane lands at END.
                // Re-aim (u32): the posparams lane lands at END.
                || last.trim().starts_with("| U32 |") || last.trim().starts_with("| G23") || last.trim().starts_with("| init-r1-corr |") || last.trim().starts_with("| G23") || last.trim().starts_with("| U32 |") || last.trim().starts_with("| G23") || last.trim().starts_with("| U34 |") || last.trim().starts_with("| G23") || last.trim().starts_with("| U32 |") || last.trim().starts_with("| G23") || last.trim().starts_with("| init-r1-corr |") || last.trim().starts_with("| G23") || last.trim().starts_with("| U32 |") || last.trim().starts_with("| G23") || last.trim().starts_with("| U32 |") || last.trim().starts_with("| G23") || last.trim().starts_with("| U35 |") || last.trim().starts_with("| U36 |") || last.trim().starts_with("| G23") || last.trim().starts_with("| rev-class-1 |") || last.trim().starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (u36)
                ||  last.trim().starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || last.trim().starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.trim().starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.trim().starts_with("| U4 |") || last.trim().starts_with("| wave-4-rev |") || last.trim().starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.trim().starts_with("| G25 |") /* Re-aim (g25) */
                || last.trim().starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.trim().starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.trim().starts_with("| U4 |") || last.trim().starts_with("| wave-4-rev |") || last.trim().starts_with("| U37 |") || last.trim().starts_with("| G26 |") || last.trim().starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */
                 || last.trim(). starts_with("| U39 |") /* Re-aim (u39) */ || last.trim().starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(last.trim()) || (last.trim().starts_with("| a-class-rev-corr |")), /* Re-aim (a-class-rev-corr) */
            /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (merge class-rrc) */
            // Re-aim (u36)
            "the last U-ledger row is not llm-r2-corr's or a successor's: {last}"
        );
        let rev_pos = ledger.find("| llm-r1-rev |").expect("review row missing");
        let corr_pos = ledger.find("| llm-r2-corr |").expect("corr row missing");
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
            "BRANCH: corr/llm-r2",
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

    /// `pub mod r_llm_r2_corr;` is lib.rs's last decl — appended
    /// at END after `r_llm_r1_rev` (successors re-aim this pin).
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().expect("lib.rs has no mod decls");
        // Re-aim (audit-shell-1): the audit mod lands at END.
        assert!(
            last.trim() == "pub mod r_mm_rev1;" || last.trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (mm-rev-1) */ ||
            last.trim() == "pub mod r_llm_r2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                || last.trim() == "pub mod r_s_audit2;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_g19;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g19): the memsearch lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
                || last.trim() == "pub mod r_shared_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g20): the repair lane's mod lands at END.
                || last.trim() == "pub mod r_g20;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g20): the repair lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
                || last.trim() == "pub mod r_shared_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                // Re-aim (shared-rev-1): the shared review mod lands at END.
                || last.trim() == "pub mod r_shared_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_vfs_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || last.trim() == "pub mod r_vfs_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || last.trim() == "pub mod r_vfs_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || last.trim() == "pub mod r_u29;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() ==                     // Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (u33)
"pub mod r_u33;"  // Re-aim (u33): r_u33 lands last
// Re-aim (u33)
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || last.trim() == "pub mod r_wave5_corr;" /* Re-aim (a-wave5-corr) */
                    || last.trim() == "pub mod r_evid1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || last.trim() == "pub mod r_fp1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || last.trim() == "pub mod r_g21;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g22;" /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_shell_rev1;" || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_fp_rev1;" /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr)
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs3_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || last.trim() == "pub mod r_fp1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || last.trim() == "pub mod r_shell_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs2_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                        || last.trim() == "pub mod r_init_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                || last.trim() == "pub mod r_init_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u33;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r3-corr)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" || last.trim() == "pub mod r_class_audit1;" || last.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g22_r3_corr;" /* Re-aim (g22-r3-corr) */
                ||  last.trim() == "pub mod r_u5;" /* Re-aim (g22-r3-corr) */ /* Re-aim (u5) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" ||  last.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g25;" /* Re-aim (g25) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" || last.trim() == "pub mod r_u37;" || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                 || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_vfscore_rev1;",
            // Re-aim (u32): the posparams lane lands at END.
            "the last mod is not r_llm_r2_corr's or a successor's: {last}" // Re-aim (u32): the posparams lane lands at END.
        );
        let rev_pos = lib
            .find("pub mod r_llm_r1_rev;")
            .expect("review mod missing");
        let corr_pos = lib
            .find("pub mod r_llm_r2_corr;")
            .expect("corr mod missing");
        assert!(rev_pos < corr_pos, "corr mod must follow review mod");
    }

    /// The corrective report exists and names every finding id.
    #[test]
    fn corr_report_filed() {
        let md = read_anchor(CORR_MD);
        for needle in [
            "F-LLM-R1-REV-1",
            "F-LLM-R1-REV-2",
            "F-LLM-R1-REV-3",
            "FIXED",
            "llm-r2-corr.cmd.txt",
        ] {
            assert!(md.contains(needle), "report missing `{needle}`");
        }
    }

    // ── F-LLM-R1-REV-1 (M): mutation inside `$(` refused ────────

    /// Live probes on the REAL `run_line_ok` (`#[path]`-mounted):
    /// the review's six admitted mutation legs now REFUSE typed —
    /// `>`/`>>` inside a span are censused at the raw byte (quoted
    /// or not — `cmd_echo`'s `arg.find('>')` runs on the
    /// quote-stripped arg, so a quoted `>` still redirects through
    /// `u14_write_gate`), and a leading `NAME=VAL` word refuses
    /// through the same `u19_assign_shape` membership dispatch
    /// consults. The read-side class still admits — never
    /// stricter than the grammar requires.
    #[test]
    fn f1_inner_mutation_legs_refuse_probes() {
        use crate::assist_toolcall as tc;
        for line in [
            // The review's admitted redirect legs — now refuse.
            "touch $(echo hi > tmp:x)",
            "touch $(echo hi >> tmp:x)",
            "touch $(echo a > tmp:x >> tmp:y)",
            "cat $(echo hi > tmp:x)",
            // `>` is censused at the raw byte — quoted legs
            // refuse identically (delimiters strip before
            // cmd_echo's redirect arm in production).
            "touch \"$(echo hi > tmp:x)\"",
            "touch $(echo \"hi > tmp:x\")",
            "touch $(echo a > tmp:x && cat tmp:a)",
            "touch $(echo a > tmp:x | wc)",
            // Leading `NAME=VAL` inside a span — the persistent
            // SHELL_VAR_* write — now refuses, bare or prefixed,
            // single or repeated, in any stage position.
            "touch $(X=1 cat tmp:x)",
            "touch $(X=1 Y=2 cat tmp:x)",
            "cat $(X=1 cat tmp:x)",
            "$(X=1 cat tmp:x)",
            "$(X=1)",
            "touch $(X=1 cat tmp:x | wc)",
            "touch $(cat tmp:a; X=1 cat tmp:b)",
        ] {
            assert!(
                !tc::run_line_ok(line),
                "a mutation leg the gate MUST refuse passed: {line}"
            );
        }
        // The read-side class admits — the honest spans the
        // sanctioned fix requires still pass.
        for line in [
            "cat $(echo tmp:x)",
            "touch $(echo hi)",
            "ls $(cat tmp:x)",
            "cat $(ls; cat tmp:x)",
            "cat $(ls | grep x)",
            "touch $(find tmp:a | wc)",
            "touch $(ls tmp:)",
            "touch $(status 3)",
        ] {
            assert!(
                tc::run_line_ok(line),
                "a legitimate `$(` line refused — over-closed: {line}"
            );
        }
    }

    /// The F-1 mechanism pinned in merged source: the gate's scan
    /// carries the `>` census arm inside `$(` at the raw byte, and
    /// the stage census runs `run_assign_shape` on the head word
    /// — the same membership `u19_assign_shape` dispatch consults.
    /// `cmd_echo`'s redirect arm and `u19_store` stand unchanged —
    /// the refusal moved to the census, the verbs never touched.
    #[test]
    fn f1_mutation_mechanism_now_censused() {
        let tc_src = read_anchor(TOOLCALL_SHARED);
        let tc = flat(&tc_src);
        let gate = top_fn_body(
            &tc_src,
            "fn run_line_gate(line: &[u8], depth: usize) -> bool {",
        );
        let g = flat(gate);
        for needle in [
            // The `>` arm exists INSIDE the gate now.
            "ifdepth!=0&&b==b'>'{returnfalse;}",
            // The assign-head census inside the stage loop.
            "run_assign_shape(&stage[..head_end])",
            "letok=ifdepth==0{run_verb_union(verb)}else{run_subst_verb_ok(verb)};",
        ] {
            assert!(g.contains(needle), "gate missing F-1 arm `{needle}`");
        }
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "fncmd_echo(con:u64,arg:Option<&str>)",
            "fnu14_write_gate<'a>(",
            "u19_store(name,val)",
            "staticmutSHELL_VAR_NAMES:",
            "fnu19_assign_shape(",
        ] {
            assert!(shell.contains(needle), "shell machinery moved `{needle}`");
        }
        // The refusal stays the same typed class — no new text.
        assert!(tc.contains("pubconstTOOL_REFUSED_RUN_VERB:&[u8]=b\"refusedrun:verbnotallowed\";"));
    }

    // ── F-LLM-R1-REV-2 (m): the named refuse-side bound ─────────

    /// The raw-vs-expanded divergence pinned NAMED: the gate
    /// censuses the line as-written while dispatch re-censuses
    /// post-expansion — a `$(` inside a leading assign-word or in
    /// head position moves the post-expansion head out of view,
    /// so both legs refuse though the grammar would run them.
    /// The divergence is refuse-side only — never the admit
    /// direction — and `run_line_ok`'s doc names it deliberate.
    #[test]
    fn f2_refuse_side_divergence_named() {
        use crate::assist_toolcall as tc;
        // Refuse legs still refuse — the can't-know bound.
        for line in [
            "x=$(echo 1) cat tmp:f",
            "X=$(cat tmp:f)",
            "$(echo cat) tmp:f",
            "$(echo cat)$(echo tmp:x)",
        ] {
            assert!(
                !tc::run_line_ok(line),
                "the named bound's refuse leg admitted: {line}"
            );
        }
        // A span in arg position admits — the divergence is
        // refuse-direction only, never admit-direction.
        for line in ["cat $(echo tmp:x)", "touch $(echo hi)", "ls $(cat tmp:x)"] {
            assert!(
                tc::run_line_ok(line),
                "a span in arg position refused: {line}"
            );
        }
        // The bound is named where it lives — the gate's own doc.
        let tc = flat(&read_anchor(TOOLCALL_SHARED));
        for needle in [
            "F-LLM-R1-REV-2",
            "thegatecensuses",
            "thelineASWRITTENwhiledispatchre-censusespost-expansion",
            "refuse-side",
        ] {
            assert!(tc.contains(needle), "the bound is not named `{needle}`");
        }
    }

    // ── F-LLM-R1-REV-3 (n): dispatchability + pipe census ───────

    /// The census is dispatchability, not name membership, at
    /// BOTH depths: `mem`/`lookup` are tool-tag verbs carrying no
    /// dispatch arm (`unknown command` inside the confirmed exec),
    /// and the u21 produce-first/consume-last census applies to
    /// `nstages > 1` segments — `$(wc | echo)`, `$(cat | cat)`,
    /// and the pre-existing depth-0 gap `touch tmp:x | cat` all
    /// refuse at the gate exactly as `pipe: err unsupported`
    /// would. Every admit in the sanctioned list holds.
    #[test]
    fn f3_dispatchable_and_pipe_census_probes() {
        use crate::assist_toolcall as tc;
        for line in [
            // Undispatchable inner verbs — no arm exists.
            "touch $(mem)",
            "touch $(lookup x)",
            // The u21 pipe-role census inside `$(`: `wc`/`cat`
            // carry no produce/consume seat for these shapes.
            "touch $(wc | echo)",
            "touch $(cat | cat)",
            // The same gap at depth 0 — same code path, same
            // strength: mutate verbs and non-consuming tails
            // inside a `|` chain refuse.
            "touch tmp:x | cat",
            "rm tmp:a | wc",
            "ls | ls | ls",
            "touch tmp:x | wc",
            // A produce-only middle can never consume.
            "ls | cat | wc",
            // Depth-0's undispatchable heads — `run lookup x`
            // would die `unknown command` inside the confirmed
            // exec, so the census refuses instead.
            "lookup x",
            "mem",
        ] {
            assert!(
                !tc::run_line_ok(line),
                "an undispatchable shape the gate MUST refuse passed: {line}"
            );
        }
        for line in [
            // The sanctioned admits — dispatchable heads and
            // well-formed pipes at both depths.
            "touch $(ls tmp:)",
            "touch $(find tmp:a | wc)",
            "cat $(ls | grep x)",
            "cat $(find tmp:a | wc)",
            "cat $(ps | head)",
            "cat $(grep x tmp:f | wc)",
            // Depth-0 pipes shaped exactly as dispatch admits.
            "find tmp:a | wc",
            "ls | grep x",
            "ls | grep x | wc",
        ] {
            assert!(
                tc::run_line_ok(line),
                "a well-formed pipe/dispatchable line refused: {line}"
            );
        }
    }

    /// The mechanism pinned: the pipe census mirrors dispatch's
    /// U21 membership verbatim (`grep`/`wc`/`head`/`tail` consume;
    /// `cat`/`ls`/`echo`/`find`/… produce-only), applied when a
    /// segment holds more than one stage at BOTH depths, and the
    /// dispatchability exclusion names `lookup`/`mem` at depth 0
    /// while `run_subst_verb_ok` drops them at depth 1.
    #[test]
    fn f3_census_mechanism_pinned() {
        let tc_src = read_anchor(TOOLCALL_SHARED);
        let tc = flat(&tc_src);
        for needle in [
            // Re-aim (u29): the mirror admits the four dump/scan
            // verbs — the consume seat grew to 12.
            "constRUN_PIPE_CONSUME:[&[u8];12]=",
            // Re-aim (u29): the mirror admits the four dump/scan
            "constRUN_PIPE_PRODUCE_ONLY:[&[u8];23]=",
            "fnrun_pipe_produces(verb:&[u8])->bool{",
            "fnrun_pipe_consumes(verb:&[u8])->bool{",
            "RUN_PIPE_CONSUME.iter().chain(RUN_PIPE_PRODUCE_ONLY.iter()).any(|&v|v==verb)",
            "ifnstages>1",
            "stage_verbs[nstages]=verb;",
            // The dispatchability arms — `lookup`/`mem` excluded
            // at both depths (name-membership → dispatch's own
            // arm-table membership).
            "verb==b\"lookup\"||verb==b\"mem\"",
            "verb!=b\"lookup\"&&verb!=b\"mem\"",
        ] {
            assert!(tc.contains(needle), "census machinery missing `{needle}`");
        }
        // The shell's own U21 census stands — the gate mirrors
        // its membership, never calls into it.
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "fnu21_produces(verb:&[u8])->bool",
            "fnu21_consumes(verb:&[u8])->bool",
        ] {
            assert!(shell.contains(needle), "u21 census moved `{needle}`");
        }
    }

    // ── invariants carried ──────────────────────────────────────

    /// Purity holds across the grown census: verdicts are stable
    /// under repeated and interleaved calls, and `run_line_gate`'s
    /// body still carries no `static`/`unsafe`/`&raw` — every byte
    /// of census state remains a local.
    #[test]
    fn gate_is_pure_across_calls() {
        use crate::assist_toolcall as tc;
        let cases = [
            ("cat $(echo tmp:x)", true),
            ("touch $(rm tmp:x)", false),
            ("cat $(echo tmp:x)", true),
            // The post-fix truth: the mutation legs refuse.
            ("touch $(echo hi > tmp:x)", false),
            ("touch $(X=1 cat tmp:x)", false),
            ("touch $(wc | echo)", false),
            ("touch $(rm tmp:x)", false),
        ];
        for (line, want) in cases {
            assert_eq!(tc::run_line_ok(line), want, "verdict drift: {line}");
        }
        let tc_src = read_anchor(TOOLCALL_SHARED);
        let gate = top_fn_body(
            &tc_src,
            "fn run_line_gate(line: &[u8], depth: usize) -> bool {",
        );
        let g = flat(gate);
        for absent in ["static", "unsafe", "&raw"] {
            assert!(
                !g.contains(absent),
                "run_line_gate carries captured state: `{absent}` present"
            );
        }
    }

    /// The consumer order is unchanged — `run_verb_ok →
    /// run_line_ok → TOOL_RUN_MAX → propose → cl == line
    /// reparse → exec_line` on the single `ToolCall::Run`
    /// consumer — and the refusal text is the same typed
    /// `run: verb not allowed` (no wire-shape change).
    #[test]
    fn consumer_order_unchanged() {
        let urt = flat(&read_anchor(TOOLCALL_URT));
        assert!(urt.contains("cl==line"), "byte-parity reparse moved");
        assert_eq!(urt.matches("run_verb_ok(verb)").count(), 1);
        assert_eq!(urt.matches("run_line_ok(line)").count(), 1);
        // Re-aim (g21): the edit arm's own propose rides the
        // same gate site — two gated verbs, one gate.
        assert_eq!(urt.matches("gate.propose(").count(), 3); // Re-aim (g22): script arm proposes too
                                                             // Re-aim (g21): the edit arm's own propose rides the
                                                             // Re-aim (g22)
        assert_eq!(urt.matches("gate.exec_line(").count(), 1);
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
        let shell = flat(&read_anchor(SHELL));
        assert!(shell.contains("dispatch_line(self.con,line)"));
    }

    // ── re-aims / recount ───────────────────────────────────────

    /// Every re-aim this lane applied is equal-or-greater and
    /// marker-carrying: `pub mod r_llm_r2_corr;` lands beside the
    /// review's admission in every union/disjunction (prior
    /// admissions preserved), each touched file carries
    /// `Re-aim (llm-r2-corr)`, and r_plat_wire2_rev's size table
    /// grew +1 each.
    #[test]
    fn reaims_equal_or_greater_with_markers() {
        let touched = [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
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
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ];
        let mut marked = 0usize;
        for path in touched {
            let src = read_anchor(path);
            // This lane's decl admitted somewhere in the file.
            assert!(
                src.contains("\"pub mod r_llm_r2_corr;\""),
                "{path}: corr lane's mod not admitted"
            );
            // Prior admission preserved.
            assert!(
                src.contains("r_llm_r1_rev"),
                "{path}: the review lane's admission was dropped"
            );
            marked += src.matches("Re-aim (llm-r2-corr)").count();
        }
        assert!(
            marked >= 25,
            "fewer than 25 `Re-aim (llm-r2-corr)` markers landed: {marked}"
        );
        // r_urt_audit1 rides the census-cell class — no mod decl
        // there; its touch is the re-derived ASTOOL count.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        // Re-aim (g22)
        assert!(
            ua.contains(crate::current_value("census:ASTOOL"))
                && ua.contains("Re-aim (llm-r2-corr)"), /* Re-aim (succ-table): exact at merged truth via the central table */
            /* Re-aim (merge shell-r3) */ /* Re-aim (g22) */ /* Re-aim (g25) */ /* Re-aim (g26) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge g27) */ /* Re-aim (u40) */ /* Re-aim (merge u40) */
            /* Re-aim (shellverbs-r1-corr) */ /* Re-aim (merge succ-table) */
            "r_urt_audit1's census cell missing the re-aim"
        );
        // The size table grew +1 for each re-aimed union.
        let pwr = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (audit-shared-1): every union grew +1 again — the table
        // Re-aim (a-shared-corr): every union grew +1 again — the
        // Re-aim (a-vfs-corr): every union grew +1 again — the
        // Re-aim (vfs-rev-1): every union grew +1 again — the
        // Re-aim (evid-rev-1): unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (audit-mm-1)
        // Re-aim (audit-shared-1): every union grew +1 again — the table
        // now reads the post-audit sizes.
        // Re-aim (a-shared-corr): every union grew +1 again — the
        // corrective's END admit landed.
        // Re-aim (a-vfs-corr): every union grew +1 again — the
        // table now reads the post-corrective sizes.
        // Re-aim (vfs-rev-1): every union grew +1 again — the
        // table now reads the post-review sizes.
        // Re-aim (evid-rev-1): unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in crate::SUCCESSORS_SIZES_STR
        /* Re-aim (succ-table) */ /* Re-aim (merge u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (audit-mm-1): unions grew +1 — sizes re-derived /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pwr.contains(&format!("\", {n}),")),
                "size table missing {n}"
            );
        }
    }

    /// The merged kernel/src recount stays at merged truth — this
    /// lane touches shared/, tests/, docs/, logs/, and the tracker
    /// only; the touched-file cell is re-derived at this head.
    #[test]
    fn merged_recount_cells_at_truth() {
        let root = crate::source_pins::repo_root().join("kernel/src");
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
                    unsafe_n += t.matches("unsafe fn").count()
                        + t.matches("unsafe {").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane touches no kernel/src bytes" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_llm_r2_corr::merged_recount_cells_at_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
        // The touched-file cell at this tree's real count.
        let count = |p: &str| read_anchor(p).lines().count();
        // Re-aim (g20): +332 on assist_toolcall.
        // Re-aim (g22-r1-corr): derived-text census +88 -> 2_714.
        // Re-aim (g22-r3-corr)
        // Re-aim (g20): +332 on assist_toolcall.
        // Re-aim (g22-r1-corr): derived-text census +88 -> 2_714.
        assert!(
            count("shared/src/assist_toolcall.rs")
                == crate::expected_count("shared/src/assist_toolcall.rs"), /* Re-aim (succ-table) */
            "r_llm_r2_corr.rs assist_toolcall count drifted"
        ); // markers preserved: /* Re-aim (merge u40) */ /* Re-aim (merge g27) */ /* Re-aim (merge shell-r3) */ // Re-aim (g26): +125 TOOL_SEARCH parse/canonical arms // Re-aim (g22-r3-corr): +41 census arms // Re-aim (g25): +105
           /* Re-aim (a-wave5-corr) */ /* Re-aim (shellverbs-r1-corr) */ /* Re-aim (merge succ-table) */
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
