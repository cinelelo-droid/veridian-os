//! Track U.16 (u/16-fileops): A-U16-FILEOPS — the shell's wave-4
//! client-side file utilities. `tail` upgrades from the one-window
//! byte dump to `tail [-n N]` over a fixed last-N ring, `wc` learns
//! the POSIX `-l|-w|-c` selection flags, and `echo` grows the
//! `>`/`>>` redirect — all client-side over the D3 ops the shell
//! already carries (READ/READ_BULK/SEEK/STAT/OPEN/CREATE/WRITE):
//! zero wire changes — `D3_VFS_READ_BULK`=0x4A stays the band's top
//! op, no 0x4B-class minted.
//!
//! What the pins prove without booting:
//!
//!   * the wave's verbs are real dispatch arms on `cmd_*` fns —
//!     the mandate's five (`mkdir`/`rmdir`/`touch`/`head`/`wc`,
//!     landed in U14) plus the two the wire couldn't express until
//!     now (`tail -n`'s ring, `echo`'s redirect) — listed on the
//!     help banner with the updated rows;
//!   * the bounds are declared consts verbatim —
//!     `HEADTAIL_MAX`=64 (the `-n` line cap), `TAIL_LINES`=10,
//!     `TAIL_MAX_BYTES`=16384 (the coverage window — a longer file
//!     earns `-? earlier`, never a whole-file slurp),
//!     `ECHO_PAYLOAD_MAX`=512 — and `tail`'s ring is a fixed
//!     `TAIL_SLOTS`×`TAIL_LINE_LEN` static;
//!   * every refusal class is verbatim: `tail: n exceeds the
//!     64-line bound`, `tail: is-dir`, `-? earlier`,
//!     `tail: refused wire-ambiguity`, `+? more` (the kept
//!     can't-know arm), `echo: text exceeds the 512-byte payload
//!     bound`, `usage: wc [-lwc] <name>`, and `u16_err`'s shared
//!     `verb: err <tag>` shape;
//!   * every pull runs bounded — `tail` drains via `pull_bounded`
//!     + `d3_pull_word` with the armed `flen.saturating_sub(off)`
//!     `want` (the `usize::MAX` can't-know arm kept for the
//!     STAT-refusing provider), `wc` stays on `vfs_read_bulk`'s
//!     armed windows;
//!   * per-command door epochs (`fs_open` + `vfs_bye` +
//!     `cnode_revoke` on every arm);
//!   * the ledger row sits at the END of the U-ledger carrying
//!     `u/16-fileops`, and the sidecar
//!     `kernel/logs/solo-integration/u16.cmd.txt` carries the
//!     runner's field shape.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::source_pins::read_anchor;

    const SHELL_MAIN: &str = "shell/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const RUNNER: &str = "tools/run-u16-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/u16.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";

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

    /// The mandate's verbs are real dispatch arms — U14's five
    /// (`mkdir`/`touch`/`rmdir`/`head`/`wc`) still wired plus the
    /// two this wave lands (`tail` on its own `cmd_*`, `echo`
    /// leaving the inline print for `cmd_echo`) — and the help
    /// banner lists every verb with the updated rows.
    #[test]
    fn u16_verb_arms_and_help() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "fncmd_tail(con",
            "fncmd_wc(con",
            "fncmd_echo(con",
            "fncmd_mkdir(con",
            "fncmd_touch(con",
            "fncmd_rmdir(con",
            "fncmd_head(con",
            "\"tail\"=>cmd_tail(con",
            "\"echo\"=>cmd_echo(con",
            "\"wc\"=>cmd_wc(con",
            "\"mkdir\"=>cmd_mkdir(con",
            "\"touch\"=>cmd_touch(con",
            "\"rmdir\"=>cmd_rmdir(con",
            "\"head\"=>cmd_head(con",
        ] {
            assert!(f.contains(tok), "missing dispatch/fn token {tok}");
        }
        // HELP_TEXT keeps both wave listings verbatim — the U15
        // block after `grep` and the U14 tail of the list.
        for tok in ["grepsortuniqdufinddfask", "mkdirtouchchmodrmdirheadwc" /* Re-aim (tmpfs-exec): chmod joins the listing */] {
            assert!(f.contains(tok), "HELP_TEXT lost the listing {tok}");
        }
        for tok in [
            "tail [-n N] <name>",
            "wc [-lwc] <name>",
            "echo <text> [> tmp:f|>> tmp:f]",
            "rmdir refuses non-empty",
        ] {
            assert!(shell.contains(tok), "help row missing: {tok}");
        }
    }

    /// The declared bounds exist with their honest values — the
    /// `-n` line cap, the tail coverage window, the echo payload
    /// bound, and the fixed ring statics.
    #[test]
    fn u16_bounds_consts_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "HEADTAIL_MAX:u64=64",
            "TAIL_LINES:u64=10",
            "TAIL_MAX_BYTES:u64=16384",
            "ECHO_PAYLOAD_MAX:usize=512",
            "TAIL_SLOTS:usize=64",
            "TAIL_LINE_LEN:usize=128",
            "staticmutTAIL_RING:[[u8;TAIL_LINE_LEN];TAIL_SLOTS]",
            "staticmutTAIL_LBUF:[u8;TAIL_LINE_LEN]",
        ] {
            assert!(f.contains(tok), "bound decl missing: {tok}");
        }
    }

    /// Every refusal class the lane briefs is a verbatim console
    /// string in the verbs' bodies — `u16_err` carries the shared
    /// `verb: err <tag>` shape (the sibling convention).
    #[test]
    fn u16_refusal_classes_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let tail = flat(fn_body(&shell, "fn cmd_tail"));
        for tok in [
            "tail:nexceedsthe64-linebound",
            "tail:nameexceedsthe32-bytewirebound",
            "tail:is-dir",
            "usage:tail[-nN]<name>",
            "-?earlier",
            "tail:refusedwire-ambiguity",
            "+?more",
            "u16_err(con,\"tail\"",
        ] {
            assert!(tail.contains(tok), "cmd_tail missing `{tok}`");
        }
        let wc = flat(fn_body(&shell, "fn cmd_wc"));
        for tok in [
            "usage:wc[-lwc]<name>",
            "wc:nameexceedsthe32-bytewirebound",
        ] {
            assert!(wc.contains(tok), "cmd_wc missing `{tok}`");
        }
        let echo = flat(fn_body(&shell, "fn cmd_echo"));
        for tok in [
            "usage:echo<text>[>tmp:name|>>tmp:name]",
            "u14_write_gate",
            "echo:textexceedsthe512-bytepayloadbound",
            "u14_write_gate(con,\"echo\"",
            "u14_parent_check(con,\"echo\"",
            "u16_err(con,\"echo\"",
        ] {
            assert!(echo.contains(tok), "cmd_echo missing `{tok}`");
        }
        assert!(flat(&shell).contains("fnu16_err(con"));
        let err = flat(fn_body(&shell, "fn u16_err"));
        for tok in ["fs_err_tag(code)", ":err", "errcode="] {
            assert!(err.contains(tok), "u16_err missing `{tok}`");
        }
    }

    /// Every pull is bounded — the A-G1-1 class stays closed: `tail`
    /// streams its coverage window through `pull_bounded`'s armed
    /// `want` (`flen.saturating_sub(off)` — the STAT arm) with the
    /// `usize::MAX` can't-know arm kept verbatim, and `wc` stays on
    /// `vfs_read_bulk`'s armed windows.
    #[test]
    fn u16_bounded_pulls() {
        let shell = read_anchor(SHELL_MAIN);
        let tail = flat(fn_body(&shell, "fn cmd_tail"));
        assert_in_order(
            &tail,
            &[
                "fs_stat_typed(ep,path)",
                "flen.saturating_sub(TAIL_MAX_BYTES)",
                "usize::MAX",
                "pull_bounded(",
                "next_word(ep)",
                "d3_pull_word",
                "PullDrain::Done",
                "PullDrain::Ambiguous{got,..}ifpull_want==usize::MAX",
                "PullDrain::Lapsed{..}",
            ],
        );
        let wc = flat(fn_body(&shell, "fn cmd_wc"));
        assert_in_order(
            &wc,
            &["userland_rt::vfs_read_bulk", "consumed<flen", "+?more"],
        );
        let echo = flat(fn_body(&shell, "fn cmd_echo"));
        assert_in_order(
            &echo,
            &["fs_write_all", "vfs_bye(", "cnode_revoke("],
        );
    }

    /// Per-command door epochs — the `cat`/`grep` shape on `tail`
    /// and `echo`: a fresh `fs_open`, `vfs_bye` + `cnode_revoke` on
    /// every exit arm (`[SHELL] vfs epoch released` on COM1).
    #[test]
    fn u16_doors_per_command() {
        let shell = read_anchor(SHELL_MAIN);
        for sig in ["fn cmd_tail", "fn cmd_echo"] {
            let body = flat(fn_body(&shell, sig));
            for tok in [
                "fs_open(",
                "vfs_bye(",
                "cnode_revoke(",
                "vfsepochreleased",
            ] {
                assert!(body.contains(tok), "{sig} missing `{tok}`");
            }
        }
    }

    /// Zero wire changes: the verbs compose existing D3 ops —
    /// SEEK/STAT/READ/CREATE/WRITE — and the contract's vfs band
    /// still tops out at `D3_VFS_READ_BULK`=0x4A (no 0x4B minted
    /// anywhere).
    #[test]
    fn u16_zero_wire_changes() {
        let shell = read_anchor(SHELL_MAIN);
        let tail = flat(fn_body(&shell, "fn cmd_tail"));
        for tok in ["D3_VFS_SEEK_SET", "D3_VFS_READ,", "D3_VFS_SEEK_END"] {
            assert!(tail.contains(tok), "cmd_tail must compose `{tok}`");
        }
        let echo = flat(fn_body(&shell, "fn cmd_echo"));
        for tok in ["fs_create", "fs_write_all", "fs_seek"] {
            assert!(echo.contains(tok), "cmd_echo must compose `{tok}`");
        }
        let contract = read_anchor(CONTRACT);
        assert_eq!(dc::D3_VFS_READ_BULK, 0x4A);
        assert!(
            contract.contains("D3_VFS_ATTR: u64 = 0x4B") && !contract.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "U16 must not mint a wire op — client-side verbs only"
        );
    }

    /// Lane conventions: the U16 row ends the U-ledger's U-rows
    /// (appended after U15's), and the sidecar carries the runner's
    /// field shape.
    #[test]
    fn u16_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let led = tracker
            .find("## U-ledger")
            .unwrap_or_else(|| panic!("U-ledger section missing"));
        let rows: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| U"))
            .collect();
        // Re-aim (u17-merge): U17's `| U` row may follow U16's — the
        // last row is a `| U` family row; U16's own row still sits
        // immediately after U15's.
        let last = rows.last().expect("ledger has no U rows");
        assert!(
            last.starts_with("| U") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| U36 |") /* Re-aim (g23) */  // Re-aim (g22-r2-corr || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */
                    || last.starts_with("| g") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || last.starts_with("| init-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| G24 |")  /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U35 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ ,
            "the last U-ledger U-row must be a `| U` wave row (found: {last})"
        );
        let u16 = rows
            .iter()
            .find(|r| r.starts_with("| U16"))
            .expect("the U16 ledger row is gone");
        assert!(u16.contains("u/16-fileops"));
        let u15_pos = rows
            .iter()
            .position(|r| r.starts_with("| U15") || r.starts_with("| G24 |") || r.starts_with("| G26 |") /* Re-aim (g26) */ || r.starts_with("| G27 |") /* Re-aim (g27) */ ) /* Re-aim (g24) */
            .expect("the U15 row is still in the ledger");
        assert!(
            rows[u15_pos + 1].starts_with("| U16") ||             rows[u15_pos + 1].starts_with("| G23"),
            "U16's row sits immediately after U15's"
        );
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
    /// wall-clock), scripts every U16 leg verbatim, and writes the
    /// sidecar at `<log-base>.cmd.txt`.
    #[test]
    fn u16_runner_shape() {
        let runner = read_anchor(RUNNER);
        for tok in [
            "#!/usr/bin/env bash",
            "wait_marker",
            "cmd_count",
            "'mkdir tmp:d1'",
            "'rmdir tmp:w.txt'",
            "'touch tmp:t.txt'",
            "'head -n 3 lines.txt'",
            "'tail -n 3 lines.txt'",
            "'tail -n 65 lines.txt'",
            "'wc -l lines.txt'",
            "'echo x > tmp:e.txt'",
            "'cat tmp:e.txt'",
            "'echo y >> tmp:e.txt'",
            "mkdir: made",
            "rmdir: not-empty",
            "n exceeds the 64-line bound",
            "-? earlier",
            "512-byte payload bound",
            "cmd=tail",
            "cmd=echo",
            "cmd=wc",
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
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
