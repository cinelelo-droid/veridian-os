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
            "F-SHELL-1-1", "F-SHELL-1-2", "F-SHELL-1-3", "F-SHELL-1-4",
            "F-SHELL-1-5", "F-SHELL-1-6", "F-SHELL-1-7", "F-SHELL-1-8",
        ] {
            let start = report
                .find(&format!("### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body
                .find("\n### ")
                .map(|e| start + e)
                .unwrap_or_else(|| {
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
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
        }
    }

    /// F-SHELL-1-1's anchors: the `0x20..=0x7e` arm's store is gated
    /// by `len < buf.len()` with a bare `_ => {}` else — the past-cap
    /// byte drops while the rx worker's echo already printed it.
    #[test]
    fn f_shell_1_1_con_read_line_silent_drop_anchors() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "constLINE_CAP:usize=128;",
            "fncon_read_line(con:u64,buf:&mut[u8])->usize",
            "0x20..=0x7e=>{iflen<buf.len(){buf[len]=byte;len+=1;}",
            "0x08|0x7f=>{iflen>0{len-=1;",
            "letlen=con_read_line(con,&mutline);",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // The drop arm must stay bare — no marker, no refusal, no
        // drain-and-refuse. If the corrective lands (a marker or a
        // refuse), the pin breaks and the finding re-derives closed.
        assert!(
            !shell.contains("linetruncated") && !shell.contains("linetoolongatinput"),
            "con_read_line grew a cap marker — F-SHELL-1-1 re-audit"
        );
    }

    /// F-SHELL-1-1's arithmetic: a 129-byte command line resolves its
    /// operand's 124-byte prefix while the console echoes all 129 —
    /// `rm tmp:` + a 121-byte name dispatches a different delete than
    /// the one echoed.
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
        for needle in [
            "sess.release(idx)",
            "d3_vfs_err(D3_VFS_ERR_NO_SESSION)",
        ] {
            assert!(tmpfs.contains(needle), "tmpfs lost `{needle}`");
        }
        let urt = flat(&read_anchor(URT));
        for needle in [
            "pubfnvfs_read_bulk(",
            "fnpull_bounded(",
            "pubenumPullDrain",
        ] {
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
            // dump/scan verbs — the census grew to twelve.
            "constU21_CONSUME:[&[u8];12]",
            "constU21_PRODUCE_ONLY:[&[u8];23]",
            "u21_err(con,\"pipe\",b\"unsupported\")",
            "u21_err(con,\"pipe\",b\"malformed\")",
            "u21_err(con,\"pipe\",b\"too-large\")",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // The read-only cap: neither alphabet may carry a mutating
        // verb — check both consts' member lists verbatim.
        for banned in [
            "b\"write\"", "b\"append\"", "b\"rm\"", "b\"cp\"",
            "b\"mv\"", "b\"mkdir\"", "b\"touch\"", "b\"rmdir\"",
            "b\"sed\"", "b\"edit\"", "b\"ed\"", "b\"source\"",
            "b\".\"", "b\"run\"", "b\"kill\"", "b\"ask\"", "b\"tool\"",
        ] {
            for census in ["constU21_CONSUME", "constU21_PRODUCE_ONLY"] {
                let pos = shell
                    .find(census)
                    .unwrap_or_else(|| panic!("lost {census}"));
                // Re-aim (merged): the 700-byte window could split a
                // multi-byte char — read the const's own `];` span.
                let tail = &shell[pos..];
                let end = tail.find("];").unwrap();
                assert!(
                    !tail[..end].contains(banned),
                    "{census} admitted mutating verb {banned} — pipe mint caps lift"
                );
            }
        }
        // The provider-name edge: `d3_wire_name_ok` validates NUL
        // padding only — sentinel bytes are legal name bytes.
        let d3 = flat(&read_anchor(D3_CONTRACT));
        assert!(
            d3.contains("fnd3_wire_name_ok"),
            "d3_contract lost the name check — re-derive F-SHELL-1-3"
        );
    }

    /// F-SHELL-1-4's anchors + host reproducer: `u17_cut_fields`'s
    /// unchecked `v*10+digit` fold wraps a >20-digit index; the
    /// `v == 0` guard catches only wrap-to-zero, so
    /// `cut -f 18446744073709551617` silently emits field 1.
    #[test]
    fn f_shell_1_4_cut_field_wrap_anchors_and_arithmetic() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "fnu17_cut_fields(",
            "v=v*10+(b-b'0')asu64;",
            "ifv==0{",
            "constCUT_FIELDS_MAX:usize=8;",
            "refuse_line(con,\"cut:fieldlistexceedsthe8-fieldbound\");",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // The verbatim fold, re-implemented word-for-word.
        let fold = |tok: &[u8]| -> u64 {
            let mut v = 0u64;
            for &b in tok {
                v = v.wrapping_mul(10).wrapping_add((b - b'0') as u64);
            }
            v
        };
        assert_eq!(fold(b"1"), 1);
        assert_eq!(fold(b"18446744073709551615"), u64::MAX);
        assert_eq!(fold(b"18446744073709551616"), 0); // → usage refuse
        assert_eq!(fold(b"18446744073709551617"), 1); // → field 1, silent
        assert_eq!(fold(b"18446744073709551618"), 2); // → field 2, silent
    }

    /// F-SHELL-1-5's anchors: `pm_budget`'s row store clips by
    /// `if i < buf.len()` (a door delivering >42 budget words silently
    /// drops the tail rows) and the `line[96]`/`line[80]` compositions
    /// ride unchecked `push_*` writes that panic-bound on ~17+-digit
    /// door values.
    #[test]
    fn f_shell_1_5_pm_budget_composition_anchors() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "fnpm_budget(con:u64,ep:u64)",
            "letwant=(rowsasusize)*sc::SPAWN_BUDGET_ROW_WORDS;",
            "letmutbuf=[0u64;42];",
            "ifi<buf.len(){buf[i]=w;}",
            "letmutline=[0u8;96];",
            "letmutline=[0u8;80];",
            "fnpush_dec(",
            "fnpush_str(",
            "pull_bounded(||pm_next(ep),want,spawn_pull_word",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // The composition's max-payload math (the panic bound):
        // fixed text + five ≤20-digit decimals must fit line[96].
        // "spawn bands used=" +dec+ "/" +dec+ " stage=" +dec+
        // "-slots region=" +dec+ ".." +dec+ "\r\n" = 43 + 5*20 = 143 > 96.
        let fixed = "spawn bands used=/ stage= -slots region= ..".len() + 2;
        assert!(fixed + 5 * 20 > 96, "totals row bound math changed");
        // band row: 23 fixed + 3 decimals ≤ 83 > 80.
        assert!(23 + 3 * 20 > 80, "band row bound math changed");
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
        // (read err, short fill, write err) — the only verb with it.
        let pos = shell.find("fnfs_copy(").expect("fs_copy lost");
        let end = shell.find("fncmd_cp").expect("cmd_cp lost");
        let body = &shell[pos..end];
        assert_eq!(
            body.matches("fs_delete(dep,dpath)").count(),
            3,
            "fs_copy's partial-dst arm count changed — re-derive F-SHELL-1-6"
        );
    }

    /// F-SHELL-1-7's anchors: `rc: line cap` prints journal-only at
    /// both `lines >= RC_MAX_LINES` arms while the sibling
    /// `line too long` refusal goes to the console.
    #[test]
    fn f_shell_1_7_rc_line_cap_journal_only_anchors() {
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "constRC_MAX_LINES:usize=64;",
            "print(\":linecap\\n\");",
            "u26_refuse(con,verb,\":linetoolong\");",
            "u26_dispatch_row(con,verb,startup,&lbuf[..llen])",
        ] {
            assert!(shell.contains(needle), "shell/src/main.rs lost `{needle}`");
        }
        // The journal-only arm appears twice (the `\n`-closed row +
        // the unterminated tail) and never through `u26_refuse`.
        assert!(
            !shell.contains("u26_refuse(con,verb,\":linecap\")"),
            "line cap grew a console refusal — F-SHELL-1-7 re-audit"
        );
        assert_eq!(
            shell.matches("print(\":linecap\\n\");").count(),
            2,
            "line-cap journal arms changed — re-derive F-SHELL-1-7"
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
            "pubconstTOOL_VERBS:[&str;17]",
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
            last_row.contains("audit-shell-1")
                // Re-aim (g19): the memsearch lane's row may end.
                || last_row.contains("| g19 |")
                // Re-aim (audit-shared-1): the shared-crate audit row may end.
                || last_row.contains("| audit-shared-1 |")
                // Re-aim (g20): the repair lane's row may end.
                || last_row.contains("| g20 |")
                // Re-aim (shared-rev-1): the shared review row lands at END.
                || last_row.contains("| shared-rev-1 |")
                // Re-aim (a-shared-corr): the corrective lane's row may end.
                || last_row.contains("| a-shared-corr |")
                // Re-aim (audit-vfs-1): the vfs-provider audit row may end.
                || last_row.contains("| audit-vfs-1 |")
// Re-aim (a-vfs-corr): the vfs corrective's row may end.
                || last_row.contains("| a-vfs-corr |")
                // Re-aim (vfs-rev-1): the vfs review row may end.
                || last_row.contains("| vfs-rev-1 |")
                // Re-aim (audit-evid-1): the audit lane's row lands at END.
                // Re-aim (u29): the dump-verbs lane row lands at END.
                || last_row.contains("| U29 |")
                || last_row.contains("| audit-evid-1 |")
                // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                // Re-aim (audit-fp-1): the audit lane row lands at END.
                || last_row.contains("| audit-fp-1 |")
                // Re-aim (g21): the lane row lands at END.
                || last_row.contains("| g21 |")
                || last_row.contains("| a-evid-corr |")
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the corrective lane row lands at END.
                || last_row.contains("| a-fp-corr |")
                || last_row.contains("| evid-rev-1 |")
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                || last_row.contains("| evid-r1-corr |")
                // Re-aim (a-vfs2-corr): the corrective lane's row lands at END.
                || last_row.contains("| a-vfs2-corr |"),
            "U-ledger last row `{last_row}` is not audit-shell-1 or a successor"
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "audit-shell-1",
            "VERDICT:",
            "GATES:",
            "audit shell-1:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        assert!(repo_root().exists());
    }
}
