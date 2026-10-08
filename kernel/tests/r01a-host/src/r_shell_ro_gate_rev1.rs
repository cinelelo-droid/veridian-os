//! r_shell_ro_gate_rev1 — shell-ro-gate-rev-1 lane pins
//! (rev/shell-ro-gate): post-review truth for the adversarial REVIEW
//! of the redesign corrective `a-shell-r3cc-corr` @ `33628e0a`
//! (claim: docs/a-shell-r3cc-corr.md — dispatch-side SCRIPT_RO gate;
//! priors docs/shell-r3cc-rev-1.md / docs/a-shell-r3c-corr.md /
//! docs/shell-r3c-rev-1.md / docs/a-shell-r3-corr.md /
//! docs/shell-r3-rev-1.md). Verdict: findings-filed 0c/0M/1m/1n —
//! the gate design is structurally SOUND.
//!
//! Verified: `exec_script_ro` is the sole ReadOnly exec leg
//! (toolcall.rs:2847; the Mutating-approved `exec_script` at :2914
//! and NoConfirm's confirm-required refusals are the only other
//! reaches); ScriptRoGuard arm/Drop restores on every exit; the
//! shared 46-verb table + stage-census + `>`-twin + pre-install
//! assign refuse cover every dispatch bypass class (xargs re-head,
//! `$(…)` bodies, eval/source, minted heads/tails/assigns,
//! trap/history tails).
//!
//! R-SHELL-RO-GATE-REV-1-1 (minor): `for f in a b; do :; done` under
//! a ReadOnly consent installed `f=b` in SHELL_VAR persistently — the
//! FOR executor called `u19_store` directly with no restore/unset on
//! loop exit, bypassing the dispatch assign-gate. **CLOSED by
//! a-shell-ro-gate-corr**: `u19_var_snapshot` captures the prior slot
//! (or absence) before the loop and `u19_var_restore` restores/
//! `u19_unset`s on every exit — end, `break`, run-list bail,
//! table-full refuse — all under `SCRIPT_RO` only.
//!
//! R-SHELL-RO-GATE-REV-1-2 (nit): the RO posture refuses read-only
//! `echo $x`/`echo $(…)` tails (tail_dollar_sourced classes them
//! Mutating at both census and dispatch) and mid-run refuses
//! unlisted read-only heads (quit/exit/vars) — deliberate
//! fail-closed, ACCEPTED residual (a-shell-ro-gate-corr ledger row).
//!
//! Pins assert CURRENT truth — the for-var probes now pin the
//! closure mechanism (Re-aim (a-shell-ro-gate-corr)): snapshot
//! before the first store, restore on all three post-store exits.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const RUNTIME: &str = "userland_rt/src/toolcall.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/shell-ro-gate-rev-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/shell-ro-gate-rev-1.cmd.txt";
    const R_R3CCREV1: &str = "kernel/tests/r01a-host/src/r_shell_r3cc_rev1.rs";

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

    /// (i) Report shape: verdict `findings-filed`, tally
    /// 0c/0M/1m/1n, the finding IDs, the mechanism tokens.
    #[test]
    fn report_present_with_verdict_and_findings() {
        assert!(
            anchor_path(REPORT).exists(),
            "docs/shell-ro-gate-rev-1.md missing"
        );
        let r = read_anchor(REPORT);
        for n in [
            "shell-ro-gate-rev-1",
            "findings-filed",
            "0c/0M/1m/1n",
            "R-SHELL-RO-GATE-REV-1-1",
            "R-SHELL-RO-GATE-REV-1-2",
            "SOUND",
            "u19_store",
            "SCRIPT_RO",
            "SCRIPT_RO_VERBS",
            "script_ro_stage_ok",
            "exec_script_ro",
            "a-shell-r3cc-corr",
            "33628e0a",
        ] {
            assert!(r.contains(n), "report missing {n}");
        }
    }

    /// (ii) WIRING: `exec_script_ro` is the only ReadOnly-consented
    /// exec path; the ungated `exec_script` is reachable only via
    /// Mutating-approve → confirm-reparse; NoConfirm refuses both.
    /// A ReadOnly path reaching ungated `exec_script` would be
    /// critical — the pin holds the enumeration closed.
    #[test]
    fn f1_wiring_exec_script_ro_sole_ro_leg() {
        let sh = read_anchor(SHELL);
        let rt = read_anchor(RUNTIME);

        // The trait leg exists and the ReadOnly gate arm rides it.
        assert!(
            rt.contains("fn exec_script_ro(&mut self, lines: &[u8], out: &mut [u8]) -> ExecOut;"),
            "ConfirmGate::exec_script_ro decl gone"
        );
        for n in [
            "tc::ScriptGate::ReadOnly => {",
            "gate.exec_script_ro(lines.as_bytes(), res_buf)",
            "gate.exec_script(",
        ] {
            assert!(
                rt.contains(n),
                "tool_loop RO/confirm leg needle {n} drifted"
            );
        }
        // Ordering: ReadOnly arm precedes the Mutating arm that alone
        // reaches ungated exec_script — and only after propose→Approve
        // → reparse→Confirm.
        let ri = rt
            .find("gate.exec_script_ro(lines.as_bytes(), res_buf)")
            .unwrap();
        let mi = rt.find("gate.exec_script(").unwrap();
        assert!(ri < mi, "the ReadOnly exec leg moved behind Mutating");
        let ga = rt.find("gate.exec_script(").unwrap();
        let prefix = &rt[..ga];
        for n in [
            "GateVerdict::Approve => {",
            "tc::ToolCall::Confirm",
            "cl == eline",
        ] {
            assert!(
                prefix.contains(n),
                "confirm chain before exec_script missing {n}"
            );
        }
        // NoConfirm: both exec arms refuse confirm-required.
        let nc = fn_body(
            &rt,
            "fn exec_script_ro(&mut self, _lines: &[u8], out: &mut [u8]) -> ExecOut {",
        );
        assert!(
            nc.contains("TOOL_REFUSED_CONFIRM_REQUIRED"),
            "NoConfirm::exec_script_ro no longer refuses"
        );
        let ncm = fn_body(
            &rt,
            "fn exec_script(&mut self, _lines: &[u8], out: &mut [u8]) -> ExecOut {",
        );
        assert!(
            ncm.contains("TOOL_REFUSED_CONFIRM_REQUIRED"),
            "NoConfirm::exec_script no longer refuses"
        );
        // Call-site census: exactly ONE `exec_script_ro(` invocation
        // outside defs, exactly TWO `.exec_script(`/`exec_script(`
        // invocations outside defs (RO delegation + Mutating leg).
        let ro_calls = sh.matches("self.exec_script(lines, out)").count()
            + rt.matches("gate.exec_script_ro(").count();
        assert_eq!(ro_calls, 2, "exec_script_ro call-site census drifted");
        assert_eq!(
            rt.matches("gate.exec_script(").count(),
            1,
            "a second ungated exec_script call site appeared"
        );
        assert_eq!(
            rt.matches("exec_script_ro").count(),
            3,
            "exec_script_ro decl+NoConfirm-impl+site census drifted"
        );
        // The door verbs refuse confirm-required before any exec.
        assert!(
            rt.contains("confirm-required"),
            "door confirm-required refusals drifted"
        );
        // Shell impl arms the guard then delegates — verbatim chain.
        let ro = fn_body(&sh, "fn exec_script_ro(");
        for n in ["ScriptRoGuard::arm()", "self.exec_script(lines, out)"] {
            assert!(ro.contains(n), "exec_script_ro chain needle {n} drifted");
        }
        assert!(
            ro.find("ScriptRoGuard::arm()").unwrap()
                < ro.find("self.exec_script(lines, out)").unwrap()
        );
    }

    /// (iii) FLAG SCOPE + GATE SITES: static flag, Drop-restore
    /// guard, both dispatch refuse blocks ordered before
    /// `u19_assign` and `[SHELL] cmd=`.
    #[test]
    fn f2_flag_scope_and_gate_sites() {
        let sh = read_anchor(SHELL);
        for n in [
            "static mut SCRIPT_RO: bool",
            "struct ScriptRoGuard",
            "fn arm() -> Self",
            "impl Drop for ScriptRoGuard",
            "SCRIPT_RO = self.0",
            "panic = \"abort\"",
        ] {
            let hit = sh.contains(n)
                || read_anchor("shell/Cargo.toml").contains(n)
                || read_anchor("Cargo.toml").contains(n);
            assert!(hit, "flag/guard needle {n} drifted");
        }
        let d = fn_body(&sh, "fn dispatch(con: u64, line: &[u8]) -> bool {");
        for n in [
            "SCRIPT_CAP && SCRIPT_RO",
            "tc::script_ro_stage_ok(",
            "u26_refuse(con, \"script\", \": read-only\")",
            "u19_assign_shape(&line[..head_end])",
            "PIPE_IN_ACTIVE",
        ] {
            assert!(d.contains(n), "dispatch RO-gate needle {n} drifted");
        }
        // Both refuse sites precede the assign loop's install and the
        // `cmd=` dispatch trace.
        let assign_refuse = d.find("u19_assign_shape(&line[..head_end])").unwrap();
        let assign_install = d.find("u19_assign(con, \"assign\"").unwrap();
        let stage_gate = d.find("tc::script_ro_stage_ok(").unwrap();
        let cmd_trace = d.find("[SHELL] cmd=").unwrap();
        assert!(
            assign_refuse < assign_install,
            "assign refuse must precede install"
        );
        assert!(stage_gate < cmd_trace, "stage gate must precede cmd= trace");
        assert!(assign_refuse < cmd_trace);
        // Exactly two `SCRIPT_CAP && SCRIPT_RO` blocks in dispatch.
        assert_eq!(
            d.matches("SCRIPT_CAP && SCRIPT_RO").count(),
            2,
            "dispatch RO-gate census drifted"
        );
        // Trap delivery stays outside exec: the two REPL u36 sites
        // and the suppressed under-SCRIPT_CAP in-row site.
        assert_eq!(
            sh.matches("u36_trap_deliver(").count(),
            4,
            "trap-deliver census drifted"
        );
        // History writes only at the REPL site.
        assert_eq!(
            sh.matches("u28_record(").count(),
            2,
            "u28_record call census drifted (def + REPL site)"
        );
    }

    /// (iv) TABLE: `SCRIPT_RO_VERBS` is the single source the gate
    /// consults — the 46-entry table, the `>`-twin, the shared
    /// stage census — plus the behavioral admit/refuse battery.
    #[test]
    fn f3_shared_table_and_behavioral() {
        use crate::assist_toolcall as tc;
        let tc_src = read_anchor(TOOLCALL);
        for n in [
            "pub const SCRIPT_RO_VERBS",
            "[&str; 46]",
            "pub fn script_ro_stage_ok(",
            "!tail.contains(&b'>')",
            "script_stage_class(head, tail, consume) == ScriptClass::ReadOnly",
        ] {
            assert!(tc_src.contains(n), "shared RO table needle {n} drifted");
        }
        assert_eq!(
            tc::SCRIPT_RO_VERBS.len(),
            46,
            "SCRIPT_RO_VERBS census drifted"
        );

        // Refused at the gate — mutating/unlisted/minted forms.
        for (h, t) in [
            (&b"rm"[..], &b"tmp:v"[..]),
            (&b"write"[..], &b"tmp:v"[..]),
            (&b"cp"[..], &b"a b"[..]),
            (&b"mv"[..], &b"a b"[..]),
            (&b"mkdir"[..], &b"d"[..]),
            (&b"touch"[..], &b"f"[..]),
            (&b"rmdir"[..], &b"d"[..]),
            (&b"sed"[..], &b"s/a/b/ f"[..]),
            (&b"tee"[..], &b"f"[..]),
            (&b"kill"[..], &b"x"[..]),
            (&b"run"[..], &b"x"[..]),
            (&b"eval"[..], &b"ls"[..]),
            (&b"source"[..], &b"tmp:x"[..]),
            (&b"unset"[..], &b"X"[..]),
            (&b"let"[..], &b"X=1"[..]),
            (&b"read"[..], &b"X"[..]),
            (&b"getopts"[..], &b"ab X"[..]),
            (&b"shift"[..], &b""[..]),
            (&b"quit"[..], &b""[..]),
            (&b"exit"[..], &b""[..]),
            (&b"vars"[..], &b""[..]),
            (&b"for"[..], &b"f in a b"[..]),
            (&b"while"[..], &b":"[..]),
            (&b"case"[..], &b"x in"[..]),
            (&b"nosuchverb"[..], &b""[..]),
            (&b"echo"[..], &b"a>b"[..]),
            (&b"echo"[..], &b"$x"[..]),
            (&b"echo"[..], &b"$(cat tmp:x)"[..]),
            (&b"history"[..], &b"-c"[..]),
            (&b"history"[..], &b"> tmp:h"[..]),
            (&b"trap"[..], &b"ls EXIT"[..]),
            (&b"trap"[..], &b"- EXIT"[..]),
            (&b"set"[..], &b"X=1"[..]),
            (&b"export"[..], &b"X=1"[..]),
            (&b"xargs"[..], &b"rm"[..]),
            (&b"xargs"[..], &b"history -c"[..]),
        ] {
            assert!(
                !tc::script_ro_stage_ok(h, t, false),
                "gate admits ({:?},{:?})",
                core::str::from_utf8(h).unwrap(),
                core::str::from_utf8(t).unwrap()
            );
        }
        // Consume-seated xargs fails closed even with a RO inner head.
        assert!(!tc::script_ro_stage_ok(b"xargs", b" ls", true));
        assert!(!tc::script_ro_stage_ok(b"xargs", b" echo", true));
        // Admitted — the read-only core.
        for (h, t) in [
            (&b"ls"[..], &b"tmp:"[..]),
            (&b"cat"[..], &b"tmp:x"[..]),
            (&b"echo"[..], &b"hi"[..]),
            (&b"echo"[..], &b"$?"[..]),
            (&b"history"[..], &b""[..]),
            (&b"history"[..], &b"-d"[..]),
            (&b"trap"[..], &b""[..]),
            (&b"trap"[..], &b"-p"[..]),
            (&b"set"[..], &b""[..]),
            (&b"export"[..], &b""[..]),
            (&b"xargs"[..], &b"echo"[..]),
            (&b"xargs"[..], &b"echo rm"[..]),
            (&b"xargs"[..], &b"ls"[..]),
            (&b"wc"[..], &b"tmp:x"[..]),
            (&b"grep"[..], &b"x tmp:y"[..]),
            (&b"find"[..], &b"tmp: a"[..]),
            (&b"diff"[..], &b"tmp:a tmp:b"[..]),
            (&b"cmp"[..], &b"tmp:a tmp:b"[..]),
            (&b"xxd"[..], &b"tmp:x"[..]),
            (&b"test"[..], &b"-f tmp:x"[..]),
            (&b"break"[..], &b""[..]),
        ] {
            assert!(
                tc::script_ro_stage_ok(h, t, false),
                "gate refuses ({:?},{:?})",
                core::str::from_utf8(h).unwrap(),
                core::str::from_utf8(t).unwrap()
            );
        }
        // Single-source parity: the consent census and the dispatch
        // gate consult the same classifiers — the needles both live
        // in shared/src/assist_toolcall.rs.
        for n in [
            "fn script_row_class(",
            "fn script_stage_class(",
            "pub fn script_head_class(",
            "pub fn run_assign_shape(",
            "fn tail_dollar_sourced(",
        ] {
            assert!(tc_src.contains(n), "shared classifier {n} drifted");
        }
    }

    /// (v) R-SHELL-RO-GATE-REV-1-1 — CLOSED by a-shell-ro-gate-corr:
    /// under SCRIPT_RO the `for` var's prior slot state is snapshotted
    /// pre-loop and restored/`u19_unset` on every exit (end, break,
    /// run-list bail, table-full refuse). Non-vacuous: each needle
    /// fails if the snapshot, a restore site, or the exit ordering
    /// is removed. Re-aim (a-shell-ro-gate-corr).
    #[test]
    fn f4_for_var_restored_on_every_exit() {
        use crate::assist_toolcall as tc;
        let sh = read_anchor(SHELL);
        let tc_src = read_anchor(TOOLCALL);

        // Consent-side: `for` rows class Mutating.
        // Re-aim (shellverbs-r1-corr): F-SV1-3 — `for`/`done` are not
        // RO-table members, so the dispatch gate always refused
        // these rows under RO; consenting them ReadOnly was the
        // asymmetry this lane closed. ReadOnly now derives from
        // the single table alone.
        for s in [
            "for f in a b; do :; done",
            "for f in a b; do ls; done",
            "for f in $(cat tmp:x); do echo ok; done",
            "for PATH_F in z; do :; done",
        ] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::Mutating,
                "for-row consent {s} drifted — Mutating is honest"
            );
        }
        // `for` is not a dispatch verb — the table has no seat for it
        // (and needn't): construct executors never dispatch the head.
        assert!(
            !tc::SCRIPT_RO_VERBS.iter().any(|v| *v == "for"),
            "for in SCRIPT_RO_VERBS — gate now sees the construct?"
        );
        assert!(!tc::script_ro_stage_ok(b"for", b"f in a b", false));

        // Mechanism: the FOR executor snapshots the prior slot under
        // SCRIPT_RO (u19_var_snapshot before LOOP_ACTIVE=true) and
        // restores via u19_var_restore on EVERY post-store exit —
        // table-full refuse, run-list bail, loop end (break/normal).
        // Slice the arm as [u19_store site … `case` arm) — the whole
        // post-store loop tail (break/cont, LOOP_ACTIVE clear, `true`).
        let spos = sh
            .find("u19_store(nm, &rest[o as usize..(o + l) as usize]")
            .expect("for u19_store needle drifted");
        let cpos = sh.find("c.kind == U30_CASE").expect("case arm gone");
        assert!(spos < cpos, "for arm must precede the case arm");
        let pre = &sh[spos.saturating_sub(1600)..spos];
        for n in [
            "LOOP_ACTIVE = true",
            "u23_for_parse",
            "FOR_MAX_WORDS",
            // Re-aim (a-shell-ro-gate-corr): the snapshot arms only
            // under the flag, between parse and LOOP_ACTIVE=true.
            "if unsafe { SCRIPT_RO }",
            "Some(u19_var_snapshot(nm))",
        ] {
            assert!(pre.contains(n), "for-arm pre-store needle {n} drifted");
        }
        let p_parse = pre.find("u23_for_parse").unwrap();
        let p_snap = pre.find("Some(u19_var_snapshot(nm))").unwrap();
        let p_flag = pre.find("LOOP_ACTIVE = true").unwrap();
        assert!(
            p_parse < p_snap && p_snap < p_flag,
            "for-arm order drifted: parse → snapshot → LOOP_ACTIVE"
        );
        let post_for = &sh[spos + "u19_store(nm,".len()..cpos];
        assert!(
            post_for.contains("LOOP_ACTIVE = false"),
            "for-arm loop-exit clear drifted"
        );
        // The restore rides all three post-store exits — the
        // table-full refuse, the run-list bail (`return false`), and
        // the loop end (normal + `break` both fall to it).
        assert_eq!(
            post_for.matches("u19_var_restore(nm, save)").count(),
            3,
            "a for-exit lost its u19_var_restore — R-SHELL-RO-GATE-REV-1-1 reopens"
        );
        let bail = post_for.find("return false;").expect("for bail arm gone");
        assert!(
            post_for[..bail].contains("u19_var_restore(nm, save)"),
            "the run-list bail exits without restoring"
        );
        // Snapshot/restore pair — capture existing slot or absence,
        // write back or unset.
        let snap = fn_body(&sh, "fn u19_var_snapshot(name: &[u8])");
        for n in [
            "u19_slot(name)?",
            "copy_from_slice",
            "Some((buf, vlen, exp[i]))", /* Re-aim (shell-envp-r1): snapshot carries the export mark */
        ] {
            assert!(snap.contains(n), "u19_var_snapshot needle {n} drifted");
        }
        let rst = fn_body(&sh, "fn u19_var_restore(name: &[u8]");
        for n in [
            "Some((buf, len, exp))", /* Re-aim (shell-envp-r1): restore re-arms the export mark */
            "u19_store(name, &buf[..len])",
            "None => u19_unset(name)",
        ] {
            assert!(rst.contains(n), "u19_var_restore needle {n} drifted");
        }
        // u19_store is the sole persistent var writer and the for
        // arm is its only non-dispatch caller.
        assert!(sh.contains("fn u19_store(name: &[u8], val: &[u8]) -> bool {"));
        assert_eq!(
            sh.matches("u19_store(nm,").count(),
            1,
            "a second for-style u19_store site appeared"
        );
        // u19_slot reuse = same-name overwrite (the install can
        // clobber an existing var).
        let store = fn_body(&sh, "fn u19_store(name: &[u8], val: &[u8]) -> bool {");
        for n in [
            "u19_slot(name)",
            "nlens[i] = name.len() as u8",
            "vlens[i] = val.len() as u8",
        ] {
            assert!(store.contains(n), "u19_store needle {n} drifted");
        }
        // u23_for_parse bounds name (≤24B shape) and words (≤64B).
        let parse = fn_body(&sh, "fn u23_for_parse<'t>(");
        for n in [
            "u19_name_shape(nm)",
            "nm.len() > SHELL_VAR_NAME_MAX",
            "p - s > SHELL_VAR_VAL_MAX",
            "FOR_MAX_WORDS",
        ] {
            assert!(parse.contains(n), "u23_for_parse bound {n} drifted");
        }
        // The census has no `for` keyword leg — the head rides the
        // default stage leg (rest is item metadata).
        let stage_loop = fn_body(&tc_src, "for seg in nbuf[..nlen].split(|&b| b == 0x02) {");
        assert!(
            !stage_loop.contains("b\"for\""),
            "a for-specific census leg appeared — re-aim the residual"
        );
        // Asymmetry pin: the bare assign stage refuses at dispatch
        // while the for install slips past — both pinned.
        assert_eq!(
            tc::script_gate("f=b"),
            tc::ScriptGate::ReadOnly,
            "bare-assign census posture drifted"
        );
        // (dispatch refuses `f=b` under SCRIPT_RO before install —
        // pinned in f2's ordering asserts.)
    }

    /// (vi) Re-aims: every "last mod"/"last row" pin this lane trips
    /// admits the successor with `// Re-aim (shell-ro-gate-rev-1)` —
    /// the old constraint stays, the successor disjoins.
    #[test]
    fn reaims_admit_successor() {
        let prev = read_anchor(R_R3CCREV1);
        assert!(
            prev.contains("r_shell_ro_gate_rev1"),
            "r_shell_r3cc_rev1 last-mod pin not re-aimed to r_shell_ro_gate_rev1"
        );
        assert!(
            prev.contains("shell-ro-gate-rev-1"),
            "r_shell_r3cc_rev1 last-row pin not re-aimed to shell-ro-gate-rev-1"
        );
        assert!(
            prev.contains("Re-aim (shell-ro-gate-rev-1)"),
            "re-aim marker missing on r_shell_r3cc_rev1"
        );
        // Marker census across the tree — every tripped pin carries one.
        let mut hits = 0usize;
        let root = repo_root().join("kernel/tests/r01a-host/src");
        for e in std::fs::read_dir(&root).expect("r01a-host/src unreadable") {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                let t = std::fs::read_to_string(&p).expect("rs unreadable");
                hits += t.matches("Re-aim (shell-ro-gate-rev-1)").count();
            }
        }
        assert!(
            hits >= 2,
            "re-aim marker census {hits} — expected the last-mod + last-row sites"
        );
        // Re-aim (a-shell-ro-gate-corr): the corrective's flips carry
        // their own marker across the tree.
        let mut chits = 0usize;
        for e in std::fs::read_dir(&root).expect("r01a-host/src unreadable") {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                let t = std::fs::read_to_string(&p).expect("rs unreadable");
                chits += t.matches("Re-aim (a-shell-ro-gate-corr)").count();
            }
        }
        assert!(
            chits >= 8,
            "a-shell-ro-gate-corr re-aim marker census {chits} — expected the LoC + closure sites"
        );
    }

    /// (vii) Own artifacts: `pub mod r_shell_ro_gate_rev1;` declared
    /// exactly once at lib.rs END (after r_shell_r3cc_rev1);
    /// `| shell-ro-gate-rev-1 |` is the last U-ledger row with the
    /// lane cells; report + sidecar exist; priors' artifacts stay.
    #[test]
    fn own_artifacts() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_shell_ro_gate_rev1;").count(),
            1,
            "r_shell_ro_gate_rev1 must be declared exactly once"
        );
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        assert!(
            mods.last().map(|l| l.trim()) == Some("pub mod r_shell_ro_gate_rev1;")
                || mods
                    .last()
                    .is_some_and(|l| crate::successor_admits(l.trim())), /* Re-aim (merge u40) */
            "own mod is not lib.rs's last"
        );
        assert!(
            lib.rfind("pub mod r_shell_r3cc_rev1;")
                .expect("r_shell_r3cc_rev1 mod missing")
                < lib
                    .rfind("pub mod r_shell_ro_gate_rev1;")
                    .expect("own mod missing"),
            "r_shell_ro_gate_rev1 must land AFTER r_shell_r3cc_rev1"
        );

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        // Re-aim (a-shell-ro-gate-corr): the corrective's row tails
        // this lane's; field-check whichever successor tails own.
        let own_row = if last.starts_with("| shell-ro-gate-rev-1 |") {
            last
        } else {
            assert!(
                last.starts_with("| a-shell-ro-gate-corr |") || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */,
                "the last U-ledger row is neither | shell-ro-gate-rev-1 | nor | a-shell-ro-gate-corr |: {last}"
            );
            if last.starts_with("| a-shell-ro-gate-corr |") {
                for m in [
                    "corr/shell-ro-gate",
                    "corr shell-ro-gate",
                    "docs/a-shell-ro-gate-corr.md",
                    "a-shell-ro-gate-corr.cmd.txt",
                    "closures-confirmed",
                    "R-SHELL-RO-GATE-REV-1-1",
                ] {
                    assert!(last.contains(m), "| a-shell-ro-gate-corr | row missing {m}");
                }
            }
            *rows
                .iter()
                .rev()
                .find(|x| x.starts_with("| shell-ro-gate-rev-1 |"))
                .expect("a successor row no longer tails shell-ro-gate-rev-1's")
        };
        for m in [
            "rev/shell-ro-gate",
            "rev shell-ro-gate",
            "docs/shell-ro-gate-rev-1.md",
            "r_shell_ro_gate_rev1",
            "shell-ro-gate-rev-1.cmd.txt",
            "findings-filed",
            "0c/0M/1m/1n",
            "R-SHELL-RO-GATE-REV-1-1",
        ] {
            assert!(
                own_row.contains(m),
                "| shell-ro-gate-rev-1 | row missing {m}"
            );
        }
        for r in [
            "| a-shell-r3cc-corr |",
            "| shell-r3cc-rev-1 |",
            "| a-shell-r3c-corr |",
            "| shell-r3c-rev-1 |",
            "| a-shell-r3-corr |",
            "| shell-r3-rev-1 |",
            "| g22-r3-corr |",
        ] {
            assert!(rows.iter().any(|x| x.starts_with(r)), "{r} ledger row lost");
        }

        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sc = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "BASE:",
            "BRANCH: rev/shell-ro-gate",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sc.contains(m), "sidecar missing `{m}`");
        }
        // The corrective's + priors' artifacts stay; this lane's
        // corrective lands its own pair.
        for f in [
            "docs/a-shell-ro-gate-corr.md",
            "kernel/logs/solo-integration/a-shell-ro-gate-corr.cmd.txt",
            "docs/a-shell-r3cc-corr.md",
            "docs/shell-r3cc-rev-1.md",
            "docs/a-shell-r3c-corr.md",
            "docs/shell-r3c-rev-1.md",
            "docs/a-shell-r3-corr.md",
            "docs/shell-r3-rev-1.md",
            "kernel/logs/solo-integration/a-shell-r3cc-corr.cmd.txt",
            "kernel/logs/solo-integration/shell-r3cc-rev-1.cmd.txt",
            "kernel/logs/solo-integration/shell-r3c-corr.cmd.txt",
            "kernel/logs/solo-integration/shell-r3c-rev-1.cmd.txt",
            "kernel/logs/solo-integration/a-shell-r3-corr.cmd.txt",
            "kernel/logs/solo-integration/shell-r3-rev-1.cmd.txt",
        ] {
            assert!(repo_root().join(f).exists(), "{f} missing");
        }
        // The corrective report still carries the gate claims.
        let cr = read_anchor("docs/a-shell-r3cc-corr.md");
        for n in [
            "a-shell-r3cc-corr",
            "SCRIPT_RO",
            "exec_script_ro",
            "script_ro_stage_ok",
            "SCRIPT_RO_VERBS",
        ] {
            assert!(cr.contains(n), "a-shell-r3cc-corr report missing {n}");
        }
    }

    /// (viii) Production drift cells — re-aimed to the
    /// a-shell-ro-gate-corr truth (+51: u19_var_snapshot/
    /// u19_var_restore + the armed for-exit restores).
    #[test]
    fn production_zero_drift() {
        for (f, lines) in [
            (
                SHELL,
                17_230usize, /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */ /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */ /* Re-aim (shell-envp-r1): +85 export mark + bind gate */ /* Re-aim (shell-envp-r2): +20 — run name/argv wire gate + u19_list mark */ /* Re-aim (shell-envp): +45 envp staging */ /* Re-aim (pm-wait): +71 — run wait readback + verdict */ /* Re-aim (merge spawn-runv): +18 RUNV merged */
            ), /* Re-aim (tmpfs-exec): +128 — chmod verb + fs_attr + ATTR run gate */ /* Re-aim (merge shellverbs-1): union — class2 +5 SHELL/+5 RUNTIME, shellverbs +19 SHELL/+17 TOOLCALL */ /* Re-aim (a-class2-corr): 16_616 -> 16_621 — SHELL_VARS_MAX pin */ /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (merge u40): +957 */ /* Re-aim (merge shell-r3) */
            /* Re-aim (a-shell-ro-gate-corr): +51 for-var restore */ /*  Re-aim (spawn-runv): +18 run→RUNV  */
            (TOOLCALL, 3_660usize), /* Re-aim (merge shellverbs-1): union — class2 +5 SHELL/+5 RUNTIME, shellverbs +19 SHELL/+17 TOOLCALL */ /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (merge g27): +100 diff verb */ /* Re-aim (merge u40): +6 */ /* Re-aim (merge shell-r3) */
            (RUNTIME, 3_966usize), /* Re-aim (userland-rt-r1): +18 — F-AURT-2 masked decode + FAULTED census */ /* Re-aim (merge shellverbs-1): union — class2 +5 SHELL/+5 RUNTIME, shellverbs +19 SHELL/+17 TOOLCALL */ /* Re-aim (a-class2-corr): 3_943 -> 3_948 — TOOL_WIN_MAX tie */ /* Re-aim (merge g27): +264 exec_diff */ /* Re-aim (merge shell-r3) */
        ] {
            let src = read_anchor(f);
            assert_eq!(
                src.matches('\n').count(),
                lines,
                "{f} LoC drifted — review+closure cells re-derived"
            );
        }
    }
}
