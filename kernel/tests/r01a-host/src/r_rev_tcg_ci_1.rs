//! Lane `rev/tcg-ci-1` (r_rev_tcg_ci_1): hostile review of the merged
//! TCG boot-smoke CI wiring (`feat/tcg-ci` commit `75a7a2cd`, merge
//! `65d073ec` on `hoplite/parion-f1e092d0`; workflow
//! `.github/workflows/tcg-smoke.yml`, report of record
//! `docs/tracku/TCG-CI.md`, pins `r_tcg_ci.rs`). Report:
//! `docs/audits/REV-TCG-CI-1.md`.
//!
//! Verdict SOUND — `0c/0M/2m/3n` + one external blocker: every Actions
//! job on the account fails at scheduling (billing), so the merged
//! gate has never executed a step — fail-closed by death, not a file
//! defect. Sound pins hold the verified wiring; defect pins assert the
//! FIXED shape and therefore fail on this tree — a corrective edits
//! the workflow, not the pin:
//!
//!   m-TC1-1  run dirs default under `target/runs` (script:85) while
//!            the workflow caches `target` and uploads
//!            `target/runs/boot-smoke-*/` — restored stale boots pollute
//!            the failure artifact and boot residue accretes into the
//!            cache on every key rotation.
//!   m-TC1-2  `if: failure()` doesn't match a `cancelled` conclusion —
//!            on `timeout-minutes` expiry (or manual cancel) the
//!            evidence upload is skipped on exactly the hang path it
//!            exists for.
//!   n-TC1-1  push+pull_request double-fire per push; no `concurrency`.
//!   n-TC1-2  no `workflow_dispatch` — the gate can't be re-run on
//!            demand.
//!   n-TC1-3  toolchain comment overclaims (the action does read
//!            rust-toolchain.toml; the input is needed for the uefi
//!            target).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const WORKFLOW: &str = ".github/workflows/tcg-smoke.yml";
    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const DOC: &str = "docs/tracku/TCG-CI.md";
    const AUDIT: &str = "docs/audits/REV-TCG-CI-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-tcg-ci-1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SERIAL: &str = "kernel/logs/solo-integration/tcg-ci.serial.log";

    /// Sound (exit-code contract): the workflow invokes the gate bare
    /// under the default `bash -eo pipefail` step shell — no
    /// continue-on-error, no `|| true`, no job-level `if:` — and the
    /// script's 0/2/3 exits (set -euo pipefail, explicit `exit`s)
    /// therefore propagate straight to the check conclusion.
    #[test]
    fn sound_exit_codes_propagate() {
        let wf = read_anchor(WORKFLOW);
        assert!(
            wf.contains("run: tools/check-boot-smoke.sh --timeout"),
            "smoke step no longer invokes the gate"
        );
        for banned in ["continue-on-error", "|| true", "if: success()"] {
            assert!(
                !wf.contains(banned),
                "workflow gained a failure-masking construct: {banned:?}"
            );
        }
        // The job itself carries no `if:` gate — nothing can skip it.
        let job = wf.split("tcg-boot-smoke:").nth(1).unwrap_or("");
        let steps_head = job.split("steps:").next().unwrap_or("");
        assert!(
            !steps_head.contains("if:"),
            "job-level if: gate appeared — a silent-skip vector"
        );
        let script = read_anchor(SCRIPT);
        for needle in [
            "set -euo pipefail",
            "EXIT_BOOT_FAIL=2",
            "EXIT_HARNESS_FAIL=3",
            "exit $EXIT_BOOT_FAIL",
            "exit $EXIT_PASS",
        ] {
            assert!(script.contains(needle), "script lost {needle:?}");
        }
    }

    /// Sound (timeout coherence): the script's bound starts AFTER the
    /// build (deadline is computed at the boot loop, not at entry) so
    /// `--timeout 1200` is a boot-wait bound while `timeout-minutes: 60`
    /// is the only whole-job bound — the two layers must not be
    /// conflated away.
    #[test]
    fn sound_timeout_layers() {
        let wf = read_anchor(WORKFLOW);
        for needle in ["timeout-minutes: 60", "--timeout 1200"] {
            assert!(wf.contains(needle), "workflow lost {needle:?}");
        }
        let script = read_anchor(SCRIPT);
        let build_at = script
            .find("cargo build --release -p veridian-bootloader")
            .expect("bootloader build line missing");
        let deadline_at = script
            .find("deadline=$((")
            .expect("boot-wait deadline missing");
        assert!(
            deadline_at > build_at,
            "timeout bound moved before the build — --timeout semantics changed"
        );
        // Probe window sits inside the boot bound: the protocol's 300s
        // default must remain smaller than the workflow's 1200s.
        assert!(
            script.contains("probe_window_s=\"${TCG_SMOKE_PROBE_TIMEOUT:-300}\""),
            "probe window default changed — re-check coherence vs --timeout"
        );
    }

    /// Sound (no silent skip): every absent dependency resolves through
    /// the script's preflight die_harness (exit 3) or a failed build —
    /// and the workflow installs all three hard requirements plus the
    /// uefi target.
    #[test]
    fn sound_no_silent_skip_vector() {
        let wf = read_anchor(WORKFLOW);
        for needle in [
            "qemu-system-x86 ovmf binutils",
            "x86_64-unknown-uefi",
            "x86_64-unknown-none",
            "nightly-2026-09-02",
        ] {
            assert!(wf.contains(needle), "workflow dropped {needle:?}");
        }
        let script = read_anchor(SCRIPT);
        for needle in [
            "die_harness \"qemu-system-x86_64 not found\"",
            "die_harness \"OVMF pflash pair not found",
            "die_harness \"objcopy/llvm-objcopy not found\"",
            "die_harness \"cargo not found\"",
        ] {
            assert!(
                script.contains(needle),
                "preflight lost {needle:?} — a missing dep could pass silently"
            );
        }
    }

    /// Sound (supply chain + least privilege): every `uses:` pins a
    /// 40-hex commit — and they are exactly the four SHAs host.yml
    /// carries — permissions grant only `contents: read`, and the
    /// workflow references no secrets (none are needed: QEMU/OVMF are
    /// distro packages, artifacts ride the runtime token).
    #[test]
    fn sound_sha_pins_permissions_no_secrets() {
        let wf = read_anchor(WORKFLOW);
        for sha in [
            "11bd71901bbe5b1630ceea73d27597364c9af683", // actions/checkout v4.2.2
            "02cb101ec7c40f2c49e1d9714d64511d8e1b74de", // dtolnay/rust-toolchain
            "0400d5f644dc74513175e3cd8d07132dd4860809", // actions/cache v4.2.4
            "ea165f8d65b6e75b540449e92b4886f43607fa02", // actions/upload-artifact v4.6.2
        ] {
            assert!(wf.contains(sha), "workflow dropped SHA pin {sha}");
        }
        assert!(
            !wf.contains("secrets."),
            "workflow references a secret — the gate needs none"
        );
        let perms = wf.split("permissions:").nth(1).expect("no permissions block");
        let perms_head = perms.split("env:").next().unwrap_or("");
        assert!(
            perms_head.contains("contents: read"),
            "contents: read grant lost"
        );
        for overgrant in ["contents: write", "id-token:", "packages:", "checks: write"] {
            assert!(
                !perms_head.contains(overgrant),
                "permissions overgrant: {overgrant:?}"
            );
        }
    }

    /// Sound (trigger scope): every push to any branch + every
    /// pull_request — the lane-merge model needs pre-merge signal on
    /// lane branches AND post-merge re-gating on hoplite/**; a narrower
    /// scope would let a runtime defect land undetected.
    #[test]
    fn sound_trigger_scope() {
        let wf = read_anchor(WORKFLOW);
        for needle in ["branches: ['**']", "pull_request:"] {
            assert!(wf.contains(needle), "trigger scope lost {needle:?}");
        }
        // The tcg job must stay out of host.yml's narrower scope.
        let host = read_anchor(".github/workflows/host.yml");
        assert!(
            !host.contains("check-boot-smoke"),
            "tcg job merged into host.yml — trigger policies must stay separate"
        );
    }

    /// Sound (evidence claim): the lane's committed wire proves the
    /// "probes-unanswered wedge resolved" claim under the script's real
    /// probe protocol — in claimed mode the injected `ls`/`ps` are
    /// answered with `vfs:`/`tmpfs:` as sole header lines and the pm
    /// door LIST line, and the claim markers precede them on the wire.
    #[test]
    fn sound_serial_evidence_probes_answered() {
        let log = read_anchor(SERIAL);
        let mut saw_claim = false;
        let mut saw_u3wire = false;
        let mut saw_prompt = false;
        let mut saw_vfs = false;
        let mut saw_tmpfs = false;
        let mut saw_ps = false;
        for line in log.lines() {
            let l = line.trim_end();
            saw_claim |= l.contains("[uart] claimed by");
            saw_u3wire |= l == "U3WIRE" || l.contains("U3WIRE");
            saw_prompt |= l.contains("veridian> ");
            saw_vfs |= l == "vfs:";
            saw_tmpfs |= l == "tmpfs:";
            saw_ps |= l.contains("processes (pm door LIST):");
        }
        assert!(saw_claim, "serial log lost the [uart] claim marker");
        assert!(saw_u3wire, "serial log lost U3WIRE");
        assert!(saw_prompt, "serial log lost the shell prompt");
        assert!(
            saw_vfs && saw_tmpfs,
            "ls probe answers not present as sole header lines"
        );
        assert!(saw_ps, "ps probe answer (pm door LIST) absent");
    }

    /// m-TC1-1 DEFECT PIN — fails on this tree until fixed: the gate's
    /// run dirs must not live inside the cached `target/` path. Either
    /// the workflow relocates them via the script's RUN_ROOT env
    /// override (and repoints the upload glob) or the cache `path:`
    /// gains a `!target/runs` exclusion — otherwise restored stale
    /// boot-smoke dirs pollute the failure-artifact glob and boot
    /// residue accretes into the cargo cache.
    #[test]
    fn defect_run_root_not_relocated() {
        let wf = read_anchor(WORKFLOW);
        assert!(
            wf.contains("RUN_ROOT") || wf.contains("!target/runs"),
            "m-TC1-1 open: run dirs still inside cached `target` — \
             set RUN_ROOT outside it (e.g. ${{{{ runner.temp }}}}/runs) \
             or add a !target/runs cache exclusion"
        );
    }

    /// m-TC1-2 DEFECT PIN — fails on this tree until fixed: the
    /// evidence upload must also run on job cancellation — on
    /// `timeout-minutes` expiry the job concludes `cancelled`, which
    /// `if: failure()` does not match, so the hang path ships nothing.
    /// Fix is `if: failure() || cancelled()`.
    #[test]
    fn defect_upload_skipped_on_cancel() {
        let wf = read_anchor(WORKFLOW);
        let upload = wf
            .split("actions/upload-artifact@")
            .next()
            .and_then(|head| {
                // the step's `if:` sits just above the uses: line
                head.rfind("if:").map(|i| &head[i..])
            })
            .expect("upload step if: condition missing");
        assert!(
            upload.contains("cancelled()"),
            "m-TC1-2 open: evidence upload is failure()-only — \
             cancelled (timeout/manual) runs ship no serial log"
        );
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(
            successor_admits("pub mod r_rev_tcg_ci_1;"),
            "MODS missing r_rev_tcg_ci_1"
        );
        assert!(
            successor_admits("| rev-tcg-ci-1 |"),
            "ROWS missing rev-tcg-ci-1"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_tcg_ci_1;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_tcg_ci_1 must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| rev-tcg-ci-1 |"), "ledger row missing");
        let doc = read_anchor(AUDIT);
        for needle in ["SOUND", "m-TC1-1", "m-TC1-2", "payments", "tcg-smoke.yml"] {
            assert!(doc.contains(needle), "REV-TCG-CI-1.md missing {needle:?}");
        }
        let d = read_anchor(DOC);
        assert!(
            d.contains("tcg-smoke.yml") && d.contains("check-boot-smoke.sh"),
            "TCG-CI.md lost the wiring references"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(anchor_path(WORKFLOW).is_file());
    }
}
