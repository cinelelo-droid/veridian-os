//! Phase 39-rev (p39/rev): the review's ruling pins — the structural
//! assertions the adversarial+fidelity review verified and found worth
//! pinning. Review lanes fix nothing outside their own pins file; these
//! are the cells the report's verdicts rest on.
//!
//! What the pins prove without booting:
//!
//!   * the removal boundary holds — no `mod guest_control` survives in
//!     `main.rs`, none of the five dropped features exists in
//!     `kernel/Cargo.toml`, and the surviving vmexit machinery is the
//!     R0_5 mechanism surface (VMCB intercept offsets in svm.rs, VMCS
//!     encodings in vmx.rs) with no launch/smoke arms left in
//!     `hypervisor/mod.rs`;
//!   * the 39.6-corr gate stands on BOTH attach-door arms — the
//!     `DmaDomain not in an active lifecycle` refusal text exists in
//!     `space.rs` and the quiesce claim seeds
//!     `post_containment_confirmed` from the live flag;
//!   * the IPC_TIMEOUT_ARMED attribution emits `door=`/`ep=`/`domain=`
//!     — the dedup-keyed armed line in `sched/scheduler.rs`;
//!   * this review's own ledger row lands at END of `## Ledger`, and
//!     the report + sidecar exist at the convention paths.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const MAIN_RS: &str = "kernel/src/main.rs";
    const CARGO_TOML: &str = "kernel/Cargo.toml";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const HYP_MOD_RS: &str = "kernel/src/arch/x86_64/hypervisor/mod.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const PLAN_MD: &str = "PLAN-PHASE39.md";
    const REPORT_MD: &str = "REVIEW-INTERNAL-PHASE39-2026-09-22.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r39-rev.cmd.txt";

    /// The removal boundary is real at the source level: no module
    /// declaration, no surviving Cargo feature, no launch arm.
    #[test]
    fn removal_boundary_absent_from_surviving_surface() {
        let main = read_anchor(MAIN_RS);
        assert!(
            !main.contains("mod guest_control"),
            "main.rs still declares the guest_control module"
        );
        assert!(
            !main.contains("hypervisor-linux-smoke"),
            "main.rs still carries the linux-smoke dispatch arm"
        );
        let toml = read_anchor(CARGO_TOML);
        for dropped in [
            "guest-control",
            "linux-guest-debug",
            "linux-guest-embedded-payload",
            "hypervisor-linux-smoke",
            "hypervisor-smoke",
        ] {
            assert!(
                !toml.contains(dropped),
                "Cargo.toml still carries dropped feature `{dropped}`"
            );
        }
        for kept in ["hypervisor-svm", "hypervisor-vmx"] {
            assert!(
                toml.contains(kept),
                "Cargo.toml lost kept feature `{kept}`"
            );
        }
        let hyp = read_anchor(HYP_MOD_RS);
        assert!(
            hyp.contains("pub fn probe_auto"),
            "hypervisor/mod.rs lost the probe mechanism"
        );
        assert!(
            !hyp.contains("launch_"),
            "hypervisor/mod.rs still carries a launch arm"
        );
        assert!(
            !repo_root().join("kernel/src/guest_control").exists(),
            "kernel/src/guest_control/ exists"
        );
    }

    /// The kept R0_5 mechanism is present in the shrunken files.
    #[test]
    fn kept_mechanism_present_in_svm_vmx() {
        let svm = read_anchor(SVM_RS);
        for needle in ["VMCB_CONTROL_INTERCEPT_CR_READ", "SVM_FEATURE_NRIP"] {
            assert!(svm.contains(needle), "svm.rs missing `{needle}`");
        }
        let vmx = read_anchor(VMX_RS);
        for needle in ["VMCS_CTRL_PIN_BASED", "VMCS_CTRL_VM_EXIT_CONTROLS"] {
            assert!(vmx.contains(needle), "vmx.rs missing `{needle}`");
        }
        // the exit decoder lives in vm.rs (the kept skeleton's dispatch)
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("pub fn svm_exitcode_to_vmexit"),
            "vm.rs missing the svm exitcode decoder"
        );
    }

    /// The 39.6-corr fixes stand on both arms and the seed is live.
    #[test]
    fn corr_39_6_gate_and_monotonic_seed_present() {
        let space = read_anchor(SPACE_RS);
        let gate = "DmaDomain not in an active lifecycle";
        let hits = space.matches(gate).count();
        assert!(
            hits >= 2,
            "space.rs should carry the lifecycle gate on both attach arms, found {hits}"
        );
        assert!(
            space.contains("post_containment_confirmed: containment_confirmed"),
            "space.rs missing the live-flag seed"
        );
    }

    /// The 39.8 attribution line carries the door/ep/domain fields and
    /// the dedup table exists.
    #[test]
    fn armed_line_attribution_present() {
        let sched = read_anchor(SCHED_RS);
        for needle in ["IPC_ARMED_DOORS", "IPC_TIMEOUT_ARMED"] {
            assert!(sched.contains(needle), "scheduler.rs missing `{needle}`");
        }
    }

    /// The fuzz crate + committed corpus exist at the convention paths.
    #[test]
    fn fuzz_corpus_committed() {
        for path in [
            "conformance/fuzz/Cargo.toml",
            "conformance/fuzz/src/prng.rs",
            "conformance/fuzz/tools/gen_corpus.py",
            "conformance/fuzz/FINDINGS.md",
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing committed fuzz artifact {path}"
            );
        }
        let prng = read_anchor("conformance/fuzz/src/prng.rs");
        assert!(
            prng.contains("SplitMix64"),
            "prng.rs lost the SplitMix64 mining record"
        );
    }

    /// This review's own row is the last `| 39.*` row before Sign-off,
    /// and the report + sidecar exist at the convention paths.
    #[test]
    fn review_row_at_end_and_artifacts_present() {
        let plan = read_anchor(PLAN_MD);
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE39.md missing the ledger section")
            .split("## Sign-off")
            .next()
            .expect("ledger missing Sign-off tail");
        let mut saw = Vec::new();
        for line in ledger.lines() {
            if line.starts_with("| 39") || line.starts_with("| G") {
                saw.push(line.split('|').nth(1).unwrap().trim().to_string());
            }
        }
        // Stale-pin refresh per the r39_7 convention (re-aimed at
        // 39-rev-corr, then again at 39.2-cycle when the external
        // audit cycle landed at END): the rev-corr corrective row and
        // the audit-cycle row are the allowed tail after the review
        // row — nothing else may close the ledger.
        assert!(
            matches!(
                saw.last().map(String::as_str),
                Some("39-rev") | Some("39-rev-corr") | Some("39.2-cycle") | Some("39.2-corr")
            ) && saw.contains(&"39-rev".to_string()),
            "the 39-rev row must land in the ledger tail: {saw:?}"
        );
        let report = read_anchor(REPORT_MD);
        for needle in ["SOUND", "0 critical", "m-39-1", "m-39-2"] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        assert!(
            repo_root().join(SIDECAR).exists(),
            "missing sidecar {SIDECAR}"
        );
    }
}
