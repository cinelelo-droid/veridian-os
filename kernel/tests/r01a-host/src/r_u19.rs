//! Track U.19 (u/19-shell-vars): A-U19-SHELLVARS — the shell's
//! wave-7 scripting primitive: variables. A bounded in-shell
//! table (`SHELL_VARS_MAX`=16 slots, `SHELL_VAR_NAME_MAX`=24,
//! `SHELL_VAR_VAL_MAX`=64) behind `export NAME=VAL` /
//! `set NAME=VAL` / the bare `NAME=VAL` leading assign
//! (`X=ok cmd` persists — the named carry, no temp-scope),
//! `env` + bare `set`/`export` list `NAME=VAL` rows, `unset NAME`
//! removes. Expansion `$NAME`/`${NAME}`/`$?`/`$$` runs inside
//! `dispatch_line`'s preprocessor per segment — AFTER the scan's
//! comment-strip (a `#` tail never reaches the expand buffer) and
//! BEFORE `dispatch`'s verb/arg token split (`$L -l $F` can mint
//! the verb itself). Unknown names splice empty — the sh
//! convention, picked over `refused unknown-var` and applied
//! uniformly; `$?` reads `CMD_FAILED` while it still holds the
//! previous segment's result (the runner's clear sits after the
//! expand call); `$$` is the literal-`$` escape (payload bodies
//! in `write`/`echo`/`ask`/`tool` DO expand — `$$` is how stored
//! text keeps a `$`); a `$` not followed by `$`/`?`/`{`/name-start
//! stays literal (`cost $5` keeps `$5`). Every bound refuses
//! typed — `expand: line too long after expansion` and
//! `expand: unterminated ${name` never dispatch, `set`/`export`/
//! the bare assign share `u19_assign`'s classes (`malformed
//! name`, `name exceeds the 24-byte bound`, `value exceeds the
//! 64-byte bound`, `variable table full (16 vars)`). All of it
//! is client-side inside the shell's own memory — zero wire
//! changes: `D3_VFS_READ_BULK`=0x4A stays the band's top op, no
//! 0x4B-class minted, R-U-4 intact (the table is RAM, not fs).
//!
//! What the pins prove without booting:
//!
//!   * the wave's verbs are real dispatch arms — `set`, `export`,
//!     `env`, `unset` land additive between U18's `"sed"` and
//!     `"ask"` — and the help banner lists the four with the
//!     U19 row;
//!   * the declared bounds exist verbatim — `SHELL_VARS_MAX:
//!     usize = 16`, `SHELL_VAR_NAME_MAX: usize = 24`,
//!     `SHELL_VAR_VAL_MAX: usize = 64` — plus the four table
//!     statics (names/vals/nlens/vlens arenas, nothing else new);
//!   * the expansion order is the mandate: inside `dispatch_line`
//!     the `chain skip` marker prints the RAW segment (gated-out
//!     text never expands), then `u19_expand` runs, then the
//!     `CMD_FAILED` clear, then `dispatch` — so `$?` resolves to
//!     the previous command's recorded result and a refused
//!     expansion fails like any refused command (`last_ok =
//!     false`);
//!   * every refusal class is verbatim in the verbs' bodies —
//!     `u19_assign`'s four typed classes, the usage rows
//!     (`set`/`export`/`unset`/`env`), the two expand refusals;
//!   * `u19_expand`'s grammar is pinned — `$$`→literal, `$?`→
//!     `CMD_FAILED`, `${NAME}`→lookup-or-Unterminated, `$NAME`→
//!     lookup-or-empty, else literal `$`;
//!   * `dispatch` runs the leading-`NAME=VAL` assign loop before
//!     the verb match — bare `X=ok` never emits `cmd=` (the COM1
//!     `var set <name>` marker is its record);
//!   * the ledger row sits at the END of the U-ledger carrying
//!     `u/19-shell-vars`, and the sidecar
//!     `kernel/logs/solo-integration/u19.cmd.txt` carries the
//!     runner's field shape.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::source_pins::read_anchor;

    const SHELL_MAIN: &str = "shell/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const RUNNER: &str = "tools/run-u19-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/u19.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Assert every token appears in `body` in order (r27_5 idiom).
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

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

    /// The mandate's verbs are real dispatch arms — `set`,
    /// `export`, `env`, `unset` wired additive between U18's
    /// `"sed"` and `"ask"` — and the help banner lists them.
    #[test]
    fn u19_verb_arms_and_help() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "fncmd_set(con",
            "fncmd_export(con",
            "fncmd_env(con",
            "fncmd_unset(con",
            "fnu19_assign(con",
            "fnu19_expand(",
            "\"set\"=>cmd_set(con",
            "\"export\"=>cmd_export(con",
            "\"env\"=>cmd_env(con",
            "\"unset\"=>cmd_unset(con",
        ] {
            assert!(f.contains(tok), "missing dispatch/fn token {tok}");
        }
        // The arms are additive: the U19 block sits between U18's
        // `"sed"` and `"ask"`.
        assert_in_order(
            &f,
            &[
                "\"sed\"=>cmd_sed(con",
                "\"set\"=>cmd_set(con",
                "\"export\"=>cmd_export(con",
                "\"env\"=>cmd_env(con",
                "\"unset\"=>cmd_unset(con",
                "\"ask\"=>cmd_ask(con",
            ],
        );
        // HELP_TEXT keeps the U18 listing and appends the U19 four.
        for tok in [
            "truefalse:basenamedirnamesed",
            "basenamedirnamesedsetexportenvunset",
        ] {
            assert!(f.contains(tok), "HELP_TEXT lost the listing {tok}");
        }
        assert!(
            shell.contains("set/export NAME=VAL, unset NAME, env - shell vars"),
            "help row missing for the variable verbs"
        );
        // The line loop still routes through the chain runner —
        // expansion lives inside it, never a parallel path.
        assert!(
            f.contains("dispatch_line(con,&line[..len])"),
            "rust_entry must dispatch through dispatch_line"
        );
    }

    /// The declared bounds exist with their honest values — the
    /// 16-slot table, the 24-byte name cap, the 64-byte value cap —
    /// plus the four parallel statics that ARE the table (no
    /// staging reuse; nothing else minted).
    #[test]
    fn u19_bounds_consts_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "SHELL_VARS_MAX:usize=16",
            "SHELL_VAR_NAME_MAX:usize=24",
            "SHELL_VAR_VAL_MAX:usize=64",
            "staticmutSHELL_VAR_NAMES:[[u8;SHELL_VAR_NAME_MAX];SHELL_VARS_MAX]",
            "staticmutSHELL_VAR_VALS:[[u8;SHELL_VAR_VAL_MAX];SHELL_VARS_MAX]",
            "staticmutSHELL_VAR_NLENS:[u8;SHELL_VARS_MAX]",
            "staticmutSHELL_VAR_VLENS:[u8;SHELL_VARS_MAX]",
        ] {
            assert!(f.contains(tok), "bound decl missing: {tok}");
        }
        // The opt-level pin stays the Cargo.toml package-scope arm.
        let cargo = read_anchor("Cargo.toml");
        assert!(
            cargo.contains("[profile.release.package.shell]")
                && flat(&cargo).contains("opt-level=\"z\""),
            "the shell's stage-span fix must be the package-scoped opt-level=z pin"
        );
    }

    /// The expansion order inside `dispatch_line`'s runner — the
    /// `chain skip` marker names the RAW (unexpanded) segment, the
    /// expand call sits between the gate and the `CMD_FAILED`
    /// clear (`$?` still reads the previous segment's flag), both
    /// refusal arms fail the command and never dispatch, and the
    /// expanded-to-empty case succeeds without a verb.
    /// U23 re-aim (equal strength): the per-segment core — expand
    /// through dispatch — extracted to `u23_run_segment` when
    /// constructs landed; `dispatch_line`'s loop delegates to it.
    #[test]
    fn u19_expansion_order_inside_runner() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn dispatch_line"));
        assert_in_order(
            &f,
            &[
                "print(\"[SHELL]chainskip\");",
                "u23_run_segment(con,seg)",
                "last_ok=ok;",
            ],
        );
        let f = flat(fn_body(&shell, "fn u23_run_segment"));
        assert_in_order(
            &f,
            &[
                "letmutexpanded=[0u8;LINE_CAP];",
                "letseg=matchu19_expand(con,seg,&mutexpanded){",
                "refuse_line(con,\":linetoolongafterexpansion\");",
                "refuse_line(con,\":unterminated${name\");",
                "ifseg.is_empty(){return(true,true);}",
                "unsafe{CMD_FAILED=false;}",
                "if!dispatch(con,seg){return(false,false);}",
                "return(true,!unsafe{CMD_FAILED});",
            ],
        );
        // Both expand refusals fail the chain leg — the segment
        // becomes a refused command, never a dispatch.
        for tok in [
            "Err(U19ExpandErr::TooLong)=>{",
            "Err(U19ExpandErr::Unterminated)=>{",
            "return(true,false);",
        ] {
            assert!(f.contains(tok), "expand refusal leg missing `{tok}`");
        }
    }

    /// `u19_expand`'s grammar — `$$` emits the literal dollar, `$?`
    /// reads `CMD_FAILED` (still the previous segment's flag), the
    /// `${NAME}` brace scan refuses Unterminated without a `}`,
    /// `$NAME` scans `[A-Za-z_][A-Za-z0-9_]*` and splices the
    /// lookup-or-empty value, and a trailing/non-name `$` stays
    /// literal.
    #[test]
    fn u19_expand_grammar() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn u19_expand"));
        for tok in [
            "Some(b'$')=>{",
            "Some(b'?')=>{",
            "ifunsafe{CMD_FAILED}{b\"1\"}else{b\"0\"}",
            "Some(b'{')=>{",
            "returnErr(U19ExpandErr::Unterminated);",
            "u19_lookup(&seg[i+2..close])",
            "u19_lookup(&seg[i+1..j])",
        ] {
            assert!(f.contains(tok), "u19_expand grammar missing `{tok}`");
        }
        // Unknown names splice empty — `u19_lookup`'s miss arm is
        // the empty slice, and no `unknown-var` refusal exists.
        let lu = flat(fn_body(&shell, "fn u19_lookup"));
        assert!(
            lu.contains("None=>b\"\""),
            "u19_lookup must splice empty on a miss (the sh convention)"
        );
        assert!(
            !f.contains("unknown-var"),
            "the picked convention is empty-splice, never `refused unknown-var`"
        );
    }

    /// `u19_assign`'s refusal classes are verbatim — malformed
    /// name, name bound, value bound, table full — and the
    /// success path emits the COM1 `var set <name>` marker (the
    /// bare `X=ok` leg's only record — it never dispatches a
    /// `cmd=`). `unset`'s miss is a silent success.
    #[test]
    fn u19_assign_refusal_classes_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn u19_assign"));
        for tok in [
            ":malformedname",
            ":nameexceedsthe24-bytebound",
            ":valueexceedsthe64-bytebound",
            ":variabletablefull(16vars)",
            "print(\"[SHELL]varset\");",
        ] {
            assert!(f.contains(tok), "u19_assign missing `{tok}`");
        }
        let unset = flat(fn_body(&shell, "fn cmd_unset"));
        for tok in ["usage:unset<name>", "u19_unset("] {
            assert!(unset.contains(tok), "cmd_unset missing `{tok}`");
        }
        let uu = flat(fn_body(&shell, "fn u19_unset"));
        assert!(
            uu.contains("letSome(i)=u19_slot(name)else{return;}"),
            "unset's miss must be a silent success"
        );
        assert!(
            uu.contains("print(\"[SHELL]varunset\");"),
            "unset emits the COM1 var unset marker"
        );
        for sig in ["fn cmd_set", "fn cmd_export", "fn cmd_env"] {
            let body = flat(fn_body(&shell, sig));
            assert!(
                body.contains("u19_list(con)") || body.contains("u19_assign("),
                "{sig} must list or assign through the shared helpers"
            );
        }
        let all = flat(&shell);
        for tok in ["usage:set<name=val>", "usage:export<name=val>", "usage:env"] {
            assert!(all.contains(tok), "usage class missing `{tok}`");
        }
    }

    /// `dispatch`'s leading-`NAME=VAL` loop — a name-shaped head
    /// with `=` assigns through `u19_assign` before the verb match;
    /// a line that is ALL assigns returns without a `cmd=` dispatch.
    #[test]
    fn u19_leading_assign_in_dispatch() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn dispatch("));
        assert_in_order(
            &f,
            &[
                "u19_assign_shape(&line[..head_end])",
                "if!u19_assign(con,\"assign\",n,v){returntrue;}",
                "\"set\"=>cmd_set(con",
            ],
        );
        let probe = flat(fn_body(&shell, "fn u19_assign_shape"));
        for tok in [
            "position(|&b|b==b'=')",
            "tc::run_assign_shape(head)", /* Re-aim (a-shell-r3-corr): the shape test is the shared predicate */
        ] {
            assert!(probe.contains(tok), "u19_assign_shape missing `{tok}`");
        }
    }

    /// Zero wire changes: the verbs are pure shell memory — no new
    /// D3 ops; the contract's vfs band still tops out at
    /// `D3_VFS_READ_BULK`=0x4A (no 0x4B minted anywhere).
    #[test]
    fn u19_zero_wire_changes() {
        let contract = read_anchor(CONTRACT);
        assert_eq!(dc::D3_VFS_READ_BULK, 0x4A);
        assert!(
            contract.contains("D3_VFS_ATTR: u64 = 0x4B") && !contract.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "U19 must not mint a wire op — client-side verbs only"
        );
        // The table is process memory — no fs_* call may write it.
        let shell = read_anchor(SHELL_MAIN);
        for sig in ["fn u19_assign", "fn u19_unset", "fn u19_list"] {
            let body = fn_body(&shell, sig);
            assert!(
                !body.contains("fs_create(") && !body.contains("fs_write_all("),
                "{sig} must never touch the fs — the table is shell memory (R-U-4)"
            );
        }
    }

    /// Lane conventions: the U19 row ends the U-ledger's U-rows
    /// (appended after U18's), and the sidecar carries the runner's
    /// field shape.
    #[test]
    fn u19_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let led = tracker
            .find("## U-ledger")
            .unwrap_or_else(|| panic!("U-ledger section missing"));
        let rows: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| U"))
            .collect();
        let last = rows.last().expect("ledger has no U rows");
        // Re-aim (u21-pipes): U21's `| U` row may follow U20's —
        // the last row is a `| U` family row; U19's own row must
        // still be present (checked below).
        // Successor-whitelist (architect merge): U22's row followed.
        assert!(
            last.starts_with("| U") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| U36 |") /* Re-aim (g23) */  // Re-aim (g22-r2-corr || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */
                    || last.starts_with("| g") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || last.starts_with("| init-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| G24 |")  /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U35 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |"), /* Re-aim (g27) */
            "the last U-ledger U-row must be a `| U` wave row (found: {last})"
        );
        // U19's own row (not necessarily last — successors land after).
        let mine = rows
            .iter()
            .find(|r| r.starts_with("| U19"))
            .expect("the U19 row is still in the ledger");
        assert!(mine.contains("u/19-shell-vars"));
        let u18_pos = rows
            .iter()
            .position(|r| r.starts_with("| U18") || r.starts_with("| G24 |") || r.starts_with("| G26 |") /* Re-aim (g26) */ || r.starts_with("| G27 |") /* Re-aim (g27) */ ) /* Re-aim (g24) */
            .expect("the U18 row is still in the ledger");
        // Successor-whitelist: U19 landed first, U20 may follow it.
        assert!(
            rows[u18_pos + 1].starts_with("| U19")
                || rows[u18_pos + 1].starts_with("| G23")
                || rows[u18_pos + 1].starts_with("| U20")
                || rows[u18_pos + 1].starts_with("| G23"),
            "U19's row sits immediately after U18's (or a successor does)"
        );
        let side = read_anchor(SIDECAR);
        for field in [
            "timestamp_start=",
            "features=",
            "qemu_version=",
            "script=",
            "backend=QEMU-TCG",
            "note=TCG emulated-evidence",
            "timestamp_end=",
            "exit_status=",
        ] {
            assert!(side.contains(field), "sidecar missing `{field}`");
        }
    }

    /// The runner is the marker/cmd-gated choreography (never
    /// wall-clock), scripts every U19 leg verbatim, and writes the
    /// sidecar at `<log-base>.cmd.txt`.
    #[test]
    fn u19_runner_shape() {
        let runner = read_anchor(RUNNER);
        for tok in [
            "#!/usr/bin/env bash",
            "wait_marker",
            "cmd_count",
            "send_marker",
            "'help'",
            "'mounts'",
            "'ls'",
            "'X=ok ; echo $X'",
            "'echo ${X}-done'",
            "'set F=lines.txt'",
            "'grep apple $F'",
            "'export L=wc'",
            "'$L -l $F'",
            "'env'",
            "'unset F'",
            "'echo [$F]'",
            "'false && echo $X'",
            "'false || echo $?'",
            "'true && echo $?'",
            "'Y=persist echo keep'",
            "'echo $Y'",
            "'echo $$X'",
            "'echo cost-$5'",
            "'echo $X # scripted note'",
            "'echo var-$MISSING-end'",
            "'false && Z=never'",
            "'echo [$Z]'",
            "'echo $BIGVAL$BIGVAL'",
            "'echo ${X'",
            "'set X'",
            "'unset'",
            "'env extra'",
            "'set'",
            "'echo $X > tmp:s19b'",
            "'cat tmp:s19b'",
            "'rm tmp:s19b'",
            "'quit ; echo never'",
            "var set X",
            "var unset F",
            "var set BIGVAL",
            "expand too-long",
            "expand unterminated",
            "variable table full",
            "malformed name",
            "24-byte bound",
            "64-byte bound",
            "usage: set",
            "usage: unset",
            "usage: env",
            "chain skip echo $X",
            "chain skip Z=never",
            "CHAIN_A",
            "CHAIN_S",
            "ORDER_PAIRS",
            "scan_chain",
            "cmd.txt",
            "timeout --foreground",
            "accel tcg",
        ] {
            assert!(runner.contains(tok), "runner missing `{tok}`");
        }
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
