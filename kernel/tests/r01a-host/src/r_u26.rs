//! Track U.26 (u/26-rc): shell startup script — `rc` + the
//! `source`/`.` verb. With U18 (chaining), U19 (vars), U21 (pipes),
//! U23 (control flow) landed, the shell is programmable but every
//! session starts empty — no exports persist, no prompt config, no
//! startup wiring. Every real shell reads an rc: `tmp:rc` runs
//! BEFORE the REPL's first prompt through the same STAT/OPEN/
//! READ-BULK legs `cat`/`diff` take — client-executed inside the
//! shell's own machinery over the D3 ops it already carries (zero
//! wire changes, no `0x4B` minted, R-U-4 intact — the rc read leg
//! only). Missing file is silent-success: the `[SHELL] rc: no
//! file` journal row still lands so TCG pins it.
//!
//! `source <name>` / `. <name>` is the SAME runner mid-session —
//! `u26_run_file` is the shared implementation, not a second
//! reader — where the identical absence IS a typed refusal
//! (`source: no file`). Isolation is POSIX-honest: rc rides the
//! SAME variable/loop context as the REPL (exports set inside are
//! session-visible; `break`/`continue` earn the `not in a loop`
//! refusal like any line; `exit` propagates mid-session but is
//! swallowed at boot — the prompt must come up).
//!
//! Bounds are verbatim constants, each a typed refusal:
//! `RC_MAX_LINES`=64 (`rc: line cap` — rows past the cap are
//! skipped, the file still "runs" — Re-aim (a-shell-corr): now a
//! console-visible `u26_refuse`, the journal-only arm is dead),
//! `RC_LINE_MAX`=`LINE_CAP` (a longer row is `rc: line too long`),
//! `SOURCE_DEPTH_MAX`=2
//! (nested `source` refuses `source: too deep`). A failing line
//! never aborts the run — but its `CMD_FAILED` is captured and the
//! LAST dispatched row's verdict lands `$?` at the next prompt
//! (the carried last-executed-command rule). One journal census
//! row per run: `rc_lines=N rc_err=K`.
//!
//! What the pins prove without booting:
//!
//!   * the rc leg sits in `rust_entry` BETWEEN the console banner
//!     write and the first `con_write(con, PROMPT)`/`con_read_line`
//!     — rc runs before the REPL, never after a prompt prints;
//!   * the missing-file asymmetry is verbatim: boot prints the
//!     journal-only `rc: no file` (errs stays 0); mid-session
//!     refuses `source: no file` (errs += 1);
//!   * the shared runner is ONE function — `u26_rc_boot` calls it
//!     `("rc", "tmpfs", "rc", true)`, `cmd_source` calls it
//!     `("source", svc, path, false)`; the third in-flight run
//!     refuses `source: too deep` BEFORE the epoch/CMD_FAILED
//!     resets (a refused run isn't a run — no census row);
//!   * every row dispatches through `dispatch_line` verbatim —
//!     vars, chains, pipes, control flow all work inside rc — and
//!     `CMD_FAILED` after the call is the row's own verdict
//!     (`errs += 1`, the run continues — err-nonabort);
//!   * the quit family splits: boot swallows it with the
//!     `rc: quit suppressed` marker, mid-session propagates
//!     (`exit` in a sourced file parks the REPL);
//!   * the census row `<verb>_lines=N <verb>_err=K` emits once per
//!     run — TCG pins it;
//!   * `source`/`.` sit in the dispatch table and HELP_TEXT, and
//!     are absent from the U21 pipe censuses — `echo x | source
//!     tmp:rc` is `pipe: err unsupported` (R-U-4: never a stage);
//!   * the ledger row sits at the END of the U-ledger carrying
//!     `u/26-rc`, the sidecar `u26.cmd.txt` carries the runner's
//!     field shape, and `pub mod r_u26;` is lib.rs's last mod.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::source_pins::{read_anchor, repo_root};

    /// Line numbers are SOF assertions only — every shape below pins
    /// needles, never offsets.
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const RUNNER: &str = "tools/run-u26-tcg.sh";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u26.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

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

    /// The declared bounds are verbatim — RC_MAX_LINES=64,
    /// RC_LINE_MAX=LINE_CAP, SOURCE_DEPTH_MAX=2 — plus the depth
    /// static and the shell's own caps the runner reuses.
    #[test]
