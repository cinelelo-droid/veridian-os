//! Phase 29.3 (p29/c-vmm) — DQ-29-1: host pin on the NRIPS gate.
//!
//! The step's T-class evidence is the probe artifact `kernel/logs/r29-dq/`
//! (this box's QEMU 6.2.0 QMP `query-cpu-model-expansion` under
//! `-accel tcg`, captured verbatim — `qemu64,+svm,+npt` accepted, svm+npt
//! advertised, `nrip-save` absent). These pins hold the kernel-side half
//! of the ruling: `svm.rs` refuses SVM guests without NRIPS and the
//! `VcpuObject::run` SVM arm stays fail-closed — a refusal *before* any
//! guest state is touched, never a byte-advance/decode fallback (P29-R5).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// The body of `VcpuObject::run`'s `VcpuBackendState::Svm` match arm —
    /// from the arm pattern to the closing `#[allow(unreachable_patterns)]`
    /// that follows it in the backend dispatch.
    fn svm_run_arm(src: &str) -> &str {
        let run = src
            .find("pub unsafe fn run(")
            .unwrap_or_else(|| panic!("vm.rs missing VcpuObject::run"));
        let after_run = &src[run..];
        let arm_rel = after_run
            .find("VcpuBackendState::Svm")
            .unwrap_or_else(|| panic!("vm.rs run() missing the Svm backend arm"));
        let arm = &after_run[arm_rel..];
        let end = arm
            .find("#[allow(unreachable_patterns)]")
            .unwrap_or_else(|| panic!("vm.rs run() Svm arm: no wildcard tail"));
        &arm[..end]
    }

    /// The probe artifact exists and records the verbatim QMP answer +
    /// the class-K conclusion on this box.
    #[test]
    fn dq29_1_artifact_records_probe_verbatim() {
        let notes = read_anchor("kernel/logs/r29-dq/NOTES.md");
        for needle in [
            "query-cpu-model-expansion",
            "qemu64,+svm,+npt",
            "nrip-save",
            "class K",
            "refusal",
        ] {
            assert!(notes.contains(needle), "r29-dq NOTES.md missing `{needle}`");
        }
        // The raw QMP transcript is checked in beside the notes.
        let raw = read_anchor("kernel/logs/r29-dq/qmp-cpu-model-expansion.jsonl");
        assert!(raw.contains("\"return\""), "QMP transcript has no replies");
        assert!(raw.contains("svm"), "QMP transcript lacks the svm prop");
    }

    /// The SVM probe decodes NRIPS out of CPUID Fn8000_000A EDX — the
    /// capability bit the TCG profile CPU does not advertise.
    #[test]
    fn bsp_probe_decodes_nrips_bit() {
        let svm = read_anchor("kernel/src/arch/x86_64/svm.rs");
        for needle in [
            "const SVM_FEATURE_NRIP",
            "0x8000_000a",
            "nrips: (features_raw & SVM_FEATURE_NRIP) != 0",
        ] {
            assert!(svm.contains(needle), "svm.rs missing `{needle}`");
        }
    }

    /// The standing no-byte-advance ruling is load-bearing: a typed
    /// `MissingCapability("nrips")` refusal survives. Post-39.4 the
    /// smoke/Linux legs are gone; the surviving site is the door-side
    /// run gate in vm.rs (P29-R5), re-anchored here per the delta table.
    #[test]
    fn nrips_refusal_sites_present() {
        let vm = read_anchor("kernel/src/vm.rs");
        let count = vm.matches("MissingCapability(\"nrips\")").count();
        assert!(
            count >= 1,
            "vm.rs should carry the door-side `MissingCapability(\"nrips\")` refusal, found {count}"
        );
    }

    /// The `VcpuObject::run` SVM arm fails closed: it either carries an
    /// inline `Err` refusal (the 29.3 shape) or delegates to the gated
    /// `svm_vcpu_run` path (29.4) — never touching `svm_vmrun_stub` or the
    /// VMCB itself without a refusal ahead of it, so a refused entry can
    /// never fabricate guest state or currency records (§9.5).
    #[test]
    fn svm_run_arm_refuses_before_guest_state() {
        let vm = read_anchor("kernel/src/vm.rs");
        let arm = svm_run_arm(&vm);
        let has_err = arm.find("Err(VmmError::");
        let has_gate = arm.find("svm_vcpu_run(");
        assert!(
            has_err.is_some() || has_gate.is_some(),
            "SVM run arm neither refuses inline nor delegates to svm_vcpu_run"
        );
        let first_gate = has_err.or(has_gate).unwrap();
        let first_state_touch = arm.find("vmcb.").or_else(|| arm.find("svm_vmrun_stub"));
        if let Some(p) = first_state_touch {
            assert!(
                first_gate < p,
                "SVM run arm touches guest state before its refusal"
            );
        }
        // No byte-advance or instruction-decode fallback is permitted to
        // widen T coverage (P29-R5): the arm must not name one.
        for banned in ["emulat", "insn_len", "byte_advance", "fallback", "hand-decode"] {
            assert!(
                !arm.contains(banned),
                "SVM run arm names a forbidden fallback token `{banned}`"
            );
        }
    }
}
