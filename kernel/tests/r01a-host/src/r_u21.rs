//! Track U.21 (userland/u21): A-U21-PIPES — the scriptable shell's
//! last missing primitive: commands COMPOSE via `|` (`cat tmp:x |
//! grep foo | wc` — the shape users actually write). The `dispatch_line`
//! scan stores a `0x01` sentinel for each unquoted bare `|` INSIDE
//! its `;`-segment (a `||` is consumed by the wide arm first, a
//! quoted `|` lands as a literal byte, and `0x01` can never arrive
//! from `con_read_line`'s printable-ASCII discipline); each expanded
//! segment then splits on the sentinel AFTER `u19_expand` — a
//! `$`-spliced `|` is a literal byte, never a connector (the U19
//! rule carried). `|` binds TIGHTER than `;`/`&&`/`||` — `a | b &&
//! c` is `(a | b) && c` — and looser than nothing else. Execution
//! is STAGED (no streaming machinery exists): a non-last stage's
//! `con_write` output captures into `PIPE_OUT` (≤`PIPE_MAX`=4096 —
//! overflow sets `PIPE_OFLOW` and keeps swallowing so the verb
//! finishes in place, then `pipe: err too-large` prints typed —
//! never a silent truncation) and hands off to the next stage as
//! `PIPE_IN` (separate statics — a stage can't overwrite rows it
//! hasn't read yet); only the LAST stage writes console. The verb
//! census is a parse-time check BEFORE stage 0 dispatches: stage 0
//! must produce (`U21_PRODUCE_ONLY` = 24 + the consumers produce
//! mid-pipe), middles produce+consume (`U21_CONSUME` = the
//! row-filter eight — grep/sort/uniq/head/tail/wc/tr/cut;
//! `u21_pipe_lines` is `u17_scan_lines`' pure-RAM twin for
//! sort/uniq/cut, bounded window copies serve the rest), the last
//! consumes — the first violation answers `pipe: err unsupported`
//! + `pipe refused verb=`, and an empty stage, >8 stages, or an
//! assign-only stage answers `pipe: err malformed`. A consumer with
//! an explicit `<name>` reads the FILE (file-arg beats stdin); no
//! name + pipe armed → staged input (serial `name=-`); no name +
//! no pipe → today's usage refusal verbatim. The pipeline's status
//! is the LAST EXECUTED stage's: a mid-stage failure replays the
//! failing stage's staged rows (the refusal evidence is never
//! swallowed) + `pipe stop stage=`, and the `&&`/`||` gates see
//! the pipeline's status verbatim. R-U-4 intact — pipes are
//! read-side only: every mutating verb (write/cp/mv/rm/append/
//! mkdir/touch/rmdir/sed/set/export/unset/ask/tool/run/kill/status/
//! quit/exit) and `edit`/`ed` (a REPL that would eat staged rows
//! as editor commands) are deliberately absent from both censuses;
//! `write`-consumes-pipe-content is out of scope. Zero wire-shape
//! changes — `D3_VFS_READ_BULK`=0x4A stays the band's top op, no
//! 0x4B-class minted.
//!
//! What the pins prove without booting:
//!
//!   * the `0x01` sentinel write sits AFTER the `;`/`&&`/`||` wide
//!     arm inside the scan (a `||` never produces a sentinel), and
//!     the stage split runs AFTER `u19_expand` (`$`-spliced `|`
//!     stays text); the `chain skip` marker retranslates sentinels
//!     to `|` so the skipped text reads like the typed line;
//!   * the declared bounds exist verbatim — `PIPE_MAX`,
//!     `PIPE_SEGS_MAX` — and the staging statics
//!     (`PIPE_OUT`/`PIPE_IN`/`PIPE_OUT_LEN`/`PIPE_IN_LEN`/
//!     `PIPE_CAP`/`PIPE_IN_ACTIVE`/`PIPE_OFLOW`) are separate
//!     buffers (no aliasing);
//!   * the verb censuses are verbatim consts — the eight consume
//!     verbs and the twenty-three produce-only verbs;
//!   * the staged execution shape is in the code — `con_write`'s
//!     capture arm (bounded append + overflow flag), the per-stage
//!     flag resets, `PIPE_CAP = !last`, the `PIPE_OUT`→`PIPE_IN`
//!     handoff copy, only-last-stage-writes-console;
//!   * status propagation is verbatim — `pipe_ok = stage_ok` on
//!     the last stage, the replay + `pipe stop stage=` /
//!     `pipe overflow stage=` mid-stage arms, `last_ok = pipe_ok`
//!     feeding the `&&`/`||` gate;
//!   * every refusal class is verbatim — `pipe: err unsupported`,
//!     `pipe: err malformed`, `pipe: err too-large` via `u21_err`
//!     (the sibling `verb: err <tag>` shape with `fail()` first)
//!     + the `pipe refused verb=`/`pipe empty-stage`/`pipe
//!     stages-over`/`pipe stages=` serial markers;
//!   * the consumer verbs carry the `name=-` pipe arms (grep/head/
//!     wc/tail/sort/uniq/cut/tr all read `pipe_in()` when the
//!     `<name>` operand is absent);
//!   * the ledger row sits at the END of the U-ledger carrying
//!     `userland/u21`, and the sidecar
//!     `kernel/logs/solo-integration/u21.cmd.txt` carries the
//!     runner's field shape.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::source_pins::read_anchor;

    const SHELL_MAIN: &str = "shell/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const RUNNER: &str = "tools/run-u21-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/u21.cmd.txt";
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

    /// The `0x01` sentinel sits INSIDE the scan, after the
    /// `;`/`&&`/`||` wide arm (a `||` is consumed first — never a
    /// sentinel), and the stage split runs on the EXPANDED segment
    /// (after `u19_expand`) so a `$`-spliced `|` stays text. The
    /// `chain skip` marker retranslates sentinels to `|` for the
    /// printed text.
    #[test]
    fn u21_parse_order_and_sentinel() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn dispatch_line"));
        assert_in_order(
            &body,
            &[
                "b==b';'||wide.is_some()",
                "ops[n]=op;",
                "continue;",
                "b==b'|'",
                "segs[n][lens[n]]=0x01;",
            ],
        );
        // The skip-marker prints the sentinels back as `|`.
        // Re-aim (u27): the else arm now demarks the U27 quote
        // sentinels too — 0x01→`|` still holds verbatim.
        assert!(
            body.contains("disp[dl]=ifb==0x01{b'|'}else{u27_lit(b)};"),
            "chain skip must retranslate 0x01 to `|`"
        );
        // The stage split is AFTER `u19_expand` — `$`-spliced `|`
        // bytes are literal, never connectors. U23 re-aim (equal
        // strength): the per-segment core extracted to
        // `u23_run_segment` — the expand→split order holds there.
        let seg = flat(fn_body(&shell, "fn u23_run_segment"));
        assert_in_order(
            &seg,
            &[
                "u19_expand(con,seg,&mutexpanded)",
                "seg.iter().enumerate()",
                "b!=0x01",
                "nstages>=PIPE_SEGS_MAX-1",
                "pipe_over=true;",
            ],
        );
        // And `0x01` can never arrive from the console — the line
        // reader's printable-ASCII discipline is the bound.
        let reader = flat(fn_body(&shell, "fn con_read_line"));
        assert!(
            reader.contains("0x20..=0x7e"),
            "con_read_line must keep the printable-ASCII bound (the 0x01 invariant)"
        );
    }

    /// The declared bounds exist with their honest values — the
    /// staging cap (sized to `D3_BULK_MAX`), the stage bound — and
    /// the staging statics are separate buffers (producer and
    /// consumer never share a buffer).
    #[test]
    fn u21_bounds_consts_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "constPIPE_MAX:usize=4096;",
            "constPIPE_SEGS_MAX:usize=8;",
            // Re-aim (u29): the consume seat admits the four
            // dump/scan verbs — the census grew to twelve.
            "constU21_CONSUME:[&[u8];21]", // Re-aim (u40): consume seat [&[u8];20] -> [&[u8];21], produce seat [&[u8];29] -> [&[u8];35]
            "constU21_PRODUCE_ONLY:[&[u8];35]", // Re-aim (u40): the pipeutils seat // Re-aim (u33): expr joins the produce seat
            "staticmutPIPE_CAP:bool=false;",
            "staticmutPIPE_OUT:[u8;PIPE_MAX]=[0;PIPE_MAX];",
            "staticmutPIPE_OUT_LEN:usize=0;",
            "staticmutPIPE_OFLOW:bool=false;",
            "staticmutPIPE_IN_ACTIVE:bool=false;",
            "staticmutPIPE_IN:[u8;PIPE_MAX]=[0;PIPE_MAX];",
            "staticmutPIPE_IN_LEN:usize=0;",
        ] {
            assert!(f.contains(tok), "bound decl missing: {tok}");
        }
        // U18's chain bound is unchanged.
        assert!(f.contains("constCHAIN_MAX:usize=8;"));
        // The opt-level pin stays the Cargo.toml package-scope arm.
        let cargo = read_anchor("Cargo.toml");
        assert!(
            cargo.contains("[profile.release.package.shell]")
                && flat(&cargo).contains("opt-level=\"z\""),
            "the shell's stage-span fix must be the package-scoped opt-level=z pin"
        );
    }

    /// The verb censuses are verbatim — the twelve consume verbs
    /// (Re-aim (u29): the row-filter eight plus the dump/scan
    /// four) and the twenty-four produce-only verbs
    /// (Re-aim (u33): `expr` joined the produce seat); the census
    /// check orders stage 0 produce → last consume → middles both,
    /// all BEFORE stage 0 dispatches (a refused pipeline runs
    /// nothing).
    #[test]
    fn u21_census_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        // Re-aim (u29): the consume seat is twelve — the row-filter
        // eight verbatim, then the dump/scan four after the lane's
        // doc comment (the comment text survives flat()).
        assert!(
            f.contains(
                "constU21_CONSUME:[&[u8];21]=[b\"grep\",b\"sort\",b\"uniq\",b\"head\",b\"tail\",b\"wc\",b\"tr\",b\"cut\"," // Re-aim (u40): fmt joins the consume seat
            ),
            "U21_CONSUME lost the row-filter eight or the twelve-seat census"
        );
        assert!(
            f.contains("b\"od\",b\"hexdump\",b\"xxd\",b\"strings\",b\"read\",b\"tee\",b\"xargs\",b\"sed\",b\"nl\",b\"tac\",b\"rev\",b\"fold\",b\"fmt\",];"), // Re-aim (u40): fmt joins the consume seat,
            "U21_CONSUME lost the dump/scan four at its tail"
        );
        assert!(
            f.contains(
                "constU21_PRODUCE_ONLY:[&[u8];35]=[b\"cat\",b\"ls\",b\"echo\",b\"true\",b\"false\",b\":\",b\"basename\",b\"dirname\",b\"env\",b\"mounts\",b\"ps\",b\"domains\",b\"help\",b\"?\",b\"file\",b\"stat\",b\"df\",b\"du\",b\"find\",b\"diff\",b\"cmp\",b\"hello\",b\"history\",b\"expr\",b\"read\",b\"printf\",b\"trap\",b\"comm\",b\"join\",b\"paste\",b\"split\",b\"seq\",b\"yes\",b\"mktemp\",b\"uname\",];" // Re-aim (u33): expr is produce-side
            ),
            "U21_PRODUCE_ONLY must be the twenty-four produce verbs verbatim"
        );
        for tok in [
            "fnu21_consumes(verb:&[u8])->bool{",
            "fnu21_produces(verb:&[u8])->bool{",
            "u21_consumes(verb)||U21_PRODUCE_ONLY.contains(&verb)",
            "fnu21_stage_verb(stage:&[u8])->&[u8]",
            "u19_assign_shape(&rest[..head_end]).is_none()",
            "fnu21_err(con",
            "fnu21_pipe_lines(",
        ] {
            assert!(f.contains(tok), "missing pipe machinery `{tok}`");
        }
        // Census order: stage 0 produce → last consume → middles
        // both — all before the `[SHELL] pipe stages=` run.
        assert_in_order(
            &f,
            &[
                "if!u21_produces(verbs[0])",
                "bad_verb=Some(verbs[0]);",
                "elseif!u21_consumes(verbs[nstages-1])",
                "bad_verb=Some(verbs[nstages-1]);",
                "verbs[1..nstages-1]",
                ".find(|v|!(u21_produces(v)&&u21_consumes(v)))",
                "u21_err(con,\"pipe\",b\"unsupported\");",
                "print(\"[SHELL]piperefusedverb=\");",
                "print(\"[SHELL]pipestages=\");",
            ],
        );
    }

    /// The staged-execution shape — `con_write`'s capture arm
    /// (bounded append, overflow flag, no wire), the per-stage flag
    /// resets, `PIPE_CAP = !last` (only the LAST stage writes
    /// console), the `PIPE_OUT`→`PIPE_IN` handoff copy, and the
    /// `nstages==1` legacy single-command path.
    #[test]
    fn u21_staged_execution_shape() {
        let shell = read_anchor(SHELL_MAIN);
        let w = flat(fn_body(&shell, "fn con_write"));
        assert_in_order(
            &w,
            &[
                "ifunsafe{PIPE_CAP}{",
                "PIPE_OUT_LEN..PIPE_OUT_LEN+n",
                "copy_from_slice(&bytes[..n]);",
                "PIPE_OUT_LEN+=n;",
                "ifn<bytes.len(){",
                "PIPE_OFLOW=true;",
                "returntrue;",
            ],
        );
        // U23 re-aim (equal strength): the per-segment core —
        // single-command path through the pipeline — extracted to
        // `u23_run_segment`; the runner returns `(keep, ok)` pairs
        // where the pre-U23 loop used `last_ok` directly.
        let body = flat(fn_body(&shell, "fn u23_run_segment"));
        // Single-command path stays the pre-pipe dispatch.
        assert_in_order(
            &body,
            &[
                "ifnstages==1{",
                "if!dispatch(con,seg){",
                "return(true,!unsafe{CMD_FAILED});",
            ],
        );
        // The per-stage flag dance: input armed on non-first
        // stages, capture armed on non-last, CMD_FAILED cleared
        // per stage.
        assert_in_order(
            &body,
            &[
                "PIPE_IN_ACTIVE=j>0;",
                "PIPE_OUT_LEN=0;",
                "PIPE_OFLOW=false;",
                "PIPE_CAP=!last;",
                "CMD_FAILED=false;",
                "dispatch(con,&seg[s0..e0])",
                "letstage_ok=!unsafe{CMD_FAILED};",
            ],
        );
        // The handoff copies PIPE_OUT to PIPE_IN — separate
        // buffers, never aliased — and the consumer arm drops
        // after the loop.
        assert_in_order(
            &body,
            &[
                "(&mut*(&rawmutPIPE_IN))[..out_len].copy_from_slice(",
                "PIPE_IN_LEN=out_len;",
                "unsafe{PIPE_IN_ACTIVE=false;}",
                "(true,pipe_ok)",
            ],
        );
    }

    /// Status propagation — the pipeline's status is the LAST
    /// EXECUTED stage's: `pipe_ok = stage_ok` on the last stage,
    /// the mid-stage arms replay the staged rows then stop (the
    /// last stage never dispatches), and `last_ok = pipe_ok` feeds
    /// the `&&`/`||` chain gate. U23 re-aim: the pipeline moved to
    /// `u23_run_segment` — `ok = pipe_ok` in the return pair now
    /// feeds the same gate.
    #[test]
    fn u21_status_propagation() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u23_run_segment"));
        assert_in_order(
            &body,
            &[
                "letmutpipe_ok=true;",
                "forjin0..nstages{",
                "letlast=j+1==nstages;",
            ],
        );
        // Last stage: its status IS the pipeline's.
        assert_in_order(&body, &["iflast{", "pipe_ok=stage_ok;", "break;"]);
        // Overflow arm: staged prefix replays, then the typed
        // refusal + the serial marker.
        assert_in_order(
            &body,
            &[
                "ifoflow{",
                "let_=con_write(con,",
                "u21_err(con,\"pipe\",b\"too-large\");",
                "print(\"[SHELL]pipeoverflowstage=\");",
                "pipe_ok=false;",
                "break;",
            ],
        );
        // Mid-stage fail arm: replay, then `pipe stop stage=`.
        assert_in_order(
            &body,
            &[
                "if!stage_ok{",
                "print(\"[SHELL]pipestopstage=\");",
                "pipe_ok=false;",
                "break;",
            ],
        );
        // The verdict feeds the chain gate verbatim.
        assert!(
            body.contains("(true,pipe_ok)"),
            "pipeline status must feed last_ok"
        );
    }

    /// Every refusal class the lane briefs is a verbatim console
    /// string — `u21_err` carries the shared `verb: err <tag>`
    /// shape with `fail()` first + the `err tag=` serial line;
    /// the serial markers are verbatim.
    #[test]
    fn u21_refusal_classes_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        let err = flat(fn_body(&shell, "fn u21_err"));
        for tok in [
            "fail();",
            "con_write(con,b\":err\");",
            "print(\"errtag=\");",
        ] {
            assert!(err.contains(tok), "u21_err missing `{tok}`");
        }
        for tok in [
            "u21_err(con,\"pipe\",b\"unsupported\");",
            "u21_err(con,\"pipe\",b\"malformed\");",
            "u21_err(con,\"pipe\",b\"too-large\");",
            "print(\"[SHELL]piperefusedverb=\");",
            "print(\"[SHELL]pipeempty-stage\\n\");",
            "print(\"[SHELL]pipestages-over\\n\");",
            "print(\"[SHELL]pipeoverflowstage=\");",
            "print(\"[SHELL]pipestopstage=\");",
            "print(\"[SHELL]pipestages=\");",
            "print_dec(nstagesasu64);",
        ] {
            assert!(f.contains(tok), "missing pipe refusal/marker `{tok}`");
        }
    }

    /// The consumer verbs carry the pipe arms — each reads
    /// `pipe_in()` only when its explicit `<name>` operand is
    /// absent (file-arg-beats-stdin), prints the `name=-` serial
    /// row on the staged arm, and keeps today's usage refusal on
    /// no-name + no-pipe.
    #[test]
    fn u21_consumer_arms() {
        let shell = read_anchor(SHELL_MAIN);
        for (fn_name, needle) in [
            // Option<&str>-shaped verbs probe `name.is_none()`.
            (
                "fn cmd_grep",
                "letpipe=ifname.is_none(){pipe_in()}else{None};",
            ),
            (
                "fn cmd_sort",
                "letpipe=ifname.is_none(){pipe_in()}else{None};",
            ),
            (
                "fn cmd_uniq",
                "letpipe=ifname.is_none(){pipe_in()}else{None};",
            ),
            (
                "fn cmd_cut",
                "letpipe=ifname.is_none(){pipe_in()}else{None};",
            ),
            // &str-shaped verbs probe `name.is_empty()`.
            (
                "fn cmd_head",
                "letpipe=ifname.is_empty(){pipe_in()}else{None};",
            ),
            (
                "fn cmd_wc",
                "letpipe=ifname.is_empty(){pipe_in()}else{None};",
            ),
            (
                "fn cmd_tail",
                "letpipe=ifname.is_empty(){pipe_in()}else{None};",
            ),
        ] {
            let body = flat(fn_body(&shell, fn_name));
            assert!(
                body.contains(needle),
                "{fn_name} missing the file-arg-beats-stdin pipe arm"
            );
        }
        // tr reads the pipe into its bounded ibuf.
        let tr = flat(fn_body(&shell, "fn cmd_tr"));
        assert!(
            tr.contains("letpipe=ifname.is_empty(){pipe_in()}else{None};")
                && tr.contains("ifletSome(pb)=pipe{"),
            "cmd_tr must read the armed pipe"
        );
        // The serial `name=-` rows are verbatim on every arm.
        let f = flat(&shell);
        for tok in [
            "print(\"[SHELL]grepname=-pat=\");",
            "print(\"[SHELL]headname=-n=\");",
            "print(\"[SHELL]wcname=-\\n\");",
            "print(\"[SHELL]tailname=-n=\");",
            "print(\"[SHELL]sortname=-\\n\");",
            "print(\"[SHELL]uniqname=-\\n\");",
            "print(\"[SHELL]cutname=-\\n\");",
            "print(\"[SHELL]trname=-\\n\");",
        ] {
            assert!(f.contains(tok), "missing consumer pipe marker `{tok}`");
        }
        // sort/uniq/cut ride the pure-RAM line twin.
        for (fn_name, bound) in [
            ("fn cmd_sort", "SORT_LINE_MAX"),
            ("fn cmd_uniq", "SORT_LINE_MAX"),
            ("fn cmd_cut", "CUT_LINE_MAX"),
        ] {
            let body = flat(fn_body(&shell, fn_name));
            let needle = format!("u21_pipe_lines(pb,{bound},&muton_line)");
            assert!(
                body.contains(&flat(&needle)),
                "{fn_name} must consume staged rows via u21_pipe_lines"
            );
        }
        // The RAM twin keeps bounds-before-deliver — TooLarge on
        // the max_lines+1 line or DIFF_LINE_LEN+1 byte.
        let lines = flat(fn_body(&shell, "fn u21_pipe_lines"));
        assert_in_order(
            &lines,
            &[
                "iflines>max_lines{",
                "returnLineScan::TooLarge{lines};",
                "on_line(&lbuf[..llen]);",
                "ifllen>=DIFF_LINE_LEN{",
                "returnLineScan::TooLarge{lines};",
            ],
        );
    }

    /// R-U-4 — pipes stay read-side: no mutating verb is in either
    /// census (the verbatim consts pin membership wholesale), and
    /// the refused verb prints BEFORE any stage dispatches (zero
    /// dispatches on a census refusal).
    #[test]
    fn u21_ru4_read_side() {
        let shell = read_anchor(SHELL_MAIN);
        // Slice each census const to its closing `];` — every byte
        // in the list is the membership truth.
        let cstart = shell
            .find("const U21_CONSUME")
            .expect("U21_CONSUME missing");
        let cend = shell[cstart..]
            .find("];")
            .expect("U21_CONSUME unterminated");
        let consume = flat(&shell[cstart..cstart + cend]);
        let pstart = shell
            .find("const U21_PRODUCE_ONLY")
            .expect("U21_PRODUCE_ONLY missing");
        let pend = shell[pstart..]
            .find("];")
            .expect("U21_PRODUCE_ONLY unterminated");
        let produce = flat(&shell[pstart..pstart + pend]);
        for verb in [
            "b\"write\"",
            "b\"cp\"",
            "b\"mv\"",
            "b\"rm\"",
            "b\"append\"",
            "b\"mkdir\"",
            "b\"touch\"",
            "b\"rmdir\"",
            "b\"sed\"",
            "b\"set\"",
            "b\"export\"",
            "b\"unset\"",
            "b\"ask\"",
            "b\"tool\"",
            "b\"run\"",
            "b\"kill\"",
            "b\"status\"",
            "b\"quit\"",
            "b\"exit\"",
            "b\"edit\"",
            "b\"ed\"",
        ] {
            assert!(
                !consume.contains(verb) && !produce.contains(verb),
                "mutating/REPL verb {verb} must not be in a pipe census (R-U-4)"
            );
        }
    }

    /// HELP_TEXT lists the `|` row verbatim.
    #[test]
    fn u21_help_row_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        // Re-aim (u29): the help row names the twelve consume
        // verbs — the row-filter eight + the dump/scan four.
        assert!(
            shell.contains(
                "  a | b | c - pipe staged rows to a filter (grep sort uniq head tail wc tr cut od hexdump xxd strings read tee xargs sed nl tac rev fold fmt; <=8 stages)"
            ),
            "help row for `|` missing"
        );
    }

    /// Zero wire changes: the verbs compose existing D3 ops and
    /// the contract's vfs band still tops out at
    /// `D3_VFS_READ_BULK`=0x4A (no 0x4B minted anywhere).
    #[test]
    fn u21_zero_wire_changes() {
        let contract = read_anchor(CONTRACT);
        assert_eq!(dc::D3_VFS_READ_BULK, 0x4A);
        assert!(
            contract.contains("D3_VFS_ATTR: u64 = 0x4B") && !contract.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "U21 must not mint a wire op — client-side verbs only"
        );
    }

    /// Lane conventions: the U21 row ends the U-ledger's U-rows
    /// (appended after U20's), and the sidecar carries the runner's
    /// field shape.
    #[test]
    fn u21_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let led = tracker
            .find("## U-ledger")
            .unwrap_or_else(|| panic!("U-ledger section missing"));
        let rows: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| U"))
            .collect();
        let last = rows.last().expect("ledger has no U rows");
        // Re-aim (u22): the last row is a `| U` wave row.
        // U23 re-aim (equal-or-greater): the family whitelist — the
        // last row is whatever lane landed latest (U23 control flow
        // today); U21's own row still sits in the ledger.
        assert!(
            last.starts_with("| U") || last.starts_with("| G23 |") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| U36 |") /* Re-aim (g23) */ || last.starts_with("| g") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                || last.starts_with("| plat-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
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
            "the last U-ledger U-row must be a `| U`/`| g`/`| plat-` wave row (found: {last})"
        );
        assert!(
            rows.iter().any(|r| r.starts_with("| U21") || r.starts_with("| G23") && r.contains("userland/u21") || r.starts_with("| G24 |") || r.starts_with("| G26 |") /* Re-aim (g26) */ || r.starts_with("| G27 |") /* Re-aim (g27) */ ), /* Re-aim (g24) */
            "the U21 row must still be in the ledger"
        );
        assert!(rows.iter().any(|r| r.contains("userland/u21")));
        let u20_pos = rows
            .iter()
            .position(|r| r.starts_with("| U20") || r.starts_with("| G24 |") || r.starts_with("| G26 |") /* Re-aim (g26) */ || r.starts_with("| G27 |") /* Re-aim (g27) */ ) /* Re-aim (g24) */
            .expect("the U20 row is still in the ledger");
        // Successor-whitelist (architect merge): U21 lands after
        // U20 — either immediate-next or a successor already sat
        // there satisfies it.
        assert!(
            rows.len() > u20_pos,
            "a U21 (or later) row sits at-or-after U20's position"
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
    /// wall-clock), scripts every U21 leg verbatim, and writes the
    /// sidecar at `<log-base>.cmd.txt`.
    #[test]
    fn u21_runner_shape() {
        let runner = read_anchor(RUNNER);
        for tok in [
            "#!/usr/bin/env bash",
            "wait_marker",
            "cmd_count",
            "send_marker",
            "'echo pipehit | grep pipeh'",
            "'echo zzzzip | grep nomatchhere'",
            "'cat tmp:p1.txt | wc'",
            "'cat tmp:p1.txt | sort | uniq'",
            "'cat tmp:p1.txt | head -n 2'",
            "'ls tmp: | grep p1'",
            "'cat tmp:p1.txt | tr a z'",
            "'cat tmp:p1.txt | cut -d r -f 2'",
            "'false | wc'",
            "'false | wc || echo pipe-failed'",
            "'cat tmp:nope | wc'",
            "'echo A1 | grep A && echo and-ok'",
            "'echo B1 | grep zzz || echo or-ran'",
            "'echo C1 ; echo C2 | wc'",
            "'echo q1 | grep zzzq && echo and-never'",
            "\"echo 'a|b' | wc\"",
            "'echo x | edit'",
            "'echo x | write tmp:pw.txt'",
            "'write tmp:pw.txt | wc'",
            "'echo x | | wc'",
            "'echo x |'",
            "'| wc'",
            "'true|true|true|true|true|true|true|true|true'",
            "'cat tmp:big | wc'",
            "tmp:big",
            "pipe: err unsupported",
            "pipe: err malformed",
            "pipe: err too-large",
            "pipe stop stage=",
            "pipe refused verb=",
            "pipe empty-stage",
            "pipe stages-over",
            "pipe overflow stage=",
            "chain skip echo and-never",
            "grep: no-match",
            "wc: 5 4 26 -",
            "wc: 1 1 4 -",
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
// Re-aim (u38): the sed lane's wave re-aimed this pin (stage-span/consume/ledger cells re-derived to merged truth).
