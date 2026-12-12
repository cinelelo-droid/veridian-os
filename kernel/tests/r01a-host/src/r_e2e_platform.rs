//! `r_e2e_platform` -- lane `devin/e2e-platform` (e2e-platform):
//! functional-development pass on the boot->usable-session path --
//! the QUICKSTART scripted serial run blind-folded at the COM1 claim
//! gate and the post-claim boot starved/livelocked under TCG. The
//! lane lands:
//!   * shell line discipline -- `con_read_line` arms `^C` (line cancel,
//!     `usize::MAX`), `^U` (kill-to-start), `^L` (prompt redraw),
//!     ESC/CSI/SS3 tail swallow, CR/LF pair-tail suppression via
//!     `LAST_TERM`;
//!   * console `rx_echo` policy -- CR echoes CR+LF, LF echoes CRLF or
//!     swallows the pair tail, CSI/SS3 tails suppressed, other bytes
//!     verbatim;
//!   * evidence-client epoch starvation heal -- `READ_POLL_BOUND`
//!     `1 << 22` -> `1 << 15` (the poll holds the door epoch);
//!   * post-claim liveness milestones on the door WRITE leg
//!     (`U3H`/`U3P`/`U3C`);
//!   * init typed spawn verdict `[init] domain '<elf>' spawn refused`
//!     + elf name in Validation FAIL;
//!   * runner hardening -- `--interactive` mode +
//!     `tools/serial-attach.py`, U3WIRE feed gate + prompt gates,
//!     claim-aware `scan_chain`/`scan_order_pair` (held markers
//!     corroborated via CHAIN_VIZ), deterministic initramfs tar,
//!     sidecar image sha256 lines, pre-boot RX drain.
//! `| e2e-platform |` is the `## U-ledger` END row and
//! `kernel/logs/solo-integration/e2e-platform.cmd.txt` holds the
//! verbatim gate tails. Evidence under `kernel/logs/e2e-platform/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SHELL: &str = "shell/src/main.rs";
    const CONSOLE: &str = "console/src/main.rs";
    const INIT: &str = "init/src/main.rs";
    const RUNNER: &str = "tools/run-userland-tcg.sh";
    const ATTACH: &str = "tools/serial-attach.py";
    const DOC: &str = "docs/tracku/E2E_PLATFORM.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/e2e-platform.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";

    /// Shell line-discipline heals -- every new arm literal is LIVE.
    #[test]
    fn shell_line_discipline_literals() {
        let src = read_anchor(SHELL);
        // Re-aim (L1 1.2): the arm literals moved to crates/line-edit
        // (editor.rs / esc.rs); the shell keeps LAST_TERM + the verdicts.
        for needle in ["LAST_TERM", "usize::MAX", "line_edit::LineEditor::new(PROMPT,"] {
            assert!(src.contains(needle), "shell missing `{needle}`");
        }
        let ed = read_anchor("crates/line-edit/src/editor.rs");
        for needle in [
            "\"^C\\r\\n\"",
            "\\x08 \\x08",
            "\\x1b[2J\\x1b[H",
            "0x03 =>",
            "0x15 =>",
            "0x0c =>",
        ] {
            assert!(ed.contains(needle), "line-edit editor missing `{needle}`");
        }
        let esc = read_anchor("crates/line-edit/src/esc.rs");
        for needle in ["0x1b", "b'['", "b'O'"] {
            assert!(esc.contains(needle), "line-edit esc parser missing `{needle}`");
        }
    }

    /// Console echo policy + epoch starvation heal + milestone writes.
    #[test]
    fn console_echo_and_epoch_literals() {
        let src = read_anchor(CONSOLE);
        for needle in [
            "fn rx_echo(byte: u8)",
            // Re-aim (L1 1.2): ECHO_TERM/ECHO_ESC -> line_edit::EchoState
            "static mut ECHO: line_edit::EchoState",
            "rx_echo(byte)",
            "const READ_POLL_BOUND: u32 = 1 << 15;",
            "fn door_write(door: u64",
            "\"U3H\"",
            "\"U3P\"",
            "\"U3C\"",
        ] {
            assert!(src.contains(needle), "console missing `{needle}`");
        }
        assert!(
            !src.contains("1 << 22"),
            "console regressed the 4M poll bound"
        );
    }

    /// Init typed spawn verdict + elf name on validation FAIL.
    #[test]
    fn init_typed_verdicts() {
        let src = read_anchor(INIT);
        for needle in [
            "spawn refused (see [loader] reason)",
            "print(spec.elf_name);",
            "invalid driver-domain ELF '",
        ] {
            assert!(src.contains(needle), "init missing `{needle}`");
        }
    }

    /// Runner: interactive mode, feed/prompt gates, claim-aware scan,
    /// deterministic tar, image shas, RX drain -- literals LIVE.
    #[test]
    fn runner_heals() {
        let src = read_anchor(RUNNER);
        for needle in [
            "--interactive",
            "interactive=0",
            "serial-attach.py",
            "U3WIRE",
            "veridian> ",
            "processes (pm door LIST):",
            "--sort=name",
            "--mtime=",
            "image_d1_sha256",
            "held_but_corroborated",
            "CHAIN_VIZ",
            "spawn refused",
            "_interactive=attached",
        ] {
            assert!(src.contains(needle), "runner missing `{needle}`");
        }
    }

    /// The serial-attach helper exists with its interactive semantics.
    #[test]
    fn serial_attach_tool() {
        let src = read_anchor(ATTACH);
        for needle in [
            "O_NONBLOCK",
            "--feed-on",
            "--log",
            "--timeout",
            "termios",
            "select",
        ] {
            assert!(src.contains(needle), "serial-attach missing `{needle}`");
        }
    }

    /// Scenario receipts -- the lane's evidence files exist with the
    /// stall/livelock signatures they were minted to carry.
    #[test]
    fn scenario_receipts() {
        let stall = read_anchor("kernel/logs/e2e-platform/post-claim-stall.log");
        for needle in ["[uart] claimed by", "U3WIRE"] {
            assert!(stall.contains(needle), "stall log missing `{needle}`");
        }
        let livelock = read_anchor("kernel/logs/e2e-platform/manual-boot-livelock.log");
        for needle in [
            "IPC_TIMEOUT_LAPSED",
            "not waiting for server",
            "[VFS] FAIL reason=mount",
        ] {
            assert!(
                livelock.contains(needle),
                "livelock log missing `{needle}`"
            );
        }
    }

    /// Findings ledger -- every lane row minted.
    #[test]
    fn findings_rows() {
        let src = read_anchor(FINDINGS);
        for needle in [
            "### e2e-platform findings",
            "F-E2E-PLT-1",
            "F-E2E-PLT-2",
            "F-E2E-PLT-3",
            "F-E2E-PLT-4",
            "F-E2E-PLT-5",
            "F-E2E-PLT-6",
            "| corr-e2e-platform | MERGED |",
            "| fix lane pending | OPEN |",
        ] {
            assert!(src.contains(needle), "findings missing `{needle}`");
        }
    }

    /// Doc, sidecar, ledger END row, lib admits, gitignore negations.
    #[test]
    fn bookkeeping_and_ledger() {
        let doc = read_anchor(DOC);
        for needle in [
            "e2e-platform",
            "READ_POLL_BOUND",
            "rx_echo",
            "con_read_line",
            "F-E2E-PLT-6",
            "IPC_TIMEOUT_LAPSED",
            "serial-attach",
        ] {
            assert!(doc.contains(needle), "E2E_PLATFORM.md missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        assert!(!sidecar.trim().is_empty(), "sidecar empty");
        let tracker = read_anchor(TRACKER);
        let last = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger has no rows");
        assert!(
            last.contains("| e2e-platform |") || successor_admits(last),
            "ledger END row is not e2e-platform"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no mod decls");
        assert!(
            last_mod.trim() == "pub mod r_e2e_platform;" || successor_admits(last_mod.trim()),
            "lib.rs END decl is not r_e2e_platform"
        );
        assert!(
            successor_admits("pub mod r_e2e_platform;"),
            "MODS missing self"
        );
        assert!(successor_admits("| e2e-platform |"), "ROWS missing self");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/e2e-platform/**/*.{log,txt}",
            "!kernel/logs/e2e-platform/**/*.log",
            "!kernel/logs/e2e-platform/**/*.txt",
            "!kernel/logs/solo-integration/e2e-platform.cmd.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing `{needle}`");
        }
    }

    /// The lane's re-aim census -- markers planted on pre-existing pins,
    /// per file, exact.
    #[test]
    fn reaim_census() {
        let expected: &[(&str, usize)] = &[
            ("kernel/tests/r01a-host/src/lib.rs", 3),
        ];
        for (path, n) in expected {
            let text = read_anchor(path);
            assert_eq!(
                text.matches("Re-aim (e2e-platform)").count(),
                *n,
                "{path} Re-aim (e2e-platform) count drifted"
            );
        }
    }

    /// The repo root exists (sanity).
    #[test]
    fn repo_root_alive() {
        assert!(repo_root().exists());
    }
}
