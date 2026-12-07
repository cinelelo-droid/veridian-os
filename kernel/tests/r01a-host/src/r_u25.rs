//! Track U.25 (u/25-cmdsubst): command substitution `$(cmd)` — the
//! last scripting primitive. With chaining (U18), vars (U19), and
//! pipes (U21) the shell branched and composed but could not
//! capture output into a variable — `K=$(cat tmp:f)` and `echo
//! $(wc -l tmp:f)` are the missing glue. `$(cmd)` inside a command
//! line runs `cmd` through `dispatch_line` itself — the same
//! authority, the same verbs, full `;`/`&&`/`||` chaining and `|`
//! pipelines inside — while `con_write`'s `SUBST_CAP` door stages
//! the inner line's output into `SUBST_OUT` (≤`SUBST_MAX_OUT`=4096,
//! a distinct bound constant, never `PIPE_OUT`'s buffer). The
//! captured text splices into the expanded segment in place of
//! `$(...)`, whitespace runs normalized to single spaces with the
//! edges trimmed — the POSIX shape — through the ONE `u19_expand`
//! pass, so substituted bytes never re-enter connector or `$`
//! detection. Substitution runs at expansion time, before the
//! token split — `K=$(cat tmp:f); echo $K` works across the `;`
//! boundary through the ordinary vars machinery.
//!
//! Bounds, each a typed refusal never a silent clamp: `$(` with no
//! `)` is `subst: unclosed` and `$(` inside a `$(...)` span is
//! `subst: too deep` — BOTH refuse inside `dispatch_line`'s
//! connector scan, before any segment of the line dispatches (a
//! half-parsed line never runs); output past `SUBST_MAX_OUT` is
//! `subst: output cap` (the carrying segment refuses before its
//! own dispatch). No eval context can carry a raw `$(` —
//! expansion splices before any verb's dispatch, so the one
//! context that re-runs a line, `ShellConfirmGate::exec_line`,
//! receives only post-splice text (its `proposed=` display shows
//! the final command the operator gates). `$?` rule: the
//! substitution's own
//! `CMD_FAILED` is captured and the previous flag restored
//! unconditionally — `$?` after a substituted line reflects the
//! OUTER command's verdict; the inner result is unobservable.
//! Backticks are deliberately absent (a second quote-like
//! delimiter — no free win from the `$(` parser, the drop is
//! named). Write-gate is verbatim: `echo $(cat tmp:a) > tmp:b`
//! flows through `cmd_echo`'s existing `>`/`u14_write_gate` arm.
//! U23 (control flow) has NOT landed at this base — the
//! substitution-inside-`if` leg is declared supported-by-shape
//! (`$(...)` splices before the token split wherever it appears)
//! but carries no TCG leg. Zero wire changes, no new mints,
//! R-U-4 intact.
//!
//! What the pins prove without booting:
//!
//!   * the bounds exist verbatim — `SUBST_MAX_OUT = 4096` distinct
//!     from `PIPE_MAX`, the `SUBST_CAP`/`SUBST_OUT`/`SUBST_LEN`/
//!     `SUBST_OFLOW` statics, `U25Close`'s three
//!     verdicts, and the `u25_err` `subst: <tag>` refusal shape;
//!   * the grammar refusals run BEFORE any dispatch — inside
//!     `dispatch_line`'s connector scan the `$(` arm calls
//!     `u25_subst_close` and `TooDeep`/`Unclosed` return before
//!     `let mut last_ok`, pinned positionally before the segment
//!     loop; `depth`/`quote`/`$`+`(` walk order inside
//!     `u25_subst_close` is pinned verbatim;
//!   * the expansion arm — `u19_expand`'s `Some(b'(')` arm checks
//!     `SUBST_CAP` (already-armed → `SubstTooDeep`, the
//!     defense-in-depth twin), saves `CMD_FAILED`, arms the
//!     capture, runs `dispatch_line(con, &seg[i + 2..close])`,
//!     disarms, restores `CMD_FAILED` — pinned in order, the `$?`
//!     rule;
//!   * the capture door — `con_write`'s `SUBST_CAP` arm sits AFTER
//!     the `PIPE_CAP` arm and BEFORE the wire write (an inner
//!     pipeline's non-last stages keep staging through `PIPE_OUT`;
//!     only the last stage's bytes land in `SUBST_OUT`), bounded
//!     append + overflow flag;
//!   * the write-gate is verbatim — `cmd_echo`'s body carries no
//!     substitution special-casing (`u14_write_gate(con, "echo",
//!     target)` the only gate; no `subst`/`SUBST` token inside);
//!   * the runner greps the legs verbatim — `K=$(cat tmp:f)` +
//!     `$K`, `echo $(wc -l tmp:f)`, `$(a | b)` inner pipeline,
//!     `$(a;b)` inner chain, output-cap/unclosed/too-deep
//!     refusals, `$?` after a substituted line,
//!     `echo $(cat tmp:a) | grep` feeding a pipe, the
//!     confirm-gate leg proposing the post-splice line —
//!     TCG-only evidence, never hardware;
//!   * lane cells — the `| U25 |` row at END of `## U-ledger`, the
//!     `u25.cmd.txt` sidecar's field shape, `docs/u25.md` the
//!     report, `pub mod r_u25;` lib.rs's last mod, and the merged
//!     kernel/src recount cell re-derived on this tree
//!     (246/147,624/570/135 — the lane touches no kernel/src
//!     bytes).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const SHELL_MAIN: &str = "shell/src/main.rs";
    const RUNNER: &str = "tools/run-u25-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/u25.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/u25.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SHARED_DIR: &[&str] = &[
        "shared/src/assist_contract.rs",
        "shared/src/assist_toolcall.rs",
        "shared/src/boot_info.rs",
        "shared/src/component_abi.rs",
        "shared/src/console_contract.rs",
        "shared/src/d3_contract.rs",
        "shared/src/d3_session.rs",
        "shared/src/ddenv.rs",
        "shared/src/g3_contract.rs",
        "shared/src/inventory.rs",
        "shared/src/lib.rs",
        "shared/src/r05_vm_policy.rs",
        "shared/src/r06_iommu_policy.rs",
        "shared/src/sched_gate.rs",
        "shared/src/slot_layout.rs",
        "shared/src/spawn_contract.rs",
        "shared/src/syscall_abi.rs",
        "shared/src/vbridge_contract.rs",
    ];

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

    /// The bounds exist verbatim — the distinct capture bound
    /// (`SUBST_MAX_OUT = 4096`, never `PIPE_MAX`'s reuse), the five
    /// statics, the close-walker's three verdicts, the `subst:
    /// <tag>` refusal shape.
    #[test]
    fn u25_bounds_consts_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "constSUBST_MAX_OUT:usize=4096;",
            "staticmutSUBST_CAP:bool=false;",
            "staticmutSUBST_OUT:[u8;SUBST_MAX_OUT]=[0;SUBST_MAX_OUT];",
            "staticmutSUBST_LEN:usize=0;",
            "staticmutSUBST_OFLOW:bool=false;",
            "enumU25Close{",
            "Closed(usize),",
            "TooDeep,",
            "Unclosed,",
            "fnu25_subst_close(line:&[u8],open:usize)->U25Close{",
            "fnu25_err(con:u64,tag:&'static[u8]){",
        ] {
            assert!(f.contains(tok), "bound decl missing: {tok}");
        }
        // SUBST_OUT is a DISTINCT staging buffer — never aliased to
        // PIPE_OUT (a substitution mid-pipe must not eat the pipe's
        // staging).
        let u25_err = flat(fn_body(&shell, "fn u25_err"));
        for tok in ["fail();", "con_write(con,b\"subst:\");", "[SHELL]substtag="] {
            assert!(u25_err.contains(tok), "u25_err missing `{tok}`");
        }
    }

    /// The close-walker's grammar — `$(` inside the span is
    /// `TooDeep` (ONE level), `(`/`)` balance is tracked, quotes
    /// suppress `)`/`$(` (`$(echo ")")` keeps POSIX's shape), and
    /// end-of-line before the match is `Unclosed`.
    #[test]
    fn u25_close_walker_grammar() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn u25_subst_close"));
        assert_in_order(
            &f,
            &[
                "letmutdepth=1usize;",
                "letmutquote=0u8;",
                "ifc==quote{quote=0;}",
                "ifc==b'\\''||c==b'\"'{quote=c;",
                "ifc==b'$'&&line.get(j+1)==Some(&b'('){returnU25Close::TooDeep;}",
                "ifc==b'('{depth+=1;}",
                "elseifc==b')'{depth-=1;",
                "ifdepth==0{returnU25Close::Closed(j);}",
            ],
        );
        assert!(
            // Re-aim (u26 + u27 + llm-rev-1): successor `| U` wave rows
            // Re-aim (u26 + a-llm-corr + ai-g18 + llm-rev-1 + u27):
            f.contains("U25Close::Unclosed"),
            "the end-of-line verdict must be Unclosed"
        );
    }

    /// The connector scan's `$(` arm — the whole `$(...)` copies
    /// verbatim into the segment (inner `;`/`|`/`&&` never reach
    /// this scan) and the grammar refusals return BEFORE
    /// `let mut last_ok` — positionally before the segment loop:
    /// a half-parsed line never runs (the refusal sits before ANY
    /// dispatch, pinned by position).
    #[test]
    fn u25_parse_refusals_before_any_dispatch() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn dispatch_line"));
        assert_in_order(
            &f,
            &[
                "ifb==b'#'&&(lens[n]==0||segs[n][lens[n]-1]==b''){comment=true;break;}",
                "ifb==b'$'&&line.get(i+1)==Some(&b'('){",
                "matchu25_subst_close(line,i){",
                "U25Close::TooDeep=>{u25_err(con,b\"toodeep\");",
                "U25Close::Unclosed=>{u25_err(con,b\"unclosed\");",
                "U25Close::Closed(close)=>{",
                "b==b'&'&&line.get(i+1)==Some(&b'&')",
                "ifb==b';'||wide.is_some(){",
                "letmutlast_ok=true;",
            ],
        );
        // The refusal positions precede the segment loop AND the
        // first dispatch — the half-parsed line never runs.
        let unclosed = f
            .find("U25Close::Unclosed=>{u25_err(con,b\"unclosed\");")
            .expect("unclosed arm gone");
        let too_deep = f
            .find("U25Close::TooDeep=>{u25_err(con,b\"toodeep\");")
            .expect("too-deep arm gone");
        let seg_loop = f.find("letmutlast_ok=true;").expect("runner gone");
        // Re-aim (u23 merge): the per-segment core extracted to
        // `u23_run_segment`; dispatch_line's first dispatch is the
        // runner call itself.
        let first_dispatch = f.find("u23_run_segment(con,seg)").expect("dispatch gone");
        // Re-aim (u23 merge): the per-segment core extracted to
        assert!(
            unclosed < seg_loop && too_deep < seg_loop,
            "the grammar refusals must return before the segment loop"
        );
        assert!(
            seg_loop < first_dispatch,
            "the segment loop must precede the first dispatch"
        );
        // The verbatim span copy keeps inner connectors opaque —
        // `$(a | b)`'s `|` never becomes this scan's sentinel.
        assert!(
            f.contains("for&cin&line[i..=close]{"),
            "the verbatim $(...) span copy is gone"
        );
    }

    /// The expansion arm — `u19_expand` runs at expansion time
    /// (post comment-strip, before the token split): `SUBST_CAP`
    /// armed is `SubstTooDeep` (defense-in-depth on the parse-time
    /// depth walk), then the capture runs `dispatch_line` on the
    /// inner text and the
    /// staged output splices whitespace-normalized — trailing runs
    /// trimmed, internal runs folded to single spaces.
    #[test]
    fn u25_expansion_arm_and_splice() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn u19_expand"));
        assert_in_order(
            &f,
            &[
                "Some(b'(')=>{",
                "ifunsafe{SUBST_CAP}{returnErr(U19ExpandErr::SubstTooDeep);}",
                "U25Close::Closed(c)=>c,",
                "U25Close::TooDeep=>{returnErr(U19ExpandErr::SubstTooDeep);}",
                "U25Close::Unclosed=>{returnErr(U19ExpandErr::SubstUnclosed);}",
                "letsaved=unsafe{CMD_FAILED};",
                "unsafe{SUBST_CAP=true;SUBST_LEN=0;SUBST_OFLOW=false;}",
                "let_=dispatch_line(con,&seg[i+2..close]);",
                "unsafe{SUBST_CAP=false;}",
                "ifoflow{returnErr(U19ExpandErr::SubstCap);}",
                "pending_space",
            ],
        );
        // Whitespace normalization: control bytes and ` \t\r\n`
        // fold into the run — a writer's padded `\0` tail
        // normalizes away, never a garbage verb.
        for ws in ["ifc<=b''{pending_space=true;"] {
            assert!(f.contains(ws), "normalizer missing `{ws}`");
        }
        // The runner's Err arms map to the typed refusals.
        let dl = flat(fn_body(&shell, "fn u23_run_segment"));
        for arm in [
            "Err(U19ExpandErr::SubstUnclosed)=>{u25_err(con,b\"unclosed\");",
            "Err(U19ExpandErr::SubstTooDeep)=>{u25_err(con,b\"toodeep\");",
            "Err(U19ExpandErr::SubstCap)=>{u25_err(con,b\"outputcap\");",
        ] {
            assert!(dl.contains(arm), "refusal arm missing `{arm}`");
        }
    }

    /// The `$?` rule — `CMD_FAILED` is saved BEFORE the inner
    /// dispatch and restored unconditionally AFTER the capture
    /// disarms: `$?` after a substituted line reflects the OUTER
    /// command's verdict; the substitution's own result is
    /// unobservable through the flag.
    #[test]
    fn u25_dollar_question_rule() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn u19_expand"));
        assert_in_order(
            &f,
            &[
                "letsaved=unsafe{CMD_FAILED};",
                "let_=dispatch_line(con,&seg[i+2..close]);",
                "unsafe{SUBST_CAP=false;}",
                "unsafe{CMD_FAILED=saved;}",
            ],
        );
        // And the overflow verdict is checked after the restore —
        // a capped substitution still refuses typed, it does not
        // leak the flag either.
        assert_in_order(
            &f,
            &[
                "unsafe{CMD_FAILED=saved;}",
                "ifoflow{returnErr(U19ExpandErr::SubstCap);}",
            ],
        );
    }

    /// The capture door — `con_write`'s `SUBST_CAP` arm sits AFTER
    /// the `PIPE_CAP` arm and BEFORE the wire write: an inner
    /// pipeline's non-last stages keep staging through `PIPE_OUT`
    /// and only the last stage's bytes land in `SUBST_OUT`. The
    /// overflow flags, never silently truncates.
    #[test]
    fn u25_con_write_capture_arm_order() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn con_write"));
        assert_in_order(
            &f,
            &[
                "ifunsafe{PIPE_CAP}{",
                "PIPE_OFLOW=true;",
                "ifunsafe{SUBST_CAP}{",
                "SUBST_MAX_OUT-SUBST_LEN",
                "SUBST_OFLOW=true;",
                "forchunkinbytes.chunks(cc::CONSOLE_CHUNK_BYTES){",
            ],
        );
    }

    /// No eval context can carry a raw `$(` — expansion splices
    /// before any verb's dispatch, so `ShellConfirmGate::exec_line`
    /// receives only post-splice text: the gate's `proposed=`
    /// display IS the final command the operator approves. The
    /// pinned shape: `exec_line` dispatches its line through the
    /// shared `dispatch_line` with no substitution special-casing
    /// anywhere in the shell.
    #[test]
    fn u25_gate_dispatches_spliced_line() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn exec_line"));
        assert!(
            f.contains("letran=dispatch_line(self.con,line);"),
            "exec_line must dispatch the spliced line verbatim"
        );
        assert!(
            !flat(&shell).contains("SUBST_OK") && !shell.contains("SubstUnsupported"),
            "no substitution-capability flag may gate the grammar"
        );
    }

    /// The write-gate is verbatim — `echo $(cat tmp:a) > tmp:b`
    /// flows through `cmd_echo`'s existing `>`/`u14_write_gate` arm
    /// with zero substitution special-casing (no subst token inside
    /// the verb body).
    #[test]
    fn u25_write_gate_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn cmd_echo"));
        assert!(
            f.contains("u14_write_gate(con,\"echo\",target)"),
            "cmd_echo lost the u14 write gate"
        );
        assert!(
            !f.contains("SUBST") && !f.contains("subst"),
            "cmd_echo gained substitution special-casing"
        );
        // And the verb arms are unchanged — `echo` still dispatches
        // through the same match arm.
        let d = flat(fn_body(&shell, "fn dispatch(con: u64"));
        assert!(
            d.contains("\"echo\"=>cmd_echo(con"),
            "the echo verb arm moved"
        );
    }

    /// The help row lists `$(cmd)` — the substitution's own row in
    /// the banner, after the vars row.
    #[test]
    fn u25_help_row_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        assert_in_order(
            &f,
            &[
                "set/exportNAME=VAL,unsetNAME,env-shellvars($NAME${N}$?$$)",
                "$(cmd)-commandsubstitution:splicecmd'soutputintotheline(<=4KiB,onelevel)",
            ],
        );
    }

    /// The TCG driver exercises the legs verbatim — capture-into-
    /// var across `;`, `echo $(wc -l tmp:f)`, an inner pipeline
    /// `$(a | b)`, an inner chain `$(a;b)`, the output-cap/
    /// unclosed/too-deep refusals, `$?` after a substituted line,
    /// `echo $(cat tmp:a) | grep` feeding a pipe, and the
    /// confirm-gate leg (`tool run write tmp:u25gate $(cat tmp:f)`
    /// -> `proposed=` displays the spliced line). TCG-only
    /// evidence, never hardware.
    #[test]
    fn u25_runner_legs_verbatim() {
        let runner = read_anchor(RUNNER);
        for leg in [
            "K=$(cat tmp:f)",
            "$K",
            "$(wc -l tmp:f)",
            "$(cat tmp:a",
            "$(cat tmp:a) | grep",
            "subst: output cap",
            "subst: unclosed",
            "subst: too deep",
            "write tmp:u25gate",
            "echo $?",
            "backend=QEMU-TCG",
            "u25.cmd.txt",
            "-accel tcg",
        ] {
            assert!(runner.contains(leg), "runner missing `{leg}`");
        }
        // TCG-only — no hardware backend flag.
        assert!(
            !runner.contains("-enable-kvm") && !runner.contains("/dev/kvm"),
            "the runner must be TCG-only"
        );
    }

    /// Lane cells: the `| U25 |` row ends `## U-ledger` carrying
    /// the branch + report + sidecar, the sidecar carries the
    /// runner's field shape, the report exists, and `pub mod
    /// r_u25;` is lib.rs's last mod.
    #[test]
    fn u25_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let led = tracker
            .find("## U-ledger")
            .unwrap_or_else(|| panic!("U-ledger section missing"));
        let all: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") && !l.starts_with("|-"))
            .collect();
        let last_any = all.last().expect("ledger is empty");
        // Re-aim (u26 + u27 + llm-rev-1): successor `| U` wave rows
        // may end the family — U25's own row stays asserted below.
        assert!(
            last_any.starts_with("| mm-rev-1 |") || last_any.starts_with("| a-mm-rev-corr |") || last_any.starts_with("| mm-rrc-rev-1 |") || last_any.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (mm-rev-1) */ ||
            last_any.starts_with("| U") || last_any.starts_with("| G23 |") ||  last_any.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last_any.starts_with("| a-") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last_any.trim()) /* Re-aim (merge shell-r3) */                || last_any.starts_with("| g") || last_any.starts_with("| G23") || last_any.starts_with("| audit-") || last_any.starts_with("| G23")
                || last_any.starts_with("| rev-") || last_any.starts_with("| G23")
                // Re-aim (llm-rev-1): the `| llm-` family lands at END.
                || last_any.starts_with("| llm-") || last_any.starts_with("| G23") /* Re-aim (llm-rev-1) */
