//! W1 linux-guest-kvm — pins for the KI-2 carrier lane: the authored
//! `--linux-guest-carrier` mode + K-Intel vendor arm on
//! `tools/run-qemu-linux-kvm.sh`, the lane doc's per-leg verdicts
//! (executed KVM-Intel legs verbatim; the `/init` leg and the KI-2
//! carried roster recorded `authored-run-ready-parked` — never a
//! fabricated serial), the committed evidence logs, and the VMX
//! run-arm's typed refusal that bounds every carried leg.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const RUNNER: &str = "tools/run-qemu-linux-kvm.sh";
    const DOC: &str = "docs/tracku/W1_LINUX_GUEST_KVM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/linux-guest-kvm.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const VM: &str = "kernel/src/vm.rs";
    const INIT_SRC: &str = "tools/linux-guest/rootfs-overlay/init";
    const PROBE_LOG: &str = "kernel/logs/kvm-linux-guest/hypervisor-probe.kvm-intel.log";
    const KVSMOKE_LOG: &str = "kernel/logs/kvm-linux-guest/userland-kv-smoke.kvm-intel.log";
    const CARRIER_LOG: &str = "kernel/logs/kvm-linux-guest/linux-guest-carrier.kvm-intel.log";
    const CARRIER_TCG_LOG: &str = "kernel/logs/kvm-linux-guest/linux-guest-carrier-release.tcg.log";
    const BUILD_LOG: &str = "kernel/logs/kvm-linux-guest/build-run.log";

    /// The carrier mode + vendor arm keep the authored shapes: Intel
    /// `-cpu host` (the K-Intel launch block), the AMD flag set kept
    /// verbatim, and the §3 staging member list.
    #[test]
    fn carrier_mode_and_vendor_arm_are_authored() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "--linux-guest-carrier)",
            "mode=\"linux-guest-carrier\"",
            "--vendor)",
            "auto|amd|intel",
            "\"host,+nx,+xsave,+svm,+npt,+nrip-save\"",
            "-cpu host)",
            "kvm_intel nested",
            "vmm_smoke.elf bzImage initramfs.cpio",
            "r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(runner.contains(needle), "runner missing {needle}");
        }
    }

    /// The run-arm floor every KI-2 leg sits behind: the VMX vcpu_run
    /// arm is a typed refusal, host-gated — this pin is the H-class
    /// record of the arm caveat that parks the boot-to-/init leg.
    #[test]
    fn vmx_run_arm_is_the_typed_refusal() {
        let vm = read_anchor(VM);
        assert!(vm.contains("VMX vmlaunch is host-gated in A3"));
        assert!(vm.contains("VcpuBackendState::Vmx"));
        // the authored /init marker string the terminal leg targets
        let init = read_anchor(INIT_SRC);
        assert!(init.contains("veridian-ldd guest: /init reached (tools/linux-guest r38-6)"));
    }

    /// The doc records each carried leg's own verdict — parked legs
    /// say so verbatim, and the executed legs carry their evidence
    /// classes (KVM-Intel / TCG / H), never a rolled-up claim.
    #[test]
    fn doc_records_per_leg_verdicts_and_classes() {
        let doc = read_anchor(DOC);
        for needle in [
            "authored-run-ready-parked",
            "veridian-ldd guest: /init reached (tools/linux-guest r38-6)",
            "VMX vmlaunch is host-gated in A3",
            "KV-U-1",
            "post-INIT AP timeout is terminal",
            "IntelVmx",
            "[vmm_smoke] vm_create OK backend=SVM",
            "VCPU_RUN refused",
            "38-K-2",
            "33-K1",
            "39-K-5",
            "32-K1",
            "staging demand 405 exceeds declared span",
        ] {
            assert!(doc.contains(needle), "doc missing {needle}");
        }
    }

    /// The committed evidence logs carry the actual markers the doc
    /// cites: the KVM-Intel probe pass, the ring-3 stall record, the
    /// carrier AP-timeout, the full TCG carrier serial, and the
    /// buildroot validation tail.
    #[test]
    fn committed_logs_carry_the_cited_markers() {
        let probe = read_anchor(PROBE_LOG);
        assert!(probe.contains("[HYP] probe complete: HypervisorCapabilities { backend: IntelVmx"));
        assert!(probe.contains("unrestricted_guest=true"));
        let kv = read_anchor(KVSMOKE_LOG);
        assert!(kv.contains("[SCHED] Scheduler started"));
        assert!(kv.contains("userland kv smoke did not complete"));
        let carrier = read_anchor(CARRIER_LOG);
        assert!(carrier.contains("[SMP] post-INIT AP timeout is terminal"));
        let tcg = read_anchor(CARRIER_TCG_LOG);
        for needle in [
            "[vmm_smoke] vm_create OK backend=SVM",
            "[VMM] VCPU_RUN refused: nrips",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
            "SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4",
        ] {
            assert!(tcg.contains(needle), "tcg carrier log missing {needle}");
        }
        let build = read_anchor(BUILD_LOG);
        for needle in [
            "[LDD-GUEST] expected outputs",
            "boot_flag=0xaa55",
            "magic=HdrS",
            "/init + busybox + usr/bin/vsock-probe",
        ] {
            assert!(build.contains(needle), "build log missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own sidecar
    /// fields, census hatch — the same shape as corr2/echo-gate-defaults.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| linux-guest-kvm |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_w1_linux_guest_kvm\","));
        assert!(lib.contains("\"| linux-guest-kvm |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w1_linux_guest_kvm;" || successor_admits(last_mod));
        assert!(successor_admits("pub mod r_w1_linux_guest_kvm;"));
        assert!(successor_admits("| linux-guest-kvm |"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w1-linux-guest-kvm", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_w1_linux_guest_kvm::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
