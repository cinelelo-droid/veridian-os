//! Lane `rev/tcg-ci-r1` (r_rev_tcg_ci_r1): hostile re-review of the
//! merged `corr/tcg-ci-r1` corrective (lane commit `ed88b4de`, merge
//! `a3311b65` on `hoplite/parion-f1e092d0`) against
//! `.github/workflows/tcg-smoke.yml`. The corrective closed
//! `docs/audits/REV-TCG-CI-1.md`'s 2m+3n:
//!
//!   m-TC1-1  RUN_ROOT exported on the smoke step
//!            (`${{ runner.temp }}/runs`) + upload glob repointed —
//!            run dirs out of the cached `target/` tree.
//!   m-TC1-2  upload `if: failure() || cancelled()` — the
//!            timeout/cancel hang path ships serial evidence.
//!   n-TC1-1  `concurrency:` group `tcg-smoke-${{ github.ref }}` +
//!            `cancel-in-progress: true`.
//!   n-TC1-2  `workflow_dispatch:` trigger.
//!   n-TC1-3  toolchain comment re-justified on the uefi target.
//!
//! Re-review verdict `docs/audits/REV-TCG-CI-R1.md`: SOUND —
//! 0c/0M/0m/3n + carried external Actions-billing blocker.
//! Mechanism verification: the script binds `run_root` exactly once
//! from `RUN_ROOT` and derives every evidence path from `boot_dir`
//! (only `cargo_target` still roots at `target/` — build output, the
//! cache's purpose); the upload glob is prefix-exact against the env
//! value; `failure() || cancelled()` cannot fire on a green run and a
//! prior-step failure finds an empty glob (`if-no-files-found: warn`);
//! the concurrency group keys on `github.ref` so the `refs/pull/N/merge`
//! leg can never cancel a push or trunk leg; the re-derived pins are
//! non-vacuous (every asserted needle absent on the pre-fix blob
//! `c3282cbe`, old shapes present). Nits filed: n-TC1R1-1 (r_tcg_ci's
//! re-aimed needle is a substring of the pre-fix `target/runs/...`
//! glob — discrimination now carried by the corrective/review pins),
//! n-TC1R1-2 (supersede-cancels ship truncated evidence), n-TC1R1-3
//! (per-ref cancel-in-progress can starve the trunk gate during merge
//! bursts). Zero production bytes — pins + report + ledger + sidecar.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const WORKFLOW: &str = ".github/workflows/tcg-smoke.yml";
    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const REVIEW_PINS: &str = "kernel/tests/r01a-host/src/r_rev_tcg_ci_1.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_tcg_ci_r1.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-tcg-ci-r1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const AUDIT: &str = "docs/audits/REV-TCG-CI-R1.md";

    /// Slice of the workflow for a single `- name:`-headed step.
    fn step_block<'a>(wf: &'a str, name: &str) -> &'a str {
        let start = wf
            .find(name)
            .unwrap_or_else(|| panic!("step {name:?} missing"));
        let rest = &wf[start..];
        let end = rest[1..]
            .find("\n      - name:")
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// m-TC1-1 mechanism (a): the RUN_ROOT env value actually reaches the
    /// script's run-dir plumbing — the script binds `run_root` exactly
    /// once from `${RUN_ROOT:-...}` and derives `boot_dir` from it, so
    /// the exported env cannot be shadowed by a later re-default, and
    /// the smoke step exports the runner.temp value.
    #[test]
    fn run_root_env_chain_reaches_script() {
        let script = read_anchor(SCRIPT);
        assert!(
            script.contains("run_root=\"${RUN_ROOT:-"),
            "script no longer defaults run_root from the RUN_ROOT env"
        );
        assert!(
            script.contains("boot_dir=\"$run_root/boot-smoke-"),
            "boot_dir no longer derives from run_root — evidence paths \
             could escape the relocation"
        );
        assert_eq!(
            script.matches("run_root=").count(),
            1,
            "run_root re-bound — a second assignment could shadow the env"
        );
        let wf = read_anchor(WORKFLOW);
        let smoke = step_block(&wf, "- name: TCG boot smoke");
        assert!(
            smoke.contains("RUN_ROOT: ${{ runner.temp }}/runs"),
            "smoke step lost the RUN_ROOT runner.temp export"
        );
    }

    /// m-TC1-1 mechanism (b): the evidence glob is prefix-exact against
    /// the exported RUN_ROOT — same `${{ runner.temp }}/runs` literal —
    /// so the two cannot silently diverge, and no `path:` line still
    /// points into the cached `target/runs` tree. The skip path ships
    /// nothing (`if-no-files-found` present) rather than garbage.
    #[test]
    fn upload_glob_prefix_exact_and_skip_safe() {
        let wf = read_anchor(WORKFLOW);
        let upload = step_block(&wf, "- name: Upload serial evidence");
        assert!(
            upload.contains("path: ${{ runner.temp }}/runs/boot-smoke-*/"),
            "upload glob diverged from the RUN_ROOT relocation"
        );
        assert!(
            upload.contains("if-no-files-found:"),
            "upload lost its no-match policy — a skipped smoke step \
             would error the job instead of warning"
        );
        let stale = wf
            .lines()
            .any(|l| l.trim_start().starts_with("path: target/runs"));
        assert!(
            !stale,
            "a `path:` still reaches into cached target/runs"
        );
    }

    /// m-TC1-2 mechanism (d): the upload fires on failure() and
    /// cancelled() only — never on success (no success() in the gate),
    /// so green runs ship nothing and hang/cancel paths do.
    #[test]
    fn upload_gate_failure_or_cancelled_only() {
        let wf = read_anchor(WORKFLOW);
        let upload = step_block(&wf, "- name: Upload serial evidence");
        let cond = upload
            .lines()
            .find(|l| l.trim_start().starts_with("if:"))
            .expect("upload step lost its if: gate");
        for needle in ["failure()", "cancelled()"] {
            assert!(cond.contains(needle), "upload `if:` lost {needle}");
        }
        assert!(
            !cond.contains("success()"),
            "upload gated on success() — evidence would ship on green runs"
        );
    }

    /// n-TC1-1/n-TC1-2 mechanism (e): the concurrency group keys on
    /// `github.ref`, so the `refs/pull/N/merge` leg can never cancel a
    /// `refs/heads/...` push/trunk leg — cancel-in-progress supersedes
    /// same-ref runs only. workflow_dispatch keeps the gate manually
    /// re-runnable.
    #[test]
    fn concurrency_ref_keyed_and_dispatch() {
        let wf = read_anchor(WORKFLOW);
        assert!(
            wf.contains("group: tcg-smoke-${{ github.ref }}"),
            "concurrency group no longer keyed on github.ref — a \
             PR merge-ref leg could cancel the push/trunk leg"
        );
        assert!(
            wf.contains("cancel-in-progress: true"),
            "cancel-in-progress dropped — superseding pushes would \
             queue a second 60-min run"
        );
        assert!(
            wf.contains("workflow_dispatch:"),
            "workflow_dispatch trigger dropped"
        );
    }

    /// n-TC1R-1 provenance pin: the review + corrective pin files carry
    /// the full runner.temp needles, so m-TC1-1 discrimination does not
    /// rest on r_tcg_ci.rs's substring-broadened `runs/boot-smoke-*/`
    /// needle (which the pre-fix `target/runs/boot-smoke-*/` also
    /// satisfies). Both repaired-truth pins must keep the full
    /// `${{ runner.temp }}/runs` literal and the `cancelled()` gate.
    #[test]
    fn rederived_pins_carry_discrimination() {
        for (file, label) in [
            (REVIEW_PINS, "re-derived defect pins"),
            (CORR_PINS, "corrective pins"),
        ] {
            let src = read_anchor(file);
            for needle in [
                "RUN_ROOT: ${{ runner.temp }}/runs",
                "${{ runner.temp }}/runs/boot-smoke-*/",
                "cancelled()",
            ] {
                assert!(
                    src.contains(needle),
                    "{label} in {file} no longer assert {needle:?} — \
                     relocation/cancel coverage is vacuous"
                );
            }
        }
        // And the weak needle itself must remain backed: r_tcg_ci.rs
        // still asserts *some* upload glob exists.
        let wiring = read_anchor("kernel/tests/r01a-host/src/r_tcg_ci.rs");
        assert!(
            wiring.contains("runs/boot-smoke-*/"),
            "r_tcg_ci.rs lost the evidence-glob needle entirely"
        );
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(
            successor_admits("pub mod r_rev_tcg_ci_r1;"),
            "MODS missing r_rev_tcg_ci_r1"
        );
        assert!(
            successor_admits("| rev-tcg-ci-r1 |"),
            "ROWS missing rev-tcg-ci-r1"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_tcg_ci_r1;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_tcg_ci_r1 must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(
            ledger.contains("| rev-tcg-ci-r1 |"),
            "ledger row missing"
        );
        let audit = read_anchor(AUDIT);
        for needle in ["n-TC1R1-1", "n-TC1R1-2", "n-TC1R1-3", "SOUND"] {
            assert!(audit.contains(needle), "REV-TCG-CI-R1.md missing {needle:?}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(anchor_path(WORKFLOW).is_file());
        assert!(anchor_path(SCRIPT).is_file());
    }
}
