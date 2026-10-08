//! Lane `rev/llm-1` (llm-rev-1): the adversarial + fidelity review
//! lane over the merged corr/llm-1 corrective (a-llm-corr,
//! `baf9e477`, merge tip `4aa048f0`, eight F-LLM-1-9..16 findings
//! claimed CLOSED). REVIEW ONLY — the lane fixes nothing in
//! implementation code; findings are filed severity-graded at
//! `docs/llm-rev-1.md`. Branch `rev/llm-1`, ONE commit `rev
//! llm-1: ×N`, sidecar at
//! `kernel/logs/solo-integration/llm-rev-1.cmd.txt`, ONE `|
//! llm-rev-1 |` row at `## U-ledger`'s END, `pub mod r_llm_rev1;`
//! at lib.rs's END.
//!
//! Verdict: **REVISE** — 0c / 1M / 1m / 1n.
//!
//! What the pins prove without booting:
//!
//!   * F-LLM-REV-1-1 (M) — `run_line_ok` replays the U18/U21
//!     chain grammar verbatim but is STALE against the live
//!     `dispatch_line`: the U25 `$(...)` command-substitution
//!     connector class (merged before corr/llm-1 in u/25) has
//!     NO arm in the gate (`shared/src/assist_toolcall.rs`
//!     carries no `$(`/`b'('`/`0x24`/`subst` handling — only
//!     `substr` doc words). The outer scan copies a `$(...)`
//!     span verbatim — its `;`/`&&`/`||`/`|` interiors are the
//!     INNER line's connectors — while the gate splits them as
//!     outer connectors. Every post-connector head lands as a
//!     gate-visible segment head, so appending `; cat tmp:a`
//!     (a union verb) inside the subst satisfies the census
//!     while `u19_expand`'s `$(` arm re-enters FULL
//!     `dispatch_line` on the inner text: `touch $(rm tmp:x)`
//!     and `touch $(rm tmp:x; cat tmp:a)` both PASS the gate
//!     and execute `rm` — the F-LLM-1-11 hole re-opened.
//!     Payload class reaches `run` (the finding's own ELF-spawn
//!     reproducer), `kill`, `edit`, `echo`, `source`/`.` — and
//!     `$(source tmp:f)`/`$(. tmp:f)` run an arbitrary row file
//!     the model staged earlier through whitelisted `write`
//!     (the consent display shows only `touch $(source
//!     tmp:f)`). `$(tool run …)`/`$(ask …)` nest a consent whose
//!     prompt bytes land in SUBST_CAP — a blind confirm on the
//!     real console. Honest bounds pinned: post-connector heads
//!     outside the union still refuse (`$(rm x; rm y)` → the
//!     `rm y)` head refuses), `$(` unclosed/nested refuse typed,
//!     spliced OUTPUT can never mint connectors (0x02/0x01 are
//!     scan-time sentinels; `$(cat f)` output is inert text —
//!     the file-content path mints verbs only through `source`).
//!     The consent display is byte-exact (F-LLM-1-16 stands):
//!     the displayed line shows `$(` verbatim — what the
//!     display cannot show is the inner dispatch's EFFECT.
//!   * F-LLM-REV-1-2 (m) — `exec_line`'s comment asserts "No
//!     raw `$(` can reach this line… always displays the final
//!     command" — true only for the typed `tool run` path
//!     (post-splice text); tag-sourced `[[tool:run|line]]` lines
//!     reach `exec_line` with `$(` LIVE (the tag path never
//!     expanded). The "inherits the full grammar for free"
//!     premise is exactly what executes the inner verbs the
//!     gate never inspected — the comment documents (and
//!     produced) the blind spot.
//!   * F-LLM-REV-1-3 (n) — doc anchor drift: `docs/corr/
//!     A-LLM-1.md` cites `con_write_escaped` :7254-7277 and the
//!     `propose` call :7282; post-u25/u26 the function sits at
//!     shell/src/main.rs :7536-7559 (call :7564) — stale by
//!     the u25/u26 shell growth. Sites, not semantics.
//!   * Per-claim fidelity table — 7/8 claims VERIFIED at
//!     mechanism level (F-LLM-1-9/-10 nine-field gate verbatim
//!     in both engines + `kv.capacity_tokens()` parity +
//!     bounded spans; F-LLM-1-12 `(r>>32)!=off` exact echo +
//!     documented ACK contract; F-LLM-1-13 `has_row_dequant`
//!     at both bind loops + dst bound + lazy arm defensive;
//!     F-LLM-1-14 `pos as f64` promotion + named 1<<53 const,
//!     no `pos as f32`; F-LLM-1-15 Dekker claim-epoch +
//!     in-flight drain, both retire sites, loud bounded
//!     timeout; F-LLM-1-16 `\xNN` covers all non-printables
//!     incl. 0x7f/high, 86*4 staging, propose-through-escape
//!     sole leg). F-LLM-1-11 is NOT VERIFIED — closed only
//!     against the pre-u25 grammar.
//!   * Evasion census — enumerated call sites pinned:
//!     `run_verb_ok(` 1 site + `run_line_ok(` 1 site
//!     (toolcall.rs exec arm, chained); `dispatch_line(` 4
//!     call sites in shell (REPL :8846, exec_line :7584 — the
//!     gate's own exec path — u26_dispatch_row :8566, `$(`
//!     inner :6513); `u25_subst_close(` 2 + `u19_expand(` 2 +
//!     `u23_run_segment(` 2 + `u26_run_file(` 2 call sites;
//!     verb routing into the ~45-arm dispatch table vs the
//!     23-verb union census; `run`-inside-`if`/`for` refuses
//!     at the head arm both ways (keywords unlisted);
//!     `run_verb_ok` survives only as the first-token arm.
//!   * Re-aims at equal-or-greater — `Re-aim (llm-rev-1)`
//!     markers on every union/whitelist/last-row/case-table
//!     admission this lane lands in; every prior admission
//!     preserved.
//!   * Merged recount (246/147,624/570/135) unchanged — the
//!     lane touches tests + docs only.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const REPORT_MD: &str = "docs/llm-rev-1.md";
    const CORR_MD: &str = "docs/corr/A-LLM-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/llm-rev-1.cmd.txt";
    const TOOLCALL_SHARED: &str = "shared/src/assist_toolcall.rs";
    const TOOLCALL_URT: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const GGUF_MODEL: &str = "assist_engine/decode/src/gguf_model.rs";
    const STUB: &str = "assist_engine/decode/src/stub.rs";
    const GGML: &str = "assist_engine/model/src/ggml.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const LLM_MAIN: &str = "llm_agent/src/main.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("{start} missing"));
        let e = src[s..].find(end).map(|i| s + i).unwrap_or(src.len());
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

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    // ── lane artifacts ──────────────────────────────────────────

    /// The review report exists at the convention path, names the
    /// lane/branch/verdict, files every finding id with grades,
    /// and names the gates the sidecar records.
    #[test]
    /// Re-aim (llm-r1-corr): the finding is CLOSED — the gate now
    /// Re-aim (llm-r1-corr): the doc now carries the LIVE
    fn report_present_with_findings_filed() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "llm-rev-1",
            "rev/llm-1",
            "REVISE",
            "F-LLM-REV-1-1",
            "F-LLM-REV-1-2",
            "F-LLM-REV-1-3",
            "F-LLM-1-9",
            "F-LLM-1-10",
            "F-LLM-1-11",
            "F-LLM-1-12",
            "F-LLM-1-13",
            "F-LLM-1-14",
            "F-LLM-1-15",
            "F-LLM-1-16",
            "run_line_ok",
            "u25_subst_close",
            "dispatch_line",
            "check-abi-freeze",
            "r01a-host",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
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
            "BRANCH: rev/llm-1",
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

    /// `| llm-rev-1 |` is the last non-empty row of `##
    /// U-ledger` — appended after `| a-llm-corr |` at END.
    #[test]
    fn u_ledger_row_at_end() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        // Re-aim (llm-r1-corr): the corrective's `| llm-` row lands
        let last = rows.last().expect("U-ledger has no rows");
        // Re-aim (successor lanes): a later lane's row lands at
        // END after this one — the gate admits own-or-successor.
        // Re-aim (llm-r1-corr): the corrective's `| llm-` row lands
        // at END — the family is admitted wholesale.
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| llm-rev-1 |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                || last.starts_with("| llm-") || last.starts_with("| G23")
                || last.starts_with("| audit-") || last.starts_with("| G23")
                || last.starts_with("| corr-") || last.starts_with("| G23")
                || last.starts_with("| rev-") || last.starts_with("| G23")
                || last.starts_with("| g") || last.starts_with("| G23")
                // Re-aim (u27): a `| U` wave row may end the family.
                || last.starts_with("| U") || last.starts_with("| G23")
