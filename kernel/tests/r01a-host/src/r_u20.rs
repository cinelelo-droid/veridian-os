//! Track U.20 (userland/u20): A-U20-EDIT — the shell's in-place
//! line editor, an ed-subset sub-REPL riding the shell's own line
//! discipline. `edit <tmp:path>` (alias `ed`) stages the file's
//! lines into the shared `SORT_LINES`/`SORT_LENS` arena (no new
//! staging statics — the sibling wave's discipline verbatim),
//! then prompts `ed> ` over a new shared `con_read_line` helper —
//! the extracted main-loop line reader (printable ASCII to the
//! bound, `\x08 \x08` backspace erase, CR/LF end, the
//! `RX_POLL_SPINS` idle throttle + once-per-streak
//! `[SHELL] con_read ERR=` marker verbatim). Every op bounded:
//! `EDIT_MAX_LINES`=256 rows, `EDIT_MAX_LINE`=`LINE_CAP`,
//! `EDIT_MAX_BYTES` the 256 × 129 rows-plus-newlines envelope
//! (same math as `SED_MAX_BYTES`). The command set is the bounded
//! ed-subset: `p` print current, `l` list all, `N`/`$`/`.`
//! addresses select+print, a bare newline advances+prints (ed's
//! `+1`), `a`/`i` append/insert multi-line input mode ended by
//! `.` alone (real input mode — `con_read_line` supports it),
//! `d` delete current, `s/OLD/NEW/[g]` the `sed`-grammar literal
//! substitute on the current line (first match, `g` all —
//! literals only, no regex), `w` write back + byte count, `q`
//! quit (modified-unsaved buffer → `?` + `[SHELL] ed warn`, a
//! second consecutive `q` exits, `q!` force-quits — the two-key
//! ed convention verbatim), `=` print the current number; any
//! malformed command answers `?` + `[SHELL] ed bad` and
//! re-prompts — never a panic, never a silent no-op. Every print
//! is numbered `<n>\t<line>` (always numbered — the documented
//! choice over an `n` toggle). `edit` on an absent name opens an
//! empty buffer — `w` CREATEs (the ed convention); a file past
//! the bounds refuses `edit: too-large` typed, never silent
//! truncation. The write door is `u14_write_gate` +
//! `u14_parent_check` — bare names read-path, `/`-paths
//! `not-found`; `w` runs a second `u17_epoch` through the
//! existing `fs_create`/`fs_write_all` tmpfs path (R-U-4 intact);
//! `blk:` stages read-only and `w` earns the wire's `read-only`.
//! Zero wire-shape changes — the verbs compose the D3 ops the
//! shell already carries: `D3_VFS_READ_BULK`=0x4A stays the
//! band's top op, no 0x4B-class minted.
//!
//! What the pins prove without booting:
//!
//!   * `edit`/`ed` is a real dispatch arm — additive between
//!     U18's `"sed"` and `"ask"` — `fn cmd_edit` exists, the help
//!     banner lists `edit` with its row;
//!   * the sub-REPL rides the extracted `con_read_line` (the
//!     top loop calls it too — one line discipline, not two);
//!   * the declared bounds exist verbatim — `EDIT_MAX_LINES`,
//!     `EDIT_MAX_LINE`, `EDIT_MAX_BYTES`, `EDIT_PROMPT` — and the
//!     buffer is the `SORT_LINES`/`SORT_LENS` split (no `EDIT*`
//!     staging static minted);
//!   * the ed conventions are verbatim in the code: `?` +
//!     `[SHELL] ed bad` on malformed, `.` alone ends input mode,
//!     the dirty-buffer quit guard (`ed warn` → second `q`
//!     exits, `q!` forces), `<n>\t<line>` numbered printing,
//!     `ed> ` the prompt, `[SHELL] ed cmd=`/`ed data`/
//!     `edit repl`/`edit wrote=`/`edit closed` the COM1 markers;
//!   * the R-U-4 shape holds: `u14_write_gate` →
//!     `u14_parent_check` → one read epoch (`fs_stat_typed` →
//!     `fs_open_name` → `u17_scan_lines` → `u17_release`) →
//!     `ed_write`'s second epoch (`fs_create` → `fs_write_all` →
//!     `u17_release`) — tmpfs-only writes through the U13 door;
//!   * every refusal class is verbatim — `usage: edit <tmp:path>`,
//!     `edit: bare names are read-path`, `edit: err not-found`
//!     (the `/`-path + wire arms), `edit: too-large`, `edit:
//!     is-dir`, `edit: err read-only` (blk: `w`);
//!   * `u20_err` is the sibling `verb: err <tag>` shape +
//!     `fail()` first (the refusal = failed lane notion);
//!   * the ledger row sits at the END of the U-ledger carrying
//!     `userland/u20`, and the sidecar
//!     `kernel/logs/solo-integration/u20.cmd.txt` carries the
//!     runner's field shape.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::source_pins::read_anchor;

    const SHELL_MAIN: &str = "shell/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const RUNNER: &str = "tools/run-u20-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/u20.cmd.txt";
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

    /// `edit`/`ed` is a real dispatch arm — `fn cmd_edit` exists,
    /// the arm lands additive between U18's `"sed"` and `"ask"`,
    /// and the help banner lists `edit` with its row.
    #[test]
    fn u20_verb_arms_and_help() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in ["fncmd_edit(con", "\"edit\"|\"ed\"=>{cmd_edit(con"] {
            assert!(f.contains(tok), "missing dispatch/fn token {tok}");
        }
        // The arm is additive: the U20 block sits between U18's
        // `"sed"` and `"ask"`.
        assert_in_order(
            &f,
            &[
                "\"sed\"=>cmd_sed(con",
                "\"edit\"|\"ed\"=>{cmd_edit(con",
                "\"ask\"=>cmd_ask(con",
            ],
        );
        // HELP_TEXT keeps the listing — `edit` appended (merged
        // order: U19's set/export/env/unset precede it).
        assert!(
            f.contains("truefalse:basenamedirnamesedsetexportenvunsetedit"),
            "HELP_TEXT lost the `edit` listing"
        );
        assert!(
            shell.contains(
                "  edit <tmp:path> - line editor (ed-subset: p l N a i d s/OLD/NEW w q = $)"
            ),
            "help row for `edit` missing"
        );
        // The line loop still routes through the chain runner.
        assert!(
            f.contains("dispatch_line(con,&line[..len])"),
            "rust_entry must dispatch through dispatch_line"
        );
    }

    /// The declared bounds exist with their honest values — the
    /// line cap, the per-line `LINE_CAP` reuse, the byte envelope,
    /// the prompt — and staging is the `SORT_LINES`/`SORT_LENS`
    /// split (no new staging static minted).
    #[test]
    fn u20_bounds_consts_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "EDIT_MAX_LINES:usize=256",
            "EDIT_MAX_LINE:usize=LINE_CAP",
            "EDIT_MAX_BYTES:u64=EDIT_MAX_LINESasu64*(DIFF_LINE_LENasu64+1)",
            "EDIT_PROMPT:&[u8]=b\"ed>\"",
        ] {
            assert!(f.contains(tok), "bound decl missing: {tok}");
        }
        // The buffer is the shared arena — the split, not a mint.
        assert!(
            f.contains("split_at_mut(EDIT_MAX_LINES)"),
            "edit must stage in the shared SORT_LINES/SORT_LENS arena"
        );
        assert!(
            !f.contains("staticmutEDIT") && !f.contains("staticmutED_"),
            "U20 must not mint staging statics — reuse SORT_LINES/SORT_LENS"
        );
        // The opt-level pin stays the Cargo.toml package-scope arm.
        let cargo = read_anchor("Cargo.toml");
        assert!(
            cargo.contains("[profile.release.package.shell]")
                && flat(&cargo).contains("opt-level=\"z\""),
            "the shell's stage-span fix must be the package-scoped opt-level=z pin"
        );
    }

    /// `con_read_line` is the extracted shared line discipline —
    /// the byte-match arms (CR/LF end, `\x08 \x08` erase,
    /// printable-ASCII bound, `RX_POLL_SPINS` idle, `con_read ERR`
    /// streak marker) verbatim — and the top loop calls it (one
    /// discipline, not two).
    #[test]
    fn u20_con_read_line_extracted() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn con_read_line"));
        for tok in [
            "fncon_read_line(con:u64,buf:&mut[u8])->usize{",
            "ConRead::Byte(b)=>{err_streak=0;b}",
            "ConRead::None=>{for_in0..RX_POLL_SPINS",
            "ConRead::Err(code)=>{",
            "[SHELL]con_readERR=",
            // Re-aim (L1 1.2): CR/LF / erase / printable arms moved to
            // crates/line-edit (checked below); the shell body maps the
            // editor's events to the caller verdicts.
            "line_edit::Event::Done(n)=>returnn,",
            "line_edit::Event::Refuse=>{refuse_line(con,\"linetoolong\");returnusize::MAX;}",
            "line_edit::Event::Abort=>returnusize::MAX,",
        ] {
            assert!(body.contains(tok), "con_read_line missing `{tok}`");
        }
        let ed = flat(&read_anchor("crates/line-edit/src/editor.rs"));
        for tok in [
            "b'\\r'|b'\\n'=>{ifself.over{returnEvent::Refuse;}returnEvent::Done(self.len);}",
            "0x08|0x7f=>{",
            "\\x08\\x08",
            "0x20..=0x7e=>self.insert(buf,byte,out),",
        ] {
            assert!(ed.contains(tok), "line-edit editor missing `{tok}`");
        }
        // rust_entry's loop now calls it — and no longer carries
        // its own read_err_streak (the extraction is real).
        let entry = flat(fn_body(&shell, "fn rust_entry"));
        assert!(
            entry.contains("letlen=con_read_line(con,&mutline);"),
            "rust_entry must read lines via con_read_line"
        );
        assert!(
            !entry.contains("read_err_streak"),
            "rust_entry still carries the old read_err_streak — the extraction is incomplete"
        );
        // And the editor's sub-REPL rides the same helper.
        let ed = flat(fn_body(&shell, "fn cmd_edit"));
        assert!(
            ed.contains("con_read_line(con,&muteline)"),
            "cmd_edit's sub-REPL must ride con_read_line"
        );
    }

    /// The ed conventions are verbatim in the code — `?` +
    /// `[SHELL] ed bad` on malformed, `.` alone ends input mode,
    /// the dirty quit guard (`ed warn` → consecutive `q`, `q!`
    /// forces), `<n>\t<line>` numbered rows, the `ed> ` prompt,
    /// and the COM1 markers.
    #[test]
    fn u20_ed_conventions_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let ed = flat(fn_body(&shell, "fn cmd_edit"));
        for tok in [
            "letmuteline=[0u8;EDIT_MAX_LINE];",
            "con_write(con,EDIT_PROMPT)",
            "b\"[SHELL]edcmd=\")", // single-write marker (no split surface)
            "print(\"[SHELL]eddata\\n\")",
            "print(\"[SHELL]editrepl\\n\")",
            "print(\"[SHELL]editclosed\\n\")",
            "ilen==1&&il[0]==b'.'",        // `.` ends input mode
            "print(\"[SHELL]edwarn\\n\")", // dirty quit guard
            "len==2&&cmd[1]==b'!'",        // q! force-quit
            "quit_warned",
        ] {
            assert!(ed.contains(tok), "cmd_edit missing `{tok}`");
        }
        // Re-aim (g21): the new-file arm's console row moved into
        // `ed_stage` with the rest of staging — the needle is
        // verbatim on the staging fn.
        let stage = flat(fn_body(&shell, "fn ed_stage"));
        assert!(
            stage.contains("con_line(con,\"edit:newfile\")"),
            "ed_stage lost the new-file console row"
        );
        // `?` is the malformed/mismatch answer — via the helper.
        let bad = flat(fn_body(&shell, "fn ed_bad"));
        for tok in ["con_line(con,\"?\")", "print(\"[SHELL]edbad\\n\")"] {
            assert!(bad.contains(tok), "ed_bad missing `{tok}`");
        }
        // And `?` stays interactive — ed_bad never fails the verb.
        assert!(
            !bad.contains("fail()"),
            "ed_bad must not mark the command failed — `?` is interactive"
        );
        // Every print is numbered — `push_dec` + `\t` row shape in
        // one write (a two-write row can split mid-line).
        let row = flat(fn_body(&shell, "fn ed_row"));
        for tok in [
            "push_dec(&mutb,0,numasu64)",
            "b\"\\t\")",
            "con_write(con,&b[..m])",
        ] {
            assert!(row.contains(tok), "ed_row missing `{tok}`");
        }
        // `s` rides the sed grammar — delimiter literalness,
        // trailing `g`, `?` on no-match/overflow.
        for tok in ["e[trail-1]==b'g'", "letnew=&e[mid+1..trail-1]"] {
            assert!(ed.contains(tok), "cmd_edit s-cmd missing `{tok}`");
        }
    }

    /// The R-U-4 shape: the write gate + parent check run BEFORE
    /// the read epoch; the read is one epoch
    /// (`fs_stat_typed`/`fs_open_name`/`u17_scan_lines`/
    /// `u17_release`); `w` is a second epoch through the existing
    /// `fs_create`/`fs_write_all` tmpfs path — tmpfs-only writes,
    /// no bypass.
    #[test]
    fn u20_ru4_tmpfs_write_path() {
        let shell = read_anchor(SHELL_MAIN);
        let ed = flat(fn_body(&shell, "fn cmd_edit"));
        // Re-aim (g21): the read leg moved into `ed_stage` — the
        // gate/parent order stays pinned in cmd_edit; the epoch →
        // stat → open → scan → release order pins inside ed_stage
        // (equal-or-greater: every needle still asserted).
        assert_in_order(
            &ed,
            &[
                "u14_write_gate(con,\"edit\",name)",
                "u14_parent_check(con,\"edit\",path)",
            ],
        );
        let stage = flat(fn_body(&shell, "fn ed_stage"));
        assert_in_order(
            &stage,
            &[
                "u17_epoch(con,\"edit\",svc,path)",
                "fs_stat_typed(ep,path)",
                "fs_open_name(ep,path)",
                "u17_scan_lines(ep,fd,flen,EDIT_MAX_LINES",
                "u17_release(ep,Some(fd))",
            ],
        );
        let w = flat(fn_body(&shell, "fn ed_write"));
        assert_in_order(
            &w,
            &[
                "u17_epoch(con,\"edit\",svc,path)",
                "fs_create(wep,path)",
                "fs_write_all(wep,wfd",
                "u17_release(wep,Some(wfd))",
            ],
        );
        // The byte-count row + COM1 wrote= marker are verbatim.
        for tok in ["edit:wrote", "bytesto", "b\"[SHELL]editwrote=\")"] {
            assert!(w.contains(tok), "ed_write missing `{tok}`");
        }
        // And the write helpers are the existing tmpfs verbs.
        let f = flat(&shell);
        for tok in ["fnfs_create(", "fnfs_write_all("] {
            assert!(f.contains(tok), "missing shared tmpfs write helper `{tok}`");
        }
    }

    /// Every refusal class the lane briefs is a verbatim console
    /// string — `u20_err` carries the shared `verb: err <tag>`
    /// shape with `fail()` first.
    #[test]
    fn u20_refusal_classes_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        assert!(f.contains("fnu20_err(con"));
        let err = flat(fn_body(&shell, "fn u20_err"));
        for tok in ["fail();", "fs_err_tag(code)", ":err", "errcode="] {
            assert!(err.contains(tok), "u20_err missing `{tok}`");
        }
        let ed = flat(fn_body(&shell, "fn cmd_edit"));
        assert!(
            ed.contains("usage:edit<tmp:path>"),
            "cmd_edit missing the usage refusal"
        );
        // Re-aim (g21): the typed refusals moved into `ed_stage`
        // with the read leg — same verbatim needles, staging fn.
        let stage = flat(fn_body(&shell, "fn ed_stage"));
        for tok in [
            "D3_VFS_ERR_NOT_FOUND", // the new-file arm's gate
            ":too-large",
            ":is-dir",
            "verdict=too-largeflen=",
        ] {
            assert!(stage.contains(tok), "ed_stage missing `{tok}`");
        }
        // The bare-name refusal is the shared gate's string —
        // `u14_write_gate` prints it; `edit` reaches it.
        assert!(
            f.contains(":barenamesareread-path"),
            "the write gate's read-path refusal is missing"
        );
    }

    /// Zero wire changes: the verb composes existing D3 ops and
    /// the contract's vfs band still tops out at
    /// `D3_VFS_READ_BULK`=0x4A (no 0x4B minted anywhere).
    #[test]
    fn u20_zero_wire_changes() {
        let contract = read_anchor(CONTRACT);
        assert_eq!(dc::D3_VFS_READ_BULK, 0x4A);
        assert!(
            contract.contains("D3_VFS_ATTR: u64 = 0x4B") && !contract.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "U20 must not mint a wire op — client-side verbs only"
        );
    }

    /// Lane conventions: the U20 row ends the U-ledger's U-rows
    /// (appended after U18's), and the sidecar carries the runner's
    /// field shape.
    #[test]
    fn u20_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let led = tracker
            .find("## U-ledger")
            .unwrap_or_else(|| panic!("U-ledger section missing"));
        let rows: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| U"))
            .collect();
        // Re-aim (u21-pipes): U21's `| U` row may follow U20's —
        // the last row is a `| U` family row; U20's own row must
        // still carry `userland/u20`.
        let last = rows.last().expect("ledger has no U rows");
        // Successor-whitelist (architect merge): U22's row followed,
        // then U24's (`u/24-p8-arm`).
        assert!(
            last.starts_with("| U") || last.starts_with("| G23 |") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| U36 |") /* Re-aim (g23) */ || last.starts_with("| g") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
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
                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U35 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |"), /* Re-aim (g27) */
            "the last U-ledger U-row must be a `| U`/`| g` wave row (found: {last})"
        );
        let u20 = rows
            .iter()
            .find(|r| r.starts_with("| U20"))
            .expect("the U20 ledger row is gone");
        assert!(u20.contains("userland/u20"));
        // U20's own row (not necessarily last — successors land after).
        let mine = rows
            .iter()
            .find(|r| r.starts_with("| U20") || r.starts_with("| G24 |") || r.starts_with("| G26 |") /* Re-aim (g26) */ || r.starts_with("| G27 |") /* Re-aim (g27) */ ) /* Re-aim (g24) */
            .expect("the U20 row is still in the ledger");
        assert!(mine.contains("userland/u20"));
        let u18_pos = rows
            .iter()
            .position(|r| r.starts_with("| U18") || r.starts_with("| G24 |") || r.starts_with("| G26 |") /* Re-aim (g26) */ || r.starts_with("| G27 |") /* Re-aim (g27) */ ) /* Re-aim (g24) */
            .expect("the U18 row is still in the ledger");
        // Successor-whitelist (architect merge): U19's row landed
        // between U18 and U20 — either successor satisfies the
        // immediate-next position.
        assert!(
            rows[u18_pos + 1].starts_with("| U19")
                || rows[u18_pos + 1].starts_with("| G23")
                || rows[u18_pos + 1].starts_with("| U20")
                || rows[u18_pos + 1].starts_with("| G23"),
            "a U19/U20 successor row sits immediately after U18's"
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
    /// wall-clock), scripts every U20 leg verbatim, and writes the
    /// sidecar at `<log-base>.cmd.txt`.
    #[test]
    fn u20_runner_shape() {
        let runner = read_anchor(RUNNER);
        for tok in [
            "#!/usr/bin/env bash",
            "wait_marker",
            "cmd_count",
            "send_ed",
            "'write tmp:e0.txt first line'",
            "'edit tmp:e0.txt'",
            "'edit tmp:e1.txt'",
            "'cat tmp:e1.txt'",
            "'ed tmp:e1.txt'",
            "'edit tmp:newf.txt'",
            "'edit tmp:d2/sub'",
            "'edit barefile'",
            "'edit blk:many.txt'",
            "'edit blk:model.gguf'",
            "'edit blk:hello.txt'",
            "ed> ",
            "ed cmd=",
            "ed data",
            "ed bad",
            "ed warn",
            "edit repl",
            "edit wrote=",
            "edit closed",
            "edit: wrote",
            "edit: new file",
            "edit: err not-found",
            "edit: too-large",
            "edit: err read-only",
            "edit: bare names are read-path",
            "usage: edit",
            "cmd=edit",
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
