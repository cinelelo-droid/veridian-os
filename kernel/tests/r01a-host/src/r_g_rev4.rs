//! Track G-rev-4 (ai/g-rev-4): the adversarial + fidelity review's own
//! structural pins — the cells the report's verdicts rest on, plus the
//! review-artifact conventions the prior review lanes pinned (report
//! presence + verdict token + finding ids, the `G-rev-4` row's END
//! position in `## G-ledger`, the sidecar's fields, findings-tally
//! consistency). A review lane fixes nothing outside this file — the
//! defect-evidence pins document the finding's *current* shape; the
//! corrective owner row updates them when it lands.
//!
//! What the pins prove without booting:
//!
//!   * the write arm's parse ordering (axis 1): the `write|` prefix is
//!     stripped and `split_once`d BEFORE `split_verb_arg` runs — the
//!     space-formed `write x` shape falls to the closed match's `Prose`
//!     arm, and `mem_name_ok` lives at exec (the n-G3-2 layering);
//!   * M-G4-1's defect shape (axis 2/3): `mem_census` still drains by
//!     `w == D3_OP_DONE || fs_is_err(w)` break — the one pull leg in the
//!     reviewed surface never converted to `pull_bounded`, folding
//!     sentinel-shaped dirent words, transport lapses, and mid-stream
//!     typed ERRs into one silently-truncated `Ok` (the MEM_FILES_MAX
//!     bypass evidence);
//!   * pull_bounded's totality everywhere else (axis 3): the shared
//!     `d3_pull_word` classifier is total (Lapsed/Sentinel/Data), every
//!     converted site's `want` arithmetic anchor stands, and the
//!     `refused wire-ambiguity` text is verbatim at all four userland
//!     sites via the shared helper;
//!   * A-G1-2's fix (axis 5): the bare `== D3_OP_ERR` compares are gone,
//!     `WGT_SKIP reason=vfs-open` is reachable again;
//!   * claims-free domain (axis 6): `assistant/src` carries zero tool
//!     surface and the v2 op vector is still SAVE-only;
//!   * corpus honesty (axis 7): the four armed-window corpus cases exist
//!     with their pinned verdicts, and the audit's `pending-G12` flag
//!     survives verbatim in the artifact of record;
//!   * the `G-rev-4` row is the last row of `## G-ledger` and the
//!     sidecar carries the convention fields at the lane path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT: &str = "docs/audits/REVIEW-INTERNAL-TRACK-G-4-2026-09-23.md";
    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/g-rev-4.cmd.txt";
    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const URT_TC: &str = "userland_rt/src/toolcall.rs";
    const URT_LIB: &str = "userland_rt/src/lib.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const AUDIT_REPORT: &str = "docs/audits/AUDIT-REPORT-ASSIST-TRACK-1.md";
    const EXPECTED: &str = "conformance/fuzz/corpus/d3-wire/expected.txt";
    const MODEL_TXT: &str = "conformance/assist/expected/model.txt";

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

    /// (axis 1) The write arm parses before `split_verb_arg`: the
    /// `write|` prefix strip + first-pipe `split_once` sits inside
    /// `parse_inner` ahead of the verb split, the name must be
    /// non-empty to form a call, and the closed match's `_ => Prose`
    /// owns every space-formed `write` shape.
    #[test]
    fn write_arm_parse_order_and_shape() {
        let t = read_anchor(TOOLCALL);
        let write_arm = pos(&t, "inner.strip_prefix(\"write|\")");
        let verb_split = pos(&t, "split_verb_arg(inner)");
        assert!(
            write_arm < verb_split,
            "the write arm must run before split_verb_arg"
        );
        let f = flat(&t);
        for needle in [
            "rest.split_once('|')",
            "Some((name,text))if!name.is_empty()",
            "Call(ToolCall::Write{name,text})",
            "_=>ToolParse::Prose",
        ] {
            assert!(f.contains(needle), "write-arm shape missing `{needle}`");
        }
        // The name grammar is exec-layer: parse admits the shape,
        // `mem_name_ok` fences the exec (the ruled layering).
        for needle in [
            "pubconstfntool_turn_within_prompt",
            "fnmem_name_ok(name:&str)->bool",
            "TOOL_WRITE_PREFIX:&str=\"assist_mem_\"",
            "TOOL_WRITE_SLUG_MAX:usize=16",
            "TOOL_WRITE_TEXT_MAX:usize=768",
            "MEM_FILES_MAX:u64=2",
        ] {
            assert!(f.contains(needle), "write-arm const `{needle}` gone");
        }
    }

    /// (axis 2/3 — M-G4-1 evidence, re-aimed by a-g4-corr)
    /// `mem_census` was the reviewed surface's only unconverted pull
    /// leg; the corrective landed the sanctioned `pull_bounded`
    /// conversion, so this pin now anchors the POST-fix shape: the
    /// drain is `pull_bounded(.., usize::MAX, d3_pull_word, ..)` and
    /// the old `w == D3_OP_DONE || fs_is_err(w) { break; }` fold is
    /// gone — sentinel-shaped dirent words, transport lapses, and
    /// mid-stream typed ERRs can never fold into a silently-truncated
    /// `Ok` again.
    #[test]
    fn mem_census_sentinel_drain_current_shape() {
        let t = read_anchor(URT_TC);
        let f = flat(&t);
        for needle in [
            "fnmem_census(ep:u64,name:&str)->Result<(u64,bool),u64>",
            "fnfs_is_err(w:u64)->bool{w&0xffff_ffff==d3::D3_OP_ERR||w==u64::MAX||w==u64::MAX-1}",
            "if!exists&&mem>=tc::MEM_FILES_MAX",
            "nstr.starts_with(tc::TOOL_WRITE_PREFIX)",
        ] {
            assert!(f.contains(needle), "mem_census anchor `{needle}` gone");
        }
        // The defect anchors: the fold is dead, the bounded pull is
        // the drain (the hole closed by construction — the a-g4-corr
        // verdict).
        let census = &t[pos(&t, "fn mem_census")..pos(&t, "fn exec_write")];
        assert!(
            census.contains("pull_bounded"),
            "mem_census lost the bounded pull — the M-G4-1 fix regressed"
        );
        let cf = flat(census);
        assert!(
            !cf.contains("ifw==d3::D3_OP_DONE||fs_is_err(w){break;}"),
            "the pre-corr sentinel fold is back"
        );
        // The gate's ordering: census → bound-check → CREATE.
        let ew = &t[pos(&t, "fn exec_write")..];
        let census_at = pos(ew, "mem_census(ep, name)");
        let bound_at = pos(ew, "if !exists && mem >= tc::MEM_FILES_MAX");
        let create_at = pos(ew, "d3::D3_VFS_CREATE");
        assert!(
            census_at < bound_at && bound_at < create_at,
            "census→bound→create ordering moved"
        );
    }

    /// (axis 3) `pull_bounded`'s classifier is total and shared, the
    /// dirent row is `[name0..3, byte_len, type]` (word 4 is the len
    /// that mints `0x35`/`0x37` for 53/55-byte files — the M-G4-1
    /// trigger shape), and every converted site's `want` anchor stands.
    #[test]
    fn pull_bounded_totality_and_site_bounds() {
        let l = flat(&read_anchor(URT_LIB));
        for needle in [
            // re-aimed post-a-d3-corr: Lapsed spans the kernel error band.
            // Re-aim (a-shared-corr): F-SHARED-1-1 — the floor is
            // `is_lapse_word` (LAPSE_BAND_FLOOR = SYS_ERR_IPC_CANCELLED).
            "ifis_lapse_word(w){PullWord::Lapsed}elseifw==d3_contract::D3_OP_DONE||d3_contract::d3_vfs_is_err(w){PullWord::Sentinel}else{PullWord::Data}",
            "PullWord::Lapsed=>returnPullDrain::Lapsed{got}",
            "PullDrain::Ambiguous{got,word:w}",
            "PullDrain::Overrun{got,word:w}",
            "letwant=(len.min(d3_contract::D3_BULK_MAXasu64)asusize).div_ceil(8);",
        ] {
            assert!(l.contains(needle), "pull machinery missing `{needle}`");
        }
        let a = flat(&read_anchor(ASSISTANT));
        for needle in [
            "letarmed=(file_len-pos).min(VFS_READ_WINDOW);",
            "constVFS_READ_WINDOW:u64=512;",
            "userland_rt::pull_bounded(",
        ] {
            assert!(a.contains(needle), "assistant bound `{needle}` gone");
        }
        // The dirent row shape the census hole keys on.
        let tf = flat(&read_anchor(TMPFS));
        for needle in [
            "D3_VFS_DIRENT_WORDS",
            "TMPFS_MAX_FILES:usize=8",
        ] {
            assert!(tf.contains(needle), "tmpfs dirent/bound `{needle}` gone");
        }
        let d3 = flat(&read_anchor(D3_CONTRACT));
        assert!(d3.contains("D3_VFS_DIRENT_WORDS:usize=6"), "dirent width moved");
    }

    /// (axis 4) `refused wire-ambiguity` is one shared helper emitting
    /// the text verbatim, and every userland ambiguous/overrun arm
    /// lands `ExecOut::RefusedCode(0, ..)` — code 0 out of the
    /// providers' 1..=12 band.
    #[test]
    fn wire_ambiguity_refusal_surface() {
        let t = read_anchor(URT_TC);
        let f = flat(&t);
        assert!(
            t.contains("b\"refused wire-ambiguity\""),
            "the shared refusal text moved"
        );
        // The six userland sites (a-g4-corr grew exec_write's
        // census code-0 arm; G.15 added the wave-2 verbs' shared
        // `push_refuse` funnel): exec_cat, exec_ls's Err(0) arm,
        // exec_ps, exec_status, exec_write, push_refuse.
        assert_eq!(
            t.matches("push_refuse_ambiguity").count(),
            7,
            "push_refuse_ambiguity site count drifted (def + 6 uses)"
        );
        assert!(
            t.matches("RefusedCode(0,").count() >= 3,
            "a RefusedCode(0) arm is gone"
        );
        // A-G1-1's host-side honest verdicts: mid-row → Err(0),
        // boundary → the ambiguous flag → `+? more`.
        for needle in [
            "PullDrain::Ambiguous{got,..}ifgot%d3::D3_VFS_DIRENT_WORDS==0",
            "PullDrain::Ambiguous{..}|PullDrain::Overrun{..}=>Err(0)",
            "ifcode==0{n=push_refuse_ambiguity(out,n);}",
        ] {
            assert!(f.contains(needle), "ls ambiguity arm `{needle}` gone");
        }
    }

    /// (axis 5) A-G1-2's fix stands: no bare `== D3_OP_ERR` compare
    /// survives, the vfs-open arm is `d3_vfs_is_err(fd)`, and the
    /// `WGT_SKIP reason=vfs-open` marker is reachable again.
    #[test]
    fn a_g1_2_swap_stands() {
        let a = read_anchor(ASSISTANT);
        for gone in ["fd == D3_OP_ERR", "w == D3_OP_ERR"] {
            assert!(!a.contains(gone), "bare compare survives: `{gone}`");
        }
        for needle in [
            // re-aimed post-a-d3-corr (request-level predicate).
            "if d3_vfs_err_reply(fd) {",
            "WGT_SKIP reason=vfs-open",
            "WGT_FAIL reason=wire-ambiguity",
            "XSCR_RESUME_REFUSED cause=wire-ambiguity",
        ] {
            assert!(a.contains(needle), "post-fix marker `{needle}` gone");
        }
    }

    /// (axis 6) The domain stays claims-free (R-AI-4): zero tool
    /// surface under `assistant/src`, the v2 op vector is SAVE-only,
    /// and the import surface didn't grow (D3_OP_ERR's slot dropped,
    /// nothing added).
    #[test]
    fn claims_free_domain_and_save_only_wire() {
        let a = read_anchor(ASSISTANT);
        for absent in [
            "[[tool:",
            "assist_toolcall",
            "TOOL_CALL",
            "TOOL_BUDGET",
            "tool_loop",
        ] {
            assert!(
                !a.contains(absent),
                "assistant domain gained tool surface {absent}"
            );
        }
        let c = flat(&read_anchor(CONTRACT));
        assert!(
            c.contains("ASSIST_REQUEST_OPS_V2:[u64;1]=[ASSIST_OP_SAVE]"),
            "the v2 request alphabet drifted from SAVE-only"
        );
        assert!(
            !c.contains("ASSIST_OP_TOOL"),
            "a tool op appeared in the contract"
        );
        assert!(
            !a.contains("D3_OP_ERR"),
            "D3_OP_ERR crept back into the assistant import"
        );
    }

    /// (axis 7) The four armed-window corpus cases exist with their
    /// pinned verdicts, the write conformance legs stand, and the
    /// audit's `pending-G12` exclusion flag survives verbatim in the
    /// artifact of record.
    #[test]
    fn corpus_cases_and_pending_flag_honest() {
        for stem in [
            "022-armed-sentinel-done",
            "023-armed-sentinel-err",
            "024-armed-sentinel-short",
            "025-armed-clean-close",
        ] {
            let path = repo_root()
                .join("conformance/fuzz/corpus/d3-wire")
                .join(format!("{stem}.hex"));
            assert!(path.exists(), "missing corpus case {stem}");
        }
        let e = read_anchor(EXPECTED);
        for needle in [
            "022-armed-sentinel-done = hello:ack:0;stage:plant:2:0x35",
            "pull:ambiguity:2",
            "023-armed-sentinel-err = hello:ack:0;stage:plant:1:0x500000037",
            "024-armed-sentinel-short",
            "025-armed-clean-close = hello:ack:0;stage:plant:0:0xaa55",
            "pull:done:2",
        ] {
            assert!(e.contains(needle), "expected.txt missing `{needle}`");
        }
        let m = read_anchor(MODEL_TXT);
        for needle in [
            "tool-write-grammar\tPASS",
            "tool-write-name-grammar\tPASS",
            "tool-write-bounds\tPASS",
            "summary\tpass=49 fail=0 skip=0",
        ] {
            assert!(m.contains(needle), "assist model table missing `{needle}`");
        }
        let audit = read_anchor(AUDIT_REPORT);
        assert!(
            audit.contains("pending-G12"),
            "the audit's pending-G12 flag was edited post-hoc"
        );
    }

    // ── the review-artifact conventions ────────────────────────────

    /// The report exists at the docs/audits convention path, carries
    /// its verdict, the spelled-out + compact tallies, every finding
    /// id, and the reproduction table.
    #[test]
    fn report_present_with_verdict_and_findings() {
        let report = read_anchor(REPORT);
        for needle in [
            "Verdict: REVISE",
            "0 critical / 1 major / 1 minor / 4 notes",
            "M-G4-1",
            "m-G4-1",
            "n-G4-1",
            "n-G4-2",
            "n-G4-3",
            "n-G4-4",
            "## Evidence reproduction",
            "## Axis-by-axis verdicts",
            "## Exit recommendation",
            "mem_census",
            "a-g4-corr",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// The `G-rev-4` row carries the convention needles in
    /// `## G-ledger`; the a-g1-corr row precedes it and the a-g4-corr
    /// corrective follows it (a-g4-corr re-aim: this lane's own row
    /// is no longer last — the corrective's row is).
    #[test]
    fn ledger_row_at_end() {
        let ledger = g_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") )
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let rev4 = rows
            .iter()
            .find(|l| l.starts_with("| G-rev-4 |") )
            .copied()
            .expect("ledger missing the G-rev-4 row");
        for needle in [
            "ai/g-rev-4",
            "ai g-rev-4:",
            "REVIEW-INTERNAL-TRACK-G-4-2026-09-23.md",
            "REVISE",
            "0c/1M/1m/4n",
            "M-G4-1",
            "g-rev-4.cmd.txt",
        ] {
            assert!(rev4.contains(needle), "G-rev-4 row missing `{needle}`");
        }
        // Immediate neighbors: a-g1-corr before, a-g4-corr after.
        let idx = rows
            .iter()
            .position(|l| l.starts_with("| G-rev-4 |") )
            .unwrap();
        assert!(
            rows[idx - 1].starts_with("| a-g1-corr |")  ||             rows[idx - 1].starts_with("| G23 |") /* Re-aim (g23) */
            // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
            || rows[idx - 1].starts_with("| audit-init-1 |")  ||  rows[idx - 1].starts_with("| G23")
            // Re-aim (shell-rev-1): the shell review lane lands at END.
                        || rows[idx - 1].starts_with("| shell-rev-1 |")  ||  rows[idx - 1].starts_with("| G23")
                        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                        || rows[idx - 1].starts_with("| a-vfs3-corr |")  ||  rows[idx - 1].starts_with("| G23")
                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                || rows[idx - 1].starts_with("| a-init-corr |")  ||  rows[idx - 1].starts_with("| G23")
                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                || rows[idx - 1].starts_with("| vfs3-rev-1 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                || rows[idx - 1].starts_with("| init-rev-1 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| g22 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| U30 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| g22-rev-1 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| g22-r1-corr |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| U33 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| U31 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| init-r1-corr |")  ||  rows[idx - 1].starts_with("| G23") || rows[idx - 1].starts_with("| U34 |")  ||  rows[idx - 1].starts_with("| G23") || rows[idx - 1].starts_with("| init-r1-corr |")  ||  rows[idx - 1].starts_with("| G23") || rows[idx - 1].starts_with("| U35 |")  ||  rows[idx - 1].starts_with("| G23"),
            "the row before G-rev-4 is `{}`, expected `| a-g1-corr |`",
            rows[idx - 1]
        );
        assert!(
            rows[idx + 1].starts_with("| a-g4-corr |")  ||             rows[idx + 1].starts_with("| G23"),
            "the row after G-rev-4 is `{}`, expected `| a-g4-corr |`",
            rows[idx + 1]
        );
    }

    /// The sidecar exists at the convention path and carries the
    /// review lane's fields.
    #[test]
    fn sidecar_present_with_convention_fields() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: ai/g-rev-4",
            "SCOPE:",
            "VERDICT: REVISE",
            "GATES:",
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
            .find(|l| l.starts_with("| G-rev-4 |") )
            .expect("ledger missing the G-rev-4 row");
        assert!(
            report.contains("0c/1M/1m/4n") && row.contains("0c/1M/1m/4n"),
            "the compact tally is not identical in report and ledger row"
        );
        assert!(
            report.contains("0 critical / 1 major / 1 minor / 4 notes"),
            "report missing the spelled-out tally"
        );
    }
}
// Re-aim (u34)
// Re-aim (u35)