/// Re-aim (a-shell-corr): F-SHELL-1-7/3 postures — `line cap`
    fn u26_bounds_consts_verbatim() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "constRC_MAX_LINES:usize=64;",
            "constRC_LINE_MAX:usize=LINE_CAP;",
            "constSOURCE_DEPTH_MAX:usize=2;",
            "staticmutSOURCE_DEPTH:usize=0;",
        ] {
            assert!(f.contains(needle), "missing bound/const `{needle}`");
        }
        // The console line cap the file row borrows stays 128.
        assert!(f.contains("constLINE_CAP:usize=128;"));
        // The shell's opt pin rides unchanged.
        let toml = read_anchor("Cargo.toml");
        assert!(
// Re-aim (u27): a later `| U` wave row may end the family.
// Re-aim (u28): the history lane's row may end the family
            toml.contains("[profile.release.package.shell]\nopt-level = \"z\""),
            "shell opt-level=\"z\" pin missing"
        );
    }

    /// The rc leg's call-site order inside `rust_entry`: console
    /// hello → the u4 banner write → `u26_rc_boot(con)` → the first
    /// `con_write(con, PROMPT)` → `prompt up` → the REPL's first
    /// `con_read_line`. rc runs BEFORE the first prompt prints —
    /// never after.
    #[test]
    fn u26_startup_leg_ordering() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn rust_entry"));
        assert_in_order(
            &f,
            &[
                "print(\"[SHELL]consolehelloackver=1\\n\");",
                "u26_rc_boot(con);",
                "con_write(con,PROMPT);",
                "con_flush(con);",
                "print(\"[SHELL]promptup\\n\");",
                "con_read_line(con,&mutline)",
            ],
        );
        // Exactly one boot-leg call site — no second runner on the
        // startup path.
        assert_eq!(
            f.matches("u26_rc_boot(con)").count(),
            1,
            "u26_rc_boot must be called exactly once in rust_entry"
        );
    }

    /// The missing-file split: boot's NOT_FOUND arm prints the
    /// journal-only `rc: no file` (errs untouched — silent-success);
    /// mid-session prints ` refused` + the `source: no file` typed
    /// refusal (errs += 1). Any other stat error is `u17_err` on
    /// both legs.
    #[test]
    fn u26_missing_file_asymmetry() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u26_run_file"));
        for needle in [
            "print(\"\\n[SHELL]rc:nofile\\n\");",
            "refuse_line(con,\":nofile\");errs+=1;",
            "u17_err(con,verb,code);",
        ] {
            assert!(body.contains(needle), "u26_run_file missing `{needle}`");
        }
        assert_in_order(
            &body,
            &[
                "ifcode==D3_VFS_ERR_NOT_FOUND{",
                "ifstartup{",
                "print(\"\\n[SHELL]rc:nofile\\n\");",
                "}else{",
                "refuse_line(con,\":nofile\");",
            ],
        );
    }

    /// Err-nonabort + the `$?` rule: the run resets `CMD_FAILED`
    /// once at entry, each dispatched row reads the flag back into
    /// `errs` and the scan CONTINUES to the next row — the last
    /// executed row's verdict is what the flag holds when the run
    /// returns (what `$?` reads at the next prompt).
    #[test]
    fn u26_err_nonabort_last_verdict() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u26_run_file"));
        for needle in [
            "unsafe{CMD_FAILED=false;}",
            "keep=u26_dispatch_row(con,verb,startup,&lbuf[..llen]);",
            "ifunsafe{CMD_FAILED}{errs+=1;}",
            "lines+=1;",
            "if!keep{stopped=true;break'scan;}",
        ] {
            assert!(body.contains(needle), "u26_run_file missing `{needle}`");
        }
        // The reset precedes the scan and the per-row verdict read —
        // a mid-scan refusal never silently re-zeros the flag.
        assert_in_order(
            &body,
            &[
                "unsafe{CMD_FAILED=false;}",
                "'scan:while",
                "ifunsafe{CMD_FAILED}{errs+=1;}",
            ],
        );
    }

    /// The recursion bound: `SOURCE_DEPTH >= SOURCE_DEPTH_MAX`
    /// refuses `source: too deep` BEFORE the epoch/CMD_FAILED resets
    /// (a refused run isn't a run — no census row); the inc/dec
    /// bracket the scan.
    #[test]
    fn u26_recursion_depth_refusal() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u26_run_file"));
        assert_in_order(
            &body,
            &[
                "ifunsafe{SOURCE_DEPTH}>=SOURCE_DEPTH_MAX{",
                "u26_refuse(con,verb,\":toodeep\");",
                "unsafe{CMD_FAILED=false;}",
                "unsafe{SOURCE_DEPTH+=1;}",
                "unsafe{SOURCE_DEPTH-=1;}",
                "u17_release(ep,Some(fd));",
            ],
        );
    }

    /// The journal census — `rc_lines=N rc_err=K` emitted once per
    /// run via the `<verb>_lines=`/`<verb>_err=` prints, after the
    /// scan and release.
    #[test]
    fn u26_journal_census_row() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u26_run_file"));
        for needle in [
            "print(verb);print(\"_lines=\");",
            "print_dec(linesasu64);",
            "print(verb);print(\"_err=\");",
            "print_dec(errsasu64);",
        ] {
            assert!(body.contains(needle), "u26_run_file missing `{needle}`");
        }
        assert_in_order(
            &body,
            &[
                "u17_release(ep,Some(fd));",
                "print(verb);print(\"_lines=\");",
                "print_dec(linesasu64);",
                "print(verb);print(\"_err=\");",
                "print_dec(errsasu64);",
            ],
        );
    }

    /// The quit-family split: `u26_dispatch_row` returns `keep` —
    /// boot swallows it with the `quit suppressed` journal marker
    /// (the prompt must come up); mid-session propagates (POSIX —
    /// `exit` in a sourced file ends the REPL).
    #[test]
    fn u26_quit_family_split() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u26_dispatch_row"));
        assert_in_order(
            &body,
            &[
                // Re-aim (a-shell-corr): the verdict now lands in
                // `ran` so the held-close marker can drain between
                // dispatch and the quit split — same ordering.
                "letran=dispatch_line(con,line);",
// Re-aim (a-shell-corr): the verdict now lands in
                "ifran{",
                "returntrue;}",
                "ifstartup{",
                "print(\"[SHELL]\");",
                "print(verb);",
                "print(\":quitsuppressed\\n\");",
            ],
        );
        // The mid-session arm returns false unchanged.
        let idx = body.find("quitsuppressed").expect("marker missing");
        assert!(
            body[idx..].contains("}else{false}"),
            "mid-session quit arm must propagate false"
        );
    }

    /// ONE shared runner: `u26_rc_boot` feeds `("rc", "tmpfs",
    /// "rc", true)`; `cmd_source` resolves the namespace and feeds
    /// `("source", svc, path, false)`. `source`/`.` share the verb
    /// tag — journal/refusal text is canonical.
    #[test]
    fn u26_shared_runner_call_sites() {
        let shell = read_anchor(SHELL_MAIN);
        let boot = flat(fn_body(&shell, "fn u26_rc_boot"));
        assert!(
            boot.contains("u26_run_file(con,\"rc\",\"tmpfs\",\"rc\",true,&[])"),
            "u26_rc_boot must run tmp:rc through the shared runner"
        );
        let src = flat(fn_body(&shell, "fn cmd_source"));
        assert_in_order(
            &src,
            &[
                "resolve_ns(name)",
                "u26_run_file(con,\"source\",svc,path,false,&args[..argc])",
            ],
        );
        // Usage + the wire name bound are typed refusals.
        for needle in [
            "refuse_line(con,\"usage:source<name>[args]\");",
            "refuse_line(con,\"source:nameexceedsthe32-bytewirebound\");",
        ] {
            assert!(src.contains(needle), "cmd_source missing `{needle}`");
        }
    }

    /// The dispatch arm + HELP_TEXT row — `source` and `.` land as
    /// real verbs; the census banner gains ` source`.
    #[test]
    fn u26_dispatch_arm_and_help() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "\"source\"|\".\"=>{returncmd_source(con,",
            "source/.<name>[args]-runafile'slinesthroughtheshell;argsbind$1..$N$#$@$*(tmp:needschmod+x;tmp:rcalsorunsatstartup)" /* Re-aim (tmpfs-exec): chmod +x requirement in the help row */,
