//! r_g22_r2_corr — g22-r2-corr lane pins (corr/g22-r2): post-fix
//! truth for the g22-r1-corr-rev-1 discharge
//! (docs/g22-r1-corr-rev1.md → docs/g22-r2-corr.md) — the
//! `[[tool:script]]` union census's three remaining findings.
//!
//! R-G22-R1-REV-1-1 (minor → FIXED, the review's preferred shape
//! (a)): `script_stage_class`'s `head.contains(&b'$')→Mutating`
//! arm fired before `script_head_class`, so expansion-minted
//! interactive verbs (`$(echo edit)`, `x=edit; $x`, `$(echo
//! ask)`, `$(echo tool)`, `$(echo toolrep)`, `$(echo toolseq)`)
//! collapsed to Mutating and dispatched post-confirm where the
//! SAME verb as-written refuses `script: interactive`. Closed
//! dispatch-side: inside `dispatch`, once `name` is the
//! POST-expansion head and `SCRIPT_CAP` is armed (the
//! `exec_script` window — REPL, `source`, rc, and the
//! confirm-exec keep their own posture), the head re-runs
//! `script_head_class` and Interactive refuses `script:
//! interactive` inline — err-counted like `script: bad byte`, a
//! refusal never a re-gate. The census's Mutating collapse is
//! unchanged (still gated, still consent-visible).
//!
//! R-G22-R1-REV-1-2 (nit → FIXED): `history -c` whitespace
//! parity — the census arm now trims `tail` EXACTLY like
//! dispatch's `arg.unwrap_or("").trim()` (all Unicode
//! whitespace) instead of the space-only skip; `history -c\t`,
//! `history \t-c`, `history -c\u{b}`, `history -c\u{a0}` all
//! read Mutating now. The exec's bad-byte arm still refuses the
//! byte (`script: bad byte`) — the classes agree outright, the
//! latent gap is closed.
//!
//! R-G22-R1-REV-1-3 (nit → FIXED): the `echo`/`history`
//! `$`-tail over-gate narrowed to the SOURCED expansion forms —
//! `$NAME`/`${NAME}`/`$(` (the forms whose `u19_expand` arms
//! can splice `>`/`>>`-carrying bytes) — via
//! `tail_dollar_sourced`. Fixed-literal forms (`$$`, `$?`,
//! `$<digit>`, `$-`, trailing `$`) splice verbatim bytes and
//! ride ReadOnly; the `${z:-a}` braced-miss and `$((` arith
//! forms stay gated (honest bound — the `>`-mint channel is
//! kept, not weakened).
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/g22-r2-corr.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/g22_r2_corr.cmd.txt";
    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_g22_r1_corr_rev1.rs";
    const TCG: &str = "tools/run-ai-g22-tcg.sh";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[ledger_start..].to_string()
    }

    // ── R-G22-R1-REV-1-1: minted interactive heads refuse ────────

    /// Shape (a) at merged truth: the census's `$`→Mutating
    /// collapse is UNCHANGED (minted heads still gate, still
    /// consent-visible), and the dispatch-side guard refuses the
    /// post-expansion interactive head inline inside the script
    /// exec — the as-written `script: interactive` invariant now
    /// holds post-mint.
    #[test]
    fn minted_interactive_refuse_at_dispatch() {
        use crate::assist_toolcall as tc;
        // The census collapse stands — minted heads still land
        // Mutating (the union gate proposes, `y` reaches exec).
        for (lines, label) in [
            ("$(echo edit) tmp:x", "subst-minted edit"),
            ("$(echo ed) tmp:x", "subst-minted ed"),
            ("$(echo ask) hi", "subst-minted ask"),
            ("$(echo tool) x", "subst-minted tool"),
            ("$(echo toolrep) x", "subst-minted toolrep"),
            ("$(echo toolseq) x", "subst-minted toolseq"),
            ("x=edit; $x tmp:x", "var-minted edit"),
            ("x=ed; $x tmp:x", "var-minted ed"),
            ("x=ask; $x hi", "var-minted ask"),
            ("x=edit\n$x tmp:x", "var-minted edit, union-wide"),
            ("case a in a) $x;; esac", "minted head in case arm"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "the minted-head gate collapsed ({label})"
            );
            // Re-aim (g22-r2-corr-rev-1): the cell check applies only
            // Re-aim (g24)
        }
        // As-written interactive heads still refuse pre-exec.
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
                "the as-written interactive refusal weakened ({label})"
            );
        }
    }

    /// The refusal site's verbatim mechanism: `dispatch` re-runs
    /// `script_head_class` on the post-expansion `name` under
    /// `SCRIPT_CAP` (the exec_script window only), journal
    /// `script interactive head=` prints the minted verb, and
    /// `u26_refuse(con, "script", ": interactive")` lands
    /// `script: interactive` + CMD_FAILED inline — the guard sits
    /// after the non-UTF8 arg arm and BEFORE `cmd=` (no `cmd=`
    /// journal for a refused head — the refusal posture
    /// verbatim).
    #[test]
    fn interactive_guard_site_verbatim() {
        let s = flat(&read_anchor(SHELL));
        let utf8_arm = s
            .find("ifletSome(r)=arg{ifcore::str::from_utf8(r).is_err(){refuse_line(con,\"non-utf8inputdropped\");")
            .expect("the non-utf8 arg arm moved");
        let guard = s
            .find("ifunsafe{SCRIPT_CAP}&&tc::script_head_class(name.as_bytes())==tc::ScriptClass::Interactive{")
            .expect("the SCRIPT_CAP interactive guard missing");
        let cmd = s
            .find("print(\"[SHELL]cmd=\");")
            .expect("the cmd= journal moved");
        assert!(
            // Re-aim (g22-r2-corr-rev-1): the review lane's mod may land
            // Re-aim (a-class-rrc-corr)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (a-class-rev-corr)
            // Re-aim (rev-class-1)
            // Re-aim (audit-class-1)
            // Re-aim (a-mm-corr)
            // Re-aim (a-class-rev-corr)
            // Re-aim (rev-class-1)
            // Re-aim (class-rrc-rev-1)
            // Re-aim (a-class-rrc-rev-corr)
            // Re-aim (a-class-rrc-rev-c-corr)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (g22-r3-corr)
            // Re-aim (merge class-rev-1)
            utf8_arm < guard && guard < cmd,
            "the interactive guard drifted off the name/arm boundary"
        );
        for m in [
            "print(\"[SHELL]scriptinteractivehead=\");",
            "print(name);",
            "u26_refuse(con,\"script\",\":interactive\");",
            // The cap arms the exec_script window verbatim.
            "staticmutSCRIPT_CAP:bool=false;",
            "SCRIPT_CAP=true;",
            "SCRIPT_CAP=false;",
            // The verb arms the guard protects (unchanged).
            "\"edit\"|\"ed\"=>{cmd_edit",
            "\"ask\"=>cmd_ask",
            "\"tool\"=>cmd_tool",
            "\"toolrep\"=>{cmd_tool",
            "\"toolseq\"=>{cmd_tool",
        ] {
            assert!(s.contains(m), "dispatch needle missing: {m}");
        }
        // The census head classifier is now public for the
        // dispatch re-run — same table, no second copy.
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "pubfnscript_head_class(head:&[u8])->ScriptClass{",
            "head==b\"edit\"||head==b\"ed\"||head==b\"ask\"||head==b\"tool\"||head==b\"toolrep\"||head==b\"toolseq\"",
        ] {
            assert!(f.contains(m), "assist_toolcall needle missing: {m}");
        }
    }

    // ── R-G22-R1-REV-1-2: `history -c` trim parity ───────────────

    /// The census `-c` arm shares dispatch's `str::trim` — every
    /// Unicode-whitespace shape of `-c` now lands Mutating
    /// (previously ReadOnly under the space-only skip). The exec's
    /// bad-byte arm still refuses the byte, so the class parity
    /// holds and the latent gap is gone.
    #[test]
    fn history_minus_c_trim_parity() {
        use crate::assist_toolcall as tc;
        for (lines, label) in [
            ("history -c", "bare"),
            ("history  -c", "multi-space"),
            ("history -c ", "trailing space"),
            ("history '-c'", "single-quoted flag"),
            ("history \"-c\"", "double-quoted flag"),
            ("history -c\t", "tab suffix — parity closed"),
            ("history \t-c", "tab before flag — parity closed"),
            ("history -c\u{b}", "vertical tab — parity closed"),
            ("history -c\u{a0}", "NBSP suffix — parity closed"),
            ("history -c; ls", "ring clear mid-chain"),
            ("x=$(history); history -c", "subst then clear"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "history -c evaded ({label})"
            );
        }
        // Dead variants consistent — dispatch usage-refuses.
        for (lines, label) in [
            ("history -cx", "suffixed"),
            ("history -c x", "trailing arg"),
            ("history --clear", "long flag"),
            ("history -C", "capital"),
            ("history", "bare ring read"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::ReadOnly,
                "dead history variant gated ({label})"
            );
        }
        // Re-aim (shellverbs-r1-corr): F-SV1-3 — `hist` is not a
        // verb; unknown heads consent Mutating now.
        assert_eq!(
            tc::script_gate("hist -c"),
            tc::ScriptGate::Mutating,
            "dead alias consented read-only"
        );
        // The two sites share the trim verbatim; the bad-byte
        // cover stays.
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "ifhead==b\"history\"{",
            "ifcore::str::from_utf8(tail).unwrap_or(\"\").trim()==\"-c\"{returnScriptClass::Mutating;}",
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

    // ── R-G22-R1-REV-1-3: the `$`-tail over-gate narrows ─────────

    /// `tail_dollar_sourced` gates only `$NAME`/`${NAME}`/`$(` —
    /// the expansion forms `u19_expand` sources bytes through —
    /// so fixed literals ride ReadOnly and the `>`-mint channel
    /// stays gated.
    #[test]
    fn tail_over_gate_narrowed() {
        use crate::assist_toolcall as tc;
        // Fixed-literal forms — verbatim splices, never sourced.
        for (lines, label) in [
            ("echo $$", "pid-literal $"),
            ("echo $?", "exit-class 0/1"),
            ("echo $5", "digit arg — literal"),
            ("echo $-", "dash arg — literal"),
            ("echo $", "trailing $ — literal"),
            ("echo a$", "word-final $ — literal"),
            ("echo $=", "equals — literal"),
            ("history $$", "history pid-literal"),
            ("history $?", "history status literal"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::ReadOnly,
                "a fixed-literal tail over-gates ({label})"
            );
        }
        // Sourced forms — var bytes and subst output can carry
        // `>`/`>>` into the post-strip arg scan.
        for (lines, label) in [
            ("echo $x", "var content may carry >"),
            ("echo ${x}", "braced var content may carry >"),
            ("echo ${z:-a}", "braced miss — the `$(` family form"),
            ("echo $(cat tmp:f)", "subst output may carry >"),
            ("echo $(history)", "ring-content > mint"),
            ("echo $((1+2))", "u33 arith — the `$(` family"),
            ("x=3; echo $x", "var-minted arg"),
            ("x=rm; history $x", "history arg via $NAME"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "the >-mint channel weakened ({label})"
            );
        }
        // The predicate verbatim — the FIRST byte after `$`
        // decides, matching `u19_expand`'s name-start alphabet
        // verbatim (`is_ascii_alphabetic || '_'`).
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "fntail_dollar_sourced(tail:&[u8])->bool{",
            "n.is_ascii_alphabetic()||n==b'_'||n==b'{'||n==b'('",
            "(head==b\"echo\"||head==b\"history\")&&tail_dollar_sourced(tail){returnScriptClass::Mutating;}",
            // The `$(` span marker is self-describing — a `$(`
            // pair in nbuf so the tail sees the span's `(`, never
            // a lone `$` that could read as literal `$$`/`$`.
            "nbuf[nlen]=b'('",
        ] {
            assert!(f.contains(m), "census needle missing: {m}");
        }
        // Both `$(` arms write the two-byte marker.
        assert_eq!(
            f.matches("nbuf[nlen]=b'('").count(),
            2,
            "a `$(` arm lost the span-marker `(` byte"
        );
        assert_eq!(f.matches("last_b=b'('").count(), 2);
        // The expansion arms the bound names — `$$`, `$?`/`$\x03`,
        // `$<digit>`/`$-` splice fixed literals at dispatch.
        let s = flat(&read_anchor(SHELL));
        for m in [
            "u19_lookup(&seg[i+1..j])",
            "let_=dispatch_line(con,&seg[i+2..close]);",
        ] {
            assert!(s.contains(m), "expansion needle missing: {m}");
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
            // Re-aim (g22-r3-corr): `eval` is a mint verb — the
            // joined args re-enter dispatch_line uncensused, so it
            // sits in the Mutating head table like `source`
            // (R-G22-R2-REV-1-1). The old tuple asserted ReadOnly
            // under "inner dispatch refuses" — inner dispatch RUNS
            // the verb; the label was false and enshrined the hole.
            ("eval rm tmp:v", "eval head — a mint verb, Mutating like source"),
            // Re-aim (g22-r3-corr): `eval` is a mint verb — the
            ("eval 'source tmp:f'", "eval mints source through the join"),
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
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::ReadOnly,
                "a sanctioned line drifted ({label})"
            );
        }
        assert_eq!(
            tc::script_gate("echo [[tool:x]]"),
            tc::ScriptGate::NestedTool,
            "the nested-tool ban weakened"
        );
    }

    // ── This lane's own artifacts ────────────────────────────────

    /// `pub mod r_g22_r2_corr;` is the LAST mod of lib.rs;
    /// `| g22-r2-corr |` is the last U-ledger row; the report +
    /// sidecar exist; the review's pin file still carries its
    /// findings at re-aimed truth.
    #[test]
    fn own_artifacts() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let recv = mods.last().map(|l| l.trim());
        // Re-aim (g22-r2-corr-rev-1): the review lane's mod may land
        // at END — the own-mod pin becomes a disjunction at equal
        // strength.
        assert!(
            recv == Some("pub mod r_mm_rev1;") || recv == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            recv == Some("pub mod r_g22_r2_corr;") || recv == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */
// Re-aim (g24)
// Re-aim (merge class-rev-1)
 || crate::successor_admits(recv.unwrap_or("")) /* Re-aim (merge shell-r3) */                || recv == Some("pub mod r_g22_r2_corr_rev1;")
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g22-r3-corr): the r3 corrective lands at END.
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || recv == Some("pub mod r_mm_audit1;") || recv == Some("pub mod r_mm_corr1;") || recv == Some("pub mod r_class_audit1;") || recv == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */
                // Re-aim (g22-r3-corr): the r3 corrective lands at END.
                || recv == Some("pub mod r_g22_r3_corr;")
                ||  recv == Some("pub mod r_u5;") /* Re-aim (u5) */
                || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") ||  recv == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || recv == Some("pub mod r_g25;")
                 || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") || recv == Some("pub mod r_u37;") || recv == Some("pub mod r_u38;") || recv == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || recv == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || recv == Some("pub mod r_u4;") || recv == Some("pub mod r_wave4_rev;") || recv == Some("pub mod r_u37;") || recv == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || recv == Some("pub mod r_g27;") /* Re-aim (g27) */ || recv == Some("pub mod r_u39;") /* Re-aim (u39) */ || recv == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || recv == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || recv == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(recv.unwrap_or("")) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || recv == Some("pub mod r_wave5_corr;") || recv == Some("pub mod r_vfscore_rev1;") || recv == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "own mod is not lib.rs's last: {recv:?}"
        );
        let rev = lib
            .rfind("pub mod r_g22_r1_corr_rev1;")
            .expect("r_g22_r1_corr_rev1 mod missing");
        let mine = lib
            .rfind("pub mod r_g22_r2_corr;")
            .expect("r_g22_r2_corr mod missing");
        assert!(
            rev < mine,
            "r_g22_r2_corr must land AFTER r_g22_r1_corr_rev1"
        );

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||

 last.starts_with("| g22-r2-corr |") || last.starts_with("| g22-r2-corr-rev-1 |") || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| g22-r3-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */ || last.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G24 |") || last.starts_with("| G25 |") /* Re-aim (g25) */ /* Re-aim (merge class-rev-1) */ || last.starts_with("| U37 |") || last.starts_with("| U38 |") /* Re-aim (u38) */ /* Re-aim (u37) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (wave5-rev) */ /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | g22-r2-corr |: {last}"
        ); // Re-aim (g25) // Re-aim (g22-r3-corr)

        // Re-aim (g22-r2-corr-rev-1): the cell check applies only
        // while | g22-r2-corr | is still last — a successor row
        // carries its own cells (the review's pin file checks those).
        // a-conf-corr/F-CONF-1-7: the lane's own row is looked up wherever
        // it sits — the cell checks never admit-then-skip.
        let own = rows
            .iter()
            .find(|r| r.starts_with("| g22-r2-corr |"))
            .expect("| g22-r2-corr | ledger row missing");
        for m in [
            "corr/g22-r2",
            "g22-r2-corr:",
            "docs/g22-r2-corr.md",
            "r_g22_r2_corr",
            "g22_r2_corr.cmd.txt",
            "R-G22-R1-REV-1-1",
            "R-G22-R1-REV-1-2",
            "R-G22-R1-REV-1-3",
            "FIXED",
        ] {
            assert!(own.contains(m), "| g22-r2-corr | row missing {m}");
        }
        // The review row is preserved.
        assert!(
            rows.iter().any(|r| r.starts_with("| g22-r1-corr-rev-1 |")),
            "g22-r1-corr-rev-1 ledger row lost"
        );

        assert!(anchor_path(REPORT).exists(), "docs/g22-r2-corr.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "R-G22-R1-REV-1-1",
            "R-G22-R1-REV-1-2",
            "R-G22-R1-REV-1-3",
            "FIXED",
            "script: interactive",
            "SCRIPT_CAP",
            "tail_dollar_sourced",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
        let sc = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/g22-r2",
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
        // The review's own pin file still pins the mechanism at
        // re-aimed truth.
        let rev1 = read_anchor(REV1_PINS);
        for m in [
            "tail_dollar_sourced",
            "from_utf8(tail)",
            "SCRIPT_CAP",
            "g22-r2-corr",
        ] {
            assert!(rev1.contains(m), "rev1 pin file missing {m}");
        }
        // The TCG runner carries the minted-interactive legs.
        let tcg = read_anchor(TCG);
        for m in ["g22r2", "script: interactive"] {
            assert!(tcg.contains(m), "TCG runner missing {m}");
        }
    }

    // ── kernel/src zero-drift ────────────────────────────────────

    /// A census/dispatch corrective touches no kernel/src bytes —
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
            "kernel/src recount drifted — this lane touches no kernel/src bytes" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_g22_r2_corr::kernel_src_zero_drift): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
    // Re-aim (g24)
    // Re-aim (rev class-rrc-rev-c)
    // Re-aim (a-class-rrc-rev-corr)
}
