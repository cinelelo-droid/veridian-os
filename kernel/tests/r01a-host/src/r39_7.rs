//! Phase 39.7 (p39/7-navi33): the Navi33 relocation + doc tails +
//! carries sweep — structural `read_anchor` pins only, zero ABI rows
//! (P39-R5).
//!
//! **(i) The DQ-38-7 carry's owner phase.** The machine-specific
//! policy surface — `NAVI33_DEVICE_IDS`, `discover_gpu_candidates`,
//! `GpuConfidence`, `MAX_GPU_CANDIDATES` — is out of
//! `kernel/src/pci/topology.rs` per RING0_SCOPE. DQ-39-5 resolved
//! **(a)**: it relocates to `tools/navi33_candidates.py` — the
//! r38-hw bench campaign's GPU-selection step is the named consumer
//! (NOTES records the surface verbatim), so relocation — never
//! DQ-39-5(b)'s deletion — is the honest verdict. The kernel keeps
//! mechanism only: BDF enumeration storage + the claim surface.
//! With the policy went its in-kernel consumers: the
//! `gpu_candidates={}`/`gpu_blocked={}` log tokens,
//! `IommuProgramReport.gpu_candidates_blocked`, the per-candidate
//! forced-block loop (candidates ⊆ already-blocked devices — no
//! domain stops being programmed), `log_gpu_coverage`/
//! `coverage_for_bdf`, and the `gpu-discovery` feature flag;
//! `covers`/`IommuCoverage`/`UnitScope::covers` moved under the
//! `all(test, not(feature = "iommu-program"))` harness gate that
//! `quiesce_domain_devices` already carries — the production
//! resolver (`resolve_covering`/`CoveringResolution`) untouched.
//!
//! **(ii)–(iii) Doc tails** — IOMMU_STATE / HYPERVISOR_STATE /
//! RING0_ROADMAP / HARDWARE_SUPPORT_POLICY / RING0_SCOPE each carry
//! the Phase-39 status tail verbatim (status tails only — no
//! normative rewrites; the Phase-38 record's r38_7 needles stay).
//!
//! **(iv) Carries sweep** — every carries row re-dispositioned at
//! 39.7; the phase's own open items appended (the audit HOLD, the
//! 38.8-owned throttle/fidelity rows); the ledger row lands at END.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TOPOLOGY_RS: &str = "kernel/src/pci/topology.rs";
    const ECAM_RS: &str = "kernel/src/pci/ecam.rs";
    const PCI_MOD_RS: &str = "kernel/src/pci/mod.rs";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const IOMMU_MOD_RS: &str = "kernel/src/iommu/mod.rs";
    const SCOPE_RS: &str = "kernel/src/iommu/scope.rs";
    const CARGO_TOML: &str = "kernel/Cargo.toml";
    const TOOL_PY: &str = "tools/navi33_candidates.py";
    const RUN_QEMU_PS1: &str = "tools/run-qemu.ps1";
    const SIDECAR: &str = "kernel/logs/solo-integration/r39-7-navi33.cmd.txt";

    /// The kernel-side surface is mechanism only — the policy surface
    /// is gone verbatim (its every symbol absent), the enumeration
    /// storage stays, and the file's own doc-comment names the new
    /// home.
    #[test]
    fn ring0_pci_topology_is_mechanism_only() {
        let topology = read_anchor(TOPOLOGY_RS);
        for needle in [
            "pub const MAX_PCI_DEVICES: usize = 64",
            "pub struct PciTopology",
            "pub devices: Vec<PciDevice, MAX_PCI_DEVICES>",
            "truncated_devices",
            "pub fn push_device",
            // the file's own record of the relocation
            "tools/navi33_candidates.py",
            "RING0_SCOPE",
        ] {
            assert!(
                topology.contains(needle),
                "pci/topology.rs missing `{needle}`"
            );
        }
        for absent in [
            "NAVI33_DEVICE_IDS",
            "discover_gpu_candidates",
            "GpuConfidence",
            "GpuCandidate",
            "MAX_GPU_CANDIDATES",
            "gpu_candidates",
            "has_candidate",
            "AMD_VENDOR_ID",
            "[GPU]",
        ] {
            assert!(
                !topology.contains(absent),
                "pci/topology.rs still carries policy surface `{absent}`"
            );
        }

        let ecam = read_anchor(ECAM_RS);
        for absent in ["discover_gpu_candidates", "gpu-discovery"] {
            assert!(
                !ecam.contains(absent),
                "pci/ecam.rs still carries `{absent}`"
            );
        }
        assert!(
            ecam.contains("pub fn enumerate_into"),
            "pci/ecam.rs missing the enumeration mechanism"
        );

        let pci_mod = read_anchor(PCI_MOD_RS);
        assert!(
            !pci_mod.contains("gpu_candidates"),
            "pci/mod.rs still prints the candidate count"
        );
        let main = read_anchor(MAIN_RS);
        assert!(
            !main.contains("gpu_candidates"),
            "main.rs still prints the candidate count"
        );
    }

    /// The IOMMU surface adjacencies left with the policy — the
    /// report field, the forced-block loop, the coverage log — and
    /// the legacy `covers`/`IommuCoverage` predicate moved under the
    /// harness gate that `quiesce_domain_devices` already carries.
    #[test]
    fn iommu_side_keeps_blocked_domain_mechanism_only() {
        let iommu = read_anchor(IOMMU_MOD_RS);
        for absent in [
            "gpu_candidates_blocked",
            "gpu_blocked=",
            "log_gpu_coverage",
            "coverage_for_bdf",
            "gpu_candidates",
        ] {
            assert!(
                !iommu.contains(absent),
                "iommu/mod.rs still carries `{absent}`"
            );
        }
        for needle in [
            "pub fn program_blocked_domains",
            "set_blocked_domain",
            "#[cfg(all(test, not(feature = \"iommu-program\")))]",
            "pub fn covers(&self, bdf: Bdf) -> IommuCoverage",
        ] {
            assert!(iommu.contains(needle), "iommu/mod.rs missing `{needle}`");
        }

        let scope = read_anchor(SCOPE_RS);
        for needle in [
            "pub enum IommuCoverage",
            "pub fn covers(&self, bdf: Bdf) -> IommuCoverage",
            "#[cfg(all(test, not(feature = \"iommu-program\")))]",
            // the production resolver — untouched
            "pub enum CoveringResolution",
            "pub fn resolve_covering",
        ] {
            assert!(scope.contains(needle), "iommu/scope.rs missing `{needle}`");
        }
    }

    /// The policy's new home carries the verbatim surface — the ids,
    /// the confidence classes, the bound, the candidate-resolution
    /// entrypoint — and names its consumer. The Cargo feature is
    /// gone; the ps1 switch comment records the relocation.
    #[test]
    fn navi33_policy_lives_in_tools() {
        let tool = read_anchor(TOOL_PY);
        for needle in [
            "NAVI33_DEVICE_IDS",
            "0x7480",
            "0x7481",
            "0x7483",
            "0x7487",
            "0x7489",
            "0x7490",
            "0x7491",
            "0x7493",
            "AMD_VENDOR_ID = 0x1002",
            "DISPLAY_CLASS = 0x03",
            "MAX_GPU_CANDIDATES = 16",
            "class GpuConfidence",
            "ExactNavi33",
            "AmdDisplayController",
            "AssociatedFunction",
            "UnknownAmdDevice",
            "def discover_gpu_candidates",
            "class Bdf",
            "[GPU] AMD display candidate",
            "candidate storage full",
            // the named consumer
            "r38-hw",
        ] {
            assert!(tool.contains(needle), "navi33_candidates.py missing `{needle}`");
        }

        let cargo = read_anchor(CARGO_TOML);
        assert!(
            !cargo.contains("gpu-discovery"),
            "Cargo.toml still carries the gpu-discovery feature"
        );
        assert!(
            cargo.contains("iommu-smoke = [\"iommu\"]"),
            "Cargo.toml iommu-smoke no longer chains iommu alone"
        );

        let ps1 = read_anchor(RUN_QEMU_PS1);
        assert!(
            ps1.contains("navi33_candidates.py"),
            "run-qemu.ps1 does not record the relocated verdict path"
        );
    }

    /// The doc tails landed verbatim — IOMMU_STATE's Phase-39 update,
    /// HYPERVISOR_STATE's Phase-39 note, the ROADMAP's Phase-38
    /// close-out + Phase-39 direction, HARDWARE_SUPPORT_POLICY's
    /// Phase-39 record (post-relocation truth, no silicon-tier claim),
    /// RING0_SCOPE's relocation tail — and every carries row in
    /// PLAN-PHASE39 carries the 39.7 mark; the ledger row sits at END.
    #[test]
    fn doc_tails_and_carries_record_the_39_7_state() {
        let iommu = read_anchor("docs/ring0/IOMMU_STATE.md");
        for needle in [
            "Atualiza\u{e7}\u{e3}o da Phase 39",
            "2536\u{2192}2530",
            "2565\u{2192}2559",
            "gpu_candidates_blocked",
            "tools/navi33_candidates.py",
            "nenhuma disposi\u{e7}\u{e3}o de gate vira",
            "QEMU/TCG",
            "F-15",
        ] {
            assert!(iommu.contains(needle), "IOMMU_STATE.md missing `{needle}`");
        }

        let state = read_anchor("docs/ring0/HYPERVISOR_STATE.md");
        for needle in [
            "Phase-39 status note",
            "consumed zero ABI",
            "4160\u{2192}1604",
            "4096\u{2192}1610",
            "vmexit_stub",
            "NPT_PWT|NPT_PCD",
            "SVM_FEATURE_NRIP",
            "2536\u{2192}2530",
            "2565\u{2192}2559",
            "tools/navi33_candidates.py",
            "host-gated (K)",
            "VMX rows unchanged",
            "No gate disposition flips",
            "Phase-38 status note",
        ] {
            assert!(state.contains(needle), "HYPERVISOR_STATE.md missing `{needle}`");
        }

        let roadmap = read_anchor("docs/ring0/RING0_ROADMAP.md");
        for needle in [
            "Phase-38 close-out and Phase-39 direction",
            "Phase 38 — the LDD-display phase: CLOSED",
            "fe000f6e",
            "150a230c",
            "0978ca22",
            "256bbef8",
            "SOUND",
            "Phase 39 — the R0.11 hardening / Ring-0 device-model removal",
            "tools/navi33_candidates.py",
            // the prior tails survive — appends only
            "Phase-37 close-out and Phase-38 direction",
            "Phase-36 close-out and Phase-37 direction",
        ] {
            assert!(
                roadmap.contains(needle),
                "RING0_ROADMAP.md missing `{needle}`"
            );
        }

        let policy = read_anchor("docs/ring0/HARDWARE_SUPPORT_POLICY.md");
        let section = policy
            .split("## Phase 39")
            .nth(1)
            .expect("HARDWARE_SUPPORT_POLICY.md missing the Phase-39 section");
        for needle in [
            "DQ-39-5",
            "tools/navi33_candidates.py",
            "NAVI33_DEVICE_IDS",
            "GpuConfidence",
            "MAX_GPU_CANDIDATES=16",
            "kernel/src/pci/topology.rs",
            // mechanism kept + consumers gone
            "BDF enumeration",
            "gpu_candidates_blocked",
            "gpu_blocked=",
            "log_gpu_coverage",
            "gpu-discovery",
            // the named consumer + the reset of the class honesty
            "r38-hw",
            "No silicon-tier claim",
            "run-ready",
            "P38-R6",
        ] {
            assert!(
                section.contains(needle),
                "HARDWARE_SUPPORT_POLICY.md Phase-39 section missing `{needle}`"
            );
        }

        let scope_doc = read_anchor("docs/ring0/RING0_SCOPE.md");
        assert!(
            scope_doc.contains("tools/navi33_candidates.py"),
            "RING0_SCOPE.md missing the relocation tail"
        );

        // the carries sweep — every row marked at 39.7, the Navi33 row
        // discharged-relocated, the phase's own items appended.
        let plan = read_anchor("PLAN-PHASE39.md");
        let carries = plan
            .split("## Carries — open deferrals + findings dispositioned")
            .nth(1)
            .expect("carries table missing")
            .split("## Design questions")
            .next()
            .expect("carries table unterminated");
        let rows: Vec<&str> = carries
            .lines()
            .filter(|l| l.starts_with("| ") && !l.starts_with("| Deferral") && *l != "|---|---|---|")
            .collect();
        assert!(
            rows.len() >= 28,
            "carries table has {} rows, expected >= 28 (25 open + 3 phase-new)",
            rows.len()
        );
        for row in &rows {
            // Rows appended after 39.7 (the 39.8 sweep's own findings)
            // carry their own mark instead — the check stays "every
            // row carries a sweep mark", never "all 39.7".
            assert!(
                row.contains("39.7") || row.contains("39.8"),
                "carries row missing a sweep mark: {row}"
            );
        }
        assert!(
            carries.contains("discharged, relocated")
                && carries.contains("tools/navi33_candidates.py"),
            "the Navi33 row does not record the relocation verdict"
        );
        assert!(
            carries.contains("HOLD stands") && carries.contains("IPC_TIMEOUT_ARMED"),
            "the phase's own items are not appended"
        );

        // the ledger row lands at END — after every earlier `| 39.*`
        // row, before `## Sign-off`.
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("## Sign-off")
            .next()
            .expect("sign-off missing");
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 39.7 |") )
            .expect("ledger missing the 39.7 row");
        assert!(
            row.contains("done") && row.contains("phase39 39.7:"),
            "the 39.7 ledger row is incomplete: {row}"
        );
        let tail_after = ledger.split("| 39.7 |").nth(1).unwrap_or("");
        // Stale-pin refresh per the 37.6 convention (39.8 — the same
        // refresh upstream landed at 40.7; re-aimed at 39-rev-corr,
        // then again at 39.2-cycle when the audit cycle landed at END):
        // rows after 39.7 may only be the phase's closing rows —
        // corrective rows merge after the numerically-last content row,
        // then 39.8, then 39-rev, then the rev-corr corrective tail,
        // then the 39.2 audit-cycle row; nothing else belongs in the
        // tail.
        for row_id in tail_after.lines().filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next())) {
            assert!(
                // 39.2-corr re-aim: the cycle's corrective row joins the tail.
                matches!(row_id, "39.6-corr" | "39.8" | "39-rev" | "39-rev-corr" | "39.2-cycle" | "39.2-corr"),
                "unexpected ledger row after 39.7's: {row_id}"
            );
        }
    }

    /// The sidecar run-record exists at the convention path.
    #[test]
    fn sidecar_exists() {
        let path = repo_root().join(SIDECAR);
        assert!(path.exists(), "missing sidecar {SIDECAR}");
        let text = std::fs::read_to_string(path).expect("sidecar unreadable");
        for needle in [
            "r39-7",
            "DQ-39-5(a)",
            "tools/navi33_candidates.py",
            "relocate",
        ] {
            assert!(text.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
