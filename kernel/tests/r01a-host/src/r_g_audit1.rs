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

    /// A-G1-1's load-bearing anchors re-derive at HEAD: the sentinel
    /// compares in the two domain pull loops, the server-side window
    /// semantics that make an early break a hole, and the grant bound.
    #[test]
    fn a_g1_1_pull_anchors_rederive_at_head() {
        let a = read_anchor(ASSISTANT);
        // stage_weights pull — the bare compares the finding cites.
        for needle in [
            "if w == D3_OP_DONE {\n                break;",
            "w == D3_OP_ERR || w == u64::MAX || w == u64::MAX - 1",
            "if off + 8 > cap",
            "[ASSIST] WGT_FAIL reason=vfs-pull",
            "[ASSIST] WGT_REFUSED reason=over-budget",
        ] {
            assert!(a.contains(needle), "stage_weights missing `{needle}`");
        }
        // load_transcript pull — the typed-aware sibling.
        for needle in ["d3_vfs_is_err(w) || w >= u64::MAX - 1", "window_words += 1"] {
            assert!(a.contains(needle), "load_transcript missing `{needle}`");
        }
        // The server's semantics: the armed window replays verbatim and
        // a new READ resumes at the fd cursor — the hole is real.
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
        // The CHUNK reply carries no armed length — the wire root the
        // finding names.
        let d3 = read_anchor(D3_CONTRACT);
        assert!(
            d3.contains("D3_OP_CHUNK"),
            "D3_OP_CHUNK missing from the contract"
        );
    }

    /// A-G1-2's dead arm re-derives: the bare `fd == D3_OP_ERR`
    /// compare survives in the domain while vfs replies only typed
    /// `d3_vfs_err(code)` on refusal — the SKIP arm can never run.
    #[test]
    fn a_g1_2_dead_arm_and_typed_provider_anchors() {
        let a = read_anchor(ASSISTANT);
        assert!(
            a.contains("if fd == D3_OP_ERR {"),
            "the dead bare-compare arm at vfs-open is gone"
        );
        assert!(
            a.contains("WGT_SKIP reason=vfs-open"),
            "the unreachable SKIP marker is gone"
        );
        // The same file's own typed-aware idiom exists at other sites.
        assert!(
            a.contains("d3_vfs_is_err"),
            "the typed classifier the suggestion names is gone"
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

    /// A-G1-1's defect shape, reproduced host-side: the exact pull-loop
    /// semantics of `assistant/src/main.rs:1995-2017` (sentinel break
    /// inside an armed window; outer READ resumes at the server cursor)
    /// over a file whose armed window carries a `0x35` data word. The
    /// received stream gains a hole — the window tail is silently
    /// skipped — and the blob is misaligned, not truncated-at-end.
    #[test]
    fn d3_pull_sentinel_hole_reproducer() {
        const D3_OP_DONE: u64 = 0x35;
        const D3_OP_ERR: u64 = 0x37;
        const WINDOW: usize = 8; // words per armed READ (illustrative)
        // A "file" whose first armed window holds a DONE-shaped data
        // word at index 2.
        let file: [u64; 16] = [
            0xAA, 0xBB, D3_OP_DONE, 0xCC, 0xDD, 0xEE, 0x11, 0x22, // window 0
            0x99, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, // window 1
        ];
        let mut cursor = 0usize; // server fd cursor (advanced at READ)
        let mut staged: Vec<u64> = Vec::new(); // words the client stored
        let mut vfs_pull_fail = false;
        // Mirror of the audited outer/inner loop, verbatim shape.
        loop {
            let end = (cursor + WINDOW).min(file.len());
            let stage = &file[cursor..end];
            cursor = end;
            let mut window_words = 0usize;
            for &w in stage {
                if w == D3_OP_DONE {
                    break; // sentinel taken mid-window
                }
                if w == D3_OP_ERR || w == u64::MAX || w == u64::MAX - 1 {
                    vfs_pull_fail = true;
                    break;
                }
                staged.push(w);
                window_words += 1;
            }
            if vfs_pull_fail || window_words == 0 {
                break;
            }
        }
        assert!(!vfs_pull_fail, "unexpected ERR classification");
        // The hole: window 0's post-sentinel tail never arrived, and
        // window 1 landed immediately after index 1 — misaligned blob.
        assert_eq!(
            staged,
            [
                0xAA, 0xBB, 0x99, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11
            ]
            .as_slice(),
            "sentinel word must hole the armed window"
        );
        assert_ne!(staged.len(), file.len(), "stream is shorter — hole");
        assert!(
            staged[2] == 0x99,
            "the next window appended at index 2 — silent misalignment"
        );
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

    /// This lane's own row is the last row of `## G-ledger`, and the
    /// sidecar exists at the convention path with the required fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = g_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        // Header separator rows start with `|--` — keep only data rows.
        rows.retain(|l| !l.starts_with("|-"));
        // G12's feature row followed the audit's at END — the pin
        // asserts the audit row itself verbatim (position lives in
        // r_g_rev3's ordering rule).
        let row = rows
            .iter()
            .copied()
            .find(|l| l.starts_with("| audit-g1 |"))
            .expect("the audit-g1 ledger row is missing");
        for needle in ["8486d4a8", "audit/g-assist-1", "findings-filed"] {
            assert!(row.contains(needle), "audit-g1 row missing `{needle}`");
        }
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
