//! Lane `rev/shell-envp-1` (r_rev_shell_envp_1): the independent
//! hostile REVIEW of the merged `feat/shell-envp` lane (`0c5fb8dd`,
//! merge `21dc66a7` + re-aim `1081c241` on `hoplite/parion-f1e092d0`;
//! reviewed tree = base tip `1081c241`). Report
//! `docs/audits/REV-SHELL-ENVP-1.md`; verdict REVISE —
//! `0c/0M/2m/1n`; commit `rev-shell-envp-1: ×N`.
//!
//! Verified at mechanism level (pins bind the SOUND shapes so a
//! regression flips them): envp really rides the ARG channel the
//! door validates — `cmd_run` stages `NAME=value` into bounded
//! buffers and `spawn_runv` pushes `argc + envc` ARG entries in
//! strict seq order, argv first; `SPAWN_ENVP_MAX` is enforced on all
//! three layers (shell clip, `spawn_runv` pre-validation, `op_runv`
//! header + `op_arg` seq/`=` decode); `=` lands at position `n ≥ 1`
//! by construction (only `nlens[i] > 0` slots stage, name shape is
//! `[A-Za-z_][A-Za-z0-9_]*`); the argv/envp boundary is seq-typed
//! (`seq < argc` → argv), never content-sniffed, so no entry can
//! smuggle across it; bare `run` ships `envc=0` (no `envc < 1`
//! refusal exists door-side); zero ABI/wire bytes moved.
//!
//! Filed (pins bind the DEFECT truth at review HEAD so a corrective
//! flips them — marked `Re-aim (rev-shell-envp-1)` in place):
//! m-SE-1 (m): the staged comment's wire-alphabet invariant is
//!      false — `u19_assign` never gates a value's charset; `read`
//!      under `pipe_in` binds staged-row bytes verbatim (interior
//!      NULs, <0x20 controls, ≥0x7f) and `$(cmd)` splices bytes
//!      >0x20 verbatim (only `c <= b' '` folds). A stored non-wire
//!      byte then refuses inside `spawn_runv`'s pack probe as a
//!      generic `malformed` AFTER `pm_open` — displaced from the
//!      envp-bounds typed refusal the comment claims is "the only
//!      refusal class left". Fail-closed (pre-validation precedes
//!      the first ipc_call; `pm_close` reclaims).
//! m-SE-2 (m): `SHELL_VARS_MAX` 16 > `SPAWN_ENVP_MAX` 8 and the
//!      clip is all-or-nothing (`break` on the first failing slot)
//!      — a ninth live var or one `n+1+v ≥ 32` entry refuses EVERY
//!      `run` until `unset`, and bookkeeping vars (getopts
//!      OPTIND/OPTARG, the `for` loop var mid-body, `read`/`let`
//!      binds) share the budget.
//! n-SE-1 (n): whole-table propagation leaks shell bookkeeping and
//!      `read`-captured input into every child's DDENV envp — the
//!      documented no-export-flag shape, recorded as a note.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SHELL: &str = "shell/src/main.rs";
    const BYE: &str = "user/bye/src/main.rs";
    const SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const CONTRACT: &str = "shared/src/spawn_contract.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const DDENV: &str = "shared/src/ddenv.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-shell-envp-1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/REV-SHELL-ENVP-1.md";

    /// Slice from `sig`'s occurrence to the next item boundary
    /// (r27_7/r28_7 idiom — same shape r_shell_envp carries).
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

    /// V1 — the envp bound is enforced on all three layers with the
    /// contract's own constants: the shell's in-loop clip, the
    /// builder's pre-validation (before the first wire word), and
    /// the door's header cap + per-entry seq/decode rules.
    #[test]
    fn envp_bounds_triple_gated() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run");
        assert!(body.contains("envc >= sc::SPAWN_ENVP_MAX"));
        assert!(body.contains("n + 1 + v >= sc::SPAWN_ARG_BYTES"));

        let lib = read_anchor(SYSCALLS);
        let runv = fn_body(&lib, "pub fn spawn_runv");
        for tok in [
            "envp.len() > sc::SPAWN_ENVP_MAX",
            "!entry.iter().position(|&b| b == b'=').is_some_and(|p| p >= 1)",
            "!sc::spawn_entry_pack(entry, &mut probe)",
        ] {
            assert!(runv.contains(tok), "spawn_runv missing `{tok}`");
        }
        // Client-side pre-validation precedes the first ipc_call —
        // a refused entry never arms a door stage.
        let pre = runv.find("argv.is_empty()").expect("pre-validation moved");
        let ipc = runv.find("ipc_call(ep").expect("RUNV ipc_call gone");
        assert!(pre < ipc, "pre-validation moved past the wire");

        let door = read_anchor(DOOR);
        let runv_d = fn_body(&door, "fn op_runv");
        assert!(runv_d.contains("envc > sc::SPAWN_ENVP_MAX as u64"));
        let arg_d = fn_body(&door, "fn op_arg");
        for tok in [
            "seq != stage.next_seq || seq >= stage.total()",
            "sc::spawn_entry_decode(&field, &mut text)",
            "text[..len].iter().position(|&b| b == b'=')",
        ] {
            assert!(arg_d.contains(tok), "op_arg missing `{tok}`");
        }
    }

    /// V2 — the argv/envp boundary is seq-typed, never content
    /// sniffed: the door splits on `seq < argc` (arm-time fixed) and
    /// the client pushes argv then envp, so an argv token with `=`
    /// stays argv and no envp entry can shift the boundary.
    #[test]
    fn argv_envp_boundary_is_seq_typed() {
        let door = read_anchor(DOOR);
        let arg_d = fn_body(&door, "fn op_arg");
        assert_in_order(
            arg_d,
            &[
                "if seq < argc {",
                "stage.args.argv[seq][..len].copy_from_slice(&text[..len]);",
                "stage.args.envp[seq - argc][..len].copy_from_slice(&text[..len]);",
            ],
        );
        let lib = read_anchor(SYSCALLS);
        let runv = fn_body(&lib, "pub fn spawn_runv");
        assert!(runv.contains("for entry in argv.iter().chain(envp.iter())"));
        // Header counts are the pushed counts — argv first.
        assert_in_order(
            runv,
            &[
                "msg.words[5] = argv.len() as u64;",
                "msg.words[6] = envp.len() as u64;",
            ],
        );
    }

    /// V3 — bare `run` still ships envc=0: the shell stages zero
    /// entries on an all-dead table, the door's header check has no
    /// `envc < 1` arm, and bye prints the honest `envc=` record.
    #[test]
    fn bare_run_envc_zero_intact() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run");
        assert_in_order(
            body,
            &[
                "let mut envc = 0usize;",
                "&envp[..envc]",
            ],
        );
        let door = read_anchor(DOOR);
        let runv_d = fn_body(&door, "fn op_runv");
        assert!(runv_d.contains("argc < 1"));
        assert!(
            !runv_d.contains("envc < 1"),
            "envc=0 became malformed — bare run regression"
        );
        let bye = read_anchor(BYE);
        assert!(bye.contains("[BYE] envc="));
        assert!(bye.contains("args.env(i)"));
    }

    /// V4 — `=` lands at position n ≥ 1 by construction: dead slots
    /// skip before staging and the name arena only ever holds
    /// `[A-Za-z_][A-Za-z0-9_]*`, so no staged entry can begin with
    /// `=` or carry an empty NAME.
    #[test]
    fn envp_eq_position_by_construction() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run");
        assert_in_order(
            body,
            &[
                "if nlens[i] == 0 {\n            continue;",
                "let n = nlens[i] as usize;",
                "envbuf[envc][n] = b'=';",
            ],
        );
        let assign = fn_body(&shell, "fn u19_assign");
        assert!(assign.contains("u19_name_shape(name)"));
    }

    /// V5 — zero ABI/wire drift: the contract constants, the strict
    /// entry pack/decode, the envc-bounded env reader, and the
    /// magic-corroborated `ddenv_args` accessor are all the
    /// pre-existing Wave-B1/DDENV-v3 surface.
    #[test]
    fn wire_surface_unchanged() {
        let sc = read_anchor(CONTRACT);
        assert!(sc.contains("pub const SPAWN_ENVP_MAX: usize = 8;"));
        assert!(sc.contains("pub const SPAWN_ARG_BYTES: usize = 32;"));
        assert!(sc.contains("pub fn spawn_entry_pack("));
        assert!(sc.contains("pub fn spawn_entry_decode("));
        let dd = read_anchor(DDENV);
        assert!(dd.contains("if i >= self.envc"));
        let urt = read_anchor(URT);
        let da = fn_body(&urt, "pub fn ddenv_args");
        assert!(da.contains("ddenv.args.magic == DDENV_ARGS_MAGIC"));
        assert!(da.contains("ddenv.args.version == DDENV_ARGS_VERSION"));
    }

    /// m-SE-1 — DEFECT PIN (asserts the current defective truth;
    /// a corrective gating value charset flips it red).
    /// `u19_assign` gates name shape and the 24/64 lengths only —
    /// no `0x20..=0x7e` check ever runs on a value — while two
    /// non-console producers write arbitrary bytes into the table:
    /// `read` under `pipe_in` binds staged-row fields verbatim, and
    /// the `$(cmd)` splice folds only `c <= b' '` (0x7f/≥0x80 pass).
    /// The staged comment's invariant — "the console's printable-
    /// ASCII line discipline keeps every stored byte inside the
    /// wire alphabet" — is therefore false.
    #[test]
    fn defect_value_charset_ungated() {
        let shell = read_anchor(SHELL);
        let assign = fn_body(&shell, "fn u19_assign");
        assert!(assign.contains("if val.len() > SHELL_VAR_VAL_MAX"));
        assert!(
            !assign.contains("0x20..=0x7e"),
            "u19_assign gained a value-charset gate — m-SE-1 fixed" // Re-aim (rev-shell-envp-1)
        );
        // `read`'s pipe_in leg binds the staged row verbatim — no
        // bad-byte arm like u17/u26 carry.
        let rd = fn_body(&shell, "fn cmd_read");
        assert!(rd.contains("u19_assign(con, \"read\", nm.as_bytes(), val)"));
        assert!(
            !rd.contains("0x20..=0x7e"),
            "read's pipe leg gained a charset gate — m-SE-1 fixed" // Re-aim (rev-shell-envp-1)
        );
        // The substitution splice normalizes only `c <= b' '` —
        // DEL and high bytes pass verbatim into spliced `set` text.
        assert!(shell.contains("if c <= b' ' {"));
        // The false invariant is documented verbatim in cmd_run.
        let body = fn_body(&shell, "fn cmd_run");
        assert!(
            body.contains("the only refusal class\n"),
            "cmd_run's wire-alphabet claim moved — re-check m-SE-1"
        );
    }

    /// m-SE-1 (placement) — DEFECT PIN: the envp clip is length-only
    /// and precedes `pm_open`, but the charset refusal lives inside
    /// `spawn_runv`'s pack probe — it fires AFTER the epoch binds and
    /// reports generic `malformed`, not the envp-bounds refusal the
    /// comment promises.
    #[test]
    fn defect_charset_refusal_past_door() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run");
        // Staging-to-open order: clip check, then pm_open — the
        // bounds refusal is genuinely refuse-before-door.
        assert_in_order(
            body,
            &[
                "if env_clipped {",
                "run: envp exceeds the contract bounds",
                "let Some(ep) = pm_open()",
                "spawn_runv(ep, name, &argv[..argc], &envp[..envc])",
            ],
        );
        // The envp staging leg carries no charset check — the only
        // gates between the clip and pm_open are the two length
        // compares.
        let stage = &body[body.find("let mut envbuf").expect("envbuf gone")
            ..body.find("let Some(ep) = pm_open()").expect("pm_open gone")];
        assert!(
            !stage.contains("0x20"),
            "envp staging gained a charset gate — m-SE-1 fixed" // Re-aim (rev-shell-envp-1)
        );
        // The builder's pack probe is where the charset refusal
        // actually lands — a local `malformed` after pm_open.
        let lib = read_anchor(SYSCALLS);
        let runv = fn_body(&lib, "pub fn spawn_runv");
        assert_in_order(
            runv,
            &[
                "!sc::spawn_entry_pack(entry, &mut probe)",
                "spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED)",
            ],
        );
    }

    /// m-SE-2 — DEFECT PIN: the table admits 16 live vars against an
    /// 8-entry wire bound and the clip is all-or-nothing — the loop
    /// `break`s on the first failing slot instead of skipping, so a
    /// ninth var or one `n+1+v ≥ 32` entry refuses every `run` until
    /// `unset`; bookkeeping producers (getopts OPTIND/OPTARG, the
    /// `for` var via `u19_store`, `read`) share the same budget.
    #[test]
    fn defect_table_cap_exceeds_wire_all_or_nothing() {
        let shell = read_anchor(SHELL);
        assert!(shell.contains("const SHELL_VARS_MAX: usize = 16;"));
        let sc = read_anchor(CONTRACT);
        assert!(sc.contains("pub const SPAWN_ENVP_MAX: usize = 8;"));
        let body = fn_body(&shell, "fn cmd_run");
        assert!(
            body.contains("env_clipped = true;\n            break;"),
            "clip gained a skip path — m-SE-2 fix shape changed" // Re-aim (rev-shell-envp-1)
        );
        // Bookkeeping binds ride the same table: getopts writes
        // OPTIND through u19_assign; the `for` loop var lands
        // through u19_store for the body's duration.
        assert!(shell.contains("u19_assign(con, \"getopts\", b\"OPTIND\""));
        assert!(shell.contains("u19_store(nm,"));
    }

    /// n-SE-1 — NOTE PIN: no export flag exists; the whole table —
    /// including getopts scratch, the live `for` variable, and
    /// `read`-captured input — propagates into every spawned
    /// domain's envp. Documented shape, recorded.
    #[test]
    fn note_whole_table_propagates_bookkeeping() {
        let shell = read_anchor(SHELL);
        assert!(
            !shell.contains("SHELL_VAR_EXPORTED"),
            "an export flag appeared — n-SE-1 re-review"
        );
        for tok in [
            "u19_assign(con, \"getopts\", b\"OPTARG\"",
            "u19_assign(con, \"read\", nm.as_bytes(), val)",
            "u19_assign(con, \"let\", name.as_bytes()",
        ] {
            assert!(shell.contains(tok), "bookkeeping producer `{tok}` gone");
        }
        // `set`/`export` still share the single store.
        let export = fn_body(&shell, "fn cmd_export");
        assert!(export.contains("u19_assign(con, \"export\", n.as_bytes(), v.as_bytes())"));
        let set = fn_body(&shell, "fn cmd_set");
        assert!(set.contains("u19_assign(con, \"set\", n.as_bytes(), v.as_bytes())"));
    }

    /// The review report exists at the audit path with the verdict
    /// and both finding tags.
    #[test]
    fn report_present() {
        let r = read_anchor(REPORT);
        for needle in ["Verdict: REVISE", "m-SE-1", "m-SE-2", "n-SE-1"] {
            assert!(r.contains(needle), "report missing `{needle}`");
        }
    }

    /// Deliverables per lane convention: MODS/ROWS sorted admits,
    /// lib.rs END decl, the TRACK-U row at END, the sidecar shape.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_rev_shell_envp_1;"), "MODS missing");
        assert!(successor_admits("| rev-shell-envp-1 |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_shell_envp_1;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_shell_envp_1 must be the lib.rs END decl or a successor"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| rev-shell-envp-1 |"), "ledger row missing");
        // The lane row is the ledger's last `| ` row.
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no table rows in TRACK-U");
        assert!(
            last_row.starts_with("| rev-shell-envp-1 |")
                || crate::successor_admits(last_row.trim()),
            "rev-shell-envp-1 row must close the ledger (found: {last_row})"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(sc.contains("rev/shell-envp-1"), "sidecar missing branch name");
    }
}
