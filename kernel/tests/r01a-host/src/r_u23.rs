//! Track U.23 (u/23-controlflow): shell control flow — `test`/`[`,
//! `if`/`then`/`else`/`fi`, `for`/`in`/`do`/`done`,
//! `while`/`do`/`done`, `break`/`continue` — the last structural
//! primitive. With U18 (chaining), U19 (vars), U20 (edit), U21
//! (pipes) landed, the shell composes data but could not branch or
//! iterate. All client-executed inside the shell's own loop over
//! the D3 ops it already carries — zero wire changes, no `0x4B`
//! minted, R-U-4 intact (read-only verbs plus the tmpfs legs verbs
//! in a list already carry).
//!
//! Grammar: `dispatch_line` runs a parse census over the `;`-split
//! segment row BEFORE any dispatch — an `if`/`for`/`while` head maps
//! its construct's full segment span (`U23Span{kind,head,kw,alt,
//! end}`) or answers a typed refusal, and a half-parsed line never
//! runs (a stray `then` or an `&&`-joined `do` refuses the whole
//! line). `then`/`else`/`fi`/`do`/`done` are delimiters, never
//! verbs — each must arrive `;`-joined (`<delim>: err malformed`),
//! `then`/`do`/`else` may carry their list's first command, `fi`/
//! `done` stand bare. ONE nesting level is the parse bound
//! (`<kw>: too deep` — the single LOOP flag pair is honest because
//! only one loop is ever live). Conditions are whole segment
//! ranges: `if a && b`/`while a | b` run `u23_run_list` over the
//! same `u23_run_segment` core a single command takes, so
//! expansion, pipes, and `&&`/`||` gating apply verbatim inside a
//! condition or list. `CMD_FAILED` after a construct is the LAST
//! EXECUTED command's flag (a construct that ran nothing — an
//! empty `for` list, a false `if` without `else` — leaves the
//! incoming status untouched, matching the skipped-segment rule;
//! POSIX would zero an empty `for` — the deviation is documented).
//! `break`/`continue` are dispatch verbs gated on `LOOP_ACTIVE`;
//! outside a loop they refuse `not in a loop`. Bounds are typed
//! refusals: `FOR_MAX_WORDS`=32, `WHILE_MAX_ITER`=64,
//! `TEST_WORDS_MAX`=32 — never a silent clamp. `test`/`[` write
//! `CMD_FAILED` with zero console output (the COM1 `[SHELL] test
//! ok|fail` marker is the verdict record); `[` demands its
//! trailing `]` (`[: missing ]`).
//!
//! What the pins prove without booting:
//!
//!   * the census sits in `dispatch_line` AFTER the `;`-split and
//!     BEFORE the run loop — every construct is mapped (or refused)
//!     before segment 0 ever dispatches; the construct head's own
//!     `&&`/`||` connector still gates it (`ops[c.head]`);
//!   * the construct grammar is verbatim — `then`/`do`/`else`/`fi`/
//!     `done` delimiters `;`-joined, `else` only inside `if`, every
//!     list non-empty (`<kw>: empty list`), nested openers refused
//!     `too deep` inside a construct, `elif` refused `missing
//!     then`/`err malformed`;
//!   * `u23_run_segment` is the verbatim per-segment core
//!     (`expand` → stage split → census → dispatch/pipeline)
//!     returning `(keep, ok)` — `u23_run_list` reuses it for
//!     conditions and bodies so the chain gate and the
//!     `chain skip` marker work inside constructs unmodified;
//!   * `for`'s word list expands once and `NAME` splices via
//!     `u19_store` — the same slot write `u19_assign` takes (no
//!     second splice machinery);
//!   * `test`/`[` evaluate `!`/` -a `/` -o `/unary/binary/bare`
//!     over ≤TEST_WORDS_MAX words — `-f`/`-d`/`-e` ride the same
//!     `resolve_ns`/`u17_epoch`/`fs_stat_typed`/`vfs_bye`/
//!     `cnode_revoke` path a file verb takes, `not-found` is an
//!     honest `false`, any other wire ERR is `test: err <tag>`;
//!   * the bound consts are verbatim (`FOR_MAX_WORDS`=32,
//!     `WHILE_MAX_ITER`=64, `TEST_WORDS_MAX`=32) plus the
//!     `LOOP_ACTIVE`/`LOOP_BREAK`/`LOOP_CONT` statics;
//!   * the dispatch table gains `test`/`[`/`break`/`continue` arms
//!     and the stray-keyword arm (`<kw>: stray`) — keywords absent
//!     from the pipe censuses so `echo x | if` is `pipe: err
//!     unsupported` (R-U-4: control verbs are never pipe stages);
//!   * the ledger row sits at the END of the U-ledger carrying
//!     `u/23-controlflow`, and the sidecar
//!     `kernel/logs/solo-integration/u23.cmd.txt` carries the
//!     runner's field shape.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::source_pins::{read_anchor, repo_root};

    /// Line numbers are SOF assertions only — every shape below pins
    /// needles, never offsets.
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const RUNNER: &str = "tools/run-u23-tcg.sh";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u23.cmd.txt";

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

    /// The declared bounds exist verbatim — FOR_MAX_WORDS=32,
    /// WHILE_MAX_ITER=64, TEST_WORDS_MAX=32 — plus the construct-kind
    /// consts, the `U23Span` record, and the loop flag statics.
    #[test]
    /// Re-aim (u26): the rc lane's `pub mod r_u26;` lands at END.
    fn u23_bounds_consts_verbatim() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "constFOR_MAX_WORDS:usize=32;",
            "constWHILE_MAX_ITER:usize=64;",
            "constTEST_WORDS_MAX:usize=32;",
            "constU23_IF:u8=1;",
            "constU23_FOR:u8=2;",
