//! Lane `rev/shell-envp-r2-1` (r_rev_shell_envp_r2_1): the hostile
//! review of merged `corr/shell-envp-r2` (squash `3933290e`, merge
//! `8b1c1da4` at `hoplite/parion-f1e092d0` tip) —
//! docs/audits/REV-SHELL-ENVP-R2-1.md, verdict SOUND — 0c/0M/0m/3n.
//!
//! R-SER1-1 verified closed at mechanism level: `cmd_run` gates the
//! program name AND every argv token through `u19_val_wire` BEFORE the
//! bounds clip and BEFORE `pm_open` (`run: bad byte`), and the gate is
//! at the single point of convergence — `spawn_runv` has exactly one
//! call site and every composer (`eval`/`source`/`xargs`/`$( )` inner
//! text/`case` arms/`for` bodies/`[[tool:…]]` rows/traps/chain
//! segments) funnels through `dispatch` → `"run" => cmd_run`. The envp
//! leg needed no parallel gate: the complete writer census shows every
//! `SHELL_VAR` value byte is gated at bind (`u19_assign` +
//! the `for`-var pre-store twin; `u19_var_restore` re-stores gated
//! bytes only).
//!
//! n-SE-R1-2 disposition verified: `u19_list`'s `* ` mark column is
//! slot-aligned with `SHELL_VAR_EXPORTED` through mint/unset/restore.
//!
//! Notes pinned, none blocking: n-SER2-1a — `run: bad byte` covers
//! UTF-8-valid bytes only (invalid-UTF-8 splices refuse earlier in
//! `dispatch` as `non-utf8 input dropped`); n-SER2-1b — the door's
//! `decode_name` charset `[A-Za-z0-9_-]` is a strict subset of the
//! wire alphabet, so wire-legal-but-door-illegal names still die
//! door-side generic `malformed` (pre-existing, fails closed);
//! n-SER2-1c — `* ` marks enter `$(env)`/`$(set)` captures.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SHELL: &str = "shell/src/main.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-shell-envp-r2-1.cmd.txt";
    const REPORT: &str = "docs/audits/REV-SHELL-ENVP-R2-1.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_shell_envp_r2.rs";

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

    /// R-SER1-1 verified closed — the name gate sits BEFORE the
    /// member bound and BEFORE `pm_open`, refusing the typed class.
    #[test]
    fn name_gate_pre_bound_pre_door() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run_mode");
        assert_in_order(
            body,
            &[
                "u19_val_wire(name.as_bytes())",
                "run: bad byte",
                "name.len() > sc::SPAWN_MAX_NAME_BYTES",
                "let Some(ep) = pm_open()",
                "program_launch::run(\n        &mut ProgramLaunchNative, ep, wire_name, tmp_name.is_some(), bare,\n        &argv[..argc], &envp[..envc], outer_end,",
            ],
        );
    }

    /// R-SER1-1 verified closed — each argv token gates inside the
    /// split loop BEFORE the clip arm; exactly the two typed sites.
    /// A token both over-bound and non-wire reports the byte class —
    /// the honest defect, per the review prescription.
    #[test]
    fn argv_gate_pre_clip_exactly_two_sites() {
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
        assert_eq!(
            body.matches("refuse_line(con, \"run: bad byte\")").count(),
            2
        );
        assert_eq!(body.matches("u19_val_wire(").count(), 2);
    }

    /// R-SER1-1 verified closed — the whole `run:` refusal surface
    /// (wire, member bound, argv clip, envp clip) precedes the single
    /// `pm_open` crossing into `spawn_runv`.
    #[test]
    fn every_run_refusal_pre_door() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run_mode");
        assert_in_order(
            body,
            &[
                "run: bad byte",
                "run: name exceeds the 28-byte member bound",
                "run: argv exceeds the contract bounds (8 entries, 32 bytes each)",
                "run: envp exceeds the contract bounds (8 entries, 32 bytes each)",
                "let Some(ep) = pm_open()",
                "program_launch::run(\n        &mut ProgramLaunchNative, ep, wire_name, tmp_name.is_some(), bare,\n        &argv[..argc], &envp[..envc], outer_end,",
            ],
        );
        assert_eq!(body.matches("pm_open()").count(), 1);
    }

    /// No-bypass census — the gate sits at the single point of
    /// convergence: `spawn_runv` is called once, `cmd_run` is reached
    /// only through dispatch's `"run"` arm (every composer — eval,
    /// source, xargs, `$( )`, case arms, traps — funnels there), and
    /// no `alias` verb exists to mint a second name.
    #[test]
    fn sole_spawn_caller_no_bypass() {
        let shell = read_anchor(SHELL);
        assert_eq!(
            shell.matches("program_launch::run(").count(),
            1,
            "a second program_launch call site would bypass the cmd_run gate"
        );
        assert_eq!(
            shell.matches("\"run\" => cmd_run").count(),
            1,
            "run must dispatch through the single gated verb"
        );
        assert!(
            !shell.contains("\"alias\""),
            "an alias verb could mint an ungated re-entry — re-review"
        );
    }

    /// envp needs no staging gate — every value byte is gated at bind.
    /// The complete `u19_store(` census is 4 sites: the fn def,
    /// `u19_assign`'s interior call (after `u19_val_wire(val)`), the
    /// `for` var (its own pre-store `u19_val_wire`), and
    /// `u19_var_restore` (re-stores bytes gated at their original
    /// bind). `u19_mark_exported`/`u19_unset` write no value bytes.
    #[test]
    fn envp_writer_census_all_gated() {
        let shell = read_anchor(SHELL);
        assert_eq!(
            shell.matches("u19_store(").count(),
            4,
            "a new u19_store path outside u19_assign/for/restore must re-derive this census"
        );
        let assign = fn_body(&shell, "fn u19_assign");
        assert_in_order(assign, &["if !u19_val_wire(val)", "u19_store(name, val)"]);
        // The for-var's own pre-store gate (m-SE-1) still stands.
        assert!(shell.contains("if !u19_val_wire(&rest[o as usize..(o + l) as usize])"));
        // The wire predicate is the contract's set verbatim.
        let wire = fn_body(&shell, "fn u19_val_wire");
        assert!(wire.contains("val.iter().all(|&b| (0x20..=0x7e).contains(&b))"));
    }

    /// The mechanism chain the gate closes: the `$( )` capture fold
    /// covers `c <= b' '` only, so 0x7f/≥0x80 (and valid UTF-8
    /// multi-byte) bytes splice verbatim into the token stream — and
    /// the verb-level gate is what refuses them. Tab bytes arriving
    /// via `source`d rows likewise land inside a token (split is on
    /// ' ' only) and hit the same gate.
    #[test]
    fn fold_survivors_meet_the_gate() {
        let shell = read_anchor(SHELL);
        let expand = fn_body(&shell, "fn u19_expand");
        assert!(
            expand.contains("if c <= b' '"),
            "the $( ) fold lost its <=space leg"
        );
        let body = fn_body(&shell, "fn cmd_run_mode");
        assert!(
            body.contains("tail.split(' ')"),
            "argv split must stay space-only-visible"
        );
        assert!(body.contains("u19_val_wire(tok.as_bytes())"));
    }

    /// Refusal-class consistency — `run: bad byte` is the same
    /// `<verb>: bad byte` family m-SE-1 established on the bind gate
    /// (`u19_assign` emits `<verb>` + `: bad byte`).
    #[test]
    fn refusal_class_matches_bind_family() {
        let shell = read_anchor(SHELL);
        let assign = fn_body(&shell, "fn u19_assign");
        assert!(assign.contains("refuse_line(con, \": bad byte\")"));
        let body = fn_body(&shell, "fn cmd_run_mode");
        assert!(body.contains("refuse_line(con, \"run: bad byte\")"));
    }

    /// n-SER2-1a (note) — `run: bad byte` covers UTF-8-valid bytes
    /// only: `dispatch` refuses a non-UTF-8 arg as `non-utf8 input
    /// dropped` BEFORE the verb match, so a lone invalid-UTF-8 splice
    /// byte never reaches `cmd_run`. Stronger placement, different
    /// class — pinned so the documented boundary is explicit.
    #[test]
    fn non_utf8_refused_earlier_in_dispatch() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn dispatch(con");
        assert_in_order(
            body,
            &[
                "core::str::from_utf8(r).is_err()",
                "non-utf8 input dropped",
                "\"run\" => cmd_run",
            ],
        );
    }

    /// n-SER2-1b (note) — the door's `decode_name` admits a strict
    /// SUBSET of the wire alphabet (`[A-Za-z0-9_-]`): wire-legal name
    /// bytes like `.`/`!` still cross `pm_open` and die door-side as
    /// generic `malformed`. Pre-existing asymmetry — the review
    /// prescribed the wire alphabet verbatim; fails closed either way.
    #[test]
    fn door_name_charset_strict_subset() {
        let door = read_anchor(DOOR);
        let body = fn_body(&door, "fn decode_name");
        assert!(body.contains("b.is_ascii_alphanumeric() || b == b'_' || b == b'-'"));
        // The shell gate admits the whole wire alphabet — the
        // residual class boundary is pinned, not hidden.
        let shell = read_anchor(SHELL);
        let wire = fn_body(&shell, "fn u19_val_wire");
        assert!(wire.contains("0x20..=0x7e"));
    }

    /// n-SE-R1-2 disposition verified — the `* ` mark is slot-aligned
    /// with `SHELL_VAR_EXPORTED` across the whole lifecycle: fresh
    /// mint clears, unset shifts `exp[]` in lockstep, restore re-arms
    /// only a marked snapshot.
    #[test]
    fn mark_column_slot_aligned() {
        let shell = read_anchor(SHELL);
        let list = fn_body(&shell, "fn u19_list");
        assert_in_order(
            list,
            &[
                "let exported = unsafe { &*(&raw const SHELL_VAR_EXPORTED) };",
                "if nlens[i] == 0 {\n            continue;",
                "if exported[i] {\n            con_write(con, b\"* \");",
                "con_write(con, &names[i][..nlens[i] as usize]);",
            ],
        );
        let unset = fn_body(&shell, "fn u19_unset");
        assert!(
            unset.contains("exp[j] = exp[j + 1];"),
            "unset must shift the mark arena"
        );
        let store = fn_body(&shell, "fn u19_store");
        assert!(
            store.contains("exp[i] = false;"),
            "fresh mint must clear the mark"
        );
        let restore = fn_body(&shell, "fn u19_var_restore");
        assert!(
            restore.contains("u19_mark_exported(name)"),
            "restore must re-arm a marked slot"
        );
    }

    /// Post-fix truth verified independently: live SHELL recount ==
    /// Re-aim (shell-surface-r1-corr): 17_212 and BOTH central cells agree; the corr pin file's own
    /// census pin asserts the same; MODS/ROWS admit the corr lane at
    /// sorted position; the review file's defect pin was re-derived to
    /// the landed shape.
    #[test]
    fn census_and_reaims_at_post_fix_truth() {
        let shell = read_anchor(SHELL);
        /* Re-aim (shell-surface-r1-corr): SHELL grew to 17_212 —
        F-SS-1..5 closures + n-notes. */
        assert_eq!(
            shell.lines().count(),
            crate::expected_count(SHELL), /* Re-aim (u41): central measured shell count */
            "SHELL LoC drifted"
        );
        assert_eq!(
            crate::current_value("census:SHELL"),
            &format!("(SHELL, {})", crate::expected_count(SHELL)) /* Re-aim (u41): central measured shell count */
        );
        assert_eq!(
            crate::current_value("census:SHELL_k"),
            &format!("{}_{:03}", crate::expected_count(SHELL) / 1000, crate::expected_count(SHELL) % 1000) /* Re-aim (u41): central measured shell count */
        );
        let corr = read_anchor(CORR_PINS);
        assert!(corr.contains("fn census_cells_at_post_fix_truth"));
        assert!(corr.contains("fn run_name_gated_pre_bound_pre_door"));
        let rev = read_anchor("kernel/tests/r01a-host/src/r_rev_shell_envp_r1_1.rs");
        assert!(rev.contains("asserts the FIXED shape"));
        assert!(rev.contains("Re-aim (shell-envp-r2)"));
        assert!(successor_admits("pub mod r_shell_envp_r2;"));
        assert!(successor_admits("| shell-envp-r2 |"));
    }

    /// The audit report exists with the verdict and every finding tag.
    #[test]
    fn report_present() {
        let r = read_anchor(REPORT);
        for needle in [
            "Verdict: SOUND",
            "R-SER1-1",
            "n-SE-R1-2",
            "n-SER2-1a",
            "n-SER2-1b",
            "n-SER2-1c",
        ] {
            assert!(r.contains(needle), "report missing `{needle}`");
        }
    }

    /// Deliverables per lane convention: MODS/ROWS sorted admits,
    /// lib.rs END decl, the TRACK-U row at END, the sidecar shape.
    #[test]
    fn lane_bookkeeping() {
        assert!(
            successor_admits("pub mod r_rev_shell_envp_r2_1;"),
            "MODS missing"
        );
        assert!(successor_admits("| shell-envp-r2-rev |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_shell_envp_r2_1;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_shell_envp_r2_1 must be the lib.rs END decl or a successor"
        );
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no table rows in TRACK-U");
        assert!(
            last_row.starts_with("| shell-envp-r2-rev |")
                || crate::successor_admits(last_row.trim()),
            "shell-envp-r2-rev row must close the ledger or a successor (found: {last_row})"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(
            sc.contains("rev/shell-envp-r2-1"),
            "sidecar missing branch name"
        );
    }
}

// Re-aim (u41): inspect the unchanged staging guards in cmd_run_mode,
// reached by cmd_run through the native foreground/background wrapper.
