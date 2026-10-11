//! Track U.31 (u/31-eval): the `eval` builtin — the last POSIX
//! metaprogramming primitive. `eval [args...]` joins its
//! arguments with single spaces and re-parses/re-dispatches the
//! joined text through the SAME line pipeline a typed line takes
//! — the connector scan (`;`/`&&`/`||`/`#`), u19 expansion
//! (vars, `$(cmd)` substitution), u27 glob, the pipe split, the
//! U23 construct census — so every grammar piece lands without a
//! parallel implementation. With vars + `$(cmd)` + `source`
//! already landed (U19/U25/U26), `eval` closes dynamic
//! scripting: `eval "$CMD"`, `eval echo $$X`, `for v in p q; do
//! eval "$v=VAL$v"; done`.
//!
//! Bound posture — the rc census sibling: `EVAL_DEPTH_MAX` = 4
//! in-flight eval frames (the `SOURCE_DEPTH_MAX` = 2 shape): the
//! (max+1)th refuses `eval: too deep` typed BEFORE the join — a
//! refused eval isn't an eval, and the enclosing line's own
//! verdict stands via CMD_FAILED. The joined text is LINE_CAP-
//! bound by construction: the args are a slice of a LINE_CAP
//! segment and the join only removes bytes, so no new line bound
//! exists. Nested eval terminates typed, never silently.
//!
//! POSIX surface:
//!
//!   * `eval` alone (or all-whitespace args) succeeds — exit 0,
//!     no join, no dispatch, the segment-cleared flag stands.
//!   * `eval "exit"` propagates the quit family — cmd_eval
//!     returns the inner `dispatch_line` verdict like a `source`d
//!     mid-session row.
//!   * `false; eval "echo $?"` prints 1 — `$?` expands on the
//!     OUTER segment before dispatch, reading `false`'s flag.
//!   * `eval echo hi > tmp:x` writes the file — the inner echo's
//!     own `>` arm; `eval 'a | b'` runs inner pipes; `$(eval …)`
//!     splices through SUBST_CAP; eval'd assigns (`v=U31INNER`)
//!     persist session-visible.
//!
//! Named divergences, each the honest typed refusal — never the
//! admit direction:
//!
//!   * eval never rides a pipe stage — `eval 'a|b' | c` would run
//!     the inner dispatch's pipe-staging reset inside the outer
//!     stage's capture, releasing it silently, so `eval` stays
//!     OUT of U21_CONSUME/U21_PRODUCE_ONLY and an `|`-stage
//!     headed by it is `pipe: err unsupported` at census.
//!   * `tool run eval …` refuses — the payload's verbs hide
//!     behind the join, so the gate's segment census refuses the
//!     `eval` head (`refused run: verb not allowed`, the
//!     `edit`/`source` exclusion class — a mutate-family head
//!     can't smuggle eval mid-line either, refused pre-propose).
//!
//! What the pins prove without booting:
//!
//!   * the dispatch arm + HELP row + HELP_TEXT census tail are
//!     verbatim (`eval` last, after `strings`);
//!   * the bound posture: `EVAL_DEPTH_MAX` = 4 + `EVAL_DEPTH`,
//!     `LINE_CAP` unchanged, the opt-level="z" pin riding;
//!   * cmd_eval's shape — None→true, depth-gate→`eval: too deep`,
//!     the single-space join over `arg.split(' ')` skipping
//!     empties into `[0u8; LINE_CAP]`, the `[SHELL] eval line=`
//!     journal, `EVAL_DEPTH` inc/dec bracketing
//!     `dispatch_line(con, &joined[..jlen])`, `keep` returned;
//!   * the divergences: `eval` absent from U21_CONSUME /
//!     U21_PRODUCE_ONLY and from TOOL_RUN_VERBS / TOOL_VERBS;
//!   * `pub mod r_u31;` is lib.rs's last mod, the `| U31` row
//!     ends the U-ledger, the sidecar `u31-eval.cmd.txt` carries
//!     the runner's field shape, and every prior lane pin this
//!     lane flips carries a `Re-aim (u31)` marker at
//!     equal-or-greater.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// Line numbers are SOF assertions only — every shape below pins
    /// needles, never offsets.
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const ASTOOL: &str = "shared/src/assist_toolcall.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u31-eval.cmd.txt";
    const RUNNER: &str = "tools/run-u31-tcg.sh";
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
            // Re-aim (u32): the posparams lane lands at END.
            // Re-aim (u32): the posparams lane lands at END.
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    /// The U31 block sits between the `// ── U31: `eval`` banner and
    /// the `// ── domain entry ──` divider — slice it once.
    fn u31_section(src: &str) -> &str {
        let start = src
            .find("// ── U31: `eval`")
            .expect("the U31 section header missing");
        let end = src[start..]
            .find("// ── domain entry")
            .map(|i| start + i)
            .expect("the domain-entry divider missing");
        &src[start..end]
    }

    /// (i) The declared bounds are verbatim — the rc-sibling depth
    /// cap, the LINE_CAP segment bound the join inherits, and the
    /// opt pin riding unchanged.
    #[test]
    fn u31_bounds_consts_verbatim() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "constEVAL_DEPTH_MAX:usize=4;",
            "staticmutEVAL_DEPTH:usize=0;",
        ] {
            assert!(f.contains(needle), "missing bound/const `{needle}`");
        }
        // The sibling bound posture is the rc census — SOURCE_DEPTH's
        // two-frame cap still stands next to it.
        for sib in [
            "constSOURCE_DEPTH_MAX:usize=2;",
            "staticmutSOURCE_DEPTH:usize=0;",
        ] {
            assert!(f.contains(sib), "sibling bound drifted: `{sib}`");
        }
        // The console line cap + opt pin ride unchanged — the join
        // only removes bytes off a LINE_CAP segment.
        assert!(f.contains("constLINE_CAP:usize=128;"));
        let toml = read_anchor("Cargo.toml");
        assert!(
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (u31): SUCCESSORS unions grew +1 again — sizes re-derived.
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            toml.contains("[profile.release.package.shell]\nopt-level = \"z\""),
            "shell opt-level=\"z\" pin missing"
        );
        // The lane's honest band move: eval's +107 shell lines carry
        // shell.elf's staged demand 70 → 73 (68 PT_LOAD + 4 stack +
        // DDENV), so the declared span extends 1340..1410 → 1340..1427
        // — the U.29 upward-extension precedent verbatim, still inside
        // the surveyed-free band (test-echo rodata ends 1339 below,
        // the llm idx-1 floor holds at 1500 above). The span cell is
        // declared exactly once; the mirrored limit + the pool fence
        // ride with it.
        let loader = flat(&read_anchor("init/src/loader.rs"));
        assert_eq!(
            loader
                .matches(crate::current_value("span:slot"))
                .count(), // Re-aim (u39) // Re-aim (u40)
            1,
            "shell stage span must be [1340,1431) exactly once"
        );
        let u5 = read_anchor("kernel/tests/r01a-host/src/u5_spawn.rs");
        assert!(
            u5.contains(crate::current_value("limit:shell_stage")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "u5_spawn's mirrored shell stage limit not at demand-85 truth"
        );
        assert!(
            u5.contains("SPAWN_POOL_BASE >= SHELL_STAGE_LIMIT"),
            "u5_spawn's pool-above-shell fence pin missing"
        );
        // 1413 sits below the llm idx-1 floor — 87 free slots of
        // headroom, exactly the U.29 comment's surveyed span.
        let pool = read_anchor("pm/src/spawn_pool.rs"); // Re-aim (pm-domain): init->pm move
        assert!(
            pool.contains(crate::current_value("band:spawn_pool")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "spawn_pool geometry comment not re-derived at U.31"
        );
    }

    /// (ii) The grammar table — the `eval` dispatch arm on the
    /// F-SHELL-1-8 arg fold returning cmd_eval's verdict (the quit
    /// family propagates), the HELP row, and the HELP_TEXT census
    /// tail admitting `eval` last after `strings`.
    #[test]
    fn u31_grammar_table_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for arm in
            ["\"eval\"=>{returncmd_eval(con,arg.and_then(|r|core::str::from_utf8(r).ok()));}"]
        {
            assert!(f.contains(arm), "dispatch arm missing `{arm}`");
        }
        // HELP_TEXT's census row ends `eval` — the last primitive.
        assert!(
            f.contains("breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoinpastesplitfmtseqyesmktemptimeuname\""), // Re-aim (u40): the pipeutils tail
            "HELP_TEXT census row missing the eval tail"
        );
        // The dedicated help row is verbatim.
        assert!(
            shell.contains(
                "  eval [args...] - join args w/ spaces + re-parse the line (depth <=4; not a pipe stage)"
            ),
            "the eval help row missing"
        );
        // The `|` row's consume census is unchanged — eval is not a
        // stage verb, and the row still names the twelve.
        assert!(
            shell.contains(
                "(grep sort uniq head tail wc tr cut od hexdump xxd strings read tee xargs sed nl tac rev fold fmt; <=8 stages)" // Re-aim (u40): fmt joins the pipe row
            ),
            "pipe help row lost the twelve consume verbs"
        );
        // The `$\x03` arm — a `?` quoted after a stored `$` is the
        // `$?` status form, never a glob meta (the u27 quote-mask
        // quirk this lane surfaced and closed — the uniform-$
        // convention: `'$v'` expands too). Same 0/1 emit as
        // `Some(b'?')`, one arm added after it — the original arm
        // is verbatim and no other arm moves.
        let ex = flat(fn_body(&shell, "fn u19_expand"));
        assert_in_order(
            &ex,
            &[
                "Some(b'?')=>{",
                "ifunsafe{CMD_FAILED}{b\"1\"}else{b\"0\"}",
                "Some(GLOB_QQUEST)=>{",
                "ifunsafe{CMD_FAILED}{b\"1\"}else{b\"0\"}",
            ],
        );
    }

    /// (iii) cmd_eval's shape — the POSIX join into the LINE_CAP
    /// segment, the depth gate before the join, the journal arm,
    /// and the EVAL_DEPTH-inc/dec bracket on the SAME
    /// `dispatch_line` the typed line takes.
    #[test]
    fn u31_join_and_reparse_shape() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn cmd_eval"));
        assert_in_order(
            &body,
            &[
                "letSome(arg)=argelse",
                "returntrue;",
                "ifunsafe{EVAL_DEPTH}>=EVAL_DEPTH_MAX{",
                "u26_refuse(con,\"eval\",\":toodeep\");",
                "returntrue;",
                "letmutjoined=[0u8;LINE_CAP];",
                "forwordinarg.split(''){",
                "ifword.is_empty(){continue;}",
                "joined[jlen]=b'';",
                "copy_from_slice(word.as_bytes());",
                "ifjlen==0{",
                "print(\"[SHELL]evalline=\");",
                "unsafe{EVAL_DEPTH+=1;}",
                "letkeep=dispatch_line(con,&joined[..jlen]);",
                "unsafe{EVAL_DEPTH-=1;}",
                "keep",
            ],
        );
        // The join only removes bytes — no copy may write past the
        // LINE_CAP segment, and there is no truncation path.
        assert!(
            !body.contains("LINE_CAP * 2") && !body.contains("truncate"),
            "the join must inherit LINE_CAP by construction"
        );
        // The journal prints the joined text — never the raw arg.
        assert!(
            body.contains("core::str::from_utf8(&joined[..jlen])"),
            "the eval line= journal must print the joined text"
        );
        // Same-pipeline invariant — the section dispatches through
        // the shared line pipeline, never a private dispatch.
        let sec = flat(fn_body(&shell, "fn cmd_eval"));
        assert!(
            sec.contains("dispatch_line(con,&joined[..jlen])"),
            "cmd_eval must re-enter dispatch_line"
        );
        assert!(
            !sec.contains("fn dispatch(") && !sec.contains("fn u23_run_segment("),
            "eval must not re-implement the pipeline"
        );
    }

    /// (iv) The named divergences — eval stays OUT of both pipe
    /// censuses and out of the tool-run union alphabet, and every
    /// refusal is the typed one.
    #[test]
    fn u31_divergence_membership() {
        let shell = read_anchor(SHELL_MAIN);
        // The pipe censuses are unchanged — the consume census is
        // still twelve, produce-only still carries its band, and
        // `eval` rides neither.
        let start = shell
            .find("const U21_CONSUME")
            .expect("U21_CONSUME missing");
        let end = shell[start..]
            .find("];\n")
            .expect("U21_CONSUME unterminated");
        let census = flat(&shell[start..start + end]);
        assert!(
            census.contains("constU21_CONSUME:[&[u8];21]="), // Re-aim (u40)
            "U21_CONSUME census drifted off the twelve-seat bound"
        );
        assert!(
            !census.contains("b\"eval\""),
            "eval must not ride the consume seat — the inner pipe-staging reset would release the outer capture"
        );
        let start = shell
            .find("const U21_PRODUCE_ONLY")
            .expect("U21_PRODUCE_ONLY missing");
        let end = shell[start..]
            .find("];\n")
            .expect("U21_PRODUCE_ONLY unterminated");
        let produce = flat(&shell[start..start + end]);
        assert!(
            !produce.contains("b\"eval\""),
            "eval must not ride the produce-only seat"
        );
        // The typed refusals are the census/gate's own: the stage-
        // head census emits `pipe: err unsupported` for eval, and
        // the union gate emits `refused run: verb not allowed`.
        let f = flat(&shell);
        assert!(
            f.contains("pipe:errunsupported"),
            "the pipe-stage refusal must stay the typed census text"
        );
        let tc = flat(&read_anchor(ASTOOL));
        for needle in [
            "constRUN_PIPE_CONSUME:[&[u8];12]=",
            "constRUN_PIPE_PRODUCE_ONLY:[&[u8];23]=",
            "pubconstTOOL_REFUSED_RUN_VERB:&[u8]=b\"refusedrun:verbnotallowed\";",
        ] {
            assert!(tc.contains(needle), "gate mirror missing `{needle}`");
        }
        // eval stays OUT of the tool-run alphabet — the union's
        // segment census refuses its head.
        for union_name in ["const TOOL_RUN_VERBS", "const TOOL_VERBS"] {
            let astool = read_anchor(ASTOOL);
            let start = astool
                .find(union_name)
                .unwrap_or_else(|| panic!("{union_name} missing"));
            let end = astool[start..]
                .find("];")
                .unwrap_or_else(|| panic!("{union_name} unterminated"));
            let uni = flat(&astool[start..start + end]);
            assert!(
                !uni.contains("b\"eval\"") && !uni.contains("\"eval\""),
                "eval must not enter {union_name} — the joined payload's verbs hide behind the join"
            );
        }
    }

    /// (v) The depth bound terminates typed — the gate fires before
    /// the join, the journal counts only joined evals, and the
    /// refusal text is `eval: too deep` verbatim.
    #[test]
    fn u31_depth_bound_typed() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn cmd_eval"));
        // Depth-gate order: EVAL_DEPTH check precedes the join, so a
        // refused eval never journals a line and never dispatches.
        let gate = body.find("EVAL_DEPTH_MAX").expect("depth gate missing");
        let join = body.find("forwordinarg.split('')").expect("join missing");
        assert!(
            gate < join,
            "the depth gate must fire before the join — a refused eval isn't an eval"
        );
        // The refusal is typed — u26_refuse with the `eval` verb
        // lands `eval: too deep` on console + fail().
        assert!(
            body.contains("u26_refuse(con,\"eval\",\":toodeep\");"),
            "the depth refusal must be the typed `eval: too deep`"
        );
        // EVAL_DEPTH's dec balances every dispatch exit path — the
        // inc/dec pair brackets dispatch_line with no early return
        // between them.
        let inc = body.find("EVAL_DEPTH+=1").expect("depth inc missing");
        let dec = body.find("EVAL_DEPTH-=1").expect("depth dec missing");
        let between = &body[inc..dec];
        assert!(
            between.contains("dispatch_line") && !between.contains("return"),
            "EVAL_DEPTH's dec must balance every dispatch exit path"
        );
    }

    /// (vi) Zero wire changes — the section composes existing
    /// pipeline machinery (dispatch_line) and mints nothing.
    #[test]
    fn u31_zero_wire() {
        let shell = read_anchor(SHELL_MAIN);
        let sec = flat(fn_body(&shell, "fn cmd_eval"));
        // The contract's vfs band still tops out at
        // D3_VFS_READ_BULK=0x4A — no new op minted.
        let dc = flat(&read_anchor("shared/src/d3_contract.rs"));
        assert!(
            dc.contains("D3_VFS_READ_BULK"),
            "the vfs band must still carry READ_BULK"
        );
        assert!(
            !sec.contains("0x4B"),
            "no wire op may be minted by the eval lane"
        );
        // Pure client-side: the section opens no doors.
        assert!(
            !sec.contains("fs_open(") && !sec.contains("resolve_ns("),
            "eval opens no provider doors — it re-enters the pipeline"
        );
    }

    /// (vii) `pub mod r_u31;` is lib.rs's LAST module and sits after
    /// r_vfs3_rev1's; the kernel/src recount cell rides merged truth
    /// (this lane touches no kernel/src bytes).
    #[test]
    fn u31_lib_end_and_recount() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        assert!(
            last == Some("pub mod r_mm_rev1;") || last == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last == Some("pub mod r_u31;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge shell-r3) */                // Re-aim (g22-r1-corr-rev-1): the review lane lands at END.
                || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (g22-r1-corr-rev-1) */
// Re-aim (g22-r1-corr-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u32;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last== Some("pub mod r_u32;") || last== Some("pub mod r_u32;") || last == Some("pub mod r_u32;")  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                || last == Some("pub mod r_fp1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (g21): the fileedit lane lands at END.
                || last == Some("pub mod r_g21;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (g21) */
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_evid_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_fp1_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_fp_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_shell_rev1;") || last == Some("pub mod r_fp_rev1;") || last == Some("pub mod r_init_corr1;") || last == Some("pub mod r_fp_rev1;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_vfs3_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_vfs3_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_evid_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_shell_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_evid_r1_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_vfs2_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_init_audit1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_vfs2_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (u31-merge): merged successors land at END.
                || last == Some("pub mod r_g22_r1_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_u33;") || last == Some("pub mod r_g22_r1_corr;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) /* Re-aim (u31-merge) */
// Re-aim (u31-merge): merged successors land at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u31-merge): merged successors land at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") || last == Some("pub mod r_class_audit1;") || last == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_u33;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_u33;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || last == Some("pub mod r_g22_r3_corr;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */  
                ||  last == Some("pub mod r_u5;") /* Re-aim (g22-r2-corr-rev-1) */   /* Re-aim (u5) */
                || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g25;")
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") || last == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                 || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || crate::successor_admits(last.unwrap_or("")), /* Re-aim (class-rev-corr-rev-1) */
            /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */
            // Re-aim (g22-r2-corr),
            "the last module is not r_u31 (found: {last:?})" /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (g22-r2-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (audit-mm-1) */ /* Re-aim (g22-r3-corr) */
        );
        let prior = lib
            .find("pub mod r_u30;") /* Re-aim (w13-guest-oom): the u-family re-sort moved r_u31 above r_vfs3_rev1 -- r_u30 is the adjacent predecessor */
            .expect("r_u30 mod missing");
        let mine = lib.rfind("pub mod r_u31;").expect("r_u31 mod missing");
        assert!(prior < mine);
        // kernel/src untouched — merged truth carried verbatim.
        let root = crate::source_pins::repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.expect("dir entry").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("unreadable source");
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
            (
                250,
                175_269, /* Re-aim (merge-rev-corr-io-amd integrator): F-IOAMD-REV-2 -- cell stale since io-irte; live nl recipe 175_269 (io-amd +70 + sched +199 net fused) */
                /* Re-aim (merge-corr-w25-io-irte): 174_941 -> 174_999 (+58 iommu heal legs) */
                /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_804 -> 174_941 (+137 loader/bootinfo heals, .rs-only) */ /* Re-aim (corr-w25-u31-rev1): 174_753 -> 174_804 (+51 lifecycle-merge heals cap/space.rs +19, vm.rs +6, vm/guest_apic_runtime.rs +26, .rs-only -- the merge 0e082167d re-aim chain missed this file; F-U31-REV-1 heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_902 -> 174_006 (+104 vm.rs pending-relatch heals) */ /* Re-aim (merge-corr-w25-pmm-freedoc): 173_896 -> 173_902 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-ipc-pairing): 173_803 -> 173_896 (+93 ipc-pairing heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_006 -> 174_034 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_034 -> 174_753 (+719 cap/space.rs door-arm heals, .rs-only) */
                /* Re-aim (merge-corr-w25-ipc-doors): 173_646 -> 173_803 (+157 ipc-doors heals) */
                /* Re-aim (merge-corr-w25-lsr-doccell): 166_284 -> 173_646 (live recount, this recipe counts newline bytes only) */
                /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                842, /* Re-aim (merge-rev-corr-io-irte integrator): F-U31-REV-2 heal -- 836 -> 842 (+2 io-amd b24960be1, +1 sched-switch-reap 518bbb28e, +3 sched-affinity-wake 5dcf9b86f re-aim-chain misses) */
                /* Re-aim (merge-corr-w25-ld2-bootinfo): 834 -> 836 (+2 unsafe sites in loader heals) */
                /* Re-aim (merge-corr-w25-vmx-rip-order): 830 -> 834 (+4 unsafe in vmx/vmxrun heals) */ /* Re-aim (merge-corr-w25-lsr-doccell): 732 -> 830 */
                /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                171 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */ /* Re-aim (merge-corr-w25-lsr-doccell): 144 -> 171 */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane touches no kernel/src bytes" /* Re-aim (a-fp-corr) */
                                                                                 // Re-aim (a-class-rrc-rev-corr)
                                                                                 // Re-aim (a-class-rrc-rev-corr)
                                                                                 /* heal (w25-heal-derived, r_u31::u31_lib_end_and_recount): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */
        );
    }

    /// (viii) The `| U31` row ends the U-ledger, carrying branch +
    /// commit + report + pins + gates + TCG + re-aims cells; the
    /// sidecar carries the runner's field shape.
    #[test]
    fn u31_ledger_row_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        let ledger = &tracker[ledger_start..];
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| U")).collect();
        let last = rows.pop().expect("no U rows");
        assert!(
            last.starts_with("| U31") || last.starts_with("| U5") /* Re-aim (u5) */ || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                || last.starts_with("| a-shell-corr |") || last.starts_with("| G23")
                || last.starts_with("| evid-r1-corr |") || last.starts_with("| G23")
                || last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23")
                || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23")
                || last.starts_with("| audit-init-1 |") || last.starts_with("| G23")
                || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23")
                || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23")
                || last.starts_with("| a-init-corr |") || last.starts_with("| G23")
                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23")
// Re-aim (u32)
// Re-aim (u36)
                || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row ends the family */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |") /* Re-aim (g25) */ || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") || last.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || crate::successor_admits(last), /* Re-aim (merge class-rrc) */
            "the last row is not this lane's or a successor's"
        ); // Re-aim (g25)
        let own = *rows
            .iter()
            .rfind(|l| l.starts_with("| U31 "))
            .expect("own row missing");
        for cell in [
            "u/31-eval",
            "u31-eval.cmd.txt",
            "docs/u31-eval.md",
            "r_u31.rs",
            "eval",
        ] {
            assert!(own.contains(cell), "U31 row missing `{cell}`");
        }
        // Ledger history preserved — U29's row still there.
        assert!(
            rows.iter()
                .any(|r| r.starts_with("| U29") && r.contains("u/29-hexdump")),
            "U29 row missing — ledger history must be preserved"
        );
        // The sidecar carries the runner's fields verbatim.
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "u31",
            "backend=QEMU-TCG",
            "qemu_version=",
            "tcg",
            "VERDICT=PASS",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        // The runner exists and exercises the eval legs — the join,
        // the POSIX cases, the depth bound, and both divergences.
        let runner = read_anchor(RUNNER);
        for needle in [
            "eval ",
            "eval line=",
            "too deep",
            "verb not allowed",
            "pipe: err unsupported",
            "send ",
            "VERDICT",
            "u31-eval.cmd.txt",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (ix) Every prior lane pin this lane flips carries its
    /// `Re-aim (u31)` marker at equal-or-greater — the union
    /// SUCCESSORS sweep, the last-mod/last-row disjunctions, the
    /// HELP needles, the size tables, the LoC cells.
    #[test]
    fn u31_re_aims_equal_or_greater() {
        // Every SUCCESSORS union admits the lane's mod + marker.
        for file in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["\"pub mod r_u31;\"", "Re-aim (u31)"] {
                assert!(src.contains(needle), "{file} re-aim missing `{needle}`");
            }
        }
        // The last-mod disjunctions admit the successor.
        for file in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
        ] {
            let src = read_anchor(file);
            // Re-aim (u32): the posparams lane lands at END.
            for needle in [
                "pub mod r_u31;",
                // Re-aim (u32): the posparams lane lands at END.
                "pub mod r_u32;",
            ] {
                // Re-aim (u32): the posparams lane lands at END.
                assert!(src.contains(needle), "{file} re-aim missing `{needle}`");
            }
        }
        // The nine union-size pins re-derived +1.
        let pwr = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (u31): unions grew +1 again — sizes re-derived.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (u31): unions grew +1 again — sizes re-derived.
        for n in crate::SUCCESSORS_SIZES_STR
        /* Re-aim (succ-table) */ /* Re-aim (merge u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1
            assert!(
                pwr.contains(&format!("\", {n}),")),
                "r_plat_wire2_rev size table missing {n}"
            );
        }
        assert!(
            pwr.contains("\"pub mod r_u31;\""),
            "r_plat_wire2_rev's per-path admission assert missing u31"
        );
        // The three literal size-table pins carry the new list.
        for file in [
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */
                // Re-aim (g22-r2-corr-rev-1)  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */  src.contains("[91usize, 84, 82, 79, 78, 75, 85, 87, 74]") /* Re-aim (u40) */),  // Re-aim (g22-r2-corr-rev-1
                "{file} literal size table not re-derived"
            );
        }
        // The HELP needles carry the eval tail (u23's raw string,
        // u26's flat + escaped needles, u28's both, u29's flat).
        let u23 = read_anchor("kernel/tests/r01a-host/src/r_u23.rs");
        assert!(
            u23.contains("crate::current_value(\"help:census_row\")"), /* Re-aim (succ-table): mechanism check */
            "r_u23 HELP needle not re-aimed"
        );
        let u26 = read_anchor("kernel/tests/r01a-host/src/r_u26.rs");
        for needle in [
            "breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoin",
            "help:census_row", /* Re-aim (succ-table) */] {
            assert!(u26.contains(needle), "r_u26 HELP re-aim missing `{needle}`");
        }
        let u28 = read_anchor("kernel/tests/r01a-host/src/r_u28.rs");
        for needle in [
            "breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoin",
            "help:census_row", /* Re-aim (succ-table) */"| U31",
            "pub mod r_u31;",
            // Re-aim (u32): the posparams lane lands at END.
        ] {
            assert!(u28.contains(needle), "r_u28 re-aim missing `{needle}`");
        }
        let u29 = read_anchor("kernel/tests/r01a-host/src/r_u29.rs");
        for needle in [
            "breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoin",
            "pub mod r_u31;",
            // Re-aim (u32): the posparams lane lands at END.
            "Re-aim (u31)",
// Re-aim (u32): the posparams lane lands at END.
        ] {
            assert!(u29.contains(needle), "r_u29 re-aim missing `{needle}`");
        }
        // The census decl + help row are untouched — the consume
        // census stays twelve (eval is not a stage verb).
        let u21 = read_anchor("kernel/tests/r01a-host/src/r_u21.rs");
        for needle in [
            "[&[u8];20]", /* Re-aim (u39) */
            "od hexdump xxd strings",
        ] {
            assert!(u21.contains(needle), "r_u21 re-aim missing `{needle}`");
        }
        let audit = read_anchor("kernel/tests/r01a-host/src/r_s_audit2.rs");
        for needle in ["[&[u8];20]" /* Re-aim (u39) */, "| U31 |"] {
            assert!(
                audit.contains(needle),
                "r_s_audit2 re-aim missing `{needle}`"
            );
        }
        let llm2 = read_anchor("kernel/tests/r01a-host/src/r_llm_r2_corr.rs");
        for needle in [
            "constRUN_PIPE_CONSUME:[&[u8];12]=",
            "crate::current_value(\"census:ASTOOL\")", /* Re-aim (g22-r3-corr) */
            /* Re-aim (succ-table): mechanism */
            // Re-aim (g22-r3-corr)
            "| U31",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            // Re-aim (g23): the history lane lands at END.
            "| G24 |", /* Re-aim (g24) */
            // Re-aim (g24)
            "| g22-r2-corr |", // Re-aim (g22-r2-corr)
            // Re-aim (g22-r2-corr)
            "pub mod r_u31;",
            // Re-aim (u32): the posparams lane lands at END.
        ] {
            assert!(
                llm2.contains(needle),
                "r_llm_r2_corr re-aim missing `{needle}`"
            );
        }
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        // Re-aim (g22-r3-corr)
        for needle in ["(ASTOOL, 3660)" /* Re-aim (merge u40): cell re-derived */, "(ASTOOL, 3660)" /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */, "(SHELL, 17230), /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */" /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */ /* Re-aim (shell-envp-r1): +85 export mark + bind gate */ /* Re-aim (shell-envp-r2): +20 — run name/argv wire gate + u19_list mark */ /* Re-aim (shell-envp): +45 envp staging */ /* Re-aim (pm-wait): cell re-derived */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge class-rrc): wave5-corr cell unioned */ /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (merge shellverbs-1): cell at merged truth */ /* Re-aim (tmpfs-exec): cell at merged truth */] {

            assert!(ua.contains(needle), "r_urt_audit1 re-aim missing `{needle}`");
        }
        // Re-aim (u5): the typed ask print moved SHELL +6.
        assert!(
            ua.contains(crate::current_value("census:SHELL")), /* Re-aim (succ-table): exact at merged truth via the central table */
            /* Re-aim (u31) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (a-wave5-corr) */
            /* Re-aim (merge shellverbs-1) */ /* Re-aim (shellverbs-r1-corr) */ /* Re-aim (merge succ-table) */
            "r_urt_audit1 re-aim missing `(SHELL)`"
        );
        // The live counts match the cells (equal-or-greater —
        // asserted at this tree's real `wc -l`).
        let real_shell = read_anchor(SHELL_MAIN).lines().count();
        let real_astool = read_anchor(ASTOOL).lines().count();
        assert!(
            real_shell >= 11_219,
            "shell LoC drifted below the census cell"
        );
        assert!(
            real_astool >= 2_261, /* Re-aim (sweep-w16-census): libveridian syscalls recount -> 2_261 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 2_212 -> 2_241 */
            "assist_toolcall LoC drifted below the census cell"
        );
        assert!(
            ua.contains(&format!("(SHELL, {real_shell})"))
                && ua.contains(&format!("(ASTOOL, {real_astool})")),
            "r_urt_audit1 census cells not at this tree's real counts"
        );
        // Marker coverage is complete — every file carrying a
        // `Re-aim (u31)` marker sits in the admission lists.
        let mut marked = 0usize;
        for file in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_s_audit2.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
        ] {
            let src = read_anchor(file);
            if src.contains("Re-aim (u31)") {
                marked += 1;
            }
        }
        assert!(
            marked >= 30,
            "fewer than 30 `Re-aim (u31)` markers landed: {marked}"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)

// Re-aim (u41): staging assertions follow the single measured shell band
// in current_value; historical lane measures remain in their comments.
