//! Lane `feat/shell-envp` (r_shell_envp): the shell's variable table
//! rides `run`'s envp. RUNV already transports envp door-to-DDENV
//! (spawn-runv Wave B1); `cmd_run` passed `&[]`. Now every live
//! EXPORTED SHELL_VAR slot stages one `NAME=value` ARG push —
//! `export K=V`/`export K` ahead of `run` IS the child's
//! environment. Re-aim (shell-envp-r1): corr/shell-envp-r1 landed
//! the POSIX set-vs-export split (m-SE-2 + n-SE-1) — the per-slot
//! SHELL_VAR_EXPORTED mark bounds propagation, so bookkeeping binds
//! (`set`/`read`/`let`/`getopts`/`for`) stay shell-local and the
//! whole table no longer propagates. Staging stays in table order
//! (deterministic: slot order IS insertion order, `u19_unset`
//! shifts survivors to keep it). No ABI/wire change:
//! `SPAWN_ENVP_MAX`/`SPAWN_ARG_BYTES`/the `=`-at-≥1 rule are the
//! contract's own.
//!
//! What the pins prove without booting:
//!
//!   * `cmd_run` stages envp out of the SHELL_VAR statics in a
//!     bounded `NAME=value` buffer — marked slots only, in table
//!     order — and hands `&envp[..envc]` to `spawn_runv` — the wire
//!     burst runs argv first, envp second, table order;
//!   * the envp bounds are the contract's — `envc >=
//!     SPAWN_ENVP_MAX` or `n + 1 + v >= SPAWN_ARG_BYTES` refuses the
//!     run with `run: envp exceeds the contract bounds (8 entries, 32
//!     bytes each)` BEFORE `pm_open` binds the epoch (a refused env
//!     can never arm a half-staged door), mirroring the argv clip
//!     arm's shape verbatim;
//!   * the `=` lands at position `n` ≥ 1 unconditionally — only
//!     `nlens[i] > 0` slots stage, so the door's envp shape rule
//!     (`=` at position ≥1) holds by construction, never by luck;
//!   * `user/bye` is the end-to-end probe — it echoes `envc` and each
//!     `env(i)` line through the same `ddenv_args` block its argv[1]
//!     leg already reads, so `export K=V; run bye` prints
//!     `[BYE] envc=1` + `[BYE] env K=V` on the console and a bare
//!     `run bye` prints the honest `envc=0` no-env record;
//!   * the contract surface is byte-identical — SPAWN_ENVP_MAX=8,
//!     SPAWN_ARG_BYTES=32, the `spawn_runv` builder's envp `=` gate,
//!     and `DdenvArgs::env`'s envc-bounded reader all unchanged;
//!   * deliverables: MODS/ROWS admit `r_shell_envp` / `| shell-envp |`
//!     at sorted positions, lib.rs END decl, TRACK-U row at END,
//!     sidecar fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SHELL: &str = "shell/src/main.rs";
    const BYE: &str = "user/bye/src/main.rs";
    const SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const CONTRACT: &str = "shared/src/spawn_contract.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/shell-envp.cmd.txt";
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

    /// `run` hands the staged table to RUNV — the envp arg is the
    /// staged slice, not `&[]` — and the staging reads the
    /// SHELL_VAR arenas in slot order (`0..SHELL_VARS_MAX`, skipping
    /// `nlens[i] == 0` and — Re-aim (shell-envp-r1) — unmarked
    /// `!exported[i]` slots), packing `NAME=value` into the bounded
    /// buffer.
    #[test]
    fn run_stages_envp_from_shell_var_table() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run_mode");
        for tok in [
            "SHELL_VAR_NAMES",
            "SHELL_VAR_VALS",
            "SHELL_VAR_NLENS",
            "SHELL_VAR_VLENS",
            "SHELL_VAR_EXPORTED", // Re-aim (shell-envp-r1): the export mark arenas in
            "for i in 0..SHELL_VARS_MAX",
            "if nlens[i] == 0 {\n            continue;",
            "if !exported[i] {\n            continue;", // Re-aim (shell-envp-r1)
            "envbuf[envc][..n].copy_from_slice(&names[i][..n]);",
            "envbuf[envc][n] = b'=';",
            "envbuf[envc][n + 1..n + 1 + v].copy_from_slice(&vals[i][..v]);",
            "envp[i] = &envbuf[i][..envlens[i] as usize];",
            "program_launch::run(\n        &mut ProgramLaunchNative, ep, wire_name, tmp_name.is_some(), bare,\n        &argv[..argc], &envp[..envc], outer_end,",
        ] {
            assert!(body.contains(tok), "cmd_run missing `{tok}`");
        }
        // Table order is envp order: the slot index walks up and the
        // write index is envc — no sort, no reverse; Re-aim
        // (shell-envp-r1): the export filter skips unmarked slots.
        assert_in_order(
            body,
            &[
                "for i in 0..SHELL_VARS_MAX",
                "envbuf[envc][..n].copy_from_slice",
                "envlens[envc] = (n + 1 + v) as u8;",
                "envc += 1;",
            ],
        );
    }

    /// The envp bounds are the contract's own — the count cap and the
    /// 32-byte field cap refuse the run like argv's clip arm, and the
    /// refusal precedes `pm_open` so a refused env never arms the door.
    #[test]
    fn envp_bounds_refuse_before_door_open() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run_mode");
        assert!(body.contains("envc >= sc::SPAWN_ENVP_MAX"));
        assert!(body.contains("n + 1 + v >= sc::SPAWN_ARG_BYTES"));
        assert!(body.contains("run: envp exceeds the contract bounds (8 entries, 32 bytes each)"));
        assert_in_order(
            body,
            &[
                "if env_clipped {",
                "run: envp exceeds the contract bounds",
                "let Some(ep) = pm_open()",
                "program_launch::run(\n        &mut ProgramLaunchNative, ep, wire_name, tmp_name.is_some(), bare,\n        &argv[..argc], &envp[..envc], outer_end,",
            ],
        );
        // The wire buffers are exactly the contract's capacities.
        assert!(body.contains("[[0u8; sc::SPAWN_ARG_BYTES]; sc::SPAWN_ENVP_MAX]"));
        assert!(body.contains("[&[u8]; sc::SPAWN_ENVP_MAX]"));
    }

    /// Only `nlens[i] > 0` slots stage, so the `=` splice always lands
    /// at position `n` ≥ 1 — the door/libveridian `NAME=value` shape
    /// rule holds by construction; a val of zero bytes yields `NAME=`,
    /// still legal wire text.
    #[test]
    fn envp_entry_shape_holds_by_construction() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn cmd_run_mode");
        // The `=` lands at index n where n = nlens[i] ≥ 1 (empty slots
        // skip before staging).
        assert_in_order(
            body,
            &[
                "if nlens[i] == 0 {\n            continue;",
                "let n = nlens[i] as usize;",
                "envbuf[envc][n] = b'=';",
            ],
        );
        // The builder still enforces the same rule on the wire side —
        // envp entries require `=` at position ≥1.
        let lib = read_anchor(SYSCALLS);
        assert!(lib.contains("!entry.iter().position(|&b| b == b'=').is_some_and(|p| p >= 1)"));
        // The contract caps are untouched — envp transport already
        // existed; this lane adds no ABI surface.
        let sc = read_anchor(CONTRACT);
        assert!(sc.contains("pub const SPAWN_ENVP_MAX: usize = 8;"));
        assert!(sc.contains("pub const SPAWN_ARG_BYTES: usize = 32;"));
    }

    /// Re-aim (shell-envp-r1): the env table gained the POSIX
    /// export mark — `export` assigns AND arms propagation while
    /// `set` stays shell-local over the one store — and the wire
    /// alphabet is now GATED at bind time (`u19_val_wire`,
    /// 0x20..=0x7e) rather than resting on the console's
    /// printable-ASCII line discipline; `u19_name_shape` still
    /// gates names.
    #[test]
    fn table_semantics_and_wire_alphabet_unchanged() {
        let shell = read_anchor(SHELL);
        let export = fn_body(&shell, "fn cmd_export");
        assert!(export.contains("u19_assign(con, \"export\", n.as_bytes(), v.as_bytes())"));
        assert!(export.contains("u19_mark_exported")); // Re-aim (shell-envp-r1)
        let set = fn_body(&shell, "fn cmd_set");
        assert!(set.contains("u19_assign(con, \"set\", n.as_bytes(), v.as_bytes())"));
        assert!(!set.contains("u19_mark_exported")); // Re-aim (shell-envp-r1)
                                                     // One store, one mark arena — SHELL_VAR_* stays bounded at 16.
        assert!(shell.contains("const SHELL_VARS_MAX: usize = 16;"));
        assert!(shell.contains("SHELL_VAR_EXPORTED")); // Re-aim (shell-envp-r1)
                                                       // The wire alphabet literal now lives in u19_val_wire.
        let flat: String = shell.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(flat.contains("0x20..=0x7e"));
    }

    /// `user/bye` echoes the staged envp through the DDENV args block
    /// — `export K=V; run bye` prints `[BYE] envc=1` and
    /// `[BYE] env K=V`; the count and entries ride `args.env(i)`,
    /// the same corroborated block argv[1] already reads.
    #[test]
    fn bye_echoes_envp() {
        let bye = read_anchor(BYE);
        for needle in [
            "ddenv_args(rdi)",
            "args.arg(1)",
            "[BYE] envc=",
            "args.envc",
            "[BYE] env ",
            "args.env(i)",
            "[BYE] exit code=",
        ] {
            assert!(bye.contains(needle), "bye missing `{needle}`");
        }
        // The env echo lands after argv[1] resolves and before the
        // exit-code print — the marker order a scripted session greps.
        assert_in_order(
            &bye,
            &[
                "args.arg(1)",
                "[BYE] envc=",
                "args.env(i)",
                "[BYE] exit code=",
            ],
        );
        // The env reader stays count-bounded — env(i) is None past
        // envc, so the while-loop is provably finite.
        let dd = read_anchor("shared/src/ddenv.rs");
        assert!(dd.contains("pub fn env(&self, i: u32) -> Option<&str>"));
        assert!(dd.contains("if i >= self.envc"));
    }

    /// Deliverables per lane convention: MODS/ROWS sorted admits,
    /// lib.rs END decl, the TRACK-U row at END, the sidecar shape.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_shell_envp;"), "MODS missing");
        assert!(successor_admits("| shell-envp |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_shell_envp;" || crate::successor_admits(last_mod.trim()),
            "r_shell_envp must be the lib.rs END decl or a successor"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| shell-envp |"), "ledger row missing");
        // The lane row is the ledger's last `| ` row.
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no table rows in TRACK-U");
        assert!(
            last_row.starts_with("| shell-envp |") || crate::successor_admits(last_row.trim()),
            "shell-envp row must close the ledger (found: {last_row})"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(
            sc.contains("feat/shell-envp"),
            "sidecar missing branch name"
        );
    }
}

// Re-aim (u41): the same RUNV/argv/exported-env staging lives in
// cmd_run_mode; cmd_run forwards through the native policy wrapper.
