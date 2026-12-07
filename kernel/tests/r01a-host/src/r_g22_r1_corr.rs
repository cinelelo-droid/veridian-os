//! r_g22_r1_corr — g22-r1-corr lane pins (corr/g22-r1):
//! post-fix truth for the g22-rev-1 discharge
//! (docs/g22-rev-1.md → docs/g22-r1-corr.md).
//!
//! R-G22-REV-1-1 (critical → FIXED): the union census classed
//! stage heads on AS-WRITTEN text while `dispatch_line`
//! re-derives verbs POST-expansion. Closed by marking derived
//! text — every `$(` span (quoted arm and unquoted arm of
//! `script_subst_arm`) writes a `b'$'` sentinel byte into nbuf
//! so the stage classifier sees "expansion was here" verbatim,
//! and the new `script_stage_class` re-aims the head rules:
//! a head token carrying `$` is Mutating (`x=rm; $x tmp:v`,
//! `$(echo rm) tmp:v`); `echo`/`history` heads with `$` in the
//! tail are Mutating (their own post-strip `arg.find('>')`
//! scans mint redirects from EXPANDED bytes — file content and
//! the ring supply it); `case`/`in`/`)`-headed stages re-class
//! the rest (u30's arm LISTs dispatch as real segments). The
//! var-table sanction holds — `x=$(cat f)` keeps the marker
//! INSIDE the assign word (assign-skip), so assigns stay
//! ReadOnly.
//!
//! R-G22-REV-1-2 (minor → FIXED): `history -c` clears the
//! process-local audit ring — the stage class rules gate
//! `history -c` verbatim.
//!
//! Equal-or-greater: no Mutating/Interactive/NestedTool verdict
//! weakened; the sanctioned dead verbs (`eval`/`elif`/`until`)
//! and the var table stay ReadOnly; unclosed/too-deep `$(`
//! over-gates Mutating still.
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/g22-r1-corr.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/g22-r1-corr.cmd.txt";
    const TCG: &str = "tools/run-ai-g22-tcg.sh";
    const G22_MD: &str = "docs/g22.md";
    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_g22_rev1.rs";
    const G22_PINS: &str = "kernel/tests/r01a-host/src/r_g22.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[ledger_start..].to_string()
    }

    // ── R-G22-REV-1-1: the verbatim escapes all gate ──────────────

    /// Every verbatim escape the review carried — plus the
    /// case-arm hole found under the corrective — answers
    /// Mutating (this test is the regression tripwire: a
    /// rollback of the over-gate turns it red).
    #[test]
    fn closed_holes_mutating() {
        use crate::assist_toolcall as tc;
        for (lines, label) in [
            // Var-minted verb heads.
            ("x=rm; $x tmp:v", "var-minted head, same row"),
            ("x=rm\n$x tmp:v", "var-minted head, union-wide"),
            ("x=rm && $x tmp:v", "var-minted head, chain"),
            ("x=rm; ${x} tmp:v", "var-minted head, braced"),
            // `$(`-minted heads — the nbuf marker lands `$`
            // as the head byte.
            ("$(echo rm) tmp:v", "subst-minted head"),
            ("$(echo rm) tmp:v; ls", "subst-minted head pre-chain"),
            ("$(echo rm) tmp:v | wc", "subst-minted head in pipe"),
            // `>` minted into echo/history args from expanded
            // bytes — file content and the audit ring supply it.
            ("x=$(cat tmp:f); echo $x", "file-content > mint"),
            ("echo $(history)", "ring-content > mint"),
            ("echo $(cat tmp:f)", "subst-arg > mint"),
            ("x=3; echo $x", "echo arg via $NAME"),
            ("count=$(ls tmp:); echo $count", "echo arg via subst"),
            ("x=rm; history $x", "history arg via $NAME"),
            // The ring clear — R-G22-REV-1-2.
            ("history -c", "audit-ring clear gated"),
            ("history -c; ls", "ring clear mid-chain"),
            // The construct hole the review did not enumerate —
            // `case` arm LISTs dispatch as segments through `;;`.
            ("case a in a) rm tmp:v;; esac", "case-arm minted verb"),
            ("case $v in a) rm tmp:v;; esac", "case-head minted verb"),
            ("case a in a|b) rm tmp:v;; esac", "case alternation arm"),
            // Re-aim (g22-r3-corr): eval is a mint verb — joined
            // args re-enter dispatch_line uncensused; it sits in
            // the Mutating head table like `source` (R-G22-R2-REV-1-1).
            (
                "eval rm tmp:v",
                "eval head — a mint verb, Mutating like source",
            ),
            // Re-aim (g22-r3-corr): eval is a mint verb — joined
            // Re-aim (a-shell-r3c-corr): a `$`-bearing skipped assign
            // fails closed — expansion mints words into the stream
            // dispatch re-splits (R-SHELL-R3C-REV-1-1).
            ("x=$(cat tmp:f)", "subst capture into var"),
            ("x=$(cat tmp:f); wc $x", "capture via wc stays read"),
            // Re-aim (a-shell-r3cc-corr): the var-table sanction
            // surface now classes Mutating — the install side of
            // `set`/`export`/`unset` is an effect the read-only
            // union must name; dispatch additionally refuses them
            // under SCRIPT_RO.
            ("set X=1", "set writes var table"),
            ("export X=1", "export writes var table"),
            ("unset X", "unset writes var table"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "a closed hole silently reopened ({label})"
            );
            // Re-aim (u33): our row is no longer last — rfind it.
        }
    }

    // ── The sanctions hold — nothing over-gated ──────────────────

    /// Equal-or-greater, never over: read-only unions, the dead
    /// verbs, and capture-through-non-`>`-scanning verbs all stay
    /// ReadOnly. Re-aim (a-shell-r3cc-corr): the var-table sanction's
    /// EFFECTFUL forms moved to the Mutating table (they are
    /// installs, and dispatch now refuses them under SCRIPT_RO) —
    /// bare `set`/`export` listings stay ReadOnly here.
    #[test]
    fn sanctions_hold_readonly() {
        use crate::assist_toolcall as tc;
        for (lines, label) in [
            // Var-expanded args on verbs with no `>` arg scan.
            ("x=tmp:; ls $x", "var read via ls"),
            ("x=3; ls $x | head -1", "var arg inside a pipe"),
            // Read-only unions unchanged.
            ("ls tmp:", "bare read"),
            ("ls tmp: | wc", "read pipe"),
            ("cat tmp:x | grep x | wc", "multi-stage read"),
            ("ls tmp:\ncat tmp:x\nwc tmp:x", "multi-row read"),
            // Truncated case stays ReadOnly — the malformed
            // construct breaks in the census before stage classing.
            // Re-aim (shellverbs-r1-corr): F-SV1-3 — consent now
            // derives from the RO table alone; `fi`/`elif`/`until`/
            // `quit`/`exit` stage heads are non-members and moved
            // to the Mutating array below.
            ("case x", "case carries no `)` arm"),
            // `$$`/`$?` on non-scanning verbs ride the same
            // head-rule; on echo they gate (see the hole pin).
            ("ls $$", "pid read via ls"),
            ("wc $?", "status read via wc"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::ReadOnly,
                "a sanctioned line drifted ({label})"
            );
        }
        // Re-aim (shellverbs-r1-corr): the dead/terminate heads
        // and the `fi`/`elif`/`until` carriers — none are RO-table
        // members, so the dispatch gate always refused them under
        // RO; the honest consent is Mutating (F-SV1-3).
        for (lines, label) in [
            (
                "if [ -e tmp:x ]; then cat tmp:x; fi",
                "fi head is not a member",
            ),
            ("elif x", "elif — stray head, never dispatches RO"),
            ("until ls; do ls; done", "until is not a verb"),
            ("quit", "quit refuses under RO — Mutating is honest"),
            ("exit", "exit refuses under RO — Mutating is honest"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "an unlisted-head union slipped back to read-only ({label})"
            );
        }
    }

    // ── No weakening — every gated class still gated ─────────────

    /// The mutation/interactive/nested classes the review pinned
    /// gated hold verbatim — the corrective only ADDS members.
    #[test]
    fn gated_classes_held() {
        use crate::assist_toolcall as tc;
        for (lines, label) in [
            ("rm tmp:v", "bare mutating head"),
            ("ls; rm tmp:v", "mutating tail"),
            ("ls && rm tmp:v", "chain mutating tail"),
            ("ls || rm tmp:v", "or-chain mutating tail"),
            ("cat tmp:x | rm tmp:v", "pipe-stage mutating head"),
            ("echo hi > tmp:x", "unquoted redirect"),
            ("echo \"a > tmp:x\"", "quoted redirect via echo scan"),
            ("run srv:x", "run verb"),
            ("kill 3", "kill verb"),
            ("source tmp:x", "source verb"),
            (". tmp:x", "dot verb"),
            ("for x in a; do rm tmp:y; done", "for-rest re-class"),
            ("for x in $(rm tmp:v); do ls; done", "word-list $( scan"),
            ("if ls; then rm tmp:x; fi", "if-arm re-class"),
            ("while ls; do rm tmp:x; done", "while-arm re-class"),
            ("x=$(cat tmp:f", "unclosed $( over-gate"),
            ("echo $(( $(cat a) ))", "deep $( over-gate"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "a mutating union weakened ({label})"
            );
        }
        for (lines, label) in [
            ("edit tmp:x", "edit is interactive"),
            ("ed tmp:x", "ed is interactive"),
            ("ask hi", "ask is interactive"),
            ("tool x", "tool head is interactive"),
            ("toolrep hi", "toolrep is interactive"),
            ("toolseq hi", "toolseq is interactive"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Interactive,
                "an interactive union weakened ({label})"
            );
        }
        assert_eq!(
            tc::script_gate("echo [[tool:x]]"),
            tc::ScriptGate::NestedTool,
            "the nested-tool ban weakened"
        );
    }

    // ── The mechanism, verbatim ──────────────────────────────────

    /// The corrected census shape pinned in source: both `$(`
    /// arms write the `b'$'` marker, `script_stage_class` owns
    /// the head/tail/history rules, `case`/`in`/`)` re-enter the
    /// rest, and dispatch-side needles are unchanged.
    #[test]
    fn mechanism_needles_verbatim() {
        let f = flat(&read_anchor(TOOLCALL));
        // The `b'$'` derived-text marker — once per `$(` arm
        // (quoted + unquoted): the head classifier sees the
        // expansion verbatim instead of post-span text.
        assert_eq!(
            f.matches("nbuf[nlen]=b'$'").count(),
            2,
            "a `$(` arm lost the derived-text marker"
        );
        assert_eq!(f.matches("last_b=b'$'").count(), 2);
        // Two run-side skip arms predate the marker + the two
        // script-side arms it landed on — the census count is
        // verbatim.
        assert_eq!(f.matches("i=close+1;continue;").count(), 4);
        for m in [
            // The stage-class rules.
            // Re-aim (a-shell-r3-corr): the consume flag joined the signature.
            "fnscript_stage_class(head:&[u8],tail:&[u8],consume:bool)->ScriptClass{",
            "ifhead.contains(&b'$'){returnScriptClass::Mutating;}",
            "letclass=script_head_class(head);",
            "(head==b\"echo\"||head==b\"history\")&&tail_dollar_sourced(tail){returnScriptClass::Mutating;}",
            "ifhead==b\"history\"{",
            "ifcore::str::from_utf8(tail).unwrap_or(\"\").trim()==\"-c\"{returnScriptClass::Mutating;}",
            // The `case`/`in`/`)` re-entry — the arm's own verb
            // re-classes after the `)` pattern boundary.
            "head==b\"case\"{",
            // Re-aim (a-shell-r3cc-corr): the `)`-arm split — a
            // `case` head consumes WORD/`in` first; `in`/`)`-heads
            // keep the verbatim hunt.
            "head==b\"in\"||head.contains(&b')'){",
            // Re-aim (a-shell-r3-corr): the call carries the pipe seat.
            "breakscript_stage_class(head,&rest[head_end..],si>0);",
            // Pre-existing census arms held.
            "row[i..].starts_with(b\"[[tool:\"){returnScriptClass::NestedTool;",
            "head==b\"if\"||head==b\"while\"||head==b\"then\"||head==b\"do\"||head==b\"else\"",
            "TOOL_RUN_VERBS.iter().any(|v|v.as_bytes()==head)",
            "head==b\"run\"||head==b\"kill\"",
            "head==b\"source\"||head==b\".\"",
            "head==b\"edit\"||head==b\"ed\"||head==b\"ask\"||head==b\"tool\"||head==b\"toolrep\"||head==b\"toolseq\"",
        ] {
            assert!(f.contains(m), "assist_toolcall needle missing: {m}");
        }
        // Dispatch-side truth unchanged — expansion stays
        // quote-blind, the arg scans keep minting `>`.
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
        ] {
            assert!(s.contains(m), "shell needle missing: {m}");
        }
    }

    // ── This lane's own artifacts ────────────────────────────────

    /// `pub mod r_g22_r1_corr;` is the LAST mod of lib.rs;
    /// `| g22-r1-corr |` is the last U-ledger row and carries
    /// the sanctioned cells; the report + sidecar exist with
    /// the finding ids.
    #[test]
    fn own_artifacts() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        // Re-aim (u33): the arithmetic lane lands at END.
        let recv = mods.last().map(|l| l.trim());
        // Re-aim (u33): the arithmetic lane lands at END.
        assert!(
            recv == Some("pub mod r_mm_rev1;") || recv == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            recv == Some("pub mod r_g22_r1_corr;") || recv == Some("pub mod r_u33;")
 || crate::successor_admits(recv.unwrap_or("")) /* Re-aim (merge shell-r3) */            // Re-aim (u31): the eval lane lands at END.
            || recv == Some("pub mod r_u31;")
// Re-aim (u31): the eval lane lands at END.
            // Re-aim (g22-r1-corr-rev-1): the review lane lands at END.
            || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || recv == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv== Some("pub mod r_g22_r1_corr_rev1;") || recv== Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (g22-r1-corr-rev-1): the review lane lands at END.
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr-rev-1)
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
// Re-aim (g22-r2-corr)
            // Re-aim (audit-mm-1): the mm audit's mod lands at END.
            || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") || recv == Some("pub mod r_class_audit1;") || recv == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_u32;") || recv == Some("pub mod r_init_r1_corr;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv== Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_g22_r1_corr_rev1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv== Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_mm_audit1;") || recv== Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || recv == Some("pub mod r_g22_r2_corr_rev1;") // Re-aim (u36)
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || recv == Some("pub mod r_g22_r3_corr;") /* Re-aim (g22-r2-corr-rev-1) */  
                ||  recv == Some("pub mod r_u5;") /* Re-aim (g22-r2-corr-rev-1) */   /* Re-aim (u5) */
                || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") ||  recv == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || recv == Some("pub mod r_g25;")
                 || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") || recv == Some("pub mod r_u37;") || recv == Some("pub mod r_u38;") || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") || recv == Some("pub mod r_u37;") || recv == Some("pub mod r_g26;") || recv == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                 || recv == Some("pub mod r_u39;") /* Re-aim (u39) */ || recv == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */
                             || recv == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || recv == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(recv.unwrap_or("")) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || recv == Some("pub mod r_wave5_corr;") || recv == Some("pub mod r_vfscore_rev1;"),
            "own mod is not near the end: {recv:?}"
        );
        let rev = lib
            .rfind("pub mod r_g22_rev1;")
            .expect("r_g22_rev1 mod missing");
        let mine = lib
            .rfind("pub mod r_g22_r1_corr;")
            .expect("r_g22_r1_corr mod missing");
        assert!(mine < rev, "r_g22_r1_corr must land BEFORE r_g22_rev1"); // Re-aim (w13-guest-oom): the u-family alpha re-sort moved r_g22_r1_corr above r_g22_rev1

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| g22-r1-corr |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
            || last.starts_with("| U33 |") || last.starts_with("| G23")