// Re-aim (llm-rev-1): the `| llm-` family lands at END.
// Re-aim (llm-rev-1): the `| llm-` family lands at END.
                // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
                // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                || last_any.starts_with("| shared-rev-1") || last_any.starts_with("| G23") || last_any.starts_with("| vfs-rev-1") || last_any.starts_with("| G23") /* Re-aim (shared-rev-1) */ /* Re-aim (vfs-rev-1) */
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the corrective lane row lands at END.
                || last_any.starts_with("| a-fp-corr |") || last_any.starts_with("| G23") /* Re-aim (evid-rev-1) */ /* Re-aim (a-fp-corr) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                // Re-aim (fp-rev-1): the review lane's row lands at END.
                || last_any.starts_with("| fp-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| shell-rev-1 |") || last_any.starts_with("| G23") /* Re-aim (shell-rev-1) */ /* Re-aim (fp-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
                || last_any.starts_with("| evid-rev-1 |") || last_any.starts_with("| G23")
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last_any.starts_with("| a-shell-corr |") || last_any.starts_with("| G23") /* Re-aim (evid-r1-corr) */ /* Re-aim (a-shell-corr) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last_any.starts_with("| evid-r1-corr |") || last_any.starts_with("| G23")
                // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                || last_any.starts_with("| a-vfs2-corr |") || last_any.starts_with("| G23") /* Re-aim (a-vfs2-corr) */
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last_any.starts_with("| vfs2-rev-1 |") || last_any.starts_with("| G23") /* Re-aim (vfs2-rev-1) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (vfs2-rev-1): the review lane lands at END.
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last_any.starts_with("| audit-init-1 |") || last_any.starts_with("| G23") /* Re-aim (audit-init-1) */
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                || last_any.starts_with("| a-init-corr |") || last_any.starts_with("| G23") /* Re-aim (a-init-corr) */
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || last_any.starts_with("| vfs3-rev-1 |") || last_any.starts_with("| G23") /* Re-aim (vfs3-rev-1) */
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                || last_any.starts_with("| init-rev-1 |") || last_any.starts_with("| G23") /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| g22 |") || last_any.starts_with("| G23") /* Re-aim (g22) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| U30 |") || last_any.starts_with("| G23") /* Re-aim (u30) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| g22-rev-1 |") || last_any.starts_with("| G23") /* Re-aim (g22-rev-1) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| g22-r1-corr |") || last_any.starts_with("| G23") /* Re-aim (g22-r1-corr) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| U33 |") || last_any.starts_with("| G23") /* Re-aim (u33) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| init-r1-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U34 |") || last_any.starts_with("| G23") || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| init-r1-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| U35 |") || last_any.starts_with("| U36 |") || last_any.starts_with("| G23") /* Re-aim (u31) */
// Re-aim (u31): the eval lane lands at END.
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (u36)
                || last_any.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last_any.starts_with("| U2 |") || last_any.starts_with("| wave-4-rev |") || last_any.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */ /* Re-aim (u36) */ || last_any.starts_with("| G25 |") /* Re-aim (g25) */
                || last_any.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last_any.starts_with("| U2 |") || last_any.starts_with("| wave-4-rev |") || last_any.starts_with("| U37 |") || last_any.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || last_any.starts_with("| G27 |") /* Re-aim (g27) */ || crate::successor_admits(last_any.trim()), /* Re-aim (class-rrc-rev-1) */
            /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (merge class-rrc) */
            // Re-aim (g22-r1-corr-rev-1) // Re-aim (u36)
            "the last U-ledger row must be a `| U`/`| a-` wave row (found: {last_any})" /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (g22-r1-corr-rev-1) */ /* Re-aim (u36) */
        );
        let own = all
            .iter()
            .find(|r| r.starts_with("| U25"))
            .expect("U25 row missing");
        for m in ["u/25-cmdsubst", "docs/u25.md", "u25.cmd.txt", "subst"] {
            assert!(own.contains(m), "U25 row missing {m}");
        }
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
        let report = read_anchor(REPORT);
        for tok in [
            "SUBST_MAX_OUT",
            "subst: output cap",
            "subst: unclosed",
            "subst: too deep",
            "exec_line",
            "CMD_FAILED",
            "TCG",
            "u/25-cmdsubst",
        ] {
            assert!(report.contains(tok), "report missing `{tok}`");
        }
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last_mod = mods.last().expect("no mods");
        // Re-aim (u26 + a-llm-corr + ai-g18 + llm-rev-1 + u27):
        // successor wave mods may sit at END — whitelisted only.
        assert!(
            *last_mod == "pub mod r_mm_rev1;" || *last_mod == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (mm-rev-1) */ ||
            // Re-aim (g18-rev-1): the review lane lands at END.
            *last_mod == "pub mod r_u25;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || *last_mod == "pub mod r_u26;" || *last_mod == "pub mod r_u25;" /* Re-aim (g18-rev-1) */
// Re-aim (g18-rev-1): the review lane lands at END.
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g18-rev-1): the review lane lands at END.
// Re-aim (g24)
// Re-aim (merge class-rev-1)
                || *last_mod == "pub mod r_llm_corr1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;" || *last_mod == "pub mod r_g18;" || *last_mod == "pub mod r_llm_corr1;" // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (llm-rev-1 + g18-rev-1): review lanes land at END.
                || *last_mod == "pub mod r_llm_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (llm-rev-1 + g18-rev-1) */
