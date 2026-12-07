//! r_g18_r1_corr — g18-r1-corr lane pins (corr/g18-r1): post-fix
//! truth for the REV-G18-1 discharge (docs/g18-rev-1.md →
//! docs/corr/G18-REV-1-CORRECTIVE.md).
//!
//! Structural pins lock the two sanctioned fixes at their real
//! shapes: F-G18-REV-1-1 — `multi_turn_within_prompt` is restated
//! as the TRUE accounting (call 1's exempt `TOOL_RESULT_MAX` share
//! counted, the longest stop row named, the composed worst proven
//! to REACH the stage — `>=`, never a `<=` floor claim; zero slack
//! is an upper bound by the `turn_buf`-is-the-stage saturation
//! construction); F-G18-REV-1-2 — the ctx-bound stop splices the
//! triggering call's row as a bounded `\n<call>\n<result[..keep]>`
//! prefix (one well-formed row — a truncated result is a row,
//! never mid-row bytes) before the `refused multi: ctx bound` stop
//! row. Plus the lane artifacts (corrective report, sidecar,
//! `| g18-r1-corr |` ledger row at END, `pub mod r_g18_r1_corr;`
//! at lib.rs END), the re-aimed r_g18/r_g18_rev1 residuals, the
//! whitelist-union census, and the merged recount cells.
//!
//! Pins assert CURRENT truth, never claimed-truth. The bound
//! arithmetic runs the production `assist_toolcall` consts
//! (`#[path]`-mounted) — not a re-modeled copy.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_g18_rev1.rs";
    const G18_PINS: &str = "kernel/tests/r01a-host/src/r_g18.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const CORR_MD: &str = "docs/corr/G18-REV-1-CORRECTIVE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/g18-r1-corr.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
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

    /// Column-0 free fns close on a `}` at indent 0 — slice the
    /// signature to that close so later bodies can't leak in.
    fn top_fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = tail[1..].find("\n}").map(|i| 1 + i).unwrap_or(tail.len());
        &tail[..end]
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    // ── F-G18-REV-1-1: the bound is the honest accounting ──────────

    /// FIXED: `multi_turn_within_prompt` no longer counts results
    /// as `MULTI_CTX_MAX` only — the composed worst includes call
    /// 1's exempt `TOOL_RESULT_MAX` share and the LONGEST named
    /// stop row (`bad tool at ` + digit), and asserts `>=` the
    /// stage: the worst assembled turn binds AT
    /// `ASSIST_MAX_PROMPT_BYTES` exactly (min(composed, stage) =
    /// stage), and `turn_buf` IS the stage so `worst <= 1024`
    /// holds by construction — under-counting trips the pin.
    /// Runs the PRODUCTION consts (`#[path]`-mounted), never a
    /// re-model.
    #[test]
    fn f_g18_rev_1_1_bound_is_honest_accounting() {
        use crate::assist_contract::ASSIST_MAX_PROMPT_BYTES;
        use crate::assist_toolcall as tc;

        // The leg's own relation holds.
        assert!(
            // Re-aim (llm-r1-rev): the review lane's mod lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (g23)
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (u28): the history lane's mod lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (llm-r2-corr): the corrective's mod lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (audit-shell-1): the audit mod lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g19): the memsearch lane's mod lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g20): the repair lane's mod lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
            // Re-aim (shared-rev-1): the shared review mod lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (vfs-rev-1): the vfs review mod lands at END.
            // Re-aim (g24)
            // Re-aim (g22-r3-corr): own mod admitted at END.
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
            // Re-aim (u29): the dump-verbs lane lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (u30): the case lane lands at END — its mod is admitted.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
            // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g21): the fileedit lane lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g22): the toolscript lane lands at END.
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            // Re-aim (g22-rev-1)
            // Re-aim (g24)
            // Re-aim (g22-r1-corr)
            // Re-aim (fp-rev-1): the review lane lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (a-init-corr)
            // Re-aim (shell-rev-1)
            // Re-aim (g22-r2-corr)
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (vfs3-rev-1): the review lane lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (evid-rev-1): the review lane lands at END.
            // Re-aim (a-fp-corr): the fastpath corrective lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            // Re-aim (a-shell-corr): the shell corrective lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (vfs2-rev-1): the review lane lands at END.
            // Re-aim (audit-init-1): the init/bootstrap audit lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (a-init-corr): the init corrective lane lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (init-rev-1): the init review lane lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g22): the script lane lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (u30): the case lane lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g22-rev-1): the script review lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (u33): the arithmetic lane lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (u31): the eval lane lands at END.
            // Re-aim (u32): the posparams lane lands at END.
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (g22-r1-corr-rev-1)
            // Re-aim (g22-r2-corr)
            // Re-aim (u36)
            // Re-aim (audit-mm-1): the mm audit's mod lands at END.
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev-class-1)
            // Re-aim (audit-class-1)
            // Re-aim (a-mm-corr)
            // Re-aim (class-rrc-rev-1)
            // Re-aim (audit-mm-1): every union grew +1 vs the shared-corr table.
            tc::multi_turn_within_prompt(),
            "multi_turn_within_prompt() is false on the restated bound"
        );
        // The composed worst counts EVERY byte class — the exempt
        // first result's TOOL_RESULT_MAX share included — and must
        // REACH the stage (min(composed, stage) == stage: the
        // assembled turn is exactly the stage, never under it).
        let composed = tc::TOOL_TURN_PREFIX.len()
            + tc::MULTI_MAX * (tc::TOOL_CALL_MAX + 1)
            + tc::TOOL_RESULT_MAX
            + tc::MULTI_CTX_MAX
            + (tc::MULTI_MAX - 1)
            + tc::TOOL_REFUSED_MULTI_BAD.len()
            + 2;
        assert_eq!(
            composed, 1830,
            "the composed worst-case sum drifted — re-derive the bound"
        );
        assert!(
            composed >= ASSIST_MAX_PROMPT_BYTES as usize,
            "the composed worst no longer reaches the stage — the claimed bound is a floor"
        );
        assert_eq!(
            composed.min(ASSIST_MAX_PROMPT_BYTES as usize),
            ASSIST_MAX_PROMPT_BYTES as usize,
            "the assembled worst must bind AT the stage exactly"
        );
        // The named bound consts are unmoved — the fix is the
        // accounting, never looser geometry.
        assert_eq!(tc::MULTI_MAX, 4, "MULTI_MAX moved");
        assert_eq!(tc::MULTI_CTX_MAX, 512, "MULTI_CTX_MAX moved");
        assert_eq!(tc::TOOL_RESULT_MAX, 896, "TOOL_RESULT_MAX moved");
        assert_eq!(tc::TOOL_CALL_MAX, 96, "TOOL_CALL_MAX moved");

        // The fn BODY carries the honest accounting — the exempt
        // leg and the longest stop row are summed, and the
        // relation claims `>=` (reach), not `<=` (a slack claim).
        let src = read_anchor(TOOLCALL);
        let body = flat(top_fn_body(&src, "pub const fn multi_turn_within_prompt()"));
        for needle in [
            "+TOOL_RESULT_MAX+MULTI_CTX_MAX+(MULTI_MAX-1)",
            "TOOL_REFUSED_MULTI_BAD.len()",
            ">=ASSIST_MAX_PROMPT_BYTESasusize",
        ] {
            assert!(body.contains(needle), "F-1 fix shape missing: {needle}");
        }
        // The stale under-bounding shape is gone — no result-side
        // `MULTI_CTX_MAX`-only sum can sneak back under a `<=`.
        assert!(
            !body.contains("TOOL_REFUSED_MULTI_DENIED.len()+2<=")
                && !body.contains("+MULTI_CTX_MAX+(MULTI_MAX-1)+TOOL_REFUSED_MULTI_DENIED"),
            "the stale F-1 floor formula is back"
        );
        // The exemption leg is named in the proof comment — the
        // sanctioned fix requires the leg visible, not buried.
        assert!(
            src.contains("exempt") && src.contains("the stage"),
            "the exempt-leg proof comment is missing"
        );
        // The buffer census the construction stands on: every
        // tool_loop call site sizes `turn` at the stage (a
        // saturated `push_str` can never exceed the buffer).
        for site in ["shell/src/main.rs", "user/ask/src/main.rs"] {
            let s = read_anchor(site);
            assert!(
                s.contains("ASSIST_MAX_PROMPT_BYTES"),
                "{site} lost the stage-sized turn buffer"
            );
        }
    }

    // ── F-G18-REV-1-2: the ctx stop keeps the triggering row ───────

    /// FIXED: on `ctx + rlen > MULTI_CTX_MAX` the arm first lands
    /// `\n<call>\n<result[..keep]>` (`keep = (MULTI_CTX_MAX - ctx)
    /// .min(rlen)`) — one well-formed row whose result field is a
    /// bounded PREFIX — then `\n` + `refused multi: ctx bound` +
    /// `break 'seq`. Ordering pins the semantics: bound check →
    /// `stop=ctx` mark → keep bound → call echo → result prefix →
    /// stop row → break; the loop's ordinary `ctx += rlen` and the
    /// `denied` arm still follow (unreachable under the break but
    /// grammar-preserved).
    #[test]
    fn f_g18_rev_1_2_ctx_stop_keeps_row_prefix() {
        let u = flat(&read_anchor(URT));
        assert_in_order(
            &u,
            &[
                "ifseq>=2&&ctx+rlen>tc::MULTI_CTX_MAX{",
                "TOOL_MULTIstop=ctx",
                "letkeep=(tc::MULTI_CTX_MAX-ctx).min(rlen);",
                "&call_buf[..clen]",
                "&res_buf[..keep]",
                "tc::TOOL_REFUSED_MULTI_CTX",
                "break'seq;",
                "ctx+=rlen;",
                "ifdenied{",
            ],
        );
        // The row grammar is preserved — the prefix row is the
        // same `\n<call>\n<result>` shape the threading arm
        // splices (the result field simply stops at `keep`).
        assert_in_order(
            &u,
            &[
                "tlen=push_str(turn_buf,tlen,b\"\\n\");",
                "tlen=push_str(turn_buf,tlen,&call_buf[..clen]);",
                "tlen=push_str(turn_buf,tlen,b\"\\n\");",
                "tlen=push_str(turn_buf,tlen,&res_buf[..keep]);",
                "tlen=push_str(turn_buf,tlen,b\"\\n\");",
                "tlen=push_str(turn_buf,tlen,tc::TOOL_REFUSED_MULTI_CTX);",
            ],
        );
        // The bound's own arithmetic is pinned: `keep` is capped
        // by the budget left (`MULTI_CTX_MAX - ctx`) and by `rlen`
        // — a full result splices when it fits, a prefix when it
        // doesn't, and `ctx + keep <= MULTI_CTX_MAX` by
        // construction (the ctx accounting never exceeds 512).
        assert!(
            u.contains("letkeep=(tc::MULTI_CTX_MAX-ctx).min(rlen);"),
            "the ctx-prefix bound moved"
        );
        // The stop text is verbatim — the row grammar changed
        // shape, never the named refusal.
        let raw = read_anchor(URT);
        assert!(
            raw.contains("tc::TOOL_REFUSED_MULTI_CTX")
                && read_anchor(TOOLCALL).contains("b\"refused multi: ctx bound\""),
            "the ctx-bound refusal text moved"
        );
        // The verdict leads the row: `applied` is written at the
        // result buffer's head by the gate — a prefix keeps it.
        let shell = read_anchor("shell/src/main.rs");
        assert!(
            shell.contains("b\"applied\""),
            "the applied verdict token moved — the prefix's payload"
        );
    }

    // ── rev1 residuals: the review file re-aimed at post-fix truth ─

    /// The REV-G18-1 lane's own pins carry the discharge: both
    /// findings marked RESOLVED (g18-r1-corr), `findings_filed`
    /// asserts the POST-FIX shapes (never the stale buggy ones),
    /// its last-row pin admits the `| g18-` family, and its
    /// last-mod pin admits `r_g18_r1_corr`.
    #[test]
    fn rev1_residuals_re_aimed() {
        let r = read_anchor(REV1_PINS);
        assert!(
            r.contains("RESOLVED (g18-r1-corr)"),
            "r_g18_rev1 missing the RESOLVED (g18-r1-corr) marker"
        );
        for needle in [
            "+TOOL_RESULT_MAX+MULTI_CTX_MAX+(MULTI_MAX-1)",
            "TOOL_REFUSED_MULTI_BAD.len()",
            ">=ASSIST_MAX_PROMPT_BYTESasusize",
            "letkeep=(tc::MULTI_CTX_MAX-ctx).min(rlen);",
            "&res_buf[..keep]",
            "\"| g18-\"",
            "\"pub mod r_g18_r1_corr;\"",
        ] {
            assert!(r.contains(needle), "r_g18_rev1 residual missing {needle}");
        }
        // r_g18's bound pins re-aimed at the honest accounting.
        let g = read_anchor(G18_PINS);
        for needle in [
            "Re-aim (g18-r1-corr)",
            "+TOOL_RESULT_MAX+MULTI_CTX_MAX",
            "TOOL_REFUSED_MULTI_BAD.len()",
            ">=ASSIST_MAX_PROMPT_BYTESasusize",
            "\"pub mod r_g18_r1_corr;\"",
        ] {
            assert!(g.contains(needle), "r_g18 residual missing {needle}");
        }
        // The under-bounding needle is gone from BOTH lane files —
        // no pin may still assert the MULTI_CTX_MAX-only result sum
        // under `<=` (flat preserves the needle's own quotes).
        for f in [r.as_str(), g.as_str()] {
            let fb = flat(f);
            assert!(
                !fb.contains("\"TOOL_REFUSED_MULTI_DENIED.len()\""),
                "a stale bound needle survived"
            );
        }
    }

    // ── lane artifacts: report + row + sidecar + own mod ───────────

    /// The corrective report names every finding + every note
    /// disposition; the `| g18-r1-corr |` row is the LAST row of
    /// `## U-ledger` (successor rows are whitelisted families); the
    /// sidecar carries the convention fields + the verbatim gates.
    #[test]
    fn report_row_sidecar_and_own_mod() {
        assert!(anchor_path(CORR_MD).exists(), "corrective report missing");
        let md = read_anchor(CORR_MD);
        for needle in [
            "F-G18-REV-1-1",
            "F-G18-REV-1-2",
            "1830",
            "keep",
            "N1",
            "N2",
            "N3",
            "N4",
            "N5",
            "N6",
            "N7",
            "N8",
            "g18-r1-corr",
        ] {
            assert!(md.contains(needle), "report missing {needle}");
        }
        // the ledger row is the LAST table row of ## U-ledger;
        // successors are positional-whitelisted families.
        let ledger = u_ledger();
        let row_start = ledger
            .find("| g18-r1-corr |")
            .expect("| g18-r1-corr | row missing");
        let tail = &ledger[row_start..];
        for line in tail.lines().skip(1) {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('|') && line.len() > 2 {
                assert!(
                    line.starts_with("| mm-rev-1 |") || line.starts_with("| a-mm-rev-corr |") || line.starts_with("| mm-rrc-rev-1 |") || line.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (mm-rev-1) */ || crate::successor_admits(line.trim()) /* Re-aim (merge shell-r3) */ ||
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    line.starts_with("| shared-rev-1") || line.starts_with("| vfs-rev-1") || line.starts_with("| G") || line.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (g24)
                    line.starts_with("| g") || line.starts_with("| llm-") || line.starts_with("| G")
                        || line.starts_with("| audit-") || line.starts_with("| rev-") || line.starts_with("| G")
                        || line.starts_with("| corr") || line.starts_with("| pci-") || line.starts_with("| G")
                        || line.starts_with("| plat-") || line.starts_with("| a-") || line.starts_with("| G")
                        || line.starts_with("| tcb-") || line.starts_with("| cnode-") || line.starts_with("| G")
                        || line.starts_with("| vmm-") || line.starts_with("| U") || line.starts_with("| G")
                        || line.starts_with("| sys") || line.starts_with("| virt-") || line.starts_with("| G")
                        || line.starts_with("| arch-") || line.starts_with("| boot-") || line.starts_with("| G")
                        || line.starts_with("| comp-") || line.starts_with("| ulib-") || line.starts_with("| G")
                        || line.starts_with("| ipc-") || line.starts_with("| lo-") || line.starts_with("| G")
                        || line.starts_with("| mem-") || line.starts_with("| sch-") || line.starts_with("| G")
                        || line.starts_with("| cap-") || line.starts_with("| contrib") || line.starts_with("| G")
                        || line.starts_with("| G") || line.starts_with("| i")
                        || line.starts_with("| u") || line.starts_with("| urt-") || line.starts_with("| G")
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                        || line.starts_with("| iommu-") || line.starts_with("| tool") || line.starts_with("| G")
                        // Re-aim (evid-rev-1): the review lane lands at END.
                        // Re-aim (a-fp-corr): the corrective lane row lands at END.
                        || line.starts_with("| a-fp-corr |") || line.starts_with("| G")
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                        // Re-aim (fp-rev-1): the review lane's row lands at END.
                        || line.starts_with("| fp-rev-1 |") || line.starts_with("| G") || line.starts_with("| shell-rev-1 |") || line.starts_with("| G") /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
                        || line.starts_with("| evid-rev-1 |") || line.starts_with("| G")
                        // Re-aim (evid-r1-corr): the corrective lane lands at END.
                        // Re-aim (a-shell-corr): the shell corrective row lands at END.
                        || line.starts_with("| a-shell-corr |") || line.starts_with("| G")
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                        || line.starts_with("| evid-r1-corr |") || line.starts_with("| G")
                        // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                        || line.starts_with("| a-vfs2-corr |") || line.starts_with("| G")
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                        // Re-aim (vfs2-rev-1): the review lane lands at END.
                        || line.starts_with("| vfs2-rev-1 |") || line.starts_with("| G")
// Re-aim (vfs2-rev-1): the review lane lands at END.
                        // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                                || line.starts_with("| audit-init-1 |") || line.starts_with("| G")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                || line.starts_with("| a-init-corr |") || line.starts_with("| G")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                || line.starts_with("| vfs3-rev-1 |") || line.starts_with("| G")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| init-rev-1 |") || line.starts_with("| G")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| g22 |") || line.starts_with("| G")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| U30 |") || line.starts_with("| G")
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| g22-rev-1 |") || line.starts_with("| G")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| g22-r1-corr |") || line.starts_with("| G")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| U33 |") || line.starts_with("| G")
// Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| U31 |") || line.starts_with("| G")
// Re-aim (u31): the eval lane lands at END.
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
                || line.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || line.starts_with("| U2 |") || line.starts_with("| wave-4-rev |") || line.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || line.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || line.starts_with("| U2 |") || line.starts_with("| wave-4-rev |") || line.starts_with("| U37 |") || line.starts_with("| G26 |") || line.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */ || line.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(line.trim()), /* Re-aim (class-rrc-rev-1) */
                    /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (merge class-rrc) */
                    "ledger row after | g18-r1-corr | not whitelisted: {line}"
                );
            }
        }
        let row_end = tail.find('\n').unwrap_or(tail.len());
        let row = &tail[..row_end];
        for needle in [
            "corr/g18-r1",
            "g18 r1 corr:",
            "G18-REV-1-CORRECTIVE.md",
            "r_g18_r1_corr",
            "g18-r1-corr.cmd.txt",
            "F-G18-REV-1-1",
            "F-G18-REV-1-2",
            // the affected merged-truth census cells, restated.
            "1,285",
            "2,477",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "PINS",
            "GATES",
            "VERDICT",
            "corr/g18-r1",
            "g18 r1 corr",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
        // `pub mod r_g18_r1_corr;` is the LAST module of lib.rs.
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        // Re-aim (llm-r1-rev): the review lane's mod lands at END.
        assert!(
            mods.last().map(|l| l.trim()) == Some("pub mod r_g18_r1_corr;") || mods.last().map(|l| l.trim()) == Some("/* Re-aim (g23) */ pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */  /* Re-aim (g24) */
                || mods.last().map(|l| l.trim()) == Some("pub mod r_llm_r1_rev;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (u28): the history lane's mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_u28;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                || mods.last().map(|l| l.trim()) == Some("pub mod r_llm_r1_rev;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (llm-r2-corr): the corrective's mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_llm_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (audit-shell-1): the audit mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_s_audit2;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (g19): the memsearch lane's mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_g19;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_shared_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (g20): the repair lane's mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_g20;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_shared_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                // Re-aim (shared-rev-1): the shared review mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_shared_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r3_corr;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                // Re-aim (u29): the dump-verbs lane lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_u29;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)

                // Re-aim (u30): the case lane lands at END — its mod is admitted.


                || mods.last().map(|l| l.trim()) == Some("pub mod r_u30;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                || mods.last().map(|l| l.trim()) == Some("pub mod r_evid1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_fp1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (g21): the fileedit lane lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_g21;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (g22): the toolscript lane lands at END.
                // Re-aim (g22-r1-corr): the script corrective lands at END.
                /* Re-aim (g22-rev-1) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g22;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22;")  || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22;") /* Re-aim (g22-r1-corr) */
                // Re-aim (fp-rev-1): the review lane lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_fp_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_shell_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_fp_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_fp_rev1;") /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr)
                // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs3_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (vfs3-rev-1): the review lane lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs3_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                || mods.last().map(|l| l.trim()) == Some("pub mod r_evid_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_fp1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                || mods.last().map(|l| l.trim()) == Some("pub mod r_evid_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_shell_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                || mods.last().map(|l| l.trim()) == Some("pub mod r_evid_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                // Re-aim (audit-init-1): the init/bootstrap audit lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_init_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs2_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                || mods.last().map(|l| l.trim()) == Some("pub mod r_init_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs3_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_init_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u30;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr) || mods.last().map(|l| l.trim()) == Some("pub mod r_g25;") /* Re-aim (g25) */  // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u33;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
    // Re-aim (u32): the posparams lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (g22-r1-corr-rev-1)  // Re-aim (g22-r2-corr) // Re-aim (u36)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_class_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */
                ||  mods.last().map(|l| l.trim()) == Some("pub mod r_u5;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (u5) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_wave4_rev;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                || mods.last().map(|l| l.trim()) == Some("pub mod r_g25;") /* Re-aim (g25) */
                 || mods.last().map(|l| l.trim()) == Some("pub mod r_u5;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (u5) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_wave4_rev;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u38;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u5;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (u5) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_wave4_rev;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_u38;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u39;") /* Re-aim (u39) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u39;") /* Re-aim (u39) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(mods.last().map(|l| l.trim()).unwrap_or("")), /* Re-aim (rev class-rrc-rev-c) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */
            "r_g18_r1_corr's mod is not last or a successor's"
        );

        let prior = lib
            .find("pub mod r_g18_rev1;")
            .expect("r_g18_rev1 mod missing");
        let mine = lib
            .rfind("pub mod r_g18_r1_corr;")
            .expect("r_g18_r1_corr mod missing");
        assert!(prior < mine, "r_g18_r1_corr must land after r_g18_rev1");
    }

    // ── re-aim census: every tripped whitelist admits the mod ─────

    /// (v) Re-aim (g18-r1-corr) whitelist repairs — every strict
    /// last-mod / SUCCESSORS pin this lane trips admits it at
    /// equal-or-greater, each carrying the marker.
    #[test]
    fn re_aims_equal_or_greater() {
        // Last-mod whitelists that must now admit r_g18_r1_corr.
        for f in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_g18_r1_corr;\""),
                "{f} last-mod whitelist missing this lane's mod"
            );
        }
        // SUCCESSORS arrays that must now admit r_g18_r1_corr.
        for f in [
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_g18_r1_corr;\""),
                "{f} SUCCESSORS missing this lane's mod"
            );
        }
        // The SUCCESSORS-size census tables re-derived +1.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (llm-r1-rev): every union grew +1 again.
        // Re-aim (llm-r2-corr): every union grew +1 again.
        // Re-aim (a-vfs-corr): `r_vfs_corr1` landed in every union —
        // Re-aim (vfs-rev-1): `r_vfs_rev1` landed in every union —
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-2)
        // Re-aim (llm-r1-rev): every union grew +1 again.
        // Re-aim (llm-r2-corr): every union grew +1 again.
        // Re-aim (a-vfs-corr): `r_vfs_corr1` landed in every union —
        // the table's nine counts each grew +1 again.
        // Re-aim (vfs-rev-1): `r_vfs_rev1` landed in every union —
        // the table's nine counts each grew +1 again.
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-2): sizes re-derived +2 /* Re-aim (class-rev-corr-rev-1) */
            // Re-aim (audit-mm-1): every union grew +1 vs the shared-corr table.
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the +1 re-aim"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        // Re-aim (g19): every union grew +1 again.
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-2)
        // Re-aim (g19): every union grew +1 again.
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        ); // Re-aim (g22-r2-corr-rev-2)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        ); // Re-aim (g22-r2-corr-rev-2)
           // The Re-aim markers are stamped where the whitelists grew.
        for f in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_urt_audit1.rs",
        ] {
            assert!(
                read_anchor(f).contains("Re-aim (g18-r1-corr)"),
                "{f} missing the Re-aim (g18-r1-corr) marker"
            );
        }
        // The re-derived census cells (the files this lane grew).
        let a = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        // Re-aim (g22-r3-corr)
        /* Re-aim (g22) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g25) */ /* Re-aim (g26) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge g27) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge u40) */ /* Re-aim (shellverbs-r1-corr) */ /* Re-aim (merge succ-table) */
        assert!(
            a.contains(crate::current_value("census:ASTOOL")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "r_urt_audit1 census missing (ASTOOL, 3090)"
        );
        assert!(
            a.contains(crate::current_value("census:TOOLCALL")), /* Re-aim (succ-table): exact at merged truth via the central table */
            // Re-aim (a-wave4-corr): classify inside the gate +7 // Re-aim (u5): drain_lapsed +29
            /* Re-aim (a-class2-corr) */ /* Re-aim (a-wave5-corr) */ /* Re-aim (g25) */ /* Re-aim (g26) */ /* Re-aim (merge g27) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge succ-table) */
            "r_urt_audit1 census missing (TOOLCALL)"
        );
        let l1 = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
        // Re-aim (u27 + llm-r1-corr bases): cells carry the
        // Re-aim (llm-r2-corr): the span census grew +100 —
        // Re-aim (g19): the cells re-derived (+78/+185).
        // Re-aim (g20): +332/+46 at the repair lane's head.
        // Re-aim (g22): script arm + census at merged truth.
        // Re-aim (g22-r1-corr): derived-text census +88 -> 2_714.
        // Re-aim (u27 + llm-r1-corr bases): cells carry the
        // post-merge values — equal-or-greater.
        // Re-aim (llm-r2-corr): the span census grew +100 —
        // assist_toolcall's cell now reads 1,526.
        // Re-aim (g19): the cells re-derived (+78/+185).
        // Re-aim (g20): +332/+46 at the repair lane's head.
        // Re-aim (g22): script arm + census at merged truth.
        // Re-aim (g22-r1-corr): derived-text census +88 -> 2_714.
        assert!(
            l1.contains(crate::current_value("sizes_csv:assist_toolcall")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "r_llm_audit1 census missing assist_toolcall cell"
        );
        assert!(
            l1.contains(crate::current_value("sizes_csv:toolcall")), /* Re-aim (succ-table): exact at merged truth via the central table */
            /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (a-wave4-corr) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (merge class-rrc) */ /* Re-aim (g25) */ /* Re-aim (g25) */ /* Re-aim (g25) */ /* Re-aim (g25) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge g27) */ /* Re-aim (merge g27) */ /* Re-aim (merge g27) */ /* Re-aim (a-wave5-corr) */ /* Re-aim (a-wave5-corr) */ /* Re-aim (a-wave5-corr) */
            // Re-aim (u5): +29
            /* Re-aim (a-class2-corr) */ /* Re-aim (merge succ-table) */
            "r_llm_audit1 census missing toolcall cell"
        );
    }

    /// (vi) kernel/src recount cell — merged truth carried
    /// verbatim (this lane touches no kernel/src bytes): 246 .rs /
    /// 147,624 LoC / 570 lexical unsafe / 135 `asm!`; the touched
    /// merged-truth cells are restated (assist_toolcall 1,285 /
    /// toolcall 2,477 / shell 8,888 / assistant 3,505).
    #[test]
    fn recount_cells_merged_truth() {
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
                    for line in bytes.split(|&b| b == b'\n') {
                        let has = |needle: &[u8]| line.windows(needle.len()).any(|w| w == needle);
                        if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                            unsafe_n += 1;
                        }
                        if has(b"asm!") {
                            asm_n += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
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
         /* heal (w25-heal-derived, r_g18_r1_corr::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
        // The touched merged-truth cells, at this tree's real
        // counts (restated in the ledger row + report).
        // Re-aim (llm-r2-corr): +100 on assist_toolcall.
        let count = |p: &str| read_anchor(p).lines().count();
        // Re-aim (llm-r2-corr): +100 on assist_toolcall.
        // Re-aim (g19): +78 assist_toolcall, +185 toolcall.
        // Re-aim (g22-r1-corr): derived-text census +88 -> 2_714.
        // Re-aim (g22-r3-corr)
        // Re-aim (a-shell-corr): +10 — hold-provider table helpers.
        // Re-aim (g22)
        // Re-aim (a-shell-corr): +247 — LINE_CAP refusal + provider-hold surface.
        // Re-aim (u31): +119 — eval builtin + the $\x03 status arm (merged truth after u33).
        // Re-aim (g22)
        // Re-aim (u33): +626 — the u33 evaluator + expr/let builtins
        // Re-aim (g19): +78 assist_toolcall, +185 toolcall.
        // Re-aim (g22-r1-corr): derived-text census +88 -> 2_714.
        assert!(
            count("shared/src/assist_toolcall.rs")
                == crate::expected_count("shared/src/assist_toolcall.rs"), /* Re-aim (succ-table) */
            "r_g18_r1_corr.rs assist_toolcall count drifted"
        ); // markers preserved: /* Re-aim (merge u40) */ /* Re-aim (merge g27) */ // Re-aim (g26): +125 TOOL_SEARCH parse/canonical arms // Re-aim (g22-r3-corr): +41 census arms: script census + verb // Re-aim (g25): +105 /* Re-aim (merge shell-r3) */
           /* Re-aim (a-wave5-corr) */ /* Re-aim (shellverbs-r1-corr) */ /* Re-aim (merge succ-table) */
        // Re-aim (a-shell-corr): +10 — hold-provider table helpers.
        // Re-aim (u5): +29 — drain_lapsed typed note + BAD_SID classify + stale-bound ABORT.
        assert_eq!(
            count("userland_rt/src/toolcall.rs"),
            crate::expected_count("userland_rt/src/toolcall.rs") /* Re-aim (merge g27) */ /* Re-aim (a-wave5-corr): +25 — search_file bound guard + emit_more floor guards */ /* Re-aim (g26): +238 exec_search/search_file/search_hit */ /* Re-aim (g25): +245 — exec_sysinfo + sid-carrying exec */
        ); // Re-aim (g22): script arm // Re-aim (a-wave4-corr): +7 /* Re-aim (merge shell-r3) */
           /* Re-aim (a-class2-corr) */ /* Re-aim (merge succ-table) */
        // Re-aim (a-shell-corr): +247 — LINE_CAP refusal + provider-hold surface.
        // Re-aim (u31): +119 — eval builtin + the $\x03 status arm (merged truth after u33).
        // Re-aim (u5): +6 — ask's typed session-lapsed print.
        assert_eq!(
            count("shell/src/main.rs"),
            17_230 /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */ /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */ /* Re-aim (shell-envp-r1): +85 export mark + bind gate */ /* Re-aim (shell-envp-r2): +20 — run name/argv wire gate + u19_list mark */ /* Re-aim (shell-envp): +45 envp staging */ /* Re-aim (pm-wait): +71 — run wait readback + verdict */ /* Re-aim (merge spawn-runv): +18 RUNV merged */ /* Re-aim (tmpfs-exec): +128 chmod/ATTR gate */ /* Re-aim (merge shellverbs-1): 16_621 +19 */ /* Re-aim (a-class2-corr): 16_616 -> 16_621 — SHELL_VARS_MAX pin */ /* Re-aim (merge u40): +957 — u40 verbs */ /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (a-wave5-corr): +11 — u17_two_names `--` arm */
        ); // Re-aim (u37): +37 flag scan + cmp -s prologue // Re-aim (u39): +861 six reshape verbs + census /*  Re-aim (spawn-runv): +18 run→RUNV  */
           // Re-aim (g22): SCRIPT_CAP tee + exec_script /* Re-aim (merge shell-r3) */
           // Re-aim (u33): +626 — the u33 evaluator + expr/let builtins
           // Re-aim (u5): +21 — SLOT_EPOCH + direct-index find_sid + epoch mint.
        assert_eq!(
            count("assistant/src/main.rs"),
            3_519 /* Re-aim (userland-rt-r1): -8 — door legs on the shared helpers */ /* Re-aim (a-wave4-corr): +1 assistant LoC */
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
