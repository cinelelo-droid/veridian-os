//! Lane `corr/shell-envp-r1` (r_shell_envp_r1): the corrective
//! closing the two minors of rev/shell-envp-1 (REV-SHELL-ENVP-1.md,
//! REVISE — 0c/0M/2m/1n) plus the n-SE-1 note.
//!
//! m-SE-1 (value charset ungated): every SHELL_VAR value byte is now
//! gated to the wire alphabet `0x20..=0x7e` AT BIND — `u19_assign`
//! refuses `<verb>: bad byte` (the script runner's own class) before
//! `u19_store`, and the `for` executor carries the same pre-store
//! gate (`for: bad byte`) since its var bypasses u19_assign. A
//! non-wire byte from `read`'s pipe rows or a `$(cmd)` splice can no
//! longer lodge in the table to resurface as a generic `malformed`
//! inside spawn_runv's pack probe AFTER pm_open — the refusal lands
//! in the declared class before any door open.
//!
//! m-SE-2 (16-slot table vs 8-entry envp, all-or-nothing clip): the
//! per-slot `SHELL_VAR_EXPORTED` mark bounds propagation to
//! `export`-ed vars only — the POSIX split. Bookkeeping binds
//! (`read`/`let`/`getopts` OPTIND/OPTARG, the `for` var, `set`)
//! mint slots unmarked and can never exhaust the envp budget; a
//! re-assign preserves the mark (POSIX attribute persistence); the
//! `for` snapshot/restore pair carries it so SCRIPT_RO restores the
//! slot exactly. `export NAME` (no `=`) arms an existing binding or
//! mints `NAME=` marked; `export NAME V` (a space in the arg) keeps
//! the `usage: export <name=val>` refusal. The exported-set clip
//! stays all-or-nothing — `run: envp exceeds the contract bounds`
//! is legible, never a silent drop of a user-marked var.
//!
//! n-SE-1 (whole-table propagation): disposed by the same mark —
//! bookkeeping scratch and `read`-captured input no longer leak
//! into a child's DDENV envp.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SHELL: &str = "shell/src/main.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/shell-envp-r1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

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

    /// m-SE-1 — the wire alphabet is a real predicate over value
    /// bytes, gated inside `u19_assign` between the 64-byte bound and
    /// the store, refusing `<verb>: bad byte` — the typed class the
    /// script runner already uses, before any door opens.
    #[test]
    fn value_charset_gated_at_bind() {
        let shell = read_anchor(SHELL);
        let wire = fn_body(&shell, "fn u19_val_wire");
        assert!(wire.contains("0x20..=0x7e"));
        assert!(wire.contains("val.iter().all("));
        let assign = fn_body(&shell, "fn u19_assign");
        assert_in_order(
            assign,
            &[
                "if val.len() > SHELL_VAR_VAL_MAX",
                "if !u19_val_wire(val)",
                "refuse_line(con, \": bad byte\")",
                "u19_store(name, val)",
            ],
        );
        // Every value producer routes through the gated paths —
        // `read`'s pipe_in leg among them.
        let rd = fn_body(&shell, "fn cmd_read");
        assert!(rd.contains("u19_assign(con, \"read\", nm.as_bytes(), val)"));
        assert!(shell.contains("u19_assign(con, \"getopts\", b\"OPTIND\""));
        assert!(shell.contains("u19_assign(con, \"let\", name.as_bytes()"));
    }

    /// m-SE-1 — the `for` var is the one `u19_store` path that mints
    /// bytes outside `u19_assign`, so its word gates the wire
    /// alphabet pre-store: `for: bad byte`, LOOP_ACTIVE cleared, the
    /// SCRIPT_RO snapshot restored before the arm returns.
    #[test]
    fn for_var_charset_gated_pre_store() {
        let shell = read_anchor(SHELL);
        let spos = shell
            .find("u19_store(nm, &rest[o as usize..(o + l) as usize]")
            .expect("for u19_store needle drifted");
        let pre = &shell[..spos];
        let gate = pre
            .rfind("u19_val_wire(&rest[o as usize..(o + l) as usize])")
            .expect("for-var wire gate gone");
        assert_in_order(
            &shell[gate..],
            &[
                "u19_val_wire(&rest[o as usize..(o + l) as usize])",
                "u23_refuse(con, b\"for\", \": bad byte\")",
                "u19_store(nm,",
            ],
        );
    }

    /// m-SE-2 — the export mark is a per-slot arena alongside the
    /// four SHELL_VAR_* tables, bounded by the same 16-slot shape.
    #[test]
    fn export_mark_is_per_slot() {
        let shell = read_anchor(SHELL);
        assert!(
            shell.contains(
                "static mut SHELL_VAR_EXPORTED: [bool; SHELL_VARS_MAX] = [false; SHELL_VARS_MAX];"
            ),
            "SHELL_VAR_EXPORTED arena missing"
        );
        assert!(shell.contains("const SHELL_VARS_MAX: usize = 16;"));
        // The mark helper only writes a live slot's flag.
        let mark = fn_body(&shell, "fn u19_mark_exported");
        assert!(mark.contains("u19_slot(name)"));
        assert!(mark.contains("exp[i] = true"));
    }

    /// m-SE-2 — staging propagates EXPORTED slots only, in table
    /// order, and the exported-set clip stays the all-or-nothing
    /// `envp exceeds the contract bounds` refusal before pm_open.
    #[test]
    fn staging_filters_unmarked_slots() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run");
        assert_in_order(
            body,
            &[
                "let exported = unsafe { &*(&raw const SHELL_VAR_EXPORTED) };",
                "if nlens[i] == 0 {\n                continue;" /* Re-aim (corr-echo-envp-argc0-nits): staging indented under `if !bare` */,
                "if !exported[i] {\n                continue;" /* Re-aim (corr-echo-envp-argc0-nits): staging indented under `if !bare` */,
                "env_clipped = true;\n                break;" /* Re-aim (corr-echo-envp-argc0-nits): staging indented under `if !bare` */,
                "envbuf[envc][n] = b'=';",
                "run: envp exceeds the contract bounds",
                "let Some(ep) = pm_open()",
            ],
        );
    }

    /// `export NAME=V` assigns through u19_assign then arms the
    /// mark; `export NAME` arms an existing binding or mints
    /// `NAME=` marked; a spaced arg keeps the usage refusal; `set`
    /// never arms.
    #[test]
    fn export_verb_semantics() {
        let shell = read_anchor(SHELL);
        let export = fn_body(&shell, "fn cmd_export");
        assert_in_order(
            export,
            &[
                "u19_assign(con, \"export\", n.as_bytes(), v.as_bytes())",
                "u19_mark_exported(n.as_bytes())",
                "u19_assign(con, \"export\", arg.as_bytes(), b\"\")",
                "u19_mark_exported(arg.as_bytes())",
            ],
        );
        assert!(export.contains("usage: export <name=val>"));
        let set = fn_body(&shell, "fn cmd_set");
        assert!(set.contains("u19_assign(con, \"set\", n.as_bytes(), v.as_bytes())"));
        assert!(!set.contains("u19_mark_exported"));
        // Bare `export` still lists the table.
        assert!(export.contains("u19_list(con)"));
    }

    /// Mark lifecycle: a minted slot starts unmarked (re-assign
    /// preserves an existing mark — POSIX's attribute survives
    /// `NAME=v`), `unset` shifts the arena with the rest of the
    /// table, and the SCRIPT_RO snapshot/restore pair carries the
    /// flag so a ReadOnly `for` restores the slot exactly.
    #[test]
    fn mark_lifecycle() {
        let shell = read_anchor(SHELL);
        let store = fn_body(&shell, "fn u19_store");
        assert!(store.contains("if fresh {"));
        assert!(store.contains("exp[i] = false"));
        let unset = fn_body(&shell, "fn u19_unset");
        assert!(unset.contains("exp[j] = exp[j + 1];"));
        assert!(unset.contains("exp[SHELL_VARS_MAX - 1] = false;"));
        let snap = fn_body(&shell, "fn u19_var_snapshot");
        assert!(snap.contains("Some((buf, vlen, exp[i]))"));
        let rst = fn_body(&shell, "fn u19_var_restore");
        assert_in_order(
            rst,
            &[
                "Some((buf, len, exp))",
                "u19_store(name, &buf[..len])",
                "u19_mark_exported(name)",
                "None => u19_unset(name)",
            ],
        );
    }

    /// Deliverables per lane convention: MODS/ROWS sorted admits,
    /// lib.rs END decl, the TRACK-U row at END, the sidecar shape.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_shell_envp_r1;"), "MODS missing");
        assert!(successor_admits("| shell-envp-r1 |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        // Re-aim (rev-shell-envp-r1-1): successor-admitting hatch —
        // a later lane's decl appends past this one at END.
        assert!(
            last_mod.trim() == "pub mod r_shell_envp_r1;"
                || crate::successor_admits(last_mod.trim()),
            "r_shell_envp_r1 must be the lib.rs END decl or a successor"
        );
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no table rows in TRACK-U");
        // Re-aim (rev-shell-envp-r1-1): successor-admitting hatch.
        assert!(
            last_row.starts_with("| shell-envp-r1 |")
                || crate::successor_admits(last_row.trim()),
            "shell-envp-r1 row must close the ledger or a successor (found: {last_row})"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(sc.contains("corr/shell-envp-r1"), "sidecar missing branch name");
    }
}