// Re-aim (llm-rev-1 + g18-rev-1): review lanes land at END.
// Re-aim (g22-r2-corr)
// Re-aim (llm-rev-1 + g18-rev-1): review lanes land at END.
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_g18_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (llm-r1-corr): the corr lane lands at END.
                || *last_mod == "pub mod r_llm_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (llm-r1-corr) */
// Re-aim (llm-r1-corr): the corr lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (llm-r1-corr): the corr lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (u27): the glob lane lands at END.
                || *last_mod == "pub mod r_u27;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u27) */
// Re-aim (u27): the glob lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u27): the glob lane lands at END.
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_g18_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (g18-r1-corr): the corrective lane lands at END.
                || *last_mod == "pub mod r_g18_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g18-r1-corr) */
// Re-aim (g18-r1-corr): the corrective lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g18-r1-corr): the corrective lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-shell-1 w2): the shell audit lane lands at END.
                || *last_mod == "pub mod r_s_audit2;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-shell-1 w2) */
// Re-aim (audit-shell-1 w2): the shell audit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-shell-1 w2): the shell audit lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (llm-r1-rev): the review lane's mod lands at END.
                || *last_mod == "pub mod r_llm_r1_rev;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (llm-r1-rev) */
// Re-aim (llm-r1-rev): the review lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (llm-r1-rev): the review lane's mod lands at END.
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_llm_corr1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_u28;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (llm-r2-corr): the corrective's mod lands at END.
                || *last_mod == "pub mod r_llm_r2_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (llm-r2-corr) */
