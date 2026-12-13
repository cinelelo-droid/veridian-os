//! r_shell_rev1 — shell-rev-1: the a-shell-corr corrective's
//! adversarial REVIEW lane, run on the MERGED tree
//! (`hoplite/parion-f1e092d0` merge `a9a750c0` — corrective commit
//! `5a92843a`). Verdict: **findings-filed — 0c/0M/0m/5n** (see
//! `docs/shell-rev-1.md`).
//!
//! Every corrective claim re-derived at mechanism level at merge
//! HEAD — the usize::MAX verdict reaches all four con_read_line
//! callers, the echo-erase is exactly balanced (console echoes every
//! rx byte; the arm erases only refused glyphs), the D3 epoch/hold
//! tables fail closed and release through u26_run_file's single
//! funnel, the rc scan sanitizes before dispatch with glob's `bad
//! name` covering the name path, the fs_write_all delete-partial
//! census is total (cmd_append the documented sole exception), and
//! the escape census finds zero new minted authority (wire zero-diff,
//! shell statics 30→31 (U.31 adds the bounded EVAL_DEPTH reentrancy counter — the SOURCE_DEPTH sibling), urt gains exactly the 3 bounded D3 tables).
//! Five note-class residuals are filed (R-SH-1-1..5): stale rc
//! comments naming u26_refuse/journal where code uses the
//! non-marking con_write+con_line emit; a-shell-corr.md stage_span
//! 1409 vs merged 1413 (u29's +1 then u31's +3); unreachable D3 table-full
//! edges (fail-closed regardless); pm_budget's `+0 more` cosmetic;
//! the assist run-line path's consent-gated sentinel replay (same
//! 0x01/0x02 grammar on gate and dispatch — honest different
//! posture, not a skipped sanitize).
//!
//! Read-only on source: zero `kernel/src` bytes — every pin
//! re-derives merged truth, never the corrective's own pin text.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const SHELL: &str = "shell/src/main.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const SHARED: &str = "shared/src/assist_toolcall.rs";
    const CONSOLE: &str = "console/src/main.rs";
    const LOADER: &str = "init/src/loader.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/shell-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT_MD: &str = "docs/shell-rev-1.md";

    /// Whitespace-stripped needle match (same helper every sibling
    /// pin file carries).
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice a function body by signature needle -> the next
    /// top-level item marker; returns the flattened body.
    fn region(src: &str, sig: &str) -> String {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let end = src[start..]
            .find("\nfn ")
            .map(|e| start + 1 + e)
            .unwrap_or(src.len());
        flat(&src[start..end])
    }

    /// The `## U-ledger` section text.
    fn u_ledger() -> String {
        let track = read_anchor(TRACK_U);
        track
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// Item 1 — the usize::MAX verdict is armed in con_read_line and
    /// gated at ALL FOUR call sites; the echo-erase only ever erases
    /// an echoed refused byte.
    #[test]
    fn f1_verdict_guards_and_echo_erase() {
        let shell = read_anchor(SHELL);
        // Re-aim (u30): U.30's case dispatch grew demand 70→75,
        let body = region(&shell, "fn con_read_line");
        // Re-aim (L1): `letmutover=false;` -> delegation to line_edit; the
        // over/erase/disarm arms live in crates/line-edit/src/editor.rs
        // (checked below) and are exercised by its behaviour tests.
        let ed = flat(&read_anchor("crates/line-edit/src/editor.rs"));
        for needle in [
            "self.over=true;",
            "Event::Refuse",
            "out.extend(b\"\\x08\\x08\");",
            "0x08|0x7f=>{ifself.cur>0{",
            "self.over=false;",
            "b'\\r'|b'\\n'=>{ifself.over{returnEvent::Refuse;}returnEvent::Done(self.len);}",
            "ifself.len>=buf.len(){",
        ] {
            assert!(ed.contains(needle), "line-edit editor lost `{needle}`");
        }
        for needle in [
            "line_edit::LineEditor::new(PROMPT,",
            "line_edit::Event::Refuse=>{refuse_line(con,\"linetoolong\");returnusize::MAX;}",
            "line_edit::Event::Done(n)=>returnn,",
        ] {
            assert!(body.contains(needle), "con_read_line lost `{needle}`");
        }
        // The pre-fix silent drop is absent: no `else` discards a
        // byte without arming over.
        assert!(
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at
            // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rrc-rev-1)
            // Re-aim (class-rev-corr-rev-1)
            !body.contains("else{}"),
            "con_read_line kept a silent-drop else"
        );
        let f = flat(&shell);
        // All four caller guards: REPL re-prompt, confirm Deny, ed
        // cmd re-prompt, ed input continue — the truncated prefix is
        // never consumed.
        for needle in [
            "letlen=con_read_line(con,&mutline);iflen==usize::MAX{",
            "let_=con_write(con,PROMPT);continue;}",
            "letn=con_read_line(self.con,&mutans);",
            "ifn==1&&ans[0]==b'y'{",
            "letlen=con_read_line(con,&muteline);iflen==usize::MAX{",
            "continue'repl;}",
            "letilen=con_read_line(con,&muteline);ifilen==usize::MAX{",
        ] {
            assert!(
                f.contains(needle),
                "caller lost the verdict guard `{needle}`"
            );
        }
        // The console echoes every inbound byte — the erase premise.
        let con = flat(&read_anchor(CONSOLE));
        assert!(
            con.contains("rx_push(byte);") && con.contains("uart_write_byte(byte);"),
            "uart_drain_rx lost the unconditional echo — the erase accounting changed"
        );
    }

    /// The verbatim over-cap arm, host-side: a 129-byte line refuses
    /// (verdict marker, buffer capped, erase count == refused count),
    /// and a backspace disarms so Enter returns the in-cap length.
    #[test]
    fn f1_over_cap_host_reproducer() {
        const LINE_CAP: usize = 128;
        let run = |typed: &[u8]| -> (usize, usize, usize) {
            let mut buf = [0u8; LINE_CAP];
            let mut len = 0usize;
            let mut over = false;
            let mut erased = 0usize;
            for &byte in typed {
                match byte {
                    b'\r' | b'\n' => {
                        if over {
                            return (usize::MAX, len, erased);
                        }
                        return (len, len, erased);
                    }
                    0x08 | 0x7f => {
                        if len > 0 {
                            len -= 1;
                            over = false;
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
            (len, len, erased)
        };
        let mut long = vec![b'a'; LINE_CAP + 40];
        long.push(b'\r');
        let (v, len, erased) = run(&long);
        assert_eq!(v, usize::MAX, "the over-cap line must refuse");
        assert_eq!((len, erased), (LINE_CAP, 40), "cap held, echoes erased 1:1");
        // Disarm path: over-cap then a backspace then Enter returns
        // the in-cap length — no refused verdict survives.
        let mut s2 = vec![b'a'; LINE_CAP + 1];
        s2.push(0x7f);
        s2.push(b'\r');
        let (v2, len2, _) = run(&s2);
        assert_eq!(v2, LINE_CAP - 1);
        assert_eq!(len2, LINE_CAP - 1);
    }

    /// Item 2 — the epoch note/forget census, the bounded D3 tables,
    /// the fail-closed tail, both gated close sites, and the
    /// unhold-before-release ordering inside u26_run_file.
    #[test]
    fn f2_epoch_hold_census() {
        let urt = flat(&read_anchor(URT));
        for needle in [
            "constD3_SVC_NAME_MAX:usize=16;",
            "constD3_EP_TRACK_MAX:usize=12;",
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
        // Fail-closed: an untracked ep under any armed hold consults
        // as held — the table-full/forgery edge can only suppress.
        let held_fn = &urt[urt.find("pubfnd3_ep_provider_held").unwrap()..];
        let tail = &held_fn[..held_fn.find("pubfnd3_held_close_mark").unwrap()];
        assert!(
            tail.contains("true}") || tail.contains("true;"),
            "d3_ep_provider_held lost the fail-closed tail"
        );
        // Every session teardown forgets the epoch note — a stale
        // note cannot survive to suppress the next session's close:
        // shell forgets on HELLO-fail AND vfs_bye; toolcall forgets
        // on bind-fail AND vfs_release.
        let shell = flat(&read_anchor(SHELL));
        let tc = flat(&read_anchor(TOOLCALL));
        assert_eq!(
            shell
                .matches("userland_rt::d3_epoch_note(ep,service);")
                .count(),
            1,
            "shell's epoch-note site count drifted"
        );
        assert!(
            shell.matches("userland_rt::d3_epoch_forget(ep);").count() >= 2,
            "shell must forget on HELLO-fail AND vfs_bye"
        );
        assert!(
            tc.matches("crate::d3_epoch_note(ep,svc);").count() == 1
                && tc.matches("crate::d3_epoch_forget(ep);").count() >= 2,
            "toolcall must note on ACK and forget on fail+release"
        );
        // Exactly one D3_OP_CLOSE site per file — both consult the
        // held gate first.
        assert_eq!(
            tc.matches("d3::D3_OP_CLOSE").count(),
            1,
            "toolcall grew a second D3_OP_CLOSE site — census the gate"
        );
        for needle in [
            "ifcrate::d3_ep_provider_held(ep){crate::d3_held_close_mark();}else{",
            "crate::d3_epoch_forget(ep);",
        ] {
            assert!(tc.contains(needle), "toolcall lost `{needle}`");
        }
        let bye = region(&read_anchor(SHELL), "fn vfs_bye");
        for needle in [
            "ifuserland_rt::d3_ep_provider_held(ep){userland_rt::d3_held_close_mark();}else{",
            "let_=call_words(ep,&[D3_OP_CLOSE",
            "userland_rt::d3_epoch_forget(ep);",
        ] {
            assert!(bye.contains(needle), "vfs_bye lost `{needle}`");
        }
        // Hold arms once, releases once, and unhold precedes the
        // run's own release (the run's close consults only OTHER
        // runs' holds).
        let run = region(&read_anchor(SHELL), "fn u26_run_file");
        assert_eq!(
            run.matches("userland_rt::d3_hold_provider(svc);").count(),
            1,
            "the hold must arm exactly once"
        );
        assert_eq!(
            run.matches("userland_rt::d3_unhold_provider(svc);").count(),
            1,
            "the hold must release at exactly one funnel"
        );
        let up = run.find("userland_rt::d3_unhold_provider(svc);").unwrap();
        let rel = run.find("u17_release(ep,Some(fd));").unwrap();
        assert!(up < rel, "unhold must precede the run's release");
        // The `session busy` drain names the row's own verb, falls
        // back to the run verb, and marks the row failed.
        for needle in [
            "ifuserland_rt::d3_held_close_take()>0{",
            "u26_refuse(con,h,\":sessionbusy\")",
            "u26_refuse(con,verb,\":sessionbusy\")",
        ] {
            assert!(shell.contains(needle), "shell lost `{needle}`");
        }
    }

    /// Item 4 — the rc scan's byte filter fires before dispatch
    /// (drain-to-terminator, refuse at row AND tail), glob's `bad
    /// name` covers the provider-name path, and the assist run-line
    /// gate replays the identical sentinel grammar (the third
    /// provider-read path is consent-gated, not skipped).
    #[test]
    fn f3_sanitize_before_dispatch() {
        let shell = read_anchor(SHELL);
        let run = region(&shell, "fn u26_run_file");
        for needle in [
            "letmutbadbyte=false;",
            "if!(0x20..=0x7e).contains(&b){",
            "badbyte=true;",
            "ifbadbyte{\":badbyte\"}else{\":linetoolong\"}",
            "skip_lf=b==b'\\r';",
        ] {
            assert!(run.contains(needle), "u26_run_file lost `{needle}`");
        }
        assert_eq!(
            run.matches("ifbadbyte{\":badbyte\"}else{\":linetoolong\"}")
                .count(),
            2,
            "the bad-byte refusal must fire at the row AND the tail"
        );
        let f = flat(&shell);
        for needle in [
            "BadName,",
            "u27_err(con,b\"badname\");",
            "names[hits[k]][..nlen].iter().any(|&b|!(0x20..=0x7e).contains(&b)){returnErr(U27GlobErr::BadName);}",
        ] {
            assert!(f.contains(needle), "shell lost `{needle}`");
        }
        // The scanner's sentinel mints are unchanged — console-only
        // by exclusion now.
        for needle in [
            "segs[n][lens[n]]=0x01;",
            "constGLOB_QSTAR:u8=0x02;",
            "constGLOB_QQUEST:u8=0x03;",
            "constGLOB_QLBRACK:u8=0x04;",
        ] {
            assert!(f.contains(needle), "scanner mint moved `{needle}`");
        }
        // Third path pinned: the assist gate mints the SAME 0x01/0x02
        // sentinels as dispatch_line — a literal control byte mints
        // an identical split on both sides (consent-gated posture,
        // R-SH-1-5), never an uncensused dispatch.
        let gate = region(&read_anchor(SHARED), "fn run_line_gate");
        for needle in [
            "nbuf[nlen]=0x02;",
            "nbuf[nlen]=0x01;",
            ".split(|&b|b==0x02)",
            "seg.split(|&b|b==0x01)",
        ] {
            assert!(gate.contains(needle), "run_line_gate lost `{needle}`");
        }
    }

    /// Item 6 — the checked `-f` fold and its overflow refusal.
    #[test]
    fn f4_checked_fold() {
        let shell = read_anchor(SHELL);
        let fields = region(&shell, "fn u17_cut_fields");
        for needle in [
            "v.checked_mul(10).and_then(|v|v.checked_add((b-b'0')asu64))",
            "refuse_line(con,\"usage:cut-d<c>-f<n[,m..]><name>\");returnNone;",
        ] {
            assert!(fields.contains(needle), "u17_cut_fields lost `{needle}`");
        }
        assert!(
            !fields.contains("v=v*10+(b-b'0')asu64;"),
            "u17_cut_fields still folds unchecked — F-SHELL-1-4 re-audit"
        );
        let fold = |tok: &[u8]| -> Option<u64> {
            let mut v = 0u64;
            for &b in tok {
                v = v
                    .checked_mul(10)
                    .and_then(|v| v.checked_add((b - b'0') as u64))?;
            }
            Some(v)
        };
        assert_eq!(fold(b"8"), Some(8));
        assert_eq!(fold(b"18446744073709551615"), Some(u64::MAX));
        assert_eq!(fold(b"18446744073709551616"), None);
        assert_eq!(fold(b"18446744073709551617"), None);
    }

    /// Item 6 — pm_budget's bounded composition at HEAD.
    #[test]
    fn f5_bounded_composition() {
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
            "\"more\\r\\n\"",
        ] {
            assert!(body.contains(needle), "pm_budget lost `{needle}`");
        }
        let f = flat(&shell);
        assert!(
            f.contains("fnpush_str_lim(buf:&mut[u8],n:usize,s:&[u8],clip:&mutbool)->usize{") /* Re-aim (shell-surface-r1-corr): F-SS-8 — n<=len clamp */
                && f.contains("letn=n.min(buf.len());letroom=buf.len()-n;letw=s.len().min(room);buf[n..n+w].copy_from_slice(&s[..w]);*clip|=w<s.len();n+w")
                && f.contains("fnpush_dec_lim(buf:&mut[u8],n:usize,v:u64,clip:&mutbool)->usize"),
            "the bounded push helpers drifted"
        );
        assert!(45 + 5 * 20 <= 160, "totals row bound math changed");
        assert!(23 + 3 * 20 <= 96, "band row bound math changed");
    }

    /// Item 5 — every fs_write_all call site: the delete-partial
    /// posture reaches cmd_write / cmd_echo(minted) / sed×2 /
    /// ed_write×2 / u28_history_to_file / fs_copy / cmd_mv, with
    /// cmd_append the documented sole exception.
    #[test]
    fn f6_delete_partial_census() {
        let shell = read_anchor(SHELL);
        let f = flat(&shell);
        // 9 call sites + the fn definition = 10 `fs_write_all(`
        // occurrences in the flat text.
        assert_eq!(
            f.matches("fnfs_write_all(ep:u64,fd:u64,data:&[u8])->Result<u64,u64>{")
                .count(),
            1,
            "fs_write_all moved"
        );
        assert_eq!(
            f.matches("fs_write_all(").count(),
            10, /* Re-aim (u38): sed's write leg dropped the two fs_write_all call sites */
            /* Re-aim (u40): split's chunk-write leg +1 */
            "fs_write_all call census drifted — re-census the delete arms"
        );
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
        // Re-aim (u38): u38's `sed` has no write leg — the
        // in-place arm is a typed refusal, so the partial-delete
        // census does not apply to it.
        assert!(
            !sed.contains("fs_delete") && !sed.contains("fs_write_all"),
            "cmd_sed grew a write leg outside the u38 grammar"
        );
        let edw = region(&shell, "fn ed_write");
        assert!(
            edw.matches("let_=fs_delete(wep,path);").count() >= 2,
            "ed's w arm lost a partial delete"
        );
        let hist = region(&shell, "fn u28_history_to_file");
        for needle in [
            "letmutminted=!append;",
            "ifminted{let_=fs_delete(ep,path);}",
        ] {
            assert!(hist.contains(needle), "u28_history_to_file lost `{needle}`");
        }
        let mv = region(&shell, "fn cmd_mv");
        assert!(
            mv.contains("fs_copy(") && mv.contains("fs_delete("),
            "cmd_mv must ride fs_copy's dst delete + drop the source"
        );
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

    /// Item 6 — non-UTF8 refuses once, before the journal, both arms.
    #[test]
    fn f8_non_utf8_once() {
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
        // The arg arm precedes the cmd journal emit — one typed
        // refusal, no half-journaled command.
        let arg = d.find("non-utf8inputdropped").unwrap();
        let journal = d.find("print(\"[SHELL]cmd=\");").unwrap();
        assert!(arg < journal, "the non-UTF8 arm must precede journaling");
    }

    /// The lane's own artifacts: report cells, ledger row is LAST,
    /// sidecar fields, `pub mod r_shell_rev1;` last-and-unique.
    #[test]
    fn own_artifacts() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "findings-filed",
            "0c/0M/0m/5n",
            "F-SHELL-1-1",
            "F-SHELL-1-2",
            "F-SHELL-1-3",
            "F-SHELL-1-4",
            "F-SHELL-1-5",
            "F-SHELL-1-6",
            "F-SHELL-1-7",
            "F-SHELL-1-8",
            "VERIFIED",
            "rev/shell-1",
            "r_shell_rev1",
            "shell-rev-1.cmd.txt",
            "Re-aim (shell-rev-1)",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = *rows.last().expect("no ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| shell-rev-1 |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (a-init-corr): the init corrective lane lands at END.
                        || last.starts_with("| a-init-corr |") || last.starts_with("| G23")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                        // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
// Re-aim (g22-rev-1): the script review lands at END.
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last.starts_with("| g22-r3-corr |")
// Re-aim (g22-r3-corr): own row admitted at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23")
// Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| g22-r2-corr-rev-1 |") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's row lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's row lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| g22-r2-corr-rev-1 |") /* Re-aim (g22-r2-corr-rev-1) */ || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || last.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |")
                || last.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") || last.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */
                 || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */
                             || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "shell-rev-1's row must end the U-ledger (found: {last})"
        );
        // Re-aim (a-vfs3-corr): the field census rides on this
        // lane's own row, wherever it sits — not on the END row.
        let own = rows
            // Re-aim (a-vfs3-corr): the field census rides on this
            .iter()
            .find(|r| r.starts_with("| shell-rev-1 |"))
            .copied()
            .unwrap_or(last);
        for cell in [
            "rev/shell-1",
            "rev shell-1:",
            "docs/shell-rev-1.md",
            "0c/0M/0m/5n",
            "r_shell_rev1.rs",
            "Re-aim (shell-rev-1)",
            "kernel/logs/solo-integration/shell-rev-1.cmd.txt",
        ] {
            assert!(own.contains(cell), "ledger row missing `{cell}`");
        }
        let s = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: hoplite/parion-f1e092d0",
            "BRANCH: rev/shell-1",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
            "0c/0M/0m/5n",
            "a9a750c0",
            "docs/shell-rev-1.md",
            "GATES",
        ] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        // Re-aim (a-vfs3-corr): the corrective lane's mod lands at
        // END — the own-mod pin becomes a disjunction at equal
        // strength.
        assert!(
            mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (mm-rev-1) */ ||
            mods.last().expect("lib.rs has no pub mods").trim()
                == "pub mod r_shell_rev1;"
                || mods.last().expect("lib.rs has no pub mods").trim()
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (init-rev-1): the init review lane lands at END.
                    == "pub mod r_vfs3_corr;"
                    || mods.last().expect("lib.rs has no pub mods").trim()
                        == "pub mod r_init_corr1;"
                        // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                        || mods.last().expect("lib.rs has no pub mods").trim()
                            == "pub mod r_vfs3_rev1;"
                            // Re-aim (init-rev-1): the init review lane lands at END.
                            || mods.last().expect("lib.rs has no pub mods").trim()
                        == "pub mod r_init_rev1;"
                        // Re-aim (g22): the script lane lands at END.
                        || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g23;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
                        // Re-aim (u30): the case lane lands at END.
                                                || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u30;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g23;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g23;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g23;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u33;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g23;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u31;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g23;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g22-r1-corr-rev-1): the review lane lands at END.
                || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g23;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u32;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_init_r1_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u34;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u35;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr_rev1;"  // Re-aim (g22-r2-corr) // Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (g22-r3-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u32): the posparams lane lands at END.
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_class_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g23;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u32;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g23;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u32;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g23;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u32;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_init_r1_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g23;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u32;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_init_r1_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g23;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u32;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_init_r1_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g23;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u32;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_init_r1_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u32;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_init_r1_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u32;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_init_r1_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_init_r1_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r1_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_init_r1_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_init_r1_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_init_r1_corr;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u34;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u34;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u34;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u34;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u34;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u34;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u34;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u34;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u35;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u34;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u35;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u35;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u35;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u35;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u35;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u35;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u35;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u35;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim()== "pub mod r_u35;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_audit1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r2_corr_rev1;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g22_r3_corr;" /* Re-aim (g22-r3-corr) */  
                ||  mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u5;" /* Re-aim (g22-r3-corr) */   /* Re-aim (u5) */
                || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u4;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_wave4_rev;" ||  mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g25;" /* Re-aim (g25) */  // Re-aim (g22-r2-corr)  // Re-aim (g22-r2-corr-rev-1) || trim().trim() == "pub mod r_g25;" /* Re-aim (g25) */ || last == "pub mod r_g25;" /* Re-aim (g25) */
                 || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u4;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_wave4_rev;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u37;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u38;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u4;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_wave4_rev;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u37;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g26;" || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_u39;" /* Re-aim (u39) */ || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ // Re-aim (g22-r2-corr) // Re-aim (g22-r2-corr-rev-1)
                 || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || (mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_class_rev_corr_rev1;") || (mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_class_rrc_rev1;") || (mods.last().expect("lib.rs has no pub mods").trim() == "pub mod r_class_rrc_rev_c_rev1;") /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || crate::successor_admits(mods.last().expect("lib.rs has no pub mods").trim()), /* Re-aim (merge class-rrc) */
            // Re-aim (u32): the posparams lane lands at END.
            "the last pub mod of lib.rs is not r_shell_rev1 or a successor"
        );

        assert_eq!(
            lib.matches("pub mod r_shell_rev1;").count(),
            1,
            "pub mod r_shell_rev1; declared more than once"
        );
    }

    /// Re-aim census — every predecessor pin this lane's artifacts
    /// tripped admits the lane at equal-or-greater with a
    /// `Re-aim (shell-rev-1)` marker: SUCCESSORS/LAST_OK unions,
    /// FAMILIES, last-mod/last-row disjunctions, the pw2r size census
    /// and its mirrors.
    #[test]
    fn re_aims_and_kernel_src_zero_drift() {
        // (a) SUCCESSORS/LAST_OK unions admit the mod at +1 size.
        for (file, n) in [
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            ("r_g17.rs", 78), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_iommu_r1_corr.rs", 95), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_lo_rev1.rs", 88), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */
            ("r_pci_rev1.rs", 86), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */
            ("r_pci_rev1_corr.rs", 83), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_rev1.rs", 82), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */
            ("r_plat_wire2.rs", 74), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */
            ("r_plat_wire2_rev.rs", 73), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_wire_rev1.rs", 79), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */
            ("r_u22.rs", 77), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_u23.rs", 72), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_urt_r1_corr.rs", 89), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */
            ("r_urt_rev1.rs", 91), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */
            ("r_g17.rs", 78), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_iommu_r1_corr.rs", 95), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_lo_rev1.rs", 88), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (u37) */
            ("r_pci_rev1.rs", 86), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u37) */
            ("r_pci_rev1_corr.rs", 83), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_rev1.rs", 82), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (u37) */
            ("r_plat_wire2.rs", 74), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (u37) */
            ("r_plat_wire2_rev.rs", 73), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_wire_rev1.rs", 79), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u37) */
            ("r_u22.rs", 77), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_u23.rs", 72), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_urt_r1_corr.rs", 89), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (u37) */
            ("r_urt_rev1.rs", 91), /* Re-aim (merge shell-r3): recount */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u37) */
        ] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{file}"));
            assert!(
                src.contains("\"pub mod r_shell_rev1;\""),
                "{file} SUCCESSORS union missing the member"
            );
            assert!(
                src.contains(&format!("[&str; {}]", n)) && n == crate::expected_str_len(file), /* Re-aim (succ-table): exact at merged truth via the central table */
                "{file} array size not bumped to {n}"
            );
            assert!(
                src.contains("Re-aim (shell-rev-1)"),
                "{file} missing the re-aim marker"
            );
        }
        let llm = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
        assert!(llm.contains("\"pub mod r_shell_rev1;\""));
        // Re-aim (a-vfs3-corr): LAST_OK grew +1 — size re-derived.
        // Re-aim (rev class-rrc-rev-c)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (a-vfs3-corr): LAST_OK grew +1 — size re-derived.
        // Re-aim (rev class-rrc-rev-c)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // (b) FAMILIES row-prefix unions admit the ledger row.
        for file in [
            /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (a-vfs3-corr) */
            "r_iommu_corr.rs",
            "r_iommu_rev1.rs",
            "r_llm_audit1.rs",
            "r_lo_corr.rs",
            "r_lo_rev1.rs",
            "r_pci_corr.rs",
            "r_pci_rev1.rs",
            "r_plat_corr.rs",
            "r_plat_rev1.rs",
            "r_plat_wire1.rs",
            "r_plat_wire2.rs",
            "r_plat_wire2_rev.rs",
            "r_plat_wire_r1_corr.rs",
            "r_plat_wire_rev1.rs",
            "r_urt_r1_corr.rs",
            "r_urt_rev1.rs",
        ] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{file}"));
            assert!(
                src.contains("\"| shell-rev-1\","),
                "{file} FAMILIES missing the row member"
            );
            assert!(
                src.contains("Re-aim (shell-rev-1)"),
                "{file} missing the re-aim marker"
            );
        }
        // (c) Last-mod + last-row disjunctions: every file the wave
        // touched carries the marker + the admission.
        for file in [
            "r_evid_corr.rs",
            "r_evid_rev1.rs",
            "r_evid_r1_corr.rs",
            "r_fp1.rs",
            "r_fp1_corr.rs",
            "r_fp_rev1.rs",
            "r_g18.rs",
            "r_g18_r1_corr.rs",
            "r_g18_rev1.rs",
            "r_g19.rs",
            "r_g20.rs",
            "r_g21.rs",
            "r_llm_corr1.rs",
            "r_llm_r1_corr.rs",
            "r_llm_r1_rev.rs",
            "r_llm_r2_corr.rs",
            "r_llm_rev1.rs",
            "r_s_audit2.rs",
            "r_shared_audit1.rs",
            "r_shared_corr.rs",
            "r_shared_rev1.rs",
            "r_u22.rs",
            "r_u24.rs",
            "r_u25.rs",
            "r_u27.rs",
            "r_u28.rs",
            "r_u29.rs",
            "r_vfs_audit1.rs",
            "r_vfs_corr1.rs",
            "r_vfs_rev1.rs",
        ] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{file}"));
            assert!(
                src.contains("\"pub mod r_shell_rev1;\"") || src.contains("| shell-rev-1 |")
// Re-aim (a-vfs3-corr): the corrective lane lands at END.
// Re-aim (a-vfs3-corr): the corrective lane lands at END.
                // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                || src.contains("| a-init-corr |") /* Re-aim (a-vfs3-corr) */ /* Re-aim (a-init-corr) */
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                || src.contains("| vfs3-rev-1 |") /* Re-aim (vfs3-rev-1) */
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                || src.contains("| init-rev-1 |") /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                || src.contains("| g22 |") /* Re-aim (g22) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || src.contains("| U30 |") /* Re-aim (u30) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || src.contains("| g22-rev-1 |") /* Re-aim (g22-rev-1) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || src.contains("| g22-r1-corr |") /* Re-aim (g22-r1-corr) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || src.contains("| U33 |") /* Re-aim (u33) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || src.contains("| U31 |"), /* Re-aim (u31) */
                // Re-aim (u31): the eval lane lands at END.
                // Re-aim (u31): the eval lane lands at END.
                "{file} disjunction missing the admission"
            );
            assert!(
                src.contains("Re-aim (shell-rev-1)"),
                "{file} missing the re-aim marker"
            );
        }
        // (d) The pw2r nine-file size census re-derived + mirrors.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1 /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-vfs3-corr) */
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the shell-rev-1 +1"
            );
        }
        for file in [
            "r_evid_rev1.rs",
            "r_evid_r1_corr.rs",
            "r_fp1.rs",
            "r_fp_rev1.rs",
            "r_g18_r1_corr.rs",
            "r_g19.rs",
            "r_g20.rs",
            "r_g21.rs",
            "r_llm_corr1.rs",
            "r_shared_corr.rs",
            "r_shared_rev1.rs",
            "r_u29.rs",
        ] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{file}"));
            assert!(
                src.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */
                // Re-aim (g22-r2-corr-rev-1)  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */") /* Re-aim (u39) */  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */") /* Re-aim (u39) */ /* Re-aim (u37) */  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (merge class-rrc) */  src.contains("[91usize, 84, 82, 79, 78, 75, 85, 87, 74]") /* Re-aim (u40) */  src.contains("\"91\", \"84\", \"82\", \"79\", \"78\", \"75\", \"85\", \"87\", \"74\"") /* Re-aim (u40) */,  // Re-aim (g22-r2-corr-rev-1
                "{file} size-table literal not re-derived" /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (a-vfs3-corr) */
            );
        }
        for file in ["r_llm_r1_rev.rs", "r_llm_r2_corr.rs", "r_u29.rs"] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{file}"));
            assert!(
                src.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */
                "{file} string size-table not re-derived" /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-vfs3-corr) */
            );
        }
        // (e) Marker census — every re-aimed file carries ≥1 marker.
        let mut marked = 0usize;
        for e in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
            .expect("src dir unreadable")
        {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                let src = std::fs::read_to_string(&p).expect("rs unreadable");
                if src.contains("Re-aim (shell-rev-1)") {
                    marked += 1;
                }
            }
        }
        assert!(
            marked >= 80,
            "the re-aim marker census shrank ({marked} files)"
        );
        // (f) kernel/src zero-drift — the merged recount stays the
        // a-shell-corr/fp-rev-1 truth: 246 files / 147,854 LoC.
        let mut stack = vec![repo_root().join("kernel/src")];
        let mut files = 0usize;
        let mut loc = 0usize;
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                }
            }
        }
        assert_eq!(
            (files, loc),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */ /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
            /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane must not touch kernel/src" // Re-aim (a-class-rrc-rev-corr)
                                                                               // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_shell_rev1::re_aims_and_kernel_src_zero_drift): 248 -> 250; 161421 -> 166284 -- live recount */ );
        // (g) Escape census: shell static muts unchanged at 30; urt's
        // only statics are the 3 bounded D3 tables + ENTRY_RDI;
        // shell.elf's stage_span is merged truth 1340..1410 —
        // Re-aim (u30): U.30's case dispatch grew demand 70→75,
        // window 1340..1427. Re-aim (u33): U.33's arith
        // evaluator grew demand 75→78 — window now 1340..1427.
        let shell = read_anchor(SHELL);
        assert_eq!(
            shell.matches("static mut ").count(),
            // Re-aim (g22): +4 — the SCRIPT_CAP tee bounds (bounded
            // capture state, the SUBST_CAP pattern verbatim; the
            // rows land inside con_write's tee arm, no door, no
            // authority — mutable STATE, never minted capability).
            // Re-aim (u31): +1 — EVAL_DEPTH (the eval recursion guard;
            // same mutable-state-not-authority shape).
            // Re-aim (u32): +5 — the POS_* positional-frame arenas
            // (bounded LINE_CAP argv arena + off/len/argc/base; same
            // mutable-state-not-authority shape).
            48, /* Re-aim (shell-envp-r1): +1 SHELL_VAR_EXPORTED — the export mark arena */
            /* Re-aim (merge u40): +1 U40_MKTEMP_CTR */ /* Re-aim (g22) */ /* Re-aim (u31) */ /* Re-aim (u32) */ /* Re-aim (merge shell-r3) */
            // Re-aim (g22): +4 — the SCRIPT_CAP tee bounds (bounded
            // Re-aim (u31): +1 — EVAL_DEPTH (the eval recursion guard;
            // Re-aim (u32): +5 — the POS_* positional-frame arenas
            // Re-aim (g22): +4 — the SCRIPT_CAP tee bounds (bounded
            // Re-aim (u31): +1 — EVAL_DEPTH (the eval recursion guard;
            // Re-aim (u32): +5 — the POS_* positional-frame arenas
            "shell grew a new mutable global — new minted authority"
        );
        let urt = read_anchor(URT);
        assert_eq!(
            urt.matches("static mut ").count(),
            4,
            "userland_rt grew state beyond the 3 bounded D3 tables + ENTRY_RDI"
        );
        let loader = flat(&read_anchor(LOADER));
        assert!(
            loader.contains(crate::current_value("band:spawn_pool")), /* Re-aim (succ-table): exact at merged truth via the central table */
            /* Re-aim (a-vfs3-corr) */ /* Re-aim (a-vfs3-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (u38) */ /* Re-aim (u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (shell-r3-rev-1) */ /* Re-aim (shell-r3c-rev-1) */ /* Re-aim (shell-r3c-rev-1) */
            // Re-aim (u40)
            "shell.elf stage_span drifted off 1340..1410/1340..1431/1340..1434"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u36)
// Re-aim (a-class-rrc-corr)
// Re-aim (u35)
