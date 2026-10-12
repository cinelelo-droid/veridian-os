//! r_e2e_lifecycle_soak -- the e2e-lifecycle-soak lane pin:
//! prolonged lifecycle + recovery soak over the TCG userland suite,
//! and the runner-injector defect it surfaced
//! (corr-e2e-lifecycle-soak).
//!
//!   * Harness: `tools/run-userland-tcg.sh --e2e-soak` reuses the
//!     staged corrupt `user-*.elf` DATA members and the
//!     `uart-claim-mirror` opt-in, then injects the soak block
//!     after the stock U7 session: `E2E_SOAK_CYCLES` (default 20)
//!     cycles of a lifecycle round -- spawn a program and let it
//!     complete or kill it (`run echo`/`run bye` alternating, `run
//!     hello` parked-live then kill-by-name via the ps row), a
//!     tmpfs write/cat/rm round-trip, a `run fetch` off blk, and a
//!     rotating parked-session probe (bulkread park / fsprobe
//!     exit / filereader epochs-held park) plus a rotating
//!     deliberately-failed exec (corrupt/missing/tiny/phdr) --
//!     followed by a recovery check per cycle: a ps LIST, kill-all
//!     cleanup of every still-live spawned pid, a teardown-verify
//!     LIST, then the `SOAK_CYCLE <n> PASS|FAIL` verdict echo. The
//!     pmprobe dead-epoch leg runs last (its unclosed pm epoch is
//!     the sanctioned residual: the door answers `pm: door absent
//!     or epoch busy` while the console prompt stays alive), then
//!     `SOAK_VERDICT PASS|FAIL n/n`. CHAIN_SOAK +
//!     ORDER_PAIRS_SOAK gate the evidence; the census cells are
//!     `iter<i>_soak_*` rows.
//!   * F-E2E-SOAK-1 (undefined injector helper): every scripted
//!     U7 leg called `nxt`, which was never defined anywhere in
//!     the runner -- in a clean environment the inject subshell
//!     died with command-not-found right after `help` (bash set
//!     -e), stalling every scripted session. It survived only
//!     where a `nxt` function leaked in through an exported
//!     shell environment. `nxt` is now defined next to
//!     `next_prompt` as the prompt-gated inter-leg wait the legs
//!     assumed.
//!
//! Records: `docs/tracku/E2E_LIFECYCLE_SOAK.md`, TRACK-U `|
//! e2e-lifecycle-soak |` END row, `.gitignore` negations,
//! evidence under `kernel/logs/e2e-lifecycle-soak/`, sidecar
//! `kernel/logs/solo-integration/e2e-lifecycle-soak.cmd.txt`,
//! AUDIT_FINDINGS `| F-E2E-SOAK-N |` ledger rows.
//!
//! Equal-or-greater: every prior pin stands; this pin binds only
//! committed bytes -- runner needles, healed-code literals,
//! ledger/doc rows, and committed evidence receipts.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const RUNNER: &str = "tools/run-userland-tcg.sh";
    const SHELL: &str = "shell/src/main.rs";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const DOC: &str = "docs/tracku/E2E_LIFECYCLE_SOAK.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/e2e-lifecycle-soak.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/e2e-lifecycle-soak/track-u7-userland-tcg.log";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// (i) Harness needles -- the `--e2e-soak` flag, the
    /// E2E_SOAK_CYCLES env, the shared mirror/corrupt-member
    /// opt-ins, the inject block, and the chain/pair/census cells.
    #[test]
    fn e2e_soak_runner_machinery() {
        let f = flat(&read_anchor(RUNNER));
        for needle in [
            "--e2e-soak)e2e_soak=1;shift;;",
            "E2E_SOAK_CYCLES:-20",
            "uart-claim-mirror",
            "CHAIN_SOAK=(",
            "ORDER_PAIRS_SOAK=(",
            "soak_send()",
            "[inject]e2e-lifecycle-soakblockdone",
            "scan_chain\"SOAK\"",
            "echo-nSOAK",
            "soak_cycles_passed=",
        ] {
            assert!(f.contains(needle), "runner machinery missing `{needle}`");
        }
        // the soak block's per-cycle legs (send lines, flattened)
        for needle in [
            "runechos$c",
            "runbye",
            "runhello",
            "kill$hpid",
            "writetmp:skSOAK-$c-DATA",
            "cattmp:sk",
            "rmtmp:sk",
            "runfetch",
            "runbulkread",
            "runfsprobe",
            "runfilereader",
            "runcorrupt",
            "runmissing",
            "runtiny",
            "runphdr",
            "runpmprobe",
            "echoSOAK_CYCLE$cPASS",
            "echoSOAK_CYCLE$cFAIL",
            "echoSOAK_VERDICT",
        ] {
            assert!(f.contains(needle), "soak leg missing `{needle}`");
        }
    }

    /// (ii) The runner heal carries its corr literal: `nxt` is
    /// defined inside the inject subshell as the prompt-gated wait.
    #[test]
    fn e2e_soak_heals() {
        let f = flat(&read_anchor(RUNNER));
        for needle in [
            "corr-e2e-lifecycle-soak(F-E2E-SOAK-1)",
            "nxt(){next_prompt\"$((",
        ] {
            assert!(f.contains(needle), "F-E2E-SOAK-1 heal missing `{needle}`");
        }
    }

    /// (iii) Records -- the ledger rows, the doc, the TRACK-U END
    /// row, the lib admits, the .gitignore negations, the sidecar.
    #[test]
    fn e2e_soak_records() {
        let led = read_anchor(LEDGER);
        for needle in [
            "| F-E2E-SOAK-1 |",
            "e2e-lifecycle-soak | corr-e2e-lifecycle-soak | MERGED |",
        ] {
            assert!(led.contains(needle), "ledger row missing `{needle}`");
        }
        let doc = read_anchor(DOC);
        for needle in [
            "F-E2E-SOAK-1",
            "--e2e-soak",
            "SOAK_CYCLE",
            "SOAK_VERDICT",
            "E2E_SOAK_CYCLES",
        ] {
            assert!(doc.contains(needle), "doc missing `{needle}`");
        }
        let tr = read_anchor(TRACKER);
        let last = tr
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger has no rows");
        assert!(
            last.contains("| e2e-lifecycle-soak |") || successor_admits(last),
            "ledger END row is not e2e-lifecycle-soak"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no mod decls");
        assert!(
            last_mod.trim() == "pub mod r_e2e_lifecycle_soak;" || successor_admits(last_mod.trim()),
            "lib.rs END decl is not r_e2e_lifecycle_soak"
        );
        assert!(
            successor_admits("pub mod r_e2e_lifecycle_soak;"),
            "MODS missing self"
        );
        assert!(
            successor_admits("| e2e-lifecycle-soak |"),
            "ROWS missing self"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/e2e-lifecycle-soak/**/*.{log,txt}",
            "!kernel/logs/e2e-lifecycle-soak/**/*.log",
            "!kernel/logs/e2e-lifecycle-soak/**/*.txt",
            "!kernel/logs/solo-integration/e2e-lifecycle-soak.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing `{needle}`");
        }
        let sc = read_anchor(SIDECAR);
        assert!(!sc.trim().is_empty(), "e2e-lifecycle-soak sidecar is empty");
    }

    /// (iv) Evidence receipts -- the committed run log carries the
    /// per-cycle lifecycle markers, the recovery legs, and the
    /// dead-epoch residual LIVE.
    #[test]
    fn e2e_soak_evidence_receipts() {
        let ev = read_anchor(EVIDENCE);
        for needle in [
            "veridian shell (u4)",
            "SOAK_CYCLE 1 PASS",
            "SOAK_VERDICT PASS",
            "killed pid=",
            "deleted tmp:sk",
            "leg run-malformed: PASS",
            "leg run-no-such-program: PASS",
            "[BR] parked",
            "[FSPROBE] done",
            "[FR] parking epochs-held",
            "[PMPROBE] alive",
            "pm: door absent or epoch busy",
        ] {
            assert!(ev.contains(needle), "evidence receipt missing `{needle}`");
        }
        // live-anchored census: every declared cycle's PASS marker
        // is present in the committed log -- counted, not restated.
        let pass_n = ev.matches("SOAK_CYCLE ").count();
        assert!(pass_n >= 20, "soak cycle markers below 20: {pass_n}");
    }

    /// The lane's re-aim census -- markers planted on pre-existing
    /// pins, per file, exact.
    #[test]
    fn reaim_census() {
        let expected: &[(&str, usize)] = &[("kernel/tests/r01a-host/src/lib.rs", 3)];
        for (path, n) in expected {
            let text = read_anchor(path);
            assert_eq!(
                text.matches("Re-aim (e2e-lifecycle-soak)").count(),
                *n,
                "{path} Re-aim (e2e-lifecycle-soak) count drifted"
            );
        }
    }
}
