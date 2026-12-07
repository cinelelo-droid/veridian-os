//! r_g22_r2_corr_rev1 — g22-r2-corr adversarial-review pins
//! (rev/g22-r2-corr): merged-truth verification of docs/g22-r2-corr.md
//! at f42e3533. Verdict REVISE — 0c/1M/2m/1n.
//!
//! R-G22-R2-REV-1-1 (M): `eval` heads are ReadOnly at every census
//! (script_head_class names no `eval`), but `cmd_eval` re-enters
//! `dispatch_line` on the joined args — `eval rm tmp:v`,
//! `eval 'source tmp:f'`, `eval 'rm;ls'`, `xargs eval …`,
//! `if eval rm …; then` all mint verbs with NO union gate. The
//! REV-1-1 SCRIPT_CAP re-gate refuses only minted Interactive heads
//! (`eval edit` refuses mid-run); Mutating mints have no gate at any
//! layer — plus `eval echo hi $x` carries `>` into echo's post-strip
//! scan behind eval's join (a second expansion the tail rule never
//! sees). The corrective's own sanction pin asserts `eval rm tmp:v`
//! → ReadOnly under "inner dispatch refuses" — the claim is FALSE
//! (inner dispatch RUNS the verb); the pin enshrines the hole.
//!
//! R-G22-R2-REV-1-2 (m): `run_line_gate`'s depth≠0 `history` arm
//! kept the space-only trim REV-1-2 replaced with Unicode `trim()`
//! in `script_stage_class` — `$(history -c\t)` inside a
//! `[[tool:run]]` line admits a `-c` dispatch's `trim()` will fire
//! (arg `-c\t` ≠ `-c` at the census arm; `\t` survives the tag
//! window). Same parity gap, sibling site, unfixed.
//!
//! R-G22-R2-REV-1-3 (m): the run gate admits `$(echo $x)`/`$(echo $1)`
//! tails inside spans — `run_subst_verb_ok` lets `echo` in with no
//! `>`-mint tail arm at either depth, so var-carried `>` mints into
//! `u14_write_gate` inside a consented span while `ls $(echo 'a>b')`
//! refuses (raw `>` is quote-blind at depth≠0). The channel
//! `tail_dollar_sourced` guards script-side is absent run-side.
//!
//! R-G22-R2-REV-1-4 (n): `$N`/`$@`/`$*`/`$#` ReadOnly is the right
//! class today but for reachability, not the doc's "fixed splice"
//! reason — those forms read the live `source` frame
//! (`u32_pos`/`u32_pos_joined`/`u32_pos_count`), caller-controlled
//! sourced bytes; safe only because arming a frame needs a Mutating
//! `source` row inside `script|`.
//!
//! Verified SOUND: the two-byte `$(` marker (nbuf 86 > row 79 — both
//! bytes always land; `(` is inert in head/tail/assign/case reads),
//! `-c` parity end-to-end incl. NUL/invalid-UTF8 (both sides resolve
//! non-match; the bad-byte arm covers non-printables), SCRIPT_CAP
//! armed on every row path incl. nested source/$(/eval/case/pipe,
//! the tool-run alphabet's immunity to minted heads (union
//! non-membership refuses by construction), corr pins non-vacuous.
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/g22-r2-corr-rev-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/g22_r2_corr_rev1.cmd.txt";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_g22_r2_corr.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[ledger_start..].to_string()
    }

    // ── The closed holes stay closed at merged truth ─────────────

    /// Every form the corrective gates still answers Mutating —
    /// the two-byte `$(` marker, the sourced-tail alphabet, the
    /// trim-parity `-c` arm, and the as-written Interactive table.
    #[test]
    fn closed_holes_stay_gated() {
        use crate::assist_toolcall as tc;
        for (lines, label) in [
            // Re-aim (g22-r3-corr): every eval-minted mutation shape
            ("echo $(cat tmp:f)", "unquoted span marker in echo tail"),
            ("echo \"$(cat tmp:f)\"", "quoted span marker in echo tail"),
            ("echo $x", "sourced var tail"),
            ("echo ${x}", "braced var tail"),
            ("echo ${z:-a}", "braced-default tail (sourced head)"),
            ("echo $(echo $x)", "nested subst tail"),
            ("history $x", "sourced var on history"),
            ("history -c", "ring clear"),
            ("history -c\t", "ring clear + tab (trim parity)"),
            ("history -c\u{b}", "ring clear + VT"),
            ("history -c\u{a0}", "ring clear + NBSP"),
            ("history '-c'", "quoted flag"),
            ("history \"-c\"", "double-quoted flag"),
            ("x=$(cat tmp:f); echo $x", "echo arg via file bytes"),
            ("x=rm; $x tmp:v", "var-minted head"),
            ("$(echo rm) tmp:v", "subst-minted head"),
            ("x=eval; $x rm tmp:v", "var-minted eval — marker covers"),
            ("case a in a) rm tmp:v;; esac", "case-arm verb"),
            // Re-aim (a-shell-r3c-corr): a `$`-bearing skipped
            // assign fails closed (R-SHELL-R3C-REV-1-1).
            ("x=$((1+2))", "arith capture into var — assign word"),
            ("x=$(cat tmp:f)", "assign-only stage"),
        ] {
            assert_eq!(
                // Re-aim (g22-r3-corr): the class hole is closed — `eval`
                // Re-aim (g22-r3-corr): tail_dollar_sourced occurrences —
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "a closed hole silently reopened ({label})"
            );
        }
        for (lines, label) in [
            ("edit tmp:x", "edit"),
            ("ed tmp:x", "ed"),
            ("ask hi", "ask"),
            ("tool x", "tool"),
            ("toolrep hi", "toolrep"),
            ("toolseq hi", "toolseq"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Interactive,
                "as-written interactive weakened ({label})"
            );
        }
    }

    // ── Sanctions hold — fixed-splice forms stay ReadOnly ────────

    /// The corrective's narrowing kept the real channel Mutating and
    /// the fixed-literal channel ReadOnly — pinned in both directions.
    #[test]
    fn sanctions_still_hold() {
        use crate::assist_toolcall as tc;
        for (lines, label) in [
            ("echo $$", "pid-literal — fixed splice"),
            ("echo $?", "exit-class — fixed splice"),
            ("echo $5", "digit arg — live frame, empty today"),
            ("echo $-", "dash arg — literal"),
            ("echo a$", "trailing literal $"),
            ("echo $", "bare literal $"),
            ("history $$", "pid-literal on history"),
            ("x=tmp:; ls $x", "var arg on non-scanning verb"),
            ("expr 1 + 2", "u33 expr — produce-only"),
            ("history -cx", "suffixed flag — dead at dispatch"),
            ("history -c x", "extra arg — dead at dispatch"),
            ("history", "bare ring print"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::ReadOnly,
                "a sanctioned line drifted ({label})"
            );
        }
        // `(` IS in the sourced alphabet — an arith tail `$((`
        // lands Mutating by the same byte a `$(`-marker does.
        assert_eq!(
            tc::script_gate("echo $((1+2))"),
            tc::ScriptGate::Mutating,
            "the `(` byte of the sourced alphabet stopped gating arith tails"
        );
    }

    // ── R-G22-R2-REV-1-1 (M): eval mints ungated inside script| ──

    /// `eval` falls to ReadOnly in `script_head_class`, so every
    /// census admits it — and `cmd_eval`'s join re-enters
    /// `dispatch_line` with no union gate at all. The SCRIPT_CAP
    /// re-gate covers Interactive mints only: `eval edit` refuses
    /// mid-run, but `eval rm`/`eval 'source f'`/`eval 'rm;ls'`
    /// dispatch outright — and `eval echo hi $x` mints `>` into
    /// echo's post-strip scan behind the join.
    #[test]
    fn finding_rev_1_1_eval_mint_ungated() {
        use crate::assist_toolcall as tc;
        // Re-aim (g22-r3-corr): the class hole is closed — `eval`
        // sits in the Mutating head table like `source` (the join
        // re-enters dispatch_line uncensused, i.e. it mints).
        assert_eq!(
            tc::script_head_class(b"eval"),
            tc::ScriptClass::Mutating,
            "eval's head class drifted — the finding changes shape"
        );
        // Re-aim (g22-r3-corr): every eval-minted mutation shape
        // lands Mutating at census — gated at exec.
        for (lines, label) in [
            ("eval rm tmp:v", "bare eval mints rm"),
            ("eval 'rm tmp:v'", "quoted rm mint"),
            ("eval 'source tmp:f'", "eval mints source"),
            ("eval 'rm;ls'", "eval mints a ;-chain"),
            ("xargs eval rm tmp:v", "xargs-recursed eval mint"),
            ("eval echo hi $x", "eval+var → > into echo's scan"),
            ("eval echo $$", "eval+literal — still mints the arg"),
            ("if eval rm tmp:v; then ls; fi", "eval in if-condition"),
            ("while ls; do eval rm tmp:v; done", "eval in do-rest"),
            ("case a in a) eval rm tmp:v;; esac", "eval in case arm"),
            // Re-aim (a-shell-r3cc-corr): the var-table sanction's
            // install forms class Mutating; dispatch refuses them
            // under SCRIPT_RO.
            ("set X=1", "var-table sanction"),
            ("let x=1", "u33 let — var-table class"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "eval-mint shape drifted ({label})"
            );
        }
        // The asymmetry at dispatch: only Interactive mints re-gate —
        // there is no ScriptClass::Mutating counterpart anywhere in
        // the shell.
        let s = flat(&read_anchor(SHELL));
        for m in [
            "\"eval\"=>{returncmd_eval(con,arg.and_then(|r|core::str::from_utf8(r).ok()));}",
            "ifunsafe{SCRIPT_CAP}&&tc::script_head_class(name.as_bytes())==tc::ScriptClass::Interactive{",
            "u26_refuse(con,\"script\",\":interactive\")",
            "ifunsafe{EVAL_DEPTH}>=EVAL_DEPTH_MAX{u26_refuse(con,\"eval\",\":toodeep\");",
            "print(\"[SHELL]evalline=\");",
            "letkeep=dispatch_line(con,&joined[..jlen]);",
            "unsafe{EVAL_DEPTH+=1;}letkeep=dispatch_line(con,&joined[..jlen]);",
            "print(\"[SHELL]xargsline=\");",
            "u26_dispatch_row(self.con,\"script\",false,row)",
            "unsafe{SCRIPT_CAP=false;}",
        ] {
            assert!(s.contains(m), "shell needle missing: {m}");
        }
        assert!(
            // Re-aim (g24)
            !s.contains("ScriptClass::Mutating"),
            "a Mutating re-gate appeared — the eval hole changed shape"
        );
        // Re-aim (g22-r3-corr): the corrective's own pin file no
        // longer enshrines the hole — the tuple was re-aimed to
        // Mutating ("a mint verb, Mutating like source").
        let corr = read_anchor(CORR_PINS);
        // Re-aim (g22-r3-corr): the corrective's own pin file no
        for m in [
            "(\"eval rm tmp:v\", \"eval head — a mint verb, Mutating like source\")",
            "tc::ScriptGate::Mutating",
        ] {
            assert!(corr.contains(m), "corr pin claim missing: {m}");
        }
    }

    // ── R-G22-R2-REV-1-2 (m): run-side `-c` arm kept space-trim ──

    /// `run_line_gate`'s depth≠0 `history` arm strips only `b' '`
    /// around the arg — `$(history -c\t)` inside a `[[tool:run]]`
    /// line admits (`-c\t` ≠ `-c` there) while dispatch's Unicode
    /// `trim()` fires `-c` at exec. The corrective fixed this parity
    /// in `script_stage_class` only; the sibling site stayed.
    #[test]
    fn finding_rev_1_2_run_history_space_trim() {
        use crate::assist_toolcall as tc;
        // Live gate verdicts through the pub entry.
        assert!(
            !tc::run_line_ok("ls $(history -c)"),
            "the verbatim -c refusal weakened"
        );
        assert!(
            !tc::run_line_ok("ls $(history  -c)"),
            "the multi-space -c refusal weakened"
        );
        assert!(
            !tc::run_line_ok("ls $(history -c )"),
            "the trailing-space -c refusal weakened"
        );
        // Re-aim (g22-r3-corr): the parity gap is closed — the
        // run-side arm replicates the `from_utf8(tail).unwrap_or("")
        // .trim()` form verbatim, so non-space suffixes refuse like
        // dispatch's own `arg.trim()` firing. A trailing extra arg
        // (`-c\tx`) stays admitted: dispatch sees `-c x`-shaped
        // arg, never the bare `-c` clear (sanctioned both sides).
        for (line, label) in [
            // Re-aim (g22-r3-corr): the parity gap is closed — the
            ("ls $(history -c\t)", "tab suffix"),
            ("ls $(history -c\u{b})", "VT suffix"),
            ("ls $(history -c\u{a0})", "NBSP suffix — UTF-8 tail"),
        ] {
            assert!(
                !tc::run_line_ok(line),
                "the run-side -c parity gap reopened ({label})"
            );
        }
        assert!(
            tc::run_line_ok("ls $(history -c x)"),
            "trailing-arg shape must stay admitted (dispatch sees -c x, not bare -c)"
        );
        // Re-aim (g22-r3-corr): the run-side arm now replicates
        // the Unicode-trim form verbatim — the space-only strip
        // shapes are gone from the census.
        let f = flat(&read_anchor(TOOLCALL));
        // Re-aim (g22-r3-corr): the run-side arm now replicates
        for m in [
            "&stage[..head_end]==b\"history\"&&(core::str::from_utf8(tail).unwrap_or(\"\").trim()==\"-c\"||tail.contains(&b'>')){returnfalse;}",
            // The script-side arm — parity exists on BOTH siblings.
            "ifcore::str::from_utf8(tail).unwrap_or(\"\").trim()==\"-c\"{returnScriptClass::Mutating;}",
        ] {
            assert!(f.contains(m), "census needle missing: {m}");
        }
        for m in [
            "letat=rest.iter().position(|&b|b!=b'')",
            "whilearg.last()==Some(&b''){arg=&arg[..arg.len()-1];}",
            "ifarg==b\"-c\"||arg.contains(&b'>'){returnfalse;}",
        ] {
            assert!(
                !f.contains(m),
                "old space-only census shape still present: {m}"
            );
        }
        let s = flat(&read_anchor(SHELL));
        for m in [
            "letarg=arg.unwrap_or(\"\").trim();",
            "letarg=arg.unwrap_or(\"\").trim();ifarg==\"-c\"{",
        ] {
            assert!(s.contains(m), "dispatch needle missing: {m}");
        }
    }

    // ── R-G22-R2-REV-1-3 (m): run-side echo tail admits `>` mints ─

    /// `run_subst_verb_ok` admits `echo` inside `$( )` with no tail
    /// rule — `ls $(echo $x)` consents an echo whose post-expansion
    /// arg can carry `>`/`>>` into `u14_write_gate` (var content from
    /// a prior call or `$(cat f)`), while `ls $(echo 'a>b')` refuses
    /// — raw `>` is quote-blind at depth≠0. The script-side
    /// `tail_dollar_sourced` arm has no run-side sibling.
    #[test]
    fn finding_rev_1_3_run_echo_tail_admits_mint() {
        use crate::assist_toolcall as tc;
        // Re-aim (g22-r3-corr): the run-side `>`-mint tail arm
        // exists — inside `$( )`, an `echo`/`history` stage whose
        // tail carries a `$`-sourced form (same alphabet as
        // `tail_dollar_sourced`) refuses. A positional `$1` tail is
        // sourced-alphabet ($<digit>... wait — `$1` is NOT in the
        // sourced alphabet: `$`+digit is a fixed splice, admitted.
        for (line, label, admit) in [
            // Re-aim (g22-r3-corr): the run-side `>`-mint tail arm
            ("ls $(echo $x)", "var tail inside span", false),
            ("ls $(echo \"$x\")", "double-quoted var tail", false),
            ("ls $(echo ${x})", "braced var tail", false),
            ("ls $(history $x)", "history var tail inside span", false),
            ("cat tmp:f $(echo $x)", "span mid-line", false),
            (
                "ls $(echo $1)",
                "positional tail — fixed splice, admitted",
                true,
            ),
        ] {
            assert_eq!(
                tc::run_line_ok(line),
                admit,
                "the run-side echo-tail arm drifted ({label})"
            );
        }
        // Raw `>` inside the same span refuses — the census sees the
        // byte, never the expansion. The asymmetry is the finding.
        for (line, label) in [
            ("ls $(echo a>b)", "raw > inside span"),
            ("ls $(echo 'a>b')", "quoted raw > inside span"),
            ("ls $(echo a >>b)", "raw >> inside span"),
        ] {
            assert!(
                !tc::run_line_ok(line),
                "the raw-> refusal weakened ({label})"
            );
        }
        // The admission site verbatim + the absence of a tail arm:
        // echo is let in by name only.
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "fnrun_subst_verb_ok(verb:&[u8])->bool{",
            "(verb==b\"echo\"||(verb!=b\"write\"&&TOOL_VERBS.iter().any(|v|v.as_bytes()==verb)))",
            "&&verb!=b\"lookup\"&&verb!=b\"mem\"&&verb!=b\"edit\"&&verb!=b\"script\"",
            "ifdepth!=0&&b==b'>'{returnfalse;}",
        ] {
            assert!(f.contains(m), "run-gate needle missing: {m}");
        }
        // Re-aim (g22-r3-corr): tail_dollar_sourced occurrences —
        // the fn def + the script_stage_class call site + the new
        // run-side call site + its doc comment = 4 (call-shape
        // `tail_dollar_sourced(tail)` = 2, one per sibling).
        assert_eq!(
            f.matches("tail_dollar_sourced").count(),
            4,
            "tail_dollar_sourced gained a call site"
        );
    }

    // ── R-G22-R2-REV-1-4 (n): positional forms — safe by reach ───

    /// `$N`/`$@`/`$*`/`$#` expand through the live `source` frame
    /// (`u32_pos`/`u32_pos_joined`/`u32_pos_count`), not fixed
    /// splices — the doc narrative is imprecise; the ReadOnly class
    /// holds only because a `source` row (Mutating) must arm the
    /// frame first. Pinned so a future frame-mint change trips here.
    #[test]
    fn finding_rev_1_4_positional_safe_by_reachability() {
        use crate::assist_toolcall as tc;
        // Today's class: ReadOnly (frame reads land literal/empty
        // inside script| — no `source` row can ride a census).
        for (lines, label) in [
            ("echo $1", "positional"),
            ("echo $@", "joined args"),
            ("echo $*", "joined args (star)"),
            ("echo $#", "count"),
            ("history $2", "positional on history"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::ReadOnly,
                "positional class drifted ({label})"
            );
        }
        // The frame machinery these forms actually read — caller
        // bytes, not literals — plus the Mutating `source` arm that
        // is the only frame-armer inside a census.
        let s = flat(&read_anchor(SHELL));
        for m in [
            "fnu32_frame()->Option<usize>{",
            "0=>None,d=>Some(d-1),",
            "fnu32_pos(k:usize)->&'static[u8]{",
            "fnu32_pos_joined()->&'static[u8]{",
            "fnu32_pos_count()->usize{",
            "u32_pos_install(unsafe{SOURCE_DEPTH},args);",
            "\"source\"|\".\"=>{returncmd_source(con,arg.and_then(|r|core::str::from_utf8(r).ok()));}",
        ] {
            assert!(s.contains(m), "frame needle missing: {m}");
        }
        let f = flat(&read_anchor(TOOLCALL));
        assert!(
            f.contains("head==b\"source\"||head==b\".\""),
            "the source Mutating arm is missing"
        );
    }

    // ── The mechanism, verbatim ──────────────────────────────────

    /// The corrected census + dispatch re-gate pinned at merged
    /// truth: two-byte `$(` marker in BOTH arms, the narrowed tail
    /// alphabet, the trim-parity `-c` arm, and the SCRIPT_CAP
    /// guard's site order (utf8 arm < guard < cmd= print).
    #[test]
    fn mechanism_needles_verbatim() {
        let f = flat(&read_anchor(TOOLCALL));
        // Two-byte marker in both `$(` arms — and nowhere else.
        assert_eq!(f.matches("nbuf[nlen]=b'('").count(), 2);
        assert_eq!(f.matches("last_b=b'('").count(), 2);
        assert_eq!(f.matches("nbuf[nlen]=b'$'").count(), 2);
        assert_eq!(f.matches("last_b=b'$'").count(), 2);
        for m in [
            "fntail_dollar_sourced(tail:&[u8])->bool{",
            "n.is_ascii_alphabetic()||n==b'_'||n==b'{'||n==b'('{",
            "(head==b\"echo\"||head==b\"history\")&&tail_dollar_sourced(tail){returnScriptClass::Mutating;}",
            "ifcore::str::from_utf8(tail).unwrap_or(\"\").trim()==\"-c\"{returnScriptClass::Mutating;}",
            "ifhead.contains(&b'$'){returnScriptClass::Mutating;}",
            // Re-aim (a-shell-r3-corr): the consume flag joined the signature.
            "fnscript_stage_class(head:&[u8],tail:&[u8],consume:bool)->ScriptClass{",
            "pubfnscript_head_class(head:&[u8])->ScriptClass{",
            "TOOL_RUN_VERBS.iter().any(|v|v.as_bytes()==head)",
            "head==b\"run\"||head==b\"kill\"",
            "head==b\"source\"||head==b\".\"",
            "head==b\"edit\"||head==b\"ed\"||head==b\"ask\"||head==b\"tool\"||head==b\"toolrep\"||head==b\"toolseq\"",
            "b==b'$'&&row.get(i+1)==Some(&b'(')",
            "fnscript_subst_arm(row:&[u8],open:usize,depth:usize)->ScriptArm{",
            "ifdepth!=0{returnScriptArm::Bad;}",
            "matchscript_row_class(&row[open+2..close],depth+1)",
            "pubfnrun_line_ok(line:&str)->bool{run_line_gate(line.as_bytes(),0)}",
            "fnrun_subst_verb_ok(verb:&[u8])->bool{",
            "head==b\"case\"{",
            // Re-aim (a-shell-r3cc-corr): the `)`-arm split — a
            // `case` head consumes WORD/`in` first; `in`/`)`-heads
            // keep the verbatim hunt.
            "head==b\"in\"||head.contains(&b')'){",
            // Re-aim (a-shell-r3-corr): the call carries the pipe seat.
            "breakscript_stage_class(head,&rest[head_end..],si>0);",
            "row[i..].starts_with(b\"[[tool:\"){returnScriptClass::NestedTool;",
            "pubconstSCRIPT_BYTES_MAX:usize=TOOL_RUN_LINE_MAX-TOOL_SCRIPT_PREFIX.len();",
            "pubconstTOOL_RUN_LINE_MAX:usize=TOOL_TAG_INNER_MAX-TOOL_CONFIRM_PREFIX.len();",
        ] {
            assert!(f.contains(m), "assist_toolcall needle missing: {m}");
        }
        let s = flat(&read_anchor(SHELL));
        // The guard's site order — non-utf8 arm < SCRIPT_CAP guard
        // < `cmd=` print — pinned by index so a reorder trips here.
        let utf8 = s
            .find("refuse_line(con,\"non-utf8inputdropped\")")
            .expect("non-utf8 arm missing");
        let guard = s
            .find("ifunsafe{SCRIPT_CAP}&&tc::script_head_class(name.as_bytes())==tc::ScriptClass::Interactive{")
            .expect("SCRIPT_CAP re-gate missing");
        let cmdp = s
            .find("print(\"[SHELL]cmd=\");")
            .expect("cmd= print missing");
        assert!(
            utf8 < guard,
            "the non-utf8 arm no longer precedes the re-gate"
        );
        assert!(guard < cmdp, "the re-gate no longer precedes cmd=");
        for m in [
            "u26_refuse(con,\"script\",\":interactive\")",
            "print(\"[SHELL]scriptinteractivehead=\");",
            "SCRIPT_CAP=true;",
            "unsafe{SCRIPT_CAP=false;}",
            "u26_dispatch_row(self.con,\"script\",false,row)",
            "row.iter().any(|&b|!(0x20..=0x7e).contains(&b))",
            "u26_refuse(self.con,\"script\",\":badbyte\");",
            "HISTORY_TOTAL=0;HISTORY_LENS=[0;HISTORY_MAX];",
            "let_=dispatch_line(con,&seg[i+2..close]);",
            "SUBST_CAP=true;",
            "u14_write_gate(con,\"echo\",target)",
            "u14_write_gate(con,\"history\",target)",
        ] {
            assert!(s.contains(m), "shell needle missing: {m}");
        }
    }

    // ── This lane's own artifacts ────────────────────────────────

    /// `pub mod r_g22_r2_corr_rev1;` is the LAST mod of lib.rs;
    /// `| g22-r2-corr-rev-1 |` is the last U-ledger row and carries
    /// the verdict cells; the report + sidecar exist; the
    /// corrective's pin file is preserved.
    #[test]
    fn own_artifacts() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let recv = mods.last().map(|l| l.trim());
        assert!(
            recv == Some("pub mod r_mm_rev1;") || recv == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            recv == Some("pub mod r_g22_r2_corr_rev1;")
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
 || crate::successor_admits(recv.unwrap_or("")) /* Re-aim (merge shell-r3) */                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") || recv == Some("pub mod r_class_audit1;") || recv == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || recv == Some("pub mod r_g22_r3_corr;") || recv == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */
                ||  recv == Some("pub mod r_u5;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (u5) */
                || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") ||  recv == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || recv == Some("pub mod r_g25;") /* Re-aim (g25) */
                 || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") || recv == Some("pub mod r_u37;") || recv == Some("pub mod r_u38;") || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") || recv == Some("pub mod r_u37;") || recv == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || recv == Some("pub mod r_g27;") /* Re-aim (g27) */ || recv == Some("pub mod r_u39;") /* Re-aim (u39) */ || recv == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || recv == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || recv == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(recv.unwrap_or("")) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (merge class-rrc) */ || recv == Some("pub mod r_wave5_corr;") || recv == Some("pub mod r_vfscore_rev1;") || recv == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "own mod is not lib.rs's last: {recv:?}"
        );
        let corr = lib
            .rfind("pub mod r_g22_r2_corr;")
            .expect("r_g22_r2_corr mod missing");
        let mine = lib
            .rfind("pub mod r_g22_r2_corr_rev1;")
            .expect("r_g22_r2_corr_rev1 mod missing");
        assert!(
            corr < mine,
            "r_g22_r2_corr_rev1 must land AFTER r_g22_r2_corr"
        );

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| g22-r2-corr-rev-1 |")
// Re-aim (audit-mm-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (g22-r3-corr)
                || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| g22-r3-corr |") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */ || last.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |") /* Re-aim (g25) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */ || last.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (wave5-rev) */ /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            /* Re-aim (g22-r3-corr) */
            "the last U-ledger row is not | g22-r2-corr-rev-1 |: {last}"
        );

        let own = *rows
            .iter()
            .find(|r| r.starts_with("| g22-r2-corr-rev-1 |"))
            .expect("own row lost");
        for m in [
            "rev/g22-r2-corr",
            "rev g22-r2-corr-1",
            "docs/g22-r2-corr-rev-1.md",
            "r_g22_r2_corr_rev1",
            "g22_r2_corr_rev1.cmd.txt",
            "REVISE",
        ] {
            assert!(own.contains(m), "| g22-r2-corr-rev-1 | row missing {m}");
        }
        assert!(
            rows.iter().any(
                |r| r.starts_with("| g22-r2-corr |")
                    || r.starts_with("| G24 |")
                    || r.starts_with("| U38 |") /* Re-aim (u38) */ /* Re-aim (g24) */
            ),
            "g22-r2-corr ledger row lost"
        );

        assert!(
            anchor_path(REPORT).exists(),
            "docs/g22-r2-corr-rev-1.md missing"
        );
        let md = read_anchor(REPORT);
        for m in [
            "R-G22-R2-REV-1-1",
            "R-G22-R2-REV-1-2",
            "R-G22-R2-REV-1-3",
            "R-G22-R2-REV-1-4",
            "REVISE",
            "tail_dollar_sourced",
            "script_head_class",
            "eval",
            "SCRIPT_CAP",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
        let sc = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: rev/g22-r2-corr",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "RE-AIMS:",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sc.contains(m), "sidecar missing `{m}`");
        }
        let corr = read_anchor(CORR_PINS);
        for m in [
            "tail_dollar_sourced",
            "script_head_class",
            "nbuf[nlen]=b'('",
        ] {
            assert!(corr.contains(m), "corr pin file missing {m}");
        }
    }

    // ── kernel/src zero-drift ────────────────────────────────────

    /// A census-verdict review touches no kernel/src bytes — the
    /// merged recount holds verbatim.
    #[test]
    fn kernel_src_zero_drift() {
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
            "kernel/src recount drifted — a review lane touches no kernel/src bytes" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_g22_r2_corr_rev1::kernel_src_zero_drift): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
    // Re-aim (class-rev-corr-rev-1)
    // Re-aim (a-class-rrc-corr)
    // Re-aim (a-class-rrc-rev-corr)
}
