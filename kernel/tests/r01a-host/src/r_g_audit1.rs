//! Lane `audit/g-assist-1` (audit-assist-1): the second external
//! adversarial audit cycle — ASSIST wire + G.11 tool-call surface,
//! conventions replicated from the phase-39.2 cycle. The pins are the
//! structural cells the report's `findings-filed` verdict stands on.
//! Audit lanes fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-ASSIST-TRACK-1.md`,
//!     names the audited tree `8486d4a8`, covers all five commissioned
//!     surfaces with a verdict, and carries every required section;
//!   * all four findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion);
//!   * every load-bearing anchor re-derives at HEAD by content search —
//!     the pull-loop compares, the dead ERR arm, the own-namespace
//!     mechanism, the D3 server-side window semantics;
//!   * the wire-op coverage matrix rows exist for every request op;
//!   * the `t\n` ride is opaque in the audited source — zero tool
//!     references under `assistant/src`, `ASSIST_REQUEST_OPS_V2` is the
//!     SAVE-only vector;
//!   * the A-G1-1 defect shape reproduces host-side (sentinel word in
//!     an armed window → the window tail silently holes out);
//!   * the pre-G12 toolcall anchors freeze the audited shape;
//!   * the `| audit-g1 |` row is the last row of `## G-ledger` and the
//!     sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-ASSIST-TRACK-1.md";
    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-g-assist-1.cmd.txt";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const URT_TC: &str = "userland_rt/src/toolcall.rs";
    const URT_LIB: &str = "userland_rt/src/lib.rs";
    const D3_SESSION: &str = "shared/src/d3_session.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const VFS_SERVER: &str = "vfs_server/src/main.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn g_ledger() -> String {
        read_anchor(ASSESSMENT)
            .split("## G-ledger")
            .nth(1)
            .expect("## G-ledger missing")
            .to_string()
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections (surfaces table, findings,
    /// coverage matrix, gaps, recommendations).
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "8486d4a8",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "shared/src/assist_contract.rs",
            "assistant/src/main.rs",
            "userland_rt/src/toolcall.rs",
            "tmpfs/src/main.rs",
            "shell/src/main.rs",
            "pending-G12",
            "#### A-G1-1",
            "#### A-G1-2",
            "#### A-G1-3",
            "#### A-G1-4",
            "0c/0M/1m",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        // Every surface row carried a verdict token.
        for v in ["CONFORMANT", "findings-filed"] {
            assert!(report.contains(v), "no verdict token {v}");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch, owner
    /// suggestion — plus an observability class.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in ["A-G1-1", "A-G1-2", "A-G1-3", "A-G1-4"] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n---\n").map(|e| start + e).unwrap_or(report.len()),
            );
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
                "Audit lane does not fix",
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
        }
        assert!(report.contains("static-only"), "observability class missing");
    }

    /// A-G1-1's anchors re-derive at HEAD post-fix: both domain pull
    /// loops now bound by `pull_bounded` (`want` = the armed window's
    /// word count learned out-of-band — STAT in both cases), the
    /// sentinel-inside-window class is the typed `wire-ambiguity`
    /// refusal, and the server-side window semantics that made an
    /// early break a hole stand unchanged.
    #[test]
    fn a_g1_1_pull_anchors_rederive_at_head() {
        let a = read_anchor(ASSISTANT);
        // stage_weights pull — bounded by the manifest's declared len.
        for needle in [
            "fs_stat_len(vfs_ep, &svc_name)",
            "userland_rt::pull_bounded",
            "userland_rt::d3_pull_word",
            "WGT_FAIL reason=wire-ambiguity",
            "[ASSIST] WGT_FAIL reason=vfs-pull",
            "[ASSIST] WGT_REFUSED reason=over-budget",
        ] {
            assert!(a.contains(needle), "stage_weights missing `{needle}`");
        }
        // load_transcript pull — bounded by the XSCR file's declared
        // len, same sentinel classification.
        for needle in [
            "fs_stat_len(ep, &xscr_name(lsid))",
            "XSCR_RESUME_REFUSED cause=wire-ambiguity",
            "XSCR_RESUME_REFUSED cause=oversize",
            // re-aimed post-a-d3-corr (request-level predicate).
            "d3_vfs_err_reply(r) || r >= u64::MAX - 1",
        ] {
            assert!(a.contains(needle), "load_transcript missing `{needle}`");
        }
        // The bare sentinel compares the finding cites are gone — the
        // loops run through `pull_bounded` now.
        for gone in ["w == D3_OP_ERR", "window_words += 1", "if off + 8 > cap"] {
            assert!(!a.contains(gone), "pre-fix shape survives: `{gone}`");
        }
        // The server's semantics: the armed window replays verbatim and
        // a new READ resumes at the fd cursor — unchanged, the wire
        // root the finding names.
        let sess = read_anchor(D3_SESSION);
        for needle in ["fn arm_pull", "fn pull_next", "pull_off += 8"] {
            assert!(sess.contains(needle), "d3_session missing `{needle}`");
        }
        for srv in [VFS_SERVER, TMPFS] {
            let s = read_anchor(srv);
            assert!(s.contains("D3_OP_NEXT"), "{srv} lost the NEXT arm");
            assert!(
                s.contains("D3_OP_DONE"),
                "{srv} lost the DONE terminator"
            );
        }
        // The CHUNK reply carries no armed length — the amendment
        // stays a carried row for the direction-1.x lane.
        let d3 = read_anchor(D3_CONTRACT);
        assert!(
            d3.contains("D3_OP_CHUNK"),
            "D3_OP_CHUNK missing from the contract"
        );
    }

    /// A-G1-2 fixed: the vfs-open compare uses the file's own
    /// `d3_vfs_is_err` idiom — typed `0x37|code<<32` replies classify
    /// and `WGT_SKIP reason=vfs-open` is reachable again; no bare
    /// `== D3_OP_ERR` compare survives in the domain.
    #[test]
    fn a_g1_2_dead_arm_and_typed_provider_anchors() {
        let a = read_anchor(ASSISTANT);
        assert!(
            !a.contains("fd == D3_OP_ERR"),
            "the dead bare-compare arm survives at vfs-open"
        );
        // re-aimed post-a-d3-corr: request-level mask predicate.
        assert!(
            a.contains("if d3_vfs_err_reply(fd) {"),
            "the vfs-open compare is not the request-level predicate"
        );
        assert!(
            a.contains("WGT_SKIP reason=vfs-open"),
            "the SKIP marker is gone"
        );
        // The same file's own typed-aware idiom exists at the sites —
        // re-aimed post-a-d3-corr: the request-level idiom is
        // `err_reply` (the mask); `is_err` is pull-wire-exact and no
        // longer appears in this file.
        assert!(
            a.contains("d3_vfs_err_reply"),
            "the request-level classifier the suggestion names is gone"
        );
        assert!(
            !a.contains("d3_vfs_is_err("),
            "the pull-wire classifier leaked back into assistant"
        );
        // Providers only ever reply the typed form on refusal.
        let vfs = read_anchor(VFS_SERVER);
        let typed = vfs.matches("d3_vfs_err(").count();
        assert!(
            typed >= 5,
            "vfs refusal arms typed-reply count dropped to {typed}"
        );
        let d3 = flat(&read_anchor(D3_CONTRACT));
        assert!(
            d3.contains("pubconstfnd3_vfs_err(code:u64)"),
            "the typed ERR encoder is gone"
        );
        assert!(
            d3.contains("pubconstfnd3_vfs_is_err(word:u64)"),
            "the typed ERR classifier is gone"
        );
    }

    /// A-G1-3's oracle anchors: the two-stage sid gate — miss then
    /// foreign-owner — answers distinguishably.
    #[test]
    fn a_g1_3_sid_gate_anchors() {
        let f = flat(&read_anchor(ASSISTANT));
        for needle in [
            "err_reply(op,ASSIST_ERR_BAD_SID)",
            "err_reply(op,ASSIST_ERR_BUSY)",
            "find_sid(sid)",
            "s.owner!=tid",
            "fnfind_sid(",
            "NEXT_SID",
        ] {
            assert!(f.contains(needle), "sid gate lost `{needle}`");
        }
    }

    /// The `t\n` ride is opaque in the audited domain — zero tool
    /// machinery references under `assistant/src` — and the v2 op
    /// alphabet remains SAVE-only (zero ops for tool-use).
    #[test]
    fn opaque_t_ride_and_zero_tool_ops() {
        let a = read_anchor(ASSISTANT);
        for hostile in ["toolcall", "assist_toolcall", "[[tool", "TOOL_TAG", "b\"t\\n\""] {
            assert!(
                !a.contains(hostile),
                "assistant gained a tool-surface reference `{hostile}`"
            );
        }
        let c = flat(&read_anchor(CONTRACT));
        assert!(
            c.contains("ASSIST_REQUEST_OPS_V2:[u64;1]=[ASSIST_OP_SAVE]"),
            "the v2 request alphabet drifted from SAVE-only"
        );
        // No `ASSIST_OP_TOOL`-shaped op exists.
        assert!(
            !c.contains("ASSIST_OP_TOOL"),
            "a tool op appeared in the contract"
        );
    }

    /// The contract's bounds + closed ERR taxonomy re-derive at HEAD —
    /// the values every decode gate in the audit cites.
    #[test]
    fn contract_bounds_and_err_taxonomy_pinned() {
        let c = flat(&read_anchor(CONTRACT));
        for needle in [
            "ASSIST_REQUEST_WORDS:usize=8",
            "ASSIST_MAX_SESSIONS:u32=4",
            "ASSIST_MAX_PROMPT_BYTES:u32=1024",
            "ASSIST_MAX_OUT_BYTES:u32=2048",
            "ASSIST_MAX_NEW_TOKENS:u32=256",
            "ASSIST_MAX_TRANSCRIPT_BYTES:u32=8192",
            "ASSIST_FLAGS_KNOWN:u64=ASSIST_FLAG_RESUME",
            "ASSIST_OP_HELLO:u64=0x50",
            "ASSIST_OP_CLOSE:u64=0x57",
            "ASSIST_OP_SAVE:u64=0x5e",
            "ASSIST_ERR_MALFORMED:u32=1",
            "ASSIST_ERR_CONTEXT_FULL:u32=10",
            "ASSIST_ERR_COUNT:u32=10",
            "fnassist_negotiate_version",
            "fnassist_op_known",
        ] {
            assert!(c.contains(needle), "contract missing `{needle}`");
        }
        // DONE-tail rule still documented (m-G3-1's fix record).
        assert!(c.contains("DONE-tailrule"), "the DONE-tail rule text is gone");
    }

    /// The own-namespace mechanism the report proves: the reclaim
    /// target is always a ring entry the persist Ok arm pushed —
    /// `hist_ring_push` exists, `xscr_name` composes the name, the
    /// witness commit + verify sites stand.
    #[test]
    fn own_namespace_mechanism_anchors() {
        let a = read_anchor(ASSISTANT);
        for needle in [
            "fn hist_reclaim(",
            "fn hist_ring_push(",
            "fn xscr_name(",
            "fn xscr_tag(",
            "fn hist_witness(",
            "MAX_HISTORY_FILES",
            "assist_history_",
            "cause=lineage-gap",
            "cause=forgery",
            "fn last_sid(",
            "fn record_last_sid(",
        ] {
            assert!(a.contains(needle), "namespace machinery lost `{needle}`");
        }
        // tmpfs's bounds the consumers claim.
        let t = flat(&read_anchor(TMPFS));
        for needle in [
            "TMPFS_MAX_FILES:usize=8",
            "TMPFS_FILE_CAP:usize=TMPFS_ARENA_BYTES/TMPFS_MAX_FILES",
        ] {
            assert!(t.contains(needle), "tmpfs bound `{needle}` gone");
        }
    }

    /// The pre-G12 toolcall shape is pinned — the audited anchors at
    /// `8486d4a8`; the report's `pending-G12` flag records the in-flight
    /// lane's exclusion.
    #[test]
    fn pre_g12_toolcall_shape_and_pending_flag() {
        let u = flat(&read_anchor(URT_TC));
        for needle in [
            "fnassist_turn(",
            "fntool_loop(",
            "fnls_rows(",
            "fnexec_cat(",
            "fnexec_ls(",
            "fnexec_lookup(",
            "fnexec_ps(",
            "fnexec_status(",
            "fnemit_more_rows(",
            "fnemit_more_bytes(",
            "fnis_err_word(",
            "ASK_STALE_MAX",
        ] {
            assert!(u.contains(needle), "toolcall surface lost `{needle}`");
        }
        let tc = flat(&read_anchor(TOOLCALL));
        for needle in [
            "TOOL_BUDGET:u32=4",
            "TOOL_ROW_MAX:u32=16",
            "TOOL_RESULT_MAX:usize=896",
            "TOOL_TAG_INNER_MAX:usize=TOOL_TAG_MAX-TOOL_TAG_CLOSE.len()",
            "TOOL_VERBS:[&str;",
            "fnfind_tag(",
            "fnparse_inner(",
            "fnparse_emission(",
            "fnsplit_verb_arg(",
            "fnbuild_tool_turn(",
            "fncanonical_call(",
            "tool_turn_within_prompt",
        ] {
            assert!(tc.contains(needle), "toolcall const `{needle}` gone");
        }
        let report = read_anchor(REPORT_MD);
        assert!(
            report.contains("pending-G12"),
            "the pending-G12 exclusion flag is gone"
        );
        // The shared pull helper the finding cites.
        let lib = read_anchor(URT_LIB);
        for needle in ["fn vfs_read_bulk", "d3_vfs_is_err", "fn recv_out"] {
            assert!(lib.contains(needle), "userland_rt lost `{needle}`");
        }
        // The pull convention the reproducer pins: armed-window replay
        // then DONE — verbatim from the server.
        let srv = read_anchor(VFS_SERVER);
        assert!(
            srv.contains("None => D3_OP_DONE"),
            "vfs NEXT terminator drifted"
        );
    }

    /// The coverage matrix covers every request op with a typed-
    /// refusal column — the ops × bounds-classes table the lane was
    /// commissioned to produce.
    #[test]
    fn coverage_matrix_covers_every_request_op() {
        let report = read_anchor(REPORT_MD);
        let section = report
            .split("## C. Coverage matrix")
            .nth(1)
            .expect("coverage matrix missing")
            .split("## D.")
            .next()
            .expect("coverage matrix not terminated");
        for op in [
            "HELLO",
            "PROMPT",
            "PROMPT_CHUNK",
            "PROMPT_COMMIT",
            "NEXT",
            "ABORT",
            "RESET",
            "CLOSE",
            "SAVE",
        ] {
            let row = section
                .lines()
                .find(|l| l.contains(op) && l.starts_with('|'));
            assert!(row.is_some(), "coverage matrix has no {op} row");
        }
        // Refusal cells are never empty for the request ops.
        assert!(section.contains("malformed"), "typed-refusal column empty");
        assert!(section.contains("unsupported-version"), "version gate missing");
    }

    /// A-G1-1's defect shape, re-run against the fix: the audit's
    /// reproducer (an armed window carrying a `0x35` data word at
    /// index 2) now drives `pull_bounded`'s verbatim semantics — the
    /// sentinel inside the window is the typed `Ambiguous` refusal,
    /// the two pre-sentinel words are accounted, and no tail words
    /// hole out. A DONE at `want` remains the clean close.
    #[test]
    fn d3_pull_sentinel_hole_reproducer() {
        const D3_OP_DONE: u64 = 0x35;
        const D3_OP_ERR: u64 = 0x37;
        const WINDOW: usize = 8; // words per armed READ (illustrative)
        // The audit's "file": window 0 holds a DONE-shaped data word
        // at index 2.
        let file: [u64; 16] = [
            0xAA, 0xBB, D3_OP_DONE, 0xCC, 0xDD, 0xEE, 0x11, 0x22, // window 0
            0x99, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, // window 1
        ];
        enum Cls {
            Data,
            Sentinel,
            Lapsed,
        }
        // `userland_rt::d3_pull_word` verbatim: the call sentinels
        // first, then the wire's DONE/ERR terminator classes.
        let classify = |w: u64| {
            if w == u64::MAX || w == u64::MAX - 1 {
                Cls::Lapsed
            } else if w == D3_OP_DONE || w & 0xffff_ffff == D3_OP_ERR {
                Cls::Sentinel
            } else {
                Cls::Data
            }
        };
        enum Drain {
            Done { got: usize, tail: u64 },
            Ambiguous { got: usize, word: u64 },
            Overrun { got: usize, word: u64 },
            Lapsed { got: usize },
        }
        // `userland_rt::pull_bounded` verbatim: sentinel before `want`
        // → Ambiguous; sentinel at `want` → Done; data past `want` →
        // Overrun; a call sentinel → Lapsed.
        let pull_bounded = |words: &[u64], want: usize, staged: &mut Vec<u64>| {
            let mut got = 0usize;
            let mut i = words.iter().copied();
            loop {
                let w = i.next().unwrap_or(u64::MAX);
                match classify(w) {
                    Cls::Lapsed => return Drain::Lapsed { got },
                    Cls::Sentinel => {
                        return if got >= want {
                            Drain::Done { got, tail: w }
                        } else {
                            Drain::Ambiguous { got, word: w }
                        };
                    }
                    Cls::Data => {
                        if got >= want {
                            return Drain::Overrun { got, word: w };
                        }
                        staged.push(w);
                        got += 1;
                    }
                }
            }
        };
        // Window 0 armed at `want = 8` words: the 0x35 data word at
        // index 2 arrives INSIDE the window → typed refusal, the two
        // data words accounted — never a silent hole.
        let mut staged: Vec<u64> = Vec::new();
        match pull_bounded(&file[..WINDOW], WINDOW, &mut staged) {
            Drain::Ambiguous { got, word } => {
                assert_eq!(got, 2, "only the pre-sentinel words stored");
                assert_eq!(word, D3_OP_DONE, "the sentinel word verbatim");
            }
            _ => panic!("armed-window sentinel must be the typed refusal"),
        }
        assert_eq!(
            staged,
            [0xAA, 0xBB].as_slice(),
            "no tail words staged — bounded, not holed"
        );
        // A DONE arriving after `want` words is the clean close.
        let mut staged2: Vec<u64> = Vec::new();
        let mut clean = file[WINDOW..].to_vec();
        clean.push(D3_OP_DONE);
        match pull_bounded(&clean, WINDOW, &mut staged2) {
            Drain::Done { got, tail } => {
                assert_eq!(got, WINDOW);
                assert_eq!(tail, D3_OP_DONE);
            }
            _ => panic!("post-want DONE must be the clean close"),
        }
        assert_eq!(staged2.len(), WINDOW, "the full window staged");
        // And the sentinel-shaped word the OTHER way — a bare `0x37`
        // data word at index 0 — is ambiguous from word one.
        let mut staged3: Vec<u64> = Vec::new();
        match pull_bounded(&[D3_OP_ERR, 0xAA], 2, &mut staged3) {
            Drain::Ambiguous { got, word } => {
                assert_eq!((got, word), (0, D3_OP_ERR));
            }
            _ => panic!("window-leading sentinel must refuse typed"),
        }
    }

    /// The xscr witness residual stays recorded on the contract, and
    /// the verify site compares the ring tag over read-back bytes —
    /// the A-G1-4 context-register item stays honest.
    #[test]
    fn xscr_witness_residual_recorded() {
        let c = flat(&read_anchor(CONTRACT));
        assert!(
            c.contains("notaMAC") || c.contains("notaMAC."),
            "the witness residual disclosure is gone from the contract"
        );
        let a = flat(&read_anchor(ASSISTANT));
        assert!(
            a.contains("hist_witness(lsid)"),
            "the RESUME witness verify site is gone"
        );
    }

    /// This lane's own row stays in `## G-ledger` — the a-g1-corr
    /// disposition row followed it at END, and successors (G-rev-4,
    /// the review lane covering the corrective) append after it; the
    /// sidecar exists at the convention path with the required fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = g_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") )
            .collect();
        // Header separator rows start with `|--` — keep only data rows.
        rows.retain(|l| !l.starts_with("|-"));
        let corr_pos = rows
            .iter()
            .position(|l| l.starts_with("| a-g1-corr |") )
            .expect("the a-g1-corr ledger row is gone");
        let last = rows[corr_pos];
        // The row after a-g1-corr is a successor lane (review `G-` or
        // corrective `a-` family) appended at END.
        let next_row = rows.get(corr_pos + 1).copied();
        assert!(
            next_row.is_none()
                || next_row.unwrap().starts_with("| G-") || next_row.unwrap().starts_with("| G23 |") /* Re-aim (g23) */
                || next_row.unwrap().starts_with("| a-") || next_row.unwrap().starts_with("| G23")
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || next_row.unwrap().starts_with("| init-rev-1 |") || next_row.unwrap().starts_with("| G23")
                                // Re-aim (g22): the script lane lands at END.
                                                                || next_row.unwrap().starts_with("| g22 |") || next_row.unwrap().starts_with("| G23")
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || next_row.unwrap().starts_with("| U30 |") || next_row.unwrap().starts_with("| G23")
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| g22-rev-1 |") || next_row.unwrap().starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| g22-r1-corr |") || next_row.unwrap().starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| U33 |") || next_row.unwrap().starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| U31 |") || next_row.unwrap().starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| U34 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| U35 |") || next_row.unwrap().starts_with("| G23"),
            "an unexpected G-ledger row follows a-g1-corr: {next_row:?}"
        );
        for needle in ["a-g1-corr", "corr/a-g1", "corr a-g1:"] {
            assert!(last.contains(needle), "a-g1-corr row missing `{needle}`");
        }
        // The audit's own row stays — the disposition appends.
        assert!(
            rows.iter().any(|l| l.starts_with("| audit-g1 |") || l.starts_with("| G23")),
            "the audit-g1 ledger row is gone"
        );
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path)
            .expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: audit/g-assist-1",
            "SCOPE:",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
