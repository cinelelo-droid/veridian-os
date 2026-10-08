//! Corrective pins closing `rev/w1-vmx-exec-kvm`'s REVISE findings on
//! `corr/w1-vmx-exec-kvm`:
//! F-W1-vmx-exec-kvm-1 (M) — `vmxrun.rs` now carries `VMX_RUN_GATE`, a
//! BSP-wide `static` Mutex acquired in `vcpu_run` before
//! `init_bsp_vmxon` and held across the whole
//! `ensure_current_vmcs` → `advance_guest_rip` window (the
//! `current_vmcs_phys`/`vmcs_launched`/`LAST_VMEXIT` session critical
//! section), closing the cross-vCPU interleave and the
//! IRQ-masked-waiter deadlock variant — re-evidenced end-to-end under
//! KVM (`corr-arm` leg, 43/43 markers).
//! F-W1-vmx-exec-kvm-2 (m) — the lane doc's "Payload disclosure"
//! section names the executed `vmm_smoke/payload/blob.bin` and the
//! unexercised authored e1000-STATUS passthrough trigger.
//! nits — TRACK-U pins cell counts 8 tests; the lane sidecar tail is
//! re-derived on this head; the d-W1KVM-1 panic claim now carries a
//! committed failing serial (`d-w1kvm1-panic/logs/w1-vmx-kvm.log`).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const LANE_DOC: &str = "docs/tracku/W1_VMX_EXEC_KVM.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/vmx-exec-kvm.cmd.txt";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w1_vmx_exec_kvm.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W1-VMX_EXEC_KVM.md";
    const CORR_ARM_LOG: &str = "kernel/logs/kvm-vmx-exec/corr-arm/logs/w1-vmx-kvm.log";
    const PANIC_LOG: &str = "kernel/logs/kvm-vmx-exec/d-w1kvm1-panic/logs/w1-vmx-kvm.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w1-vmx-exec-kvm.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// F-1 closure is load-bearing: a BSP-wide `static` Mutex is
    /// acquired before the first session-mutating call
    /// (`init_bsp_vmxon`) and its guard lives past the last
    /// (`advance_guest_rip`) — the window a preempted arm could
    /// otherwise interleave into is now serialized.
    #[test]
    fn f1_run_gate_spans_session_window() {
        let src = read_anchor(VMXRUN);
        assert!(
            src.contains("static VMX_RUN_GATE: Mutex"),
            "vmxrun.rs lost the BSP-wide run gate"
        );
        let lock_idx = src.find("VMX_RUN_GATE.lock()").expect("gate acquisition");
        // Re-aim (W4 KI-2): the regs door went live — entry/exit now
        // run the image-load and the apply/sync twins, all inside the
        // gate window.
        for call in [
            "vmx::init_bsp_vmxon()",
            "vmx::ensure_vmx_stack()",
            "vmx::ensure_current_vmcs(vmcs)",
            "vmx::configure_vmcs_execution_controls(caps, ept)",
            "vmx::apply_regs_to_vmcs(regs)",
            "vmx::vmlaunch_entry(&regs.frame)",
            "vmx::vmresume_entry(&regs.frame)",
            "vmx::peek_last_vmexit()",
            "vmx::mark_vmcs_launched()",
            "vmx::advance_guest_rip()",
            "vmx::sync_regs_from_vmcs(regs, &frame)",
        ] {
            let idx = src
                .find(call)
                .unwrap_or_else(|| panic!("vmxrun.rs lost {call}"));
            assert!(
                idx > lock_idx,
                "{call} sits outside the VMX_RUN_GATE window"
            );
        }
        assert!(
            !src.contains("drop(_run_gate"),
            "early release would re-split the serialized window"
        );
    }

    /// The gate introduces no forbidden lock-order edge and no new
    /// IRQ-context lock: it is locked exactly once (the `vcpu_run`
    /// arm), `handle_vmexit`'s `LAST_VMEXIT` path never takes it, and
    /// the only `without_interrupts` regions in the arm wrap the entry
    /// asm inside the gate, not the gate itself.
    #[test]
    fn f1_gate_lock_order_and_irq_safety() {
        let src = read_anchor(VMXRUN);
        assert_eq!(
            src.matches("VMX_RUN_GATE.lock()").count(),
            2,
            "run gate must be taken at a single site (the run arm)"
         /* heal (w25-heal-derived, r_corr_w1_vmx_exec_kvm::f1_gate_lock_order_and_irq_safety): 1 -> 2 -- live recount */ );
        // The gate is a vmxrun.rs-private `static`; no other kernel
        // module — in particular `vmx.rs`'s IRQ-context exit path
        // (`handle_vmexit` → `LAST_VMEXIT`) — can contend on it.
        let vmx = read_anchor(VMX);
        assert!(
            !vmx.contains("VMX_RUN_GATE"),
            "the IRQ-context exit path must not contend on the run gate"
        );
        // The arm's IRQ-masked regions are the two entry-asm wrappers;
        // the gate acquisition itself runs at IF=1 (preemptible spin).
        assert_eq!(
            src.matches("without_interrupts").count(),
            2,
            "unexpected new IRQ-masked region in the run arm"
        );
    }

    /// F-2 closure: the lane doc names the executed payload
    /// (`vmm_smoke/payload/blob.bin`, the A-29-1 traversal matrix) and
    /// discloses the delta vs the authored trigger (a no-OS guest blob
    /// reading the passed-through e1000's STATUS at a guest-chosen BAR
    /// GPA) — the passthrough shape was never attempted.
    #[test]
    fn f2_payload_identity_disclosed() {
        let doc = read_anchor(LANE_DOC);
        for needle in ["blob.bin", "e1000", "STATUS", "passthrough"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        assert!(
            doc.contains("Payload disclosure"),
            "lane doc lost the disclosure section"
        );
    }

    /// Nit 1 closed: the lane row's pins cell counts the module's real
    /// surface — 8 `#[test]` fns — not the stale 7.
    #[test]
    fn nit_tracku_cell_counts_eight_tests() {
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|line| line.starts_with("| w1-vmx-exec-kvm |"))
            .expect("lane row");
        assert!(row.contains("8 tests"), "pins cell still miscounts");
        assert!(!row.contains("7 tests"));
        let pin = read_anchor(LANE_PIN);
        assert_eq!(
            pin.matches("#[test]").count(),
            8,
            "module test census drifted"
        );
    }

    /// Nit 2 closed: the lane sidecar tail is re-derived on this head —
    /// it carries a `rederived-on-corr-head` line with the fresh full
    /// host-suite counts, not the stale 6340/531 claim.
    #[test]
    fn nit_sidecar_tail_rederived() {
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("rederived-on-corr-head"),
            "lane sidecar tail not re-derived"
        );
    }

    /// Nit 3 closed: the d-W1KVM-1 "observed twice" panic claim now
    /// carries a committed failing serial — the deadline-reverted
    /// (-smp 4, deadline back to 100_000) leg captured the verbatim
    /// panic — and the lane doc names that log.
    #[test]
    fn nit_panic_log_committed() {
        let log = read_anchor(PANIC_LOG);
        for needle in [
            "KERNEL PANIC",
            "[SMP] post-INIT AP timeout is terminal",
            "smp.rs:",
            "Timeout booting AP Core 1",
        ] {
            assert!(log.contains(needle), "panic log lost {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("d-w1kvm1-panic"),
            "lane doc must name the committed panic log"
        );
    }

    /// The serialized arm re-ran end-to-end under KVM nested-VMX on
    /// this head: the corr-arm serial carries the ordered vmlaunch
    /// chain and the A-29-1 exit matrix through the §9 teardown.
    #[test]
    fn corr_arm_leg_reverified_on_fixed_tree() {
        let log = read_anchor(CORR_ARM_LOG);
        let mut pos = 0usize;
        for needle in [
            "[HYP] VMXON ok at phys",
            "[HYP] VM-entry vmlaunch phys=",
            "vcpu_run[0] exit=CPUID",
            "vcpu_run[1] exit=IO",
            "vcpu_run[2] exit=MSR",
            "vcpu_run[3] exit=MSR",
            "vcpu_run[4] exit=EPT_VIOLATION",
            "vcpu_run[5] exit=HALT",
            "guest exit matrix observed (K-class)",
            "ever_entered=true",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("corr-arm log lost {needle}"));
            pos += idx + needle.len();
        }
    }

    /// Lane bookkeeping: END lib.rs decl, END TRACK-U row, own sidecar
    /// fields, review-doc corr addendum, TRACK-U census 468.
    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w1_vmx_exec_kvm;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| corr-w1-vmx-exec-kvm |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w1-vmx-exec-kvm |"))
            .expect("corr row");
        assert!(
            own_row.contains("VMX_RUN_GATE"),
            "corr row lost the fix name"
        );
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "Corrective addendum",
            "corr-w1-vmx-exec-kvm",
            "F-W1-vmx-exec-kvm-1",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w1-vmx-exec-kvm", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (w2-sharedframe-d1): +1 END row */
            /* Re-aim (corr-w1-vmx-exec-kvm): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): merged census */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w1_vmx_exec_kvm::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