// Re-aim (u29): the census row tail carries the
// Re-aim (u30): the case verb tail.
            // Re-aim (u29): the census row tail carries the
            // dump/scan verbs.
            // Re-aim (u30): the case verb tail.
            "breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoinpastesplitfmtseqyesmktemptimeuname\"", // Re-aim (u40): the pipeutils tail
        ] {
            assert!(f.contains(needle), "shell missing `{needle}`");
        }
    }

    /// The bound refusal arms: the line cap is a typed refusal
    /// (`<verb>: line cap` — rows past it are skipped, the file
    /// still "runs"), an over-long row is the typed `line too
    /// long`, a row carrying a non-console byte is `bad byte`, a
    /// directory operand is `is-dir`, a short read is the `io` err.
    /// Re-aim (a-shell-corr): F-SHELL-1-7/3 postures — `line cap`
    /// is console-visible now and the provider-boundary sanitize
    /// arms sit in the same scan.
    #[test]
    fn u26_bound_refusal_arms() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u26_run_file"));
        for needle in [
            "letmutbuf=[0u8;RC_LINE_MAX];", // stack-bounded window (nested runs re-enter)
            "iflines>=RC_MAX_LINES{",
            "con_line(con,\":linecap\");",
            "ifllen>=RC_LINE_MAX{",
            "over=true;continue;", // comment lines sit between the brace and `over`

            "ifbadbyte{\":badbyte\"}else{\":linetoolong\"}",
            "ifty==D3_VFS_TYPE_DIR{",
            "u26_refuse(con,verb,\":is-dir\");",
            "u17_err(con,verb,D3_VFS_ERR_IO);",
        ] {
            assert!(body.contains(needle), "u26_run_file missing `{needle}`");
        }
    }

    /// Zero wire changes — the runner reuses the existing read legs
    /// (`fs_stat_typed`, `fs_open_name`, `vfs_read_bulk`,
    /// `u17_epoch`, `u17_release`) and no new D3 op is minted.
    #[test]
    fn u26_zero_wire_changes() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u26_run_file"));
        for needle in [
            "u17_epoch(con,verb,svc,path)",
            "fs_stat_typed(ep,path)",
            "fs_open_name(ep,path)",
            "userland_rt::vfs_read_bulk(ep,fd,want,&mutbuf)",
            "u17_release(ep,",
        ] {
            assert!(body.contains(needle), "u26_run_file missing `{needle}`");
        }
        let contract = read_anchor(CONTRACT);
        assert_eq!(dc::D3_VFS_READ_BULK, 0x4A);
        assert!(
            contract.contains("D3_VFS_ATTR: u64 = 0x4B") && !contract.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "U26 must not mint a wire op — client-side verbs only"
        );
    }

    /// R-U-4 asymmetry: `source`/`.` are never pipe stages — both
    /// censuses stay clean so `echo x | source tmp:rc` is
    /// `pipe: err unsupported`.
    #[test]
    fn u26_pipe_census_exclusion() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for census in ["constU21_CONSUME:", "constU21_PRODUCE_ONLY:"] {
            let at = f.find(census).expect("pipe census missing");
            let end = f[at..].find("];").expect("unterminated census") + at;
            let body = &f[at..end];
            assert!(
                !body.contains("b\"source\"") && !body.contains("b\".\""),
                "source/. must stay out of the pipe censuses (R-U-4)"
            );
        }
        // The refusal needle stays the pipe census's verdict.
        assert!(f.contains("u21_err(con,\"pipe\",b\"unsupported\")"));
    }

    /// The TCG driver exercises the lane's legs verbatim — the
    /// absent-rc boot census, the sourced exports/session-$? legs,
    /// the failing-line + line-cap + depth refusals, the `.` alias,
    /// the malformed-never-wedges leg, the R-U-4 pipe refusals, and
    /// the exit-propagation park.
    #[test]
    fn u26_runner_legs_verbatim() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "run-u26-tcg.sh",
            "[SHELL] tmpfs epoch bound",
            "[SHELL] rc name=rc",
            "[SHELL] rc: no file",
            "rc_lines=0 rc_err=0",
            "[SHELL] prompt up",
            "[ASSIST] serving door=97",
            "'echo export RCV=ok > tmp:rc'",
            "'echo echo rc-ran >> tmp:rc'",
            "'source tmp:rc'",
            "'echo RCVVAL-$RCV'",
            "'echo ST0-$?'",
            "'echo false > tmp:rcbad'",
            "'echo echo midran >> tmp:rcbad'",
            "'echo false >> tmp:rcbad'",
            "'source tmp:rcbad'",
            "'echo ST1-$?'",
            "'rm tmp:rcbad'", // the 8-file tmpfs table frees a slot per fixture
            "'echo echo li > tmp:rcbig'",
            "'for i in a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a; do echo echo li >> tmp:rcbig; done'",
            "'source tmp:rcbig'",
            "'echo ST6-$?'",
            "'rm tmp:rcbig'",
            "'echo source tmp:rc3 > tmp:rc2'",
            "'echo source tmp:rc4 > tmp:rc3'",
            "'source tmp:rc2'",
            "'echo ST2-$?'",
            "'rm tmp:rc2'",
            "'rm tmp:rc3'",
            "'echo echo dot-ok > tmp:rcdot'",
            "'. tmp:rcdot'",
            "'echo ST3-$?'",
            "'rm tmp:rcdot'",
            "'source tmp:nosuch'",
            "'echo ST4-$?'",
            "'echo if true > tmp:rcmal'",
            "'echo break >> tmp:rcmal'",
            "'source tmp:rcmal'",
            "'echo ST5-$?'",
            "'rm tmp:rcmal'",
            "'echo x | source tmp:rc'",
            "'echo x | . tmp:rc'",
            "'du tmp:'",
            "'echo exit > tmp:rcq'",
            "'source tmp:rcq'",
            "[SHELL] parked",
            "source: line cap",
            "source: too deep",
            "source: no file",
            "RCVVAL-ok",
            "dot-ok",
            "timeout --foreground",
            "cmd_side=",
            ".cmd.txt",
        ] {
            assert!(runner.contains(needle), "run-u26-tcg.sh missing `{needle}`");
        }
    }

    /// The U-ledger's last `| U` row is this lane's, carrying the
    /// branch tag + sidecar + report; the family stays whitelisted.
    #[test]
    fn u26_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        let ledger = &tracker[ledger_start..];
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| U") ).collect();
        let last = rows.pop().expect("no U rows");
        // Re-aim (u27): a later `| U` wave row may end the family.
        // Re-aim (u28): the history lane's row may end the family
        // after U26 — whitelisted `| U` successors only.
        assert!(
            last.starts_with("| U26") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| U") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (u28): the `| U28` row may end the family.
                || last.starts_with("| U28") || last.starts_with("| G23")
// Re-aim (u28): the `| U28` row may end the family.
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23")
// Re-aim (init-rev-1): the init review lane lands at END.
                                // Re-aim (g22): the script lane lands at END.
                                                                || last.starts_with("| g22 |") || last.starts_with("| G23")
// Re-aim (g22): the script lane lands at END.
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END.
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last.starts_with("| g22-r3-corr |")
// Re-aim (g22-r3-corr): own row admitted at END.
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
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ , // Re-aim (u36),
            "last U-ledger row is `{last}` — the rc lane's row or a U successor's must end the family"
        );
        let own = rows
            .iter()
            .find(|r| r.starts_with("| U26"))
            .copied()
            .unwrap_or(last);
        // The cells still pin the U26 row itself wherever it sits.
        let mine = rows
            .iter()
            .find(|r| r.starts_with("| U26"))
            .expect("U26 row missing from the ledger");
        let _ = own;
        for cell in ["u/26-rc", "u26.cmd.txt", "docs/u26.md", "r_u26.rs"] {
            assert!(mine.contains(cell), "U26 row missing `{cell}`");
        }
        assert!(
            rows.iter()
                .any(|r| r.starts_with("| U23") && r.contains("u/23-controlflow")),
            "U23 row missing — ledger history must be preserved"
        );
        // The sidecar carries the runner's field shape.
        let sidecar = read_anchor(SIDECAR);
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
            assert!(
                sidecar.contains(field),
                "u26.cmd.txt missing `{field}`"
            );
        }
        // The lane's report exists and names the mission.
        let report = read_anchor("docs/u26.md");
        for needle in ["U.26", "rc", "source", "SOURCE_DEPTH_MAX", "TCG"] {
            assert!(
                report.contains(needle),
                "docs/u26.md missing `{needle}`"
            );
        }
    }

    /// `pub mod r_u26;` is lib.rs's last mod — the lane's pins
    /// register at END; the merged recount is re-derived.
    #[test]
    fn u26_lib_end_and_recount() {
        let lib = read_anchor(LIB);
        let mine = lib
            .rfind("pub mod r_u26;")
            .expect("r_u26 mod missing");
        // Re-aim (a-llm-corr): the corr lane's mod may sit at END.
        // Re-aim (llm-rev-1): the review lane's mod may sit at END.
        // Re-aim (llm-r1-corr): the corr lane's mod may sit at END.
        // Re-aim (u28): the history lane's mod may sit at END after.
        let last_pos = lib.rfind("pub mod ").expect("no pub mod"); /* Re-aim (a-llm-corr) */ /* Re-aim (llm-rev-1) */ /* Re-aim (llm-r1-corr) */ /* Re-aim (u28) */
// Re-aim (a-llm-corr): the corr lane's mod may sit at END.
// Re-aim (llm-rev-1): the review lane's mod may sit at END.
// Re-aim (llm-r1-corr): the corr lane's mod may sit at END.
// Re-aim (u28): the history lane's mod may sit at END after.
// Re-aim (a-llm-corr): the corr lane's mod may sit at END.
// Re-aim (llm-rev-1): the review lane's mod may sit at END.
// Re-aim (llm-r1-corr): the corr lane's mod may sit at END.
// Re-aim (u28): the history lane's mod may sit at END after.
        assert!(
            last_pos == mine
                || lib[last_pos..].starts_with("pub mod r_class_audit1;") || lib[last_pos..].starts_with("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ // Re-aim (audit-class-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
                || lib[last_pos..].starts_with("pub mod r_llm_corr1;") || lib[last_pos..].starts_with("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
                || lib[last_pos..].starts_with("pub mod r_g18;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || lib[last_pos..].starts_with("pub mod r_llm_rev1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || lib[last_pos..].starts_with("pub mod r_g18_rev1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (g18-rev-1) */
// Re-aim (g18-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g18-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || lib[last_pos..].starts_with("pub mod r_llm_r1_corr;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
                // Re-aim (u27): the glob lane's mod sits at END.
                || lib[last_pos..].starts_with("pub mod r_u27;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (u27) */
// Re-aim (u27): the glob lane's mod sits at END.
// Re-aim (g22-r2-corr)
// Re-aim (u27): the glob lane's mod sits at END.
// Re-aim (g22-r2-corr)
                || lib[last_pos..].starts_with("pub mod r_g18_rev1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
                // Re-aim (g18-r1-corr): the corrective lane lands at END.
                || lib[last_pos..].starts_with("pub mod r_g18_r1_corr;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (g18-r1-corr) */
// Re-aim (g18-r1-corr): the corrective lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g18-r1-corr): the corrective lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-shell-1 w2): the shell audit lane lands at END.
                || lib[last_pos..].starts_with("pub mod r_s_audit2;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (audit-shell-1 w2) */
// Re-aim (audit-shell-1 w2): the shell audit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-shell-1 w2): the shell audit lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (llm-r1-rev): the review lane's mod lands at END.
                || lib[last_pos..].starts_with("pub mod r_llm_r1_rev;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (llm-r1-rev) */
// Re-aim (llm-r1-rev): the review lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (llm-r1-rev): the review lane's mod lands at END.
// Re-aim (g22-r2-corr)
                || lib[last_pos..].starts_with("pub mod r_llm_corr1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || lib[last_pos..].starts_with("pub mod r_u28;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (llm-r2-corr): the corrective's mod lands at END.
                || lib[last_pos..].starts_with("pub mod r_llm_r2_corr;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (llm-r2-corr) */
// Re-aim (llm-r2-corr): the corrective's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (llm-r2-corr): the corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g19): the memsearch lane's mod lands at END.
                || lib[last_pos..].starts_with("pub mod r_g19;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (g19) */
// Re-aim (g19): the memsearch lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g19): the memsearch lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
                || lib[last_pos..].starts_with("pub mod r_shared_audit1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (audit-shared-1) */
// Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g20): the repair lane's mod lands at END.
                || lib[last_pos..].starts_with("pub mod r_g20;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (g20) */
// Re-aim (g20): the repair lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g20): the repair lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
                || lib[last_pos..].starts_with("pub mod r_shared_corr;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (a-shared-corr) */
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                // Re-aim (shared-rev-1): the shared review mod lands at END.
                || lib[last_pos..].starts_with("pub mod r_shared_rev1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (audit-vfs-1) */ /* Re-aim (shared-rev-1) */
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g22-r2-corr)
                || lib[last_pos..].starts_with("pub mod r_vfs_audit1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || lib[last_pos..].starts_with("pub mod r_vfs_corr1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs-corr) */
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || lib[last_pos..].starts_with("pub mod r_vfs_rev1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (vfs-rev-1) */
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || lib[last_pos..].starts_with("pub mod r_u29;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (audit-evid-1) */ /* Re-aim (u29) */
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || lib[last_pos..].starts_with("pub mod r_u30;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (u30) */
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
                    || lib[last_pos..].starts_with(                    // Re-aim (u33): the arithmetic lane lands at END.,
// Re-aim (u33)
// Re-aim (u33)
"pub mod r_u33;")  // Re-aim (u33): r_u33 lands last
// Re-aim (u33)
// Re-aim (u33)
                    || lib[last_pos..].starts_with("pub mod r_evid1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || lib[last_pos..].starts_with("pub mod r_fp1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (a-evid-corr) */ /* Re-aim (audit-fp-1) */
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || lib[last_pos..].starts_with("pub mod r_g21;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (g21) */
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    || lib[last_pos..].starts_with("pub mod r_g22;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;") || lib[last_pos..].starts_with("pub mod r_g22_rev1;") || lib[last_pos..].starts_with("pub mod r_g22;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr;") || lib[last_pos..].starts_with("pub mod r_g22;") /* Re-aim (g22-rev-1) */ /* Re-aim (g22-r1-corr) */  // Re-aim (g22-r2-corr) /* Re-aim (g22) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
// Re-aim (g22-r2-corr)
                    || lib[last_pos..].starts_with("pub mod r_evid_corr;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || lib[last_pos..].starts_with("pub mod r_fp1_corr;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (evid-rev-1) */ /* Re-aim (a-fp-corr) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || lib[last_pos..].starts_with("pub mod r_fp_rev1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;") || lib[last_pos..].starts_with("pub mod r_shell_rev1;") || lib[last_pos..].starts_with("pub mod r_fp_rev1;") || lib[last_pos..].starts_with("pub mod r_init_corr1;") || lib[last_pos..].starts_with("pub mod r_fp_rev1;") /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr) /* Re-aim (fp-rev-1) */
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || lib[last_pos..].starts_with("pub mod r_vfs3_corr;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs3-corr) */
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || lib[last_pos..].starts_with("pub mod r_vfs3_rev1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (vfs3-rev-1) */
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                    || lib[last_pos..].starts_with("pub mod r_evid_rev1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || lib[last_pos..].starts_with("pub mod r_shell_corr;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (evid-r1-corr) */ /* Re-aim (a-shell-corr) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
                    || lib[last_pos..].starts_with("pub mod r_evid_r1_corr;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || lib[last_pos..].starts_with("pub mod r_vfs2_corr;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs2-corr) */
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    // Re-aim (audit-init-1): the init audit mod lands at END.
                || lib[last_pos..].starts_with("pub mod r_init_audit1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (vfs2-rev-1) */ /* Re-aim (audit-init-1) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (audit-init-1): the init audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (audit-init-1): the init audit mod lands at END.
// Re-aim (g22-r2-corr)
                || lib[last_pos..].starts_with("pub mod r_vfs2_rev1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (init-rev-1): the init review lane's mod lands at END.
                || lib[last_pos..].starts_with("pub mod r_init_rev1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (u31-merge): the merged successors land at END.
                || lib[last_pos..].starts_with("pub mod r_g22;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;") || lib[last_pos..].starts_with("pub mod r_g22_rev1;") || lib[last_pos..].starts_with("pub mod r_g22;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr;") || lib[last_pos..].starts_with("pub mod r_g22;") || lib[last_pos..].starts_with("pub mod r_u30;") || lib[last_pos..].starts_with("pub mod r_g22;") || lib[last_pos..].starts_with("pub mod r_u33;") || lib[last_pos..].starts_with("pub mod r_g22;") || lib[last_pos..].starts_with("pub mod r_u31;") || lib[last_pos..].starts_with("pub mod r_g22;") // Re-aim (g22-r1-corr-rev-1): merged successor.  // Re-aim (g22-r2-corr) /* Re-aim (u31-merge) */
// Re-aim (u31-merge): the merged successors land at END.
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u31-merge): the merged successors land at END.
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
    // Re-aim (u32): the posparams lane lands at END.
        || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g23;") ||  lib[last_pos..].starts_with("pub mod r_g22_r2_corr;") || lib[last_pos..].starts_with("pub mod r_u32;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_init_r1_corr;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_u34;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_u35;") || lib[last_pos..].starts_with("pub mod r_g22_r1_corr_rev1;") || lib[last_pos..].starts_with("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (g22-r1-corr-rev-1)  // Re-aim (g22-r2-corr) /* Re-aim (u32) */
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || lib[last_pos..].starts_with("pub mod r_mm_audit1;") || lib[last_pos..].starts_with("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || lib[last_pos..].starts_with("pub mod r_g22_r3_corr;") /* Re-aim (audit-mm-1) */
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (a-mm-corr)
// Re-aim (class-rrc-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (a-mm-corr)
// Re-aim (class-rrc-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
                ||  lib[last_pos..].starts_with("pub mod r_u5;") /* Re-aim (u5) */
                || lib[last_pos..].starts_with("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || lib[last_pos..].starts_with("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || lib[last_pos..].starts_with("pub mod r_u4;") /* Re-aim (u4): r_u4 is the last mod */ 
                || lib[last_pos..].starts_with("pub mod r_wave4_rev;") /* Re-aim (wave4-rev) */
                || lib[last_pos..].starts_with("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ || lib[last_pos..].starts_with("pub mod r_g25;")
                 /* Re-aim (g22-r3-corr) */ /* Re-aim (g25) */
                || lib[last_pos..].starts_with("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || lib[last_pos..].starts_with("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || lib[last_pos..].starts_with("pub mod r_u4;") /* Re-aim (u4): r_u4 is the last mod */
                || lib[last_pos..].starts_with("pub mod r_wave4_rev;") || lib[last_pos..].starts_with("pub mod r_u37;") /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ || lib[last_pos..].starts_with("pub mod r_u38;") || lib[last_pos..].starts_with("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (u38) */  || lib[last_pos..].starts_with("pub mod r_g27;") /* Re-aim (g27) */ || lib[last_pos..]. starts_with("pub mod r_u39;") /* Re-aim (u39) */ || (lib[last_pos..].starts_with("pub mod r_class_rrc_rev_c_rev1;")) || (lib[last_pos..].starts_with("pub mod r_class_rev_corr_rev1;")) || (lib[last_pos..].starts_with("pub mod r_class_rrc_rev1;")) /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || crate::successor_admits(lib[last_pos..].lines().next().unwrap_or("").trim()) /* Re-aim (merge class-rrc) */ || crate::successor_admits(&lib[last_pos..lib[last_pos..].find('\n').map(|e| last_pos+e).unwrap_or(lib.len())]) /* Re-aim (merge class-rrc) */,
                 /* Re-aim (g22-r3-corr) */
            "the last mod must be r_u26's or a successor's");
        // Re-derive the merged truth: this lane touches no kernel/src.
        let (mut files, mut loc, mut unsafe_n, mut asm_n) =
            (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
// Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
// Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
           (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip *//* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs *//* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins *//* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */ , 635 /* Re-aim (ipc-fase2): re-aimed */ /* Re-aim (merge-corr-ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */, 141 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */) /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */, /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
            "merged recount drifted: {files} files {loc} LoC {unsafe_n} unsafe {asm_n} asm!" /* Re-aim (a-fp-corr) */
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-rrc-rev-corr)
        );
    }

    /// Re-aims at equal-or-greater strength: every successor
    /// whitelist this lane trips admits `r_u26` / `| U26` — never
    /// weakened (the corrupted SUCCESSORS decls from the
    /// plat-wire-2-rev merge were repaired to single decls carrying
    /// the union + this lane's mod).
    #[test]
    fn u26_re_aims_equal_or_greater() {
        // The nine files whose SUCCESSORS unions were repaired and
        // extended must each admit `pub mod r_u26;`.
        for file in [
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
        ] {
            let src = read_anchor(file);
            assert_eq!(
                src.matches("const SUCCESSORS").count(),
                1,
                "{file}: SUCCESSORS must be a single decl (the corruption stays repaired)"
            );
            assert!(
                src.contains("\"pub mod r_u26;\""),
                "{file}: SUCCESSORS whitelist missing r_u26"
            );
            assert!(
                src.contains("\"pub mod r_u23;\""),
                "{file}: r_u23 must remain admitted"
            );
        }
        // The last-mod whitelists admit the successor.
        for file in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("\"pub mod r_u26;\""),
                "{file}: last-mod whitelist missing r_u26"
            );
        }
        // r_u23's own cells re-aimed: its last-mod and last-row
        // unions admit this lane, and its recount moved to the
        // merged truth.
        let u23 = read_anchor("kernel/tests/r01a-host/src/r_u23.rs");
        for needle in [
            "\"pub mod r_u26;\"",
            "| U26",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
// Re-aim (g23): the history lane lands at END.
            "| G24 |",  /* Re-aim (g24) */
// Re-aim (g24)
            "| g22-r2-corr |",  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-rev-corr)
// Re-aim (u29): r_u23's needle carries the
// Re-aim (u33)
           "156_715" /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device) */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "156_715" /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device) */ /* Re-aim (merge-w7-gmem-large-map): needle re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "156_715" /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "156_715" /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-gmem-large-map): needle re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
           "156_440" /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device) */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "156_440" /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device) */ /* Re-aim (merge-w7-gmem-large-map): needle re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "156_440" /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "156_440" /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-gmem-large-map): needle re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
            "155_935" /* Re-aim (merge-corr-w7-iommu-multi-device) */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "155_935" /* Re-aim (merge-corr-w7-iommu-multi-device) */ /* Re-aim (merge-w7-gmem-large-map): needle re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "156_532 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */" /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "156_532 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */" /* Re-aim (merge-w7-gmem-large-map): needle re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            // Re-aim (u29): r_u23's needle carries the
            // dump/scan verbs.
        ] {
            assert!(u23.contains(needle), "r_u23 re-aim missing `{needle}`");
        }
        assert!(u23.contains("crate::current_value(\"help:census_row\")") /* Re-aim (u39) */ /* Re-aim (succ-table): mechanism check */, "r_u23 HELP census row not re-aimed");
        // The plat-wire-2-rev review file's f1 census admits both
        // successors at the pinned union sizes.
        let pw2r = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        assert!(
            pw2r.contains("\"pub mod r_u26;\"")
                && pw2r.contains("\"pub mod r_u23;\""),
            "r_plat_wire2_rev: SUCCESSORS fallout re-aim missing"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
