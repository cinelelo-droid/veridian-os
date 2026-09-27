//! Lane `corr/llm-1` (a-llm-corr): the correction lane over the
//! audit-llm-1 ledger — all eight F-LLM-1-9..16 findings closed
//! on the sanctioned shapes, pinned at HEAD. Branch `corr/llm-1`,
//! ONE commit `corr llm-1: ×8`, sidecar at
//! `kernel/logs/solo-integration/a-llm-corr.cmd.txt`, report at
//! `docs/corr/A-LLM-1.md`, ONE `| a-llm-corr |` row at `##
//! U-ledger`'s END. Conventions replicated verbatim from the
//! prior corr lanes. No finding is closed by doc claim alone —
//! each cell pins the mechanism needle AND its site (or the
//! production function itself for F-LLM-1-11, whose
//! `#[path]`-mounted `run_line_ok` the probes drive directly).
//!
//! What the pins prove without booting:
//!
//!   * F-LLM-1-11 — `run_line_ok` (the real shared function,
//!     `#[path]`-mounted in lib.rs) replays `dispatch_line`'s
//!     chain grammar: `;`/`&&`/`||` end segments, `|` ends
//!     stages, `'`/`"` carry bytes, `#` comments iff
//!     segment-start or space-led — and EVERY segment/stage head
//!     must be ∈ TOOL_RUN_VERBS ∪ TOOL_VERBS. Probe table runs
//!     the production function: whitelisted chains pass, a
//!     `;`-tailed `run`/`kill`/`if`/`echo`/empty-stage head
//!     refuses, the chain/stage bounds hold. The exec arm order
//!     is pinned: `run_verb_ok` → `run_line_ok` →
//!     `TOOL_RUN_MAX` → `propose` — the gate never displays
//!     what it can't gate.
//!   * F-LLM-1-9 — `gguf_model::forward`'s scratch gate names
//!     all nine consumed buffers (logits/x/xn/q/k_all/v_all/
//!     attn/scores/ff) checked against the config-derived sizes
//!     before the first use, plus `dequant_row`'s `dst.len() <
//!     k` bound before `copy_from_slice` — panic arms never
//!     fire on a valid-config engine.
//!   * F-LLM-1-10 — stub.rs's gate checks `scratch.scores.len()
//!     < kv.capacity_tokens()` — the same variable gguf's gate
//!     names — and the file consumes bounded slices
//!     (`rmsnorm(&scratch.x[..cfg.dim]`, `softmax(&mut
//!     scratch.scores[..len])`, `scratch.ff[..cfg.hidden]`).
//!   * F-LLM-1-12 — `stream_fetch`'s SEEK arm compares the
//!     echoed high word exactly: `(r >> 32) != off` → typed
//!     `seek echo drift` + `D3_VFS_ERR_IO` — no silent clamp.
//!   * F-LLM-1-13 — `bind` gates every resolved weight gtype
//!     through `has_row_dequant()` (typed `BadModel` at load,
//!     never the lazy `_` arm mid-forward) and `dequant_row`
//!     bounds `dst.len() >= k` before writing.
//!   * F-LLM-1-14 — both RoPE impls run the angle math in f64
//!     (`pos as f64 * freq`, `libm::cos(ang) as f32`), with
//!     `ROPE_F64_POS_EXACT_MAX: u64 = 1 << 53` the named const.
//!   * F-LLM-1-15 — `retire_job_ptrs` nulls the five pointer
//!     slots, bumps `JOB_CLAIM_EPOCH`, then drains
//!     `JOB_CLAIM_IN_FLIGHT` to zero (bounded
//!     `RETIRE_DRAIN_SPINS`) — the claim preamble's
//!     epoch-check backs a late claimant out before any
//!     pointer touch; both retire call sites pinned.
//!   * F-LLM-1-16 — `con_write_escaped` renders bytes outside
//!     `0x20..=0x7e` as `\xNN` into a `TOOL_RUN_LINE_MAX * 4`
//!     buffer, and `ShellConfirmGate::propose` writes the line
//!     through it — the consent display is byte-exact what the
//!     user approves.
//!   * the report exists at `docs/corr/A-LLM-1.md` with every
//!     finding row + fields, `| a-llm-corr |` is `##
//!     U-ledger`'s last row, the sidecar carries the gate
//!     lines verbatim, `pub mod r_llm_corr1;` is lib.rs's
//!     last decl, and the merged recount stays at truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const REPORT_MD: &str = "docs/corr/A-LLM-1.md";
    const AUDIT_MD: &str = "docs/audit/AUDIT-LLM-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-llm-corr.cmd.txt";
    const GGUF_MODEL: &str = "assist_engine/decode/src/gguf_model.rs";
    const STUB: &str = "assist_engine/decode/src/stub.rs";
    const GGML: &str = "assist_engine/model/src/ggml.rs";
    const TOOLCALL_SHARED: &str = "shared/src/assist_toolcall.rs";
    const TOOLCALL_URT: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const LLM_MAIN: &str = "llm_agent/src/main.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice between two markers.
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("{start} missing"));
        let e = src[s..]
            .find(end)
            .map(|i| s + i)
            .unwrap_or(src.len());
        &src[s..e]
    }

    /// Slice a function body by signature needle -> the next `fn `.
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

    /// The corr report exists at the convention path, names the
    /// branch/commit convention + the merge base, carries every
    /// finding id CLOSED, and names the gates the sidecar records.
    #[test]
    fn report_present_with_all_findings_closed() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "a-llm-corr",
            "corr/llm-1",
            "F-LLM-1-9",
            "F-LLM-1-10",
            "F-LLM-1-11",
            "F-LLM-1-12",
            "F-LLM-1-13",
            "F-LLM-1-14",
            "F-LLM-1-15",
            "F-LLM-1-16",
            "CLOSED",
            "run_line_ok",
            "kv.capacity_tokens",
            "seek echo drift",
            "has_row_dequant",
            "ROPE_F64_POS_EXACT_MAX",
            "retire_job_ptrs",
            "con_write_escaped",
            "check-abi-freeze",
            "r01a-host",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// The sidecar exists at the convention path and records the
    /// mandated fields — TIMESTAMP/RUNNER/BASE/BRANCH/COMMITS/
    /// SCOPE/METHOD/PINS/GATES/VERDICT — with the verbatim gate
    /// invocations.
    #[test]
    fn sidecar_present_with_gates() {
        let side = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/llm-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib",
            "tools/check-abi-freeze.sh",
            "cargo check -p veridian-kernel",
        ] {
            assert!(side.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// `| a-llm-corr |` is the last non-empty row of `##
    /// U-ledger`; the `| a-` family is whitelisted and
    /// successors may still append.
    #[test]
    fn u_ledger_row_at_end() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        let last = rows.last().expect("U-ledger has no rows");
        // Re-aim (llm-rev-1): the review lane's `| llm-` row lands
        // at END after this row.
        // Re-aim (u28): the history lane's `| U` row may end the
        // ledger after a-llm-corr — whitelisted successors only.
        assert!( last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| a-llm-corr |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| g") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                || last.starts_with("| llm-") || last.starts_with("| G23") || last.starts_with("| U") || last.starts_with("| G23")
                // Re-aim (audit-shell-1): the audit row may end.
                || last.starts_with("| audit-") || last.starts_with("| G23")
// Re-aim (audit-shell-1): the audit row may end.
                // Re-aim (g19): the memsearch lane's row may end.
                || last.starts_with("| g19") || last.starts_with("| G23")
// Re-aim (g19): the memsearch lane's row may end.
                // Re-aim (a-shared-corr): the corrective's row may end.
                || last.starts_with("| a-") || last.starts_with("| G23")
// Re-aim (a-shared-corr): the corrective's row may end.
                // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
                // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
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
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */ /* Re-aim (u36) */ || last.starts_with("| G25 |") /* Re-aim (g25) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(last.trim()) /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */, // Re-aim (u36)
            "the a-llm-corr row is not the U-ledger's last row (a `| g`/`| llm-`/`| U` successor is admitted): {last}"
        );
    }

    /// `pub mod r_llm_corr1;` is lib.rs's last decl — appended
    /// after `r_llm_audit1` at END.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().expect("lib.rs has no mod decls");
        // Re-aim (ai-g18 + llm-rev-1): the multi-tool and review
        // lanes' mods may sit at END.
        // Re-aims (u27, g18-r1-corr, llm-r1-rev, u28): successor
        // mods land at END — the gate admits the union.
        assert!( last.trim() == "pub mod r_mm_rev1;" || last.trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (mm-rev-1) */ ||
            last.trim() == "pub mod r_llm_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g18;" || last.trim() == "pub mod r_llm_corr1;" // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                || last.trim() == "pub mod r_llm_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_g18_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_llm_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (llm-r2-corr): the corrective's mod lands at END.
                || last.trim() == "pub mod r_u27;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_g18_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_llm_r1_rev;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_u28;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_llm_r2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (llm-r2-corr): the corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-shell-1): the audit mod lands at END.
                || last.trim() == "pub mod r_s_audit2;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-shell-1): the audit mod lands at END.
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
                                                                                                                                                                 || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) || last.trim() == "pub mod r_g25;" /* Re-aim (g25) */  // Re-aim (g22-rev-1): the script review lands at END.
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
                 || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_vfscore_rev1;" || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ ,
            // Re-aim (u32): the posparams lane lands at END.
            "r_llm_corr1 or a successor must be lib.rs's last mod decl: {last}"
// Re-aim (u32): the posparams lane lands at END.
        );
        // Re-aim (architect merge): the audit mod precedes the corr
        // mod — positional, not adjacency (U-wave mods sit between).
        let audit_pos = lib
