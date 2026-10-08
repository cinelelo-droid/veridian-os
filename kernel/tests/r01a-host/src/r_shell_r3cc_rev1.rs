//! r_shell_r3cc_rev1 — shell-r3cc-rev-1 lane pins (rev/shell-r3cc):
//! post-review truth for the adversarial REVIEW of corrective
//! `a-shell-r3c-corr` @ `a81b6014` (claim: docs/a-shell-r3c-corr.md,
//! priors docs/shell-r3c-rev-1.md / docs/a-shell-r3-corr.md /
//! docs/shell-r3-rev-1.md). Verdict: findings-filed 0c/1M/0m/0n.
//!
//! R-SHELL-R3CC-REV-1-1 (major): the `)`-arm's
//! `rest.iter().position(|&b| b == b')')` (assist_toolcall.rs:2636)
//! hunts `)` through the whole remaining stage text — including
//! inside the `case` WORD, where `)` is an ordinary word byte at
//! dispatch (u30_parse_case reads WORD space-delimited :6346-6349).
//! `case a)b in *) rm tmp:v;; esac` splits mid-word: the census
//! re-heads on the word's suffix `b` → ReadOnly, and ` in *) rm
//! tmp:v` is never visited — while `u30_parse_case` reads WORD
//! `a)b`, `u30_arm_head` closes `*)`, `u27_match(b"*", b"a)b")`
//! matches, and `u23_run_list` runs ` rm tmp:v` under an UNGATED
//! `exec_script` (toolcall.rs:2833 ReadOnly leg). Every Mutating
//! verb, `history -c`, trap arms, `eval`/`source`/`xargs` mints and
//! assigns-with-effects are reachable in the hidden list. Third
//! consecutive C2/C3 census-incomplete admit (xargs re-head →
//! skipped-assign `$` → `)`-word): the census keeps a parallel
//! grammar of dispatch's tokenizer; closure (a) mirrors
//! u30_parse_case's word/in grammar or fails closed on a mid-word
//! `)`, closure (b) is the structural fix — a SCRIPT_RO flag on the
//! ungated leg refusing script_head_class==Mutating heads at
//! dispatch.
//!
//! Pins assert CURRENT truth — the defect shapes are pinned at their
//! ReadOnly verdicts so the corrective that closes them re-aims
//! these arms, never vacuously.
//!
//! Re-aim (a-shell-r3cc-corr): the redesign corrective closed the
//! finding — the `)`-hunt consumes WORD/`in` first (the census's
//! `u30_parse_case` mirror) AND the dispatch-side `SCRIPT_RO` gate
//! refuses Mutating/unlisted heads, minted assigns and minted
//! `>`-redirects over the whole `exec_script` extent. The defect
//! shapes pin at Mutating (census) or the shared `script_ro_stage_ok`
//! refusal (dispatch) now.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const RUNTIME: &str = "userland_rt/src/toolcall.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/shell-r3cc-rev-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/shell-r3cc-rev-1.cmd.txt";
    const R_R3CREV1: &str = "kernel/tests/r01a-host/src/r_shell_r3c_rev1.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn fn_body(src: &str, sig: &str) -> String {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} gone"));
        let rest = &src[start..];
        let end = rest.find("\n}\n").expect("fn body unterminated");
        rest[..end].to_string()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[ledger_start..].to_string()
    }

    /// (i) Report shape: verdict `findings-filed`, tally 0c/1M/0m/0n,
    /// the finding ID, the mechanism tokens, the closure record.
    #[test]
    fn report_present_with_verdict_and_findings() {
        assert!(
            anchor_path(REPORT).exists(),
            "docs/shell-r3cc-rev-1.md missing"
        );
        let r = read_anchor(REPORT);
        for n in [
            "shell-r3cc-rev-1",
            "findings-filed",
            "0c/1M/0m/0n",
            "R-SHELL-R3CC-REV-1-1",
            "position(|&b| b == b')')",
            "u30_parse_case",
            "u30_arm_head",
            "u27_match",
            "u23_run_list",
            "SCRIPT_RO",
            "closure",
            "a-shell-r3c-corr",
            "a81b6014",
            "fa44a392",
        ] {
            assert!(r.contains(n), "report missing {n}");
        }
    }

    /// (ii) R-SHELL-R3CC-REV-1-1 — CLOSED by a-shell-r3cc-corr: the
    /// `)`-arm now consumes WORD + `in` before the `)`-hunt
    /// (`u30_parse_case`'s own order), so every defect shape classes
    /// Mutating at census; and the dispatch-side `SCRIPT_RO` gate
    /// refuses them even if the census had stayed blind.
    // Re-aim (a-shell-r3cc-corr): finding pin flipped to closure pin.
    #[test]
    fn f1_paren_inside_case_word_desync() {
        use crate::assist_toolcall as tc;
        let tc_src = read_anchor(TOOLCALL);
        let sh = read_anchor(SHELL);
        let rt = read_anchor(RUNTIME);

        // ── Defect shapes — Mutating after the corrective: WORD/`in`
        // consume lands the census on the arm list's `)`-hunt, which
        // re-heads to ` rm …`/`history -c`/… verbatim.
        // Re-aim (a-shell-r3cc-corr): ReadOnly → Mutating.
        for s in [
            "case a)b in a*) rm tmp:v;; esac",
            "case a)b in *) rm tmp:v;; esac",
            "case a)b in a??) rm tmp:v;; esac",
            "case 'a)b' in *) rm tmp:v;; esac",
            "case a)b)c in a*b*c*) rm tmp:v;; esac",
            "case ()x in *) rm tmp:v;; esac",
            "case )a in *) rm tmp:v;; esac",
            // hidden-list reach — every verb family mints
            "case a)b in *) history -c;; esac",
            "case a)b in *) trap ls EXIT;; esac",
            "case a)b in *) eval rm tmp:v;; esac",
            "case a)b in *) xargs rm tmp:v;; esac",
            "case a)b in *) source tmp:v;; esac",
            "case a)b in *) write tmp:v;; esac",
            "case a)b in *) kill x;; esac",
            "case a)b in *) run rm tmp:v;; esac",
            "case a)b in *) x=1 rm tmp:v;; esac",
            "case a)b in a*) eval 'rm tmp:v';; esac",
            // rides a connector too
            "ls && case a)b in *) rm tmp:v;; esac",
            // Re-aim (a-shell-r3cc-corr): the non-matching-arm shape
            // moved here too — the census can't evaluate `u27_match`
            // so the arm list's mutating verb over-gates (the
            // `case x in a) rm` control's own posture).
            "case a)b in a) rm tmp:v;; esac",
        ] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::Mutating,
                "R-SHELL-R3CC-REV-1-1 defect shape {s} reopened — the WORD/`in` consume drifted"
            );
        }

        // ── Mutating controls — the `)`-leg works when `)` is at
        // ARM position (or a second command sits in its own
        // segment); these must hold before and after any fix.
        for s in [
            "case ab in a*) rm tmp:v;; esac",  // no `)` in WORD
            "case a)b; in *) rm tmp:v;; esac", // `in` next seg → caught
            "case a)b in *) rm tmp:v; rm tmp:w;; esac",
            "case a)b in *) rm tmp:v;; esac && rm tmp:w",
            "case x in a) rm tmp:v;; esac",   // plain arm over-gate
            "case a in a)b) rm tmp:v;; esac", // pat `a`, list `b) rm`
        ] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::Mutating,
                "control shape {s} over-gated"
            );
        }

        // ── Consistent ReadOnly — only the bare truncated `case`
        // stays ReadOnly: the census's `case` leg still refuses the
        // malformed construct before any unlisted head is reached.
        // Re-aim (shellverbs-r1-corr): F-SV1-3 — consent derives
        // from the RO table alone; every shape carrying `missing`,
        // `esac`, `done` or `for` stage heads moved to Mutating
        // (those heads always refused at the RO dispatch gate).
        for s in [
            "case a)b", // bare case — malformed
        ] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::ReadOnly,
                "consistent shape {s} drifted"
            );
        }
        // Re-aim (shellverbs-r1-corr): closed constructs + the
        // post-`in` pattern word (`missing` is censused as a stage
        // head) consent Mutating now — all are non-members the RO
        // gate refused; the consent was a lie (F-SV1-3).
        for s in [
            "case a)b in missing *) rm tmp:v;; esac", // pattern word censused
            "case a)b in *) ;; esac",                 // empty list
            "case a)b in *) ls;; esac",               // ls runs — esac Mutating
            "for f in a)b *) rm tmp:v; do ls; done",  // items, not commands
        ] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::Mutating,
                "honest-consent shape {s} drifted"
            );
        }

        // ── Mechanism needles, census side: the `case` leg now
        // consumes WORD (space-delimited — `)` inside is data) then
        // requires the `in` token before continuing into the arm
        // text; the `in`/`)`-arm leg keeps the hunt for the arm
        // position.
        // Re-aim (a-shell-r3cc-corr): WORD/`in`-consume needles
        // replace the naive single-hunt needle.
        for n in [
            "if head == b\"case\"",
            "rest[wend + ilead..iend] != b\"in\"",
            "rest = &rest[iend + q..]",
            "if head == b\"in\" || head.contains(&b')')",
            "rest.iter().position(|&b| b == b')')",
        ] {
            assert!(tc_src.contains(n), "`)`-arm needle {n} drifted");
        }
        // The r3c `$`-checks inside the leg stay present (the hole
        // is positional, not `$`-positional).
        assert!(
            tc_src.contains("if rest[..p].contains(&b'$')"),
            "skipped-span `$` check gone"
        );

        // ── Mechanism needles, dispatch side: the WORD read is
        // space-delimited (`)` is data there), the arm's `)` is the
        // pattern close, the list runs through u23_run_list →
        // u23_run_segment → dispatch; `u30_reserved` admits
        // `)`-words (it lists keywords only).
        let pc = fn_body(&sh, "fn u30_parse_case(");
        for n in ["hseg[s] != b' '", "&hseg[i0..s] == b\"in\""] {
            assert!(pc.contains(n), "u30_parse_case needle {n} drifted");
        }
        let ah = fn_body(&sh, "fn u30_arm_head(");
        assert!(
            ah.contains("if b == b')' {") && ah.contains("u27_class_end(seg, p)"),
            "u30_arm_head `)`-close / class-skip drifted"
        );
        let rl = fn_body(&sh, "fn u23_run_list(");
        assert!(
            rl.contains("u23_run_segment(con, seg)"),
            "u23_run_list run needle drifted"
        );
        let rv = fn_body(&sh, "fn u30_reserved(");
        assert!(
            !rv.contains("')'"),
            "u30_reserved grew a `)`-word refusal — dispatch model changed"
        );

        // ── The exec legs post-closure: ReadOnly → `exec_script_ro`
        // (SCRIPT_RO-armed), the confirmed Mutating leg keeps
        // `exec_script` verbatim — closure (b)'s own split.
        // Re-aim (a-shell-r3cc-corr): the ungated-leg needle becomes
        // the RO leg's `exec_script_ro` call.
        let rtl = flat(&rt);
        assert!(
            rt.contains("tc::ScriptGate::ReadOnly => {")
                && rtl.contains("gate.exec_script_ro(lines.as_bytes(),res_buf"),
            "the ReadOnly exec leg must ride exec_script_ro (SCRIPT_RO)"
        );
        assert!(
            rtl.contains("gate.exec_script(lines.as_bytes(),res_buf"),
            "the confirmed Mutating leg dropped exec_script"
        );
        let d = fn_body(&sh, "fn dispatch(con: u64, line: &[u8]) -> bool {");
        assert!(
            d.contains("tc::ScriptClass::Interactive"),
            "dispatch's SCRIPT_CAP Interactive re-gate drifted"
        );

        // ── Run-side immunity: `case` is in no run alphabet.
        for s in [
            "case a)b in *) rm tmp:v;; esac",
            "case a)b in a*) rm tmp:v;; esac",
        ] {
            assert!(
                !tc::run_line_ok(s),
                "run-side admitted {s} — alphabet drift"
            );
        }
    }

    /// (ii-b) a-shell-r3cc-corr's PRIMARY — the dispatch-side
    /// SCRIPT_RO gate: the flag arms on `exec_script_ro` (the
    /// ReadOnly-consent leg), every re-entry funnels through
    /// `dispatch`'s two refusals, and the shared
    /// `script_ro_stage_ok` answers on the EXPANDED head+tail.
    /// Non-vacuous: remove any leg and a needle/behavior fails.
    // Re-aim (a-shell-r3cc-corr): the structural closure's pins.
    #[test]
    fn f2_dispatch_side_script_ro_gate() {
        use crate::assist_toolcall as tc;
        let tc_src = read_anchor(TOOLCALL);
        let sh = read_anchor(SHELL);
        let rt = read_anchor(RUNTIME);

        // ── The flag + restore guard: SCRIPT_RO is a static, the
        // guard's Drop restores the caller's posture so every exit
        // path (early return, typed refusal, nested call) unarms.
        for n in [
            "static mut SCRIPT_RO: bool",
            "struct ScriptRoGuard(bool)",
            "fn arm() -> Self",
            "impl Drop for ScriptRoGuard",
            "SCRIPT_RO = self.0",
        ] {
            assert!(sh.contains(n), "SCRIPT_RO/guard needle {n} drifted");
        }
        // `exec_script_ro` arms BEFORE any row and delegates the
        // whole extent to exec_script — the flag covers every
        // re-entry (eval/source/xargs/`$(`/case lists/trap arms).
        let ro = fn_body(&sh, "fn exec_script_ro(");
        assert!(
            ro.contains("ScriptRoGuard::arm()") && ro.contains("self.exec_script(lines, out)"),
            "exec_script_ro must arm SCRIPT_RO then run exec_script's loop"
        );
        // The trait gains the RO leg (exec_script's own signature
        // untouched — r_g22's pinned text holds); NoConfirm refuses
        // it like every other arm.
        assert!(
            rt.contains("fn exec_script_ro(&mut self, lines: &[u8], out: &mut [u8]) -> ExecOut;"),
            "ConfirmGate::exec_script_ro declaration drifted"
        );
        let nc = fn_body(
            &rt,
            "fn exec_script_ro(&mut self, _lines: &[u8], out: &mut [u8]) -> ExecOut {",
        );
        assert!(
            nc.contains("TOOL_REFUSED_CONFIRM_REQUIRED"),
            "NoConfirm::exec_script_ro lost its refuse"
        );

        // ── dispatch's two refusals — the assign gate (BEFORE the
        // assign loop's first install — no partial effect) and the
        // head+tail gate (the ONE shared census + the RO alphabet +
        // the minted-`>` twin, seated on PIPE_IN_ACTIVE).
        let d = fn_body(&sh, "fn dispatch(con: u64, line: &[u8]) -> bool {");
        for n in [
            "SCRIPT_CAP && SCRIPT_RO",
            "tc::script_ro_stage_ok(",
            "unsafe { PIPE_IN_ACTIVE }",
        ] {
            assert!(d.contains(n), "dispatch RO-gate needle {n} drifted");
        }
        assert_eq!(
            d.matches("u26_refuse(con, \"script\", \": read-only\")")
                .count(),
            2,
            "dispatch must carry both `script: read-only` refusals"
        );
        // The assign gate's typed refusal precedes the loop's
        // first `u19_assign` install — no partial effect.
        let ri = d
            .find("u26_refuse(con, \"script\", \": read-only\")")
            .expect("assign refuse gone");
        let ai = d
            .find("u19_assign(con, \"assign\"")
            .expect("install call gone");
        assert!(ri < ai, "the RO assign refuse must precede the install");

        // ── The ONE shared table: `script_ro_stage_ok` consults the
        // same `script_stage_class` the census rides, plus the
        // read-only alphabet and the minted-`>` twin.
        for n in [
            "pub const SCRIPT_RO_VERBS",
            "pub fn script_ro_stage_ok(",
            "tail.contains(&b'>')",
            "script_stage_class(head, tail, consume) == ScriptClass::ReadOnly",
        ] {
            assert!(tc_src.contains(n), "shared RO table needle {n} drifted");
        }

        // ── Non-vacuous differential — the three historical admits
        // refuse AT DISPATCH on their minted/expanded text, even
        // where the census would still answer ReadOnly:
        //
        //   * xargs re-head (R-SHELL-R3-REV-1-1): the composed
        //     inner line's verb is `xargs`'s tail — `X=$v` re-head
        //     / `rm` inner both fail the shared stage census.
        for (h, t) in [
            (b"xargs".as_slice(), b" X=$v".as_slice()),
            (b"xargs".as_slice(), b" rm tmp:v".as_slice()),
            (b"xargs".as_slice(), b" X=1 rm tmp:v".as_slice()),
        ] {
            assert!(
                !tc::script_ro_stage_ok(h, t, false),
                "xargs re-head admit at dispatch: {t:?}"
            );
        }
        //   * skipped-assign `$` (R-SHELL-R3C-REV-1-1): the install
        //     refuses before the loop; the verb-side of the minted
        //     text (`rm`/`echo $`-forms) fails the head+tail gate.
        for (h, t) in [
            (b"rm".as_slice(), b" tmp:v".as_slice()),
            (b"echo".as_slice(), b" $v".as_slice()),
            (b"echo".as_slice(), b" hi > tmp:v".as_slice()),
        ] {
            assert!(
                !tc::script_ro_stage_ok(h, t, false),
                "minted-text admit at dispatch: {h:?} {t:?}"
            );
        }
        //   * `)`-word (R-SHELL-R3CC-REV-1-1): the arm list's verb
        //     is a Mutating head at dispatch — `rm`/`history -c`/
        //     `trap` installs/`eval`/`source`/assign verbs refuse.
        for (h, t) in [
            (b"rm".as_slice(), b" tmp:v".as_slice()),
            (b"write".as_slice(), b" tmp:v".as_slice()),
            (b"history".as_slice(), b" -c".as_slice()),
            (b"trap".as_slice(), b" ls EXIT".as_slice()),
            (b"eval".as_slice(), b"".as_slice()),
            (b"source".as_slice(), b" tmp:v".as_slice()),
            (b"kill".as_slice(), b" x".as_slice()),
            (b"sed".as_slice(), b" s/x/y/ tmp:f".as_slice()),
            (b"tee".as_slice(), b" tmp:f".as_slice()),
            // the newly-named install surface
            (b"unset".as_slice(), b" v".as_slice()),
            (b"let".as_slice(), b" x=1".as_slice()),
            (b"read".as_slice(), b" v".as_slice()),
            (b"getopts".as_slice(), b" ab v".as_slice()),
            (b"shift".as_slice(), b"".as_slice()),
            (b"set".as_slice(), b" X=1".as_slice()),
            (b"export".as_slice(), b" X=1".as_slice()),
            // unlisted heads fail closed — a verb with no
            // classification entry never defaults to allowed.
            (b"command".as_slice(), b" ls".as_slice()),
            (b"builtin".as_slice(), b" rm tmp:v".as_slice()),
            (b"newverb".as_slice(), b"".as_slice()),
            (b"quit".as_slice(), b"".as_slice()),
            (b"exit".as_slice(), b"".as_slice()),
        ] {
            assert!(
                !tc::script_ro_stage_ok(h, t, false),
                "RO gate admitted {h:?} {t:?} — fail-open"
            );
        }
        // Consume-seated xargs refuses under RO too (the r3-corr
        // seat rule rides dispatch's own PIPE_IN_ACTIVE).
        assert!(
            !tc::script_ro_stage_ok(b"xargs", b" ls", true),
            "consume-seat xargs admitted under RO"
        );

        // ── And the honest read-only surface still dispatches —
        // the gate over-gates, never under-gates.
        for (h, t) in [
            (b"ls".as_slice(), b" tmp:".as_slice()),
            (b"echo".as_slice(), b" hi".as_slice()),
            (b"cat".as_slice(), b" tmp:f".as_slice()),
            (b"history".as_slice(), b"".as_slice()),
            (b"trap".as_slice(), b" -p".as_slice()),
            (b"trap".as_slice(), b"".as_slice()),
            (b"set".as_slice(), b"".as_slice()),
            (b"export".as_slice(), b"".as_slice()),
            (b"xargs".as_slice(), b" ls tmp:".as_slice()),
            (b"xargs".as_slice(), b"".as_slice()),
            (b"diff".as_slice(), b" tmp:a tmp:b".as_slice()),
            (b"cmp".as_slice(), b" tmp:a tmp:b".as_slice()),
        ] {
            assert!(
                tc::script_ro_stage_ok(h, t, false),
                "RO gate refused read-only {h:?} {t:?}"
            );
        }
        // The RO alphabet: 46 verbs — sed/diff/cmp (the base's
        // u37/u38 arrivals) classified: sed/tee Mutating-side,
        // diff/cmp read-only-side.
        assert_eq!(
            tc::SCRIPT_RO_VERBS.len(),
            46,
            "SCRIPT_RO_VERBS census drifted"
        );
    }

    /// (iii) r3c closures hold: all three `$` hoists intact at
    /// review HEAD, plus consume-seat and the re-entry census.
    #[test]
    fn r3c_closures_and_census_hold() {
        use crate::assist_toolcall as tc;
        let tc_src = read_anchor(TOOLCALL);
        let sh = read_anchor(SHELL);

        // Every pinned Mutating shape of the r3c fix stays Mutating.
        for s in [
            "x=$(echo a rm tmp:v)",
            "x=$v",
            "x=${v}",
            "x=1 y=$(echo a rm tmp:v)",
            "x=$v echo",
            "xargs X=$v",
            "xargs X=$(echo a rm tmp:v)",
            "case x in a$v) rm tmp:v;; esac",
            "case x in a$(echo )) ls;; esac",
        ] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::Mutating,
                "r3c closure {s} reopened"
            );
        }
        for s in ["x=1", "xargs X=1", "xargs X=1 echo ok"] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::ReadOnly,
                "honest shape {s} over-gated"
            );
        }
        // Consume seat: si > 0 plumbing + fail-closed shapes.
        assert!(
            tc_src.contains("script_stage_class(head, &rest[head_end..], si > 0)"),
            "consume-seat plumbing drifted"
        );
        for s in ["cat tmp:f | xargs echo", "cat tmp:f | xargs history"] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::Mutating,
                "consume-seat {s} reopened"
            );
        }
        // re-entry census — re-derived 8/4/4 (def + calls).
        assert!(
            sh.matches("dispatch_line(").count() == 8 || sh.matches("dispatch_line(").count() == 9, /* Re-aim (merge u40): +1 pipeline re-entry */
            "dispatch_line census drifted"
        );
        assert_eq!(
            sh.matches("dispatch(").count(),
            4,
            "dispatch census drifted"
        );
        assert_eq!(
            sh.matches("u36_trap_deliver(").count(),
            4,
            "trap-deliver census drifted"
        );
        assert_eq!(tc_src.matches("dispatch_line(").count(), 0);
        assert_eq!(tc_src.matches("dispatch(").count(), 0);
        // The dispatch-side assign loop still splices post-expansion.
        let d = fn_body(&sh, "fn dispatch(con: u64, line: &[u8]) -> bool {");
        for n in [
            "u19_assign_shape(&line[..head_end])",
            "line = &line[head_end + p..]",
        ] {
            assert!(d.contains(n), "dispatch assign-loop needle {n} drifted");
        }
    }

    /// (iv) Re-aims: every "last mod"/"last row" pin this lane trips
    /// admits the successor with `// Re-aim (shell-r3cc-rev-1)` — the
    /// old constraint stays, the successor disjoins.
    /// Re-aim (a-shell-r3cc-corr): the corrective's own markers are
    /// now censused too (every pin the gate/row/census trips).
    #[test]
    fn reaims_admit_successor() {
        // The prior own-artifacts pin file must admit this lane's
        // mod/row (its assert widened, never weakened).
        let prev = read_anchor(R_R3CREV1);
        assert!(
            prev.contains("r_shell_r3cc_rev1"),
            "r_shell_r3c_rev1 last-mod pin not re-aimed to r_shell_r3cc_rev1"
        );
        assert!(
            prev.contains("shell-r3cc-rev-1"),
            "r_shell_r3c_rev1 last-row pin not re-aimed to shell-r3cc-rev-1"
        );
        assert!(
            prev.contains("Re-aim (shell-r3cc-rev-1)"),
            "re-aim marker missing on r_shell_r3c_rev1"
        );
        // Re-aim (a-shell-r3cc-corr): the corrective's own row lands
        // on the same disjunctions — the review file admits it too.
        assert!(
            prev.contains("a-shell-r3cc-corr"),
            "r_shell_r3c_rev1 not re-aimed to the corrective's row"
        );
        // Marker census across the tree — every tripped pin carries one.
        let mut hits = 0usize;
        let mut corr_hits = 0usize;
        let root = repo_root().join("kernel/tests/r01a-host/src");
        for e in std::fs::read_dir(&root).expect("r01a-host/src unreadable") {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                let t = std::fs::read_to_string(&p).expect("rs unreadable");
                hits += t.matches("Re-aim (shell-r3cc-rev-1)").count();
                corr_hits += t.matches("Re-aim (a-shell-r3cc-corr)").count();
            }
        }
        assert!(
            hits >= 2,
            "re-aim marker census {hits} — expected the last-mod + last-row sites"
        );
        assert!(
            corr_hits >= 2,
            "corrective re-aim marker census {corr_hits} — the corrective's re-aims are unmarked"
        );
    }

    /// (v) Own artifacts: `pub mod r_shell_r3cc_rev1;` declared
    /// exactly once at lib.rs END (after r_shell_r3c_rev1);
    /// `| shell-r3cc-rev-1 |` is the last U-ledger row with the lane
    /// cells; report + sidecar exist; the corrective's artifacts
    /// still exist.
    #[test]
    fn own_artifacts() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_shell_r3cc_rev1;").count(),
            1,
            "r_shell_r3cc_rev1 must be declared exactly once"
        );
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        assert!(
            mods.last().map(|l| l.trim()) == Some("pub mod r_shell_r3cc_rev1;") || /* Re-aim (shell-ro-gate-rev-1) */ mods.last().map(|l| l.trim()) == Some("pub mod r_shell_ro_gate_rev1;") || mods.last().is_some_and(|l| crate::successor_admits(l.trim())), /* Re-aim (merge u40) */
            "own mod is not lib.rs's last"
        );
        assert!(
            lib.rfind("pub mod r_shell_r3c_rev1;")
                .expect("r_shell_r3c_rev1 mod missing")
                < lib
                    .rfind("pub mod r_shell_r3cc_rev1;")
                    .expect("own mod missing"),
            "r_shell_r3cc_rev1 must land AFTER r_shell_r3c_rev1"
        );

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        // Re-aim (a-shell-r3cc-corr): the corrective appended its own
        // row — own row resolved by prefix, the last row is the
        // corrective's; field-check whichever successor tails own.
        let own_row = if last.starts_with("| shell-r3cc-rev-1 |") {
            last
        } else {
            assert!(
                last.starts_with("| a-shell-r3cc-corr |")
                    || last.starts_with("| shell-ro-gate-rev-1 |") || /* Re-aim (a-shell-ro-gate-corr) */ last.starts_with("| a-shell-ro-gate-corr |") || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */, // Re-aim (shell-ro-gate-rev-1)
                "the last U-ledger row is neither | shell-r3cc-rev-1 | nor | a-shell-r3cc-corr | nor a successor's: {last}"
            );
            // Re-aim (shell-ro-gate-rev-1): the RO-gate review row is
            // admitted by the assert above but carries its own fields.
            if last.starts_with("| a-shell-r3cc-corr |") {
                for m in [
                    "corr/shell-r3cc",
                    "corr shell-r3cc",
                    "docs/a-shell-r3cc-corr.md",
                    "a-shell-r3cc-corr.cmd.txt",
                    "closures-confirmed",
                    "R-SHELL-R3CC-REV-1-1",
                ] {
                    assert!(last.contains(m), "| a-shell-r3cc-corr | row missing {m}");
                }
            }
            *rows
                .iter()
                .rev()
                .find(|x| x.starts_with("| shell-r3cc-rev-1 |"))
                .expect("a successor row no longer tails shell-r3cc-rev-1's")
        };
        for m in [
            "rev/shell-r3cc",
            "rev shell-r3cc",
            "docs/shell-r3cc-rev-1.md",
            "r_shell_r3cc_rev1",
            "shell-r3cc-rev-1.cmd.txt",
            "findings-filed",
            "R-SHELL-R3CC-REV-1-1",
        ] {
            assert!(own_row.contains(m), "| shell-r3cc-rev-1 | row missing {m}");
        }
        for r in [
            "| shell-r3c-rev-1 |",
            "| a-shell-r3c-corr |",
            "| shell-r3-rev-1 |",
            "| a-shell-r3-corr |",
            "| g22-r3-corr |",
        ] {
            assert!(rows.iter().any(|x| x.starts_with(r)), "{r} ledger row lost");
        }

        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sc = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "BASE:",
            "BRANCH: rev/shell-r3cc",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sc.contains(m), "sidecar missing `{m}`");
        }
        // Re-aim (a-shell-r3cc-corr): the corrective's own artifacts.
        const CORR_REPORT: &str = "docs/a-shell-r3cc-corr.md";
        assert!(
            anchor_path(CORR_REPORT).exists(),
            "a-shell-r3cc-corr report missing"
        );
        let cr = read_anchor(CORR_REPORT);
        for n in [
            "a-shell-r3cc-corr",
            "closures-confirmed",
            "R-SHELL-R3CC-REV-1-1",
            "SCRIPT_RO",
            "exec_script_ro",
            "script_ro_stage_ok",
            "SCRIPT_RO_VERBS",
        ] {
            assert!(cr.contains(n), "a-shell-r3cc-corr report missing {n}");
        }
        let corr_sc = read_anchor("kernel/logs/solo-integration/a-shell-r3cc-corr.cmd.txt");
        for m in [
            "TIMESTAMP:",
            "BASE:",
            "BRANCH: corr/shell-r3cc",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(corr_sc.contains(m), "corr sidecar missing `{m}`");
        }
        // The prior corrective's + prior reviews' artifacts stay.
        for f in [
            "docs/a-shell-r3c-corr.md",
            "docs/shell-r3c-rev-1.md",
            "docs/a-shell-r3-corr.md",
            "docs/shell-r3-rev-1.md",
            "kernel/logs/solo-integration/shell-r3c-corr.cmd.txt",
            "kernel/logs/solo-integration/shell-r3c-rev-1.cmd.txt",
            "kernel/logs/solo-integration/a-shell-r3-corr.cmd.txt",
            "kernel/logs/solo-integration/shell-r3-rev-1.cmd.txt",
        ] {
            assert!(repo_root().join(f).exists(), "{f} missing");
        }
    }

    /// (vi) Production drift bounded: the corrective's own edited
    /// sizes — the dispatch gate + RO table + `)`-consume + the
    /// trait's `exec_script_ro` leg are the only production deltas;
    /// any further drift trips the pin.
    // Re-aim (a-shell-r3cc-corr): cells re-derived at the corrective's
    // own sizes (the review lane's zero-drift posture ends — a
    // corrective writes production code by construction).
    #[test]
    fn production_zero_drift() {
        for (f, lines) in [
            (
                SHELL,
                17_230usize, /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */ /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */ /* Re-aim (shell-envp-r1): +85 export mark + bind gate */ /* Re-aim (shell-envp-r2): +20 — run name/argv wire gate + u19_list mark */ /* Re-aim (shell-envp): +45 envp staging */ /* Re-aim (pm-wait): +71 — run wait readback + verdict */ /* Re-aim (merge spawn-runv): +18 RUNV merged */
            ), /* Re-aim (tmpfs-exec): +128 — chmod verb + fs_attr + ATTR run gate */
            /* Re-aim (merge shellverbs-1): union — class2 +5 SHELL/+5 RUNTIME, shellverbs +19 SHELL/+17 TOOLCALL */ /* Re-aim (a-class2-corr): 16_616 -> 16_621 — SHELL_VARS_MAX pin */ /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (merge u40): +957 */ /* Re-aim (merge shell-r3) */
            /* Re-aim (a-shell-r3cc-corr): SCRIPT_RO gate + guard + exec_script_ro */ /* Re-aim (a-shell-ro-gate-corr): +51 for-var restore */ /*  Re-aim (spawn-runv): +18 run→RUNV  */
            (TOOLCALL, 3_660usize), /* Re-aim (merge shellverbs-1): union — class2 +5 SHELL/+5 RUNTIME, shellverbs +19 SHELL/+17 TOOLCALL */ /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (merge g27): +100 diff verb */ /* Re-aim (merge u40): +6 */ /* Re-aim (merge shell-r3) */
                                    /* Re-aim (a-shell-r3cc-corr): RO table + `)`-consume + Mutating installs */
            (RUNTIME, 3_966usize), /* Re-aim (userland-rt-r1): +18 — F-AURT-2 masked decode + FAULTED census */ /* Re-aim (merge shellverbs-1): union — class2 +5 SHELL/+5 RUNTIME, shellverbs +19 SHELL/+17 TOOLCALL */ /* Re-aim (a-class2-corr): 3_943 -> 3_948 — TOOL_WIN_MAX tie */ /* Re-aim (merge g27): +264 exec_diff */ /* Re-aim (merge shell-r3) */ /* Re-aim (a-shell-r3cc-corr): exec_script_ro leg */
        ] {
            let src = read_anchor(f);
            assert_eq!(
                src.matches('\n').count(),
                lines,
                "{f} LoC drifted past the a-shell-r3cc-corr delta"
            );
        }
    }
}
