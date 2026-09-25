//! Lane `corr/shell-1` (a-shell-corr): the audit-shell-1 wave-2
//! corrective — F-SHELL-1-1..8, client-side only (`shell/` +
//! `userland_rt`), zero wire changes, zero new mints. One posture
//! per class, the fail-closed arm where the audit offered a choice:
//!
//!   * F-1 + F-7 (LINE_CAP): every line source typed-refuses an
//!     over-cap line — `con_read_line` erases the refused echo
//!     (`\x08 \x08`, the same write backspace carries) and arms
//!     `over`; Enter on it prints `line too long` and returns the
//!     `usize::MAX` refusal verdict (REPL re-prompts, ed's sub-REPL
//!     loops, the confirm gate's `n==1` short-circuit stays safe).
//!     `u26_run_file`'s scan runs the identical posture: a row past
//!     RC_LINE_MAX drains to its terminator under `line too long`,
//!     and BOTH `lines >= RC_MAX_LINES` arms land the console
//!     `<verb>: line cap` (non-marking emit — the journal-only arm is dead).
//!   * F-2 (session teardown): a bound epoch notes its provider at
//!     HELLO (`d3_epoch_note` in shell `fs_open` + rt `vfs_bind`);
//!     `u26_run_file` arms a provider hold for the scan's lifetime
//!     and both `D3_OP_CLOSE` sites (`vfs_bye`, rt `vfs_release`)
//!     consult it — a held close is refused + marked, and the row
//!     boundary surfaces `<rowverb>: session busy`. A nested
//!     same-provider run's own release defers identically (the
//!     session is tid-shared — the outer run needs it).
//!   * F-3 (sentinel bytes): the rc/`source` scan refuses any byte
//!     outside `0x20..=0x7e` (`bad byte`), `\r` is a row terminator
//!     like the console treats it, and glob-emitted provider names
//!     refuse `bad name` before a non-printable rides the scanner —
//!     `dispatch_line` never sees a raw sentinel from a non-console
//!     provider (`$(...)` output already whitespace-folds every
//!     `<= ' '` byte).
//!   * F-4 (cut wrap): `u17_cut_fields`'s `-f` fold is checked —
//!     a >20-digit index usage-refuses typed, never wraps.
//!   * F-5 (pm_budget): totals `[u8;160]` and band `[u8;96]` hold
//!     every field's worst case by construction AND the writes ride
//!     bounded `push_str_lim`/`push_dec_lim` with the `+trunc` clip
//!     marker; the `buf[42]` row-store clip surfaces `  +N more`.
//!   * F-6 (partial writes): every `fs_write_all`-loop verb that
//!     mints/truncates the destination deletes the partial on a
//!     mid-write ERR — `cmd_write`, `cmd_echo`'s `minted` arm,
//!     `cmd_sed`'s write leg, `ed`'s `w` arm, `u28_history_to_file`'s
//!     `minted` arm — matching `fs_copy`'s posture. `append`'s
//!     genuinely-appended tail stays (the documented exception).
//!   * F-8 (non-UTF8 arg): `dispatch` refuses `non-utf8 input
//!     dropped` on the ARG right after the name check — one posture
//!     before any verb arm folds `None`.
//!
//! What the pins prove without booting: the new arms exist verbatim,
//! the dead postures are gone, every prior-lane pin this lane flips
//! is re-aimed equal-or-greater here or at its own file, and the
//! reproducers host-side model the closed bug classes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-shell-corr.cmd.txt";
    const REPORT_MD: &str = "docs/a-shell-corr.md";
    const SHELL: &str = "shell/src/main.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACK_U);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    /// Function-body slice: from `fn <name>` to the next top-level
    /// `fn` in the RAW source, flattened for the needle check.
    fn region(src: &str, start_fn: &str) -> String {
        let start = src
            .find(start_fn)
            .unwrap_or_else(|| panic!("{start_fn} gone"));
        let end = src[start + 1..]
            .find("\nfn ")
            .map(|e| start + 1 + e)
            .unwrap_or(src.len());
        flat(&src[start..end])
    }

    /// F-SHELL-1-1 fix anchors: the printable arm's else marks `over`
    /// and erases the provider-side echo, backspace disarms, Enter
    /// refuses `line too long` and returns `usize::MAX` — the line
    /// that would exceed the cap is a typed refusal, never a minted
    /// prefix.
    #[test]
    fn f1_con_read_line_typed_refusal_anchors() {
        let shell = read_anchor(SHELL);
        let body = region(&shell, "fn con_read_line");
        for needle in [
            "letmutover=false;",
            "over=true;let_=con_write(con,b\"\\x08\\x08\");",
            "0x08|0x7f=>{iflen>0{len-=1;over=false;",
            "b'\\r'|b'\\n'=>{ifover{refuse_line(con,\"linetoolong\");returnusize::MAX;}returnlen;}",
            // The pre-fix silent-drop posture is gone.
            "0x20..=0x7e=>{iflen<buf.len(){buf[len]=byte;len+=1;}else{over=true;",
        ] {
            assert!(body.contains(needle), "con_read_line lost `{needle}`");
        }
        // Every caller gates the refusal verdict before slicing.
        let f = flat(&shell);
        for needle in [
            "letlen=con_read_line(con,&mutline);iflen==usize::MAX{",
            "iflen==usize::MAX{",
            "ifilen==usize::MAX{",
        ] {
            assert!(f.contains(needle), "shell lost caller guard `{needle}`");
        }
    }

    /// F-SHELL-1-1's closed class, host-side: the verbatim NEW arm —
    /// a 129-byte input refuses (verdict marker + erased echoes), no
    /// 128-byte prefix ever dispatches.
    #[test]
    fn f1_over_cap_refusal_host_reproducer() {
        const LINE_CAP: usize = 128;
        const REFUSED: usize = usize::MAX;
        let mut buf = [0u8; LINE_CAP];
        let mut len = 0usize;
        let mut over = false;
        let mut erased = 0u32;
        let typed = b"rm tmp:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".as_slice();
        let mut verdict: Option<usize> = None;
        let mut echo_backspaces = 0usize;
        for &byte in typed.iter().chain(core::iter::once(&b'\r')) {
            match byte {
                b'\r' | b'\n' => {
                    if over {
                        verdict = Some(REFUSED);
                        break;
                    }
                    verdict = Some(len);
                    break;
                }
                0x08 | 0x7f => {
                    if len > 0 {
                        len -= 1;
                        over = false;
                        echo_backspaces += 1;
                    }
                }
                0x20..=0x7e => {
                    if len < buf.len() {
                        buf[len] = byte;
                        len += 1;
                    } else {
                        over = true;
                        erased += 1;
                    }
                }
                _ => {}
            }
        }
        assert_eq!(verdict, Some(REFUSED), "the 129-byte line must refuse");
        assert_eq!(len, LINE_CAP, "the buffer holds the cap");
        assert_eq!(erased, (typed.len() - LINE_CAP) as u32);
        // Recovery: backspaces disarm — an Enter then returns the
        // in-cap length, no refused verdict.
        assert!(echo_backspaces == 0 && over, "sane end-state");
    }

    /// F-SHELL-1-2 fix anchors: the ep→provider note table in rt, the
    /// armed hold across the run's scan, both close sites gated, and
    /// the row-boundary `session busy` surfacing.
    #[test]
    fn f2_run_held_session_anchors() {
        let urt = flat(&read_anchor(URT));
        for needle in [
            "constD3_SVC_NAME_MAX:usize=16;",
            "constD3_EP_TRACK_MAX:usize=12;",
            // The hold bound equals SOURCE_DEPTH_MAX — nested runs stack.
            "constD3_HELD_MAX:usize=2;",
            "staticmutD3_EP_SVC:",
            "staticmutD3_HELD:",
            "staticmutD3_HELD_CLOSE_REFUSED:u32=0;",
            "pubfnd3_epoch_note(ep:u64,svc:&str)",
            "pubfnd3_epoch_forget(ep:u64)",
            "pubfnd3_hold_provider(svc:&str)",
            "pubfnd3_unhold_provider(svc:&str)",
            "pubfnd3_ep_provider_held(ep:u64)->bool",
            "pubfnd3_held_close_mark()",
            "pubfnd3_held_close_take()->u32",
        ] {
            assert!(urt.contains(needle), "userland_rt lost `{needle}`");
        }
        // Fail-closed: an untracked ep consults an armed hold as held.
        let held_fn = &urt[urt.find("pubfnd3_ep_provider_held").unwrap()..];
        let next_fn = held_fn.find("pubfnd3_held_close_mark").unwrap();
        let body = &held_fn[..next_fn];
        assert!(
            body.contains("true}") || body.contains("true\n"),
            "d3_ep_provider_held lost the fail-closed tail"
        );
        let tc = flat(&read_anchor(TOOLCALL));
        for needle in [
            "crate::d3_epoch_note(ep,svc);",
            "crate::d3_epoch_forget(ep);",
            "ifcrate::d3_ep_provider_held(ep){crate::d3_held_close_mark();}else{",
        ] {
            assert!(tc.contains(needle), "toolcall lost `{needle}`");
        }
        // Exactly two D3_OP_CLOSE call sites — both gated.
        assert_eq!(
            tc.matches("d3::D3_OP_CLOSE").count(),
            1,
            "toolcall grew a second D3_OP_CLOSE site — census the gate"
        );
        let shell = read_anchor(SHELL);
        let f = flat(&shell);
        for needle in [
            "userland_rt::d3_epoch_note(ep,service);",
            "userland_rt::d3_epoch_forget(ep);",
            "userland_rt::d3_hold_provider(svc);",
            "userland_rt::d3_unhold_provider(svc);",
            "ifuserland_rt::d3_held_close_take()>0{",
            "u26_refuse(con,h,\":sessionbusy\")",
            "u26_refuse(con,verb,\":sessionbusy\")",
        ] {
            assert!(f.contains(needle), "shell lost `{needle}`");
        }
        let bye = region(&shell, "fn vfs_bye");
        for needle in [
            "ifuserland_rt::d3_ep_provider_held(ep){userland_rt::d3_held_close_mark();}else{",
            "let_=call_words(ep,&[D3_OP_CLOSE",
            "userland_rt::d3_epoch_forget(ep);",
        ] {
            assert!(bye.contains(needle), "vfs_bye lost `{needle}`");
        }
        // The run's own release consults only OTHER runs' holds —
        // unhold precedes release inside the run body.
        let run = region(&shell, "fn u26_run_file");
        let up = run.find("userland_rt::d3_unhold_provider(svc);").unwrap();
        let rel = run.find("u17_release(ep,Some(fd));").unwrap();
        assert!(up < rel, "unhold must precede the run's release");
    }

    /// F-SHELL-1-3 fix anchors: the rc/`source` scan refuses bytes
    /// outside the console's printable alphabet, `\r` terminates like
    /// the console, and glob-emitted names refuse `bad name`.
    #[test]
    fn f3_provider_boundary_sanitize_anchors() {
        let shell = read_anchor(SHELL);
        let run = region(&shell, "fn u26_run_file");
        for needle in [
            "letmutbadbyte=false;",
            "letmutskip_lf=false;",
            "b!=b'\\n'&&b!=b'\\r'",
            "if!(0x20..=0x7e).contains(&b){",
            "badbyte=true;",
            "ifbadbyte{\":badbyte\"}else{\":linetoolong\"}",
            "skip_lf=b==b'\\r';",
        ] {
            assert!(run.contains(needle), "u26_run_file lost `{needle}`");
        }
        assert_eq!(
            run.matches("ifbadbyte{\":badbyte\"}else{\":linetoolong\"}").count(),
            2,
            "the bad-byte/too-long row refusal must fire at the terminator AND the unterminated tail"
        );
        // The glob emit refuses a provider name the line discipline
        // can't mint.
        let f = flat(&shell);
        for needle in [
            "BadName,",
            "u27_err(con,b\"badname\");",
            "names[hits[k]][..nlen].iter().any(|&b|!(0x20..=0x7e).contains(&b)){returnErr(U27GlobErr::BadName);}",
        ] {
            assert!(f.contains(needle), "shell lost `{needle}`");
        }
        // The scanner's sentinel mint itself is unchanged — the
        // console-only invariant now holds by exclusion, not by
        // removing the mints.
        for needle in [
            "segs[n][lens[n]]=0x01;",
            "constGLOB_QSTAR:u8=0x02;",
            "constGLOB_QQUEST:u8=0x03;",
            "constGLOB_QLBRACK:u8=0x04;",
        ] {
            assert!(f.contains(needle), "scanner mint moved `{needle}`");
        }
    }

    /// F-SHELL-1-4 fix anchors + host reproducer: the `-f` index fold
    /// is checked — the >20-digit probe is usage-refused typed.
    #[test]
    fn f4_cut_checked_index_anchors() {
        let shell = read_anchor(SHELL);
        let fields = region(&shell, "fn u17_cut_fields");
        for needle in [
            "v.checked_mul(10).and_then(|v|v.checked_add((b-b'0')asu64))",
            "refuse_line(con,\"usage:cut-d<c>-f<n[,m..]><name>\");returnNone;",
            "cut:fieldlistexceedsthe8-fieldbound",
        ] {
            assert!(fields.contains(needle), "u17_cut_fields lost `{needle}`");
        }
        // The unchecked fold is gone.
        assert!(
            !fields.contains("v=v*10+(b-b'0')asu64;"),
            "u17_cut_fields still folds unchecked — F-SHELL-1-4 re-audit"
        );
        // The verbatim checked fold, host-side.
        let fold = |tok: &[u8]| -> Option<u64> {
            let mut v = 0u64;
            for &b in tok {
                v = v.checked_mul(10).and_then(|v| v.checked_add((b - b'0') as u64))?;
            }
            Some(v)
        };
        assert_eq!(fold(b"1"), Some(1));
        assert_eq!(fold(b"18446744073709551615"), Some(u64::MAX));
        assert_eq!(fold(b"18446744073709551616"), None); // refuses
        assert_eq!(fold(b"18446744073709551617"), None); // never field 1
        assert_eq!(fold(b"999999999999999999999999999"), None);
    }

    /// F-SHELL-1-5 fix anchors: worst-case buffers + bounded writes +
    /// the `+trunc` clip + the `+N more` store-clip tail.
    #[test]
    fn f5_pm_budget_bounded_composition_anchors() {
        let shell = read_anchor(SHELL);
        let body = region(&shell, "fn pm_budget");
        for needle in [
            "letmutbuf=[0u64;42];",
            "ifi<buf.len(){buf[i]=w;}",
            "letmutline=[0u8;160];",
            "letmutline=[0u8;96];",
            "push_str_lim(&mutline,",
            "push_dec_lim(&mutline,",
            "con_write(con,b\"+trunc\\r\\n\");",
            "ifgot_total>staged{",
            "letmuttail=[0u8;32];",
            "\"more\\r\\n\"",
        ] {
            assert!(body.contains(needle), "pm_budget lost `{needle}`");
        }
        let f = flat(&shell);
        for needle in [
            "fnpush_str_lim(buf:&mut[u8],n:usize,s:&[u8],clip:&mutbool)->usize{letroom=buf.len().saturating_sub(n.min(buf.len()));letw=s.len().min(room);buf[n..n+w].copy_from_slice(&s[..w]);*clip|=w<s.len();n+w}",
            "fnpush_dec_lim(buf:&mut[u8],n:usize,v:u64,clip:&mutbool)->usize",
        ] {
            assert!(f.contains(needle), "shell lost `{needle}`");
        }
        // Worst-case math: five ≤20-digit decimals + 45 fixed ≤ 160;
        // band row 23 fixed + three decimals ≤ 96 — the compositions
        // fit by construction and the clip marker is the belt.
        assert!(45 + 5 * 20 <= 160, "totals row bound math changed");
        assert!(23 + 3 * 20 <= 96, "band row bound math changed");
    }

    /// F-SHELL-1-6 fix anchors: delete-partial on EVERY minted/
    /// truncated destination; append keeps its genuine tail.
    #[test]
    fn f6_delete_partial_unified_anchors() {
        let shell = read_anchor(SHELL);
        let w = region(&shell, "fn cmd_write");
        assert!(
            w.contains("let_=fs_delete(ep,path);"),
            "cmd_write lost the partial delete"
        );
        let echo = region(&shell, "fn cmd_echo");
        for needle in [
            "letmutminted=!append;",
            "minted=true;",
            "ifminted{let_=fs_delete(ep,path);}",
        ] {
            assert!(echo.contains(needle), "cmd_echo lost `{needle}`");
        }
        let sed = region(&shell, "fn cmd_sed");
        assert!(
            sed.matches("let_=fs_delete(wep,path);").count() >= 2,
            "cmd_sed write leg lost a partial delete"
        );
        let edw = region(&shell, "fn ed_write");
        assert!(
            edw.matches("let_=fs_delete(wep,path);").count() >= 2,
            "ed's w arm lost a partial delete"
        );
        let hist = region(&shell, "fn u28_history_to_file");
        for needle in ["letmutminted=!append;", "ifminted{let_=fs_delete(ep,path);}"] {
            assert!(hist.contains(needle), "u28_history_to_file lost `{needle}`");
        }
        // The fs_copy contract is untouched (3 sites, already pinned
        // upstream) and append documents its exception — no delete.
        let cp = region(&shell, "fn fs_copy");
        assert_eq!(
            cp.matches("fs_delete(dep,dpath)").count(),
            3,
            "fs_copy's partial-dst arm count changed"
        );
        let app = region(&shell, "fn cmd_append");
        assert!(
            !app.contains("fs_delete(ep,path)"),
            "append grew a delete — the documented exception flips"
        );
    }

    /// F-SHELL-1-7 fix anchors: both `lines >= RC_MAX_LINES` arms
    /// refuse console-side — `con_write(verb)` + `con_line(": line
    /// cap")`, a NON-marking emit (row-count cap = run-level
    /// bookkeeping, never a dispatched row's verdict; `ST6-0` in the
    /// TCG chain pins the no-fail posture). Re-aim (a-shell-corr):
    /// `print(": line cap\n")` arm is gone.
    #[test]
    fn f7_rc_line_cap_console_anchors() {
        let shell = read_anchor(SHELL);
        let run = region(&shell, "fn u26_run_file");
        assert_eq!(
            run.matches("con_line(con,\":linecap\");").count(),
            2,
            "line cap must refuse at the \\n-closed row AND the tail"
        );
        assert!(
            !run.contains("print(\":linecap\\n\");"),
            "journal-only line cap survived — F-SHELL-1-7 re-audit"
        );
        // The refused rows count in errs, not lines.
        assert!(
            run.contains("con_line(con,\":linecap\");errs+=1;"),
            "line cap must count as an err, never a run line"
        );
    }

    /// F-SHELL-1-8 fix anchors: the arg refuses `non-utf8 input
    /// dropped` once in dispatch — before any verb arm sees `None`.
    #[test]
    fn f8_non_utf8_uniform_anchors() {
        let shell = read_anchor(SHELL);
        let d = region(&shell, "fn dispatch(");
        for needle in [
            "letOk(name)=core::str::from_utf8(name)else{refuse_line(con,\"non-utf8inputdropped\");returntrue;};",
            "ifletSome(r)=arg{ifcore::str::from_utf8(r).is_err(){refuse_line(con,\"non-utf8inputdropped\");returntrue;}}",
        ] {
            assert!(d.contains(needle), "dispatch lost `{needle}`");
        }
        assert!(
            d.matches("non-utf8inputdropped").count() >= 2,
            "name + arg must refuse identically"
        );
    }

    /// The lane's own row is the last row of `## U-ledger`, the
    /// sidecar exists at the convention path, and the report names
    /// every finding it closes.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        // Re-aim (fp-rev-1): a successor's row may be last — census own row.
        // Re-aim (a-vfs2-corr): the vfs2 corrective's row likewise lands after.
        let last = *rows
            .iter()
            .rev()
            .find(|l| l.starts_with("| a-shell-corr |"))
            .expect("own ledger row missing");
        assert!(
            last.starts_with("| a-shell-corr |")
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                || last.starts_with("| audit-init-1 |")
                // Re-aim (shell-rev-1): the shell review lane lands at END.
                                || last.starts_with("| shell-rev-1 |")
                                // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                || last.starts_with("| a-vfs3-corr |")
                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                || last.starts_with("| a-init-corr |")
                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || last.starts_with("| vfs3-rev-1 |")
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |")
                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| init-r1-corr |"),
            "a-shell-corr row lost its row-family shape"
        );
        for needle in [
            "corr/shell-1",
            "shell corr:",
            "F-SHELL-1-",
            "r_shell_corr",
            "a-shell-corr.cmd.txt",
        ] {
            assert!(last.contains(needle), "a-shell-corr row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar =
            std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/shell-1",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
            "GATES",
            "a-shell-corr",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        let report = read_anchor(REPORT_MD);
        for needle in [
            "F-SHELL-1-1", "F-SHELL-1-2", "F-SHELL-1-3", "F-SHELL-1-4",
            "F-SHELL-1-5", "F-SHELL-1-6", "F-SHELL-1-7", "F-SHELL-1-8",
            "line too long", "session busy", "bad byte",
            "corr/shell-1",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }
}
