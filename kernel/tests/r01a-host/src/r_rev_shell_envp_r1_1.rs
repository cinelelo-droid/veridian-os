//! Lane `rev/shell-envp-r1-1` (r_rev_shell_envp_r1_1): hostile review
//! of merged `corr/shell-envp-r1` — REV-SHELL-ENVP-R1-1.md, verdict
//! REVISE (0c/0M/1m/2n). Review-only: zero production bytes.
//!
//! Verified CLOSED at mechanism level: m-SE-1 (every var-write path
//! gates `u19_val_wire` 0x20..=0x7e — `u19_assign` at bind, the `for`
//! var pre-store, restore's gated bytes only; the alphabet is the
//! contract's pack/decode set verbatim, `=` reachable) and
//! m-SE-2+n-SE-1 (per-slot `SHELL_VAR_EXPORTED` — arm on `export`,
//! survive re-assign, shift+clear on `unset`, ride the SCRIPT_RO
//! snapshot/restore; mark mutations unreachable under RO since every
//! mutating head is refused at `script_ro_stage_ok`). Exported-only
//! staging keeps the all-or-nothing clip legible before `pm_open`;
//! envc=0 ships empty; zero ABI drift.
//!
//! Filed: R-SER1-1 (m) — `cmd_run`'s name + argv tokens reach
//! `spawn_runv`'s pack probe ungated: a `$( )`-spliced byte outside
//! the wire alphabet refuses generic `malformed` AFTER `pm_open` —
//! the placement/legibility wart m-SE-1 closed on envp survives on
//! the sibling leg. The defect pin asserts the gated shape and FAILS
//! on the current tree.
//! n-SE-R1-1 (n): the bind gate over-covers unexported locals —
//! shell-local vars can no longer hold bytes outside the wire
//! alphabet for purely-local use. n-SE-R1-2 (n): bare
//! `export`/`env`/`set` list every slot without marking which are
//! exported — cosmetic observability gap, no wire effect.
//!
//! Re-aim (shell-envp-r2): the corr/shell-envp-r2 corrective closed
//! R-SER1-1 (the defect pin's asserted shape now holds — it passes
//! at post-fix truth) and disposed n-SE-R1-2 (`u19_list` prints a
//! `* ` mark column on exported rows — the note pin re-derived to
//! the disposed shape below). n-SE-R1-1 stays accepted hardening,
//! documented in docs/corr/SHELL-ENVP-R2-CORRECTIVE.md.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SHELL: &str = "shell/src/main.rs";
    const CONTRACT: &str = "shared/src/spawn_contract.rs";
    const TC: &str = "shared/src/assist_toolcall.rs";
    const SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-shell-envp-r1-1.cmd.txt";
    const REPORT: &str = "docs/audits/REV-SHELL-ENVP-R1-1.md";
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

    /// m-SE-1 verified closed — the write-path census is complete:
    /// `u19_store(` occurs exactly 4× (def + u19_assign interior +
    /// for-var + restore) and `u19_assign(` exactly 20× (def + 19
    /// enumerated call sites). Every producer routes through the
    /// gated paths — no fourth store, no ungated assign arm.
    #[test]
    fn write_path_census_complete() {
        let shell = read_anchor(SHELL);
        assert_eq!(
            shell.matches("u19_store(").count(),
            4,
            "a new u19_store caller appeared — re-audit its charset gate"
        );
        assert_eq!(
            shell.matches("u19_assign(").count(),
            20,
            "a new u19_assign caller appeared — it rides the shared gate"
        );
        // The three store legs, each accounted for.
        assert!(shell.contains("u19_store(name, val)")); // u19_assign interior — gated
        assert!(shell.contains("u19_store(nm, &rest[o as usize..(o + l) as usize])")); // for — gated
        assert!(shell.contains("u19_store(name, &buf[..len])")); // restore — gated bytes
    }

    /// m-SE-1 — the gate is the contract's alphabet verbatim on BOTH
    /// wire sides (pack AND decode), so nothing the gate admits can
    /// die at the door, and `=` (0x3d) stays reachable in values.
    #[test]
    fn wire_alphabet_matches_contract_both_sides() {
        let shell = read_anchor(SHELL);
        let wire = fn_body(&shell, "fn u19_val_wire");
        assert!(wire.contains("val.iter().all(|&b| (0x20..=0x7e).contains(&b))"));
        let sc = read_anchor(CONTRACT);
        let pack = fn_body(&sc, "pub fn spawn_entry_pack");
        assert!(pack.contains("(0x20..=0x7e).contains(&b)"));
        let dec = fn_body(&sc, "pub fn spawn_entry_decode");
        assert!(dec.contains("(0x20..=0x7e).contains(&b)"));
        // `=` (0x3d) is inside the wire alphabet — NAME=value stays
        // expressible.
        assert!((0x20..=0x7e).contains(&b'='));
    }

    /// m-SE-1 — bind-time order: the charset refusal sits between the
    /// 64-byte bound and `u19_store`, verb-tagged `<verb>: bad byte`,
    /// before any door open.
    #[test]
    fn bind_gate_order_is_pre_store() {
        let shell = read_anchor(SHELL);
        let assign = fn_body(&shell, "fn u19_assign");
        assert_in_order(
            assign,
            &[
                "if !u19_name_shape(name)",
                "if name.len() > SHELL_VAR_NAME_MAX",
                "if val.len() > SHELL_VAR_VAL_MAX",
                "if !u19_val_wire(val)",
                ": bad byte",
                "if !u19_store(name, val)",
            ],
        );
    }

    /// m-SE-1 — the `for` var's own pre-store gate: wire check on the
    /// post-expansion word slice, `for: bad byte`, LOOP_ACTIVE
    /// cleared, SCRIPT_RO snapshot restored — before `u19_store`.
    #[test]
    fn for_var_gate_pre_store_and_restored() {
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
                "unsafe { LOOP_ACTIVE = false; }",
                "u19_var_restore(nm, save)",
                "u19_store(nm,",
            ],
        );
    }

    /// m-SE-2 — exported-only staging: the `!exported[i]` skip sits
    /// between the live-slot check and the clip; the all-or-nothing
    /// `envp exceeds the contract bounds` refusal precedes `pm_open`;
    /// `=` lands at position ≥1 by construction.
    #[test]
    fn staging_exported_only_clip_before_door() {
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
                "run: envp exceeds the contract bounds (8 entries, 32 bytes each)",
                "let Some(ep) = pm_open()",
            ],
        );
        // envc=0 ships an empty envp slice — no `envc < 1` arm.
        assert!(body.contains("&envp[..envc]"));
        // The envp `=` rule is satisfied by construction — names
        // carry ≥1 byte, so `envbuf[envc][n]` sits at pos ≥1.
        let lib = read_anchor(SYSCALLS);
        let runv = fn_body(&lib, "pub fn spawn_runv");
        assert!(runv.contains("position(|&b| b == b'=').is_some_and(|p| p >= 1)"));
    }

    /// m-SE-2 — mark lifecycle: fresh mint clears, reuse keeps,
    /// `unset` shifts + tail-clears, the SCRIPT_RO snapshot carries
    /// the flag, restore re-arms (arm-only is exact — under RO no
    /// mark-mutating head can run, so no disarm is ever owed).
    #[test]
    fn mark_lifecycle_verified() {
        let shell = read_anchor(SHELL);
        let store = fn_body(&shell, "fn u19_store");
        assert_in_order(store, &["if fresh {", "exp[i] = false"]);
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
                "if exp {",
                "u19_mark_exported(name)",
                "None => u19_unset(name)",
            ],
        );
    }

    /// m-SE-2 — the mark can only move through `cmd_export`, and
    /// under SCRIPT_RO every head that could arm or clear it is
    /// Mutating → the restore's arm-only shape can never leak.
    #[test]
    fn mark_mutations_ro_contained() {
        let shell = read_anchor(SHELL);
        // The only mark-arming call sites live in cmd_export (three:
        // the `K=V` arm, the existing-slot arm, and the mint arm) and
        // u19_var_restore (one).
        let mut count = 0usize;
        for (needle, n) in [
            ("u19_mark_exported(n.as_bytes())", 1usize),
            ("u19_mark_exported(arg.as_bytes())", 2usize),
            ("u19_mark_exported(name)", 1usize),
        ] {
            count += shell.matches(needle).count();
            assert_eq!(
                shell.matches(needle).count(),
                n,
                "mark-armer needle `{needle}` drifted — re-audit RO containment"
            );
        }
        assert_eq!(
            count, 4,
            "a new mark-armer appeared — re-audit RO containment"
        );
        let tc = read_anchor(TC);
        let head = fn_body(&tc, "pub fn script_head_class");
        for v in [
            "head == b\"unset\"",
            "head == b\"let\"",
            "head == b\"read\"",
            "head == b\"getopts\"",
            "head == b\"shift\"",
        ] {
            assert!(head.contains(v), "RO mutating set lost `{v}`");
        }
        // `set`/`export` with operands are Mutating at stage class.
        let stage = fn_body(&tc, "fn script_stage_class");
        assert!(stage.contains("head == b\"set\" || head == b\"export\""));
        let ok = fn_body(&tc, "pub fn script_ro_stage_ok");
        assert!(ok.contains("script_stage_class(head, tail, consume) == ScriptClass::ReadOnly"));
    }

    /// `export` verb edges: `K=V` assigns-then-arms (never arms a
    /// refused bind), bare `K` arms-or-mints `K=` marked, spaced arg
    /// keeps usage, bare lists, `set` never arms.
    #[test]
    fn export_verb_edges() {
        let shell = read_anchor(SHELL);
        let export = fn_body(&shell, "fn cmd_export");
        assert_in_order(
            export,
            &[
                "arg.is_empty()",
                "u19_list(con)",
                "u19_assign(con, \"export\", n.as_bytes(), v.as_bytes())",
                "u19_mark_exported(n.as_bytes())",
                "arg.contains(' ')",
                "usage: export <name=val>",
                "u19_slot(arg.as_bytes()).is_some()",
                "u19_mark_exported(arg.as_bytes())",
                "u19_assign(con, \"export\", arg.as_bytes(), b\"\")",
            ],
        );
        let set = fn_body(&shell, "fn cmd_set");
        assert!(!set.contains("u19_mark_exported"));
    }

    /// DEFECT R-SER1-1 (minor) — asserts the FIXED shape. Re-aim
    /// (shell-envp-r2): the corrective landed — `cmd_run` gates the
    /// name and each argv token through `u19_val_wire` before the
    /// bounds clip and before `pm_open`, refusing the typed
    /// `run: bad byte` class; this pin now PASSES at post-fix truth.
    /// (Pre-fix: a `$(cmd)` splice — fold covers `c <= b' '` only —
    /// landed ≥0x7f/DEL bytes verbatim in `name`/`tail`, the token
    /// passed the length-only checks, `pm_open` bound the epoch, and
    /// the client pack probe refused generic `malformed` AFTER the
    /// door opened — the placement + legibility wart m-SE-1 closed
    /// on envp, verbatim on the sibling leg.)
    #[test]
    fn defect_run_argv_charset_past_door() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run");
        // The name/token path must carry the wire gate before the
        // door opens — the envp leg's own remedy.
        assert_in_order(
            body,
            &[
                "u19_val_wire",
                "let Some(ep) = pm_open()",
            ],
        );
        // The argv leg itself must refuse typed, not defer to the
        // pack probe's generic `malformed`.
        let argv_span = &body[body.find("for tok in tail.split(' ')").expect("argv loop gone")
            ..body.find("if clipped {").expect("argv clip gone")];
        assert!(
            argv_span.contains("u19_val_wire"),
            "R-SER1-1 open: run's name+argv tokens reach the pack probe ungated — \
             a $( )-spliced non-wire byte refuses generic `malformed` after pm_open"
        );
    }

    /// n-SE-R1-1 — NOTE PIN: the bind gate over-covers by design —
    /// `u19_val_wire` lives in `u19_assign` (all values, exported or
    /// not), so shell-local vars can no longer hold bytes outside the
    /// alphabet for purely-local use. Accepted-hardening trade-off:
    /// stored==wire-clean is the simpler invariant, and no current
    /// consumer needs >0x7e.
    #[test]
    fn note_bind_gate_covers_locals_too() {
        let shell = read_anchor(SHELL);
        let assign = fn_body(&shell, "fn u19_assign");
        // The gate is unconditional in the shared assign path — not
        // conditioned on the export mark or a later staging step.
        assert!(assign.contains("if !u19_val_wire(val)"));
        assert!(
            !assign.contains("exported"),
            "gate became export-conditional — n-SE-R1-1 re-review"
        );
    }

    /// n-SE-R1-2 — DISPOSED by corr/shell-envp-r2: `u19_list` (bare
    /// `export`/`env`/`set`) now reads the SHELL_VAR_EXPORTED arena
    /// and prints a `* ` mark column on exported rows — the mark is
    /// observable; unmarked rows print `NAME=value` unchanged.
    /// Re-aim (shell-envp-r2): note pin re-derived to the disposed
    /// shape (was `!list.contains("exported")`).
    #[test]
    fn note_bare_list_shows_mark() {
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
    }

    /// The review report exists at the audit path with the verdict
    /// and all three finding tags.
    #[test]
    fn report_present() {
        let r = read_anchor(REPORT);
        for needle in [
            "Verdict: REVISE",
            "R-SER1-1",
            "n-SE-R1-1",
            "n-SE-R1-2",
        ] {
            assert!(r.contains(needle), "report missing `{needle}`");
        }
    }

    /// Deliverables per lane convention: MODS/ROWS sorted admits,
    /// lib.rs END decl, the TRACK-U row at END, the sidecar shape.
    #[test]
    fn lane_bookkeeping() {
        assert!(
            successor_admits("pub mod r_rev_shell_envp_r1_1;"),
            "MODS missing"
        );
        assert!(successor_admits("| rev-shell-envp-r1-1 |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_shell_envp_r1_1;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_shell_envp_r1_1 must be the lib.rs END decl or a successor"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| rev-shell-envp-r1-1 |"), "ledger row missing");
        // The lane row is the ledger's last `| ` row.
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no table rows in TRACK-U");
        assert!(
            last_row.starts_with("| rev-shell-envp-r1-1 |")
                || crate::successor_admits(last_row.trim()),
            "rev-shell-envp-r1-1 row must close the ledger (found: {last_row})"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(
            sc.contains("rev/shell-envp-r1-1"),
            "sidecar missing branch name"
        );
    }
}
