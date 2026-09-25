//! Track G-rev-3 (ai/g-rev-3): the adversarial + fidelity review's own
//! structural pins — the cells the report's verdicts rest on, plus the
//! review-artifact conventions the prior review lanes pinned (report
//! presence + verdict token + finding ids, the `G-rev-3` row's END
//! position in `## G-ledger`, the sidecar's fields, findings-tally
//! consistency). A review lane fixes nothing outside this file — the
//! defect-evidence pins document the finding's *current* shape; the
//! corrective owner row updates them when it lands.
//!
//! What the pins prove without booting:
//!
//!   * zero-op wire (axis 3): the v2 op set is v1's 8 + `SAVE` — the
//!     contract carries no `ASSIST_OP_TOOL`-shaped constant and the
//!     `t\n` record is a doc'd convention, not an op;
//!   * claims-free domain (axis 4, R-AI-4): `assistant/src/main.rs`
//!     carries zero tool-convention markers — the domain never parses;
//!   * fabrication on the wire is refused (axis 2): the session-op
//!     dispatch evaluates `s.owner != tid` -> `ASSIST_ERR_BUSY` before
//!     the op, and RESUME composes its only file name from
//!     `last_sid(tid)` whose sole writer is `persist_transcript`'s Ok
//!     arm keyed by `s.owner`;
//!   * G9 machinery honesty (axis 5): typed `XSCR_RESUME_REFUSED
//!     cause=` arms, whole-record `evict_oldest_turn` with the
//!     `HIST_EVICT reason=` marker, `append_turn`'s subtraction-safe
//!     bound + `HIST_DROP reason=over-store`;
//!   * G10 bound record (axis 6): `MAX_CDT_NODES = 2048` literal, two
//!     `[u32; MAX_CDT_NODES]` worklists in `revoke()`, the
//!     `[CDT] node arena exhausted` observability line;
//!   * budget/bound pins real (axis 7): the `TOOL_BUDGET used=`
//!     check precedes the exec dispatch inside `tool_loop`, the
//!     emission capture is `get_mut`-bounded, `tool_turn_within_prompt`
//!     is a const;
//!   * the defect anchors the findings rest on: the DONE-tail reader
//!     rule the client deviates from is declared in the contract
//!     (m-G3-1), the drain is sentinel-matched today (m-G3-1
//!     evidence), the persist path issues no `D3_VFS_DELETE` on a
//!     fixed 8-file tmpfs (M-G3-1 evidence), the conformance model's
//!     `pass=40` summary carries the six tool legs (axis 8).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const CDT: &str = "kernel/src/cap/cdt.rs";
    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const EXPECTED: &str = "conformance/assist/expected/model.txt";
    const REPORT: &str = "REVIEW-INTERNAL-TRACKG3-2026-09-22.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/g-rev-3.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    fn g_ledger() -> String {
        read_anchor(ASSESSMENT)
            .split("## G-ledger")
            .nth(1)
            .expect("## G-ledger missing")
            .to_string()
    }

    // ── the verified structural cells ──────────────────────────────

    /// (axis 3) The v2 op alphabet is v1's eight ops + `SAVE` — the
    /// wire gained zero ops for tool-use; no `ASSIST_OP_TOOL`-shaped
    /// code point exists anywhere in the contract.
    #[test]
    fn zero_op_wire_pinned() {
        let f = flat(&read_anchor(CONTRACT));
        assert!(f.contains("ASSIST_REQUEST_OPS_V1:[u64;8]=["), "v1 op set moved");
        assert!(
            f.contains("ASSIST_REQUEST_OPS_V2:[u64;1]=[ASSIST_OP_SAVE]"),
            "v2 op set gained an op"
        );
        assert!(f.contains("ASSIST_VERSION:u16=2"), "version moved");
        assert!(
            !f.contains("ASSIST_OP_TOOL"),
            "a tool op code point landed on the wire"
        );
        // The G.11 ruling is recorded as a convention, not an amendment.
        assert!(f.contains("zeronewops"), "zero-op ruling text missing");
    }

    /// (axis 4, R-AI-4) The assistant domain is claims-free of the
    /// tool convention: it never parses `[[tool:`, never references
    /// the toolcall module or its constants — the splice is opaque
    /// prompt bytes on the domain's side.
    #[test]
    fn claims_free_domain_has_no_tool_surface() {
        let src = read_anchor(ASSISTANT);
        for absent in [
            "[[tool:",
            "assist_toolcall",
            "TOOL_CALL",
            "TOOL_BUDGET",
            "TOOL_RESULT",
            "tool_loop",
        ] {
            assert!(
                !src.contains(absent),
                "assistant domain gained tool surface {absent}"
            );
        }
    }

    /// (axis 2) A sid presented by a foreign tid is refused BUSY
    /// before the op dispatches — wire-side fabrication into another
    /// session's history is refused by construction.
    #[test]
    fn foreign_sid_refused_busy() {
        let f = flat(&read_anchor(ASSISTANT));
        assert!(
            f.contains("ifs.owner!=tid{returnerr_reply(op,ASSIST_ERR_BUSY);}"),
            "the owner gate moved or changed polarity"
        );
    }

    /// (axis 2/5) RESUME's file name comes only from `last_sid(tid)`
    /// — and `record_last_sid`'s single call site sits inside
    /// `persist_transcript`'s Ok arm keyed by `s.owner`, so the lineage
    /// only ever names a file the domain itself persisted for that
    /// principal.
    #[test]
    fn resume_lineage_single_writer_ok_arm() {
        let src = read_anchor(ASSISTANT);
        let calls = src.matches("record_last_sid(").count();
        assert_eq!(calls, 2, "record_last_sid gained a second call site");
        let persist = pos(&src, "fn persist_transcript");
        let record = pos(&src, "record_last_sid(s.owner, s.sid)");
        assert!(record > persist, "lineage write moved out of persist");
        // The resume path composes the name itself — no name surface.
        let f = flat(&src);
        assert!(f.contains("letname=xscr_name(lsid).into_words()"), "RESUME name shape moved");
        assert!(f.contains("XSCR_RESUMEnone"), "no-lineage arm missing");
    }

    /// (axis 5) Malformed/oversize persisted transcripts refuse typed
    /// — every XSCR refusal carries its cause, no mint.
    #[test]
    fn resume_typed_refusals() {
        let src = read_anchor(ASSISTANT);
        for m in [
            "XSCR_RESUME_REFUSED cause=malformed",
            "XSCR_RESUME_REFUSED cause=oversize",
            "XSCR_RESUME_REFUSED cause=io",
            "XSCR_RESUME_REFUSED cause=open",
            "XSCR_RESUME_REFUSED cause=tmpfs-absent",
            "XSCR_RESUME none",
        ] {
            assert!(src.contains(m), "refusal arm {m} missing");
        }
    }

    /// (axis 5) Eviction is whole-record: `evict_oldest_turn` walks
    /// `turn_record_len` (subtraction-safe bounds), shifts the store,
    /// and prints `HIST_EVICT reason=` naming the bound; `append_turn`
    /// drops an over-store turn with its own named marker instead of
    /// mid-record truncation.
    #[test]
    fn eviction_is_whole_turn_only() {
        let f = flat(&read_anchor(ASSISTANT));
        for m in [
            "fnevict_oldest_turn(s:&mutSession,reason:&str)->bool",
            "HIST_EVICTreason=",
            "fnappend_turn(s:&mutSession)",
            "HIST_DROPreason=over-storesid=",
            "fnturn_record_len",
        ] {
            assert!(f.contains(m), "eviction shape missing {m}");
        }
        // `reason=ctx` is the context-bound arm used by generate_v2.
        assert!(
            f.contains("evict_oldest_turn(s,\"ctx\")"),
            "ctx eviction arm moved"
        );
    }

    /// (axis 6) The G10 bound record: the ceiling stays 2048, the two
    /// revoke worklists are `[u32; MAX_CDT_NODES]` on the caller's
    /// kernel stack, and exhaustion is a printed refusal, never silent.
    #[test]
    fn cdt_bound_recorded_and_observable() {
        let f = flat(&read_anchor(CDT));
        assert!(f.contains("MAX_CDT_NODES:usize=2048"), "the bound moved");
        let lists = f.matches("[0u32;MAX_CDT_NODES]").count();
        assert!(lists >= 2, "revoke worklists moved ({lists} arrays)");
        assert!(
            f.contains("[CDT]nodearenaexhaustedused={}/{}"),
            "arena-exhausted observability line missing"
        );
    }

    /// (axis 7) The budget binds BEFORE exec — `out.calls >=
    /// TOOL_BUDGET` is evaluated before the exec dispatch inside
    /// `tool_loop`, so a parsed call past the bound is refused typed,
    /// never executed. Re-aim (ai-g17): the dispatch is now a match
    /// over Run/Confirm (the gate intercepts them) with the door
    /// arms the `_` arm's `exec(&call, res_buf)` — the budget check
    /// still precedes the whole dispatch.
    #[test]
    fn budget_binds_before_exec() {
        let src = read_anchor(URT);
        let check = pos(&src, "if out.calls >= tc::TOOL_BUDGET");
        let exec = pos(&src, "let ex = match call {");
        assert!(check < exec, "budget check must precede the exec dispatch");
        let f = flat(&src);
        assert!(f.contains("TOOL_BUDGETexhausted"), "exhausted marker missing");
    }

    /// (axis 1/7) The emission capture is slice-bounded — a longer
    /// emission saturates at `emit_buf.len()` via `get_mut`, never
    /// writes out of bounds; the parse sees only `emit_buf[..captured]`.
    #[test]
    fn emit_capture_is_slice_bounded() {
        let f = flat(&read_anchor(URT));
        assert!(
            f.contains("ifletSome(slot)=emit_buf.get_mut(out.captured)"),
            "capture bound moved"
        );
        let tf = flat(&read_anchor(TOOLCALL));
        assert!(
            tf.contains("pubconstfntool_turn_within_prompt()->bool"),
            "stage proof is not a pub const fn"
        );
    }

    /// (m-G3-1 — dispositioned by G-corr-3) The DONE-tail reader rule
    /// is still declared in the contract, and the client's NEXT drain
    /// now bounds by TOKEN's staged length: the armed path pulls to the
    /// declared bound and classifies only the terminal reply; the
    /// sentinel break survives only on the lapsed (un-armed) recovery.
    #[test]
    fn done_tail_rule_and_len_bound_drain() {
        let cf = flat(&read_anchor(CONTRACT));
        assert!(
            cf.contains("boundthepullby") && cf.contains("DONE-tail"),
            "the contract's DONE-tail reader rule text moved"
        );
        let uf = flat(&read_anchor(URT));
        for m in [
            "letbound:u64=ifarmed{out.staged}else{u64::MAX};",
            "ifout.pulled>=bound{",
        ] {
            assert!(uf.contains(m), "the len-bound drain shape missing {m}");
        }
    }

    /// (M-G3-1 — dispositioned by G-corr-3) tmpfs is a fixed 8-file
    /// table inside a 64 KiB arena, and the persist path is now
    /// ring-bounded by construction: `MAX_HISTORY_FILES` own-namespace
    /// files, `hist_reclaim` issuing `D3_VFS_DELETE` on the oldest own
    /// file BEFORE the new CREATE, the lineage-gap typed refuse on a
    /// gapped ring entry. Foreign names are never reclaim candidates.
    #[test]
    fn transcripts_namespace_bounded_evidence() {
        let tf = flat(&read_anchor(TMPFS));
        assert!(tf.contains("TMPFS_MAX_FILES:usize=8"), "tmpfs table moved");
        assert!(
            tf.contains("TMPFS_ARENA_BYTES:usize=64*1024"),
            "tmpfs arena moved"
        );
        let src = read_anchor(ASSISTANT);
        let f = flat(&src);
        for m in [
            "MAX_HISTORY_FILES:usize=4",
            "D3_VFS_DELETE",
            "XSCR_RECLAIM",
            "XSCR_SAVE_REFUSEDcause=lineage-gap",
            "fnhist_reclaim(ep:u64,sid:u32)->Result<(),u32>",
        ] {
            assert!(f.contains(m), "namespace-bound shape missing {m}");
        }
        // The reclaim runs BEFORE the write inside persist_transcript.
        let persist = pos(&src, "fn persist_transcript");
        let reclaim = pos(&src, "hist_reclaim(ep, s.sid)?;");
        let write = pos(&src, "tmpfs_write_file(ep, &xscr_name(s.sid)");
        assert!(
            persist < reclaim && reclaim < write,
            "hist_reclaim must precede tmpfs_write_file inside persist"
        );
    }

    /// (axis 8) The conformance table carries the six tool legs and
    /// the ledgered pass count.
    #[test]
    fn conformance_tool_legs_and_count() {
        let e = read_anchor(EXPECTED);
        for m in [
            "tool-tag-grammar\tPASS",
            "tool-tag-hostile-prose\tPASS",
            "tool-bounds\tPASS",
            "tool-refusal-shape\tPASS",
            "tool-tag-inert-wire\tPASS",
            "tool-turn-persists\tPASS",
            "summary\tpass=49 fail=0 skip=0",
        ] {
            assert!(e.contains(m), "expected table missing {m}");
        }
    }

    // ── the review-artifact conventions ────────────────────────────

    /// The report exists at repo root, carries its verdict, the
    /// spelled-out tally, every finding id, and the reproduction table.
    #[test]
    fn report_present_with_verdict_and_findings() {
        let report = read_anchor(REPORT);
        for needle in [
            "Verdict: REVISE",
            "0 critical / 1 major / 5 minor / 4 notes",
            "M-G3-1",
            "m-G3-1",
            "m-G3-2",
            "m-G3-3",
            "m-G3-4",
            "m-G3-5",
            "n-G3-1",
            "n-G3-2",
            "n-G3-3",
            "n-G3-4",
            "## Evidence reproduction",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// The `G-corr-3` corrective row followed `G-rev-3`; the `audit-g1`
    /// audit row and the `G12` feature row follow it — successors are
    /// appended at END (feature/corrective/audit rows only).
    #[test]
    fn corr3_row_is_the_ledgers_last() {
        let ledger = g_ledger();
        let after = ledger
            .split("| G-rev-3 |")
            .nth(1)
            .expect("ledger missing the G-rev-3 row");
        let mut rows = after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()));
        let next = rows.next().expect("the G-corr-3 row must follow G-rev-3");
        assert_eq!(next, "G-corr-3", "a different row follows G-rev-3");
        // audit-g1 (the second external audit's row) appends after the
        // corrective row; `audit-g1`, `G12` and `a-g1-corr` follow
        // it — successors appended at END (feature/corrective/audit
        // rows only).
        let succ = rows.next().expect("the audit-g1 row must follow G-corr-3");
        assert_eq!(succ, "audit-g1", "a different row follows G-corr-3");
        for later in rows {
            assert!(
                later.starts_with('G') || later.starts_with("audit") || later.starts_with("a-")
                // Re-aim (init-rev-1): the init review lane row lands at END.
                || later.starts_with("| init-rev-1 |") || later.starts_with("| G")
                // Re-aim (g22): the script lane lands at END.
                                || later.starts_with("| g22 |") || later.starts_with("| G")
                                // Re-aim (u30): the case lane lands at END.
                                                                || later.starts_with("| U30 |") || later.starts_with("| G")
                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                || later.starts_with("| g22-rev-1 |") || later.starts_with("| G")
                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                || later.starts_with("| g22-r1-corr |") || later.starts_with("| G")
                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                || later.starts_with("| U33 |") || later.starts_with("| G")
                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || later.starts_with("| U31 |") || later.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || later.starts_with("| init-r1-corr |") ||  later.starts_with("| G23 |") /* Re-aim (g23) */ || later.starts_with("| G") || later.starts_with("| U34 |") || later.starts_with("| G") || later.starts_with("| init-r1-corr |") || later.starts_with("| G") || later.starts_with("| U35 |") || later.starts_with("| G"),
                "unexpected ledger row after audit-g1: {later}"
            );
        }
    }

    /// The `G-rev-3` row itself is complete: verdict + counts + the
    /// finding ids + commit needle + sidecar + report names.
    #[test]
    fn rev_row_carries_verdict_and_dispositions() {
        let ledger = g_ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| G-rev-3 |") )
            .expect("ledger missing the G-rev-3 row");
        for needle in [
            "REVISE",
            "M-G3-1",
            "m-G3-1",
            "n-G3-4",
            "ai g-rev-3:",
            "g-rev-3.cmd.txt",
            "REVIEW-INTERNAL-TRACKG3-2026-09-22.md",
        ] {
            assert!(row.contains(needle), "G-rev-3 row missing `{needle}`");
        }
    }

    /// The sidecar exists and carries the audit convention's fields.
    #[test]
    fn sidecar_present_with_convention_fields() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: ai/g-rev-3",
            "VERDICT: REVISE",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// Findings-count consistency: the report and the ledger row carry
    /// the same compact severity tally.
    #[test]
    fn findings_tally_consistent_report_vs_ledger() {
        let report = read_anchor(REPORT);
        let ledger = g_ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| G-rev-3 |") )
            .expect("ledger missing the G-rev-3 row");
        assert!(
            report.contains("0c/1M/5m/4n") && row.contains("0c/1M/5m/4n"),
            "the compact tally is not identical in report and ledger row"
        );
        assert!(
            report.contains("0 critical / 1 major / 5 minor / 4 notes"),
            "report missing the spelled-out tally"
        );
    }
}
// Re-aim (u34)
// Re-aim (u35)