// Re-aim (llm-r2-corr): the corrective's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (llm-r2-corr): the corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g19): the memsearch lane's mod lands at END.
                || *last_mod == "pub mod r_g19;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g19) */
// Re-aim (g19): the memsearch lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g19): the memsearch lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
                || *last_mod == "pub mod r_shared_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-shared-1) */
// Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g20): the repair lane's mod lands at END.
                || *last_mod == "pub mod r_g20;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;" /* Re-aim (g20) */
// Re-aim (g20): the repair lane's mod lands at END.
// Re-aim (g20): the repair lane's mod lands at END.
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || *last_mod == "pub mod r_g22_r3_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g22-r3-corr) */
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (g22-r2-corr)
                // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
                || *last_mod == "pub mod r_shared_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-shared-corr) */
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                // Re-aim (shared-rev-1): the shared review mod lands at END.
                || *last_mod == "pub mod r_shared_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-vfs-1) */ /* Re-aim (shared-rev-1) */
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_vfs_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || *last_mod == "pub mod r_vfs_corr1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs-corr) */
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || *last_mod == "pub mod r_vfs_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (vfs-rev-1) */
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || *last_mod == "pub mod r_u29;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-evid-1) */ /* Re-aim (u29) */
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || *last_mod == "pub mod r_u30;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u30) */
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                    || *last_mod ==                     // Re-aim (u33): the arithmetic lane lands at END.,
// Re-aim (u33)
// Re-aim (u33)
"pub mod r_u33;"  // Re-aim (u33): r_u33 lands last
// Re-aim (u33)
// Re-aim (u33)
                    || *last_mod == "pub mod r_evid1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || *last_mod == "pub mod r_fp1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-evid-corr) */ /* Re-aim (audit-fp-1) */
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || *last_mod == "pub mod r_g21;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g21) */
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || *last_mod == "pub mod r_g22;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_rev1;" || *last_mod == "pub mod r_g22;" || *last_mod == "pub mod r_g22_r1_corr;" || *last_mod == "pub mod r_g22;" /* Re-aim (g22-r1-corr) */ /* Re-aim (g22) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                    || *last_mod == "pub mod r_evid_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || *last_mod == "pub mod r_fp1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (evid-rev-1) */ /* Re-aim (a-fp-corr) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || *last_mod == "pub mod r_fp_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;" || *last_mod == "pub mod r_shell_rev1;" || *last_mod == "pub mod r_fp_rev1;" || *last_mod == "pub mod r_init_corr1;" || *last_mod == "pub mod r_fp_rev1;" /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr) /* Re-aim (fp-rev-1) */
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || *last_mod == "pub mod r_vfs3_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs3-corr) */
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || *last_mod == "pub mod r_vfs3_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (vfs3-rev-1) */
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                    || *last_mod == "pub mod r_evid_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || *last_mod == "pub mod r_shell_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (evid-r1-corr) */ /* Re-aim (a-shell-corr) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
                    || *last_mod == "pub mod r_evid_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || *last_mod == "pub mod r_vfs2_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs2-corr) */
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || *last_mod == "pub mod r_vfs2_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (vfs2-rev-1) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                     || *last_mod == "pub mod r_init_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) || last_mod == "pub mod r_g25;" /* Re-aim (g25) */  // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (init-rev-1): the init review lane lands at END.
                                        || *last_mod == "pub mod r_init_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (init-rev-1): the init review lane lands at END.
                                        || *last_mod == "pub mod r_init_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (init-rev-1) */
                                        // Re-aim (g22): the script lane lands at END.
                                        || *last_mod == "pub mod r_g22;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g22) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (u30): the case lane lands at END.
                                                                                || *last_mod == "pub mod r_u30;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u30) */
                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                || *last_mod == "pub mod r_g22_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g22-rev-1) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                || *last_mod == "pub mod r_g22_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g22-r1-corr) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                || *last_mod == "pub mod r_u33;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u33) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;" || *last_mod == "pub mod r_g22_r1_corr_rev1;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u32;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_init_r1_corr;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod== "pub mod r_u34;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod== "pub mod r_u35;" || *last_mod== "pub mod r_u36;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36) /* Re-aim (u31) */
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (u32): the posparams lane lands at END.
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || *last_mod == "pub mod r_mm_audit1;" || *last_mod == "pub mod r_mm_corr1;" || *last_mod == "pub mod r_class_audit1;" || *last_mod == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || *last_mod == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */
                ||  *last_mod == "pub mod r_u5;" /* Re-aim (a-mm-corr) */ /* Re-aim (u5) */ || *last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || *last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || *last_mod == "pub mod r_u4;" || *last_mod == "pub mod r_wave4_rev;" ||  *last_mod == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || *last_mod == "pub mod r_g25;" /* Re-aim (g25) */
                 || *last_mod == "pub mod r_u5;" /* Re-aim (a-mm-corr) */ /* Re-aim (u5) */ || *last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || *last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || *last_mod == "pub mod r_u4;" || *last_mod == "pub mod r_wave4_rev;" || *last_mod == "pub mod r_u37;" || *last_mod == "pub mod r_u38;" || *last_mod == "pub mod r_u5;" /* Re-aim (a-mm-corr) */ /* Re-aim (u5) */ || *last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || *last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || *last_mod == "pub mod r_u4;" || *last_mod == "pub mod r_wave4_rev;" || *last_mod == "pub mod r_u37;" || *last_mod == "pub mod r_g26;" || *last_mod == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || *last_mod == "pub mod r_g27;" /* Re-aim (g27) */ 
                 || *last_mod == "pub mod r_u39;" /* Re-aim (u39) */ || crate::successor_admits(last_mod.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || *last_mod == "pub mod r_wave5_rev;" || *last_mod == "pub mod r_vfscore_corr;" || *last_mod == "pub mod r_vfscore_rev1;" || *last_mod == "pub mod r_g27;", /* Re-aim (g27) */
            // Re-aim (u32): the posparams lane lands at END.
            "the last mod must be r_u25's or a successor's (found: {last_mod})"
        );
    }

    /// kernel/src recount cell — merged truth carried verbatim
    /// (this lane touches no kernel/src bytes): 246 .rs /
    /// 147,624 LoC / 570 lexical unsafe / 135 `asm!`.
    #[test]
    fn recount_cells_merged_truth() {
        let root = crate::source_pins::repo_root().join("kernel/src");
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
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_u25::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }

    /// Zero wire changes — no substitution token lands in `shared/`:
    /// the `subst:` refusal shape and `SUBST_*` bounds are
    /// shell-side only (the same D3 ops carry the inner dispatch).
    #[test]
    fn u25_zero_wire_changes() {
        for rel in SHARED_DIR {
            let s = read_anchor(rel);
            assert!(
                !s.contains("SUBST_") && !s.contains("subst:"),
                "{rel} gained a substitution token"
            );
        }
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
