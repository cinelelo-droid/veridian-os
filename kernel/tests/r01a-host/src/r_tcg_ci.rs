//! Lane `feat/tcg-ci` (r_tcg_ci): CI wiring for the TCG boot-smoke gate.
//!
//! `tools/check-boot-smoke.sh` (feat/tcg-gate) was deliberately OPTIONAL —
//! TCG runtime cost + QEMU availability made CI wiring an orchestrator
//! decision, pinned so by r_tcg_gate::script_is_standalone_optional_gate.
//! This lane is that decision: `.github/workflows/tcg-smoke.yml` runs the
//! gate on every push and every pull_request. The job lives in its own
//! workflow (not host.yml) so the every-push trigger does not widen the
//! host suite's `hoplite/**` scope; the script is untouched (its marker
//! lists are pinned verbatim by r_tcg_gate*), and the "not wired into
//! check-abi-freeze" invariant still holds — the freeze guard script
//! never calls it.
//!
//! These pins assert the wiring itself cannot silently drop: the job
//! exists and invokes the script, QEMU + OVMF + objcopy are installed
//! (the script's HARNESS-FAIL preflight needs all three), the toolchain
//! step adds x86_64-unknown-uefi (the bootloader target — missing it is
//! a harness fail, not a boot fail), a job-level timeout-minutes bounds
//! the whole run, and a failure-or-cancelled actions/upload-artifact
//! step ships the serial evidence dir /* Re-aim (tcg-ci-r1): m-TC1-2 —
//! the upload now also fires on a cancelled conclusion */. Nothing
//! here asserts a *result* — CI green is the evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const WORKFLOW: &str = ".github/workflows/tcg-smoke.yml";
    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const DOC: &str = "docs/tracku/TCG-CI.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/tcg-ci.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const ABI_GATE: &str = "tools/check-abi-freeze.sh";
    const HOST_YML: &str = ".github/workflows/host.yml";

    /// The workflow exists, gates every push + pull_request, and invokes
    /// the script — with the three toolchain/runtime deps the script's
    /// own preflight dies on (qemu-system-x86_64, the OVMF pflash pair,
    /// an objcopy), the uefi target the bootloader build needs, a
    /// job-level bound, and failure-or-cancelled evidence upload.
    /// /* Re-aim (tcg-ci-r1): failure()|cancelled(), run dir moved to
    ///    runner.temp — the upload glob moved with it (m-TC1-1/2). */
    #[test]
    fn workflow_wires_the_gate() {
        assert!(
            anchor_path(WORKFLOW).is_file(),
            ".github/workflows/tcg-smoke.yml missing"
        );
        let wf = read_anchor(WORKFLOW);
        for needle in [
            "tcg-boot-smoke:",
            "runs-on: ubuntu-latest",
            "tools/check-boot-smoke.sh --timeout",
            "branches: ['**']",
            "pull_request:",
            "qemu-system-x86",
            "ovmf",
            "binutils",
            "x86_64-unknown-uefi",
            "x86_64-unknown-none",
            "timeout-minutes:",
            "if: failure()",
            "actions/upload-artifact@",
            /* Re-aim (tcg-ci-r1): m-TC1-1 relocated run dirs to
               runner.temp — glob re-derived to the repaired truth. */
            "runs/boot-smoke-*/",
            "contents: read",
        ] {
            assert!(wf.contains(needle), "tcg-smoke.yml missing {needle:?}");
        }
        // Pinned-by-SHA posture like host.yml: every `uses:` carries a
        // 40-hex commit pin, not a floating tag.
        for line in wf.lines().filter(|l| l.contains("uses:")) {
            let uses = line.split("uses:").nth(1).unwrap().trim();
            let ref_part = uses.split('@').nth(1).unwrap_or("");
            let ref_part = ref_part.split_whitespace().next().unwrap_or("");
            assert!(
                ref_part.len() == 40 && ref_part.chars().all(|c| c.is_ascii_hexdigit()),
                "action not pinned by full commit SHA: {line:?}"
            );
        }
    }

    /// The wiring decision points at the dedicated workflow — host.yml
    /// keeps its `hoplite/**` push scope and the abi-freeze guard script
    /// never invokes the gate (the r_tcg_gate* invariant, re-pinned so a
    /// future "simplify into check-abi-freeze" edit fails here too).
    #[test]
    fn wiring_boundaries_hold() {
        let abi = read_anchor(ABI_GATE);
        assert!(
            !abi.contains("check-boot-smoke"),
            "tcg gate wired into check-abi-freeze — the workflow job is the only CI caller"
        );
        let host = read_anchor(HOST_YML);
        assert!(
            !host.contains("check-boot-smoke"),
            "tcg job belongs in tcg-smoke.yml — host.yml keeps the hoplite/** push scope"
        );
        // The script itself is the same gate the tcg-gate lane pinned —
        // this lane must not have edited it (marker lists are
        // verbatim-pinned elsewhere; the cheap sanity is the standalone
        // contract lines).
        let script = read_anchor(SCRIPT);
        for needle in ["-accel tcg", "EXIT_BOOT_FAIL=2", "EXIT_HARNESS_FAIL=3"] {
            assert!(script.contains(needle), "script lost {needle:?}");
        }
        let meta = std::fs::metadata(anchor_path(SCRIPT)).expect("script must exist");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert!(
                meta.permissions().mode() & 0o111 != 0,
                "check-boot-smoke.sh must be executable for the workflow to invoke it"
            );
        }
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_tcg_ci;"), "MODS missing");
        assert!(successor_admits("| tcg-ci |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_tcg_ci;"
                || crate::successor_admits(last_mod.trim()),
            "r_tcg_ci must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| tcg-ci |"), "ledger row missing");
        let doc = read_anchor(DOC);
        for needle in ["TCG", "decision", "tcg-smoke.yml", "check-boot-smoke.sh"] {
            assert!(doc.contains(needle), "TCG-CI.md missing {needle:?}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }
}
