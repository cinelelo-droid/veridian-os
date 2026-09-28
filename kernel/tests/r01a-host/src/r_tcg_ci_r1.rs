//! Lane `corr/tcg-ci-r1` (r_tcg_ci_r1): corrective closing
//! `docs/audits/REV-TCG-CI-1.md`'s two minors + three nits against the
//! merged TCG boot-smoke CI wiring `.github/workflows/tcg-smoke.yml`
//! (review lane `rev/tcg-ci-1`, verdict SOUND — 0c/0M/2m/3n + external
//! Actions billing blocker).
//!
//!   m-TC1-1  CLOSED via the RUN_ROOT move: the smoke step exports
//!            `RUN_ROOT: ${{ runner.temp }}/runs` and the upload glob
//!            repoints to match. The alternative `!target/runs` line in
//!            the cache `path:` block was rejected — actions/cache
//!            resolves `target` as an opaque directory entry
//!            (implicitDescendants off), so a negation pattern never
//!            prunes its children; the exclusion would document the fix
//!            without implementing it. runner.temp is per-job, so no
//!            restored stale boot-smoke-* dir can pollute the evidence
//!            glob and pass-run residue never accretes into the cache.
//!   m-TC1-2  CLOSED: upload step `if:` is `failure() || cancelled()` —
//!            a `timeout-minutes` expiry concludes `cancelled`, which
//!            `failure()` alone does not match.
//!   n-TC1-1  CLOSED: top-level `concurrency:` group keyed on
//!            github.ref with cancel-in-progress — superseding pushes
//!            cancel the in-flight job; the PR merge-ref leg keys
//!            separately.
//!   n-TC1-2  CLOSED: `workflow_dispatch:` trigger added.
//!   n-TC1-3  CLOSED: the toolchain comment no longer claims the action
//!            ignores rust-toolchain.toml; the explicit `toolchain`
//!            input is now justified by the uefi target the manifest
//!            lacks.
//!
//! The rev lane's defect pins were re-derived in place at repaired
//! truth (Re-aim tcg-ci-r1); r_tcg_ci.rs's upload-glob needle was
//! re-aimed to the relocated path. The external blocker (account
//! billing — every Actions job dies at scheduling) is out of repo
//! scope and unchanged by this lane.
//!
//! Zero production bytes — workflow + pins + ledger + sidecar only.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const WORKFLOW: &str = ".github/workflows/tcg-smoke.yml";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/tcg-ci-r1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const AUDIT: &str = "docs/audits/REV-TCG-CI-1.md";

    /// Slice of the workflow for a single `- name:`-headed step (from
    /// the name line to the next step/job boundary).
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

    /// m-TC1-1 closed: run dirs are relocated out of the cached
    /// `target/` tree via the script's RUN_ROOT override on the smoke
    /// step, and the evidence-upload glob points at the same root —
    /// a restored cache can no longer inject stale boot-smoke dirs and
    /// run residue cannot accrete into `target`.
    #[test]
    fn fix_run_root_relocated() {
        let wf = read_anchor(WORKFLOW);
        let smoke = step_block(&wf, "- name: TCG boot smoke");
        assert!(
            smoke.contains("RUN_ROOT: ${{ runner.temp }}/runs"),
            "smoke step lost the RUN_ROOT relocation to runner.temp"
        );
        let upload = step_block(&wf, "- name: Upload serial evidence");
        assert!(
            upload.contains("path: ${{ runner.temp }}/runs/boot-smoke-*/"),
            "upload glob no longer matches the RUN_ROOT relocation"
        );
        // The repoint must be total: no `path:` line may still reach
        // into target/runs.
        let stale = wf
            .lines()
            .any(|l| l.trim_start().starts_with("path: target/runs"));
        assert!(
            !stale,
            "a `path:` still points into target/runs — relocation is half-applied"
        );
    }

    /// m-TC1-2 closed: the evidence upload fires on `cancelled` as well
    /// as `failure` — `timeout-minutes` expiry and manual cancellation
    /// (the hang paths the upload exists for) now ship the serial log.
    #[test]
    fn fix_upload_covers_cancel() {
        let wf = read_anchor(WORKFLOW);
        let upload = step_block(&wf, "- name: Upload serial evidence");
        let cond = upload
            .lines()
            .find(|l| l.trim_start().starts_with("if:"))
            .expect("upload step lost its if: gate");
        for needle in ["failure()", "cancelled()"] {
            assert!(
                cond.contains(needle),
                "upload `if:` lost {needle} — that conclusion ships no evidence"
            );
        }
        assert!(
            !cond.contains("success()"),
            "upload gated on success() — evidence would ship on green runs"
        );
    }

    /// n-TC1-1 + n-TC1-2 closed: a per-ref `concurrency:` group with
    /// cancel-in-progress bounds queued TCG jobs, and
    /// `workflow_dispatch:` makes the gate re-runnable on demand.
    #[test]
    fn nits_concurrency_and_dispatch() {
        let wf = read_anchor(WORKFLOW);
        for needle in [
            "concurrency:",
            "group: tcg-smoke-",
            "cancel-in-progress: true",
            "workflow_dispatch:",
        ] {
            assert!(wf.contains(needle), "workflow lost {needle:?}");
        }
    }

    /// n-TC1-3 closed: the toolchain comment no longer overclaims —
    /// dtolnay/rust-toolchain does read rust-toolchain.toml; the
    /// explicit `toolchain` input stands on the uefi target.
    #[test]
    fn nit_toolchain_comment_accurate() {
        let wf = read_anchor(WORKFLOW);
        assert!(
            !wf.contains("does not read"),
            "toolchain comment regained the rust-toolchain.toml overclaim"
        );
        // The pin still stands on the real justification.
        assert!(
            wf.contains("x86_64-unknown-uefi"),
            "uefi target dropped — the bootloader build needs it"
        );
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(
            successor_admits("pub mod r_tcg_ci_r1;"),
            "MODS missing r_tcg_ci_r1"
        );
        assert!(
            successor_admits("| tcg-ci-r1 |"),
            "ROWS missing tcg-ci-r1"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_tcg_ci_r1;"
                || crate::successor_admits(last_mod.trim()),
            "r_tcg_ci_r1 must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| tcg-ci-r1 |"), "ledger row missing");
        let audit = read_anchor(AUDIT);
        for needle in ["m-TC1-1", "m-TC1-2"] {
            assert!(audit.contains(needle), "REV-TCG-CI-1.md missing {needle:?}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(anchor_path(WORKFLOW).is_file());
    }
}