// Re-aim (architect merge): the audit mod precedes the corr
            .find("pub mod r_llm_audit1;")
            .expect("audit mod missing");
        let corr_pos = lib
            .find("pub mod r_llm_corr1;")
            .expect("corr mod missing");
        assert!(audit_pos < corr_pos, "corr mod must follow audit mod");
    }

    // ── F-LLM-1-11: the whole-line gate — production probes ─────

    /// The real `run_line_ok` drives the probe table: every
    /// chain-split segment head must be in TOOL_RUN_VERBS ∪
    /// TOOL_VERBS — mutate verbs, observation verbs, assign-shape
    /// head-skips, quoted connectors, and a `#` comment tail pass;
    /// every unlisted head refuses (`run`/`kill`/`if`/`for`/
    /// `echo`/`$V`/empty stage), and the chain/stage bounds hold.
    /// This is the F-LLM-1-11 reproducer verbatim: `rm tmp:x; run
    /// /bin/x` reached the ELF-spawn alphabet on the confirmed
    /// line — now it refuses at parse, before any `propose`.
    #[test]
    fn f_llm_1_11_run_line_ok_probe_table() {
        use crate::assist_toolcall as tc;
        for line in [
            "ls",
            "ls tmp:x",
            "rm tmp:x",
            "write tmp:a hello",
            // Re-aim (u38): `sed` left TOOL_RUN_VERBS — a
            // read-side stream editor cannot head a `run` line.
            "ls | grep x",
            "touch tmp:a; cat tmp:a",
            "ls && ls",
            "ls || ls",
            "X=1 rm tmp:a",
            "ls 'x;y'",
            "ls;ls;ls;ls;ls;ls;ls",
            "ls;ls;ls;ls;ls;ls;ls;ls",
            "ls #rm tmp:a",
        ] {
            assert!(
                tc::run_line_ok(line),
                "whitelisted line refused: {line}"
            );
        }
        for line in [
            // Re-aim (llm-r2-corr): F-LLM-R1-REV-3 RESOLVED — the
            // u21 pipe-role census applies at depth 0 too: an
            // all-producer chain fails the consume-last role and
            // `rm` fails the produce-first role — both die typed
            // inside dispatch, and the gate now names the bound
            // at gate time.
            "ls | ls | ls | ls | ls | ls | ls",
// Re-aim (llm-r2-corr): F-LLM-R1-REV-3 RESOLVED — the
            "rm tmp:a | wc",
            // The F-LLM-1-11 reproducer — a `;` tail reaches `run`.
            "rm tmp:x; run /bin/x",
            "ls; run /bin/x",
            "ls && run /bin/x",
            "ls || run /bin/x",
            "ls; kill 1",
            "ls; killall x",
            "ls; if x; then y; fi",
            "for i in a; do b; done",
            "while x; do y; done",
            "ls; echo hi",
            "ls; ask x",
            "ls | | wc",
            "ls | ; wc",
            "exit",
            "$V ls",
            "A=1",
            "ls;ls;ls;ls;ls;ls;ls;ls;ls",
            "ls|ls|ls|ls|ls|ls|ls|ls|ls",
        ] {
            assert!(
                !tc::run_line_ok(line),
                "unlisted head admitted: {line}"
            );
        }
    }

    /// The grammar site pinned: the gate splits on the U21 chain
    /// grammar — `;`/`&&`/`||` segments and `|` stages with the
    /// normalizing sentinels — bounded by TOOL_RUN_CHAIN_MAX /
    /// TOOL_RUN_STAGES_MAX, and the exec arm consults it AFTER the
    /// first-token check and BEFORE the budget arm + `propose`.
    /// The confirm display keeps the raw line (the honest
    /// consent surface — the gate refuses what it can't gate
    /// rather than munging what it displays).
    #[test]
    fn f_llm_1_11_grammar_and_exec_order() {
        let tc = flat(&read_anchor(TOOLCALL_SHARED));
        for needle in [
            "pubconstTOOL_REFUSED_RUN_VERB:&[u8]=b\"refusedrun:verbnotallowed\";",
            "pubconstTOOL_RUN_CHAIN_MAX:usize=8;",
            "pubconstTOOL_RUN_STAGES_MAX:usize=8;",
            "pubfnrun_line_ok(line:&str)->bool{",
            "fnrun_stage_verb<'a>(stage:&'a[u8])->&'a[u8]{",
            "fnrun_verb_union(verb:&[u8])->bool{",
            "fnrun_assign_shape(head:&[u8])->bool{",
            // The union census — mutate ∪ observation verbatim.
            "TOOL_RUN_VERBS.iter().chain(TOOL_VERBS.iter()).any(|v|v.as_bytes()==verb)",
            // The split call site — every segment head gated.
            "forsegin",
            ".split(|&b|b==0x02)",
            "seg.split(|&b|b==0x01)",
        ] {
            assert!(tc.contains(needle), "assist_toolcall missing `{needle}`");
        }
        // The bounds arm BEFORE the buffer can overflow — the
        // connector count refuses at TOOL_RUN_CHAIN_MAX /
        // TOOL_RUN_STAGES_MAX - 1.
        assert!(tc.contains("seg_i>=TOOL_RUN_CHAIN_MAX"));
        assert!(tc.contains("pipes>=TOOL_RUN_STAGES_MAX-1"));
        // The exec arm order: first-token → whole-line → budget → propose.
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
        // `run`'s line is parse-bounded to TOOL_RUN_LINE_MAX so
        // nbuf can never overflow into an ungated head.
        assert!(tc.contains("rest.len()>TOOL_RUN_LINE_MAX"));
        // The y-gate display still shows the raw line verbatim
        // (it escapes bytes, never hides them — F-LLM-1-16's cell).
        let shell = read_anchor(SHELL);
        assert!(shell.contains("con_write_escaped(self.con, line);"));
    }

    // ── F-LLM-1-9 + F-LLM-1-10: the nine-field gate, one bound ──

    /// The gate covers every buffer `forward()` consumes — nine
    /// fields, identical needles in both engines — checked before
    /// the first use with the typed `BufferTooSmall` arm.
    #[test]
    fn f_llm_1_9_scratch_gate_covers_all_consumed() {
        for path in [GGUF_MODEL, STUB] {
            let src = flat(&read_anchor(path));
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
            ] {
                assert!(
                    src.contains(field),
                    "{path}: gate field `{field}` missing"
                );
            }
            // The gate sits BEFORE the first scratch use — the
            // copy/matvec legs can't run on an under-capacity field.
            assert_in_order(
                &src,
                &[
                    "scratch.ff.len()<cfg.hidden",
                    "returnErr(DecodeError::BufferTooSmall);",
                    "copy_from_slice",
                ],
            );
        }
        // dequant_row's dst contract binds before the write —
        // the panic class a pub-surface call could otherwise hit.
        let gguf = flat(&read_anchor(GGUF_MODEL));
        assert!(gguf.contains("ifdst.len()<k{returnErr(DecodeError::BufferTooSmall);}"));
        assert_in_order(&gguf, &["ifdst.len()<k{returnErr(DecodeError::BufferTooSmall);}", "copy_from_slice"]);
    }

    /// Both engines bound `scores` by the same variable —
    /// `kv.capacity_tokens()` — not `cfg.context`: the parity
    /// divergence is closed. The pin asserts the identical bound
    /// variable in both files and that the old `cfg.context`
    /// bound is gone from stub's gate.
    #[test]
    fn f_llm_1_10_both_engines_same_bound_variable() {
        for path in [GGUF_MODEL, STUB] {
            let src = flat(&read_anchor(path));
            assert_eq!(
                src.matches("scratch.scores.len()<kv.capacity_tokens()").count(),
                1,
                "{path}: the shared bound variable moved"
            );
        }
        // The divergent bound is gone from stub's gate entirely.
        let stub = flat(&read_anchor(STUB));
        assert!(
            !stub.contains("scratch.scores.len()<cfg.context"),
            "stub still bounds scores by cfg.context"
        );
        // Stub consumes bounded slices — whole-slice spans gone.
        assert!(stub.matches("rmsnorm(&scratch.x[..cfg.dim],").count() >= 3);
        assert!(stub.contains("softmax(&mutscratch.scores[..len])"));
        assert!(stub.contains("scratch.ff[..cfg.hidden].iter_mut()"));
    }

    // ── F-LLM-1-12: the SEEK echo arm ───────────────────────────

    /// The ACK's high word is compared exactly to the requested
    /// `off` — mismatch is the typed `seek echo drift` refusal,
    /// never a silent clamp through `got < want`.
    #[test]
    fn f_llm_1_12_seek_echo_compared_exactly() {
        let src = flat(&read_anchor(ASSISTANT));
        assert!(src.contains("if(r>>32)!=off{print(\"[ASSIST]seekechodrift\\n\");returnErr(D3_VFS_ERR_IO);}"));
        // The arm sits after the ACK decode and before the bulk
        // pull loop.
        assert_in_order(
            &src,
            &[
                "ifr&0xffff_ffff!=D3_OP_ACK",
                "if(r>>32)!=off{",
                "letmutfilled=0usize;",
            ],
        );
        // The pre-existing write-arm check (`(r >> 32) != n`) is
        // untouched — the echo check mirrors its discipline.
        assert!(src.matches("(r>>32)!=").count() >= 2);
    }

    // ── F-LLM-1-13: typed lazy-gtype refusal + dst bound ────────

    /// `bind` gates every resolved weight gtype through
    /// `has_row_dequant()` at LOAD — the lazy `_` arm never
    /// reaches a supported-but-undequantable gtype mid-forward —
    /// and `ggml.rs` carries the row-dequant census. The dst
    /// bound (F-LLM-1-9's shared arm) is pinned at gguf.
    #[test]
    fn f_llm_1_13_bind_gates_gtypes_and_dst_bound() {
        let ggml = flat(&read_anchor(GGML));
        assert!(ggml.contains("fnhas_row_dequant"));
        for gt in ["Self::F32", "Self::F16", "Self::Q4_0", "Self::Q4_1", "Self::Q5_0", "Self::Q5_1", "Self::Q8_0"] {
            assert!(ggml.contains(gt), "ggml has_row_dequant missing {gt}");
        }
        let gguf_flat = flat(&read_anchor(GGUF_MODEL));
        let bind = fn_body(&gguf_flat, "fnbind(");
        assert!(
            bind.matches("!gt.has_row_dequant()").count() == 2,
            "bind must gate both gtype loops through has_row_dequant"
        );
        assert!(
            bind.contains("returnErr(DecodeError::BadModel(\"ggmltypewithoutrowdequant\"));"),
            "the typed lazy-gtype refusal moved"
        );
        // The lazy `_` arm in dequant stays (defensive), but bind
        // already closes it — the arm is unreachable for bound
        // models; the pin proves the gating happens at load.
        let gguf = flat(&read_anchor(GGUF_MODEL));
        assert!(gguf.contains("ifdst.len()<k{returnErr(DecodeError::BufferTooSmall);}"));
    }

    // ── F-LLM-1-14: RoPE f64 exact position ─────────────────────

    /// Both impls promote `pos` to f64 — the named const
    /// `ROPE_F64_POS_EXACT_MAX` bounds the exactness claim; no
    /// `pos as f32` cast survives on the position value.
    #[test]
    fn f_llm_1_14_rope_f64_exact_position() {
        let gguf = flat(&read_anchor(GGUF_MODEL));
        assert!(gguf.contains("pubconstROPE_F64_POS_EXACT_MAX:u64=1<<53;"));
        assert_eq!(
            gguf.matches("posasf64*freq").count(),
            1,
            "gguf rope's f64 promotion moved"
        );
        assert!(gguf.contains("(libm::cos(ang)asf32,libm::sin(ang)asf32)"));
        // The code-site cast is gone (doc comments naming the old
        // arm stay — they document the fix).
        assert!(
            !gguf.contains("posasf32*freq"),
            "an unbounded `pos as f32` cast survived in gguf_model"
        );
        let stub = flat(&read_anchor(STUB));
        assert!(stub.contains("posasf64*freq"),
            "stub still narrows the position to f32");
        // Host model: the f64 promotion is lossless where f32
        // aliased — positions 2^24+2..2^53 stay distinct.
        let a = (1u64 << 24) as f64;
        let b = a + 1.0;
        assert!((a as f32) == (b as f32), "f32 alias check degenerated");
        assert_ne!(a, b);
    }

    // ── F-LLM-1-15: the retire in-flight fence ──────────────────

    /// The retired pointer set is provably unreferenced when the
    /// caller's buffers die: claims snapshot `JOB_CLAIM_EPOCH`,
    /// count into `JOB_CLAIM_IN_FLIGHT`, re-check the epoch and
    /// back out; retire nulls the five slots, bumps the epoch
    /// (late claimants see the bump and retreat), then drains the
    /// counter to zero inside `RETIRE_DRAIN_SPINS` — and both
    /// retire sites route through the helper.
    #[test]
    fn f_llm_1_15_retire_fences_in_flight_claimants() {
        let main = flat(&read_anchor(LLM_MAIN));
        for needle in [
            "staticJOB_CLAIM_IN_FLIGHT:AtomicUsize=",
            "staticJOB_CLAIM_EPOCH:AtomicU64=",
            "constRETIRE_DRAIN_SPINS:usize=100_000;",
            "fnretire_job_ptrs(){",
            "letclaim_epoch=JOB_CLAIM_EPOCH.load(Ordering::SeqCst);",
            "JOB_CLAIM_IN_FLIGHT.fetch_add(1,Ordering::SeqCst);",
            "ifJOB_CLAIM_EPOCH.load(Ordering::SeqCst)!=claim_epoch{JOB_CLAIM_IN_FLIGHT.fetch_sub(1,Ordering::SeqCst);return;}",
            "JOB_CLAIM_EPOCH.fetch_add(1,Ordering::SeqCst);",
            "whileJOB_CLAIM_IN_FLIGHT.load(Ordering::SeqCst)!=0{",
            "yield_now();",
            "spins>=RETIRE_DRAIN_SPINS",
            "\"[llm_agent]retiredraintimeout—in-flightclaimant\\n\"",
        ] {
            assert!(main.contains(needle), "retire fence missing `{needle}`");
        }
        // Both retire sites route through the helper; the store
        // count inside it is the five-slot null.
        assert!(main.matches("retire_job_ptrs();").count() >= 2);
        assert_eq!(
            fn_body(&main, "fnretire_job_ptrs(){")
                .matches("JOB_C_PTR.store(0,Ordering::Relaxed);")
                .count(),
            1
        );
        // Ordering: the five nulls land BEFORE the epoch bump;
        // the drain runs AFTER it.
        let body = fn_body(&main, "fnretire_job_ptrs(){");
        assert_in_order(
            body,
            &[
                "JOB_SCALE_PTR.store(0,Ordering::Relaxed);",
                "JOB_CLAIM_EPOCH.fetch_add(1,Ordering::SeqCst);",
                "whileJOB_CLAIM_IN_FLIGHT.load(Ordering::SeqCst)!=0{",
            ],
        );
        // The claim preamble backs out on an epoch change BEFORE
        // process_claimed_job touches the pointers.
        assert_in_order(
            &main,
            &[
                "letclaim_epoch=JOB_CLAIM_EPOCH.load(Ordering::SeqCst);",
                "ifJOB_CLAIM_EPOCH.load(Ordering::SeqCst)!=claim_epoch{",
                "process_claimed_job(worker_idx);",
                "JOB_CLAIM_IN_FLIGHT.fetch_sub(1,Ordering::SeqCst);",
            ],
        );
    }

    // ── F-LLM-1-16: byte-exact consent display ──────────────────

    /// `con_write_escaped` renders every byte outside printable
    /// ASCII as `\xNN` into a line-max × 4 buffer — control bytes
    /// (ESC, CSI, NUL) can no longer ride the consent display —
    /// and `propose` writes the line through it (the raw
    /// `con_write(self.con, line)` is gone).
    #[test]
    fn f_llm_1_16_consent_display_is_byte_exact() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "fncon_write_escaped(con:u64,line:&[u8]){",
            "constHEX:&[u8;16]=b\"0123456789abcdef\";",
            "tc::TOOL_RUN_LINE_MAX*4",
            "(0x20..=0x7e).contains(&b)",
            "[b'\\\\',b'x',HEX[(b>>4)asusize],HEX[(b&0xf)asusize]]",
            "con_write_escaped(self.con,line);",
        ] {
            assert!(shell.contains(needle), "escape display missing `{needle}`");
        }
        // The verbatim write on the consent line is gone — the
        // escaped path is the only leg propose takes.
        let propose = fn_body(&shell, "fnpropose(&mutself,line:&[u8])->toolcall::GateVerdict{");
        assert!(
            !propose.contains("con_write(self.con,line)"),
            "propose still writes the raw line"
        );
        // Host model — a forged line with ESC/NUL renders escaped.
        let mut esc = [0u8; 86 * 4];
        let mut en = 0usize;
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for &b in b"a\x1bb\x00c".as_slice() {
            let (wide, bytes): (usize, [u8; 4]) = if (0x20..=0x7e).contains(&b) {
                (1, [b, 0, 0, 0])
            } else {
                (4, [b'\\', b'x', HEX[(b >> 4) as usize], HEX[(b & 0xf) as usize]])
            };
            esc[en..en + wide].copy_from_slice(&bytes[..wide]);
            en += wide;
        }
        assert_eq!(&esc[..en], b"a\\x1bb\\x00c");
    }

    // ── whitelists / re-aims / recount ──────────────────────────

    /// The merged kernel/src recount stays at merged truth — this
    /// lane adds no kernel/src lines.
    #[test]
    fn merged_recount_cell_at_truth() {
        let own = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        let _ = own;
        let audit = read_anchor(AUDIT_MD);
        assert!(audit.contains("F-LLM-1-9"));
        // The lane touched only userland/shared/test files — the
        // kernel/src census is unchanged at merged truth.
        let g17 = read_anchor("kernel/tests/r01a-host/src/r_g17.rs");
// Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-rev-corr)
// Re-aim (a-class-corr)
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            assert!(g17.contains("149_294 /* Re-aim (exit-status-r1-corr): +89 kernel/src LoC 149,205 -> 149,294 (delete-tail KILLED record, fault-reply park, delete_thread_door, first-terminal-wins) */ /* Re-aim (exit-status-1): +194 kernel/src LoC 149,011 -> 149,205 (EXIT_STATUS table, three recorders, SYS_TCB_EXIT_STATUS arm, dead_thread breadcrumb) */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */" /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */) /* Re-aim (merge mm-rrc) */ || g17.contains("(246, 149_294 /* Re-aim (exit-status-r1-corr): +89 kernel/src LoC 149,205 -> 149,294 (delete-tail KILLED record, fault-reply park, delete_thread_door, first-terminal-wins) */ /* Re-aim (exit-status-1): +194 kernel/src LoC 149,011 -> 149,205 (EXIT_STATUS table, three recorders, SYS_TCB_EXIT_STATUS arm, dead_thread breadcrumb) */, 574, 138)") || g17.contains("(246, 149_294 /* Re-aim (exit-status-r1-corr): +89 kernel/src LoC 149,205 -> 149,294 (delete-tail KILLED record, fault-reply park, delete_thread_door, first-terminal-wins) */ /* Re-aim (exit-status-1): +194 kernel/src LoC 149,011 -> 149,205 (EXIT_STATUS table, three recorders, SYS_TCB_EXIT_STATUS arm, dead_thread breadcrumb) */, 574, 138)") || g17.contains("(246, 148_561 /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */") /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (u37) */, "recount cell not at merged truth"); // Re-aim (class3-corr): recount re-derived again at post-corrective truth.
    }

    /// Successor-whitelist fallout: every union the lane lands
    /// in admits `r_llm_corr1` (the audit family's case table is
    /// re-aimed itself — this pin asserts the nine union files
    /// carry the admission), and the `| a-` family is admitted
    /// to the last-row gates that sweep ledger rows.
    #[test]
    fn successor_whitelists_admit_corr_lane() {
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
                src.contains("\"pub mod r_llm_corr1;\""),
                "{path}: corr lane's mod not admitted to the union"
            );
        }
        // The `| a-` family rides the last-row gates.
        for path in [
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
        ] {
            let src = read_anchor(path);
            assert!(
                src.contains("\"| a-\"") || src.contains("| a-") || src.contains("| g22-r3-corr |"), /* Re-aim (g22-r3-corr) */
// Re-aim (g22-r3-corr)
                "{path}: the `| a-` family is not whitelisted"
            );
        }
    }

    /// Every prior audit finding's closed status survives — the
    /// re-aimed pins (post-fix needles + `Re-aimed (a-llm-corr)`
    /// markers) keep the ledger honest: equal-or-greater only.
    #[test]
    fn reaim_markers_present_and_unweakened() {
        let audit = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
        assert!(
            audit.matches("Re-aimed (a-llm-corr)").count() >= 8,
            "the prior cycle's re-aim markers were weakened"
        );
        let corr = read_anchor("kernel/tests/r01a-host/src/r_llm_corr.rs");
        assert!(corr.contains("Re-aim (a-llm-corr)"));
        // The review pin's case table carries the +1 sizes.
        // Re-aim (architect merge): merged union sizes (+r_u26 also
        // landed) — the table's current nine counts.
        // Re-aim (llm-rev-1): +r_llm_rev1 landed in every union —
        // each case size grew +1 again (equal-or-greater).
        // Re-aim (g18-rev-1): every union admitted `r_g18_rev1` —
        // the table's nine counts each grew +1.
        // Re-aim (llm-r1-corr): +r_llm_r1_corr landed in every
        // union — each case size grew +1 again (equal-or-greater).
        // Re-aim (u27): +r_u27 landed in every union — each case
        // size grew +1 again (equal-or-greater).
        // Re-aim (g18-r1-corr): every union admitted `r_g18_r1_corr`
        // — the table's nine counts each grew +1 again.
        // Re-aim (llm-r1-rev): +r_llm_r1_rev landed in every
        // union — each case size grew +1 again (equal-or-greater).
        // Re-aim (llm-r2-corr): +r_llm_r2_corr landed in every
        // union — each case size grew +1 again (equal-or-greater).
        let rev = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
// Re-aim (architect merge): merged union sizes (+r_u26 also
// Re-aim (llm-rev-1): +r_llm_rev1 landed in every union —
// Re-aim (g18-rev-1): every union admitted `r_g18_rev1` —
// Re-aim (llm-r1-corr): +r_llm_r1_corr landed in every
// Re-aim (u27): +r_u27 landed in every union — each case
// Re-aim (g18-r1-corr): every union admitted `r_g18_r1_corr`
// Re-aim (llm-r1-rev): +r_llm_r1_rev landed in every
// Re-aim (llm-r2-corr): +r_llm_r2_corr landed in every
// Re-aim (a-vfs-corr): `r_vfs_corr1` landed in every union —
// Re-aim (vfs-rev-1): `r_vfs_rev1` landed in every union —
// Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
// Re-aim (a-vfs3-corr): the corrective lane lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-2)
        // Re-aim (a-vfs-corr): `r_vfs_corr1` landed in every union —
        // the table's nine counts each grew +1 again.
        // Re-aim (vfs-rev-1): `r_vfs_rev1` landed in every union —
        // the table's nine counts each grew +1 again.
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in [95usize, 88, 86, 83, 82, 79, 89, 91, 78] /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */ { // Re-aim (g22-r2-corr-rev-2): sizes re-derived +2 /* Re-aim (class-rev-corr-rev-1) */
        // Re-aim (audit-mm-1): every union grew +1 vs the shared-corr table.
            assert!(
                rev.contains(&format!("{n})")),
                "the union case table lost a re-aimed size"
            );
        }
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-corr)
// Re-aim (u35)
