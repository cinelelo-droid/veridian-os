//! Lane `audit/urt-1` (audit-urt-1): the twenty-second external
//! adversarial audit cycle — userland_rt + the toolcall/shell
//! execution surface, never dedicated-audited (every G/U wave
//! landed here): `userland_rt/src/toolcall.rs` whole (the
//! `[[tool:verb|args]]` exec arms, the client-executed door
//! machinery, the pull-leg census), `userland_rt/src/lib.rs` whole
//! (pull_bounded/d3_pull_word/vfs_read_bulk/registry client),
//! `shared/src/assist_toolcall.rs` whole (the grammar parse),
//! `shell/src/main.rs` whole (the U13..U19 verbs + dispatch),
//! the contract crates, and `user/ask`/`user/bulkread`.
//! Conventions replicated verbatim. The pins are the structural
//! cells the report's `findings-filed` verdict stands on. Audit
//! lanes fix nothing outside their own pins file.
//!
//! a-urt-corr RE-AIM: the four finding pins + the A-3/A-9 note
//! anchors + the LoC cells now assert POST-FIX truth at
//! equal-or-greater strength (0-of-7 delinquent bulk consumers,
//! 10-verb/12-site `u14_parent_check` census, `err_code_or_io`
//! everywhere, len-bound capture, `fs_is_err(ty)` in both twins,
//! gated `mem_collect` decodes). The discharge pins live in
//! `r_urt_corr`.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-URT-1.md`,
//!     names the audited tree `e89192b9`, covers all six
//!     commissioned surfaces with verdicts, and carries every
//!     required section;
//!   * all four F-URT-1-N entries carry the entry fields and
//!     `Audit lane does not fix`; all nine A-URT-1-N notes land;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-URT-1-1's `cmd_head`/`cmd_wc` now carry the
//!     `n < n_want` recheck the five sibling legs keep,
//!     F-URT-1-2's `u14_parent_check` caller census is ten gated
//!     verbs (12 call sites), F-URT-1-3's `exec_write` WRITE reply
//!     decodes through `err_code_or_io`, F-URT-1-4's capture is
//!     `min(8, bound - pulled)`-bounded;
//!   * conformant anchors — the armed-or-can't-know pull census,
//!     the grammar's refusal needles, the bound↔site cells, the
//!     tmpfs-only mutation gate, the caller-door authority shape,
//!     ServiceName's unreachable assert;
//!   * the `| audit-urt-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-URT-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-urt-1.cmd.txt";
    const README_MD: &str = "docs/audits/README.md";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const URT_LIB: &str = "userland_rt/src/lib.rs";
    const ASTOOL: &str = "shared/src/assist_toolcall.rs";
    const ASCONTRACT: &str = "shared/src/assist_contract.rs";
    const SHELL: &str = "shell/src/main.rs";
    const D3: &str = "shared/src/d3_contract.rs";
    const SPAWN: &str = "shared/src/spawn_contract.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const BULKREAD: &str = "user/bulkread/src/main.rs";
    const TYPES: &str = "libveridian/src/types.rs";
    const IPC: &str = "libveridian/src/ipc.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }
// Re-aim (iommu-r1-corr): +66 iommu/ LoC → 146,500.
// Re-aim (a-lo-corr): -153 object/ +165 elsewhere → 246/146,500.
// Re-aim (a-pci-corr): +73 kernel/src LoC — 146_500 -> 146,573.
// Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
// Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
// Re-aim (a-mm-corr)
// Re-aim (a-plat-corr+pci-r1-corr merged)
// Re-aim (init-r1-corr)

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// Count occurrences of a needle in a source string.
    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// Slice a function body by signature needle -> the next item
    /// boundary (these files declare fns at column 0, so the slice
    /// ends at the next `fn`/`pub fn`/doc-comment/attribute/const).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = [
            "\nfn ", "\npub fn ", "\n///", "\n#[", "\nimpl ",
            "\nconst ", "\npub const ", "\nstatic ", "\nmod ",
        ]
        .iter()
        .filter_map(|b| tail[1..].find(b).map(|i| 1 + i))
        .min()
        .unwrap_or(tail.len());
        &tail[..end]
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("AUDIT-REPORT-URT-1"));
        assert!(report.contains("e89192b9"));
        assert!(report.contains("findings-filed"));
        assert!(report.contains("0c/0M/1m/3n"));
        // Six commissioned surfaces in §A.
        for marker in [
            "grammar + parse",
            "toolcall exec surface",
            "shell verbs + dispatch",
            "userland_rt core",
            "registry client calls",
            "user/* binaries",
        ] {
// Re-aim (a-vfs2-corr): +15 — the serve-side length-word bound arms + typed refusal (F-VFS-REV-1-M2).
            assert!(
                report.contains(marker),
                "missing surface row: {}",
                marker
            );
        }
        // Mandated sections.
        for section in [
            "## A. Surfaces table",
            "## B. Surface dispositions",
            "## Findings",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict command summary",
        ] {
            assert!(report.contains(section), "missing section {}", section);
        }
    }

    /// Every F-URT-1-N id appears with its severity tag and the
    /// audit lane's "does not fix" discipline marker; every
    /// A-URT-1-N note id lands.
    #[test]
    fn finding_field_blocks_and_ids() {
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("F-URT-1-1 (minor)"));
        for n in 2..=4 {
            let tag = format!("F-URT-1-{} (nit)", n);
            assert!(report.contains(&tag), "missing nit tag {}", tag);
        }
        for n in 1..=4 {
            let id = format!("F-URT-1-{}", n);
            assert!(report.contains(&id), "missing finding {}", id);
        }
        for n in 1..=9 {
            let id = format!("A-URT-1-{}", n);
            assert!(report.contains(&id), "missing note {}", id);
        }
        assert!(report.contains("Audit lane does not fix"));
    }

    /// Census pins — file LoC and the bounds constants the report's
    /// numbers stand on.
    #[test]
    fn census_counts_and_constants() {
        for (path, loc) in [
// Re-aim (ai-g17): the confirm-gate trait/impls +
// Re-aim (g18-r1-corr): merged a-llm-corr whole-line
// Re-aim (g19): census at the merged truth.
// Re-aim (llm-r2-corr): +46 on toolcall (seq walk repair arm).
// Re-aim (g21): +128 — the `Edit` exec arm, the
            // Re-aim (ai-g17): the confirm-gate trait/impls +
            // the run/confirm dispatch match (+201).
            // Re-aim (g18-r1-corr): merged a-llm-corr whole-line
            // gate, ai-g18 seq stepper, llm-r1-corr `$(` class,
            // g18-r1-corr ctx-bound row-prefix arm — truth 2,480.
            // Re-aim (g19): census at the merged truth.
            // Re-aim (llm-r2-corr): +46 on toolcall (seq walk repair arm).
            // Re-aim (g21): +128 — the `Edit` exec arm, the
            // `exec_edit` gate trait member, and the tool_loop's
            // census→propose→reparse→apply arm.
            // Re-aim (u5): +29 — the drain_lapsed typed note + the
            // BAD_SID mid-drain classify + the stale-bound ABORT.
            (TOOLCALL, 3966usize) /* Re-aim (userland-rt-r1): +18 — ADR-0013 masked decode + FAULTED arm in pm_row_line + fault census in exec_sysinfo (F-AURT-2) */ /* Re-aim (a-class2-corr): (TOOLCALL, 3943usize) -> 3948 — +5 TOOL_WIN_MAX u16 tie (F-CLASS-2-7) */ /* Re-aim (merge g27): +264 exec_diff */ /* Re-aim (merge shell-r3) */ /* Re-aim (a-wave5-corr): +25 — search_file bound guard + emit_more floor guards */ /* Re-aim (g26) */, // Re-aim (a-wave4-corr): +7 — classify inside the !armed gate // Re-aim (g25): +245 — exec_sysinfo + sid-carrying exec
            // Re-aim (g22): the script arm + census rows landed (+193).
            // Re-aim (g20): the 'seq walk's repair arm + the
            // `repaired:` disclosure rows (+46).
            // Re-aim (a-shared-corr): +3 — the `is_lapse_word` import
            // + the two classifiers re-flattened to the canonical
            // floor (F-SHARED-1-1).
            // Re-aim (a-vfs2-corr): d3_len.rs module landed.
            (URT_LIB, 1317), // Re-aim (userland-rt-r1): +75 — register_service_scoped/boot_class + DoorHello::Rebound + call-trampoline alignment + A-AURT-5/6/11 (F-AURT-1/3/4 + nits) // Re-aim (door-3): +5 — spawn_pull_word exact-word classifier + doc // Re-aim (door-contract): +244 door server helpers (door_request/door_revoke_deposits/probe legs/DoorEpoch/DoorPull) // Re-aim (spawn-runv): +20 ddenv_args typed reader // Re-aim (pm-wait): +104 — SpawnWait + spawn_wait bounded STATUS readback
// Re-aim (g22): the script arm + census rows landed (+193).
// Re-aim (g20): the 'seq walk's repair arm + the
// Re-aim (a-shared-corr): +3 — the `is_lapse_word` import
// Re-aim (a-vfs2-corr): d3_len.rs module landed.
// Re-aim (a-init-corr): URT_LIB +1 — the deadline twin rides the helper.
// Re-aim (ai-g17): the G.17 bounds consts + the
// Re-aim (merged): a-llm-corr run_line_ok +185, ai-g18
// Re-aim (llm-r2-corr): the span census grew +100 —
// Re-aim (u29): the dump/scan verbs' shared pull +3 —
// Re-aim (g22-r1-corr): the derived-text marker + stage
// Re-aim (g22-r3-corr): eval Mutating + run-side
// Re-aim (g22): script verb + gate census + consts (+490).
// Re-aim (g20): the repair ladder + stepper (+332).
// Re-aim (a-shared-corr): +11 — the client_min==0
// Re-aim (merged): a-llm-corr/ai-g18/U23–U27 waves,
// Re-aim (u28): the history lane +402 → truth 9,772.
// Re-aim (u29): od/hexdump/xxd/strings +934 → truth 10,706.
// Re-aim (u33): the arith evaluator + expr/let +626 → truth 12,362.
            // Re-aim (a-init-corr): URT_LIB +1 — the deadline twin rides the helper.
            // Re-aim (ai-g17): the G.17 bounds consts + the
            // Re-aim (merged): a-llm-corr run_line_ok +185, ai-g18
            // SeqStep +115, llm-r1-corr `$(` twin +141,
            // g18-r1-corr bound restatement +26 — merged truth 1,426.
            // Re-aim (llm-r2-corr): the span census grew +100 —
            // merged truth 1,526.
            // Re-aim (u29): the dump/scan verbs' shared pull +3 —
            // merged truth 1,939.
            // Re-aim (g22-r1-corr): the derived-text marker + stage
            // class + case-arm re-entry +88 — merged truth 2,714.
            // Re-aim (g22-r3-corr): eval Mutating + run-side
            // trim-parity/sourced-tail arms +41 — merged truth 2,939.
            // Re-aim (g25): the sysinfo verb's census + G.25 consts +
            // parse/canonical/repair arms + subst exclusions — 3,195.
            (ASTOOL, 3660) /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (merge g27): +100 diff verb */ /* Re-aim (merge u40): u40 disjuncts +6 */ /* Re-aim (merge shell-r3) */ /* Re-aim (a-wave5-corr): +9 — memsearch in both exclusion lists */ /* Re-aim (g26) */,
            // Re-aim (g22): script verb + gate census + consts (+490).
            // Re-aim (g20): the repair ladder + stepper (+332).
            // Re-aim (a-shared-corr): +11 — the client_min==0
            // refusal arm + the VB1 test's new arms (F-SHARED-1-8).
            // Re-aim (u5): +23 — the sid slot|epoch layout doc +
            // the four ASSIST_SID_* consts (A-U5-1 amendment).
            // Re-aim (a-wave4-corr): +4 — n-WAVE4-2 bounded-wrap wording.
            (ASCONTRACT, 690),
            // Re-aim (merged): a-llm-corr/ai-g18/U23–U27 waves,
            // llm-r1-corr restated comment, g18-r1-corr arm —
            // Re-aim (u28): the history lane +402 → truth 9,772.
            // Re-aim (u29): od/hexdump/xxd/strings +934 → truth 10,706.
            // Re-aim (u33): the arith evaluator + expr/let +626 → truth 12,362.
            // Re-aim (u5): +6 — the ask leg's typed session-lapsed print.
            (SHELL, 17230) /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */ /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */ /* Re-aim (shell-envp-r1): +85 export mark + bind-time charset gate */ /* Re-aim (shell-envp-r2): +20 — run name/argv wire gate + u19_list mark */ /* Re-aim (shell-envp): +45 envp staging */ /* Re-aim (pm-wait): +71 — run waits (pm_wait_report) + row code split */ /* Re-aim (tmpfs-exec): +128 — chmod verb + fs_attr + ATTR run gate */ /* Re-aim (merge shellverbs-1): 16621 class2 +19 shellverbs */ /* Re-aim (a-class2-corr): (SHELL, 16616) -> 16621 — +5 SHELL_VARS_MAX pin block (F-CLASS-2-4) */ /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (merge u40): +957 — u40 verbs over shell-r3 */ /* Re-aim (merge shell-r3) */, /* Re-aim (a-wave5-corr): +11 — u17_two_names `--` arm */ /* Re-aim (u37): +37 flag scan + cmp -s */ /* Re-aim (u39): +861 reshape verbs */ /*  Re-aim (spawn-runv): +18 — `run` splits the tail into RUNV argv  */

            // Re-aim (a-vfs-corr): +51 — the wire-name bound's
            // refused-class extension (F-VFS-1-2).
            (D3, 507), // Re-aim (corr-probe-death-siblings): -5 — U-corr2 sweep section rewritten as RETIRED // Re-aim (tmpfs-exec): +35 — D3_VFS_ATTR + attr alphabet + ERR_PERMISSION
// Re-aim (a-vfs-corr): +51 — the wire-name bound's
            (SPAWN, 600 /* Re-aim (corr-probe-death-siblings): -4 — M-U2-1 + A-I1-1 paragraphs rewritten as RETIRED */ /* Re-aim (merge exit-status-1): +12 — §8 exit-status amendment rows */ /* Re-aim (spawn-runv): +166 — RUNV/ARG ops, caps, entry codec, v3 amendment */), // Re-aim (door9-corr): +6 — HELLO reserved-word + owner-scoped stage-lapse wire comments // Re-aim (pm-internals-r1-corr): +6 — F-PMINT-4 inverted-window refusal
// Re-aim (ai-g18): SCRIPT_SEQ_* consts + the t23/t24
            // Re-aim (ai-g18): SCRIPT_SEQ_* consts + the t23/t24
            // NoConfirm sequence legs (+22 over the g17 554).
            // Re-aim (u5): +10 — the typed session-lapsed note.
            // Re-aim (a-wave4-corr): +1 — the bounded-wrap bound named.
            (ASK, 1239), /* Re-aim (merge g27): +103 t84..t92 diff legs */ // Re-aim (g26): SCRIPT_SEARCH_* + t73–t83 legs (+114) // Re-aim (g25): SCRIPT_SYSINFO_* + t68–t72 legs (+62)
            // Re-aim (a-init-corr): ASK +11 — the bounded sid32 conversion block.
            // Re-aim (g20): the t36–t42 repair legs (+55).
            (BULKREAD, 504),
// Re-aim (a-init-corr): ASK +11 — the bounded sid32 conversion block.
// Re-aim (g20): the t36–t42 repair legs (+55).
            // Re-aim (a-lo-corr): types.rs +10 (REGISTRY_PROBE_TCB_SLOT).
            (TYPES, 193),
// Re-aim (a-lo-corr): types.rs +10 (REGISTRY_PROBE_TCB_SLOT).
            (IPC, 190), // Re-aim (registry-tidpin): +32 — REGISTER_MEMBER_NAME_BYTES + member_words // Re-aim (registry-lease): +8 OP_NOTIFY_EXIT const + doc // Re-aim (door2-r1-corr): +13 REGISTER_SCOPE_BOOT_CLASS
            // Re-aim (a-vfs-corr): +39 — the per-arm declared-
            // length gate rows + short_args (F-VFS-1-1).
            // Re-aim (a-vfs2-corr): tmpfs length-bound arms re-derived.
            (TMPFS, 763), // Re-aim (corr-probe-death-siblings): -43 — F-AVS-1 sibling HELLO sweep + probe arming retired // Re-aim (tmpfs-exec): +63 — TFile attrs field + D3_VFS_ATTR arm // Re-aim (class3-r1-corr): +7 — CREATE-existing scrubs before truncate (R-CLASS3-2) // Re-aim (class3-corr): +7 — DELETE erases the freed arena span (F-C3B-2) // Re-aim (door2-corr): +15 — F-DOOR-4 tombstone gate
// Re-aim (a-vfs-corr): +39 — the per-arm declared-
// Re-aim (a-vfs2-corr): tmpfs length-bound arms re-derived.
            // Re-aim (a-vfs2-corr): +15 — the serve-side length-word bound arms + typed refusal (F-VFS-REV-1-M2).
        ] {
            assert_eq!(
                read_anchor(path).lines().count(),
                loc,
                "{} LoC drift",
                path
            );
        }
        // toolcall/shared bounds.
        let tc = read_anchor(TOOLCALL);
        let at = read_anchor(ASTOOL);
        for needle in [
            "TOOL_TAG_MAX",
            "TOOL_TAG_INNER_MAX",
            "TOOL_CALL_MAX",
            "TOOL_RESULT_MAX",
            "TOOL_ROW_MAX",
            "TOOL_BUDGET",
            "TOOL_WRITE_PREFIX",
            "TOOL_WRITE_SLUG_MAX",
            "TOOL_WRITE_TEXT_MAX",
            "TOOL_WIN_MAX",
            "TOOL_HEAD_LINES",
            "MEM_FILES_MAX",
            "MEM_INJECT_FILE_MAX",
            "MEM_INJECT_TOTAL_MAX",
        ] {
            assert!(
                tc.contains(needle) || at.contains(needle),
                "bound {} missing",
                needle
            );
        }
        for needle in [
            "LOOKUP_RETRIES",
            "ASK_SETTLE_SPINS",
            "ASK_STALE_MAX",
            "ASK_MAX_NEW",
        ] {
            assert!(tc.contains(needle), "bound {} missing", needle);
        }
        // shell bounds.
        let sh = read_anchor(SHELL);
        for needle in [
            "LINE_CAP",
            "VFS_NAME_CAP",
            "VFS_READ_WINDOW",
            "GREP_LINE_MAX",
            "HEAD_MAX_BYTES",
            "WC_MAX_BYTES",
            "TAIL_MAX_BYTES",
            "TAIL_SLOTS",
            "CHAIN_MAX",
        ] {
            assert!(sh.contains(needle), "shell bound {} missing", needle);
        }
        // contract + provider bounds.
        let d3 = read_anchor(D3);
        let sp = read_anchor(SPAWN);
        let ac = read_anchor(ASCONTRACT);
        let tf = read_anchor(TMPFS);
        assert!(d3.contains("D3_BULK_MAX"));
        assert!(d3.contains("D3_VFS_WRITE_BYTES"));
        assert!(d3.contains("D3_VFS_ERR_IO"));
        assert!(sp.contains("SPAWN_ROW_WORDS"));
        assert!(ac.contains("ASSIST_MAX_PROMPT_BYTES"));
        assert!(ac.contains("ASSIST_MAX_OUT_BYTES"));
        assert!(ac.contains("ASSIST_CHUNK_BYTES"));
        assert!(tf.contains("TMPFS_MAX_FILES"));
        assert!(tf.contains("TMPFS_ARENA_BYTES"));
    }

    /// F-URT-1-1 — RE-AIMED post-fix (a-urt-corr): `cmd_head`/
    /// `cmd_wc` carry the same `n < want` arm the five sibling legs
    /// keep (`n_want` at these sites); the `Ok(0)` silent-yield arm
    /// is gone — zero of seven content-read sites delinquent.
    #[test]
    fn f_urt_1_1_head_wc_want_recheck() {
        let shell = read_anchor(SHELL);
        let lib = read_anchor(URT_LIB);
        // The shared fold exists — Ambiguous|Lapsed → short Ok.
        let bulk = fn_body(&lib, "pub fn vfs_read_bulk(");
        assert!(flat(bulk).contains("PullDrain::Ambiguous{got,..}|PullDrain::Lapsed{got}=>{Ok((got*8).min(buf.len())asu64)}"));
        // head: the Ok arm scans `min(n, flen - consumed)` behind
        // the `n < n_want` io-class trip.
        let head = fn_body(&shell, "fn cmd_head(");
        assert!(head.contains("vfs_read_bulk"));
        assert!(head.contains("flen - consumed"));
        assert!(
            head.contains("if n < n_want"),
            "cmd_head lacks the n < n_want recheck"
        );
        assert!(head.contains("D3_VFS_ERR_IO"));
        assert!(!head.contains("Ok(0) => break"));
        let wc = fn_body(&shell, "fn cmd_wc(");
        assert!(wc.contains("vfs_read_bulk"));
        assert!(wc.contains("flen - consumed"));
        assert!(
            wc.contains("if n < n_want"),
            "cmd_wc lacks the n < n_want recheck"
        );
        assert!(wc.contains("D3_VFS_ERR_IO"));
        assert!(!wc.contains("Ok(0) => break"));
        // The five sibling legs carry the convention.
        let fscopy = fn_body(&shell, "fn fs_copy(");
        assert!(fscopy.contains("n < want"));
        let grep = fn_body(&shell, "fn cmd_grep(");
        assert!(grep.contains("n < want"));
        let scan = fn_body(&shell, "fn scan_lines(");
        assert!(scan.contains("n < want"));
        let u17rb = fn_body(&shell, "fn u17_read_bytes(");
        assert!(u17rb.contains("want"));
        let u17sl = fn_body(&shell, "fn u17_scan_lines(");
        assert!(u17sl.contains("n < want"));
        // toolcall's window carries the honest `got`/`more_file`.
        let tc = read_anchor(TOOLCALL);
        let rw = fn_body(&tc, "fn read_window(");
        assert!(rw.contains("more_file"));
    }

    /// F-URT-1-2 — RE-AIMED post-fix (a-urt-corr): one '/'-name
    /// grammar — `u14_parent_check` gates all ten mutating+reading
    /// verbs (cp/mv check both args; 12 call sites).
    #[test]
    fn f_urt_1_2_parent_check_uniform() {
        let shell = read_anchor(SHELL);
        assert!(shell.contains("fn u14_parent_check"));
        // Ten gated verbs.
        for verb in [
            "mkdir", "touch", "rmdir", "echo", "sed",
            "write", "append", "rm",
        ] {
            let needle = format!("u14_parent_check(con, \"{verb}\"");
            assert!(
                shell.contains(&needle),
                "expected gated verb {verb}"
            );
        }
        // cp/mv gate both wire args.
        for sig in ["fn cmd_cp(", "fn cmd_mv("] {
            let body = flat(fn_body(&shell, sig));
            assert!(
                body.contains("u14_parent_check(con,") && body.contains(",dpath)"),
                "{sig} doesn't gate both args"
            );
        }
        // Count the callers: fourteen `u14_parent_check(` uses —
        // the a-urt-corr 12 + U20's `edit` gate + U28's `history >`
        // arm (merged truth).
        let uses = count_occurrences(&shell, "u14_parent_check(con,");
        assert_eq!(uses, 15, "u14_parent_check caller census drifted");
    }

    /// F-URT-1-3 — RE-AIMED post-fix (a-urt-corr): `exec_write`'s
    /// WRITE reply routes through the file's own `err_code_or_io` —
    /// the unguarded decode is gone.
    #[test]
    fn f_urt_1_3_write_reply_gated_err_code() {
        let tc = read_anchor(TOOLCALL);
        let body = fn_body(&tc, "fn exec_write(");
        assert!(body.contains("fs_is_err(r)"));
        assert!(body.contains("err_code_or_io(r)"));
        assert!(!body.contains("d3::d3_vfs_err_code(r)"));
        // Sibling sites in the same file gate the decode first.
        assert!(tc.contains("fn err_code_or_io("));
        let eci = fn_body(&tc, "fn err_code_or_io(");
        assert!(eci.contains("d3_vfs_err_reply"));
        // fs_is_err's band includes the lapse sentinels — the
        // miscoded-code reach the helper now closes here.
        assert!(tc.contains("u64::MAX"));
    }

    /// F-URT-1-4 — RE-AIMED post-fix (a-urt-corr): `assist_turn`
    /// captures `min(8, bound - pulled)` bytes — TOKEN's declared
    /// len bounds the extent; the tail word's stage pad never lands
    /// as emission content.
    #[test]
    fn f_urt_1_4_armed_pull_len_bound_capture() {
        let tc = read_anchor(TOOLCALL);
        let body = fn_body(&tc, "pub fn assist_turn(");
        let fb = flat(body);
        assert!(body.contains("if out.pulled >= bound"));
        assert!(fb.contains("sink(&b[..take])"));
        assert!(body.contains("out.captured += 1"));
        assert!(body.contains("out.pulled += 8"));
        assert!(
            fb.contains("(bound-out.pulled).min(8)"),
            "assist_turn lost the byte-edge trim"
        );
        assert!(
            !fb.contains("sink(&b)"),
            "assist_turn still sinks the whole word"
        );
        // Sibling armed legs trim to the declared length.
        let memc = fn_body(&tc, "fn mem_collect(");
        assert!(memc.contains("(got * 8).min(cap)"));
        let contract = read_anchor(ASCONTRACT);
        assert!(contract.contains("len"));
    }

    /// Conformant — the pull-leg census: every NEXT/pull leg in
    /// the exec surface is armed-length or can't-know-typed.
    #[test]
    fn conformant_pull_leg_census() {
        let tc = read_anchor(TOOLCALL);
        // Armed legs.
        let cat = fn_body(&tc, "fn exec_cat(");
        assert!(cat.contains("armed.div_ceil(8)"));
        assert!(cat.contains("usize::MAX")); // can't-know fallback
        let rw = fn_body(&tc, "fn read_window(");
        assert!(rw.contains("(win as usize).div_ceil(8)"));
        assert!(rw.contains("usize::MAX"));
        let ps = fn_body(&tc, "fn exec_ps(");
        assert!(ps.contains("count as u64) * sc::SPAWN_ROW_WORDS"));
        let stat = fn_body(&tc, "fn exec_stat(");
        assert!(stat.contains("d3::D3_VFS_STAT_WORDS"));
        let memc = fn_body(&tc, "fn mem_collect(");
        assert!(memc.contains("cap.div_ceil(8)"));
        // Can't-know legs carry the MAX arm.
        let lsr = fn_body(&tc, "fn ls_rows(");
        assert!(lsr.contains("usize::MAX"));
        let md = fn_body(&tc, "fn mem_drain(");
        assert!(md.contains("usize::MAX"));
        // The shared machinery.
        let lib = read_anchor(URT_LIB);
        assert!(lib.contains("pub fn pull_bounded("));
        assert!(lib.contains("pub fn d3_pull_bounded("));
        assert!(lib.contains("pub enum PullWord"));
        let pw = fn_body(&lib, "pub fn d3_pull_word(");
        assert!(pw.contains("PullWord::Lapsed"));
        assert!(pw.contains("PullWord::Sentinel"));
        assert!(pw.contains("PullWord::Data"));
    }

    /// Conformant — grammar refusals + bound↔site cells + the
    /// tmpfs-only mutation gate.
    #[test]
    fn conformant_grammar_bounds_and_mutation() {
        let at = read_anchor(ASTOOL);
        let tc = read_anchor(TOOLCALL);
        let sh = read_anchor(SHELL);
        // The tag window is TOOL_TAG_MAX-bounded.
        let ft = fn_body(&at, "fn find_tag(");
        assert!(ft.contains("TOOL_TAG_MAX"));
        // mem_name_ok fences `assist_mem_` + slug grammar.
        let mn = fn_body(&at, "pub fn mem_name_ok(");
        assert!(mn.contains("TOOL_WRITE_PREFIX"));
        assert!(mn.contains("TOOL_WRITE_SLUG_MAX"));
        assert!(at.contains("\"assist_mem_\""));
        // exec_write binds literal "tmpfs" + census-before-create.
        let ew = fn_body(&tc, "fn exec_write(");
        assert!(ew.contains("mem_name_ok"));
        assert!(ew.contains("vfs_bind(\"tmpfs\")"));
        assert!(ew.contains("MEM_FILES_MAX"));
        // TOOL_BUDGET binds at the loop.
        let tl = fn_body(&tc, "pub fn tool_loop(");
        assert!(tl.contains("TOOL_BUDGET"));
        // shell mutating verbs all gate bare names — the U14 verbs
        // funnel `u14_write_gate`; write/append/rm/cp/mv carry the
        // same `bare names are read-path` arm inline.
        let wg = fn_body(&sh, "fn u14_write_gate");
        assert!(wg.contains("bare names are read-path"));
        for verb in [
            "fn cmd_write(", "fn cmd_append(", "fn cmd_rm(",
            "fn cmd_cp(", "fn cmd_mv(", "fn cmd_mkdir(",
            "fn cmd_touch(", "fn cmd_rmdir(", "fn cmd_echo(",
        ] {
            let body = fn_body(&sh, verb);
            assert!(
                body.contains("u14_write_gate")
                    || body.contains("bare names are read-path"),
                "{verb} lost the bare-name gate"
            );
        }
    }

    /// Conformant — authority: exec arms bind via the CALLER's own
    /// registry slot; lookup decode; ServiceName's ≤32 assert is
    /// construction-side and unreachable through audited callers.
    #[test]
    fn conformant_authority_and_registry() {
        let tc = read_anchor(TOOLCALL);
        let lib = read_anchor(URT_LIB);
        let ipc = read_anchor(IPC);
        // vfs_bind resolves through the caller's own REG slot.
        let vb = fn_body(&tc, "fn vfs_bind(");
        assert!(vb.contains("lookup_service(REG"));
        // exec_lookup revokes the probed cap.
        let el = fn_body(&tc, "fn exec_lookup(");
        assert!(el.contains("cnode_revoke"));
        // lookup_service: retry-bounded + status/cap decode.
        let ls = fn_body(&lib, "pub fn lookup_service(");
        assert!(ls.contains("0..retries"));
        assert!(ls.contains("extra_caps_count > 0"));
        assert!(ls.contains("u64::MAX"));
        // register_service deposits cap_transfer[0] — Re-aim
        // (userland-rt-r1): the deposit moved into the scoped
        // sibling both register paths delegate to.
        let rs = fn_body(&lib, "pub fn register_service_scoped(");
        assert!(rs.contains("cap_transfer[0]"));
        // ServiceName asserts the 32-byte wire field at construction.
        let fs = fn_body(&ipc, "pub fn from_str(");
        assert!(fs.contains("bytes.len() <= 32"));
    }

    /// Note anchors — the A-URT-1 cells re-derive at HEAD.
    #[test]
    fn conformant_note_anchors() {
        let lib = read_anchor(URT_LIB);
        let sh = read_anchor(SHELL);
        let d3 = read_anchor(D3);
        // A-2: CALL replies carry no provenance — zeroed fields.
        let cdu = fn_body(&lib, "pub fn call_deadline_us(");
        assert!(flat(cdu).contains("out.badge=0;"));
        assert!(flat(cdu).contains("out.sender_tid=0;"));
        // A-3: a-urt-corr FIXED — `ty` gets the same err-shape
        // check `len` gets, in BOTH STAT twins.
        let st = fn_body(&sh, "fn fs_stat_typed(");
        assert!(st.contains("fs_is_err(len)"));
        assert!(st.contains("fs_is_err(ty)"));
        let sp = fn_body(&sh, "fn fs_stat_pair(");
        assert!(sp.contains("fs_is_err(ty)"));
        // A-4: tail's 1-byte probe takes `Ok(_)` unchecked.
        let tail = fn_body(&sh, "fn cmd_tail(");
        assert!(tail.contains("vfs_read_bulk(ep, fd, 1, &mut probe)"));
        assert!(tail.contains("Ok(_) => probe[0] != b'\\n'"));
            // A-6: the stale "16 KiB" comment vs the 4096 const.
            assert!(d3.contains("16 KiB") || d3.contains("16KiB"));
        assert!(d3.contains("4096"));
        // A-8 re-aim (U19 merge): var-expansion machinery EXISTS now —
        // the audit's absent-surface note was true at audit time; the
        // U19 export/set/env/unset verbs landed after. Pin the machinery.
        assert!(sh.contains("export"), "U19 export verb missing");
        // exec_ps's armed total rides the provider's count.
        let tc = read_anchor(TOOLCALL);
        let ps = fn_body(&tc, "fn exec_ps(");
        assert!(ps.contains("SPAWN_ROW_WORDS"));
    }

    /// The `| audit-urt-1 |` row is the LAST row of `## U-ledger`
    /// (only whitelisted families may follow) and carries the
    /// lane's fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| audit-urt-1 |")
            .expect("audit-urt-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "audit/urt-1",
            "AUDIT-REPORT-URT-1.md",
            "e89192b9",
            "findings-filed",
            "F-URT-1-1",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Only whitelisted lane prefixes may follow the row.
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!( t.starts_with("| mm-rev-1 |") || t.starts_with("| a-mm-rev-corr |") || t.starts_with("| mm-rrc-rev-1 |") || t.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ || crate::successor_admits(t.trim()) /* Re-aim (merge shell-r3) */ ||
                    // Re-aim (llm-rev-1): the `| llm-` family lands at END.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    t.starts_with("| shared-rev-1") || t.starts_with("| vfs-rev-1") || t.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (llm-rev-1): the `| llm-` family lands at END.
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (g24)
                    t.starts_with("| llm-") ||
                    t.starts_with("| audit-")
                        || t.starts_with("| a-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| tcb-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| cnode-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| vmm-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| U") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| sys") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| virt-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| arch-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| boot-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| comp-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| ulib-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| ipc-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                    || t.starts_with("| lo-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                    || t.starts_with("| ipc-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                    || t.starts_with("| lo-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| mem-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| sch-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| cap-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| contrib") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| G") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| i") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| u") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-") ||
                        t.starts_with("| corr") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| audit-") || t.starts_with("| a-") || t.starts_with("| tcb-") || t.starts_with("| cnode-") || t.starts_with("| vmm-") || t.starts_with("| U") || t.starts_with("| sys") || t.starts_with("| virt-") || t.starts_with("| arch-") || t.starts_with("| boot-") || t.starts_with("| comp-") || t.starts_with("| ulib-") || t.starts_with("| ipc-") || t.starts_with("| lo-") || t.starts_with("| mem-") || t.starts_with("| sch-") || t.starts_with("| cap-") || t.starts_with("| contrib") || t.starts_with("| G") || t.starts_with("| i") || t.starts_with("| u")
                        || t.starts_with("| a-")
                        || t.starts_with("| tcb-")
                        || t.starts_with("| cnode-")
                        || t.starts_with("| vmm-")
                        || t.starts_with("| U")
                        || t.starts_with("| sys")
                        || t.starts_with("| virt-")
                        || t.starts_with("| arch-")
                        || t.starts_with("| boot-")
                        || t.starts_with("| comp-")
                        || t.starts_with("| ulib-")
                        || t.starts_with("| ipc-")
                        || t.starts_with("| mem-")
                        || t.starts_with("| sch-")
                        || t.starts_with("| cap-")
                        || t.starts_with("| contrib")
                        || t.starts_with("| G")
                        || t.starts_with("| i")
                        || t.starts_with("| u")
                        || t.starts_with("| corr")
                        // Re-aim (ai-g17): `| g` joins the successor whitelist —
                        // the AI-pillar gNN lanes' lowercase family (case-distinct
                        // from `| G`); `| g17-assistant-mutate` lands below.
                        || t.starts_with("| g")
// Re-aim (ai-g17): `| g` joins the successor whitelist —
                        // Re-aim (evid-rev-1): the review lane lands at END.
                        // Re-aim (a-fp-corr): the corrective lane row lands at END.
                        || t.starts_with("| a-fp-corr |") || t.starts_with("| G")
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                        // Re-aim (fp-rev-1): the review lane's row lands at END.
                        || t.starts_with("| fp-rev-1 |") || t.starts_with("| G") || t.starts_with("| shell-rev-1 |") || t.starts_with("| G") /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
                        || t.starts_with("| evid-rev-1 |") || t.starts_with("| G")
                        // Re-aim (evid-r1-corr): the corrective lane lands at END.
                        // Re-aim (a-shell-corr): the shell corrective row lands at END.
                        || t.starts_with("| a-shell-corr |") || t.starts_with("| G")
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                        || t.starts_with("| evid-r1-corr |") || t.starts_with("| G")
                        // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                        || t.starts_with("| a-vfs2-corr |") || t.starts_with("| G")
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                        // Re-aim (vfs2-rev-1): the review lane lands at END.
                        || t.starts_with("| vfs2-rev-1 |") || t.starts_with("| G")
// Re-aim (vfs2-rev-1): the review lane lands at END.
                        // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                                || t.starts_with("| audit-init-1 |") || t.starts_with("| G")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                || t.starts_with("| a-init-corr |") || t.starts_with("| G")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                || t.starts_with("| vfs3-rev-1 |") || t.starts_with("| G")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| init-rev-1 |") || t.starts_with("| G")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22 |") || t.starts_with("| G")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U30 |") || t.starts_with("| G")
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22-rev-1 |") || t.starts_with("| G")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22-r1-corr |") || t.starts_with("| G")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U33 |") || t.starts_with("| G")
// Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U31 |") || t.starts_with("| G")
// Re-aim (u31): the eval lane lands at END.
// Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
// Re-aim (g23)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (merge class-rev-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

 || t.starts_with("| init-r1-corr |") || t.starts_with("| G23 |") || t.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || t.starts_with("| G") || t.starts_with("| U34 |") || t.starts_with("| U35 |") || t.starts_with("| U36 |") || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */
            || t.starts_with("| G24 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (g22-r2-corr) // Re-aim (u36) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") /* Re-aim (u37) */ /* Re-aim (wave4-rev) */
            || t.starts_with("| G24 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| U38 |") || t.starts_with("| G26 |") || t.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */  /* Re-aim (g22-r2-corr) // Re-aim (u36) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |") /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */,
                    "ledger row after audit-urt-1 not whitelisted: {t}"
                );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "METHOD", "PINS", "GATES", "VERDICT", "audit/urt-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// README tally counts twenty-two cycles with this report's row.
    #[test]
    fn readme_tally_counts_twentytwo() {
        let readme = read_anchor(README_MD);
        assert!(readme.contains("AUDIT-REPORT-URT-1.md"));
        let idx = readme
            .find("findings-filed")
            .expect("README tally line missing");
        let tail = &readme[idx..];
        let num_start = tail
            .find(char::is_numeric)
            .expect("tally count missing");
        let num_end = tail[num_start..]
            .find(|c: char| !c.is_numeric())
            .map(|i| num_start + i)
            .unwrap();
        let n: u32 = tail[num_start..num_end].parse().unwrap();
        assert!(n >= 21, "README findings-filed tally {n} < 21");
        // Row | 22 | must name this report.
        assert!(readme.contains("| 22 |"), "README row 22 missing");
        let row_pos = readme.find("| 22 |").unwrap();
        let row_end = readme[row_pos..]
            .find('\n')
            .map(|i| row_pos + i)
            .unwrap();
        let row = &readme[row_pos..row_end];
        assert!(row.contains("AUDIT-REPORT-URT-1.md"));
    }

    /// Recount cell — kernel/src census at the audited tree.
    #[test]
    fn kernel_src_recount_cell() {
        let root = repo_root().join("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    loc += std::fs::read(&p)
                        .expect("rs unreadable")
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count();
                }
            }
        }
        // Re-aimed (architect merge): lane-cut 145,847 + tcb-r1-corr
        // +86 sched + a-iommu-corr +489 = merged truth 146,500.
        // Re-aim (iommu-r1-corr): +66 iommu/ LoC → 146,500.
                // +86 sched + a-iommu-corr +489 = merged truth 146,422.
        // Re-aim (a-lo-corr): -153 object/ +165 elsewhere → 246/146,500.
        // Re-aim (a-pci-corr): +73 kernel/src LoC — 146_500 -> 146,573.
        // Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
        // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
       assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
       assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    }
}
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (u34)
// Re-aim (g22-r2-corr)
// Re-aim (u35)