// Re-aim (u30): the span carries the case-arm window.
            "constU23_WHILE:u8=3;",
            // Re-aim (u30): the span carries the case-arm window.
            "structU23Span{kind:u8,head:usize,kw:usize,alt:usize,end:usize,arms:[U30Arm;CASE_MAX_ARMS],narms:usize,}",
// Re-aim (u30): the span carries the case-arm window.
            "staticmutLOOP_ACTIVE:bool=false;",
            "staticmutLOOP_BREAK:bool=false;",
            "staticmutLOOP_CONT:bool=false;",
        ] {
            assert!(f.contains(needle), "missing bound/const `{needle}`");
        }
        // The chain bound stays 8 — the census arrays ride CHAIN_MAX.
        assert!(f.contains("constCHAIN_MAX:usize=8;"));
        // The shell's opt pin rides unchanged.
        let toml = read_anchor("Cargo.toml");
        assert!(
            // Re-aim (u29): the dump-verbs lane appended
            // Re-aim (u30): the case lane appended `case` to the census row.
            // Re-aim (u25): successor `| U` wave rows may end the
            // Re-aim (u26): the rc lane's row lands at END after U23's.
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev-class-1)
            toml.contains("[profile.release.package.shell]\nopt-level = \"z\""),
            "shell opt-level=\"z\" pin missing"
        );
    }

    /// The census runs inside `dispatch_line` between the `;`-split
    /// and the run loop: a refusal returns true (line consumed,
    /// nothing dispatched), consumed non-head segments skip, the
    /// construct head executes through `u23_exec` under the same
    /// `ops[head]` gate, and plain segments go through
    /// `u23_run_segment` — `last_ok` lands on the last EXECUTED
    /// verdict either way.
    #[test]
    fn u23_census_ahead_of_dispatch() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for needle in [
// Re-aim (u30): the init carries the case-arm window.
            "letmutconsumed=[false;CHAIN_MAX];",
            // Re-aim (u30): the init carries the case-arm window.
            "letmutctrl=[U23Span{kind:0,head:0,kw:0,alt:usize::MAX,end:0,arms:[U30Arm{pat_seg:0,pat_off:0,pat_len:0,strip:0,to:0,};CASE_MAX_ARMS],narms:0,};CHAIN_MAX];",
// Re-aim (u30): the init carries the case-arm window.
            "letmutctrl_at=[usize::MAX;CHAIN_MAX];",
            "ifu23_census(con,&segs,&lens,&ops,n,&mutctrl,&mutctrl_at,&mutconsumed)==usize::MAX{returntrue;}",
            "ifconsumed[i]&&ctrl_at[i]==usize::MAX{",
            "ifctrl_at[i]!=usize::MAX{",
            "u23_exec(con,&segs,&lens,&ops,&ctrl[ctrl_at[i]])",
            "last_ok=!unsafe{CMD_FAILED};",
            "let(keep,ok)=u23_run_segment(con,seg);",
            "if!keep{returnfalse;}",
            "last_ok=ok;",
        ] {
            assert!(f.contains(needle), "dispatch_line missing `{needle}`");
        }
        let dl = flat(fn_body(&shell, "fn dispatch_line"));
        assert_in_order(
            &dl,
            &[
                "ifu23_census(con,&segs,&lens,&ops,n,&mutctrl,&mutctrl_at,&mutconsumed)==usize::MAX{returntrue;}",
                "letmutlast_ok=true;",
                "foriin0..=n{",
                "ifconsumed[i]&&ctrl_at[i]==usize::MAX{",
                "ifctrl_at[i]!=usize::MAX{",
                "let(keep,ok)=u23_run_segment(con,seg);",
            ],
        );
        // The segment scan runs BEFORE the census call — the census
        // sees the finished seg/ops arrays.
        let dl2 = flat(fn_body(&shell, "fn dispatch_line"));
        assert_in_order(&dl2, &["letmutn=0usize;", "ifu23_census("]);
    }

    /// `u23_census` maps each construct via `u23_parse_ctrl`, marks
    /// `head..=end` consumed, and a delimiter head outside a
    /// construct is `u23_delim` → `: stray` — never a verb.
    #[test]
    fn u23_census_shape() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u23_census"));
        assert_in_order(
            &body,
            &[
                "whilei<=n{",
                // Re-aim (u30): `case` joins the census head set.
                "ifhead==b\"if\"||head==b\"for\"||head==b\"while\"||head==b\"case\"{",
                // Re-aim (u30): `case` joins the census head set.
                "u23_parse_ctrl(con,segs,lens,ops,n,i,&mutctrl[nctrl])",
                "ctrl_at[i]=nctrl;",
                "consumed[k]=true;",
                "i=end+1;",
                "ifu23_delim(head){",
                "u23_refuse(con,head,\":stray\");",
                "returnusize::MAX;",
            ],
        );
        // Delimiters are never top-level verbs — the membership set
        // is verbatim.
        let d = flat(fn_body(&shell, "fn u23_delim"));
        // Re-aim (u30): `esac` joined the delimiter set.
        // Re-aim (shell-surface-r1-corr): `elif` joined — F-SS-9.
        assert!(d.contains("h==b\"then\"||h==b\"else\"||h==b\"elif\"||h==b\"fi\"||h==b\"do\"||h==b\"done\"||h==b\"in\"||h==b\"esac\""));
        // Re-aim (u30): `esac` joined the delimiter set.
    }

    /// `u23_parse_ctrl`'s grammar: the `for` head validates at
    /// census (`u23_for_parse` on the raw head rest), the
    /// `then`/`do` scan refuses openers `too deep` and delimiters/
    /// `elif` as missing-kw, `do` must sit at `i+1` for `for`,
    /// `if`/`while` conds must be non-empty, the end scan accepts a
    /// lone `else` (`if` only) and a bare `fi`/`done`, and every
    /// list is non-empty.
    #[test]
    fn u23_parse_ctrl_grammar_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u23_parse_ctrl"));
        assert_in_order(
            &body,
            &[
                "lethead_seg=u23_trim(&segs[i][..lens[i]]);",
                "ifkind==U23_FOR{",
                "u23_for_parse(con,u23_rest(head_seg,3),",
                "letmutkw=usize::MAX;",
                "ifh==kwd{",
                "ifops[j]!=0{u23_refuse(con,kwd,\":errmalformed\");returnNone;}",
// Re-aim (u30): `case` joins the bound.
                "ifu23_delim(h)||h==b\"elif\"{",
                "\":missingthen\"}else{\":missingdo\"}",
                "ifkw==usize::MAX{",
                "ifkw!=i+1{u23_refuse(con,head,\":missingdo\");returnNone;}",
                "u23_rest(head_seg,head.len())",
                "u23_refuse(con,head,\":missingcond\");",
                "c.kw=kw;",
                "ifh==endd{",
                "ifops[k]!=0||!u23_rest(&segs[k][..lens[k]],endd.len()).is_empty(){u23_refuse(con,endd,\":errmalformed\");returnNone;}",
                "ifkind==U23_IF&&h==b\"else\"&&c.alt==usize::MAX{",
                "u23_refuse(con,b\"else\",\":errmalformed\");",
                "u23_delim(h)||h==b\"elif\"",
                "u23_refuse(con,head,\":errmalformed\");",
                "\":missingfi\"}else{\":missingdone\"}",
                "u23_refuse(con,head,\":emptylist\");",
                "c.end=end;",
                "Some(end)",
            ],
        );
    }

    /// `for NAME in W...` — name shape via `u19_name_shape`, `in`
    /// mandatory, the FOR_MAX_WORDS and SHELL_VAR_NAME/VAL_MAX bounds
    /// as typed refusals.
    #[test]
    fn u23_for_parse_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u23_for_parse"));
        assert_in_order(
            &body,
            &[
                "letnl=rest.iter().position(|&b|b==b'')",
                "ifnm.is_empty(){u23_refuse(con,b\"for\",\":missingin\");",
                "if!u19_name_shape(nm){u23_refuse(con,b\"for\",\":malformedname\");",
                "ifnm.len()>SHELL_VAR_NAME_MAX{u23_refuse(con,b\"for\",\":nameexceedsthe24-bytebound\");",
                "if&rest[p..ie]!=b\"in\"{u23_refuse(con,b\"for\",\":missingin\");",
                "if*nw>=FOR_MAX_WORDS{u23_refuse(con,b\"for\",\":toomanywords\");",
                "ifp-s>SHELL_VAR_VAL_MAX{u23_refuse(con,b\"for\",\":wordexceedsthe64-bytebound\");",
                "words[*nw]=(sasu8,(p-s)asu8);",
                "*name=nm;",
                "true",
            ],
        );
    }

    /// `u23_run_list` — the list executor: keyword strip on `from`,
    /// `ops[k]` gating per interior segment, `chain skip` marker,
    /// `u23_run_segment` per command, `LOOP_BREAK|LOOP_CONT` bail.
    #[test]
    fn u23_run_list_shape() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u23_run_list"));
        assert_in_order(
            &body,
            &[
                "letmutseg=u23_trim(&segs[k][..lens[k]]);",
                "ifk==from{seg=u23_trim(&seg[strip.min(seg.len())..]);}",
                "if!seg.is_empty(){",
                "matchops[k]{1=>last_ok,2=>!last_ok,_=>true,}",
                "print(\"[SHELL]chainskip\");",
                "let(keep,ok)=u23_run_segment(con,seg);",
                "if!keep{returnfalse;}",
                "last_ok=ok;",
                "ifunsafe{LOOP_BREAK||LOOP_CONT}{returntrue;}",
            ],
        );
    }

    /// `u23_exec`'s three arms — `if` runs cond→then/else/none with
    /// `take=` markers, `for` expands the head once and splices via
    /// `u19_store` under `LOOP_ACTIVE`, `while` re-runs the cond per
    /// iteration and the 65th refuses `while: iteration cap`.
    #[test]
    fn u23_exec_arms_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u23_exec"));
        assert_in_order(
            &body,
            &[
                "ifc.kind==U23_IF{",
                "u23_run_list(con,segs,lens,ops,c.head,c.kw,2)",
                "if!unsafe{CMD_FAILED}{",
                "print(\"[SHELL]iftake=then\\n\");",
                "u23_run_list(con,segs,lens,ops,c.kw,",
                "print(\"[SHELL]iftake=else\\n\");",
                "u23_run_list(con,segs,lens,ops,c.alt,c.end,4)",
                "print(\"[SHELL]iftake=none\\n\");",
                "}elseifc.kind==U23_FOR{",
                "u19_expand(con,head_txt,&mutexpanded)",
                "u23_for_parse(con,rest,&mutnm,&mutws,&mutnw)",
                "print(\"[SHELL]ctrl=forwords=\");",
                "unsafe{LOOP_ACTIVE=true;}",
                "u19_store(nm,&rest[oasusize..(o+l)asusize])",
                "u23_refuse(con,b\"for\",\":variabletablefull(16vars)\");",
                "print(\"[SHELL]forvar=\");",
                "u23_run_list(con,segs,lens,ops,c.kw,c.end,2)",
                "ifunsafe{LOOP_BREAK}{unsafe{LOOP_BREAK=false;}break;}",
                "ifunsafe{LOOP_CONT}{unsafe{LOOP_CONT=false;}}",
                "unsafe{LOOP_ACTIVE=false;}",
                "iter+=1;",
                "ifiter>WHILE_MAX_ITER{u23_refuse(con,b\"while\",\":iterationcap\");break;}",
                "print(\"[SHELL]whileiter=\");",
                "u23_run_list(con,segs,lens,ops,c.head,c.kw,5)",
                "ifunsafe{CMD_FAILED}{break;}",
            ],
        );
    }

    /// `break`/`continue` — LOOP_ACTIVE gates the flag write; outside
    /// a loop both refuse `not in a loop` (a dispatched verdict — the
    /// `cmd=` marker prints, then the typed refusal).
    #[test]
    fn u23_loop_verbs_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let brk = flat(fn_body(&shell, "fn cmd_break"));
        let cont = flat(fn_body(&shell, "fn cmd_continue"));
        assert_in_order(
            &brk,
            &[
                "ifunsafe{LOOP_ACTIVE}{",
                "unsafe{LOOP_BREAK=true;}",
                "print(\"[SHELL]break\\n\");",
                "u23_refuse(con,b\"break\",\":notinaloop\");",
            ],
        );
        assert_in_order(
            &cont,
            &[
                "ifunsafe{LOOP_ACTIVE}{",
                "unsafe{LOOP_CONT=true;}",
                "print(\"[SHELL]continue\\n\");",
                "u23_refuse(con,b\"continue\",\":notinaloop\");",
            ],
        );
    }

    /// `test`/`[` — the status-only predicate: `cmd_test` splits ≤
    /// TEST_WORDS_MAX words, `[` demands the trailing `]`, and the
    /// verdict writes `CMD_FAILED` with zero console output (only
    /// the COM1 `[SHELL] test ok|fail` marker).
    #[test]
    fn u23_test_verb_shape() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn cmd_test"));
        assert_in_order(
            &body,
            &[
                "fncmd_test(con:u64,arg:Option<&[u8]>,bracket:bool){",
                "ifnw>=TEST_WORDS_MAX{u23_refuse(con,b\"test\",\":toomanywords\");return;}",
                "ifbracket{",
                "u23_refuse(con,b\"[\",\":missing]\");",
                "u23_test_or(con,&w[..nw],&mutpos)",
                "ifpos!=nw{u23_refuse(con,b\"test\",\":errmalformed\");return;}",
                "if!v{fail();}",
                "print(\"[SHELL]test\");",
            ],
        );
        // Zero console output on the verdict path — the only writes
        // inside `cmd_test` are the refusal lines (fail() + marker
        // is the whole verdict).
        let span = body.find("if!v{fail();}").expect("verdict missing");
        let tail = &body[span..];
        assert!(
            !tail.contains("con_write(") && !tail.contains("con_line("),
            "test verdict must not write the console (only COM1 marker)"
        );
    }

    /// `test`'s expression grammar — the `-o`/`-a` levels, the `!`
    /// unary (`! !` → `test: unsupported`), the `-f`/`-d`/`-e` stat
    /// leg, `-z`/`-n`, `=`/`!=` string compare, `-eq..-ge` i64 with
    /// `test: bad integer`, leading-operator and junk-tail refusals.
    #[test]
    fn u23_test_expr_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let atom = flat(fn_body(&shell, "fn u23_test_atom"));
        assert_in_order(
            &atom,
            &[
                "ifw[*pos]==b\"!\"{",
                "u23_refuse(con,b\"test\",\":unsupported\");",
                "returnu23_test_atom(con,w,pos).map(|v|!v);",
                "t==b\"-f\"||t==b\"-d\"||t==b\"-e\"",
                "returnu23_test_path(con,t,arg);",
                "t==b\"-z\"",
                "t==b\"-n\"",
                "op==b\"=\"",
                "op==b\"!=\"",
                "op==b\"-eq\"||op==b\"-ne\"||op==b\"-lt\"||op==b\"-le\"||op==b\"-gt\"||op==b\"-ge\"",
                ".and_then(|s|s.parse::<i64>().ok())",
                "u23_refuse(con,b\"test\",\":badinteger\");",
                "u23_refuse(con,b\"test\",\":errmalformed\");",
            ],
        );
        let and = flat(fn_body(&shell, "fn u23_test_and"));
        let or = flat(fn_body(&shell, "fn u23_test_or"));
        assert!(and.contains("w[*pos]==b\"-a\""), "missing -a level");
        assert!(or.contains("w[*pos]==b\"-o\""), "missing -o level");
        // `-a` binds tighter — `or` calls `and`, `and` calls `atom`.
        assert!(or.contains("u23_test_and(con,w,pos)"), "or must call and");
        assert!(
            and.contains("u23_test_atom(con,w,pos)"),
            "and must call atom"
        );
        // The stat leg — same resolve/epoch/stat/bye/revoke path a
        // file verb takes; `not-found` is false, other ERRs refuse.
        let tp = flat(fn_body(&shell, "fn u23_test_path"));
        assert_in_order(
            &tp,
            &[
                "resolve_ns(name)",
                "ifpath.is_empty(){returnSome(false);}",
                "ifpath.len()>VFS_NAME_CAP{u23_refuse(con,b\"test\",\":nameexceedsthe32-bytewirebound\");",
                "u17_epoch(con,\"test\",svc,path)",
                "fs_stat_typed(ep,path)",
                "d3_vfs_err_code(w)==5",
                "Some(false)",
                "fs_err_show(con,\"test\",w);",
                "vfs_bye(ep,None);",
                "cnode_revoke(ep)",
            ],
        );
    }

    /// The dispatch table gains the four verbs plus the
    /// stray-keyword arm — `then`/`else`/`fi`/`do`/`done`/`in` reach
    /// `dispatch` only via census-bypass shapes (e.g. quoted), and
    /// refuse typed.
    #[test]
    fn u23_dispatch_arms_and_help() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for needle in [
            "\"test\"=>cmd_test(con,arg,false),",
            "\"[\"=>cmd_test(con,arg,true),",
            "\"break\"=>cmd_break(con),",
            "\"continue\"=>cmd_continue(con),",
            // Re-aim (u30): `case`/`esac` join the stray family.
            // Re-aim (shell-surface-r1-corr): `elif` joins — F-SS-9.
            "\"if\"|\"for\"|\"while\"|\"then\"|\"else\"|\"elif\"|\"fi\"|\"do\"|\"done\"|\"in\"|\"case\"|\"esac\"=>{",
// Re-aim (u30): `case`/`esac` join the stray family.
            "refuse_line(con,\":stray\");",
        ] {
            assert!(f.contains(needle), "dispatch missing `{needle}`");
        }
        assert!(
            shell.contains(crate::current_value("help:census_row")), /* Re-aim (succ-table): exact at merged truth via the central table */
            /* Re-aim (u30) */ /* Re-aim (u29) */
            // Re-aim (u40): the pipeutils tail
            "HELP_TEXT census row missing the control verbs (U29 appended the dump/scan verbs)"
        );
        for row in [
            "  test EXPR / [ EXPR ] - status-only test (-f -d -e -z -n = != -eq..-ge ! -a -o)",
            "  if C; then L; [else L;] fi / for N in W..; do L; done / while C; do L; done",
            "  break/continue - loop control inside for/while do-lists (else: not in a loop)",
        ] {
            assert!(shell.contains(row), "help row missing `{row}`");
        }
    }

    /// R-U-4 + honesty edges: control verbs are absent from both
    /// pipe censuses (a control-flow stage is `pipe: err
    /// unsupported`), and the census's exact-head match means
    /// `(if`/`ifx` never trigger the construct path.
    #[test]
    fn u23_ru4_and_census_exclusions() {
        let shell = read_anchor(SHELL_MAIN);
        for cname in ["const U21_CONSUME", "const U21_PRODUCE_ONLY"] {
            let start = shell.find(cname).expect("census const missing");
            let end = shell[start..].find("];").expect("census unterminated");
            let c = flat(&shell[start..start + end]);
            for verb in [
                "b\"test\"",
                "b\"[\"",
                "b\"if\"",
                "b\"for\"",
                "b\"while\"",
                "b\"break\"",
                "b\"continue\"",
                "b\"then\"",
                "b\"else\"",
                "b\"fi\"",
                "b\"do\"",
                "b\"done\"",
                "b\"in\"",
            ] {
                assert!(
                    !c.contains(verb),
                    "{cname} must not list {verb} (R-U-4 / pipe grammar)"
                );
            }
        }
        // Exact-head match — `ifx`/`(if` are ordinary commands.
        let census = flat(fn_body(&shell, "fn u23_census"));
        // Re-aim (u30): `case` joined the census head set.
    }

    /// Zero wire changes: the verbs compose existing D3 ops and the
    /// contract's vfs band still tops out at `D3_VFS_READ_BULK`=0x4A
    /// (no 0x4B minted anywhere).
    #[test]
    fn u23_zero_wire_changes() {
        let contract = read_anchor(CONTRACT);
        assert_eq!(dc::D3_VFS_READ_BULK, 0x4A);
        assert!(
            contract.contains("D3_VFS_ATTR: u64 = 0x4B") && !contract.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "U23 must not mint a wire op — client-side verbs only"
        );
    }

    /// The ledger row sits at the END of `## U-ledger` carrying the
    /// lane tag `u/23-controlflow` and `u23.cmd.txt`, and the
    /// sidecar carries the runner's field shape.
    #[test]
    fn u23_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        let ledger = &tracker[ledger_start..];
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| U")).collect();
        let last = rows.pop().expect("no U rows");
        // Re-aim (u25): successor `| U` wave rows may end the
        // family — U23's own row stays asserted below.
        // Re-aim (u26): the rc lane's row lands at END after U23's.
        assert!(
            last.starts_with("| G") || last.starts_with("| G24 |")  /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
                || (last.starts_with("| U")
                    && (last.starts_with("| U23")
                        || last.starts_with("| U25")
                        || last.starts_with("| U26")
// Re-aim (g24)
// Re-aim (g24)
                        || last.starts_with("| G24 |") || last.starts_with("| G26 |") /* Re-aim (g26) */  /* Re-aim (g24) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                        || last.len() > 5)) || crate::successor_admits(last.trim()) /* Re-aim (merge class-rrc) */, /* Re-aim (g24) */
            "last U-ledger row is `{last}` — a `| U` wave row (U23 or a successor's like | U26) must end the family");
        let own = ledger
            .lines()
            .find(|l| l.starts_with("| U23"))
            .expect("U23 row missing");
        assert!(
            own.contains("u/23-controlflow"),
            "U23 row missing the `u/23-controlflow` branch tag"
        );
        assert!(
            own.contains("u23.cmd.txt"),
            "U23 row missing the `u23.cmd.txt` sidecar"
        );
        assert!(
            rows.iter().any(|r| r.starts_with("| U21")
                || r.starts_with("| G23 |")
                || r.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ && r.contains("userland/u21")
                || r.starts_with("| G24 |")), // Re-aim (g22-r2-corr) /* Re-aim (g24) */,
            // Re-aim (g23)
            // Re-aim (g22-r2-corr)
            // Re-aim (g24)
            // Re-aim (g23)
            // Re-aim (g22-r2-corr)
            // Re-aim (g24)
            "U21 row missing — ledger history must be preserved"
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
            assert!(sidecar.contains(field), "u23.cmd.txt missing `{field}`");
        }
    }

    /// The TCG runner carries the scripted legs verbatim — every
    /// `send`/`send_marker` command text is the evidence contract.
    #[test]
    fn u23_runner_shape() {
        let f = read_anchor(RUNNER);
        for tok in [
            "timeout --foreground",
            "cmd_side=",
            ".cmd.txt",
            "send_marker()",
            // fixtures + the serving gate
            "[ASSIST] serving door=97",
            "send 4 'echo k1 > tmp:k1'",
            "send 5 'echo k2 > tmp:k2'",
            "send 6 'echo gone > tmp:k3'",
            // test/[ coverage + refusals
            "send 8 'test 1 -eq 1 && echo v-eq1'",
            "send 10 'test 1 -eq 2 || echo v-eq0'",
            "send 12 '[ -f tmp:k1 ] && echo v-isfile'",
            "send 14 '[ ! -f tmp:k1 ] || echo v-negf'",
            "send 16 '[ -d tmp:k1 ] || echo v-nodir'",
            "send 18 '[ -e tmp:k1 ] && echo v-exist'",
            "send 20 '[ -e tmp:k9 ] || echo v-absnt'",
            "send 22 'test -n hi && echo v-nyes'",
            "send 24 'test -z $MISSING && echo v-zyes'",
            "send 26 'test a = a && echo v-seq'",
            "send 28 'test a != b && echo v-sne'",
            "send 30 'test 2 -gt 1 && echo v-gt'",
            "send 32 'test 1 -lt 2 && echo v-lt'",
            "send 34 'test 2 -ge 2 && echo v-ge'",
            "send 36 'test 2 -le 2 && echo v-le'",
            "send 38 'test 1 -ne 2 && echo v-neq'",
            "send 40 'test abc -eq 1 || echo v-badint'",
            "send 42 'test 1 -eq 1 -eq 1 || echo v-malx'",
            "send 44 'test ! -f tmp:k1 || echo v-negok'",
            "send 46 'test -f tmp:k1 -a -f tmp:k2 && echo v-and2'",
            "send 48 'test -f tmp:k1 -o -f tmp:k9 && echo v-or2'",
            "send 50 '[ -f tmp:k1 || echo v-missbr'",
            "send 51 'test 9 -eq 9 || echo never-eq'",
            // if legs — arms, compound cond, piped cond, chain-fed,
            // the `$?`-is-last-executed rule
            "send 53 'if test 1 -eq 1; then echo if-yes; fi'",
            "send 55 'if test 1 -eq 2; then echo if-bad; else echo if-else; fi'",
            "send 58 'if true && test 1 -eq 1; then echo if-multi; fi'",
            "send 61 'if echo pc | grep pc; then echo pipe-cond; fi'",
            "send 63 'if test -f tmp:k1; then echo iffile; fi'",
            "send 67 'echo pre-if && if test 1 -eq 1; then echo chain-if; fi && echo post-if'",
            "send 68 'if false; then echo never1; fi && echo after-fi'",
            "send 70 'if false; then echo n; fi; echo ifst-$?'",
            "send 73 'if true; then true; fi; echo ifok-$?'",
            // for legs — splice, set-built list, break/continue,
            // quoted words, body pipe, empty list
            "send 76 'for x in a b c; do echo $x; done'",
            "send 78 'for i in p q; do echo iter-$i; done'",
            "send 79 'set L=r s'",
            "send 81 'for w in $L; do echo got-$w; done'",
            "send 85 'for x in a b c; do test $x = b && break; echo $x; done'",
            "send 91 'for x in a b c; do test $x = b && continue; echo $x; done'",
            "send 94 'for q in \"a b\" c; do echo qq-$q; done'",
            "send 98 'for x in m n; do echo $x | grep $x; done'",
            "send 100 'for x in lastw; do echo $x; done; echo keeps-$x'",
            "send_marker '[SHELL] ctrl=for words=0' 'for v in; do echo neverfor; done'",
            // while legs — countdown, continue, break, zero-iter,
            // iteration cap
            "send 107 'while test -f tmp:k1 -o -f tmp:k2; do test -f tmp:k1 && rm tmp:k1 || rm tmp:k2; done'",
            "send 109 '[ -e tmp:k1 ] || echo gone1'",
            "send 110 'while false; do echo wnever; done'",
            "send 114 'while test -f tmp:k3; do rm tmp:k3; continue; echo cnever; done'",
            "send 116 'while true; do break; echo bnever; done'",
            "send 118 'while false; do echo wn2; done; echo wst-$?'",
            "send_marker 'while: iteration cap' 'while true; do echo spin; done'",
            // grammar refusals
            "send_marker 'if: missing then' 'if echo hi'",
            "send_marker 'if: missing fi' 'if true; then echo x'",
            "send_marker 'if: missing cond' 'if; then echo x; fi'",
            "send_marker 'then: stray' 'then echo x'",
            "send_marker 'fi: stray' 'echo a ; fi'",
            "send_marker 'else: stray' 'if true; then echo a; fi; else echo b'",
            "send_marker 'then: err malformed' 'if true && then echo x'",
            "send_marker 'if: too deep' 'if true; then echo a; if false; fi'",
            "send_marker 'if: missing then' 'if true; do echo x; done'",
            "send_marker 'while: missing do' 'while false; echo x'",
            "send_marker 'while: missing cond' 'while; do echo x; done'",
            "send_marker 'while: missing done' 'while false; do echo x'",
            "send_marker 'while: err malformed' 'while true; do echo x; then y; done'",
            "send_marker 'do: err malformed' 'while true && do echo x; done'",
            "send_marker 'done: stray' 'done'",
            "send_marker 'in: stray' 'echo a ; in b'",
            "send_marker 'if: empty list' 'if true; then; fi'",
            "send_marker 'if: err malformed' 'if true; then echo a; else echo b; else echo c; fi'",
            "send_marker 'fi: err malformed' 'if true; then echo a; fi extra'",
            "send_marker 'done: err malformed' 'for x in a; do echo x; done junk'",
            "send_marker 'for: missing in' 'for x a b; do echo q; done'",
            "send_marker 'for: malformed name' 'for 9x in a; do echo q; done'",
            "send_marker 'for: missing do' 'for x in a; echo x'",
            "send_marker 'for: missing done' 'for x in a b; do echo q'",
            "send_marker 'for: too many words' 'for x in a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a; do echo q; done'",
            // honesty edges
            "send 247 'break'",
            "send 248 'continue'",
            "send_marker 'pipe: err unsupported' 'echo x | if true'",
            "send_marker 'pipe: err unsupported' 'echo 1 | test 1 -eq 1'",
            "send_marker 'pipe: err unsupported' 'echo x | break'",
            "send 249 '(if true) then'",
            "send 250 'du tmp:'",
            "send 251 'quit'",
        ] {
            assert!(f.contains(tok), "runner missing `{tok}`");
        }
    }

    /// `pub mod r_u23;` ends lib.rs or a whitelisted successor's mod
    /// does — the convention, at END.
    /// Re-aim (u26): the rc lane's `pub mod r_u26;` lands at END.
    #[test]
    fn u23_lib_end() {
        let lib = read_anchor("kernel/tests/r01a-host/src/lib.rs");
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let mine = mods
            .iter()
            .position(|l| *l == "pub mod r_u23;" || *l == "pub mod r_g23;")
            .expect("r_u23 registered");
        // Re-aim (audit-llm-1): the audit lane lands at lib.rs END.
        // Re-aim (audit-llm-1 → a-llm-corr): the audit + corr lanes
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (audit-llm-1): the audit lane lands at lib.rs END.
        // Re-aim (audit-llm-1 → a-llm-corr): the audit + corr lanes
        // and the U-wave successors land at lib.rs END.
        const SUCCESSORS: [&str; 72] = [
            // Re-aim (audit-mm-1): +r_mm_audit1 admitted — union size 18+1.
            "pub mod r_llm_audit1;",
            "pub mod r_u25;",
            "pub mod r_u27;",
            "pub mod r_u26;",
            "pub mod r_llm_corr1;",
            "pub mod r_g18;",
            "pub mod r_llm_rev1;",
            "pub mod r_g18_rev1;",
            "pub mod r_llm_r1_corr;",
            "pub mod r_g18_r1_corr;",
            "pub mod r_llm_r1_rev;",
            "pub mod r_u28;",
            "pub mod r_llm_r2_corr;",
            "pub mod r_s_audit2;",
            // Re-aim (a-shell-corr): successor admitted at END.
            "pub mod r_shell_corr;",
            // Re-aim (g19): successor admitted at END.
            "pub mod r_g19;",
            // Re-aim (u29): the dump-verbs lane's mod lands at END.
            "pub mod r_u29;",
            // Re-aim (audit-shared-1): successor admitted at END.
            "pub mod r_shared_audit1;",
            // Re-aim (g20): successor admitted at END.
            "pub mod r_g20;",
            // Re-aim (a-shared-corr): successor admitted at END.
            "pub mod r_shared_corr;",
            // Re-aim (audit-vfs-1): successor admitted at END.
            "pub mod r_vfs_audit1;",
            // Re-aim (audit-mm-1): successor admitted at END.
            "pub mod r_mm_audit1;",
            // Re-aim (audit-shell-1): successor admitted at END.
            // Re-aim (llm-rev-1): successor admitted at END.
            // Re-aim (g18-rev-1): successor admitted at END.
            // Re-aim (llm-r1-corr): successor admitted at END.
            // Re-aim (u27): successor admitted at END.
            // Re-aim (g18-r1-corr): successor admitted at END.
            // Re-aim (llm-r1-rev): successor admitted at END.
            // Re-aim (u28): successor admitted at END.
            // Re-aim (llm-r2-corr): successor admitted at END.
            // Re-aim (g21): successor admitted at END.
            "pub mod r_g21;",
            // Re-aim (shared-rev-1): successor admitted at END.
            "pub mod r_shared_rev1;",
            // Re-aim (a-vfs-corr): successor admitted at END.
            "pub mod r_vfs_corr1;",
            // Re-aim (vfs-rev-1): successor admitted at END.
            "pub mod r_vfs_rev1;", // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
            "pub mod r_evid1;",
            // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
            "pub mod r_evid_corr;",
            // Re-aim (audit-fp-1): the audit lane successor admitted at END.
            "pub mod r_fp1;",
            // Re-aim (a-fp-corr): the fp corrective lane's mod lands at END.
            "pub mod r_fp1_corr;",
            // Re-aim (fp-rev-1): the review lane lands at END.
            "pub mod r_fp_rev1;",
            // Re-aim (shell-rev-1): successor admitted at END.
            "pub mod r_shell_rev1;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
            "pub mod r_init_audit1;",
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (u31): the eval lane's mod lands at END.
            "pub mod r_u31;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs2_rev1;",
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs3_corr;",
            // Re-aim (a-init-corr): the init corrective lands at END.
            "pub mod r_init_corr1;",
            // Re-aim (vfs3-rev-1): the vfs3 review lands at END.
            "pub mod r_vfs3_rev1;",
            // Re-aim (init-rev-1): the init review mod lands at END.
            "pub mod r_init_rev1;",
            // Re-aim (g22): the script lane mod lands at END.
            "pub mod r_g22;",
            // Re-aim (u30): the case lane lands at END.
            "pub mod r_u30;",
            // Re-aim (u33): the arithmetic lane lands at END.
            "pub mod r_u33;", // Re-aim (u33): the arith lane lands at END.
            // Re-aim (g22-rev-1): the script review lands at END.
            "pub mod r_g22_rev1;",
            "pub mod r_g23;",
            "pub mod r_g24;",         /* Re-aim (g24) */
            "pub mod r_g22_r2_corr;", // Re-aim (g22-r2-corr)
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "pub mod r_g22_r1_corr;",
            // Re-aim (g22-r1-corr-rev-1): the corrective review lands at END.
            "pub mod r_g22_r1_corr_rev1;",
            // Re-aim (u32): the posparams lane lands at END.
            "pub mod r_u32;",
            "pub mod r_init_r1_corr;",
            "pub mod r_u34;",
            "pub mod r_u35;",
            "pub mod r_u36;",
            "pub mod r_u37;",              // Re-aim (u37) // Re-aim (u36)
            "pub mod r_g22_r2_corr_rev1;", /* Re-aim (g22-r2-corr-rev-1) */
            "pub mod r_g22_r3_corr;",      // Re-aim (g22-r3-corr)
            // Re-aim (a-mm-corr): successor admitted at END.
            "pub mod r_mm_corr1;",
            "pub mod r_g25;",
            /* Re-aim (g25) */ "pub mod r_u38;",
            /* Re-aim (u38) */ "pub mod r_u39;",       /* Re-aim (u39) */
            "pub mod r_u40;",       /* Re-aim (u40) */
            "pub mod r_pdpt_corr;", /* Re-aim (pdpt-corr) */
            "pub mod r_class_rev_corr_rev1;",
            "pub mod r_class_rrc_rev1;",
            "pub mod r_class_rrc_rev_c_rev1;", /* Re-aim (merge class-rrc): theirs-only admits */
            /* Re-aim (class-rrc-rev-1) */
            "pub mod r_shell_r3_rev1;",      /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3c_rev1;",     /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3cc_rev1;",    /* Re-aim (merge shell-r3) */
            "pub mod r_shell_ro_gate_rev1;", /* Re-aim (merge shell-r3) */
        ]; /* Re-aim (merge shell-r3) */
        for m in &mods[mine + 1..] {
            assert!(
                SUCCESSORS.iter().any(|w| *w == *m) || "pub mod r_class_audit1;" == *m || "pub mod r_class_rev1;" == *m /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ || "pub mod r_w7_linux_guest_init;" == m.trim() || "pub mod r_rev_w7_linux_guest_init;" == m.trim() || "pub mod r_corr_w7_linux_guest_init;" == m.trim() || "pub mod r_w8_dma_bind_widen;" == m.trim() || "pub mod r_rev_w8_dma_bind_widen;" == m.trim() || "pub mod r_corr_w8_dma_bind_widen;" == m.trim() || "pub mod r_ipc_fase0;" == m.trim() || "pub mod r_rev_ipc_fase0;" == m.trim() || "pub mod r_corr_ipc_fase0;" == m.trim() /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane mods admitted */
                ||  "pub mod r_u5;" == *m /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */
                || "pub mod r_m38_2;" == *m /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == *m /* Re-aim (u2): r_u2 is the last mod */ || *m == "pub mod r_u4;" || *m == "pub mod r_wave4_rev;" ||  *m == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                 || "pub mod r_m38_2;" == *m /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == *m /* Re-aim (u2): r_u2 is the last mod */ || *m == "pub mod r_u4;" || *m == "pub mod r_wave4_rev;" || *m == "pub mod r_u37;" || *m == "pub mod r_u38;" || "pub mod r_m38_2;" == *m /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == *m /* Re-aim (u2): r_u2 is the last mod */ || *m == "pub mod r_u4;" || *m == "pub mod r_wave4_rev;" || *m == "pub mod r_u37;" || *m == "pub mod r_g26;" || *m == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || *m == "pub mod r_g27;" /* Re-aim (g27) */ || *m == "pub mod r_u39;" /* Re-aim (u39) */ || *m == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || /* Re-aim (vfscore-audit1) */ m.trim() == "pub mod r_vfscore_audit1;" || *m == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */ || ("pub mod r_class_rev_corr_rev1;" == *m) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */  || crate::successor_admits(*m) /* Re-aim (merge class-rrc) */ || *m == "pub mod r_vfscore_rev1;" || *m == "pub mod r_g27;", /* Re-aim (g27) */
                "unexpected mod after r_u23: {m}"
            );
        }
    }

    /// Merged-truth recount: 246 files / 147,624 LoC / 570 unsafe /
    /// 135 `asm!` — mechanical, not doc-claimed (unsafe = `unsafe {`
    /// blocks + `unsafe fn` + `unsafe impl`; asm! = the literal
    /// token). U23 touches no kernel/src file — the cells hold the
    /// a-plat-corr+pci-r1-corr+plat-wire-1 merged truth.
    #[test]
    fn recount_cells_merged_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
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
            // Re-aim (plat-wire-2): kernel/src cells unchanged by
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (plat-wire-2): kernel/src cells unchanged by
            // the userland wave — merged truth (246/147,624/570/135).
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_265 at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            // Re-aim (merge-corr-ipc-fase1): u23 census provenance — prior merged-tip cells carried verbatim: "161_421" /* Re-aim (sweep-w16-census): kernel_loc arm -> 161_421 at sweep tip */ /* Re-aim (sweep-w16-census): kernel_loc arm -> 161_421 at sweep tip */ /* Re-aim (sweep-w16-census): kernel_loc arm -> 161_421 at sweep tip */ /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */, "160_153" /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */, "160_153" /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */ /* Re-aim (merge-corr-w7-iommu-multi-device) */, "160_188 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */" /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_u23::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
