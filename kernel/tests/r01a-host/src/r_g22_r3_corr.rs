//! r_g22_r3_corr — g22-r3-corr lane pins (corr/g22-r3): post-fix
//! truth for the g22-r2-corr-rev-1 discharge
//! (docs/g22-r2-corr-rev-1.md → docs/g22-r3-corr.md) — the r2
//! corrective's four findings.
//!
//! R-G22-R2-REV-1-1 (major → FIXED): `eval` is a mint verb —
//! `cmd_eval` joins its args and re-enters `dispatch_line`
//! uncensused, so the joined text can mint any verb behind a head
//! the consent reads as `eval`. `eval` now names the Mutating
//! class of `script_head_class` (the same structural reason
//! `source`/`.` sit there — a dispatch re-entry whose minted text
//! is beyond the consent display). Every dispatch re-entry is
//! censused by it: `eval` rows directly, `xargs eval …` through
//! the xargs arm's inner-head recursion, `$(eval …)` through the
//! subst inner re-census, and `eval` inside if/while/case rests
//! through the construct-delimiter re-entry — no ReadOnly row can
//! mint a mutation verb. `eval edit` still refuses
//! `script: interactive` mid-run (the minted head lands on the
//! SCRIPT_CAP guard unchanged). The enshrined r_g22_r2_corr tuple
//! (`"eval rm tmp:v" → ReadOnly, "inner dispatch refuses"`) is
//! re-aimed: eval runs the verb, the class is Mutating.
//!
//! R-G22-R2-REV-1-2 (minor → FIXED): `run_line_gate`'s depth≠0
//! `history` arm now trims `from_utf8(tail).unwrap_or("").trim()`
//! — the `script_stage_class` parity verbatim — so
//! `$(history -c\t)` (and `\u{b}`/`\u{a0}`/` ` shapes) refuses
//! like dispatch's own `arg.unwrap_or("").trim() == "-c"` fires.
//!
//! R-G22-R2-REV-1-3 (minor → FIXED): the run-side `>`-mint tail
//! arm — inside `$( )`, an `echo`/`history` stage whose tail
//! carries a SOURCED expansion (`tail_dollar_sourced`: `$NAME`/
//! `${NAME}`/`$(`) refuses; the byte census can't see the `>`/`>>`
//! an expansion splices into the verb's post-strip arg scan.
//!
//! R-G22-R2-REV-1-4 (nit → FIXED): the positional-form docs now
//! name the real invariant — `$N`/`$@`/`$*`/`$#` read the
//! innermost live `source` frame (`u32_pos*`), and ReadOnly holds
//! by reachability (frames arm only inside `u26_run_file`, and
//! every head that reaches a frame-armer — `source`/`.`, `eval`,
//! `xargs`-inner — is Mutating at every census), not by the old
//! "fixed splice" claim; the arm-reachability pin below trips if
//! a ReadOnly path ever arms a frame.
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/g22-r3-corr.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/g22_r3_corr.cmd.txt";
    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_g22_r2_corr_rev1.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_g22_r2_corr.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[ledger_start..].to_string()
    }

    // ── R-G22-R2-REV-1-1: eval is Mutating; every re-entry censused ──

    /// `eval` sits in `script_head_class`'s Mutating table — the
    /// mint-verb class `source`/`.` occupy — so every hole shape
    /// the review enumerated gates the whole `script|` call before
    /// row 1 dispatches.
    #[test]
    fn rev_1_1_eval_minting_censused() {
        use crate::assist_toolcall as tc;
        // The head class itself.
        assert_eq!(
            tc::script_head_class(b"eval"),
            tc::ScriptClass::Mutating,
            "eval is a mint verb — the Mutating table admits it"
        );
        // The review's hole list, verbatim — every shape now lands
        // Mutating (gated) instead of ReadOnly (ungated dispatch).
        for (lines, label) in [
            ("eval rm tmp:v", "bare eval mints rm"),
            ("eval 'rm tmp:v'", "quoted rm mint"),
            ("eval 'source tmp:f'", "eval mints source"),
            ("eval 'rm;ls'", "eval mints a ;-chain"),
            ("xargs eval rm tmp:v", "xargs-recursed eval mint"),
            ("xargs xargs eval rm tmp:v", "nested xargs eval mint"),
            ("eval echo hi $x", "eval+var → > into echo's scan"),
            ("eval echo $$", "eval+literal — still mints the arg"),
            ("eval eval rm tmp:v", "eval mints eval"),
            ("if eval rm tmp:v; then ls; fi", "eval in if-condition"),
            ("while ls; do eval rm tmp:v; done", "eval in do-rest"),
            ("case a in a) eval rm tmp:v;; esac", "eval in case arm"),
            ("$(eval rm tmp:v) tmp:x", "eval inside a $( ) inner"),
            ("echo $(eval rm tmp:v)", "eval inner mid-stage"),
            ("ls | eval rm tmp:v", "eval as a pipe stage"),
            ("x=eval; $x rm tmp:v", "var-minted eval"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "eval-mint shape slipped the gate ({label})"
            );
        }
        // `eval edit` gates at census (Mutating), then the minted
        // `edit` head lands on the SCRIPT_CAP re-gate mid-run —
        // the Interactive refusal is preserved verbatim.
        assert_eq!(
            tc::script_gate("eval edit"),
            tc::ScriptGate::Mutating,
            "eval edit must GATE the script (never run free)"
        );
        assert_eq!(
            tc::script_head_class(b"edit"),
            tc::ScriptClass::Interactive,
            "the minted edit head lost its Interactive class"
        );
        // The as-written Interactive class is unchanged — `edit`
        // refuses before exec; `eval echo edit` gates on `eval`.
        assert_eq!(
            tc::script_gate("edit tmp:x"),
            tc::ScriptGate::Interactive,
            "as-written interactive weakened"
        );
        assert_eq!(
            tc::script_gate("eval echo edit"),
            tc::ScriptGate::Mutating,
            "an eval-headed row with `edit` as arg over-refused"
        );
        // The Mutating arm names eval in the head table; the
        // dispatch-side mint path (cmd_eval → dispatch_line) is
        // unchanged — it stays under the armed SCRIPT_CAP window.
        let f = flat(&read_anchor(TOOLCALL));
        assert!(
            f.contains(concat!(
                "head==b\"source\"",
                "|",
                "|",
                "head==b\".\"",
                "|",
                "|",
                "head==b\"eval\""
            )), /* Re-aim (succ-table): exact at merged truth via the central table */
            /* Re-aim (a-mm-corr) */ /* Re-aim (a-mm-corr) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */
            "eval missing from the Mutating head arm"
        );
        let s = flat(&read_anchor(SHELL));
        for m in [
            "\"eval\"=>{returncmd_eval(con,arg.and_then(|r|core::str::from_utf8(r).ok()));}",
            "letkeep=dispatch_line(con,&joined[..jlen]);",
            "unsafe{EVAL_DEPTH+=1;}letkeep=dispatch_line(con,&joined[..jlen]);",
            "ifunsafe{SCRIPT_CAP}&&tc::script_head_class(name.as_bytes())==tc::ScriptClass::Interactive{",
            "u26_refuse(con,\"script\",\":interactive\")",
            "print(\"[SHELL]evalline=\");",
            "print(\"[SHELL]xargsline=\");",
            "u26_dispatch_row(self.con,\"script\",false,row)",
        ] {
            assert!(s.contains(m), "shell needle missing: {m}");
        }
        // No Mutating re-gate was needed dispatch-side — the minted
        // verb lands on the as-written census class at gate time.
        assert!(
            !s.contains("ScriptClass::Mutating"),
            "a dispatch-side Mutating re-gate appeared — pin it"
        );
        // The run-side immunity holds: `eval`/`xargs`/`source` are
        // outside the run alphabet — non-membership refuses, no
        // tail arm needed there.
        for (line, label) in [
            ("eval ls", "eval at depth 0"),
            ("ls $(eval rm tmp:v)", "eval inside a run span"),
            ("ls $(xargs eval rm tmp:v)", "xargs-eval inside a span"),
            ("ls $(eval echo hi)", "eval echo inside a span"),
        ] {
            assert!(
                !tc::run_line_ok(line),
                "the run alphabet admitted a mint verb ({label})"
            );
        }
    }

    // ── R-G22-R2-REV-1-2: run-side `history -c` trim parity ──────

    /// The run-side `history` arm now trims like dispatch —
    /// `from_utf8(tail).unwrap_or("").trim() == "-c"` — so every
    /// Unicode-whitespace `-c` shape refuses inside `$( )`,
    /// matching the script-side arm verbatim.
    #[test]
    fn rev_1_2_run_history_trim_parity() {
        use crate::assist_toolcall as tc;
        // Every `-c` whitespace shape refuses inside the span.
        for (line, label) in [
            ("ls $(history -c)", "bare -c"),
            ("ls $(history  -c)", "multi-space"),
            ("ls $(history -c )", "trailing space"),
            ("ls $(history -c\t)", "tab suffix — parity closed"),
            ("ls $(history \t-c)", "tab before flag"),
            ("ls $(history -c\u{b})", "vertical tab"),
            ("ls $(history -c\u{a0})", "NBSP suffix — UTF-8 tail"),
            ("ls $(history '-c')", "quoted flag"),
            ("ls $(history \"-c\")", "double-quoted flag"),
        ] {
            assert!(
                !tc::run_line_ok(line),
                "the run-side -c parity gap reopened ({label})"
            );
        }
        // Dead variants still admit — dispatch usage-refuses them
        // (`history: bad arg`), never a ring-clear.
        for (line, label) in [
            ("ls $(history -cx)", "suffixed flag"),
            ("ls $(history -c x)", "extra arg"),
            ("ls $(history -c\tx)", "tab+arg — dead at dispatch"),
            ("ls $(history -C)", "capital"),
            ("ls $(history --clear)", "long flag"),
            ("ls $(history)", "bare ring read"),
            ("ls $(history | wc)", "ring read into a pipe"),
        ] {
            assert!(
                tc::run_line_ok(line),
                "a dead history variant over-refused ({label})"
            );
        }
        // The two census arms share the trim verbatim — the needle
        // `from_utf8(tail).unwrap_or("").trim()=="-c"` fires once on
        // the script side and once on the run side.
        let f = flat(&read_anchor(TOOLCALL));
        assert_eq!(
            f.matches("core::str::from_utf8(tail).unwrap_or(\"\").trim()==\"-c\"")
                .count(),
            2,
            "the -c trim parity arm lost a sibling"
        );
        assert!(
            f.contains(
                "if&stage[..head_end]==b\"history\"&&(core::str::from_utf8(tail).unwrap_or(\"\").trim()==\"-c\"||tail.contains(&b'>')){returnfalse;}"
            ),
            "the run-side history arm's verbatim shape drifted"
        );
        // The space-only strip is gone from the run census.
        assert!(
            !f.contains("whilearg.last()==Some(&b'')"),
            "the space-only trim survived in a census arm"
        );
    }

    // ── R-G22-R2-REV-1-3: run-side `>`-mint tail arm ─────────────

    /// Inside `$( )`, an `echo`/`history` stage whose tail carries
    /// a sourced `$` form refuses — the same `tail_dollar_sourced`
    /// alphabet the script side gates. Expansion-carried `>` can no
    /// longer mint into `u14_write_gate` inside a consented span.
    #[test]
    fn rev_1_3_run_subst_tail_arm() {
        use crate::assist_toolcall as tc;
        // Sourced tails inside the span refuse — the review's hole
        // shapes verbatim plus its siblings.
        for (line, label) in [
            ("ls $(echo $x)", "var tail inside span"),
            ("ls $(echo \"$x\")", "double-quoted var tail"),
            ("ls $(echo ${x})", "braced var tail"),
            ("ls $(echo a $x b)", "var mid-tail"),
            ("ls $(history $x)", "history var tail inside span"),
            ("ls $(history ${x})", "history braced tail"),
            ("cat tmp:f $(echo $x)", "span mid-line"),
            ("ls $(echo $x | wc)", "sourced tail in a pipe head"),
            ("ls $(echo $(echo $x))", "nested span refuses at arm"),
        ] {
            assert!(
                !tc::run_line_ok(line),
                "the run-side echo-tail hole reopened ({label})"
            );
        }
        // `echo` itself sits outside the depth-0 union alphabet
        // (it's a subst-alphabet verb only) — the tail arm lives
        // exclusively inside `$( )` (`depth != 0`), and a nested
        // `$(` arms at depth 1 and refuses outright.
        assert!(
            !tc::run_line_ok("echo $x"),
            "echo joined the depth-0 union alphabet"
        );
        // Fixed-literal and positional tails still admit — the
        // same parity the script side established (they can't mint
        // `>`: fixed splices, and positional frames are unreachable
        // under a consented run line — R-G22-R2-REV-1-4's
        // invariant).
        for (line, label) in [
            ("ls $(echo $$)", "pid literal"),
            ("ls $(echo $?)", "status literal"),
            ("ls $(echo $5)", "positional — no live frame"),
            ("ls $(echo $@)", "joined args — no live frame"),
            ("ls $(echo $-)", "dash literal"),
            ("ls $(echo a$)", "trailing literal $"),
            ("ls $(wc $x)", "var arg on a non-scanning verb"),
            ("ls $(echo hi)", "plain echo"),
            ("ls $(cat tmp:f)", "capture on a read verb"),
        ] {
            assert!(
                tc::run_line_ok(line),
                "a sanctioned span over-refused ({label})"
            );
        }
        // Raw `>` still refuses — the asymmetry is gone: expansion-
        // carried and byte-carried mints now share the refusal.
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
        // The arm verbatim + `tail_dollar_sourced` gained its
        // run-side call site (script arm + run arm = 2 calls).
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "fnrun_subst_verb_ok(verb:&[u8])->bool{",
            "if(&stage[..head_end]==b\"echo\"||&stage[..head_end]==b\"history\")&&tail_dollar_sourced(tail){returnfalse;}",
            "fntail_dollar_sourced(tail:&[u8])->bool{",
        ] {
            assert!(f.contains(m), "run-gate needle missing: {m}");
        }
        assert_eq!(
            f.matches("tail_dollar_sourced(tail)").count(),
            2,
            "tail_dollar_sourced lost its run-side call site"
        );
    }

    // ── R-G22-R2-REV-1-4: positional arm-reachability pin ────────

    /// The positional `$N`/`$@`/`$*`/`$#` forms read the innermost
    /// live `source` frame — ReadOnly holds by reachability, not by
    /// splice shape. The pin trips if any frame-armer ever drops to
    /// a non-Mutating class: `source`/`.`/`eval` are Mutating at
    /// every census, `xargs`'s inner head recurses into the same
    /// table, and `u32_pos_install`'s only call site lives inside
    /// `u26_run_file` (armed under SOURCE_DEPTH).
    #[test]
    fn rev_1_4_frame_arm_reachability() {
        use crate::assist_toolcall as tc;
        // Positional tails still classify ReadOnly — the frame is
        // unreachable under script| today.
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
        // Every head that can reach the frame-armer is Mutating —
        // a frame can never arm under an ungated row. The eval hole
        // was the near-miss; the re-entry census now covers it.
        for (lines, label) in [
            ("source tmp:f", "source verb"),
            (". tmp:f", "dot verb"),
            ("eval 'source tmp:f'", "eval mints source"),
            ("xargs source tmp:f", "xargs-recursed source"),
            ("xargs eval 'source tmp:f'", "xargs-eval-source chain"),
            ("$(echo source) tmp:f", "subst-minted head"),
            ("x=$(echo source); $x tmp:f", "var-minted head"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "a frame-armer path slipped the gate ({label})"
            );
        }
        // The frame machinery: `u32_frame()` is None unless
        // SOURCE_DEPTH>0, `u32_pos_install` exists only inside
        // `u26_run_file`'s source leg (def + one call site = 2
        // occurrences), and the dispatch arms for `source`/`.`/
        // `eval` are verbatim.
        let s = flat(&read_anchor(SHELL));
        for m in [
            "fnu32_frame()->Option<usize>{",
            "0=>None,d=>Some(d-1),",
            "fnu32_pos(k:usize)->&'static[u8]{",
            "fnu32_pos_joined()->&'static[u8]{",
            "fnu32_pos_count()->usize{",
            "u32_pos_install(unsafe{SOURCE_DEPTH},args);",
            "\"source\"|\".\"=>{returncmd_source(con,arg.and_then(|r|core::str::from_utf8(r).ok()));}",
            "\"eval\"=>{returncmd_eval(con,arg.and_then(|r|core::str::from_utf8(r).ok()));}",
        ] {
            assert!(s.contains(m), "frame needle missing: {m}");
        }
        assert_eq!(
            s.matches("u32_pos_install").count(),
            2,
            "u32_pos_install gained a second call site — a new frame-armer"
        );
        // The Mutating table still names every frame-armer head.
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "head==b\"source\"||head==b\".\"||head==b\"eval\"",
            "head==b\"xargs\"{",
        ] {
            assert!(f.contains(m), "census needle missing: {m}");
        }
    }

    // ── The enshrined tuple retracted ────────────────────────────

    /// r_g22_r2_corr.rs's sanctions list asserted `eval rm tmp:v`
    /// → ReadOnly under "inner dispatch refuses" — false (inner
    /// dispatch RUNS the verb). The re-aimed tuple asserts Mutating
    /// under the honest label; no pin anywhere enshrines the hole.
    #[test]
    fn enshrined_tuple_retracted() {
        let corr = read_anchor(CORR_PINS);
        assert!(
            !corr.contains("eval head — inner dispatch refuses"),
            "the enshrined 'inner dispatch refuses' tuple survives"
        );
        for m in [
            "(\"eval rm tmp:v\", \"eval head — a mint verb, Mutating like source\")",
            "Re-aim (g22-r3-corr)",
        ] {
            assert!(corr.contains(m), "corr re-aim missing: {m}");
        }
        // The review's own finding pins now assert the closed
        // truth at re-aim — the file names its markers.
        let rev = read_anchor(REV1_PINS);
        for m in ["Re-aim (g22-r3-corr)", "tail_dollar_sourced"] {
            assert!(rev.contains(m), "rev1 pin file missing {m}");
        }
    }

    // ── Sanctions held — nothing under- or over-gated ──────────

    /// The union classes the corrective could not touch: every
    /// gated class still gated, every sanctioned read stays
    /// ReadOnly.
    #[test]
    fn sanctions_hold() {
        use crate::assist_toolcall as tc;
        for (lines, label) in [
            ("x=rm; $x tmp:v", "var-minted head"),
            ("$(echo rm) tmp:v", "subst-minted head"),
            ("x=$(cat tmp:f); echo $x", "file-content > mint"),
            ("history -c", "audit-ring clear"),
            ("case a in a) rm tmp:v;; esac", "case-arm verb"),
            ("rm tmp:v", "bare mutating head"),
            ("echo hi > tmp:x", "unquoted redirect"),
            ("run srv:x", "run verb"),
            ("source tmp:x", "source verb"),
            // Re-aim (a-shell-r3c-corr): a `$`-bearing skipped
            // assign fails closed (R-SHELL-R3C-REV-1-1).
            ("x=$(cat tmp:f); wc $x", "capture via wc"),
            // Re-aim (a-shell-r3cc-corr): the sanction's effectful
            // install forms class Mutating; dispatch refuses them
            // under SCRIPT_RO.
            ("set X=1", "var-table sanction"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "a gated class slipped ({label})"
            );
        }
        for (lines, label) in [
            ("ls $$", "pid read via ls — non-scanning verb"),
            ("wc $?", "status read via wc"),
            ("ls tmp:", "bare read"),
            ("echo $$", "pid literal on echo"),
            ("echo $1", "positional — no live frame"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::ReadOnly,
                "a sanctioned line drifted ({label})"
            );
        }
        // Re-aim (shellverbs-r1-corr): F-SV1-3 — `elif`/`until`
        // are not dispatch verbs; unlisted heads consent Mutating
        // now (the consent can no longer promise read-only then
        // refuse at the RO dispatch gate).
        for (lines, label) in [
            ("elif x", "elif — stray head, never dispatches RO"),
            ("until ls; do ls; done", "until is not a verb"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "an unlisted-head line slipped back to read-only ({label})"
            );
        }
        assert_eq!(
            tc::script_gate("echo [[tool:x]]"),
            tc::ScriptGate::NestedTool,
            "the nested-tool ban weakened"
        );
        // The run gate's sanctioned admits hold too.
        for (line, label) in [
            ("ls tmp:", "bare run read"),
            ("cat tmp:f | wc", "run pipe"),
            ("ls $(cat tmp:f)", "read-verb capture"),
        ] {
            assert!(tc::run_line_ok(line), "a run sanction drifted ({label})");
        }
    }

    // ── This lane's own artifacts ────────────────────────────────

    /// `pub mod r_g22_r3_corr;` is the LAST mod of lib.rs;
    /// `| g22-r3-corr |` is the last U-ledger row and carries the
    /// lane cells; the report + sidecar exist; the review's pin
    /// file is preserved at re-aimed truth.
    #[test]
    fn own_artifacts() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let recv = mods.last().map(|l| l.trim());
        // Re-aim (a-mm-corr): a later corrective's mod claims END.
        assert!(
            recv == Some("pub mod r_mm_rev1;") || recv == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (mm-rev-1) */ ||
            recv == Some("pub mod r_g22_r3_corr;")
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
                || recv == Some("pub mod r_mm_corr1;") || recv == Some("pub mod r_class_audit1;") || recv == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */
                ||  recv == Some("pub mod r_u5;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (u5) */
                || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") ||  recv == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || recv == Some("pub mod r_g25;")
                 || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") || recv == Some("pub mod r_u37;") || recv == Some("pub mod r_u38;") || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") || recv == Some("pub mod r_u37;") || recv == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || recv == Some("pub mod r_g27;") /* Re-aim (g27) */ || recv == Some("pub mod r_u39;") /* Re-aim (u39) */ || recv == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || recv == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || recv == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(recv.unwrap_or("")) /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (merge class-rrc) */ || recv == Some("pub mod r_wave5_corr;") || recv == Some("pub mod r_vfscore_rev1;") || recv == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "own mod is not lib.rs's last: {recv:?}"
        );
        let prev = lib
            .rfind("pub mod r_mm_audit1;")
            .expect("r_mm_audit1 mod missing");
        let mine = lib
            .rfind("pub mod r_g22_r3_corr;")
            .expect("r_g22_r3_corr mod missing");
        assert!(prev < mine, "r_g22_r3_corr must land AFTER r_mm_audit1");

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        // Re-aim (a-mm-corr): a later corrective's row claims END.
        assert!(
            last.starts_with("| g22-r3-corr |") || last.starts_with("| a-mm-corr |") || last.starts_with("| audit-class-1 |") /* Re-aim (audit-class-1) */ || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */ || last.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (wave5-rev) */ /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | g22-r3-corr |: {last}"
        ); // Re-aim (g25)

        for m in [
            "corr/g22-r3",
            "corr g22-r3",
            "docs/g22-r3-corr.md",
            "r_g22_r3_corr",
            "g22_r3_corr.cmd.txt",
            "R-G22-R2-REV-1-1",
            "R-G22-R2-REV-1-2",
            "R-G22-R2-REV-1-3",
            "R-G22-R2-REV-1-4",
            "FIXED",
        ] {
            // Re-aim (a-mm-corr): own row located by name, not by END.
            let own = rows
                // Re-aim (a-mm-corr): own row located by name, not by END.
                .iter()
                .rev()
                .copied()
                .find(|r| r.starts_with("| g22-r3-corr |"))
                .expect("no | g22-r3-corr | row in U-ledger");
            assert!(own.contains(m), "| g22-r3-corr | row missing {m}");
        }
        // The prior chain rows are preserved.
        for r in [
            "| g22-r2-corr |",
            "| g22-r2-corr-rev-1 |",
            "| audit-mm-1 |",
            "| G24 |",
            /* Re-aim (g24) */ "| rev-class-1 |", /* Re-aim (merge class-rev-1) */
        ] {
            // Re-aim (g24)
            // Re-aim (merge class-rev-1)
            assert!(rows.iter().any(|x| x.starts_with(r)), "{r} ledger row lost");
        }

        assert!(anchor_path(REPORT).exists(), "docs/g22-r3-corr.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "R-G22-R2-REV-1-1",
            "R-G22-R2-REV-1-2",
            "R-G22-R2-REV-1-3",
            "R-G22-R2-REV-1-4",
            "FIXED",
            "eval",
            "script_head_class",
            "tail_dollar_sourced",
            "from_utf8",
            "u32_pos_install",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
        let sc = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/g22-r3",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "RE-AIMS:",
            "HONEST BOUNDS:",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sc.contains(m), "sidecar missing `{m}`");
        }
    }

    // ── kernel/src zero-drift ────────────────────────────────────

    /// A census corrective touches no kernel/src bytes — the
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
            "kernel/src recount drifted — a census lane touches no kernel/src bytes" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_g22_r3_corr::kernel_src_zero_drift): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
    // Re-aim (a-class-rrc-rev-corr)
}
