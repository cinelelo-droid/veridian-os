//! Phase 29.6 (p29/e-carries) — host pins for the doc-only sweep step.
//!
//! Class-H structural pins (P29-R8 — no runtime claim is made by this
//! step; the pins bind the *record* of the parked K legs, not their
//! execution):
//!
//! * `kernel/logs/r29-k/NOTES.md` exists and names each parked K leg —
//!   the real `vmrun` exit matrix, the host-tick `ExternalInterrupt`
//!   preemption pin (DQ-29-8), live pause/teardown, and the 29.4
//!   refusal leg's re-run under KVM — each marked K-pending with the
//!   exact invocation and the `kernel/logs/r29-k/` destination.
//! * PLAN-PHASE29.md carries sweep: DQ-28-7/DQ-29-7 e1000 verbatim
//!   re-affirmation, F-13/F-15 carried open, the 28.6 deferrals
//!   carried-not-scheduled, F-22-9 discharged.
//! * `docs/ring0/RING0_ROADMAP.md` status tail: the Phase-28 row +
//!   Phase-29 direction paragraph (P29-R1 bookkeeping append — no
//!   normative text).
//! * `docs/ring0/HYPERVISOR_STATE.md`: the Phase-29 status paragraph —
//!   SVM runtime rows stay "host-gated (K)" verbatim; VMX unchanged.
//! * F-22-9: the wrapper-coverage list exists in NOTES (content is
//!   informational — the coverage verdict is recorded there, not
//!   re-derived here).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const NOTES: &str = "kernel/logs/r29-k/NOTES.md";
    const PLAN: &str = "PLAN-PHASE29.md";
    const ROADMAP: &str = "docs/ring0/RING0_ROADMAP.md";
    const HV_STATE: &str = "docs/ring0/HYPERVISOR_STATE.md";

    /// NOTES exists and names every parked leg with its invocation and
    /// the log destination — the `29-k` step must be executable from
    /// this file alone (P29-R8: parked, not absent).
    #[test]
    fn r29k_notes_names_each_parked_leg() {
        let notes = read_anchor(NOTES);
        for needle in [
            "K-pending (AMD box provisioning — user-owned)",
            "kernel/logs/r29-k/",
            "-accel kvm",
            "-cpu host,+nx,+xsave,+svm,+npt,+nrip-save",
            "r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm",
            "vmm_smoke.elf",
        ] {
            assert!(notes.contains(needle), "r29-k NOTES missing `{needle}`");
        }
        // Each of the four legs is named.
        for needle in [
            "exit matrix",
            "ExternalInterrupt",
            "pause/teardown",
            "refusal leg re-run under KVM",
        ] {
            assert!(
                notes.contains(needle),
                "r29-k NOTES missing leg `{needle}`"
            );
        }
        // The TCG bound that makes them K (DQ-29-1) is stated.
        for needle in ["nrip-save", "cannot run on Devin boxes"] {
            assert!(notes.contains(needle), "r29-k NOTES missing `{needle}`");
        }
    }

    /// The carries sweep is recorded in the plan: the DQ-29-7 verbatim
    /// re-affirmation (e1000/BAR rulings OPEN, decided at the
    /// passthrough phase's planning), F-13/F-15 carried open, the 28.6
    /// deferrals carried-not-scheduled, and F-22-9 discharged.
    #[test]
    fn carries_sweep_annotations_present() {
        let plan = read_anchor(PLAN);
        for needle in [
            "Swept at 29.6 (2026-09-20)",
            "re-affirmed verbatim",
            "decided at the passthrough phase's planning (roadmap 32)",
            "carried open, unchanged",
            "carried, not scheduled",
            "**Done at 29.6**",
            "kernel/logs/r29-k/NOTES.md",
        ] {
            assert!(plan.contains(needle), "PLAN-PHASE29 missing `{needle}`");
        }
    }

    /// The RING0_ROADMAP status tail carries the Phase-28 row and the
    /// Phase-29 direction paragraph (bookkeeping append per P29-R1).
    #[test]
    fn roadmap_tail_markers_present() {
        let roadmap = read_anchor(ROADMAP);
        for needle in [
            "Phase-28 close-out and Phase-29 direction",
            "Phase 28 — R0.8 Track-E continuation",
            "claims-free service domain",
            "Phase 29 — the LDD pivot",
            "ARCH-DECISION-3",
            "RATIFIED",
            "BLK-CONF",
            "nrip-save",
            "kernel/logs/r29-k/",
        ] {
            assert!(
                roadmap.contains(needle),
                "RING0_ROADMAP tail missing `{needle}`"
            );
        }
    }

    /// HYPERVISOR_STATE carries the Phase-29 paragraph: track reopened,
    /// TCG = svm+npt/no-nrips, SVM runtime rows "host-gated (K)"
    /// verbatim, VMX rows unchanged.
    #[test]
    fn hypervisor_state_paragraph_present() {
        let hv = read_anchor(HV_STATE);
        for needle in [
            "Phase-29 status note",
            "Ring-3 VMM track is reopened",
            "svm`+`npt` but no `nrip-save`",
            "host-gated (K)",
            "VMX rows unchanged",
        ] {
            assert!(hv.contains(needle), "HYPERVISOR_STATE missing `{needle}`");
        }
    }

    /// F-22-9: the wrapper-coverage list exists in NOTES — the pin is
    /// that the table is present; its contents are informational.
    #[test]
    fn f22_9_wrapper_coverage_listed() {
        let notes = read_anchor(NOTES);
        for needle in [
            "F-22-9",
            "SYS_VM_CREATE",
            "SYS_VCPU_CREATE",
            "SYS_VCPU_RUN",
            "SYS_VCPU_PAUSE",
            "SYS_GMEM_MAP",
            "SYS_GMEM_UNMAP",
            "SYS_VM_INJECT_INTERRUPT",
            "SYS_VM_SET_MSR_INTERCEPT",
            "SYS_VM_SET_IO_INTERCEPT",
            "SYS_VM_DERIVE_GMEM",
            "vm_create",
            "vcpu_run",
            "Missing wrappers",
        ] {
            assert!(notes.contains(needle), "r29-k NOTES missing `{needle}`");
        }
    }
}
