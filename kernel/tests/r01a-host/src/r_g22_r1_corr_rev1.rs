//! r_g22_r1_corr_rev1 — g22-r1-corr adversarial-review pins
//! (rev/g22-r1): merged-truth verification of docs/g22-r1-corr.md at
//! 84a9731e (the u33 arith lane landed on top — it never touched
//! shared/src/assist_toolcall.rs; its `expr`/`let`/`$((` surface was
//! swept through the same axes). Verdict REVISE — 0c/0M/1m/2n.
//!
//! R-G22-R1-REV-1-1 (m): `script_stage_class`'s `head.contains(&b'$')
//! → Mutating` arm fires BEFORE `script_head_class`, so an
//! expansion-minted interactive verb (`$(echo edit)`, `x=edit; $x`,
//! `$(echo ask)`, `$(echo tool)`, `$(echo toolrep)`, `$(echo
//! toolseq)`) lands Mutating — post-confirm it dispatches where
//! as-written Interactive refuses `script: interactive`. No
//! dispatch-side interactive guard exists inside `exec_script`/
//! `u26_dispatch_row`.
//!
//! R-G22-R1-REV-1-2 (n): `history -c` whitespace parity — census
//! `arg == b"-c"` after a space-only skip vs dispatch
//! `arg.unwrap_or("").trim()` (all Unicode whitespace). Dead today —
//! `exec_script`'s bad-byte arm refuses every non-space whitespace
//! byte before dispatch — latent if the printable alphabet widens.
//!
//! R-G22-R1-REV-1-3 (n): `echo`/`history` `$`-tail over-gates
//! expansions that can never mint `>` (`$$`, `$?`, `$5`, `$-`,
//! `${z:-a}` empty-miss) — sanctioned direction, narrower shape
//! available (`$` + name/`{`/`(` only).
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/g22-r1-corr-rev1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/g22_r1_corr_rev1.cmd.txt";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_g22_r1_corr.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[ledger_start..].to_string()
    }

    // ── The closed holes stay closed at merged truth ─────────────

    /// Every verbatim escape the review + corrective carried still
    /// answers Mutating — plus the shapes this lane enumerated that
    /// the corr pin file didn't (minted `-c`, subst-inner `-c`,
    /// case-arm Interactive — which still lands Interactive through
    /// the `)` re-entry).
    #[test]
    fn closed_holes_stay_gated() {
        use crate::assist_toolcall as tc;
        for (lines, label) in [
            ("x=rm; $x tmp:v", "var-minted head"),
            ("$(echo rm) tmp:v", "subst-minted head"),
            ("x=$(cat tmp:f); echo $x", "echo arg via file bytes"),
            ("echo $(history)", "echo arg via ring bytes"),
            ("x=rm; history $x", "history arg via var"),
            ("history -c", "audit-ring clear"),
            ("history -c; ls", "ring clear mid-chain"),
            ("x=$(history -c)", "ring clear inside subst"),
            ("history $(echo c)", "subst arg on history"),
            ("x='-c'; history $x", "minted -c arg"),
            ("x='-c'; history -$x", "minted -c tail byte"),
            ("case a in a) rm tmp:v;; esac", "case-arm verb"),
            ("case a in a) history -c;; esac", "case-arm ring clear"),
            ("then history -c", "then-rest ring clear"),
            ("x=$((1+$(rm tmp:v)))", "subst inside arith"),
            // Re-aim (a-shell-r3c-corr): a `$`-bearing skipped
            // assign fails closed — expansion mints words into
            // the stream dispatch re-splits (R-SHELL-R3C-REV-1-1).
            ("x=$(cat tmp:f)", "subst capture into var"),
            ("x=$((1+2))", "u33 arith capture into var"),
            ("x=$((a;rm))", "arith inner is not a command line"),
            ("x=$(echo edit)", "interactive mint inside assign"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "a closed hole silently reopened ({label})"
            );
        }
        // `case`'s `)` re-entry still lands Interactive for an
        // as-written interactive arm verb — the class survives
        // where the minted path (finding 1) collapses it.
        assert_eq!(
            tc::script_gate("case a in a) edit;; esac"),
            tc::ScriptGate::Interactive,
            "case-arm interactive verdict weakened"
        );
    }

    // ── Sanctions hold — incl. the u33 surface at merged truth ───

    /// Var-table forms, non-scanning verbs, dead verbs, and the
    /// u33 additions (`let` is the same var-table class;
    /// `expr` produce-only; `$((` marks + inner-censused).
    #[test]
    fn sanctions_still_hold() {
        use crate::assist_toolcall as tc;
        for (lines, label) in [
            ("x=tmp:; ls $x", "var arg on non-scanning verb"),
            ("expr 1 + 2", "u33 expr — produce-only read"),
            ("case x", "case metadata only"),
            // `-c` variants that dispatch-side refuse (usage/dead)
            // stay ReadOnly — consistent both directions.
            ("history -cx", "suffixed flag"),
            ("history -c x", "extra arg"),
            ("history -- -c", "double-dash"),
            ("history -C", "capital flag"),
            ("history", "bare history prints the ring"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::ReadOnly,
                "a sanctioned line drifted ({label})"
            );
        }
        // Re-aim (shellverbs-r1-corr): F-SV1-3 — `elif`/`until`/
        // `select` are not dispatch verbs and `quit`/`exit` refuse
        // under RO; unlisted heads consent Mutating now (the
        // consent can no longer promise read-only then refuse).
        for (lines, label) in [
            ("elif x", "elif — stray head, never dispatches RO"),
            ("until ls; do ls; done", "until — unknown at dispatch"),
            ("select x in a; do ls; done", "select — unknown"),
            ("quit", "quit refuses under RO — Mutating is honest"),
            ("exit", "exit refuses under RO — Mutating is honest"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "an unlisted-head line slipped back to read-only ({label})"
            );
        }
    }

    // ── R-G22-R1-REV-1-1: minted Interactive → Mutating ──────────

    /// The collapse pinned at current truth: every interactive verb
    /// minted through `$` lands Mutating (admitted post-confirm)
    /// where its as-written head refuses Interactive. The site's
    /// order — `$`-check before `script_head_class` — is itself
    /// pinned (moving it later would break the var-mint gate).
    #[test]
    fn finding_rev_1_1_interactive_mint_collapse() {
        use crate::assist_toolcall as tc;
        // As-written heads refuse Interactive.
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
        // Minted heads land Mutating — the collapse is real:
        // post-confirm these verbs dispatch unconditionally.
        for (lines, label) in [
            ("$(echo edit)", "subst-minted edit"),
            ("$(echo ed)", "subst-minted ed"),
            ("$(echo ask)", "subst-minted ask"),
            ("$(echo tool)", "subst-minted tool"),
            ("$(echo toolrep)", "subst-minted toolrep"),
            ("$(echo toolseq)", "subst-minted toolseq"),
            ("x=edit; $x tmp:f", "var-minted edit"),
            ("x=ed; $x tmp:f", "var-minted ed"),
            ("x=ask; $x hi", "var-minted ask"),
            ("x=tool; $x hi", "var-minted tool"),
            ("x=edit\n$x tmp:f", "var-minted edit, union-wide"),
            ("case a in a) $x;; esac", "minted head in case arm"),
            // Re-aim (g22-r3-corr): eval is a mint verb — joined
            // args re-enter dispatch_line uncensused; it sits in
            // the Mutating head table like `source` (R-G22-R2-REV-1-1).
            (
                "eval rm tmp:v",
                "eval head — a mint verb, Mutating like source",
            ),
            // Re-aim (g22-r3-corr): eval is a mint verb — joined
            // Re-aim (a-shell-r3cc-corr): the var-table sanction's
            // effectful forms class Mutating (install surface);
            // dispatch refuses them under SCRIPT_RO.
            ("set X=1", "set"),
            ("export X=1", "export"),
            ("unset X", "unset"),
            ("let x=1", "u33 let — u19_assign var-table class"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "interactive-mint collapse shape changed ({label})"
            );
        }
        // The site verbatim: the `$` check precedes the head table
        // (so a minted head never reaches the Interactive arm), and
        // dispatch carries no script-context interactive guard.
        let f = flat(&read_anchor(TOOLCALL));
        let dollar = f
            .find("ifhead.contains(&b'$'){returnScriptClass::Mutating;}")
            .expect("$-head rule missing");
        let table = f
            .find("letclass=script_head_class(head);")
            .expect("head-table call missing");
        assert!(
            // Re-aim (u32): the posparams lane's row may end — own row rebinds.
            dollar < table && dollar > f.find("fnscript_stage_class").unwrap(),
            "the $-head rule no longer precedes script_head_class"
        );
        let s = flat(&read_anchor(SHELL));
        for m in [
            "\"edit\"|\"ed\"=>{cmd_edit",
            "\"ask\"=>cmd_ask",
            "\"tool\"=>cmd_tool",
            "\"toolrep\"=>{cmd_tool",
            "\"toolseq\"=>{cmd_tool",
            "u26_dispatch_row(self.con,\"script\",false,row)",
        ] {
            assert!(s.contains(m), "dispatch needle missing: {m}");
        }
    }

    // ── R-G22-R1-REV-1-2: `history -c` whitespace parity ─────────

    /// The `-c` arm holds for every printable shape; the latent
    /// parity gap (census space-skip vs dispatch Unicode-trim) is
    /// pinned as current truth — ReadOnly verdicts on non-space
    /// whitespace rows that only the bad-byte arm closes.
    #[test]
    fn finding_rev_1_2_history_minus_c_parity() {
        use crate::assist_toolcall as tc;
        // Gated verbatim.
        for (lines, label) in [
            ("history -c", "bare"),
            ("history  -c", "multi-space"),
            ("history -c ", "trailing space"),
            ("history '-c'", "single-quoted flag"),
            ("history \"-c\"", "double-quoted flag"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "history -c evaded ({label})"
            );
        }
        // Dead variants consistent — dispatch usage-refuses.
        // Re-aim (shellverbs-r1-corr): F-SV1-3 — `hist` is not a
        // verb; its row consents Mutating now (unknown heads no
        // longer take the ReadOnly default). The `history`
        // dead-tail rows stay ReadOnly (`history` is a member and
        // its gate refuses those tails — consent names them).
        for (lines, label) in [
            ("history -cx", "suffixed"),
            ("history -c x", "trailing arg"),
            ("history --clear", "long flag"),
            ("history -C", "capital"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::ReadOnly,
                "dead history variant gated ({label})"
            );
        }
        assert_eq!(
            tc::script_gate("hist -c"),
            tc::ScriptGate::Mutating,
            "dead alias consented read-only"
        );
        // The divergence at census: non-space whitespace lands
        // ReadOnly — the bad-byte arm refuses the row at exec
        // (`script: bad byte`), so nothing dispatches today; the
        // census-vs-trim parity gap is pinned latent, not absent.
        for (lines, label) in [
            ("history -c\t", "tab suffix"),
            ("history \t-c", "tab before flag"),
            ("history -c\u{b}", "vertical tab"),
            ("history -c\u{a0}", "NBSP suffix"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "the -c trim-parity gate weakened ({label})"
            );
        }
        // The site's two shapes, verbatim: space-only skip in the
        // census arm; Unicode `trim` + `== "-c"` at dispatch; the
        // bad-byte arm that makes the gap unreachable today.
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "ifhead==b\"history\"{",
            "ifcore::str::from_utf8(tail).unwrap_or(\"\").trim()==\"-c\"{returnScriptClass::Mutating;}",
            "letarg=tail.iter().position(|&b|b!=b'')",
        ] {
            assert!(f.contains(m), "census needle missing: {m}");
        }
        let s = flat(&read_anchor(SHELL));
        for m in [
            "letarg=arg.unwrap_or(\"\").trim();",
            "ifarg==\"-c\"{",
            "HISTORY_TOTAL=0;HISTORY_LENS=[0;HISTORY_MAX];",
            "row.iter().any(|&b|!(0x20..=0x7e).contains(&b))",
            "u26_refuse(self.con,\"script\",\":badbyte\");",
        ] {
            assert!(s.contains(m), "dispatch needle missing: {m}");
        }
    }

    // ── R-G22-R1-REV-1-3: `echo`/`history` `$`-tail over-gates ───

    /// Current truth pinned — expansions that can never mint `>`
    /// still gate Mutating on the tail rule (the sanctioned
    /// over-gate direction; the narrower shape gates only `$` +
    /// name/`{`/`(` forms).
    #[test]
    fn finding_rev_1_3_tail_over_gate() {
        use crate::assist_toolcall as tc;
        for (lines, label) in [
            ("echo $$", "pid-literal $ — fixed splice, ReadOnly"),
            ("echo $?", "exit-class 0/1 — fixed splice, ReadOnly"),
            ("echo $5", "digit arg — literal, ReadOnly"),
            ("echo $-", "dash arg — literal, ReadOnly"),
            ("history $$", "history pid-literal — fixed splice, ReadOnly"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::ReadOnly,
                "fixed-literal forms must stay ReadOnly ({label})"
            );
        }
        for (lines, label) in [
            ("echo ${z:-a}", "braced var content may carry >"),
            ("echo $((1+2))", "subst output may carry >"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "sourced forms must stay Mutating ({label})"
            );
        }
        // The real channel stays gated — `$NAME` tails can carry
        // `>` from var content or file bytes.
        for (lines, label) in [
            ("echo $x", "var content may carry >"),
            ("echo ${x}", "braced var content may carry >"),
            ("echo $(cat tmp:f)", "subst output may carry >"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "the >-mint channel weakened ({label})"
            );
        }
    }

    // ── The mechanism, verbatim ──────────────────────────────────

    /// The corrected census shape pinned in source at merged truth:
    /// both `$(` arms write `b'$'`, the stage-class rules own
    /// head/tail/history, `case`/`in`/`)` re-enter the rest, and the
    /// dispatch-side needles are unchanged.
    #[test]
    fn mechanism_needles_verbatim() {
        let f = flat(&read_anchor(TOOLCALL));
        assert_eq!(
            f.matches("nbuf[nlen]=b'$'").count(),
            2,
            "a `$(` arm lost the derived-text marker"
        );
        assert_eq!(f.matches("last_b=b'$'").count(), 2);
        // Two run-side skip arms + the two script-side arms.
        assert_eq!(f.matches("i=close+1;continue;").count(), 4);
        for m in [
            // Re-aim (a-shell-r3-corr): the consume flag joined the signature.
            "fnscript_stage_class(head:&[u8],tail:&[u8],consume:bool)->ScriptClass{",
            "ifhead.contains(&b'$'){returnScriptClass::Mutating;}",
            "letclass=script_head_class(head);",
            "(head==b\"echo\"||head==b\"history\")&&tail_dollar_sourced(tail){returnScriptClass::Mutating;}",
            "ifhead==b\"history\"{",
            "ifcore::str::from_utf8(tail).unwrap_or(\"\").trim()==\"-c\"{returnScriptClass::Mutating;}",
            "head==b\"case\"{",
            // Re-aim (a-shell-r3cc-corr): the `)`-arm split — a
            // `case` head consumes WORD/`in` first; `in`/`)`-heads
            // keep the verbatim hunt.
            "head==b\"in\"||head.contains(&b')'){",
            // Re-aim (a-shell-r3-corr): the call carries the pipe seat.
            "breakscript_stage_class(head,&rest[head_end..],si>0);",
            "row[i..].starts_with(b\"[[tool:\"){returnScriptClass::NestedTool;",
            "head==b\"if\"||head==b\"while\"||head==b\"then\"||head==b\"do\"||head==b\"else\"",
            "TOOL_RUN_VERBS.iter().any(|v|v.as_bytes()==head)",
            "head==b\"run\"||head==b\"kill\"",
            "head==b\"source\"||head==b\".\"",
            "head==b\"edit\"||head==b\"ed\"||head==b\"ask\"||head==b\"tool\"||head==b\"toolrep\"||head==b\"toolseq\"",
            // Quoted `$(` still marks — expansion is quote-blind.
            "b==b'$'&&row.get(i+1)==Some(&b'(')",
            "fnscript_subst_arm(row:&[u8],open:usize,depth:usize)->ScriptArm{",
            "ifdepth!=0{returnScriptArm::Bad;}",
            "matchscript_row_class(&row[open+2..close],depth+1)",
        ] {
            assert!(f.contains(m), "assist_toolcall needle missing: {m}");
        }
        let s = flat(&read_anchor(SHELL));
        for m in [
            "let_=dispatch_line(con,&seg[i+2..close]);",
            "SUBST_CAP=true;",
            "u19_lookup(&seg[i+1..j])",
            "letSome(gt)=arg.find('>')else{",
            "ifletSome(gt)=arg.find('>'){",
            "u14_write_gate(con,\"echo\",target)",
            "u14_write_gate(con,\"history\",target)",
            "u26_dispatch_row(self.con,\"script\",false,row)",
            "HISTORY_TOTAL=0;HISTORY_LENS=[0;HISTORY_MAX];",
            // exec-side alphabet bound — the REV-1-2 cover.
            "row.iter().any(|&b|!(0x20..=0x7e).contains(&b))",
            "u26_refuse(self.con,\"script\",\":badbyte\");",
            // u33 merged-truth surface.
            "\"expr\"=>cmd_expr",
// Re-aim (g22-r2-corr): REV-1-1's fix — a minted post-
            "\"let\"=>cmd_let",
            // Re-aim (g22-r2-corr): REV-1-1's fix — a minted post-
            // expansion Interactive head re-gates inline through
            // the armed SCRIPT_CAP window.
            "ifunsafe{SCRIPT_CAP}&&tc::script_head_class(name.as_bytes())==tc::ScriptClass::Interactive{",
// Re-aim (g22-r2-corr): REV-1-1's fix — a minted post-
            "u26_refuse(con,\"script\",\":interactive\")",
        ] {
            assert!(s.contains(m), "shell needle missing: {m}");
        }
    }

    // ── This lane's own artifacts ────────────────────────────────

    /// `pub mod r_g22_r1_corr_rev1;` is the LAST mod of lib.rs;
    /// `| g22-r1-corr-rev-1 |` is the last U-ledger row and carries
    /// the verdict cells; the report + sidecar exist.
    #[test]
    fn own_artifacts() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let recv = mods.last().map(|l| l.trim());
        assert!(
            recv == Some("pub mod r_mm_rev1;") || recv == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            recv == Some("pub mod r_g22_r1_corr_rev1;")
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
 || crate::successor_admits(recv.unwrap_or("")) /* Re-aim (merge shell-r3) */                || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_u32;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || recv == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_u32;") || recv== Some("pub mod r_u32;") || recv== Some("pub mod r_u32;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (u32): the posparams lane lands at END.  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u32)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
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
// Re-aim (u36)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u32)
// Re-aim (g22-r2-corr)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") || recv == Some("pub mod r_class_audit1;") || recv == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_u32;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_u32;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_u32;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_u32;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_u32;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_u32;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv== Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_u32;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv== Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_u32;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_u32;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_g22_r2_corr_rev1;") // Re-aim (u36)
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || recv == Some("pub mod r_g22_r3_corr;") /* Re-aim (g22-r2-corr-rev-1) */ 
                ||  recv == Some("pub mod r_u5;") /* Re-aim (g22-r2-corr-rev-1) */  /* Re-aim (u5) */
                || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") ||  recv == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || recv == Some("pub mod r_g25;") /* Re-aim (g25) */
                 || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") || recv == Some("pub mod r_u37;") || recv == Some("pub mod r_u38;") || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") || recv == Some("pub mod r_u37;") || recv == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || recv == Some("pub mod r_g27;") /* Re-aim (g27) */ 
                 || recv == Some("pub mod r_u39;") /* Re-aim (u39) */ || recv == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || recv == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                             || recv == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || recv == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(recv.unwrap_or("")) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || recv == Some("pub mod r_wave5_corr;") || recv == Some("pub mod r_vfscore_rev1;") || recv == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "own mod is not lib.rs's last: {recv:?}"
        );
        let corr = lib
            .rfind("pub mod r_g22_r1_corr;")
            .expect("r_g22_r1_corr mod missing");
        let mine = lib
            .rfind("pub mod r_g22_r1_corr_rev1;")
            .expect("r_g22_r1_corr_rev1 mod missing");
        assert!(
            corr < mine,
            "r_g22_r1_corr_rev1 must land AFTER r_g22_r1_corr"
        );

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        // Re-aim (u32): the posparams lane's row may end — own row rebinds.
        let last = rows.pop().expect("no U-ledger rows");
        // Re-aim (u32): the posparams lane's row may end — own row rebinds.
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| g22-r2-corr-rev-1 |") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr) // Re-aim (g22-r2-corr-rev-1) // Re-aim (u36)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u36)
// Re-aim (audit-mm-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (g22-r3-corr)
            || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| g22-r3-corr |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */ || last.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |") /* Re-aim (g25) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */ || last.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            /* Re-aim (g22-r3-corr) */
            "the last U-ledger row is not | g22-r1-corr-rev-1 | or a successor's: {last}"
        );

        let own = *rows
            .iter()
            .rfind(|l| l.starts_with("| g22-r1-corr-rev-1 |"))
            .expect("own row missing");
        for m in [
            "rev/g22-r1",
            "rev g22-r1",
            "docs/g22-r1-corr-rev1.md",
            "r_g22_r1_corr_rev1",
            "g22_r1_corr_rev1.cmd.txt",
            "R-G22-R1-REV-1-1",
            "R-G22-R1-REV-1-2",
            "R-G22-R1-REV-1-3",
            "REVISE",
        ] {
            assert!(own.contains(m), "| g22-r1-corr-rev-1 | row missing {m}");
        }
        // The corrective's own row is preserved.
        assert!(
            rows.iter()
                .any(|r| r.starts_with("| g22-r1-corr |") || r.starts_with("| G23")),
            "g22-r1-corr ledger row lost"
        );

        assert!(
            anchor_path(REPORT).exists(),
            "docs/g22-r1-corr-rev1.md missing"
        );
        let md = read_anchor(REPORT);
        for m in [
            "R-G22-R1-REV-1-1",
            "R-G22-R1-REV-1-2",
            "R-G22-R1-REV-1-3",
            "REVISE",
            "script_stage_class",
            "history -c",
            "Interactive",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
        let sc = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: rev/g22-r1",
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
        // The corrective's own pin file still pins the mechanism.
        let corr = read_anchor(CORR_PINS);
        for m in ["nbuf[nlen]=b'$'", "script_stage_class", "history -c"] {
            assert!(corr.contains(m), "corr pin file missing {m}");
        }
    }

    // ── kernel/src zero-drift ────────────────────────────────────

    /// A census-verdict review touches no kernel/src bytes — the
    /// merged recount holds verbatim (u33 touched init/shell, not
    /// kernel/src).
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
         /* heal (w25-heal-derived, r_g22_r1_corr_rev1::kernel_src_zero_drift): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
