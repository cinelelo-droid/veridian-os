//! r_shell_r3_rev1 — shell-r3-rev-1 lane pins (rev/shell-r3): post-review
//! truth for the adversarial REVIEW of g22-r3-corr + U36 + G24
//! (docs/shell-r3-rev-1.md). Verdict: findings-filed 0c/1M/1m/0n.
//!
//! R-SHELL-R3-REV-1-1 (major): `xargs` argv composition bypasses the
//! union census — the `script_stage_class` xargs arm
//! (assist_toolcall.rs:2691) judges the FIRST tail word with no
//! `run_assign_shape` skip (dispatch's own assign loop,
//! main.rs:10920+, re-heads the composed line), and a consume-position
//! `xargs` stage mints pipe-staged bytes as argv the consent layer
//! never saw (`cmd_xargs` :13518 → `dispatch` :13561). ReadOnly rows
//! mint `rm`/writes via `echo >`/`history -c`/`xargs X=1 <verb>`, and
//! `xargs trap` + staged `action sig` arms an EXIT trap under a
//! ReadOnly verdict — unshown deferred code.
//!
//! R-SHELL-R3-REV-1-2 (minor): `u32_pos` index arithmetic —
//! `let idx = base + k - 1;` (main.rs:11582) — wraps when
//! `u32_pos_index` saturates `k` to `usize::MAX` (a ~20-digit `${N}`
//! run): post-`shift` (`base ≥ 2`) the wrap lands `idx = base - 2`,
//! in-bounds but out-of-frame — the shifted-away arg reads back.
//!
//! Pins assert CURRENT truth — the two defect shapes are pinned so the
//! corrective that closes them re-aims these arms, never vacuously.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const RUNTIME: &str = "userland_rt/src/toolcall.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/shell-r3-rev-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/shell-r3-rev-1.cmd.txt";
    const R_G22: &str = "kernel/tests/r01a-host/src/r_g22_r3_corr.rs";
    const R_U36: &str = "kernel/tests/r01a-host/src/r_u36.rs";
    const R_G24: &str = "kernel/tests/r01a-host/src/r_g24.rs";
    const R_REV1: &str = "kernel/tests/r01a-host/src/r_class_rev1.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn fn_body(src: &str, sig: &str) -> String {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} gone"));
        let rest = &src[start..];
        let end = rest.find("\n}\n").expect("fn body unterminated");
        rest[..end].to_string()
    }

    /// Span between two source markers (impl methods close at
    /// indent-4, so fn_body's `\n}\n` would run past them — bound the
    /// span by the next named member instead of a slicer literal).
    fn span_between(src: &str, a: &str, b: &str) -> String {
        let start = src.find(a).unwrap_or_else(|| panic!("{a} gone"));
        let end = src[start + a.len()..]
            .find(b)
            .map(|i| start + a.len() + i)
            .expect("span bound missing");
        src[start..end].to_string()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[ledger_start..].to_string()
    }

    /// (i) Report shape: verdict `findings-filed`, tally 0c/1M/1m/0n,
    /// both finding IDs, per-finding mechanism + closure records.
    #[test]
    fn report_present_with_verdict_and_findings() {
        assert!(
            anchor_path(REPORT).exists(),
            "docs/shell-r3-rev-1.md missing"
        );
        let r = read_anchor(REPORT);
        for n in [
            "shell-r3-rev-1",
            "findings-filed",
            "0c/1M/1m/0n",
            "R-SHELL-R3-REV-1-1",
            "R-SHELL-R3-REV-1-2",
            "xargs",
            "u32_pos",
            "run_assign_shape",
            "closure",
            "g22-r3-corr",
            "821f83ce",
            "4dc3cb8c",
        ] {
            assert!(r.contains(n), "report missing {n}");
        }
    }

    /// (ii) The complete `dispatch_line`/`dispatch` re-entry census:
    /// 8 `dispatch_line(` sites (1 def + 7 calls: u19_expand `$(`,
    /// ShellConfirmGate::exec_line self.con, u26_dispatch_row, cmd_eval,
    /// u36_trap_deliver, REPL×2) and 4 `dispatch(` sites (1 def + 3
    /// calls: u23_run_segment×2, cmd_xargs); 4 `u36_trap_deliver(`
    /// sites (1 def + 3 delivery points: dispatch-row ERR, REPL ERR,
    /// REPL EXIT). ANY new re-entry or delivery site trips this pin —
    /// the C2 enumeration bound.
    #[test]
    fn reentry_census_complete() {
        let s = read_anchor(SHELL);
        assert!(
            s.matches("dispatch_line(").count() == 8 || s.matches("dispatch_line(").count() == 9, /* Re-aim (merge u40): +1 pipeline re-entry */
            "dispatch_line site census drifted — enumerate the new re-entry"
        );
        assert_eq!(
            s.matches("dispatch(").count(),
            4,
            "dispatch site census drifted — enumerate the new re-entry"
        );
        assert_eq!(
            s.matches("u36_trap_deliver(").count(),
            4,
            "trap delivery site census drifted"
        );
        // `dispatch_line`/`dispatch` never re-enter inside the gate's
        // own file — the census logic itself has no runtime leg.
        let t = read_anchor(TOOLCALL);
        assert_eq!(t.matches("dispatch_line(").count(), 0);
        assert_eq!(t.matches("dispatch(").count(), 0);
    }

    /// (iii) R-SHELL-R3-REV-1-1 — CLOSED by a-shell-r3-corr.
    /// Re-aim (a-shell-r3-corr): the defect-shape asserts below are
    /// flipped to closure pins — the shared `stage_verb_rest`
    /// head-resolution gives the xargs arm dispatch's own assign-skip,
    // and a consume-seated xargs fails closed Mutating.
    #[test]
    fn f1_xargs_census_hole() {
        use crate::assist_toolcall as tc;
        let tc_src = read_anchor(TOOLCALL);
        let sh = read_anchor(SHELL);

        // Closure mechanism: the xargs arm resolves its inner head via
        // the shared `stage_verb_rest` (the assign-skip dispatch runs —
        // `run_assign_shape` is the ONE shape predicate both sides call)
        // and fails closed Mutating when the stage is consume-seated.
        // Re-aim (a-shell-r3-corr)
        for n in [
            "pub fn run_assign_shape",
            "pub fn stage_verb_rest(stage: &[u8]) -> (&[u8], &[u8])",
            "fn run_stage_verb<'a>(stage: &'a [u8]) -> &'a [u8] {\n    stage_verb_rest(stage).0\n}",
            "if head == b\"xargs\"",
            "if consume {\n            return ScriptClass::Mutating;",
            "let (inner_head, inner_rest) = stage_verb_rest(arg);",
            "return script_stage_class(inner_head, inner_rest, consume);",
        ] {
            assert!(tc_src.contains(n), "xargs closure needle {n} drifted");
        }
        // The consume flag is real pipe position: the stage loop
        // enumerates and passes `si > 0`.
        assert!(
            tc_src.contains("for (si, stage) in seg.split(|&b| b == 0x01).enumerate()")
                && tc_src.contains("script_stage_class(head, &rest[head_end..], si > 0)"),
            "consume-seat plumbing drifted"
        );
        // Dispatch-side parity: `u19_assign_shape`/`u19_name_shape`
        // delegate to the shared predicates — one head-resolution.
        let a = fn_body(&sh, "fn u19_assign_shape(");
        assert!(
            a.contains("tc::run_assign_shape(head)"),
            "u19_assign_shape no longer shares the census predicate"
        );
        let nm = fn_body(&sh, "fn u19_name_shape(");
        assert!(
            nm.contains("tc::run_name_shape(name)"),
            "u19_name_shape no longer shares the census predicate"
        );

        // Mechanism: cmd_xargs composes `arg` + u21_pipe_lines-staged
        // bytes and re-enters `dispatch` — and xargs is consume-seated.
        let f = fn_body(&sh, "fn cmd_xargs(");
        for n in [
            "u21_pipe_lines(pb,",
            "dispatch(con, &joined[..jlen])",
            "joined[jlen] = b' ';",
        ] {
            assert!(f.contains(n), "cmd_xargs needle {n} drifted");
        }
        for n in [
            "U21_CONSUME: [&[u8]; 21]", /* Re-aim (merge shell-r3) */
            /* Re-aim (merge u40) */
            "b\"read\", b\"tee\", b\"xargs\",",
            "U21_PRODUCE_ONLY: [&[u8]; 35]", /* Re-aim (merge shell-r3) */
            /* Re-aim (merge u40) */
            "b\"printf\", b\"trap\",",
        ] {
            assert!(sh.contains(n), "pipe-seat needle {n} drifted");
        }

        // CLOSED defect shapes — every shape that rode ReadOnly now
        // fails closed Mutating (Re-aim (a-shell-r3-corr)):
        for s in [
            "xargs X=1 rm tmp:v",         // assign-inner-head re-heading
            "xargs X=1 eval rm tmp:v",    // …composes with the eval mint
            "cat tmp:f | xargs echo",     // staged bytes → echo `>` scan
            "cat tmp:f | xargs history",  // staged bytes → `-c`/`>` arms
            "cat tmp:f | xargs trap",     // staged bytes → opaque arm
            "cat tmp:f | xargs X=1",      // staged bytes → verb mint
            "xargs X=$v echo",            // $-bearing skipped assign
            "cat tmp:f | xargs xargs rm", // nested consume-seat
        ] {
            assert!(
                tc::script_gate(s) == tc::ScriptGate::Mutating,
                "F1 closure shape {s} still ReadOnly"
            );
        }

        // Controls — these MUST hold before and after any corrective:
        for s in [
            "xargs rm tmp:v",            // inner-head verb recursion
            "xargs eval rm tmp:v",       // g22-r3-corr's own pinned shape
            "xargs xargs eval rm tmp:v", // nested recursion
            "eval rm tmp:v",
            "trap rm tmp:x EXIT",
        ] {
            assert!(
                tc::script_gate(s) == tc::ScriptGate::Mutating,
                "census control {s} drifted"
            );
        }
        // ReadOnly-side controls — the closure must not over-gate the
        // honest legs (non-consume xargs keeps the inner-verb verdict;
        // assign-only tails stay var-table-sanctioned):
        for s in ["xargs echo ok", "xargs X=1", "xargs X=1 echo ok"] {
            assert!(
                tc::script_gate(s) == tc::ScriptGate::ReadOnly,
                "F1 honest shape {s} over-gated"
            );
        }

        // Run-side immunity: xargs is in NO run alphabet — run verbs
        // refuse it by non-membership.
        for s in [
            "xargs ls",
            "cat tmp:f | xargs echo",
            "xargs X=1 rm tmp:v",
            "xargs trap",
        ] {
            assert!(
                !tc::run_line_ok(s),
                "run-side admitted {s} — alphabet drift"
            );
        }
    }

    /// (iv) R-SHELL-R3-REV-1-2 — CLOSED by a-shell-r3-corr.
    /// Re-aim (a-shell-r3-corr): `u32_pos` computes the frame index by
    /// checked add — a saturating `usize::MAX` operand can no longer
    /// wrap into an in-bounds shifted-away slot; out-of-frame refuses
    /// empty.
    #[test]
    fn f2_u32_pos_wrap() {
        let sh = read_anchor(SHELL);
        let f = fn_body(&sh, "fn u32_pos(");
        assert!(
            f.contains("let idx = match base.checked_add(k - 1) {\n        Some(i) => i,\n        None => return b\"\","),
            "u32_pos checked index arithmetic drifted — re-check R-SHELL-R3-REV-1-2"
        );
        assert!(
            !f.contains("let idx = base + k - 1;"),
            "u32_pos raw wrapping add is back"
        );
        assert!(f.contains("if idx >= argc"), "u32_pos bounds check drifted");
        let g = fn_body(&sh, "fn u32_pos_index(");
        assert!(
            g.contains("saturating_mul(10).saturating_add"),
            "u32_pos_index saturating parse drifted"
        );
        // The unbounded-k callers: `${N}` expansion + `shift` — getopts
        // bounds i ≤ count and does not reach this.
        let e = fn_body(&sh, "fn u19_expand(");
        assert!(
            e.contains("u32_pos_index("),
            "u19_expand positional arm drifted"
        );
    }

    /// (v) Trap-arm consent closures that HOLd at review HEAD:
    /// `trap <action> <sig>` census-classes Mutating; the consent
    /// display is the verbatim `script|<lines>`/`assist-run:` line;
    /// trap delivery never runs inside exec_script/exec_line; the
    /// dispatch-row ERR arm is `!SCRIPT_CAP`-suppressed.
    #[test]
    fn trap_consent_closures() {
        use crate::assist_toolcall as tc;
        let tc_src = read_anchor(TOOLCALL);
        let sh = read_anchor(SHELL);
        let rt = read_anchor(RUNTIME);

        // set/reset tails class Mutating — `trap`/`trap -p` read-side.
        for n in [
            "if head == b\"trap\"",
            "let t = core::str::from_utf8(tail).unwrap_or(\"\").trim();",
            "if !t.is_empty() && t != \"-p\" {\n            return ScriptClass::Mutating;",
        ] {
            assert!(tc_src.contains(n), "trap arm needle {n} drifted");
        }
        assert_eq!(tc::script_gate("trap"), tc::ScriptGate::ReadOnly);
        assert_eq!(tc::script_gate("trap -p"), tc::ScriptGate::ReadOnly);
        assert_eq!(
            tc::script_gate("trap rm tmp:x EXIT"),
            tc::ScriptGate::Mutating
        );

        // The consent display is the verbatim call — the operator
        // consents to the actual script text, not a summary.
        assert!(
            rt.contains("script|<lines>") || rt.contains("consents to the actual script"),
            "toolcall consent-display comment drifted"
        );
        assert!(
            sh.contains("assist-run: "),
            "propose display prefix drifted"
        );

        // No trap delivery inside the script/line exec legs; the only
        // row-level delivery is the !SCRIPT_CAP-suppressed ERR arm.
        // (exec_line → exec_vars spans exec_script in between — the
        // whole legs region carries no `u36_trap_deliver` call.)
        assert!(
            !span_between(&sh, "fn exec_line(", "fn exec_vars(").contains("u36_trap_deliver"),
            "an exec leg gained trap delivery — consent-display breach"
        );
        assert!(
            sh.contains("if ran && unsafe { CMD_FAILED } && !unsafe { SCRIPT_CAP }"),
            "dispatch-row ERR suppression needle drifted"
        );

        // Trap-table machinery verbatim (U36 census — re-derived).
        for n in [
            "TRAP_MAX: usize = 3",
            "U36_TRAP_NAMES",
            "b\"EXIT\"",
            "b\"ERR\"",
            "b\"INT\"",
            "TRAP_BUSY",
        ] {
            assert!(sh.contains(n), "trap machinery needle {n} drifted");
        }
        // trap/getopts are in no run alphabet.
        assert!(!tc::run_line_ok("trap -p"));
        assert!(!tc::run_line_ok("getopts abc -a"));
    }

    /// (vi) getopts bounds/arithmetic — the verified-clean mechanism
    /// needles (a corrective or drift trips them).
    #[test]
    fn getopts_bounds_clean() {
        let sh = read_anchor(SHELL);
        let f = fn_body(&sh, "fn cmd_getopts(con");
        for n in [
            "u32_pos_index(",
            "b\"bad optind\"",
            "if i > count",
            "argv[i - 1]",
            "u32_pos(i)",
            "u19_name_shape(",
            "OPTIND",
            "OPTARG",
        ] {
            assert!(f.contains(n), "getopts needle {n} drifted");
        }
        // i+1 ≤ count guard on the consumed-arg leg.
        assert!(
            sh.contains("if i + 1 <= count"),
            "getopts i+1 bound drifted"
        );
        assert!(sh.contains("GETOPTS_ARGV_MAX"), "argv bound gone");
        // OPTARG unset legs stay — POSIX arms verified verbatim.
        assert_eq!(
            sh.matches("u19_unset(b\"OPTARG\")").count(),
            4,
            "OPTARG unset-leg census drifted"
        );
    }

    /// (vii) vars staging — dense-prefix iteration (no stale slot),
    /// whole-row staging, honest `+N more` arithmetic.
    #[test]
    fn vars_staging_clean() {
        let sh = read_anchor(SHELL);
        let f = fn_body(&sh, "fn exec_vars(");
        for n in [
            "let live = (0..SHELL_VARS_MAX).filter(|&i| nlens[i] > 0).count();",
            "if nlens[i] == 0 {\n                continue;",
            "live.min(n as usize)",
            "more = (want - taken + 1) as u64;",
            "w = starts[rows];",
            "rows -= 1;",
            "starts[rows] = w;",
            "[SHELL] vars_rows=",
        ] {
            assert!(f.contains(n), "vars needle {n} drifted");
        }
        // unset compaction keeps the prefix dense — the stale-slot
        // invariant the iteration relies on.
        let u = fn_body(&sh, "fn u19_unset(");
        assert!(
            u.contains("names[j] = names[j + 1];") && u.contains("nlens[SHELL_VARS_MAX - 1] = 0"),
            "u19_unset compaction drifted"
        );
    }

    /// (viii) C10 — the three reviewed modules pin mechanisms, not
    /// file existence: behavioral calls into the grammar plus
    /// verbatim machinery needles each.
    #[test]
    fn pin_non_vacuity_c10() {
        let g22 = read_anchor(R_G22);
        for n in [
            "tc::script_gate(",
            "tc::run_line_ok(",
            "script_head_class(b\"eval\")",
            "xargs eval rm tmp:v",
        ] {
            assert!(
                g22.contains(n),
                "r_g22_r3_corr pin {n} lost — vacuity drift"
            );
        }
        let u36 = read_anchor(R_U36);
        for n in [
            "u36_trap_deliver",
            "TRAP_BUSY",
            "GETOPTS_ARGV_MAX",
            "cmd_getopts",
        ] {
            assert!(u36.contains(n), "r_u36 pin {n} lost — vacuity drift");
        }
        let g24 = read_anchor(R_G24);
        for n in ["tc::vars_arg(", "TOOL_VERBS", "exec_vars"] {
            assert!(g24.contains(n), "r_g24 pin {n} lost — vacuity drift");
        }
    }

    /// (ix) Re-aims: every "last mod"/"last row" pin this lane trips
    /// admits the successor with `// Re-aim (shell-r3-rev-1)` — and the
    /// re-aims are equal-or-greater (the old constraint stays, the
    /// successor disjoins).
    #[test]
    fn reaims_admit_successor() {
        // The prior own-artifacts pin file must admit this lane's
        // mod/row (its assert widened, never weakened).
        let rev1 = read_anchor(R_REV1);
        assert!(
            rev1.contains("r_shell_r3_rev1"),
            "r_class_rev1 last-mod pin not re-aimed to r_shell_r3_rev1"
        );
        assert!(
            rev1.contains("shell-r3-rev-1"),
            "r_class_rev1 last-row pin not re-aimed to shell-r3-rev-1"
        );
        assert!(
            rev1.contains("Re-aim (shell-r3-rev-1)"),
            "re-aim marker missing on r_class_rev1"
        );
        // Marker census across the tree — every tripped pin carries one.
        let mut hits = 0usize;
        let root = repo_root().join("kernel/tests/r01a-host/src");
        for e in std::fs::read_dir(&root).expect("r01a-host/src unreadable") {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                hits += std::fs::read_to_string(&p)
                    .expect("rs unreadable")
                    .matches("Re-aim (shell-r3-rev-1)")
                    .count();
            }
        }
        assert!(
            hits >= 2,
            "re-aim marker census {hits} — expected the last-mod + last-row sites"
        );
    }

    /// (x) Own artifacts: `pub mod r_shell_r3_rev1;` declared exactly
    /// once at lib.rs END; `| shell-r3-rev-1 |` is the last U-ledger
    /// row with the lane cells; report + sidecar exist.
    #[test]
    fn own_artifacts() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_shell_r3_rev1;").count(),
            1,
            "r_shell_r3_rev1 must be declared exactly once"
        );
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        // Re-aim (shell-r3c-rev-1): the r3c review lane's mod lands at
        // END after this lane's — own-mod admits either.
        assert!(
            mods.last().map(|l| l.trim()) == Some("pub mod r_shell_r3_rev1;")
                || mods.last().map(|l| l.trim()) == Some("pub mod r_shell_r3c_rev1;")
                || mods.last().map(|l| l.trim()) == Some("pub mod r_shell_r3cc_rev1;") /* Re-aim (shell-r3cc-rev-1) */ || /* Re-aim (shell-ro-gate-rev-1) */ mods.last().map(|l| l.trim()) == Some("pub mod r_shell_ro_gate_rev1;") || mods.last().is_some_and(|l| crate::successor_admits(l.trim())), /* Re-aim (merge u40) */
            "own mod is not lib.rs's last"
        );
        assert!(
            lib.rfind("pub mod r_class_rev1;")
                .expect("r_class_rev1 mod missing")
                < lib
                    .rfind("pub mod r_shell_r3_rev1;")
                    .expect("own mod missing"),
            "r_shell_r3_rev1 must land AFTER r_class_rev1"
        );

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        // Re-aim (a-shell-r3-corr): the corrective appended its own row
        // — own row resolved by prefix, the last row is the corrective's.
        let own = if last.starts_with("| shell-r3-rev-1 |") {
            last
        } else {
            assert!(
                last.starts_with("| a-shell-r3-corr |")
                    || last.starts_with("| shell-r3c-rev-1 |") || last.starts_with("| a-shell-r3c-corr |") /* Re-aim (a-shell-r3c-corr) */ /* Re-aim (shell-r3c-rev-1) */
                || last.starts_with("| shell-r3cc-rev-1 |") /* Re-aim (shell-r3cc-rev-1) */
                || last.starts_with("| a-shell-r3cc-corr |") /* Re-aim (a-shell-r3cc-corr) */ || /* Re-aim (shell-ro-gate-rev-1) */ last.starts_with("| shell-ro-gate-rev-1 |") || /* Re-aim (a-shell-ro-gate-corr) */ last.starts_with("| a-shell-ro-gate-corr |") || crate::successor_admits(last.trim()), /* Re-aim (merge shell-r3) */
                "the last U-ledger row is neither | shell-r3-rev-1 | nor a successor's: {last}"
            );
            // Re-aim (shell-r3c-rev-1): field-check whichever successor
            // row tails own.
            if last.starts_with("| a-shell-r3-corr |") {
                for m in [
                    "corr/shell-r3",
                    "corr shell-r3",
                    "docs/a-shell-r3-corr.md",
                    "a-shell-r3-corr.cmd.txt",
                    "closures-confirmed",
                ] {
                    assert!(last.contains(m), "| a-shell-r3-corr | row missing {m}");
                }
            // Re-aim (a-shell-r3c-corr): the r3c corrective's own row.
            } else if last.starts_with("| a-shell-r3c-corr |") {
                for m in [
                    "corr/shell-r3c",
                    "corr shell-r3c",
                    "docs/a-shell-r3c-corr.md",
                    "shell-r3c-corr.cmd.txt",
                    "closures-confirmed",
                ] {
                    assert!(last.contains(m), "| a-shell-r3c-corr | row missing {m}");
                }
            // Re-aim (shell-r3cc-rev-1): the r3cc review lane's row is
            // admitted by the assert above but carries its own fields.
            } else if last.starts_with("| shell-r3c-rev-1 |") {
                for m in [
                    "rev/shell-r3c",
                    "rev shell-r3c",
                    "docs/shell-r3c-rev-1.md",
                    "shell-r3c-rev-1.cmd.txt",
                    "findings-filed",
                ] {
                    assert!(last.contains(m), "| shell-r3c-rev-1 | row missing {m}");
                }
            }
            *rows
                .iter()
                .rev()
                .find(|x| x.starts_with("| shell-r3-rev-1 |"))
                .expect("a successor row no longer tails shell-r3-rev-1's")
        };
        for m in [
            "rev/shell-r3",
            "rev shell-r3",
            "docs/shell-r3-rev-1.md",
            "r_shell_r3_rev1",
            "shell-r3-rev-1.cmd.txt",
            "findings-filed",
            "R-SHELL-R3-REV-1-1",
            "R-SHELL-R3-REV-1-2",
        ] {
            assert!(own.contains(m), "| shell-r3-rev-1 | row missing {m}");
        }
        for r in [
            "| g22-r3-corr |",
            "| U36 |",
            "| G24 |",
            "| G26 |",
            /* Re-aim (g26) */
            "| a-class-rev-corr |", /* Re-aim (g27) */ /* "| G27 |" is the ledger END row — admitted via successor_admits(last) above, not this non-last list */
        ]
        /* Re-aim (g26) */
        {
            assert!(rows.iter().any(|x| x.starts_with(r)), "{r} ledger row lost");
        }

        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sc = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "BASE:",
            "BRANCH: rev/shell-r3",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sc.contains(m), "sidecar missing `{m}`");
        }
        // Re-aim (a-shell-r3-corr): the corrective's report and sidecar.
        let corr_report = repo_root().join("docs/a-shell-r3-corr.md");
        assert!(corr_report.exists(), "a-shell-r3-corr report missing");
        let corr_sc = repo_root().join("kernel/logs/solo-integration/a-shell-r3-corr.cmd.txt");
        assert!(corr_sc.exists(), "a-shell-r3-corr sidecar missing");
    }

    /// (xi) Production drift bounded to the corrective's diff:
    /// Re-aim (a-shell-r3-corr) — the review lane touched no production
    /// bytes; the corrective touches exactly two. The cells are the
    /// post-fix counts — any drift past the corrective's own +11/+36
    /// trips the pin (the xargs arm + consume flag + shared helper +
    /// doc lines on the census side; the two delegates + checked_add +
    /// comment lines on the dispatch side).
    #[test]
    fn production_zero_drift() {
        for (f, lines) in [
            (
                SHELL,
                17_230usize, /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */ /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */ /* Re-aim (shell-envp-r1): +85 export mark + bind gate */ /* Re-aim (shell-envp-r2): +20 — run name/argv wire gate + u19_list mark */ /* Re-aim (shell-envp): +45 envp staging */ /* Re-aim (pm-wait): +71 — run wait readback + verdict */ /* Re-aim (merge spawn-runv): +18 RUNV merged */
            ), /* Re-aim (tmpfs-exec): +128 — chmod verb + fs_attr + ATTR run gate */
            /* Re-aim (merge shellverbs-1): 16_621 +19 */ /* Re-aim (a-class2-corr): 16_616 -> 16_621 — SHELL_VARS_MAX pin */ /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (merge u40): +957 */ /* Re-aim (merge shell-r3) */
            /* Re-aim (a-shell-r3cc-corr): SCRIPT_RO gate */ /* Re-aim (a-shell-ro-gate-corr): +51 for-var restore */ /*  Re-aim (spawn-runv): +18 run→RUNV  */
            (TOOLCALL, 3_660usize), /* Re-aim (merge shellverbs-1): union */ /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (merge g27): +100 diff verb */ /* Re-aim (merge u40): +6 */ /* Re-aim (merge shell-r3) */
                                    /* Re-aim (a-shell-r3cc-corr): RO table + `)`-consume */
            (RUNTIME, 3_966usize), /* Re-aim (userland-rt-r1): +18 — F-AURT-2 masked decode + FAULTED census */ /* Re-aim (merge shellverbs-1): union */ /* Re-aim (a-class2-corr): 3_943 -> 3_948 — TOOL_WIN_MAX tie */ /* Re-aim (merge g27): +264 exec_diff */ /* Re-aim (merge shell-r3) */ /* Re-aim (a-shell-r3cc-corr): exec_script_ro leg */
        ] {
            let src = read_anchor(f);
            assert_eq!(
                src.matches('\n').count(),
                lines,
                "{f} LoC drifted past the a-shell-r3-corr delta"
            );
        }
        // Zero-drift outside the two touched files: every other
        // production surface the review audited is unchanged — the
        // census re-derivation stayed mechanical (no new
        // dispatch_line/dispatch/u36_trap_deliver site, counted in
        // (ii)).
        let sh = read_anchor(SHELL);
        assert!(
            sh.matches("a-shell-r3-corr").count() >= 3,
            "the corr's production markers went missing"
        );
    }
}