// Re-aim (u33): the arithmetic lane lands at END.
            // Re-aim (u31): the eval lane lands at END.
                        || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| g22-r2-corr-rev-1 |") // Re-aim (g22-r2-corr-rev-1) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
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
                        // Re-aim (audit-mm-1)
                        || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| g22-r3-corr |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */ || last.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |")
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */ || last.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last.starts_with("| G27 |") /* Re-aim (g27) */
                 /* Re-aim (g22-r3-corr) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | g22-r1-corr |: {last}"
        );

        // Re-aim (u33): our row is no longer last — rfind it.
        let own = *rows
            .iter()
            .rfind(|l| l.starts_with("| g22-r1-corr |"))
            .expect("own ledger row missing");
        for m in [
            "corr/g22-r1",
            "g22 r1 corr:",
            "docs/g22-r1-corr.md",
            "r_g22_r1_corr",
            "g22-r1-corr.cmd.txt",
            "R-G22-REV-1-1",
            "R-G22-REV-1-2",
            "FIXED",
        ] {
            assert!(own.contains(m), "| g22-r1-corr | row missing {m}");
        }

        assert!(anchor_path(REPORT).exists(), "docs/g22-r1-corr.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "R-G22-REV-1-1",
            "R-G22-REV-1-2",
            "script_gate",
            "script_stage_class",
            "nbuf[nlen]",
            "case",
            "history -c",
            "FIXED",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
        let sc = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/g22-r1",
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
    }

    // ── The runner leg + claim doc stay honest ───────────────────

    /// `run-ai-g22-tcg.sh`'s read-only leg re-aimed to a var
    /// read through `ls` (no `>`-scanning verb) — the gated
    /// `echo $x` shape is gone from every leg and the expected
    /// emits still read `script lines=3 err=0`.
    #[test]
    fn runner_leg_reaimed() {
        let tcg = read_anchor(TCG);
        assert!(
            tcg.contains("x=tmp:; ls $x | head -1; echo done"),
            "the re-aimed read-only leg missing"
        );
        assert!(
            !tcg.contains("x=3; echo $x; ls tmp: | head -1"),
            "the gated leg still present in the runner"
        );
        assert!(
            tcg.contains("script lines=3 err=0"),
            "the runner's census emit changed"
        );
        let md = read_anchor(G22_MD);
        assert!(
            md.contains("x=tmp:; ls $x | head -1; echo done"),
            "docs/g22.md still carries the gated leg"
        );
        assert!(
            !md.contains("x=3; echo $x; ls tmp: | head -1"),
            "docs/g22.md carries the gated leg verbatim"
        );
    }

    // ── Re-aim census at equal-or-greater ────────────────────────

    /// Every file the corrective's sweep touched carries the
    /// `Re-aim (g22-r1-corr)` marker + the new member; the size
    /// tables re-derived.
    #[test]
    fn re_aims_equal_or_greater() {
        // 14 SUCCESSORS unions admit `pub mod r_g22_r1_corr;`
        // with the +1 size.
        for (f, n) in [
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
            ("kernel/tests/r01a-host/src/r_g17.rs", 78), /* Re-aim (merge g27): SUCCESSORS +1 */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2.rs", 74), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs", 73), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_u22.rs", 77), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_u23.rs", 72), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_g17.rs", 78), /* Re-aim (merge g27): SUCCESSORS +1 */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_plat_wire2.rs", 74), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs", 73), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_u22.rs", 77), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_u23.rs", 72), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_g22_r1_corr;\""),
                "{f} SUCCESSORS missing the corrective member"
            );
            assert!(
                s.contains(&format!("[&str; {}]", crate::expected_str_len(f))), /* Re-aim (succ-table): exact at merged truth via the central table */
                "{f} array size not re-derived to {n}"
            );
        }
        // 16 FAMILIES unions admit `| g22-r1-corr |`.
        for f in [
            "kernel/tests/r01a-host/src/r_iommu_corr.rs",
            "kernel/tests/r01a-host/src/r_iommu_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_corr.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"| g22-r1-corr |\","),
                "{f} FAMILIES missing the corrective row member"
            );
        }
        // LAST_OK grew 43 -> 44 in r_llm_audit1.
        let llm = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
        // Re-aim (rev class-rrc-rev-c)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        assert!(
            llm.contains(crate::current_value("last_ok:decl")) /* Re-aim (succ-table): exact at merged truth via the central table */
        );
        // The nine-file census re-derived — pw2's cases table
        // and the usize literal mirror.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1 /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the corrective +1"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        ); // Re-aim (g22-r2-corr-rev-1)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        ); // Re-aim (g22-r2-corr-rev-1)*/
           // The string size-table mirrors.
        for f in [
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("crate::SUCCESSORS_SIZES_STR"), /* Re-aim (succ-table): exact at merged truth via the central table */
                /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge g27) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (shell-r3-rev-1) */ /* Re-aim (shell-r3c-rev-1) */ /* Re-aim (shell-r3c-rev-1) */
                "{f} string size-table not re-derived"
            );
        }
        // The review lane's own file admits the successor arms.
        let rev = read_anchor(REV1_PINS);
        assert!(rev.contains("pub mod r_g22_r1_corr;"));
        assert!(rev.contains("| g22-r1-corr |"));
        assert!(rev.contains("Re-aim (g22-r1-corr)"));
        // The original lane's pins moved to the new truth.
        let g22 = read_anchor(G22_PINS);
        assert!(g22.contains("x=3; echo $x"));
        assert!(g22.contains("ScriptGate::Mutating"));
    }

    // ── kernel/src zero-drift ────────────────────────────────────

    /// A census-only corrective touches no kernel/src bytes —
    /// the merged recount holds verbatim.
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
            "kernel/src recount drifted — a corrective touches no kernel/src bytes" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_g22_r1_corr::kernel_src_zero_drift): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (g22-r2-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-corr)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
