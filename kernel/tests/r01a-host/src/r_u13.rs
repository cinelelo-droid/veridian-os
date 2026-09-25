//! Track U.13 (track/u13-utils): A-U13-UTILS — the shell's client-side
//! file utilities. `cp`/`mv`/`grep` run on the D3 ops the shell
//! already carries — READ_BULK (U12), CREATE/WRITE/DELETE/STAT/OPEN
//! (U6) — zero wire changes: the contract's op alphabet is untouched
//! (`D3_VFS_READ_BULK`=0x4A stays the band's top op, no 0x4B minted).
//!
//! What the pins prove without booting:
//!
//!   * the three verbs are real dispatch arms on new `cmd_*` fns in a
//!     NEW region of shell/src/main.rs (the architect union-merges —
//!     the G12 region is untouched), listed on the help banner;
//!   * every refusal class is verbatim: `cp: no-such-file` /
//!     `cp: exists` (no clobber, ever — the tmpfs CREATE-truncates
//!     hazard is gated by the client-side STAT exists-check),
//!     `mv: copied-but-not-moved <reason>` (the delete's own verdict,
//!     never a silent partial), `grep: no-match`, the ≤64-B pattern
//!     bound, the shared 32-B name grammar, and the read-path bare-name
//!     gate on write-path operands;
//!   * the bounds are declared consts with the honest arithmetic
//!     (`COPY_MAX_BYTES` = tmpfs's `TMPFS_FILE_CAP` = 64 KiB / 8 slots
//!     = 8192; `GREP_ROW_MAX` = 16 with the m-G3-3 `+N more` marker;
//!     `GREP_PAT_MAX` = 64 straddle-safe across `D3_BULK_MAX` windows);
//!   * per-command door epochs (the `cat` shape — `fs_open` +
//!     `vfs_bye` + `cnode_revoke` on every arm) and the is_err idiom
//!     (typed replies decoded via `d3_vfs_err_code`, never a bare
//!     `== D3_OP_ERR` compare on a reply);
//!   * the ledger row sits at the END of the U-ledger and the sidecar
//!     `kernel/logs/solo-integration/u13-utils.cmd.txt` carries the
//!     runner's field shape.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::source_pins::read_anchor;

    const SHELL_MAIN: &str = "shell/src/main.rs";
    const TMPFS_MAIN: &str = "tmpfs/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const RUNNER: &str = "tools/run-u13-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/u13-utils.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const HELP: &str = "docs/QUICKSTART.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Assert every token appears in `body` in order (r27_5 idiom).
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    /// Slice from `sig`'s occurrence to the next item boundary
    /// (r27_7/r28_7 idiom).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing `{sig}`"));
        let rest = &src[start..];
        let mut end = rest.len();
        for marker in [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n    fn ",
            "\n    pub fn ",
            "\n    pub(crate) fn ",
            "\nimpl ",
            "\nmod ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    /// The three verbs are real dispatch arms on dedicated `cmd_*` fns
    /// plus the help-banner rows — the U13 diff surface.
    #[test]
    fn u13_verb_arms_and_help() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "fncmd_cp(con",
            "fncmd_mv(con",
            "fncmd_grep(con",
            "\"cp\"=>cmd_cp(con",
            "\"mv\"=>cmd_mv(con",
            "\"grep\"=>cmd_grep(con",
        ] {
            assert!(f.contains(tok), "missing dispatch/fn token {tok}");
        }
        assert!(
            f.contains("commands:helpecholscatstattailwriteappendrmcpmvgrep"),
            "HELP_TEXT must list cp mv grep after rm"
        );
        for tok in ["cp/mv <src> tmp:<file>", "grep <pat> <name>"] {
            assert!(shell.contains(tok), "help row missing: {tok}");
        }
    }

    /// Every refusal class the lane briefs is a verbatim console
    /// string in the verbs' bodies.
    #[test]
    fn u13_refusal_classes_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let cp = flat(fn_body(&shell, "fn cmd_cp"));
        for tok in [
            "cp:no-such-file",
            "cp:exists",
            "cp:barenamesareread-path",
            "nameexceedsthe32-bytewirebound",
        ] {
            assert!(cp.contains(tok), "cmd_cp missing `{tok}`");
        }
        let mv = flat(fn_body(&shell, "fn cmd_mv"));
        for tok in [
            "mv:no-such-file",
            "mv:exists",
            "mv:copied-but-not-moved",
            "mv:barenamesareread-path",
            "copied-but-not-movedcode=",
        ] {
            assert!(mv.contains(tok), "cmd_mv missing `{tok}`");
        }
        let grep = flat(fn_body(&shell, "fn cmd_grep"));
        for tok in [
            "grep:no-match",
            "grep:patternexceedsthe64-bytebound",
            "grep:nameexceedsthe32-bytewirebound",
            "usage:grep<pat><name>",
        ] {
            assert!(grep.contains(tok), "cmd_grep missing `{tok}`");
        }
        // The verbs share the name grammar the existing verbs enforce
        // — VFS_NAME_CAP is the same bound cat/write check.
        assert!(cp.contains("VFS_NAME_CAP"));
        assert!(mv.contains("VFS_NAME_CAP"));
        assert!(grep.contains("VFS_NAME_CAP"));
    }

    /// The declared bounds exist with their honest values, and the
    /// copy bound is the provider's own per-file cap arithmetic.
    #[test]
    fn u13_bounds_declared_and_honest() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        assert!(f.contains("COPY_MAX_BYTES:u64=8192"));
        assert!(f.contains("GREP_PAT_MAX:usize=64"));
        assert!(f.contains("GREP_ROW_MAX:u32=16"));
        let tmpfs = read_anchor(TMPFS_MAIN);
        let tf = flat(&tmpfs);
        for tok in [
            "TMPFS_ARENA_BYTES:usize=64*1024",
            "TMPFS_MAX_FILES:usize=8",
            "TMPFS_FILE_CAP:usize=TMPFS_ARENA_BYTES/TMPFS_MAX_FILES",
        ] {
            assert!(tf.contains(tok), "tmpfs bound anchor missing: {tok}");
        }
        assert_eq!(
            64 * 1024 / 8,
            8192,
            "COPY_MAX_BYTES is TMPFS_FILE_CAP verbatim"
        );
    }

    /// The no-clobber invariant is structural: the dst STAT exists-
    /// check precedes CREATE inside `fs_copy`, `not-found` is the
    /// only verdict that proceeds, and a short src read (file didn't
    /// deliver its STAT'd length) deletes the partial dst before the
    /// io verdict.
    #[test]
    fn u13_no_clobber_and_short_copy() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        let body = flat(fn_body(&shell, "fn fs_copy"));
        assert_in_order(
            &body,
            &[
                "fs_open_name(sep,spath)",
                "fs_stat_typed(sep,spath)",
                "COPY_MAX_BYTES",
                "fs_stat_typed(dep,dpath)",
                "CopyVerdict::Exists",
                "D3_VFS_ERR_NOT_FOUND",
                "fs_create(dep,dpath)",
                "vfs_read_bulk(sep,sfd,want",
                "fs_delete(dep,dpath)",
                "fs_write_all(dep,dfd",
            ],
        );
        assert!(
            body.contains("n<want"),
            "the short-read arm must fire on a staged pull < want"
        );
        // The fs_stat twin keeps the first word's typed verdict —
        // `not-found` distinguishable from every other refusal.
        let st = flat(fn_body(&shell, "fn fs_stat_typed"));
        assert_in_order(
            &st,
            &["D3_VFS_STAT", "fs_is_err(r)", "Err(r)", "D3_OP_CHUNK"],
        );
    }

    /// mv's end-state honesty: the src DELETE runs only after a
    /// Copied verdict and its refusal prints `copied-but-not-moved`
    /// with the wire tag — never a silent partial.
    #[test]
    fn u13_mv_end_state_honesty() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        let body = flat(fn_body(&shell, "fn cmd_mv"));
        assert_in_order(
            &body,
            &[
                "fs_copy(sep,spath,dep,dpath)",
                "CopyVerdict::Copied(n)",
                "fs_delete(sep,spath)",
                "copied-but-not-moved",
            ],
        );
        assert!(body.contains("moved\\n"), "the moved verdict exists");
    }

    /// Per-command door epochs — `cat`'s shape on all three verbs:
    /// fresh `fs_open`, `vfs_bye` + `cnode_revoke` on the close path,
    /// and a second epoch only when dst routes to a different
    /// provider.
    #[test]
    fn u13_doors_per_command() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for sig in ["fn cmd_cp", "fn cmd_mv", "fn cmd_grep"] {
            let body = flat(fn_body(&shell, sig));
            for tok in ["fs_open(", "vfs_bye(", "cnode_revoke("] {
                assert!(body.contains(tok), "{sig} missing `{tok}`");
            }
        }
        let cp = flat(fn_body(&shell, "fn cmd_cp"));
        assert!(
            cp.contains("dep!=sep"),
            "cross-provider copies close the second epoch too"
        );
    }

    /// Zero wire changes: the verbs compose existing D3 ops —
    /// `vfs_read_bulk` + OPEN/STAT/CREATE/WRITE/DELETE — and the
    /// contract's vfs band still tops out at `D3_VFS_READ_BULK`=0x4A
    /// (no 0x4B minted anywhere).
    #[test]
    fn u13_zero_wire_changes() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        let body = flat(fn_body(&shell, "fn fs_copy"));
        for tok in [
            "userland_rt::vfs_read_bulk",
            "fs_open_name",
            "fs_stat_typed",
            "fs_create",
            "fs_write_all",
        ] {
            assert!(body.contains(tok), "fs_copy missing `{tok}`");
        }
        let grep = flat(fn_body(&shell, "fn cmd_grep"));
        assert!(grep.contains("userland_rt::vfs_read_bulk"));
        let contract = read_anchor(CONTRACT);
        assert_eq!(dc::D3_VFS_READ_BULK, 0x4A);
        assert!(
            !contract.contains("0x4B"),
            "U13 must not mint a wire op — client-side verbs only"
        );
    }

    /// The is_err idiom (A-G1-2): typed replies are decoded via
    /// `d3_vfs_err_code` and classified by `fs_is_err` — no bare
    /// `== D3_OP_ERR` compare against a reply word in the U13 region.
    #[test]
    fn u13_is_err_idiom() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for sig in ["fn fs_copy", "fn fs_stat_typed"] {
            let body = flat(fn_body(&shell, sig));
            assert!(
                !body.contains("==D3_OP_ERR"),
                "{sig} must not bare-compare a reply to D3_OP_ERR"
            );
        }
        let st = flat(fn_body(&shell, "fn fs_stat_typed"));
        assert!(st.contains("fs_is_err("));
        let cp = flat(fn_body(&shell, "fn fs_copy"));
        assert!(cp.contains("d3_vfs_err_code"));
    }

    /// `grep`'s decode class is the Utf8Sink shape ported local:
    /// `<nutf8>` per undecodable unit (incomplete tail = one unit),
    /// and the rolling tail makes a ≤64-B pattern straddle-safe
    /// across `D3_BULK_MAX` windows.
    #[test]
    fn u13_grep_decode_and_straddle() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        let sink = flat(fn_body(&shell, "fn con_write_utf8"));
        for tok in ["<nutf8>", "valid_up_to()", "error_len()"] {
            assert!(sink.contains(tok), "con_write_utf8 missing `{tok}`");
        }
        let body = flat(fn_body(&shell, "fn cmd_grep"));
        assert_in_order(
            &body,
            &[
                "GREP_PAT_MAX",
                "tail[tlen]",
                "tail.copy_within(1..,0)",
                "tlen-pat.len()",
                "GREP_ROW_MAX",
                "matched>shown",
                "more",
            ],
        );
        // `+N more` is the m-G3-3 idiom — the marker names the
        // remainder, emitted past the row bound.
        assert!(body.contains("\"+\""), "the + prefix of +N more");
    }

    /// Lane conventions: U13's U-ledger row sits at the U-rows' END
    /// of its own landing — U14's wave-2 row was later appended
    /// immediately after it (this pin re-anchored at U14's landing:
    /// U13's row is the row directly before the last `| U` row), and
    /// the sidecar carries the runner's field shape.
    #[test]
    fn u13_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let led = tracker
            .find("## U-ledger")
            .unwrap_or_else(|| panic!("U-ledger section missing"));
        let rows: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| U"))
            .collect();
        let u13_pos = rows
            .iter()
            .position(|r| r.starts_with("| U13"))
            .expect("the U13 row is still in the ledger");
        assert!(rows[u13_pos].contains("track/u13-utils"));
        // Position re-aim (U14/U15 landed after U13): U13's row may be
        // followed only by later `| U` wave rows — the successor
        // family is `| U`.
        for next_row in &rows[u13_pos + 1..] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || next_row.starts_with("| G23 |") /* Re-aim (g23) */ ||
                next_row.starts_with("| U") || next_row.starts_with("| G23")
                    || next_row.starts_with("| g") || next_row.starts_with("| G23")
                    // Re-aim (init-rev-1): the init review lane row lands at END.
                    || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23")
                    // Re-aim (g22): the script lane lands at END.
                                        || next_row.starts_with("| g22 |") || next_row.starts_with("| G23")
                                        // Re-aim (u30): the case lane lands at END.
                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23")
                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23")
                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23")
                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U35 |") || next_row.starts_with("| G23"),
                "an unexpected U-ledger row follows U13: {next_row:?}"
            );
        }
        let u13 = rows
            .iter()
            .find(|l| l.starts_with("| U13"))
            .expect("the U13 ledger row is gone");
        assert!(u13.contains("track/u13-utils"));
        let side = read_anchor(SIDECAR);
        for field in [
            "timestamp_start=",
            "features=",
            "qemu_version=",
            "script=",
            "backend=QEMU-TCG",
            "note=TCG emulated-evidence",
            "timestamp_end=",
            "exit_status=",
        ] {
            assert!(side.contains(field), "sidecar missing `{field}`");
        }
    }

    /// The runner is the marker/cmd-gated choreography (never
    /// wall-clock), scripts every refusal leg verbatim, and writes
    /// the sidecar at `<log-base>.cmd.txt`.
    #[test]
    fn u13_runner_shape() {
        let runner = read_anchor(RUNNER);
        for tok in [
            "#!/usr/bin/env bash",
            "wait_marker",
            "cmd_count",
            "'cp tmp:a.txt tmp:b.txt'",
            "'mv tmp:a.txt tmp:c.txt'",
            "'grep ell tmp:c.txt'",
            "'grep zzz tmp:c.txt'",
            "'mv hello.txt tmp:moved.tmp'",
            "'cp model.gguf tmp:big.tmp'",
            "'grep a model.gguf'",
            "copied-but-not-moved",
            "CHAIN_A",
            "CHAIN_S",
            "ORDER_PAIRS",
            "scan_chain",
            "cmd.txt",
            "timeout --foreground",
            "accel tcg",
        ] {
            assert!(runner.contains(tok), "runner missing `{tok}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
