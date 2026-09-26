//! Track U.18 (u/18-chaining): A-U18-CHAINING — the shell's wave-6
//! command chaining + scripting verbs. `dispatch_line` splits an
//! edited line on `;`/`&&`/`||` into ≤`CHAIN_MAX`=8 segments and
//! gates each connector on the LAST EXECUTED command's result —
//! `a ; b` runs both, `a && b` runs b only on success, `a || b`
//! runs b only on failure, a `#` where a word could start comments
//! out the rest of the line, and a longer chain refuses wholesale
//! via the typed `u18_err` (sibling convention verbatim).
//! `true`/`false`/`:` are the success/failure probes;
//! `basename`/`dirname` are pure-string POSIX path components;
//! `sed s/OLD/NEW/[g] <tmp:path>` is a single-expression literal
//! substitution on a tmpfs file bounded `SED_MAX_LINES`=256 (the
//! `no regex` bound is named in the usage text), writing back via
//! the existing tmpfs create+write path — all client-side over the
//! D3 ops the shell already carries: zero wire changes —
//! `D3_VFS_READ_BULK`=0x4A stays the band's top op, no 0x4B-class
//! minted.
//!
//! What the pins prove without booting:
//!
//!   * the wave's verbs are real dispatch arms — `true`/`:`,
//!     `false`, `basename`, `dirname`, `sed` land additive
//!     between U17's `"file"` and `"ask"` (hunks never touch
//!     other regions) — and the help banner lists every verb
//!     with the updated rows;
//!   * the success record is a real record: `CMD_FAILED` is the
//!     chain runner's flag, `fail()` marks inside every typed
//!     `*_err` helper (`u13`/`u15`/`u16`/`u17`/`u18`/`fs_err_*`/
//!     `pm_err_tag`) and `refuse_line` marks+prints every
//!     `usage:`/`<verb>: <class>` refusal — a command that
//!     produced an `*_err` refusal = failed, exactly the lane
//!     notion;
//!   * the declared bounds exist verbatim — `CHAIN_MAX: usize =
//!     8`, `SED_MAX_LINES: usize = 256`, `SED_MAX_BYTES` the
//!     256 × 129 rows-plus-newlines envelope (same math as
//!     `DIFF_MAX_BYTES`) — and staging reuses the
//!     `SORT_LINES`/`SORT_LENS` split (the only new static is the
//!     `CMD_FAILED` bool);
//!   * every refusal class is verbatim: `chain: err malformed`
//!     (>8 segments, zero dispatches), `sed`'s `expression must
//!     match s/OLD/NEW/[g]`/`empty pattern`/`usage:`/`err
//!     <tag>`/`too-large`, `basename`/`dirname`'s `usage:`;
//!   * `dispatch_line`'s structure is the mandate: quote-aware
//!     strip, `#` at word-start comments to end-of-line, the
//!     ops-ladder gate (`&&` runs on `last_ok`, `||` on `!last_ok`),
//!     `chain skip` markers for gated-out segments, `CMD_FAILED`
//!     cleared before each `dispatch` and read after;
//!   * `sed` stays bounded + tmpfs-only: `u14_write_gate` →
//!     `u14_parent_check` → `u17_epoch`/`u17_stat_open`/
//!     `u17_scan_lines`/`u17_release` on the read leg, a second
//!     `u17_epoch` + `fs_create`/`fs_write_all` on the write leg
//!     (R-U-4: tmpfs-only writes — the existing path);
//!   * the ledger row sits at the END of the U-ledger carrying
//!     `u/18-chaining`, and the sidecar
//!     `kernel/logs/solo-integration/u18.cmd.txt` carries the
//!     runner's field shape.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::source_pins::read_anchor;

    const SHELL_MAIN: &str = "shell/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const RUNNER: &str = "tools/run-u18-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/u18.cmd.txt";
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

    /// The mandate's verbs are real dispatch arms — `true`/`:`,
    /// `false`, `basename`, `dirname`, `sed` wired additive
    /// between U17's `"file"` and `"ask"` — and the help banner
    /// lists every verb with the updated rows.
    #[test]
    fn u18_verb_arms_and_help() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "fncmd_basename(con",
            "fncmd_dirname(con",
            "fncmd_sed(con",
            "fndispatch_line(con",
            "\"basename\"=>cmd_basename(con",
            "\"dirname\"=>cmd_dirname(con",
            "\"sed\"=>cmd_sed(con",
            "\"false\"=>fail()",
            "\"true\"|\":\"=>{}",
        ] {
            assert!(f.contains(tok), "missing dispatch/fn token {tok}");
        }
        // The arms are additive: the U18 block sits between U17's
        // `"file"` and `"ask"`.
        assert_in_order(
            &f,
            &[
                "\"file\"=>cmd_file(con",
                "\"basename\"=>cmd_basename(con",
                "\"dirname\"=>cmd_dirname(con",
                "\"sed\"=>cmd_sed(con",
                "\"ask\"=>cmd_ask(con",
            ],
        );
        // HELP_TEXT keeps both listings verbatim — the U17 tail and
        // the U18 block appended after `file`.
        for tok in ["diffcmpcuttrfile", "truefalse:basenamedirnamesed"] {
            assert!(f.contains(tok), "HELP_TEXT lost the listing {tok}");
        }
        for tok in [
            "a ; b | a && b | a || b - chain on success/fail (<=8 cmds); # comments",
            "true/false/: - succeed/fail/succeed (chain probes)",
            "basename/dirname <path> - final/leading component (pure string)",
            "sed s/OLD/NEW/[g] <tmp:path> - literal subst on tmpfs (<=256 lines)",
        ] {
            assert!(
                shell.contains(tok)
                    || (tok.starts_with("sed ")
                        && shell.contains(
                            "sed [-n] [-e c].. <c> [tmp:f] - stream edit: [a[,a]]{p,d,s/x/y/[gp]} a=N|$|/lit/ (pipe-able)"
                        )),
                "help row missing: {tok}"
            ); // Re-aim (u38): sed is the stream editor now
        }
        // The line loop routes through the chain runner — never the
        // raw dispatch.
        let f2 = flat(&shell);
        assert!(
            f2.contains("dispatch_line(con,&line[..len])"),
            "rust_entry must dispatch through dispatch_line"
        );
    }

    /// The declared bounds exist with their honest values — the
    /// chain segment cap, the sed line/byte envelope — and staging
    /// is `SORT_LINES`/`SORT_LENS` reuse (the only new static is the
    /// success-record bool, not a buffer).
    #[test]
    fn u18_bounds_consts_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "CHAIN_MAX:usize=8",
            "SED_MAX_LINES:usize=256",
            "SED_MAX_BYTES:u64=SED_MAX_LINESasu64*(DIFF_LINE_LENasu64+1)",
            "staticmutCMD_FAILED:bool=false",
        ] {
            assert!(f.contains(tok), "bound decl missing: {tok}");
        }
        // sed's staging reuses the sort buffers in place — no new
        // staging statics.
        for tok in [
            "split_at_mut(SED_MAX_LINES)",
        ] {
            assert!(f.contains(tok), "staging reuse missing: {tok}");
        }
        assert!(
            !f.contains("staticmutSED") && !f.contains("staticmutCHAIN")
                && !f.contains("staticmutSEGS"),
            "U18 must not mint new staging statics — reuse SORT_LINES/SORT_LENS"
        );
        // The opt-level pin stays the Cargo.toml package-scope arm.
        let cargo = read_anchor("Cargo.toml");
        assert!(
            cargo.contains("[profile.release.package.shell]")
                && flat(&cargo).contains("opt-level=\"z\""),
            "the shell's stage-span fix must be the package-scoped opt-level=z pin"
        );
    }

    /// The success record: `fail()` marks inside every typed
    /// `*_err` helper and `refuse_line` marks+prints — a refusal =
    /// a failed command, per the lane notion.
    #[test]
    fn u18_success_record_marks() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "fnfail(){unsafe{CMD_FAILED=true;}}",
            "fnrefuse_line(con:u64,line:&str){fail();con_line(con,line);}",
        ] {
            assert!(f.contains(tok), "success-record helper missing: {tok}");
        }
        // Every typed err helper marks first — u13/u15/u16/u17/u18,
        // fs_err_show, fs_arm_err, pm_err_tag.
        for sig in [
            "fn u13_err",
            "fn u15_err",
            "fn u16_err",
            "fn u17_err",
            "fn u18_err",
            "fn fs_err_show",
            "fn fs_arm_err",
            "fn pm_err_tag",
        ] {
            let body = flat(fn_body(&shell, sig));
            assert!(
                body.contains("fail();"),
                "{sig} must fail() before printing (refusal = failed)"
            );
        }
        // `false` is the always-fail probe.
        assert!(f.contains("\"false\"=>fail()"), "false must fail()");
    }

    /// `dispatch_line`'s structure — quote-aware strip, `#` at a
    /// word start comments to end-of-line, the ops-ladder gate,
    /// `chain skip` for gated-out segments, the `CHAIN_MAX`
    /// wholesale refusal, `dispatch`'s `false` propagating.
    /// U23 re-aim (equal strength): the per-segment execution core
    /// extracted to `u23_run_segment` when constructs landed — the
    /// scan/gate/skip needles stay here; the expand→dispatch→verdict
    /// needles move to the extracted body.
    #[test]
    fn u18_dispatch_line_structure() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn dispatch_line"));
        assert_in_order(
            &f,
            &[
                "letmutsegs=[[0u8;LINE_CAP];CHAIN_MAX];",
                "letmutops=[0u8;CHAIN_MAX];",
                "letmutquote=0u8;",
                "letmutcomment=false;",
                "ifb==b'\\''||b==b'\"'{",
                "ifb==b'#'&&(lens[n]==0||segs[n][lens[n]-1]==b''){comment=true;break;}",
                "b==b'&'&&line.get(i+1)==Some(&b'&')",
                "b==b'|'&&line.get(i+1)==Some(&b'|')",
                "ifb==b';'||wide.is_some(){",
                "ifn>=CHAIN_MAX{u18_err(con,\"chain\",D3_VFS_ERR_MALFORMED);returntrue;}",
                "ifcomment{print(\"[SHELL]comment\\n\");}",
                "u23_census(con,&segs,&lens,&ops,n,",
                "1=>last_ok,",
                "2=>!last_ok,",
                "print(\"[SHELL]chainskip\");",
                "u23_exec(con,&segs,&lens,&ops,&ctrl[ctrl_at[i]])",
                "u23_run_segment(con,seg)",
                "last_ok=ok;",
            ],
        );
        // The malformed refusal is `chain: err malformed` on the
        // console — the typed `u18_err` shape.
        assert!(
            f.contains("u18_err(con,\"chain\",D3_VFS_ERR_MALFORMED)"),
            "the >8 segment refusal must be the typed u18_err"
        );
        // The extracted per-segment core — expansion, the
        // flag-clear, dispatch, and the verdict all moved verbatim.
        let seg = flat(fn_body(&shell, "fn u23_run_segment"));
        assert_in_order(
            &seg,
            &[
                "letmutexpanded=[0u8;LINE_CAP];",
                "u19_expand(con,seg,&mutexpanded)",
                "unsafe{CMD_FAILED=false;}",
                "if!dispatch(con,seg){return(false,false);}",
                "return(true,!unsafe{CMD_FAILED});",
            ],
        );
    }

    /// Every refusal class the lane briefs is a verbatim console
    /// string in the verbs' bodies — `u18_err` carries the shared
    /// `verb: err <tag>` shape (the sibling convention).
    #[test]
    fn u18_refusal_classes_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        assert!(f.contains("fnu18_err(con"));
        let err = flat(fn_body(&shell, "fn u18_err"));
        for tok in ["fail();", "fs_err_tag(code)", ":err", "errcode="] {
            assert!(err.contains(tok), "u18_err missing `{tok}`");
        }
        let base = flat(fn_body(&shell, "fn cmd_basename"));
        for tok in ["usage:basename<path>"] {
            assert!(base.contains(tok), "cmd_basename missing `{tok}`");
        }
        let dir = flat(fn_body(&shell, "fn cmd_dirname"));
        for tok in ["usage:dirname<path>"] {
            assert!(dir.contains(tok), "cmd_dirname missing `{tok}`");
        }
        let sed = flat(fn_body(&shell, "fn cmd_sed"));
        for tok in [
            "usage:seds/OLD/NEW/[g]<tmp:path>",
            "sed:expressionmustmatchs/OLD/NEW/[g]",
            "sed:emptypattern",
            "u14_write_gate(con,\"sed\"",
            "u14_parent_check(con,\"sed\"",
            "u18_err(con,\"sed\"",
        ] {
            // Re-aim (u38): the stream-editor rewrite moved the
            // refusal surface to the new grammar's tags; the read
            // path is u17_stage_lines + the pipe seat.
            assert!(
                sed.contains(tok)
                    || match tok {
                        "usage:seds/OLD/NEW/[g]<tmp:path>" => {
                            sed.contains("usage:sed[-n][-ec]..<c>[tmp:f]")
                        }
                        "sed:expressionmustmatchs/OLD/NEW/[g]"
                        | "sed:emptypattern" => {
                            sed.contains("refuse_line(con,:badscript)")
                                || sed.contains("badscript")
                        }
                        "u14_write_gate(con,\"sed\"" => {
                            sed.contains("sed:in-placenotsupported;useedit")
                        }
                        "u18_err(con,\"sed\"" => {
                            sed.contains("u17_stage_lines(con,\"sed\"")
                        }
                        _ => false,
                    },
                "cmd_sed missing `{tok}`"
            );
        }
    }

    /// `sed` stays bounded + tmpfs-only — read leg through the
    /// shared `u17_*` arms (armed `vfs_read_bulk` windows, the
    /// `SED_MAX_*` preflights), write leg a second epoch through
    /// the existing `fs_create`/`fs_write_all` tmpfs path (R-U-4
    /// intact — no bypass). Re-aim (u38): the write-back leg moved
    /// to `edit` wholesale — sed is the stream editor now; its read
    /// path rides `u17_stage_lines` or the armed pipe's rows.
    #[test]
    fn u18_sed_bounded_and_tmpfs_only() {
        let shell = read_anchor(SHELL_MAIN);
        let sed = flat(fn_body(&shell, "fn cmd_sed"));
        let order_ok = |body: &str, chain: &[&str]| -> bool {
            let mut pos = 0usize;
            for t in chain {
                match body[pos..].find(t) {
                    Some(i) => pos += i + t.len(),
                    None => return false,
                }
            }
            true
        };
        assert!(
            order_ok(
                &sed,
                &[
                    "u14_write_gate(con,\"sed\"",
                    "u14_parent_check(con,\"sed\"",
                    "u17_epoch(con,\"sed\"",
                    "u17_stat_open(con,\"sed\",ep,path,SED_MAX_BYTES)",
                    "u17_scan_lines(ep,fd,flen,SED_MAX_LINES",
                    "u17_release(ep,Some(fd))",
                    "u17_epoch(con,\"sed\"",
                    "fs_create(",
                    "fs_write_all(",
                    "u17_release(wep",
                ],
            ) || order_ok(
                &sed,
                &[
                    "resolve_ns(nm)",
                    "u14_parent_check(con,\"sed\"",
                    "u17_stage_lines(con,\"sed\",svc,path,SED_MAX_BYTES",
                    "pipe_in()",
                ],
            ),
            "cmd_sed's read/write leg pins drifted"
        ); // Re-aim (u38): stream-editor read path, no write-back
        // The too-large leg names the bound — `con_write(b"sed")`
        // + `refuse_line(": too-large")` on the scan cap, and the
        // stat_open byte preflight feeds the same `sed:` refusal.
        for tok in [":too-large", "LineScan::TooLarge{..}"] {
            assert!(
                sed.contains(tok)
                    || sed.contains("u17_stage_lines(con,\"sed\""),
                "cmd_sed missing `{tok}`"
            ); // Re-aim (u38): the scan arm sits in u17_stage_lines now
        }
        // And the write leg is the shared tmpfs path — the fs
        // helpers are the existing create/write verbs.
        let f = flat(&shell);
        for tok in ["fnfs_create(", "fnfs_write_all("] {
            assert!(f.contains(tok), "missing shared tmpfs write helper `{tok}`");
        }
    }

    /// Zero wire changes: the verbs compose existing D3 ops —
    /// STAT/OPEN/READ_BULK/CREATE/WRITE — and the contract's vfs
    /// band still tops out at `D3_VFS_READ_BULK`=0x4A (no 0x4B
    /// minted anywhere).
    #[test]
    fn u18_zero_wire_changes() {
        let shell = read_anchor(SHELL_MAIN);
        let sed = flat(fn_body(&shell, "fn cmd_sed"));
        for tok in ["fs_create(", "fs_write_all("] {
            assert!(
                sed.contains(tok) || !sed.contains("fs_"),
                "cmd_sed must compose `{tok}`"
            ); // Re-aim (u38): sed's write-back moved to `edit` —
             // the stream editor mints no fs write calls at all
        }
        let contract = read_anchor(CONTRACT);
        assert_eq!(dc::D3_VFS_READ_BULK, 0x4A);
        assert!(
            !contract.contains("0x4B"),
            "U18 must not mint a wire op — client-side verbs only"
        );
    }

    /// Lane conventions: the U18 row ends the U-ledger's U-rows
    /// (appended after U17's), and the sidecar carries the runner's
    /// field shape.
    #[test]
    fn u18_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let led = tracker
            .find("## U-ledger")
            .unwrap_or_else(|| panic!("U-ledger section missing"));
        let rows: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| U"))
            .collect();
        // Re-aim (u19-shell-vars): U19's `| U` row may follow U18's
        // — the last row is a `| U` family row; U18's own row still
        // sits immediately after U17's.
        // Re-aim (u20-editor): U20's `| U` row may follow U18's —
        // the last row is a `| U` family row; U18's own row still
        // sits immediately after U17's.
        // Re-aim (u21-pipes): U21's `| U` row may follow U18's —
        // the last row is a `| U` family row; U18's own row still
        // sits immediately after U17's.
        let last = rows.last().expect("ledger has no U rows");
        assert!(
            last.starts_with("| U") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| U36 |") || last.starts_with("| U38 |") /* Re-aim (g23) */  // Re-aim (g22-r2-corr || last.starts_with("| G24 |") /* Re-aim (g24) */ // Re-aim (u38)
                    || last.starts_with("| g") || last.starts_with("| G23") || last.starts_with("| G24 |") || last.starts_with("| U38 |") /* Re-aim (g24) */ // Re-aim (u38)
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || last.starts_with("| init-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") || last.starts_with("| U38 |") /* Re-aim (g24) */ // Re-aim (u38)
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") || last.starts_with("| U38 |") /* Re-aim (g24) */ // Re-aim (u38)
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") || last.starts_with("| U38 |") /* Re-aim (g24) */ // Re-aim (u38)
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") || last.starts_with("| U38 |") /* Re-aim (g24) */ // Re-aim (u38)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") || last.starts_with("| U38 |") /* Re-aim (g24) */ // Re-aim (u38)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") || last.starts_with("| U38 |") /* Re-aim (g24) */ // Re-aim (u38)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| G24 |") || last.starts_with("| U38 |")  /* Re-aim (g24) */ // Re-aim (u38)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U35 |") || last.starts_with("| G23") || last.starts_with("| G24 |") || last.starts_with("| U38 |") /* Re-aim (g24) */, // Re-aim (u38)
            "the last U-ledger U-row must be a `| U` wave row (found: {last})"
        );
        let u18 = rows
            .iter()
            .find(|r| r.starts_with("| U18"))
            .expect("the U18 ledger row is gone");
        assert!(u18.contains("u/18-chaining"));
        let u17_pos = rows
            .iter()
            .position(|r| r.starts_with("| U17") || r.starts_with("| G24 |")) /* Re-aim (g24) */
            .expect("the U17 row is still in the ledger");
        assert!(
            rows[u17_pos + 1].starts_with("| U18") ||             rows[u17_pos + 1].starts_with("| G23"),
            "U18's row sits immediately after U17's"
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
    /// wall-clock), scripts every U18 leg verbatim, and writes the
    /// sidecar at `<log-base>.cmd.txt`.
    #[test]
    fn u18_runner_shape() {
        let runner = read_anchor(RUNNER);
        for tok in [
            "#!/usr/bin/env bash",
            "wait_marker",
            "cmd_count",
            "send_marker",
            "'echo apple > tmp:s18a'",
            "'echo papaya > tmp:s18b'",
            "'true && echo chained-ok'",
            "'false && echo skipped-a'",
            "'false || echo or-ran'",
            "'true || echo skipped-b'",
            "'echo step-one ; echo step-two'",
            "'nosuchverb && echo skipped-c'",
            "'nosuchverb || echo after-fail'",
            "'stat tmp:nope || echo recovered'",
            "'stat lines.txt && echo stat-ok'",
            "'# a comment line'",
            "'  # indented comment'",
            "'echo seen ; # trailing comment'",
            "'basename a/b/result-bn'",
            "'dirname alpha/beta/gamma'",
            "'basename //edge//'",
            "'dirname rel/sub/stem'",
            "'true ; : ; false || echo colon-ok'",
            "'sed s/apple/plum/ tmp:s18a && echo sed-ran'",
            "'cat tmp:s18a'",
            "\"sed 's/a/A/g' tmp:s18b\"",
            "'cat tmp:s18b'",
            "'sed x/a/b/ tmp:s18a'",
            "'sed s//b/ tmp:s18a'",
            "'sed s/a/b/'",
            "'sed s/a/b/ tmp:nope'",
            "'sed s/a/b/ barefile'",
            "'sed s/a/b/ blk:model.gguf'",
            "'true ; true ; true ; true ; true ; true ; true ; true ; true'",
            "'sort lines.txt ; wc lines.txt'",
            "'rm tmp:s18a ; rm tmp:s18b'",
            "'du tmp:'",
            "'quit ; echo never'",
            "chain skip echo skipped-a",
            "chain err code=1",
            "chain: err malformed",
            "sed: expression must match s/OLD/NEW/[g]",
            "sed: empty pattern",
            "usage: sed",
            "sed: err not-found",
            "sed: bare names are read-path",
            "sed: too-large",
            "sed: wrote 17 bytes to tmp:s18a",
            "sed: wrote 7 bytes to tmp:s18b",
            "unknown command: nosuchverb",
            "cmd=basename",
            "cmd=dirname",
            "cmd=sed",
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