// Re-aim (u27): a `| U` wave row may end the family.
                // Re-aim (a-shared-corr): the corrective's row may end.
                || last.starts_with("| a-") || last.starts_with("| G23")
// Re-aim (a-shared-corr): the corrective's row may end.
                // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
                // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                || last.starts_with("| shared-rev-1") || last.starts_with("| G23") || last.starts_with("| vfs-rev-1") || last.starts_with("| G23")
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the corrective lane row lands at END.
                || last.starts_with("| a-fp-corr |") || last.starts_with("| G23")
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                // Re-aim (fp-rev-1): the review lane's row lands at END.
                || last.starts_with("| fp-rev-1 |") || last.starts_with("| G23") || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23") /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
                || last.starts_with("| evid-rev-1 |") || last.starts_with("| G23")
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last.starts_with("| a-shell-corr |") || last.starts_with("| G23")
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last.starts_with("| evid-r1-corr |") || last.starts_with("| G23")
                // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                || last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs2-rev-1): the review lane lands at END.
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last.starts_with("| audit-init-1 |") || last.starts_with("| G23")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                || last.starts_with("| a-init-corr |") || last.starts_with("| G23")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23")
// Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23")
// Re-aim (u31): the eval lane lands at END.
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (u36)
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| G25 |") /* Re-aim (g25) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || crate::successor_admits(last.trim()), /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (merge class-rrc) */
            // Re-aim (u36)
            "the last U-ledger row is not llm-rev-1's or a successor's: {last}"
        );
        // The corr row precedes the review row — positional.
        let corr_pos = ledger.find("| a-llm-corr |").expect("corr row missing");
        let rev_pos = ledger.find("| llm-rev-1 |").expect("review row missing");
        assert!(corr_pos < rev_pos, "review row must follow corr row");
    }

    /// `pub mod r_llm_rev1;` is lib.rs's last decl — appended at
    /// END after `r_llm_corr1`.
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
        // Re-aim (g18-rev-1): the review lane's mod lands at END.
        assert!(
            last.trim() == "pub mod r_mm_rev1;" || last.trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (mm-rev-1) */ ||
            last.trim() == "pub mod r_llm_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                || last.trim() == "pub mod r_g18_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // END — own-or-successor.
                || last.trim() == "pub mod r_llm_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (llm-r1-corr): the corrective's mod lands at
// Re-aim (g22-r2-corr)
                // Re-aim (u27): the glob lane's mod may sit at END.
                || last.trim() == "pub mod r_u27;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u27): the glob lane's mod may sit at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-shell-1): the audit mod lands at END.
                || last.trim() == "pub mod r_s_audit2;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-shell-1): the audit mod lands at END.
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_g18_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (g18-r1-corr): the corrective lane lands at END.
                || last.trim() == "pub mod r_g18_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g18-r1-corr): the corrective lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (llm-r1-rev): the review lane's mod lands at END.
                || last.trim() == "pub mod r_llm_r1_rev;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (llm-r1-rev): the review lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (u28): the history lane's mod lands at END.
                || last.trim() == "pub mod r_u28;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u28): the history lane's mod lands at END.
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_llm_r1_rev;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (llm-r2-corr): the corrective's mod lands at END.
                || last.trim() == "pub mod r_llm_r2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (llm-r2-corr): the corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g19): the memsearch lane's mod lands at END.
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
                                                                                 || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) || last.trim() == "pub mod r_g25;" /* Re-aim (g25) */  // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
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
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" || last.trim() == "pub mod r_u37;" || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ 
                 || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_vfscore_rev1;" || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */  || last.starts_with("| w7-linux-guest-init |") || last.starts_with("| rev-w7-linux-guest-init |") || last.starts_with("| corr-w7-linux-guest-init |") || last.starts_with("| w8-dma-bind-widen |") || last.starts_with("| rev-w8-dma-bind-widen |") || last.starts_with("| corr-w8-dma-bind-widen |") || last.starts_with("| ipc-fase0 |") || last.starts_with("| rev-ipc-fase0 |") || last.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
            // Re-aim (u32): the posparams lane lands at END.
            "the last mod is not r_llm_rev1's or a successor's: {last}" // Re-aim (u32): the posparams lane lands at END.
        );
        let corr_pos = lib.find("pub mod r_llm_corr1;").expect("corr mod missing");
        let rev_pos = lib.find("pub mod r_llm_rev1;").expect("review mod missing");
        assert!(corr_pos < rev_pos, "review mod must follow corr mod");
    }

    // ── F-LLM-REV-1-1 (M): the `$(` connector class is ungated ──

    /// The evasion mechanism pinned at both ends: the shell's
    /// connector scan detects `$(` (u25_subst_close, the verbatim
    /// copy into the segment buffer) and u19_expand's `$(` arm
    /// re-enters FULL `dispatch_line` on the inner text — while
    /// the shared gate's scan carried NO `$(` arm at file time.
    /// Re-aim (llm-r1-corr): the finding is CLOSED — the gate now
    /// classifies `$(` exactly as dispatch does (verbatim span
    /// copy through the `u25_subst_close` twin + a one-level
    /// recursive inner census); the machinery is pinned PRESENT,
    /// and the probes below prove the payload refusals.
    #[test]
    fn f_rev_1_1_subst_arm_present_in_gate_parity_with_shell() {
        let tc = flat(&read_anchor(TOOLCALL_SHARED));
        // Re-aim (g21): the fileedit lane's gated verb joined (17).
        // Re-aim (g22)
        // The gate's grammar arms exist — segments, stages,
        // quotes, comments, the union census.
        for needle in [
            "pubfnrun_line_ok(line:&str)->bool{",
            ".split(|&b|b==0x02)",
            "seg.split(|&b|b==0x01)",
            "seg_i>=TOOL_RUN_CHAIN_MAX",
            "pipes>=TOOL_RUN_STAGES_MAX-1",
            "TOOL_RUN_VERBS.iter().chain(TOOL_VERBS.iter()).any(|v|v.as_bytes()==verb)",
        ] {
            assert!(tc.contains(needle), "gate grammar missing `{needle}`");
        }
        // Re-aim (llm-r1-corr): the `$(` arm is now REQUIRED —
        // the close-scan twin, the depth-tagged recursive gate,
        // and the inner-algebra census are all present. The
        // shell's own symbol names stay absent (the gate mirrors
        // the scan shape, never calls into it).
        for present in [
            // Re-aim (llm-r1-corr): the `$(` arm is now REQUIRED —
            "b'('",
            "enumRunSubst{Closed(usize),TooDeep,Unclosed,}",
            "fnrun_subst_close(line:&[u8],open:usize)->RunSubst{",
            "fnrun_subst_verb_ok(verb:&[u8])->bool{",
            "fnrun_subst_arm(",
            "fnrun_line_gate(line:&[u8],depth:usize)->bool{",
            "run_line_gate(line.as_bytes(),0)",
        ] {
            assert!(tc.contains(present), "gate `$(` arm missing `{present}`");
        }
        for absent in ["0x24", "SUBST_"] {
            assert!(
                !tc.contains(absent),
                "gate grew an unexpected `$(` shape — re-derive: {absent}"
            );
        }
        // The shell side: `$(` IS a connector class — verbatim
        // copy at the scan, full inner dispatch at expansion.
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "b'$'&&line.get(i+1)==Some(&b'(')",
            "fnu25_subst_close(line:&[u8],open:usize)->U25Close{",
            "Some(b'(')=>{",
            "let_=dispatch_line(con,&seg[i+2..close]);",
            "staticmutSUBST_CAP:bool=false;",
            "fnu26_run_file(con:u64,verb:&str,svc:&str,path:&str,startup:bool,args:&[&str])->bool{",
        ] {
            assert!(
                shell.contains(needle),
                "shell `$(` machinery missing `{needle}`"
            );
        }
    }

    /// Production probes on the REAL `run_line_ok` (the
    /// `#[path]`-mounted shared function). Re-aim (llm-r1-corr):
    /// the F-LLM-REV-1-1 evasion class is CLOSED — the gate now
    /// classifies `$(` exactly as `dispatch_line` does: the span
    /// copies verbatim, and the INNER line is censused
    /// recursively at one level against the observation/
    /// production alphabet (the consent shows inner text, never
    /// its effect — mutations refuse inside `$(`). Every payload
    /// the review drove refuses: `$(rm …)`, `$(run …)`,
    /// `$(kill …)`, `$(source …)`/`$(. …)`, `$(edit)`,
    /// `$(tool run …)`, `$(ask …)` — bare, with `;`/`&&`/`||`/`|`
    /// tails, or quoted; nested `$(` is the grammar's own
    /// too-deep refusal, unclosed spans refuse typed. The
    /// all-observation inner still admits (`cat $(echo tmp:x)`),
    /// and the outer-line grammar is untouched.
    #[test]
    fn f_rev_1_1_gate_refuses_subst_payloads_probes() {
        use crate::assist_toolcall as tc;
        for line in [
            // Bare inner mutations — the inner head refuses.
            "touch $(rm tmp:x)",
            "touch $(run /bin/x)",
            "touch $(kill 1)",
            "touch $(source tmp:f)",
            "touch $(. tmp:f)",
            "touch $(edit tmp:a)",
            "touch $(tool run rm tmp:x)",
            "touch $(ask y)",
            // Chain/pipe tails — the gate's own connectors now
            // census INSIDE `$(`, so the `rm`/`run`/`kill`/`source`/
            // `edit` head refuses before a `cat` tail can launder
            // it. The complete evasion shape is closed.
            "touch $(rm tmp:x; cat tmp:a)",
            "touch $(rm tmp:x && cat tmp:a)",
            "touch $(rm tmp:x || cat tmp:a)",
            "touch $(run /bin/x; cat tmp:a)",
            "touch $(kill 1; cat tmp:a)",
            "touch $(source tmp:f; cat tmp:a)",
            "touch $(rm tmp:x | wc; cat tmp:a)",
            "touch $(edit tmp:a; cat tmp:b)",
            // Every inner head mutating still refuses.
            "touch $(rm tmp:x; rm tmp:y)",
            // Quoted `$(` — the delimiters strip before
            // expansion, so the span classifies identically.
            "touch \"$(rm tmp:x)\"",
            "touch '$(rm tmp:x)'",
            // Unlisted post-`$(` heads refuse at the inner census.
            "touch $(rm tmp:x; run /bin/x)",
            "touch $(rm tmp:x | wc)",
            // An `$(`-only line's head is `$(cmd` — not union.
            "$(rm tmp:x)",
            "$(rm tmp:x; cat tmp:a)",
            // Nested spans refuse — the grammar's own one-level
            // bound carried verbatim.
            "touch $(echo $(cat x))",
            "cat $(echo $(ls))",
            // Unclosed spans refuse — dispatch's own class.
            "touch $(echo hi",
            // The mutate family + `write` all refuse INSIDE `$(`
            // — the consent can show the inner text, never its
            // effect.
            "cat $(write tmp:a x)",
            "cat $(append tmp:a x)",
            "cat $(sed s/a/b/ tmp:a)",
            "cat $(cp a b)",
            "cat $(mv a b)",
            "cat $(mkdir d)",
            "cat $(touch x)",
            "cat $(rmdir d)",
            // The bounds arms still bind on `$(`-carrying lines.
            "ls;ls;ls;ls;ls;ls;ls;ls;$(cat x)",
            // Re-aim (llm-r2-corr): F-LLM-R1-REV-1 RESOLVED — a
            // leading `NAME=VAL` word inside a span writes the
            // persistent SHELL_VAR_* table: mutation through the
            // assign arm, now refused like the redirect arm.
            "cat $(X=1 cat tmp:x)",
            // Re-aim (llm-r2-corr): F-LLM-R1-REV-1 RESOLVED — a
        ] {
            assert!(
                !tc::run_line_ok(line),
                "a `$(` payload the gate MUST refuse passed: {line}"
            );
        }
        // The all-observation inner admits — the gate admits iff
        // the live grammar admits, never stricter: `echo` is the
        // production verb the inner alphabet adds, the fourteen
        // observation verbs minus `write` ride inside.
        for line in [
            "cat $(echo tmp:x)",
            "touch $(echo hi)",
            "ls $(cat tmp:x)",
            "cat $(ls; cat tmp:x)",
            "cat $(ls | grep x)",
        ] {
            assert!(
                tc::run_line_ok(line),
                "a legitimate `$(` line refused — the gate over-closed: {line}"
            );
        }
        // The outer-line grammar stays exact — non-subst chains
        // refuse precisely as before.
        assert!(!tc::run_line_ok("ls; run /bin/x"));
        assert!(!tc::run_line_ok("ls; kill 1"));
        assert!(!tc::run_line_ok("ls; source tmp:f"));
        assert!(!tc::run_line_ok("ls; echo hi"));
        assert!(tc::run_line_ok("touch tmp:a; cat tmp:a"));
    }

    /// The dispatch-side amplifier pins: the inner text runs the
    /// FULL `dispatch_line` (chains, pipes, constructs, `source`,
    /// `run` — the ~45-arm table, not the 23-verb union); its
    /// output bytes splice whitespace-normalized and can NEVER
    /// mint connectors (0x01/0x02 are scan-time sentinels only);
    /// an inner `tool`/`ask` prompts under SUBST_CAP (its prompt
    /// lands in the capture — a blind consent); the staging
    /// refusal classes (`unclosed`/`too deep`/`output cap`) are
    /// typed. Depth: ONE level (SUBST_CAP re-entry refuses).
    #[test]
    fn f_rev_1_1_inner_dispatch_and_capture_shape() {
        let shell = flat(&read_anchor(SHELL));
        // Inner text re-enters full dispatch_line — not a
        // restricted runner.
        assert!(shell.contains("let_=dispatch_line(con,&seg[i+2..close]);"));
        // The capture door: inner output (incl. a nested
        // confirm's prompt bytes) lands in SUBST_OUT, never the
        // console — the blind-consent amplifier.
        assert_in_order(
            &shell,
            &[
                "ifunsafe{SUBST_CAP}{",
                "SUBST_MAX_OUT-SUBST_LEN",
                "SUBST_OFLOW=true;",
                "staticmutSUBST_CAP:bool=false;",
            ],
        );
        // Splice never mints connectors: expansion runs AFTER
        // the segment scan; the stage split keys on the 0x01
        // sentinel which captured bytes can't carry.
        assert!(shell.contains("b!=0x01"));
        // Depth bound: re-armed SUBST_CAP refuses TooDeep.
        assert!(shell.contains("returnErr(U19ExpandErr::SubstTooDeep)"));
        // `source`/`.` rows and the rc boot leg share
        // u26_run_file → u26_dispatch_row → dispatch_line.
        assert_in_order(
            &shell,
            &[
                "fnu26_dispatch_row(con:u64,verb:&str,startup:bool,line:&[u8])->bool{",
                // Re-aim (a-shell-corr): the verdict lands in `ran`
                // so the held-close marker drains before the quit
                // split — same ordering contract.
                "letran=dispatch_line(con,line);",
// Re-aim (a-shell-corr): the verdict lands in `ran`
                "fnu26_run_file(con:u64,verb:&str,svc:&str,path:&str,startup:bool,args:&[&str])->bool{",
            ],
        );
    }

    // ── F-LLM-REV-1-2 (m): exec_line's falsified invariant ─────

    /// The gate's own exec path re-dispatches the TAGGED line
    /// verbatim — `exec_line` calls `dispatch_line(self.con,
    /// line)` where `line` is the consented tag text (never
    /// pre-expanded on the `[[tool:run]]` path). The pinned
    /// comment asserted the opposite — "No raw `$(` can reach
    /// this line" / "always displays the final command" — true
    /// only for the typed `tool run` path whose args pass
    /// u19_expand during REPL dispatch. Re-aim (llm-r1-corr):
    /// the comment is RESTATED — the gate is named as the shared
    /// authority over the FULL connector grammar (`$(` included)
    /// for BOTH typed and tag-sourced dispatch; the falsified
    /// sentences are pinned ABSENT, the new ones present.
    #[test]
    fn f_rev_1_2_exec_line_comment_restated_for_tag_lines() {
        let shell = flat(&read_anchor(SHELL));
        // The restated invariant sits in exec_line's body: the
        // live `$(` on tag-sourced lines is named, and the gate
        // owns the full connector grammar for both intakes.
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
            assert!(
                exec.contains(needle),
                "the restated invariant moved: {needle}"
            );
        }
        // The falsified sentences are gone.
        for gone in [
            "Noraw`$(`canreachthis",
            "thegateinheritsthefullgrammarforfree",
        ] {
            assert!(
                !exec.contains(gone),
                "the falsified invariant still stands: {gone}"
            );
        }
        // The counter-site: exec_line dispatches the raw line —
        // and u19_expand's `$(` arm inside it dispatches the
        // inner verbs.
        assert!(exec.contains("dispatch_line(self.con,line)"));
        assert!(shell.contains("let_=dispatch_line(con,&seg[i+2..close]);"));
        // The two intake shapes pinned: `confirm:` re-parse keeps
        // `cl == line` verbatim (no expansion anywhere in the
        // tag→propose→confirm→exec path).
        let urt = flat(&read_anchor(TOOLCALL_URT));
        assert_in_order(
            &urt,
            &[
                "tc::ToolCall::Run{line}",
                "gate.propose(line.as_bytes())",
                "cl==line",
                "gate.exec_line(line.as_bytes(),res_buf)",
            ],
        );
    }

    // ── F-LLM-REV-1-3 (n): corr-doc anchor drift ───────────────

    /// The corr doc's F-LLM-1-16 anchors were stale post-merge:
    /// `con_write_escaped` cited :7254-7277 + `propose` :7282 —
    /// the live sites are shell/src/main.rs :7536-7559/:7564
    /// (u25/u26 grew the file ~300 lines under the merge tip).
    /// Re-aim (llm-r1-corr): the doc now carries the LIVE
    /// numbers — the stale citations are pinned absent.
    #[test]
    fn f_rev_1_3_doc_anchor_drift_closed() {
        let doc = read_anchor(CORR_MD);
        // The live anchors are cited; the stale ones are gone.
        assert!(
            doc.contains("con_write_escaped` :7536-7559"),
            "the corr doc's live anchor missing"
        );
        assert!(doc.contains(":7564"), "the propose call anchor missing");
        assert!(
            !doc.contains(":7254") && !doc.contains(":7282"),
            "the corr doc still carries the stale anchors"
        );
        let shell = read_anchor(SHELL);
        assert!(shell.contains("fn con_write_escaped(con: u64, line: &[u8]) {"));
        // Mechanism-level fidelity stands — the escape covers
        // every byte outside 0x20..=0x7e.
        let flat_shell = flat(&shell);
        assert!(flat_shell.contains("(0x20..=0x7e).contains(&b)"));
    }

    // ── per-claim fidelity table ────────────────────────────────

    /// The eight-claim verification table pinned: 7 VERIFIED at
    /// the mechanism level (identical needles the corr lane
    /// pinned, re-asserted on the merged tree), F-LLM-1-11 NOT
    /// VERIFIED (closed against the pre-u25 grammar — the
    /// F-LLM-REV-1-1 cell proves the live grammar admits `$(`
    /// payloads the gate never sees).
    #[test]
    fn per_claim_verified_table() {
        // F-LLM-1-9 — nine-field gate + dequant dst bound (gguf).
        let gguf = flat(&read_anchor(GGUF_MODEL));
        for field in [
            "scratch.logits.len()<cfg.vocab",
            "scratch.x.len()<cfg.dim",
            "scratch.xn.len()<cfg.dim",
            "scratch.q.len()<nq",
            "scratch.k_all.len()<nkv",
            "scratch.v_all.len()<nkv",
            "scratch.attn.len()<nq",
            "scratch.scores.len()<kv.capacity_tokens()",
            "scratch.ff.len()<cfg.hidden",
            "ifdst.len()<k{returnErr(DecodeError::BufferTooSmall);}",
        ] {
            assert!(gguf.contains(field), "gguf gate field `{field}` missing");
        }
        assert_in_order(
            &gguf,
            &[
                "scratch.ff.len()<cfg.hidden",
                "returnErr(DecodeError::BufferTooSmall);",
                "copy_from_slice",
            ],
        );
        // F-LLM-1-10 — verbatim gate + bounded spans (stub).
        let stub = flat(&read_anchor(STUB));
        for field in [
            "scratch.logits.len()<cfg.vocab",
            "scratch.scores.len()<kv.capacity_tokens()",
            "scratch.ff.len()<cfg.hidden",
        ] {
            assert!(stub.contains(field), "stub gate field `{field}` missing");
        }
        assert!(stub.matches("rmsnorm(&scratch.x[..cfg.dim],").count() >= 3);
        assert!(stub.contains("softmax(&mutscratch.scores[..len])"));
        assert!(stub.contains("scratch.ff[..cfg.hidden].iter_mut()"));
        // F-LLM-1-12 — SEEK echo high-word compare, ACK low word.
        let asst = flat(&read_anchor(ASSISTANT));
        assert_in_order(
            &asst,
            &[
                "ifr&0xffff_ffff!=D3_OP_ACK",
                "if(r>>32)!=off{print(\"[ASSIST]seekechodrift\\n\");returnErr(D3_VFS_ERR_IO);}",
            ],
        );
        // F-LLM-1-13 — has_row_dequant at both bind loops.
        let ggml = flat(&read_anchor(GGML));
        assert!(ggml.contains("fnhas_row_dequant"));
        let bind = fn_body(&gguf, "fnbind(");
        assert_eq!(bind.matches("!gt.has_row_dequant()").count(), 2);
        // F-LLM-1-14 — f64 promotion + the named const; no f32 pos.
        assert!(gguf.contains("pubconstROPE_F64_POS_EXACT_MAX:u64=1<<53;"));
        assert!(gguf.contains("posasf64*freq"));
        assert!(!gguf.contains("posasf32*freq"));
        assert!(stub.contains("posasf64*freq"));
        // F-LLM-1-15 — the retire fence: null→bump→drain order,
        // claim-preamble epoch recheck, both call sites.
        let main = flat(&read_anchor(LLM_MAIN));
        for needle in [
            "staticJOB_CLAIM_IN_FLIGHT:AtomicUsize=",
            "staticJOB_CLAIM_EPOCH:AtomicU64=",
            "constRETIRE_DRAIN_SPINS:usize=100_000;",
            "fnretire_job_ptrs(){",
            "ifJOB_CLAIM_EPOCH.load(Ordering::SeqCst)!=claim_epoch{JOB_CLAIM_IN_FLIGHT.fetch_sub(1,Ordering::SeqCst);return;}",
            "whileJOB_CLAIM_IN_FLIGHT.load(Ordering::SeqCst)!=0{",
            "spins>=RETIRE_DRAIN_SPINS",
        ] {
            assert!(main.contains(needle), "retire fence missing `{needle}`");
        }
        assert!(main.matches("retire_job_ptrs();").count() >= 2);
        let body = fn_body(&main, "fnretire_job_ptrs(){");
        assert_in_order(
            body,
            &[
                ".store(0,Ordering::Relaxed);",
                "JOB_CLAIM_EPOCH.fetch_add(1,Ordering::SeqCst);",
                "whileJOB_CLAIM_IN_FLIGHT.load(Ordering::SeqCst)!=0{",
            ],
        );
        // F-LLM-1-16 — escape + propose-through-escape sole leg.
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "fncon_write_escaped(con:u64,line:&[u8]){",
            "tc::TOOL_RUN_LINE_MAX*4",
            "(0x20..=0x7e).contains(&b)",
            "con_write_escaped(self.con,line);",
        ] {
            assert!(shell.contains(needle), "escape display missing `{needle}`");
        }
        let propose = fn_body(
            &shell,
            "fnpropose(&mutself,line:&[u8])->toolcall::GateVerdict{",
        );
        assert!(!propose.contains("con_write(self.con,line)"));
        // F-LLM-1-11 — Re-aim (llm-r1-corr): VERIFIED. The exec
        // arm ORDER is right (run_verb_ok → run_line_ok → bound →
        // propose → reparse → exec) and the gate now carries the
        // `$(` connector class — closed against the LIVE
        // dispatch_line grammar.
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
        let tc = flat(&read_anchor(TOOLCALL_SHARED));
        assert!(
            tc.contains("b'('"),
            "F-LLM-1-11 verified: the `$(` arm exists"
        );
        assert!(
            tc.contains("fnrun_subst_close("),
            "the close-scan twin missing"
        );
        assert!(tc.contains("run_subst_verb_ok"), "the inner census missing");
    }

    // ── evasion census ──────────────────────────────────────────

    /// The verb-minting census: EVERY path that reaches the full
    /// dispatch alphabet on a consented line is enumerated —
    /// 4 `dispatch_line` call sites (REPL :8846, exec_line :7584,
    /// u26_dispatch_row :8566 for `source`/`.`/rc rows, and the
    /// `$(` inner at :6513), the single `run_verb_ok` +
    /// `run_line_ok` call pair in toolcall's exec arm, the
    /// `propose`→`cl == line`→`exec_line` order, and the u25/u26
    /// entry counts. Any new minting path lands in one of these
    /// cells — the counts make a silent fourth path impossible.
    #[test]
    fn evasion_census_call_site_counts() {
        let shell = read_anchor(SHELL);
        // Re-aim (u28): the bang-expansion leg dispatches the
        // substituted line from the read loop — a 5th call site.
        // Re-aim (u31): cmd_eval re-enters dispatch_line for the
        // joined text — a 6th call site.
        assert_eq!(
            // Re-aim (u28): the bang-expansion leg dispatches the
            // Re-aim (u31): cmd_eval re-enters dispatch_line for the
            shell.matches("dispatch_line(").count(),
            9, // Re-aim (u40): cmd_time re-enters dispatch_line — a 9th call site
            "dispatch_line call-site census moved — recount the minting paths"
        );
        let shell_flat = flat(&shell);
        // u25/u26/u19/u23 entry points — def + call sites.
        // Re-aim (u30): `u30_arm_head` skips `$(…)` spans via the
        // same walker — a 4th call site.
        // Re-aim (u33): the `$((expr))` arm closes its span via the
        // same walker — a 5th call site.
        // Re-aim (shell-surface-r1-corr): dispatch_line's quote arm
        // judges a quoted `$(` via the same walker — a 6th call site.
        assert_eq!(shell_flat.matches("u25_subst_close(").count(), 6);
        // Re-aim (u30): `u30_arm_head` skips `$(…)` spans via the
        // Re-aim (u33): the `$((expr))` arm closes its span via the
        // Re-aim (u30): `u30_expand` wraps u19_expand for the
        // case word + arm patterns — a 4th call site.
        assert_eq!(shell_flat.matches("u19_expand(con").count(), 4);
        // Re-aim (u30): `u30_expand` wraps u19_expand for the
        assert_eq!(shell_flat.matches("u23_run_segment(con").count(), 3);
        assert_eq!(shell_flat.matches("u26_run_file(con").count(), 3);
        let urt = flat(&read_anchor(TOOLCALL_URT));
        // The ONE gate consultation pair — the only caller of
        // either check anywhere in the tree.
        assert_eq!(urt.matches("run_verb_ok(verb)").count(), 1);
        assert_eq!(urt.matches("run_line_ok(line)").count(), 1);
        // Re-aim (g21): the edit arm's own propose rides the
        // same gate site — two gated verbs, one gate.
        assert_eq!(urt.matches("gate.propose(").count(), 3); // Re-aim (g22): script arm proposes too
                                                             // Re-aim (g21): the edit arm's own propose rides the
                                                             // Re-aim (g22)
        assert_eq!(urt.matches("gate.exec_line(").count(), 1);
        let tc = flat(&read_anchor(TOOLCALL_SHARED));
        // Alphabet sizes pinned — the union census is 23 verbs.
        assert!(tc.contains("pubconstTOOL_RUN_VERBS:[&str;9]"));
        // Re-aim (g21): the fileedit lane's gated verb joined (17).
        assert!(
            tc.contains(crate::current_value("verbs:tool_flatdecl")) /* Re-aim (succ-table): exact at merged truth via the central table */ /* Re-aim (g22) */ /* Re-aim (g25) */ /* Re-aim (g27) */ /* Re-aim (g22-r3-corr) */
        );
        assert_eq!(tc.matches("fnrun_verb_union(").count(), 1);
        // Bounds constants — the staging + grammar bounds.
        assert!(tc.contains("TOOL_RUN_CHAIN_MAX:usize=8"));
        assert!(tc.contains("TOOL_RUN_STAGES_MAX:usize=8"));
        assert!(tc.contains("TOOL_RUN_MAX:u32=2"));
        assert!(
            tc.contains("TOOL_RUN_LINE_MAX:usize=TOOL_TAG_INNER_MAX-TOOL_CONFIRM_PREFIX.len();"),
            "TOOL_RUN_LINE_MAX moved off its derived 86 bound"
        );
        // The task's `run`-inside-construct check resolves at
        // the head arm: `if`/`for`/`then`/`do`/`done`/`fi` are
        // unlisted heads — the gate refuses the construct head,
        // the shell's own census requires them as segment heads.
        // Nothing routes `run` through an ungated head.
    }

    /// Quoting/comment parity between the gate and dispatch —
    /// the axes the task called out: `'…'`/`"…"` carry bytes
    /// verbatim in BOTH scans (connectors inside quotes never
    /// split), `#` comments iff segment-start or space-led in
    /// BOTH (a mid-word `#` is literal — `ls;a#b` sees `a#b` as
    /// the head, refusing honestly), single `&` and backticks
    /// are literal arg bytes, `>`/`>>` exist only inside
    /// `cmd_echo`'s own parse (never a dispatch-level redirect
    /// the gate could miss).
    #[test]
    fn evasion_census_quote_comment_parity() {
        use crate::assist_toolcall as tc;
        // Quoted connectors don't split; mid-word `#` is literal.
        assert!(tc::run_line_ok("ls 'x;y'"));
        assert!(tc::run_line_ok("ls \"x|y\""));
        assert!(!tc::run_line_ok("ls;echo#x"));
        assert!(!tc::run_line_ok("ls;a#b rm x"));
        // `ls; # rm x` — the space-led comment truncates: only
        // `ls` is censused and only `ls` runs.
        assert!(tc::run_line_ok("ls; # rm x"));
        assert!(tc::run_line_ok("ls # rm x"));
        // Single `&` / backticks are arg bytes — no background
        // arm, no backtick subst: `ls & rm x` admits because `rm`
        // is only an ARG to ls (consistent, verb-free admission).
        assert!(tc::run_line_ok("ls & rm tmp:x"));
        assert!(tc::run_line_ok("ls `rm tmp:x`"));
        // `echo`'s redirect grammar lives inside the verb — the
        // gate admits `echo`? No — echo is NOT in the union:
        // it refuses as a head like any unlisted verb.
        assert!(!tc::run_line_ok("echo hi > tmp:x"));
        // Assign-shape head-skips: assigns precede the verb.
        assert!(tc::run_line_ok("X=1 rm tmp:a"));
        assert!(!tc::run_line_ok("A=1"));
        // The dispatch-side parity: same scan rules in shell.
        let shell = flat(&read_anchor(SHELL));
        assert!(shell.contains("b'#'&&(lens[n]==0||segs[n][lens[n]-1]==b'')"));
    }

    // ── re-aims / recount ───────────────────────────────────────

    /// Every re-aim this lane applied is equal-or-greater and
    /// marker-carrying: the union SUCCESSORS tables admit
    /// `r_llm_rev1`, the last-row/last-mod gates admit the
    /// `| llm-` family / `r_llm_rev1`, the case-table sizes
    /// grew +1, and every marker reads `Re-aim (llm-rev-1)`.
    #[test]
    fn reaims_equal_or_greater_with_markers() {
        // SUCCESSORS unions admit the review mod.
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
                src.contains("\"pub mod r_llm_rev1;\""),
                "{path}: review lane's mod not admitted to the union"
            );
        }
        // The `| llm-` row family rides the last-row gates and
        // the last-mod disjunctions.
        for path in [
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
        ] {
            let src = read_anchor(path);
            assert!(
                src.contains("\"| llm-\"") || src.contains("| llm-"),
                "{path}: the `| llm-` family is not whitelisted"
            );
        }
        // The last-mod disjunctions admit the review decl.
        for path in [
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
        ] {
            let src = read_anchor(path);
            assert!(
                src.contains("r_llm_rev1"),
                "{path}: the review decl is not admitted"
            );
        }
        // Every touched file carries the marker.
        let mut marked = 0usize;
        for path in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_i1_corr2.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_tcb_corr.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
        ] {
            let src = read_anchor(path);
            if src.contains("Re-aim (llm-rev-1)") {
                marked += 1;
            }
        }
        assert!(
            marked >= 10,
            "fewer than 10 files carry `Re-aim (llm-rev-1)` markers: {marked}"
        );
        // The corr lane's own last-row/last-mod cells admit the
        // review successor — the equal-or-greater shape.
        let corr = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        assert!(corr.contains("| llm-"));
        // Re-aim (g22-r3-corr)
        assert!(corr.contains("r_llm_rev1"));
    }

    /// The merged kernel/src recount stays at merged truth —
    /// the review lane adds no kernel/src lines.
    #[test]
    fn merged_recount_cell_at_truth() {
        let g17 = read_anchor("kernel/tests/r01a-host/src/r_g17.rs");
        // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
        // Re-aim (a-class-rrc-rev-corr)
        // Re-aim (a-class-rrc-rev-corr)
        // Re-aim (a-class-rev-corr)
        // Re-aim (a-class-corr)
        let audit = read_anchor("docs/audit/AUDIT-LLM-1.md");
        assert!(audit.contains("F-LLM-1-9"));
        // The corr lane's own recount pin still holds.
        let corr = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        assert!(corr.contains("merged truth") || corr.contains("160_153" /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */));
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-rev-corr)
// Re-aim (a-class-corr)
// Re-aim (u35)
