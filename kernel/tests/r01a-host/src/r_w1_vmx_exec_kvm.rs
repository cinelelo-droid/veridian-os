//! Pins for lane `feat/w1-vmx-exec-kvm` — KI-1 + KI-5 + KI-6, the first
//! REAL VMX execution legs under KVM nested-VMX (KVM-Intel evidence
//! class): the `VcpuBackendState::Vmx` arm in `vm.rs::run` now executes
//! the vmlaunch/vmresume cycle instead of refusing, and the committed
//! serial logs carry the A-29-1 traversal Cpuid→Io→Msr→Msr→Npf→Halt
//! decoded through the 41.2 contract IN ORDER.
//!
//! Two REAL kernel defects surfaced by first-silicon execution are
//! pinned here (both had never executed on hardware before this lane —
//! every prior consumer was a census stub):
//!   * d-W1KVM-1 — `LegacyBootstrapDeadline::new(100_000)` was a
//!     pause-iteration cap that real KVM AP bring-up exceeds;
//!     deterministic `[SMP] post-INIT AP timeout is terminal` panic on
//!     every `-accel kvm -smp 4` boot. Raised to `50_000_000` (the cap
//!     only bites on genuine AP failure; the loop exits early on
//!     AP_BOOT_READY).
//!   * d-W1KVM-2 — the provisioned `vmwrite`/`vmread` asm templates
//!     had the operand order swapped vs the Intel SDM
//!     (`VMWRITE r/m64, r64` encodes field-idx operand, value operand —
//!     the template wrote them value-first). Never observed before
//!     because no prior lane executed a vmwrite. First refusal
//!     surfaced as instruction error 12 on the pinbased write.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const VM_RS: &str = "kernel/src/vm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const MOD_RS: &str = "kernel/src/arch/x86_64/mod.rs";
    const SMP_RS: &str = "kernel/src/arch/x86_64/smp.rs";
    const SMOKE_RS: &str = "vmm_smoke/src/main.rs";
    const RUNNER: &str = "tools/run-w1-vmx-kvm.sh";
    const LANE_DOC: &str = "docs/tracku/W1_VMX_EXEC_KVM.md";
    const EXEC_LOG: &str = "kernel/logs/kvm-vmx-exec/ki1-carrier/logs/w1-vmx-kvm.log";
    const REFUSAL_LOG: &str = "kernel/logs/kvm-vmx-exec/ki5-refusal/logs/w1-vmx-kvm.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/vmx-exec-kvm.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// The Vmx arm executes the run arm (not the refusal); the ratified
    /// run-gate literal `VMX vmlaunch is host-gated in A3` stays
    /// verbatim inside `pub unsafe fn run` BEFORE `svm_vcpu_run(` —
    /// r41_1's `run_gate_asymmetry` census binds it until the
    /// integrator's batched re-aim.
    #[test]
    fn vmx_arm_executes_and_gate_literal_retained() {
        let src = read_anchor(VM_RS);
        let run_start = src.find("pub unsafe fn run(").expect("run fn");
        let svm_idx = src.find("svm_vcpu_run(").expect("svm arm");
        let window = &src[run_start..svm_idx];
        assert!(window.contains("VMX vmlaunch is host-gated in A3"));
        // Re-aim (W4 KI-2): the arm carries the regs image — the call
        // site gained the `regs` binding.
        assert!(window.contains("vmxrun::vcpu_run(vcpu, vm, gmem, cpu, vmcs, regs)"));
    }

    /// d-W1KVM-1 is load-bearing: the pause-iteration cap must stay
    /// large enough for real-silicon AP bring-up.
    #[test]
    fn defect_d_w1kvm1_ap_deadline_raised() {
        let src = read_anchor(SMP_RS);
        assert!(src.contains("LegacyBootstrapDeadline::new(50_000_000)"));
        assert!(!src.contains("LegacyBootstrapDeadline::new(100_000)"));
    }

    /// d-W1KVM-2 is load-bearing: vmwrite takes (field, value) and
    /// vmread takes (dest, field) in Intel operand order.
    #[test]
    fn defect_d_w1kvm2_vmread_vmwrite_operand_order() {
        let src = read_anchor(VMX_RS);
        assert!(
            src.contains("\"vmwrite {field}, {value}\""),
            "vmwrite must encode field operand then value operand"
        );
        assert!(
            src.contains("\"vmread {value}, {field}\""),
            "vmread must encode dest operand then field operand"
        );
    }

    /// The census-clean orchestration boundary: every caller of the
    /// r41_1 pinned-uncalled names lives in `vmxrun.rs` (which adds no
    /// `#[cfg]` attr to vm.rs itself), and the module is declared
    /// behind `hypervisor-vmx` in mod.rs.
    #[test]
    fn orchestration_lives_in_vmxrun() {
        let vmxrun = read_anchor(VMXRUN_RS);
        for caller in [
            "init_bsp_vmxon(",
            "ensure_current_vmcs(",
            "configure_vmcs_execution_controls(",
            "configure_vmcs_host_state(",
            "configure_vmcs_guest_state(",
            "vmlaunch_entry(",
            "vmresume_entry(",
            "advance_guest_rip(",
            "peek_last_vmexit(",
        ] {
            assert!(vmxrun.contains(caller), "missing orchestration {caller}");
        }
        let mod_rs = read_anchor(MOD_RS);
        assert!(mod_rs.contains("pub mod vmxrun;"));
        let vmx = read_anchor(VMX_RS);
        // r41_1 pins `prepare_bsp_for_vmxon` to exactly one caller in
        // vmx.rs (the decl itself is excluded); the helpers added here
        // must not call it.
        let pbp_callers = vmx
            .lines()
            .filter(|l| {
                l.contains("prepare_bsp_for_vmxon(") && !l.contains("fn prepare_bsp_for_vmxon")
            })
            .count();
        assert_eq!(
            pbp_callers, 1,
            "prepare_bsp_for_vmxon caller census drifted"
        );
    }

    /// KI-1 + KI-6 committed serial (KVM-Intel): the vmlaunch marker
    /// chain, then the A-29-1 exit-reason matrix IN ORDER.
    #[test]
    fn exec_log_carries_vmlaunch_chain_and_exit_matrix() {
        let log = read_anchor(EXEC_LOG);
        for needle in [
            "[HYP] VMXON ok at phys",
            "[HYP] VMCS controls ok",
            "[HYP] VMCS host state ok",
            "[HYP] VMCS guest state ok",
            "[HYP] VM-entry vmlaunch phys=",
            "[HYP] VM-exit reason=",
        ] {
            assert!(log.contains(needle), "missing arm marker {needle}");
        }
        let mut pos = 0usize;
        for needle in [
            "[vmm_smoke] vcpu_run[0] exit=CPUID",
            "[vmm_smoke] vcpu_run[1] exit=IO",
            "[vmm_smoke] vcpu_run[2] exit=MSR",
            "[vmm_smoke] vcpu_run[3] exit=MSR",
            "[vmm_smoke] vcpu_run[4] exit=EPT_VIOLATION",
            "[vmm_smoke] vcpu_run[5] exit=HALT",
            "[vmm_smoke] guest exit matrix observed (K-class)",
            "[vmm_smoke] kicked run reports KICK (class 16)",
            "[vmm_smoke] post-kick run exit EPT_VIOLATION",
            "[TEARDOWN] vCPU 1 freed ever_entered=true",
            "[TEARDOWN] Vm 1 freed run_cpu_mask=0x1",
            "[TEARDOWN] GuestMemory 1 flush_cpu_mask=0x1",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
    }

    /// KI-5 committed serial (KVM-Intel, pre-arm tree): the typed
    /// refusal verbatim + clean never-entered teardown.
    #[test]
    fn refusal_log_carries_typed_refusal_verbatim() {
        let log = read_anchor(REFUSAL_LOG);
        assert!(log.contains("[VM] SYS_VCPU_RUN: VMX vmlaunch is host-gated in A3"));
        assert!(log.contains("[VMM] VCPU_RUN refused: nrips"));
        assert!(log.contains("[TEARDOWN] vCPU 1 freed ever_entered=false"));
        assert!(log.contains("[TEARDOWN] Vm 1 freed run_cpu_mask=0x0"));
    }

    /// vmm_smoke's intercept-door tolerance keeps the unconditional-exit
    /// posture honest; the runner carries both ordered chains.
    #[test]
    fn smoke_tolerance_and_runner_chains() {
        let smoke = read_anchor(SMOKE_RS);
        assert!(smoke.contains("refused (unconditional-exit posture)"));
        let runner = read_anchor(RUNNER);
        assert!(runner.contains("CHAIN_EXEC=("));
        assert!(runner.contains("CHAIN_REFUSAL=("));
        assert!(runner.contains("--expect"));
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own sidecar
    /// fields, lane doc + defect disclosures, TRACK-U census.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w1-vmx-exec-kvm |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w1_vmx_exec_kvm;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w1-vmx-exec-kvm", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["d-W1KVM-1", "d-W1KVM-2", "KVM-Intel"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_w1_vmx_exec_kvm::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
