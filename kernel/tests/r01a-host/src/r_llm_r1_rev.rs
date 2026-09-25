//! Lane `rev/llm-r1` (llm-r1-rev): adversarial + fidelity review
//! of the merged `corr/llm-r1` corrective (`40415ac6`) — the
//! `run_line_ok` `$(` arm. REVIEW, not correction — kernel/src,
//! shared/, shell/, userland_rt/ untouched. Branch `rev/llm-r1`,
//! ONE commit `rev llm-r1: ×3`, sidecar at
//! `kernel/logs/solo-integration/llm-r1-rev.cmd.txt`, ONE
//! `| llm-r1-rev |` row at `## U-ledger`'s END, `pub mod
//! r_llm_r1_rev;` at lib.rs's END. Verdict REVISE —
//! 0c/1M/1m/1n — filed in `docs/llm-r1-rev.md`.
//!
//! What the pins prove without booting:
//!
//!   * VERIFIED — `run_subst_close` is `u25_subst_close` verbatim
//!     (pinned byte-for-byte modulo the enum name), the span
//!     copies `$(`…`)` whole so inner `;`/`&&`/`||`/`|`
//!     interiors never mint outer connectors, the inner line is
//!     censused recursively at exactly one level (`depth != 0`
//!     → `None`, matching dispatch's `SubstTooDeep`), nested and
//!     unclosed spans refuse, quoted `$(` classifies
//!     identically, the gate is pure (no captured state), the
//!     consumer order `run_verb_ok → run_line_ok → TOOL_RUN_MAX
//!     → propose → cl == line reparse → exec_line` is
//!     unchanged, `cl == line` reparse is byte-parity, and the
//!     consent display writes every byte (`\xNN` for
//!     non-printables — the inner verb cannot hide).
//!   * F-LLM-R1-REV-1 (M) — the inner census's "no mutation
//!     rides inside a span" invariant is falsified: `echo`'s
//!     `>`/`>>` arm writes files through `u14_write_gate`
//!     (`touch $(echo hi > tmp:x)` and `>> tmp:x` are ADMITTED
//!     live), and leading `NAME=VAL` assigns inside the span
//!     write the persistent `SHELL_VAR_*` table
//!     (`u19_store`) — `touch $(X=1 cat tmp:x)` is ADMITTED
//!     (the corr's own probe table pinned this admission
//!     without naming it a mutation). The named mutate heads
//!     still refuse — the hole is `echo` + assigns, both
//!     consent-visible but effect-unbound.
//!   * F-LLM-R1-REV-2 (m) — the "admits iff the grammar
//!     admits" invariant is falsified refuse-direction: the
//!     gate censuses raw bytes while dispatch censuses
//!     post-expansion text — `x=$(echo 1) cat tmp:f` refuses
//!     (gate verb `1)`; the grammar runs `x=1` + `cat`), and
//!     head-position spans `$(echo cat) tmp:f` refuse (a
//!     substituted head is uncensusable — honest bound).
//!     Safe direction, but the bidirectional claim is false.
//!   * F-LLM-R1-REV-3 (n) — the census is name-membership
//!     only, at both depths: `$(mem …)`/`$(lookup …)` admit
//!     though no dispatch arm exists (`unknown command`
//!     inside the capture), `$(wc | echo)`/`$(cat | cat)`
//!     admit though the inner line fails the u21 pipe-role
//!     census (`pipe unsupported`), and the same name-only
//!     gap is pre-existing at depth 0 (`touch tmp:x | cat`
//!     admits, dies typed). All die inside the grammar — no
//!     effect escapes.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/llm-r1-rev.cmd.txt";
    const TOOLCALL_SHARED: &str = "shared/src/assist_toolcall.rs";
    const TOOLCALL_URT: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const REV_MD: &str = "docs/llm-r1-rev.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Top-level `fn` body slice — from `sig` to the next
    /// top-level item (`\nfn ` / `\n///` / `\n#[`).
    fn top_fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let mut end = tail.len();
        for mark in ["\nfn ", "\n///", "\n#[", "\nstatic"] {
            if let Some(i) = tail[1..].find(mark) {
                end = end.min(1 + i);
            }
        }
        &tail[..end]
    }

    // ── lane artifacts ──────────────────────────────────────────

    /// `| llm-r1-rev |` is the last non-empty row of `##
    /// U-ledger`, appended at END after `| llm-r1-corr |`.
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
        // Re-aim (llm-r2-corr): the corrective's `| llm-` row may
        // land at END — the `| llm-` prefix already whitelists it.
        assert!(
            last.starts_with("| llm-r1-rev |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |")  /* Re-aim (g24) */  // Re-aim (g22-r2-corr) /* Re-aim (g24) */
                // Re-aim (u28): the history lane's `| U` row may end.
                || last.starts_with("| U") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (llm-r2-corr): the corrective's row may end.
                || last.starts_with("| llm-r2-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (audit-shell-1): the audit row may end.
                || last.starts_with("| audit-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (g19): the memsearch lane's row may end.
                || last.starts_with("| g19") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (g20): the repair lane's row may end.
                || last.starts_with("| g20") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (g21): the fileedit lane's row may end.
                || last.starts_with("| g21") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (g22): the toolscript row lands at END.
                || last.starts_with("| g22") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (a-shared-corr): the corrective's row may end.
                || last.starts_with("| a-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
                // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                || last.starts_with("| shared-rev-1") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| vfs-rev-1") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the corrective lane row lands at END.
                || last.starts_with("| a-fp-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (fp-rev-1): the review lane's row lands at END.
                || last.starts_with("| fp-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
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
            "the last U-ledger row is not llm-r1-rev's or a successor's: {last}"
        );
        let corr_pos = ledger
            .find("| llm-r1-corr |")
            .expect("corr row missing");
        let rev_pos = ledger
            .find("| llm-r1-rev |")
            .expect("review row missing");
        assert!(corr_pos < rev_pos, "review row must follow corr row");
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
            "BRANCH: rev/llm-r1",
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

    /// `pub mod r_llm_r1_rev;` is lib.rs's last decl — appended
    /// at END after `r_llm_r1_corr`.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().expect("lib.rs has no mod decls");
        // Re-aim (u28): the history lane's mod lands at END.
        // Re-aim (u28): the history lane's mod lands at END.
        // Re-aim (llm-r2-corr): the corrective's mod lands at END.
        assert!(
            last.trim() == "pub mod r_llm_r1_rev;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g24) */  // Re-aim (g22-r2-corr) /* Re-aim (g24) */
                || last.trim() == "pub mod r_u28;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_llm_r2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (audit-shell-1): the audit mod lands at END.
                || last.trim() == "pub mod r_s_audit2;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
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
            "the last mod is not r_llm_r1_rev's or a successor's: {last}"
        );
        let corr_pos = lib
            .find("pub mod r_llm_r1_corr;")
            .expect("corr mod missing");
        let rev_pos = lib
            .find("pub mod r_llm_r1_rev;")
            .expect("review mod missing");
        assert!(corr_pos < rev_pos, "review mod must follow corr mod");
    }

    /// The review report exists with the verdict and the three
    /// finding ids.
    #[test]
    fn review_report_filed() {
        let rev = read_anchor(REV_MD);
        for needle in [
            "REVISE",
            "0c/1M/1m/1n",
            "F-LLM-R1-REV-1",
            "F-LLM-R1-REV-2",
            "F-LLM-R1-REV-3",
        ] {
            assert!(rev.contains(needle), "review report missing `{needle}`");
        }
    }

    // ── F-LLM-R1-REV-1 (M): mutation legs admitted inside `$(` ──

    /// Live probes on the REAL `run_line_ok` (`#[path]`-mounted):
    /// `echo`'s `>`/`>>` arms and `NAME=VAL` leading assigns were
    /// ADMITTED inside the span — both mutate (fs writes through
    /// `u14_write_gate`, session-var writes through
    /// `u19_store`). Re-aim (llm-r2-corr): F-LLM-R1-REV-1 RESOLVED
    /// — the legs are now the refusals: `>`/`>>` refuse at the
    /// raw byte inside `$(` (quoted or not — `cmd_echo`'s
    /// `find('>')` runs on the quote-stripped arg) and a leading
    /// `NAME=VAL` head refuses through the same
    /// `u19_assign_shape` membership. Asserting the post-fix
    /// truth is stronger than the stale admit it replaces.
    #[test]
    fn f1_inner_mutation_legs_refuse_probes() {
        use crate::assist_toolcall as tc;
        // The finding's mutation legs — refused post-fix.
        for line in [
            "touch $(echo hi > tmp:x)",
            "touch $(echo hi >> tmp:x)",
            "touch $(echo a > tmp:x >> tmp:y)",
            "touch $(X=1 cat tmp:x)",
            "touch $(X=1 Y=2 cat tmp:x)",
            "cat $(echo hi > tmp:x)",
        ] {
            assert!(
                !tc::run_line_ok(line),
                "the finding's mutation leg still admitted: {line}"
            );
        }
        // The named mutate heads still refuse — the census
        // works; the hole is `echo`'s write arm + assigns.
        for line in [
            "touch $(rm tmp:x)",
            "touch $(write tmp:x t)",
            "touch $(append tmp:x t)",
            "touch $(sed s/a/b/ tmp:x)",
            "touch $(cp a b)",
            "touch $(mkdir d)",
            "touch $(rmdir d)",
            "touch $(mv a b)",
            "touch $(source tmp:f)",
            "touch $(. tmp:f)",
            "touch $(edit tmp:a)",
            "touch $(tool run rm tmp:x)",
            "touch $(ask y)",
            "touch $(run /bin/x)",
            "touch $(kill 1)",
            // A mutate head behind an assign still refuses.
            "touch $(X=1 rm tmp:x)",
            // A mutate chain inside the span still refuses.
            "touch $(echo x > tmp:y; rm tmp:z)",
        ] {
            assert!(
                !tc::run_line_ok(line),
                "a `$(` payload the gate MUST refuse passed: {line}"
            );
        }
    }

    /// The mechanism behind F-LLM-R1-REV-1 pinned in merged
    /// source: `echo` is the admitted production verb whose
    /// `cmd_echo` parses `>`/`>>` through `u14_write_gate`, and
    /// `u19_assign` writes the persistent `SHELL_VAR_*` table —
    /// `>` is never a censused connector in `run_line_gate`.
    #[test]
    fn f1_mutation_mechanism_present() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "fncmd_echo(con:u64,arg:Option<&str>)",
            "fnu14_write_gate<'a>(",
            "u19_store(name,val)",
            "staticmutSHELL_VAR_NAMES:",
        ] {
            assert!(shell.contains(needle), "shell machinery missing `{needle}`");
        }
        let tc_src = read_anchor(TOOLCALL_SHARED);
        let tc = flat(&tc_src);
        // `echo` admitted; `>` never enters the connector scan.
        assert!(tc.contains("verb==b\"echo\""));
        let gate = top_fn_body(
            &tc_src,
            "fn run_line_gate(line: &[u8], depth: usize) -> bool {",
        );
        let g = flat(gate);
        // Re-aim (llm-r2-corr): the `>` arm is now REQUIRED — the
        // census covers the full connector alphabet inside `$(`.
        assert!(
            g.contains("b'>'"),
            "the `>` arm is missing from the gate — the redirect census drifted"
        );
    }

    // ── F-LLM-R1-REV-2 (m): raw-vs-expanded head census ─────────

    /// The gate censuses the RAW line — a `$(` inside a leading
    /// assign-word shifts the post-expansion head out of view:
    /// the span copies verbatim, `x=$(echo` parses as `NAME=…`
    /// (skipped), and the next raw word `1)` becomes the verb.
    /// Dispatch expands first, so `x=1` assigns and `cat` runs —
    /// a grammar-admitted class refused. Head-position spans
    /// refuse for the honest reason: a substituted head can't be
    /// censused at all.
    #[test]
    fn f2_assign_position_spans_refuse_direction() {
        use crate::assist_toolcall as tc;
        for line in [
            "x=$(echo 1) cat tmp:f",
            "X=$(cat tmp:f)",
            "$(echo cat) tmp:f",
            "$(echo cat)$(echo tmp:x)",
        ] {
            assert!(
                !tc::run_line_ok(line),
                "the raw-head divergence case admitted: {line}"
            );
        }
        // Grammar-side parity anchors: dispatch's `$(` arm
        // re-enters dispatch on the inner text AFTER expansion,
        // and the word split is `b' '` only — post-expansion
        // bytes, never the raw span.
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "let_=dispatch_line(con,&seg[i+2..close]);",
            "fnu19_assign_shape(",
            "fnu19_expand(",
        ] {
            assert!(shell.contains(needle), "dispatch machinery moved `{needle}`");
        }
        // Re-aim (llm-r2-corr): the divergence is pinned NAMED —
        // the gate's own doc names the refuse-direction bound as
        // deliberate (censused as-written vs post-expansion), the
        // safe direction for a gate whose display must bound exec.
        let tc = flat(&read_anchor(TOOLCALL_SHARED));
        for needle in ["F-LLM-R1-REV-2", "refuse-side"] {
            assert!(tc.contains(needle), "the bound is not named `{needle}`");
        }
    }

    // ── F-LLM-R1-REV-3 (n): name-only census gaps ───────────────

    /// The inner census was name-membership, not the grammar:
    /// `mem`/`lookup` ∈ TOOL_VERBS carry no dispatch arm
    /// (`unknown command` inside the capture), and the u21
    /// pipe-role census (produce-first/consume-last) was
    /// unmodeled at depth 1 (`$(wc | echo)`, `$(cat | cat)`
    /// admitted; `pipe unsupported` inside) and — pre-existing —
    /// at depth 0 (`touch tmp:x | cat` admitted, died typed).
    /// Re-aim (llm-r2-corr): F-LLM-R1-REV-3 RESOLVED — the gaps
    /// are now the refusals: dispatchability replaces
    /// name-membership at both depths, and the u21 pipe census
    /// applies to `nstages > 1` segments at both depths.
    #[test]
    fn f3_name_only_gaps_now_censused() {
        use crate::assist_toolcall as tc;
        for line in [
            "touch $(mem)",
            "touch $(lookup x)",
            "touch $(wc | echo)",
            "touch $(cat | cat)",
            "touch tmp:x | cat",
        ] {
            assert!(
                !tc::run_line_ok(line),
                "a census-gap case still admitted: {line}"
            );
        }
        let shell = flat(&read_anchor(SHELL));
        // mem/lookup carry no dispatch arm — the census admits
        // heads the grammar refuses.
        for arm in ["\"mem\"=>", "\"lookup\"=>"] {
            assert!(
                !shell.contains(arm),
                "mem/lookup gained a dispatch arm — re-derive the census gap"
            );
        }
        // The u21 role census exists in dispatch but not in the
        // gate's stage census.
        for needle in [
            "fnu21_produces(verb:&[u8])->bool",
            "fnu21_consumes(verb:&[u8])->bool",
        ] {
            assert!(shell.contains(needle), "u21 census moved `{needle}`");
        }
    }

    // ── VERIFIED claims ─────────────────────────────────────────

    /// `run_subst_close` is `u25_subst_close` verbatim — proven
    /// by extracting both bodies and comparing after the
    /// enum-name substitution (`RunSubst` ↔ `U25Close`). Any
    /// drift in the quote-suppression, the `(`/`)` balance, the
    /// `$(` too-deep refusal, or the exhausted-scan unclosed
    /// verdict fails this pin.
    #[test]
    fn twin_close_scan_byte_parity() {
        let tc = read_anchor(TOOLCALL_SHARED);
        let shell = read_anchor(SHELL);
        let gate_fn = top_fn_body(
            &tc,
            "fn run_subst_close(line: &[u8], open: usize) -> RunSubst {",
        );
        let disp_fn = top_fn_body(
            &shell,
            "fn u25_subst_close(line: &[u8], open: usize) -> U25Close {",
        );
        let g = flat(gate_fn)
            .replace("run_subst_close", "subst_close")
            .replace("RunSubst", "Sub");
        let d = flat(disp_fn)
            .replace("u25_subst_close", "subst_close")
            .replace("U25Close", "Sub");
        assert_eq!(g, d, "the two close-scans diverged");
    }

    /// The refusal/admit classes the review re-verified on the
    /// live function: nested `$(` refuses `TooDeep`, unclosed
    /// refuses, quoted `$(` classifies identically, `.` is
    /// censused (dot-source refuses with `source`), and the
    /// admit side (`cat $(echo tmp:x)`, `ls $(cat tmp:x)`,
    /// `cat $(ls | grep x)`) stays admitted.
    #[test]
    fn refusal_and_admit_classes_reverified() {
        use crate::assist_toolcall as tc;
        for line in [
            "touch $(rm tmp:x)",
            "touch $(run /bin/x)",
            "touch $(kill 1)",
            "touch $(source tmp:f)",
            "touch $(. tmp:f)",
            "touch $(edit tmp:a)",
            "touch $(ask y)",
            "touch $(tool run rm tmp:x)",
            "touch $(echo $(ls))",
            "cat $(echo $(cat x))",
            "touch $(echo hi",
            "$(rm tmp:x)",
            "touch \"$(rm tmp:x)\"",
            "touch '$(rm tmp:x)'",
            "ls;ls;ls;ls;ls;ls;ls;ls;$(cat x)",
        ] {
            assert!(!tc::run_line_ok(line), "refusal class opened: {line}");
        }
        for line in [
            "cat $(echo tmp:x)",
            "touch $(echo hi)",
            "ls $(cat tmp:x)",
            "cat $(ls; cat tmp:x)",
            "cat $(ls | grep x)",
            "touch tmp:a; cat tmp:a",
            "ls 'x;y'",
            "ls # rm tmp:a",
            "X=1 rm tmp:a",
        ] {
            assert!(tc::run_line_ok(line), "admit class refused: {line}");
        }
    }

    /// Purity — the gate holds no captured state: verdicts are
    /// stable under repeated and interleaved calls, and
    /// `run_line_gate`'s body carries no `static`/`unsafe`/
    /// `&raw` — every byte of census state is a local.
    #[test]
    fn gate_is_pure_across_calls() {
        use crate::assist_toolcall as tc;
        let cases = [
            ("cat $(echo tmp:x)", true),
            ("touch $(rm tmp:x)", false),
            ("cat $(echo tmp:x)", true),
            ("touch $(rm tmp:x)", false),
            // Re-aim (llm-r2-corr): the mutation leg refuses.
            ("touch $(echo hi > tmp:x)", false),
            ("touch $(echo hi > tmp:x)", false),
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
    /// consumer both solo and seq share — and the consent
    /// display writes every byte (`\xNN` escapes mean the
    /// inner verb cannot hide from the human).
    #[test]
    fn consumer_order_and_consent_display_unchanged() {
        let urt = flat(&read_anchor(TOOLCALL_URT));
        assert!(urt.contains("cl==line"), "byte-parity reparse moved");
        assert_eq!(urt.matches("run_verb_ok(verb)").count(), 1);
        assert_eq!(urt.matches("run_line_ok(line)").count(), 1);
        // Re-aim (g21): the edit arm's own propose rides the
        // same gate site — two gated verbs, one gate.
        assert_eq!(urt.matches("gate.propose(").count(), 3); // Re-aim (g22): script arm proposes too
        assert_eq!(urt.matches("gate.exec_line(").count(), 1);
        let shell = flat(&read_anchor(SHELL));
        assert!(shell.contains("fncon_write_escaped(con:u64,line:&[u8])"));
        // The escape writer renders non-printables as \xNN —
        // no byte inside a span can hide from the consent.
        for needle in ["[b'\\\\',b'x',HEX", "TOOL_RUN_LINE_MAX*4"] {
            assert!(shell.contains(needle), "escape writer moved `{needle}`");
        }
        // exec_line still hands the gated line to dispatch_line.
        assert!(shell.contains("dispatch_line(self.con,line)"));
    }

    /// The corr's mechanism still stands verbatim — every
    /// machinery needle re-pinned on the merged source (the
    /// review re-derives rather than trusting the row).
    #[test]
    fn corr_mechanism_still_verbatim() {
        let tc = flat(&read_anchor(TOOLCALL_SHARED));
        for needle in [
            "enumRunSubst{Closed(usize),TooDeep,Unclosed,}",
            "fnrun_subst_close(line:&[u8],open:usize)->RunSubst{",
            "fnrun_subst_verb_ok(verb:&[u8])->bool{",
            "fnrun_subst_arm(",
            "fnrun_line_gate(line:&[u8],depth:usize)->bool{",
            "run_line_gate(line.as_bytes(),0)",
            "ifc==b'$'&&line.get(j+1)==Some(&b'(')",
            "ifc==b'('{depth+=1;}elseifc==b')'{depth-=1;",
            "ifdepth==0{returnRunSubst::Closed(j);}",
            "returnRunSubst::TooDeep;",
            "RunSubst::Unclosed",
            "for&cin&line[open..=close]{",
            "run_line_gate(&line[open+2..close],depth+1)",
            "ifdepth!=0{returnNone;}",
            "verb==b\"echo\"||(verb!=b\"write\"&&TOOL_VERBS.iter().any(|v|v.as_bytes()==verb))",
            "letok=ifdepth==0{run_verb_union(verb)}else{run_subst_verb_ok(verb)};",
        ] {
            assert!(tc.contains(needle), "subst machinery missing `{needle}`");
        }
    }

    // ── re-aims / recount ───────────────────────────────────────

    /// Every re-aim this lane applied is equal-or-greater and
    /// marker-carrying: `pub mod r_llm_r1_rev;` lands beside the
    /// corr's admission in every union/disjunction (prior
    /// admissions preserved), each touched file carries
    /// `Re-aim (llm-r1-rev)`, and r_plat_wire2_rev's size table
    /// grew +1 each.
    #[test]
    fn reaims_equal_or_greater_with_markers() {
        let touched = [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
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
        ];
        let mut marked = 0usize;
        for path in touched {
            let src = read_anchor(path);
            // This lane's decl admitted (the corr file's own
            // cell names it inline, not as a quoted member).
            if path.ends_with("r_llm_r1_corr.rs") {
                assert!(src.contains("pub mod r_llm_r1_rev;"));
            } else {
                assert!(
                    src.contains("\"pub mod r_llm_r1_rev;\""),
                    "{path}: review lane's mod not admitted"
                );
            }
            // Prior admission preserved.
            assert!(
                src.contains("r_llm_r1_corr"),
                "{path}: the corr lane's admission was dropped"
            );
            marked += src.matches("Re-aim (llm-r1-rev)").count();
        }
        assert!(
            marked >= 20,
            "fewer than 20 `Re-aim (llm-r1-rev)` markers landed: {marked}"
        );
        // The size table grew +1 for each re-aimed union.
        let pwr = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Merged truth: every union is +1 over this lane's own
        // re-aim (the g18-r1-corr admit landed first).
        // Re-aim (u28): every union grew +1 again.
        // Re-aim (llm-r2-corr): the corrective's admit grew every
        // union +1 again — the table now reads the post-fix sizes.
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
        for n in ["82", "75", "73", "70", "69", "66", "76", "78", "65"] /* Re-aim (g22-r3-corr) */ { // Re-aim (audit-mm-1): unions grew +1 — sizes re-derived
            assert!(pwr.contains(&format!("\", {n}),")), "size table missing {n}");
        }
    }

    /// The merged kernel/src recount stays at merged truth —
    /// this lane touches tests/, docs/, logs/, and the tracker
    /// only.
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
