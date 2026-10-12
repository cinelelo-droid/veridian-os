//! Lane `corr/shell-envp-r2` (r_shell_envp_r2): the corrective
//! closing R-SER1-1 from rev/shell-envp-r1-1 (REV-SHELL-ENVP-R1-1.md,
//! REVISE — 0c/0M/1m/2n) plus note dispositions.
//!
//! R-SER1-1 (run name/argv ungated): `cmd_run` now gates the program
//! name AND every argv token through `u19_val_wire` — the same
//! 0x20..=0x7e alphabet the m-SE-1 bind gate and the wire
//! pack/decode pair use — BEFORE the bounds clip and BEFORE
//! `pm_open`. A `$( )`-spliced byte outside the alphabet refuses the
//! typed `run: bad byte` class at the verb head instead of generic
//! `malformed` inside `spawn_runv`'s pack probe after the door
//! opened. envp was already covered: every envp byte is gated at
//! bind (m-SE-1), so the staging leg keeps its bounds-only refusal.
//!
//! n-SE-R1-2 (bare `export`/`env`/`set` showed no mark): disposed —
//! `u19_list` reads the SHELL_VAR_EXPORTED arena and prints a `* `
//! mark column on exported rows, so the bare list shows which vars
//! `run` will ship. Unmarked rows print `NAME=value` unchanged.
//!
//! n-SE-R1-1 (bind gate over-covers unexported locals): accepted
//! hardening — documented in docs/corr/SHELL-ENVP-R2-CORRECTIVE.md.
//! The bind-wide gate keeps `stored == wire-clean` as a single
//! invariant over one funnel; no consumer needs >0x7e, and a
//! stage-time-only gate would re-open the placement wart this lane
//! closed (a var bound clean-then-exported-later would re-check at
//! every run — the same refusal-after-bind asymmetry).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SHELL: &str = "shell/src/main.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/shell-envp-r2.cmd.txt";
    const REPORT: &str = "docs/corr/SHELL-ENVP-R2-CORRECTIVE.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVER: &str = "kernel/tests/r01a-host/src/r_rev_shell_envp_r1_1.rs";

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

    /// Assert every token appears in `body` in order.
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    /// R-SER1-1 — the program name gates the wire alphabet BEFORE
    /// the member bound and BEFORE `pm_open`, refusing the typed
    /// `run: bad byte` class (same shape as the bind gate).
    #[test]
    fn run_name_gated_pre_bound_pre_door() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run_mode");
        assert_in_order(
            body,
            &[
                "u19_val_wire(name.as_bytes())",
                "run: bad byte",
                "name.len() > sc::SPAWN_MAX_NAME_BYTES",
                "let Some(ep) = pm_open()",
            ],
        );
    }

    /// R-SER1-1 — each argv token gates the wire alphabet inside the
    /// split loop BEFORE the bounds clip arm, refusing
    /// `run: bad byte` — the refusal can no longer defer to the pack
    /// probe's generic `malformed` after the door opens.
    #[test]
    fn run_argv_tokens_gated_pre_clip() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run_mode");
        let span = &body[body
            .find("for tok in tail.split(' ')")
            .expect("argv loop gone")
            ..body.find("if clipped {").expect("argv clip gone")];
        assert_in_order(
            span,
            &[
                "u19_val_wire(tok.as_bytes())",
                "run: bad byte",
                "argc >= sc::SPAWN_ARGV_MAX",
            ],
        );
        // Exactly the two typed refusal call sites — name + per-token.
        assert_eq!(
            body.matches("refuse_line(con, \"run: bad byte\")").count(),
            2
        );
        assert_eq!(body.matches("u19_val_wire(").count(), 2);
    }

    /// R-SER1-1 — the whole refusal surface stays pre-door: every
    /// `run:` refusal (wire, bound, argv clip, envp clip) precedes
    /// `let Some(ep) = pm_open()`, and the door open is still the
    /// single crossing into `spawn_runv`.
    #[test]
    fn run_refusals_all_pre_door() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run_mode");
        assert_in_order(
            body,
            &[
                "run: bad byte",
                "run: argv exceeds the contract bounds (8 entries, 32 bytes each)",
                "run: envp exceeds the contract bounds (8 entries, 32 bytes each)",
                "let Some(ep) = pm_open()",
                "program_launch::run(\n        &mut ProgramLaunchNative, ep, wire_name, tmp_name.is_some(), bare,\n        &argv[..argc], &envp[..envc], outer_end,",
            ],
        );
        assert_eq!(body.matches("pm_open()").count(), 1);
    }

    /// n-SE-R1-2 — DISPOSED: `u19_list` reads the export arena and
    /// prints a `* ` mark column on exported rows before the
    /// `NAME=value` text, so bare `export`/`env`/`set` shows which
    /// vars `run` ships. Unmarked rows print unchanged.
    #[test]
    fn list_shows_export_mark_column() {
        let shell = read_anchor(SHELL);
        let list = fn_body(&shell, "fn u19_list");
        assert_in_order(
            list,
            &[
                "let exported = unsafe { &*(&raw const SHELL_VAR_EXPORTED) };",
                "if nlens[i] == 0 {\n            continue;",
                "if exported[i] {\n            con_write(con, b\"* \");",
                "con_write(con, &names[i][..nlens[i] as usize]);",
                "con_write(con, b\"=\")",
            ],
        );
    }

    /// n-SE-R1-1 — accepted hardening, scope documented: the wire
    /// gate stays unconditional inside `u19_assign` (every value,
    /// exported or not — `stored == wire-clean` is the single
    /// invariant; no in-shell consumer needs >0x7e, and narrowing to
    /// exported slots only would re-introduce a refusal-after-bind
    /// asymmetry on `export K` of an already-bound name).
    #[test]
    fn bind_gate_stays_bind_wide() {
        let shell = read_anchor(SHELL);
        let assign = fn_body(&shell, "fn u19_assign");
        assert!(assign.contains("if !u19_val_wire(val)"));
        assert!(
            !assign.contains("exported"),
            "gate became export-conditional — re-review n-SE-R1-1"
        );
        let r = read_anchor(REPORT);
        assert!(
            r.contains("n-SE-R1-1"),
            "corrective must document the bind-wide gate scope"
        );
    }

    /// The envp leg is untouched — exported-only staging keeps its
    /// order (live-slot check → mark filter → clip → `=` at pos ≥1)
    /// and the pack/decode wire surface is unchanged.
    #[test]
    fn envp_staging_and_wire_unchanged() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run_mode");
        assert_in_order(
            body,
            &[
                "if nlens[i] == 0 {\n            continue;",
                "if !exported[i] {\n            continue;",
                "envbuf[envc][n] = b'=';",
            ],
        );
        let wire = fn_body(&shell, "fn u19_val_wire");
        assert!(wire.contains("val.iter().all(|&b| (0x20..=0x7e).contains(&b))"));
    }

    /// Post-fix census truth — Re-aim (shell-surface-r1-corr):
    /// SHELL LoC = 17_212 (+205 — F-SS-1..5 closures + n-notes);
    /// the central table agrees with a live recount.
    #[test]
    fn census_cells_at_post_fix_truth() {
        let shell = read_anchor(SHELL);
        assert_eq!(
            shell.lines().count(),
            crate::expected_count(SHELL), /* Re-aim (u41): measured shell count */
            "SHELL LoC drifted"
        );
        assert_eq!(
            crate::current_value("census:SHELL"),
            &format!("(SHELL, {})", crate::expected_count(SHELL)) /* Re-aim (u41): measured shell count */
        ); /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */
        assert_eq!(
            crate::current_value("census:SHELL_k"),
            &format!("{}_{:03}", crate::expected_count(SHELL) / 1000, crate::expected_count(SHELL) % 1000) /* Re-aim (u41): central measured count */
        ); /* Re-aim (shell-surface-r1-corr) */
    }

    /// Re-aims verified at post-fix truth: the review pin file's
    /// defect pin still asserts the gated shape (now passing), its
    /// n-SE-R1-2 note pin re-derived to the disposed shape, and the
    /// shifted SHELL cells re-derived in the satellite files.
    #[test]
    fn reaims_at_post_fix_truth() {
        let rev = read_anchor(REVER);
        assert!(rev.contains("fn defect_run_argv_charset_past_door"));
        assert!(rev.contains("fn note_bare_list_shows_mark"));
        assert!(rev.contains("Re-aim (shell-envp-r2)"));
        for f in [
            "kernel/tests/r01a-host/src/r_urt_audit1.rs",
            "kernel/tests/r01a-host/src/r_audit_door1.rs",
            "kernel/tests/r01a-host/src/r_audit_door2.rs",
            "kernel/tests/r01a-host/src/r_audit_merge4.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains(&crate::expected_count(SHELL).to_string())
                    || s.contains(&format!("{}_{:03}", crate::expected_count(SHELL) / 1000, crate::expected_count(SHELL) % 1000)),
                "{f} SHELL cell stale"
            ); // Re-aim (shell-surface-r1-corr) // Re-aim (echo-envp-argc0): cell 17212 -> 17230
        }
    }

    /// The corrective report exists with the finding tag, both note
    /// dispositions, and the gate list.
    #[test]
    fn report_present() {
        let r = read_anchor(REPORT);
        for needle in [
            "R-SER1-1",
            "n-SE-R1-1",
            "n-SE-R1-2",
            "run: bad byte",
            "Re-aim (shell-envp-r2)",
        ] {
            assert!(r.contains(needle), "report missing `{needle}`");
        }
    }

    /// Deliverables per lane convention: MODS/ROWS sorted admits,
    /// lib.rs END decl, the TRACK-U row at END, the sidecar shape.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_shell_envp_r2;"), "MODS missing");
        assert!(successor_admits("| shell-envp-r2 |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_shell_envp_r2;"
                || crate::successor_admits(last_mod.trim()),
            "r_shell_envp_r2 must be the lib.rs END decl or a successor"
        );
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no table rows in TRACK-U");
        assert!(
            last_row.starts_with("| shell-envp-r2 |") || crate::successor_admits(last_row.trim()),
            "shell-envp-r2 row must close the ledger or a successor (found: {last_row})"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(
            sc.contains("corr/shell-envp-r2"),
            "sidecar missing branch name"
        );
    }
}

// Re-aim (u41): the same RUNV/argv/exported-env staging lives in
// cmd_run_mode; cmd_run forwards through the native policy wrapper.
