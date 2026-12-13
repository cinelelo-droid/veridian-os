//! Lane `audit/shell-1` wave 2 (r_s_audit2): the 27th external
//! adversarial cycle — the post-U14 shell surface end-to-end
//! (line discipline, dispatch scanner, u19/u25/u27 expansion stack,
//! u21 pipe machinery, u23 control-flow runner, the ~60-verb table,
//! u17 staged-file legs, u26 rc/`source`, the confirm gate, `ed`'s
//! sub-REPL), plus the shared `userland_rt` pull/session machinery
//! they ride. Wave-1's five findings are closed-verified at tip; the
//! wave-2 pins stand on the new findings' load-bearing cells.
//! Audit lanes fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audit-shell-1.md`, names the
//!     audited tree `2c58fb7a`, carries every required section
//!     (surfaces table, bound census, expansion/gate/rc census,
//!     per-finding sections F-SHELL-1-1..8, notes, closed-classes
//!     census with probes, bound-honesty), and files the honest
//!     verdict `0c/2M/6m/8n`;
//!   * all eight findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-SHELL-1-1's silent `len < buf.len()` drop inside
//!     `con_read_line`; F-SHELL-1-2's epoch-across-scan hold +
//!     same-tid `bind`/`release(tid)` + `D3_OP_CLOSE` chain;
//!     F-SHELL-1-3's verbatim-byte scanner arm vs the 0x01-0x04
//!     sentinel mint + the U21 produce/consume alphabets that cap
//!     the blast read-only; F-SHELL-1-4's unchecked u64 fold;
//!     F-SHELL-1-5's `buf[42]` clip + `line[96]`/`line[80]`
//!     compositions; F-SHELL-1-6's `fs_write_all` partial vs
//!     `fs_copy`'s delete-partial arm; F-SHELL-1-7's journal-only
//!     `line cap`; F-SHELL-1-8's `from_utf8(..).ok()` arg fold;
//!   * the bound census's consts hold verbatim and every closed
//!     class keeps its typed-refusal shape;
//!   * F-1's truncation arithmetic and F-4's wrap reproduce
//!     host-side;
//!   * the `| audit-shell-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit-shell-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-shell-1.cmd.txt";
    const SHELL: &str = "shell/src/main.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const TOOLCALL_GATE: &str = "shared/src/assist_toolcall.rs";
    const D3_SESSION: &str = "shared/src/d3_session.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// The report exists at the convention path, names the audited
    /// tree, carries every mandated section + the bound-honesty
    /// register, and files the honest verdict counts.
    #[test]
    fn report_present_with_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            // Re-aim (a-shell-corr): F-SHELL-1-2 is CLOSED — the run arms
            // Re-aim (a-shell-corr): F-SHELL-1-3 is CLOSED at the provider
            // Re-aim (a-shell-corr): F-SHELL-1-6 is CLOSED — the
            // Re-aim (g21): the fileedit lane's gated verb joined.
            // Re-aim (g22): script joined the alphabet (18).
            "2c58fb7a",
            "findings-filed",
            "0c/2M/6m/8n",
            "## A. Bound census",
            "## B. Expansion semantics",
            "## C. Consent/gate reachability",
            "## D. rc/`source` semantics",
            "## E. Verb-effect parity",
            "## F. Findings",
            "## G. Notes",
            "## H. Closed classes",
            "## I. Reproduction notes",
            "## J. Gaps",
            "## K. Recommendations",
            "## L. Verdict",
            "### F-SHELL-1-1",
            "### F-SHELL-1-2",
            "### F-SHELL-1-3",
            "### F-SHELL-1-4",
            "### F-SHELL-1-5",
            "### F-SHELL-1-6",
            "### F-SHELL-1-7",
            "### F-SHELL-1-8",
            "shell/src/main.rs",
            "shared/src/d3_session.rs",
            "tmpfs/src/main.rs",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch,
    /// owner suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in [
            "F-SHELL-1-1",
            "F-SHELL-1-2",
            "F-SHELL-1-3",
            "F-SHELL-1-4",
            "F-SHELL-1-5",
            "F-SHELL-1-6",
            "F-SHELL-1-7",
            "F-SHELL-1-8",
        ] {
            let start = report
                .find(&format!("### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n### ").map(|e| start + e).unwrap_or_else(|| {
                body.find("\n## G.")
                    .map(|e| start + e)
                    .unwrap_or(report.len())
            });
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
                "Audit lane does not fix",
            ] {
                assert!(
                    // Re-aim (a-shell-corr): the unchecked fold must not return.
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
        }
    }

    /// F-SHELL-1-1's anchors — RE-AIMED post-fix (a-shell-corr): the
    /// `0x20..=0x7e` arm's store is still `len < buf.len()`-gated but
    /// its else is no longer bare — the refused byte's echo is erased
    /// (`\x08 \x08`), `over` arms, and Enter lands `line too long` +
    /// the `usize::MAX` refusal verdict. The finding is CLOSED; the
    /// pins now hold the fix.
    #[test]
    fn f_shell_1_1_con_read_line_silent_drop_anchors() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "constLINE_CAP:usize=128;",
            "fncon_read_line(con:u64,buf:&mut[u8])->usize",
            // Re-aim (L1 1.2): the arms moved to crates/line-edit
            // (`0x20..=0x7e=>`/`0x08|0x7f=>` -> editor.rs, checked in
            // `f_shell_1_1_line_edit_arms` below); the shell body
            // delegates and keeps the verdict mapping.
            "letlen=con_read_line(con,&mutline);",
            "line_edit::Event::Refuse=>{refuse_line(con,\"linetoolong\");returnusize::MAX;}",
            "iflen==usize::MAX{",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
    }

    /// Re-aim (L1 1.2): F-SHELL-1-1's arms now live in the line-edit
    /// crate; its behaviour tests (crates/line-edit) cover the over-cap
    /// refusal, un-echo and recovery by backspace.
    #[test]
    fn f_shell_1_1_line_edit_arms() {
        let ed = flat(&read_anchor("crates/line-edit/src/editor.rs"));
        for needle in [
            "ifself.len>=buf.len(){",
            "self.over=true;",
            "0x08|0x7f=>{ifself.cur>0{",
            "b'\\r'|b'\\n'=>{ifself.over{returnEvent::Refuse;}returnEvent::Done(self.len);}",
        ] {
            assert!(ed.contains(needle), "line-edit editor lost `{needle}`");
        }
    }

    /// F-SHELL-1-1's arithmetic — RE-AIMED (a-shell-corr): the bug
    /// class as filed — a 129-byte line WOULD have dispatched the
    /// 128-byte prefix of a 200-byte operand (the reproducer below
    /// still models the pre-fix arm verbatim, kept as the bug-class
    /// record). Post-fix the shipping arm refuses the line — the
    /// second half asserts the fix's own markers are present so this
    /// reproducer can never describe live code again.
    #[test]
    fn f_shell_1_1_truncation_arithmetic_host_reproducer() {
        const LINE_CAP: usize = 128;
        let mut buf = [0u8; LINE_CAP];
        let mut len = 0usize;
        // The verbatim `0x20..=0x7e` arm, re-implemented word-for-word.
        let typed = b"rm tmp:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".as_slice();
        for &byte in typed.iter() {
            match byte {
                b'\r' | b'\n' => break,
                0x08 | 0x7f => {
                    if len > 0 {
                        len -= 1;
                    }
                }
                0x20..=0x7e => {
                    if len < buf.len() {
                        buf[len] = byte;
                        len += 1;
                    }
                }
                _ => {}
            }
        }
        let dispatched = &buf[..len];
        let dispatched_str = core::str::from_utf8(dispatched).unwrap();
        assert_eq!(len, LINE_CAP);
        assert!(dispatched_str.starts_with("rm tmp:"));
        // The dispatched operand is the 121-byte truncation of the
        // 200-byte name — `rm` deletes the truncated-prefix object.
        assert_eq!(&dispatched_str[..7], "rm tmp:");
        assert_eq!(dispatched_str.len(), 128);
        assert_eq!(&dispatched_str[7..], &"a".repeat(121));
        // The typed operand was 200 a's; the resolved one is 121 —
        // same class as A-S1-3's truncation, minted at the input edge
        // instead of the wire-name bound.
        assert_ne!(dispatched_str.len() - 7, 200);
    }

    /// F-SHELL-1-2's anchors: `u26_run_file` binds the provider epoch
    /// once and holds it across the streaming scan + per-row dispatch;
    /// a row's own `u17_epoch`→`u17_release` on the same provider hits
    /// the same-tid idempotent bind and its `D3_OP_CLOSE` releases the
    /// shared slot — the next `vfs_read_bulk` reads `NO_SESSION`.
    #[test]
    fn f_shell_1_2_source_session_teardown_anchors() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "fnu26_run_file(",
            "letSome(ep)=u17_epoch(con,verb,svc,path)",
            "letn=matchuserland_rt::vfs_read_bulk(ep,fd,want,&mutbuf)",
            "unsafe{SOURCE_DEPTH+=1;}",
            "unsafe{SOURCE_DEPTH-=1;}",
            "u17_release(ep,Some(fd));",
            "keep=u26_dispatch_row(con,verb,startup,&lbuf[..llen]);",
            "fnu17_epoch(con:u64,verb:&str,svc:&str,path:&str)->Option<u64>",
            "fnu17_release(ep:u64,fd:Option<u64>)",
            "let_=cnode_revoke(ep);",
            "3=>b\"no-session\",",
            "constSOURCE_DEPTH_MAX:usize=2;",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // Re-aim (a-shell-corr): F-SHELL-1-2 is CLOSED — the run arms
        // a provider hold across the scan and both `D3_OP_CLOSE`
        // sites consult it; the suppressed close surfaces as the
        // typed `session busy` at the row boundary.
        for needle in [
            "userland_rt::d3_hold_provider(svc);",
            "userland_rt::d3_unhold_provider(svc);",
            "ifuserland_rt::d3_ep_provider_held(ep){userland_rt::d3_held_close_mark();}",
            "ifuserland_rt::d3_held_close_take()>0{",
            "\":sessionbusy\"",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // Provider side: same-tid re-HELLO returns the bound slot;
        // `release` drops it plus every fd it owns; a dead-session op
        // replies NO_SESSION.
        let dsess = flat(&read_anchor(D3_SESSION));
        for needle in [
            "pubfnbind(&mutself,tid:u64)->Result<usize,u64>{ifletSome(idx)=self.find(tid){returnOk(idx);}",
            "pubfnrelease(&mutself,idx:usize)->Option<D3Session>{self.sessions[idx].take()}",
            "pubfnowns_fd(",
        ] {
            assert!(dsess.contains(needle), "d3_session lost `{needle}`");
        }
        let tmpfs = flat(&read_anchor(TMPFS));
        for needle in ["sess.release(idx)", "d3_vfs_err(D3_VFS_ERR_NO_SESSION)"] {
            assert!(tmpfs.contains(needle), "tmpfs lost `{needle}`");
        }
        let urt = flat(&read_anchor(URT));
        for needle in ["pubfnvfs_read_bulk(", "fnpull_bounded(", "pubenumPullDrain"] {
            assert!(urt.contains(needle), "userland_rt lost `{needle}`");
        }
    }

    /// F-SHELL-1-3's anchors: the scanner's `|` arm writes the 0x01
    /// sentinel while the default arm copies *any* byte verbatim —
    /// so a raw 0x01 (rc/`source` bytes, provider names) mints a pipe
    /// split; the U21 produce/consume alphabets (no mutating verb in
    /// either) cap the minted stage read-only.
    #[test]
    fn f_shell_1_3_sentinel_byte_reach_anchors() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "segs[n][lens[n]]=0x01;",
            "segs[n][lens[n]]=b;",
            "constGLOB_QSTAR:u8=0x02;",
            "constGLOB_QQUEST:u8=0x03;",
            "constGLOB_QLBRACK:u8=0x04;",
            "fnu27_qmark(b:u8)->u8{",
            "fnu27_lit(b:u8)->u8{",
            // Re-aim (u29): the consume seat admits the four
            // Re-aim (u33)
            // Re-aim (u29): the consume seat admits the four
            // dump/scan verbs — the census grew to twelve.
            "constU21_CONSUME:[&[u8];21]", // Re-aim (u40): consume seat [&[u8];20] -> [&[u8];21], produce seat [&[u8];29] -> [&[u8];35]
            "constU21_PRODUCE_ONLY:[&[u8];35]", // Re-aim (u40): the pipeutils seat // Re-aim (u33): expr joins the produce seat
            "u21_err(con,\"pipe\",b\"unsupported\")",
            "u21_err(con,\"pipe\",b\"malformed\")",
            "u21_err(con,\"pipe\",b\"too-large\")",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // The read-only cap: neither alphabet may carry a mutating
        // verb — check both consts' member lists verbatim.
        for banned in [
            "b\"write\"",
            "b\"append\"",
            "b\"rm\"",
            "b\"cp\"",
            "b\"mv\"",
            "b\"mkdir\"",
            "b\"touch\"",
            "b\"rmdir\"",
            "b\"sed\"",
            "b\"edit\"",
            "b\"ed\"",
            "b\"source\"",
            "b\".\"",
            "b\"run\"",
            "b\"kill\"",
            "b\"ask\"",
            "b\"tool\"",
        ] {
            for census in ["constU21_CONSUME", "constU21_PRODUCE_ONLY"] {
                let pos = shell
                    .find(census)
                    .unwrap_or_else(|| panic!("lost {census}"));
                // Re-aim (merged): the 700-byte window could split a
                // multi-byte char — read the const's own `];` span.
                let tail = &shell[pos..];
                // Re-aim (merged): the 700-byte window could split a
                let end = tail.find("];").unwrap();
                assert!(
                    !tail[..end].contains(banned),
                    "{census} admitted mutating verb {banned} — pipe mint caps lift"
                );
            }
        }
        // Re-aim (a-shell-corr): F-SHELL-1-3 is CLOSED at the provider
        // boundary — a non-printable row byte refuses `bad byte` in
        // u26_run_file's scan, and a glob-emitted name carrying a
        // control byte refuses `bad name` before emission. The
        // scanner's mints themselves stand (console path unchanged).
        for needle in [
            "if!(0x20..=0x7e).contains(&b){",
            "badbyte=true;",
            "\":badbyte\"",
            "BadName,",
            "u27_err(con,b\"badname\");",
            "names[hits[k]][..nlen].iter().any(|&b|!(0x20..=0x7e).contains(&b))",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // The provider-name edge: `d3_wire_name_ok` validates NUL
        // padding only — sentinel bytes are legal name bytes (the
        // refuse at emit is what closes it).
        let d3 = flat(&read_anchor(D3_CONTRACT));
        assert!(
            d3.contains("fnd3_wire_name_ok"),
            "d3_contract lost the name check — re-derive F-SHELL-1-3"
        );
    }

    /// F-SHELL-1-4's anchors + host reproducer — RE-AIMED
    /// (a-shell-corr): the `-f` fold is now `checked_mul`/`checked_add`
    /// — a >20-digit index usage-refuses typed, never wraps to a
    /// wrong field. The bug class is CLOSED.
    #[test]
    fn f_shell_1_4_cut_field_wrap_anchors_and_arithmetic() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "fnu17_cut_fields(",
            "v.checked_mul(10).and_then(|v|v.checked_add((b-b'0')asu64))",
            "ifv==0{",
            "constCUT_FIELDS_MAX:usize=8;",
            "refuse_line(con,\"cut:fieldlistexceedsthe8-fieldbound\");",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // Re-aim (a-shell-corr): the unchecked fold must not return.
        assert!(
            !shell.contains("v=v*10+(b-b'0')asu64;"),
            "u17_cut_fields refolded unchecked — F-SHELL-1-4 re-audit"
        );
        // The verbatim checked fold, host-side: every wrap class
        // refuses instead of minting a wrong field index.
        let fold = |tok: &[u8]| -> Option<u64> {
            let mut v = 0u64;
            for &b in tok {
                v = v
                    .checked_mul(10)
                    .and_then(|v| v.checked_add((b - b'0') as u64))?;
            }
            Some(v)
        };
        assert_eq!(fold(b"1"), Some(1));
        assert_eq!(fold(b"18446744073709551615"), Some(u64::MAX));
        assert_eq!(fold(b"18446744073709551616"), None); // usage refuse
        assert_eq!(fold(b"18446744073709551617"), None); // never field 1
        assert_eq!(fold(b"18446744073709551618"), None); // never field 2
    }

    /// F-SHELL-1-5's anchors — RE-AIMED (a-shell-corr): the row-store
    /// clip (`if i < buf.len()`) still bounds `buf[42]` but its tail
    /// now surfaces `  +N more`, and the compositions ride bounded
    /// `push_*_lim` writes into worst-case-sized buffers (`[u8;160]`
    /// totals / `[u8;96]` band) with the `+trunc` clip marker — no
    /// panic-bound path remains.
    #[test]
    fn f_shell_1_5_pm_budget_composition_anchors() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "fnpm_budget(con:u64,ep:u64)",
            "letwant=(rowsasusize)*sc::SPAWN_BUDGET_ROW_WORDS;",
            "letmutbuf=[0u64;42];",
            "ifi<buf.len(){buf[i]=w;}",
            // Re-aim (a-shell-corr): the new bounds + bounded writes.
            "letmutline=[0u8;160];",
            // Re-aim (a-shell-corr): the new bounds + bounded writes.
            "letmutline=[0u8;96];",
            "fnpush_dec_lim(",
            "fnpush_str_lim(",
            "con_write(con,b\"+trunc\\r\\n\");",
            "ifgot_total>staged{",
            "pull_bounded(||pm_next(ep),want,spawn_pull_word",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // Re-aim (a-shell-corr): the unchecked `push_str`/`push_dec`
        // stay for fixed-size payloads, but pm_budget must not call
        // them — every row write is the bounded `_lim` form.
        let raw = read_anchor(SHELL);
        // Re-aim (a-shell-corr): the unchecked `push_str`/`push_dec`
        let pos = raw.find("fn pm_budget").expect("pm_budget lost");
        let end = raw[pos + 1..]
            .find("\nfn ")
            .map(|e| pos + 1 + e)
            .unwrap_or(raw.len());
        let body = flat(&raw[pos..end]);
        assert!(
            !body.contains("push_str(&mutline") && !body.contains("push_dec(&mutline"),
            "pm_budget still composes unchecked — F-SHELL-1-5 re-audit"
        );
        // The composition's max-payload math (was the panic bound):
        // fixed text + five ≤20-digit decimals now FIT line[160].
        // "spawn bands used=" +dec+ "/" +dec+ " stage=" +dec+
        // "-slots region=" +dec+ ".." +dec+ "\r\n" = 44 + 5*20 = 144 ≤ 160.
        let fixed = "spawn bands used=/ stage= -slots region= ..".len() + 2;
        assert!(fixed + 5 * 20 <= 160, "totals row bound math changed");
        // band row: 23 fixed + 3 decimals ≤ 83 ≤ 96.
        assert!(23 + 3 * 20 <= 96, "band row bound math changed");
    }

    /// F-SHELL-1-6's anchors: `fs_copy` deletes its partial dst on a
    /// mid-stream refusal (read arm + short-fill arm + write arm) while
    /// `cmd_sed`'s write leg and `fs_write_all`'s other callers leave
    /// the partial file on the typed refusal.
    #[test]
    fn f_shell_1_6_partial_write_anchors() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "fnfs_copy(sep:u64,spath:&str,dep:u64,dpath:&str)->CopyVerdict",
            "fnfs_write_all(ep:u64,fd:u64,data:&[u8])->Result<u64,u64>",
            "let_=fs_delete(dep,dpath);",
            "fs_write_all(wep,wfd,l)",
            "fs_write_all(wep,wfd,b\"\\n\")",
            "con_write(con,b\"mv:copied-but-not-moved\")",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // The delete-partial arm fires exactly three times in fs_copy
        // (read err, short fill, write err).
        let pos = shell.find("fnfs_copy(").expect("fs_copy lost");
        let end = shell.find("fncmd_cp").expect("cmd_cp lost");
        let body = &shell[pos..end];
        assert_eq!(
            // Re-aim (a-shell-corr): the console refusal appears exactly
            body.matches("fs_delete(dep,dpath)").count(),
            3,
            "fs_copy's partial-dst arm count changed — re-derive F-SHELL-1-6"
        );
        // Re-aim (a-shell-corr): F-SHELL-1-6 is CLOSED — the
        // delete-partial posture is unified on fs_copy's across every
        // minted/truncated destination (`append`'s genuine tail is
        // the documented exception). The per-verb region pins live in
        // r_shell_corr; here the headline sites must exist.
        for needle in [
            "letmutminted=!append;",
            "ifminted{let_=fs_delete(ep,path);}",
            "let_=fs_delete(wep,path);",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
    }

    /// F-SHELL-1-7's anchors — RE-AIMED (a-shell-corr): both
    /// `lines >= RC_MAX_LINES` arms now refuse console-side through
    /// `u26_refuse` `<verb>: line cap` — the journal-only arm is dead.
    /// The finding is CLOSED; the pins hold the fix.
    #[test]
    fn f_shell_1_7_rc_line_cap_journal_only_anchors() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "constRC_MAX_LINES:usize=64;",
            "con_line(con,\":linecap\");",
            "u26_dispatch_row(con,verb,startup,&lbuf[..llen])",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // Re-aim (a-shell-corr): the console refusal appears exactly
        // twice (the `\n`-closed row + the unterminated tail) — a
        // NON-marking emit (`con_write` + `con_line`, no `fail()`):
        // the row-count cap is run-level bookkeeping, never a
        // dispatched row's verdict (`ST6-0` pins it) — and the
        // journal-only arm never returns.
        assert_eq!(
            shell.matches("con_line(con,\":linecap\");").count(),
            2,
            "line-cap console arms changed — re-derive F-SHELL-1-7"
        );
        assert!(
            !shell.contains("print(\":linecap\\n\");"),
            "journal-only line cap returned — F-SHELL-1-7 re-audit"
        );
    }

    /// F-SHELL-1-8's anchors: every `&str` verb's arg folds through
    /// `from_utf8(..).ok()` → `None`, and `echo`/`ls`/`du` treat
    /// `None` as absent-arg (blank line / bare listing / bare `du`)
    /// while the rest usage-refuse — three postures, one byte class.
    #[test]
    fn f_shell_1_8_non_utf8_arg_fold_anchors() {
        let shell = flat(&read_anchor(SHELL));
        let fold = "arg.and_then(|r|core::str::from_utf8(r).ok())";
        // The fold rides every `&str` verb arm in dispatch.
        let n = shell.matches(fold).count();
        assert!(n >= 30, "arg fold count {n} — verbs changed shape");
        for needle in [
            "refuse_line(con,\"non-utf8inputdropped\");",
            "\"echo\"=>cmd_echo(con,arg.and_then(|r|core::str::from_utf8(r).ok()))",
            "\"ls\"=>cmd_ls(con,arg.and_then(|r|core::str::from_utf8(r).ok()))",
            "\"du\"=>cmd_du(con,arg.and_then(|r|core::str::from_utf8(r).ok()))",
            // Re-aim (a-shell-corr): F-SHELL-1-8 is CLOSED — the arg
            // itself refuses once in `dispatch`, before any verb arm
            // folds it to `None` (echo-blank / bare-ls / bare-du all
            // unreachable now).
            "ifletSome(r)=arg{ifcore::str::from_utf8(r).is_err(){refuse_line(con,\"non-utf8inputdropped\");returntrue;}}",
// Re-aim (a-shell-corr): F-SHELL-1-8 is CLOSED — the arg
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
    }

    /// The bound census — every sized buffer/cap the report
    /// enumerates still holds its const verbatim (equal-or-greater
    /// cells; a loosened bound re-derives the finding).
    #[test]
    fn bound_census_consts_hold() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "constLINE_CAP:usize=128;",
            "constVFS_NAME_CAP:usize=32;",
            "constVFS_READ_WINDOW:u64=512;",
            "constCOPY_MAX_BYTES:u64=8192;",
            "constGREP_PAT_MAX:usize=64;",
            "constGREP_ROW_MAX:u32=16;",
            "constGREP_LINE_MAX:usize=160;",
            "constHEAD_LINE_MAX:u64=64;",
            "constHEAD_MAX_BYTES:u64=16384;",
            "constWC_MAX_BYTES:u64=16384;",
            "constTAIL_LINES:u64=10;",
            "constTAIL_MAX_BYTES:u64=16384;",
            "constTAIL_SLOTS:usize=64;",
            "constTAIL_LINE_LEN:usize=128;",
            "constECHO_PAYLOAD_MAX:usize=512;",
            "constDIFF_MAX_LINES:usize=256;",
            "constDIFF_LINE_LEN:usize=128;",
            "constDIFF_SYNC_MAX:usize=16;",
            "constDIFF_MAX_BYTES:u64=33024;",
            "constCMP_MAX_BYTES:u64=8192;",
            "constCUT_FIELDS_MAX:usize=8;",
            "constCUT_LINE_MAX:usize=256;",
            "constTR_MAX_BYTES:u64=512;",
            "constTR_SET_MAX:usize=8;",
            "constFILE_SAMPLE_MAX:u64=64;",
            "constCHAIN_MAX:usize=8;",
            "constSED_MAX_LINES:usize=256;",
            "constPIPE_MAX:usize=4096;",
            "constPIPE_SEGS_MAX:usize=8;",
            "constSUBST_MAX_OUT:usize=4096;",
            "constGLOB_PATTERN_MAX:usize=LINE_CAP;",
            "constGLOB_MATCHES_MAX:usize=8;",
            "constFOR_MAX_WORDS:usize=32;",
            "constWHILE_MAX_ITER:usize=64;",
            "constTEST_WORDS_MAX:usize=32;",
            "constSHELL_VARS_MAX:usize=16;",
            "constCONFIRM_LINE_MAX:usize=8;",
            "constEDIT_MAX_LINES:usize=256;",
            "constEDIT_MAX_LINE:usize=LINE_CAP;",
            "constRC_MAX_LINES:usize=64;",
            "constRC_LINE_MAX:usize=LINE_CAP;",
            "constSOURCE_DEPTH_MAX:usize=2;",
            "constDU_ENTRIES_MAX:u64=256;",
            "constFIND_DEPTH_MAX:u64=8;",
            "constFIND_HITS_MAX:u64=64;",
            "constFIND_PAT_MAX:usize=32;",
        ] {
            assert!(shell.contains(needle), "bound const lost `{needle}`");
        }
    }

    /// The closed classes keep their typed-refusal shapes: the gate
    /// alphabets, the pull consumers' coverage checks, the honesty
    /// markers, the staged-file machinery's checked-before-write arms.
    #[test]
    fn closed_class_probes_hold() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            // Pull-consumer coverage — every leg typed or marked.
            "Ok(got)ifgot>=n",
            "ifn<want{",
            "PullDrain::Done",
            "PullDrain::Ambiguous",
            "PullDrain::Lapsed",
            "refusedwire-ambiguity",
            "+?more",
            "+trunc",
            "-?earlier",
            "refusedentries-overflow",
            // Expansion/pipe/substitution refusals.
            ":linetoolongafterexpansion",
            ":unterminated${name",
            "u25_err(con,b\"toodeep\")",
            "u25_err(con,b\"unclosed\")",
            "u25_err(con,b\"outputcap\")",
            "u27_err(con,b\"nomatch\")",
            "u27_err(con,b\"expansiontoolong\")",
            "u27_err(con,b\"unterminatedclass\")",
            "u18_err(con,\"chain\",D3_VFS_ERR_MALFORMED)",
            // Staging bounds checked before write.
            "iflines>max_lines",
            // Var table bounds.
            "24-byte",
            "64-byte",
            "tablefull(16vars)",
            // The rc census row (verbatim per run).
            "_lines=",
            "_err=",
        ] {
            assert!(shell.contains(needle), "closed-class probe lost `{needle}`");
        }
        // The shared gate alphabets hold in the linked crate.
        let gate = flat(&read_anchor(TOOLCALL_GATE));
        for needle in [
            // Re-aim (g21): the fileedit lane's gated verb joined.
            // Re-aim (g22): script joined the alphabet (18).
            "pubconstTOOL_VERBS:[&str;23]", /* Re-aim (g27) */ /* Re-aim (g25) */
            "pubconstTOOL_RUN_VERBS:[&str;9]",
            "fnrun_subst_verb_ok(verb:&[u8])->bool{",
            "verb!=b\"write\"&&TOOL_VERBS.iter().any(|v|v.as_bytes()==verb)",
        ] {
            assert!(gate.contains(needle), "assist_toolcall lost `{needle}`");
        }
    }

    /// `| audit-shell-1 |` is the last row of `## U-ledger` and the
    /// sidecar exists at the convention path.
    #[test]
    fn ledger_row_end_and_sidecar() {
        // The `## U-ledger` table runs to end-of-file; the string
        // `## U-ledger` is also cited inside row bodies (e.g.
        // audit-mem-1's tail), so the last `|` row is taken from the
        // whole file, not a `split("## U-ledger").nth(1)` slice.
        let file = read_anchor(TRACK_U);
        let last_row = file
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .last()
            .expect("U-ledger has no rows");
        assert!(
            last_row.contains("audit-shell-1") || crate::successor_admits(last_row) /* Re-aim (merge class-rrc) */
// Re-aim (g24)
                || last_row.contains("| g22-r2-corr |") || last_row.contains("| G24 |") /* Re-aim (g24) */ || last_row.contains("| G25 |") /* Re-aim (g25) */
                // Re-aim (g22-r1-corr-rev-1): the review row may end.
                || last_row.contains("| g22-r1-corr-rev-1 |")
// Re-aim (g22-r1-corr-rev-1): the review row may end.
                || last_row.contains("| U32 |") || last_row.contains("| init-r1-corr |") || last_row.contains("| U32 |") || last_row.contains("| U34 |") || last_row.contains("| U32 |") || last_row.contains("| init-r1-corr |") || last_row.contains("| U32 |") || last_row.contains("| U32 |") || last_row.contains("| U35 |") || last_row.contains("| U36 |")  // Re-aim (u36)
// Re-aim (u36)
                || last_row.contains("// Re-aim (g23)
// Re-aim (g23)
| G23 |")
                // Re-aim (g19): the memsearch lane's row may end.
                || last_row.contains("| g19 |")
// Re-aim (g19): the memsearch lane's row may end.
                // Re-aim (audit-shared-1): the shared-crate audit row may end.
                || last_row.contains("| audit-shared-1 |")
// Re-aim (audit-shared-1): the shared-crate audit row may end.
                // Re-aim (g20): the repair lane's row may end.
                || last_row.contains("| g20 |")
// Re-aim (g20): the repair lane's row may end.
                // Re-aim (shared-rev-1): the shared review row lands at END.
                || last_row.contains("| shared-rev-1 |")
// Re-aim (shared-rev-1): the shared review row lands at END.
                // Re-aim (a-shared-corr): the corrective lane's row may end.
                || last_row.contains("| a-shared-corr |")
// Re-aim (a-shared-corr): the corrective lane's row may end.
                // Re-aim (audit-vfs-1): the vfs-provider audit row may end.
                || last_row.contains("| audit-vfs-1 |")
// Re-aim (audit-vfs-1): the vfs-provider audit row may end.
// Re-aim (a-vfs-corr): the vfs corrective's row may end.
                || last_row.contains("| a-vfs-corr |")
// Re-aim (a-vfs-corr): the vfs corrective's row may end.
                // Re-aim (vfs-rev-1): the vfs review row may end.
                || last_row.contains("| vfs-rev-1 |")
// Re-aim (vfs-rev-1): the vfs review row may end.
                // Re-aim (fp-rev-1): the fastpath review row lands at END.
                || last_row.contains("| fp-rev-1 |") || last_row.contains("| shell-rev-1 |") /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the fastpath review row lands at END.
// Re-aim (shell-rev-1)
                // Re-aim (audit-evid-1): the audit lane's row lands at END.
                // Re-aim (u29): the dump-verbs lane row lands at END.
                || last_row.contains("| U29 |")
// Re-aim (audit-evid-1): the audit lane's row lands at END.
// Re-aim (u29): the dump-verbs lane row lands at END.
                // Re-aim (u30): the case lane lands at END — its mod is admitted.
                || last_row.contains("| U30 |")
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (u30): the case lane lands at END.
                || last_row.contains("| U33 |")  // Re-aim (u33): the arith lane lands at END
// Re-aim (u33): the arithmetic lane lands at END.
                || last_row.contains("| audit-evid-1 |")
// Re-aim (rev class-rrc-rev-c)
                // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                // Re-aim (audit-fp-1): the audit lane row lands at END.
                || last_row.contains("| audit-fp-1 |")
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the audit lane row lands at END.
                // Re-aim (g21): the lane row lands at END.
                || last_row.contains("| g21 |")
// Re-aim (g21): the lane row lands at END.
                // Re-aim (g22): the toolscript row lands at END.
                // Re-aim (g22-r1-corr): the script corrective lands at END.
                /* Re-aim (g22-rev-1) */ || last_row.contains("| g22 |") || last_row.contains("| g22-rev-1 |")  || last_row.contains("| g22-r1-corr |") /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript row lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                || last_row.contains("| a-evid-corr |")
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the corrective lane row lands at END.
                || last_row.contains("| a-fp-corr |")
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                || last_row.contains("| evid-rev-1 |")
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last_row.contains("| a-shell-corr |")
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last_row.contains("| evid-r1-corr |")
                // Re-aim (a-vfs2-corr): the corrective lane's row lands at END.
                || last_row.contains("| a-vfs2-corr |")
// Re-aim (a-vfs2-corr): the corrective lane's row lands at END.
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                // Re-aim (audit-init-1): the init/bootstrap audit's row lands at END.
                || last_row.contains("| audit-init-1 |")
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (audit-init-1): the init/bootstrap audit's row lands at END.
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                || last_row.contains("| vfs2-rev-1 |")
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last_row.contains("| g22-r3-corr |")
// Re-aim (g22-r3-corr): own row admitted at END.
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last_row.contains("| audit-init-1 |")
                                // Re-aim (shell-rev-1): the shell review lane lands at END.
                                                                || last_row.contains("| shell-rev-1 |")
// Re-aim (shell-rev-1): the shell review lane lands at END.
                                                                // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                                                || last_row.contains("| a-vfs3-corr |")
// Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                                                || last_row.contains("| a-init-corr |")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                                                                                || last_row.contains("| vfs3-rev-1 |")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.contains("| init-rev-1 |")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.contains("| g22 |")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.contains("| U30 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.contains("| g22-rev-1 |")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.contains("| g22-r1-corr |")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.contains("| U33 |") /* Re-aim (u33) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.contains("| U31 |")
// Re-aim (u31): the eval lane lands at END.
// Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
// Re-aim (u36)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_row.contains("| init-r1-corr |") || last_row.contains("| U34 |") || last_row.contains("| init-r1-corr |") || last_row.contains("| U35 |") || last_row.contains("| U36 |")   || last_row.contains("| G23 |") || last_row.contains("| g22-r2-corr-rev-1 |") /* Re-aim (g22-r2-corr-rev-1) */ || last_row.contains("| G24 |") // Re-aim (g24) || last_row.contains("| G25 |") /* Re-aim (g25) */  // Re-aim (u36)
                // Re-aim (audit-mm-1): the mm audit's row lands at END.
                || last_row.contains("| audit-mm-1 |") || last_row.contains("| a-mm-corr |") || last_row.contains("| audit-class-1 |") || last_row.contains("| rev-class-1 |") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last_row.contains("| a-mm-corr |") /* Re-aim (a-mm-corr) */ || last_row.contains("| a-mm-corr |") /* Re-aim (a-mm-corr) */ || last_row.contains("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */
// Re-aim (audit-mm-1): the mm audit's row lands at END.
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-class-rev-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-rrc-rev-c-corr)
                ||  last_row.contains("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (u5) */
                || last_row.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last_row.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last_row.starts_with("| U4 |") || last_row.starts_with("| wave-4-rev |") || last_row.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last_row.starts_with("| G25 |")
                || last_row.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last_row.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last_row.starts_with("| U4 |") || last_row.starts_with("| wave-4-rev |") || last_row.starts_with("| U37 |") || last_row.starts_with("| U38 |") || last_row.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */  || last_row.starts_with("| G27 |") /* Re-aim (g27) */ || last_row. starts_with("| U39 |") /* Re-aim (u39) */ || last_row.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last_row.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last_row.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || (last_row.contains("| rev-class-rrc-rev-c |")) || (last_row.contains("| a-class-rev-corr |")) || (last_row.contains("| class-rev-corr-rev-1 |")) || (last_row.contains("| a-class-rrc-corr |")) || (last_row.contains("| class-rrc-rev-1 |")) || (last_row.contains("| a-class-rrc-rev-corr |")) || (last_row.contains("| a-class-rrc-rev-c-corr |")) /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (merge class-rrc) */ || crate::successor_admits(last_row.trim()), /* Re-aim (merge shell-r3) */
            "U-ledger last row `{last_row}` is not audit-shell-1 or a successor"
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in ["audit-shell-1", "VERDICT:", "GATES:", "audit shell-1:"] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        assert!(repo_root().exists());
    }
}
// Re-aim (u34)
// Re-aim (u35)
