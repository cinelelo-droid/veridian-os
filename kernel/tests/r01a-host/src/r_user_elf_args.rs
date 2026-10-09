//! Lane `feat/user-elf-args` (r_user_elf_args): the first Track-U
//! consumer of the RUNV argv/envp transport. The wire carried
//! argv/envp since spawn-runv (SPAWN_OP_RUNV/ARG), the shell's `run`
//! stages them (envp from the export-marked SHELL_VAR slots since
//! shell-envp-r1), and pm's loader stamps the staged `DdenvArgs` into
//! the spawned domain's DDENV page — but no user program read them
//! back. `user/echo` does: it corroborates the claims-free spawn env,
//! reads the pack-delivered args block through `ddenv_args`, prints
//! `argv[0]=… argc=…` plus every argv/envp entry via SYS_PRINT, and
//! exits `argc` — the `run bye 7` exit-readback convention, so the
//! child's argv consumption is wire-observable (`wait pid=N exited
//! code=3` for `run echo a b`) even on the claimed-COM1 profile where
//! `[ECHO]` lines land in the kernel's held ring.
//!
//! What the pins prove without booting:
//!
//!   * `user/echo` is a real spawned program — `domain_entry!()`,
//!     the DDENV_MAP_VADDR rdi/arg0 arm, `corroborate_ddenv_zero`,
//!     a `#[panic_handler]`, and a clean `exit(argc)`;
//!   * the pack-read code path is actually in the template —
//!     `ddenv_args(rdi)` on the entry-RDI page, `args.arg(i)`/
//!     `args.env(i)` iteration bounded by `args.argc`/`args.envc`,
//!     and the `argv[0]=`/`argc=`/`envc=` markers;
//!   * the trampoline entry-ABI contract holds — `_start` captures
//!     `rdi` into `ENTRY_RDI` as its FIRST instruction and `call`s
//!     `rust_entry` (corr/userland-rt-r1's call-not-jmp: `rust_entry`
//!     sees the ≡8 SysV callee convention), and `ddenv_args` reads
//!     the captured page through the v3 magic/version gates;
//!   * the spawn path is wired end-to-end — the manifest declares
//!     `run = "echo"` → `user-echo.elf`, the workspace lists
//!     `user/echo`, and pm's loader stamps `env.args = *a` for the
//!     RUNV commit echo consumes;
//!   * lane bookkeeping — MODS/ROWS sorted admits, the lib.rs END
//!     decl, the TRACK-U END row, the sidecar shape, the doc.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const ECHO: &str = "user/echo/src/main.rs";
    const ECHO_TOML: &str = "user/echo/Cargo.toml";
    const MANIFEST: &str = "manifest/userland.toml";
    const WORKSPACE: &str = "Cargo.toml";
    const URT: &str = "userland_rt/src/lib.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const SPAWN_CONTRACT: &str = "shared/src/spawn_contract.rs";
    const SHELL: &str = "shell/src/main.rs";
    const RUNNER: &str = "tools/check-boot-smoke.sh";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/user-elf-args.cmd.txt";
    const DOC: &str = "docs/tracku/USER-ELF-ARGS.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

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

    /// The pack-read code path is in the template: the entry-RDI page
    /// corroborates claims-free, `ddenv_args` opens the args block off
    /// it, and every argv/envp entry prints through SYS_PRINT before
    /// the `exit(argc)` readback.
    #[test]
    fn echo_reads_pack_delivered_args() {
        let src = read_anchor(ECHO);
        assert_in_order(
            &src,
            &[
                "entry_rdi()",
                "DDENV_MAP_VADDR",
                "corroborate_ddenv_zero(rdi)",
                "ddenv_args(rdi)",
                "\"[ECHO] argv[0]=\"",
                "args.arg(0)",
                "args.argc",
                "args.arg(i)",
                "\"[ECHO] envc=\"",
                "args.env(i)",
                "exit(code)",
            ],
        );
        // The exit readback is argc itself, bounded by the wire's own
        // argv cap — `run echo a b` reports `exited code=3`.
        let f = flat(&src);
        assert!(
            f.contains("args.argc.min(SPAWN_ARGV_MAXasu32)asi32"),
            "echo's exit code must be the bounded argc readback"
        );
    }

    /// echo is a correct spawned program: the rt trampoline, the
    /// no_std/no_main surface, the panic park, and the not-a-domain
    /// fail-visible arm — the same template discipline hello/bye pin.
    #[test]
    fn echo_is_a_spawned_program() {
        let src = read_anchor(ECHO);
        let f = flat(&src);
        for token in [
            "#![no_std]",
            "#![no_main]",
            "domain_entry!()",
            "panic_handler",
            "ECHO_RDI_MISMATCH",
            "FAILreason=not-a-domain-spawn",
            "FAILreason=ddenv-not-claims-free",
            "FAILreason=no-args-block",
        ] {
            assert!(
                f.contains(token),
                "echo: missing spawned-program surface {token}"
            );
        }
        // Consumption rides the captured page — never a re-read
        // register or a second channel.
        assert!(
            f.contains("ddenv_args(rdi)") && f.contains("entry_rdi()"),
            "echo must read args off the entry-RDI DDENV page"
        );
    }

    /// The trampoline entry-ABI contract (corr/userland-rt-r1):
    /// `ENTRY_RDI` capture as `_start`'s first instruction, then a
    /// `call` — never a `jmp` — into `rust_entry`. echo's whole read
    /// depends on the captured `rdi` naming the DDENV page.
    #[test]
    fn trampoline_entry_abi_honored() {
        let urt = read_anchor(URT);
        let f = flat(&urt);
        assert_in_order(
            &f,
            &[
                "\".weak_start\"",
                "\"_start:\"",
                "\"movqwordptr[rip+{slot}],rdi\"",
                "\"call{entry}\"",
            ],
        );
        assert!(
            !f.contains("\"jmp{entry}\""),
            "trampoline regressed to jmp — the ≡8 SysV convention is gone"
        );
        // ddenv_args gates on BOTH the page header and the args block's
        // own magic/version before handing out `&DdenvArgs`.
        assert_in_order(
            &f,
            &[
                "ddenv.magic==DDENV_MAGIC",
                "ddenv.version==DDENV_VERSION",
                "ddenv.args.magic==DDENV_ARGS_MAGIC",
                "ddenv.args.version==DDENV_ARGS_VERSION",
            ],
        );
    }

    /// The delivery half: the spawn contract's RUNV/ARG ops and the
    /// argv/envp bounds echo relies on, pm's loader stamping the staged
    /// `DdenvArgs` into the DDENV page, and the shell's `run` staging
    /// argv[0]=name + tokens through `spawn_runv`.
    #[test]
    fn pack_delivery_end_to_end() {
        let sc = flat(&read_anchor(SPAWN_CONTRACT));
        for token in [
            "SPAWN_OP_RUNV:u64=0x7B",
            "SPAWN_OP_ARG:u64=0x7C",
            "SPAWN_ARGV_MAX:usize=8",
            "SPAWN_ENVP_MAX:usize=8",
        ] {
            assert!(sc.contains(token), "spawn_contract missing {token}");
        }
        let loader = flat(&read_anchor(PM_LOADER));
        assert!(
            loader.contains("env.args=*a;"),
            "pm loader no longer stamps the RUNV args block"
        );
        let shell = flat(&read_anchor(SHELL));
        assert_in_order(
            &shell,
            &[
                "argv[0]=name.as_bytes()",
                "spawn_runv(ep,name,&argv[..argc],&envp[..envc])",
            ],
        );
    }

    /// Wiring: the manifest declares `echo` as a program whose `run`
    /// operand resolves `user-echo.elf` (M-U-1a), the workspace lists
    /// the crate, and the crate carries the spawned-program dep stack.
    #[test]
    fn echo_is_manifested_and_workspaced() {
        let manifest = flat(&read_anchor(MANIFEST));
        for token in [
            "name=\"echo\"",
            "kind=\"program\"",
            "elf=\"user-echo.elf\"",
            "package=\"echo\"",
            "run=\"echo\"",
        ] {
            assert!(manifest.contains(token), "manifest missing {token}");
        }
        let ws = flat(&read_anchor(WORKSPACE));
        assert!(
            ws.contains("\"user/echo\""),
            "workspace Cargo.toml does not list user/echo"
        );
        let toml = flat(&read_anchor(ECHO_TOML));
        assert!(
            toml.contains("name=\"echo\""),
            "echo: package name must be \"echo\" (staged as user-echo.elf)"
        );
        for dep in ["userland_rt", "veridian-shared", "libveridian"] {
            assert!(toml.contains(dep), "echo: missing dependency {dep}");
        }
    }

    /// The manifest-driven TCG gate stages echo and verifies the
    /// claimed-COM1 readback after the shell's command stream.
    #[test]
    fn tcg_runner_scripts_the_echo_leg() {
        let r = flat(&read_anchor(RUNNER));
        // Re-aim (w25-smoke-manifest): the actual smoke gate now gets
        // its staging roster through the selected shared preflight.
        for token in [
            "manifest_roster_read\"$project_root\"\"$invocation_dir\"\"$manifest_path\"",
            "printf'exportECHO_V=lit\\n'",
            "printf'runechoab\\n'",
            "printf'runecho\\n'",
            "python3tools/verify-echo-readback.py",
            "verdict=\"echo-readback-complete\"",
        ] {
            assert!(r.contains(token), "runner missing {token}");
        }
        let manifest = read_anchor("manifest/userland.toml");
        assert!(manifest.contains("elf = \"user-echo.elf\""));
    }

    /// Post-lane census truth — the new template's LoC rides the
    /// central table (ADD-key convention; no `||`-disjuncts).
    #[test]
    fn census_cells_at_post_fix_truth() {
        let echo = read_anchor(ECHO);
        assert_eq!(
            echo.lines().count(),
            149,
            /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */
            "user/echo LoC drifted"
        ); // Re-aim (corr-user-elf-args-r1): -> 117. (absorbed: 112)
        assert_eq!(
            crate::expected_count("user/echo/src/main.rs"),
            149 /* Re-aim (echo-envp-argc0): +32 — `--envp` scan + argc0 code-9 arms */ // Re-aim (corr-user-elf-args-r1): -> 117. (absorbed: 112)
        ); /* user-elf-args: new central-table key */
    }

    /// The lane doc exists with the contract, the observability note,
    /// and the gate list.
    #[test]
    fn doc_present() {
        let d = read_anchor(DOC);
        for needle in [
            "user-elf-args",
            "argv[0]",
            "RUNV",
            "ddenv_args",
            "held ring",
            "Re-aim (user-elf-args)",
        ] {
            assert!(d.contains(needle), "doc missing `{needle}`");
        }
    }

    /// Deliverables per lane convention: MODS/ROWS sorted admits,
    /// lib.rs END decl, the TRACK-U row at END, the sidecar shape.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_user_elf_args;"), "MODS missing");
        assert!(successor_admits("| user-elf-args |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_user_elf_args;"
                || crate::successor_admits(last_mod.trim()),
            "r_user_elf_args must be the lib.rs END decl or a successor"
        );
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no table rows in TRACK-U");
        assert!(
            last_row.starts_with("| user-elf-args |") || crate::successor_admits(last_row.trim()),
            "user-elf-args row must close the ledger or a successor (found: {last_row})"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(
            sc.contains("feat/user-elf-args"),
            "sidecar missing branch name"
        );
    }
}
