//! Pins for lane `feat/w2-vcpu-sregs-72` — the A-30-1 `SYS_VCPU_SREGS`
//! door (row 72) armed at DQ-31-3's first K-capable phase. The lane
//! consumes the named-not-consumed slot: `SYS_DEVICE_RESERVED_72`
//! leaves the reserved alternation (`72|78|79` → `78|79`) and a real
//! dispatch arm adjoins `space.vcpu_sregs`. The sreg-id space is the
//! closed-extensible append at `VCPU_REG_END` (19–58 + `VCPU_SREG_END`
//! 59) the freeze doc already recorded — row 71's ids are unrenumbered.
//!
//! Evidence class: **KVM-Intel** — `tools/run-w2-sregs-kvm.sh` booted
//! the kernel under QEMU-KVM nested-VMX (`-accel kvm -cpu
//! host,+nx,+xsave,+vmx`) and a real `vmlaunch` carried the
//! door-authored segment block: `DS.base=0x4000` written pre-entry
//! steered the blob's `mov ax,[0x2000]` EPT violation to GPA `0x6000`
//! (`vcpu_run[4] exit=EPT_VIOLATION p0=0x6000`), proven by the
//! committed serial at `kernel/logs/kvm-sregs-72/`. The §8 amendment
//! gate ran: `docs/ring0/decisions/A-30-1-VCPU-SREGS.md` + §13 row
//! `a-30-1` + manifest re-baked.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
    const SMOKE_RS: &str = "vmm_smoke/src/main.rs";
    const RUNNER: &str = "tools/run-w2-sregs-kvm.sh";
    const LANE_DOC: &str = "docs/tracku/W2_VCPU_SREGS_72.md";
    const DECISION: &str = "docs/ring0/decisions/A-30-1-VCPU-SREGS.md";
    const EXEC_LOG: &str = "kernel/logs/kvm-sregs-72/sregs-exec/logs/w2-sregs-kvm.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/w2-vcpu-sregs-72.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Twin parity: both ABI files carry the same door consts — the
    /// row number, both op codes, the 40-id sreg block bounded by
    /// `VCPU_SREG_END`, and `VCPU_REG_END` untouched at 19.
    #[test]
    fn abi_twins_carry_the_door_and_the_appended_space() {
        for f in [SHARED_ABI, KERNEL_ABI] {
            let src = read_anchor(f);
            for needle in [
                "SYS_VCPU_SREGS: u64 = 72",
                "SYS_DEVICE_RESERVED_72: u64 = 72",
                "VCPU_SREGS_OP_READ: u64 = 0",
                "VCPU_SREGS_OP_WRITE: u64 = 1",
                "VCPU_SREG_ES_SEL: u64 = 19",
                "VCPU_SREG_TR_AR: u64 = 50",
                "VCPU_SREG_GDTR_BASE: u64 = 51",
                "VCPU_SREG_IDTR_LIMIT: u64 = 54",
                "VCPU_SREG_CR0: u64 = 55",
                "VCPU_SREG_EFER: u64 = 58",
                "VCPU_SREG_END: u64 = 59",
                "VCPU_REG_END: u64 = 19",
            ] {
                assert!(src.contains(needle), "{f} missing {needle}");
            }
        }
    }

    /// Dispatch: the `SYS_VCPU_SREGS` arm hands the row-71 register
    /// shape to `space.vcpu_sregs`, and the reserved alternation is
    /// re-aimed (72 consumed out of it; 78|79 keep the typed refusal).
    #[test]
    fn dispatch_arm_adjoined_and_reserved_alternation_re_aimed() {
        let src = read_anchor(MOD_RS);
        assert!(src.contains("crate::syscall::abi::SYS_VCPU_SREGS =>"));
        let arm = src
            .find("crate::syscall::abi::SYS_VCPU_SREGS =>")
            .expect("sregs arm");
        let window = &src[arm..arm + 1600];
        assert!(window
            .contains("space.vcpu_sregs(caller_root, frame.rdi, frame.rsi, frame.rdx, frame.r10)"));
        assert!(
            !src.contains("crate::syscall::abi::SYS_DEVICE_RESERVED_78 =>")
                && !src.contains("crate::syscall::abi::SYS_DEVICE_RESERVED_79 =>")
        );
        let reserved = src
            .find("crate::syscall::abi::SYS_DMA_RESERVED_67")
            .expect("reserved alternation");
        let rwin = &src[reserved..reserved + 1500];
        assert!(rwin.contains("Re-aim (A-30-1)"));
    }

    /// The door's invariants: Vcpu+WRITE + CDT + latch, the parked /
    /// non-dying refusal classes, the READ/WRITE op map, and the
    /// bounded sreg-id range — plus the three backend dispatch arms.
    #[test]
    fn door_gates_and_backend_dispatch() {
        let space = read_anchor(SPACE_RS);
        let decl = space
            .find("pub(crate) fn vcpu_sregs(")
            .expect("vcpu_sregs door");
        let win = &space[decl..decl + 3000];
        for needle in ["VcpuDying", "VcpuNotParked", "vm::VcpuObject::sregs"] {
            assert!(win.contains(needle), "space door missing {needle}");
        }
        let vm = read_anchor(VM_RS);
        for needle in [
            "pub struct VcpuSregImage",
            "VCPU_SREG_IMAGE_LEN",
            "pub enum VcpuSreg",
            "fn sregs(",
            "fn sreg_read(",
            "fn sreg_write(",
            "VcpuBackendState::ModelOnly",
            "VcpuBackendState::Vmx",
            "VcpuBackendState::Svm",
            "VCPU_SREGS_OP_READ | a::VCPU_SREGS_OP_WRITE",
            "VcpuSreg::from_u64",
        ] {
            assert!(vm.contains(needle), "vm.rs missing {needle}");
        }
    }

    /// VMX guest-state verification: the image index → VMCS field
    /// encoding map is pinned verbatim for the door's reach — the
    /// selector/base/limit/access-rights blocks, GDTR/IDTR, and the
    /// control fields — plus first-entry full-image apply, dirty-only
    /// resume apply, and post-exit sync.
    #[test]
    fn vmx_field_encodings_and_apply_sync_invariants() {
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "SREG_VMCS_FIELDS: [u64; crate::vm::VCPU_SREG_IMAGE_LEN] = ",
            "VMCS_GUEST_ES_SELECTOR",
            "VMCS_GUEST_CS_BASE",
            "VMCS_GUEST_DS_LIMIT",
            "VMCS_GUEST_FS_AR",
            "VMCS_GUEST_GS_AR",
            "VMCS_GUEST_LDTR_AR",
            "VMCS_GUEST_TR_AR",
            "VMCS_GUEST_GDTR_BASE",
            "VMCS_GUEST_IDTR_BASE",
            "VMCS_GUEST_CR0",
            "VMCS_GUEST_CR3",
            "VMCS_GUEST_CR4",
            "VMCS_GUEST_EFER",
            "fn sreg_effective(",
            "fn sregs_real_mode_seed(",
            "fn apply_sregs_to_vmcs(",
            "fn sync_sregs_from_vmcs(",
            "fn configure_vmcs_guest_state(",
        ] {
            assert!(vmx.contains(needle), "vmx.rs missing {needle}");
        }
        let vmxrun = read_anchor(VMXRUN_RS);
        for needle in [
            "configure_vmcs_guest_state(&mut vmcs.sregs)",
            "vmcs guest sregs:",
            "door fields applied",
            "sync_sregs_from_vmcs",
            "apply_sregs_to_vmcs",
        ] {
            assert!(vmxrun.contains(needle), "vmxrun.rs missing {needle}");
        }
        let svm = read_anchor(SVM_RS);
        for needle in [
            "fn sreg_read(",
            "fn sreg_write(",
            "ar_to_attrib",
            "attrib_to_ar",
        ] {
            assert!(svm.contains(needle), "svm.rs missing {needle}");
        }
    }

    /// The libveridian wrapper carries the row-72 wire shape (syscall
    /// number, op in RSI, id/value-out in RDX, value-in in R10).
    #[test]
    fn libveridian_wrapper_shape() {
        let lib = read_anchor(LIBVERIDIAN);
        let decl = lib.find("fn vcpu_sregs(").expect("vcpu_sregs wrapper");
        let win = &lib[decl..decl + 1600];
        for needle in [
            "SYS_VCPU_SREGS",
            "inout(\"rdx\") sreg_id",
            "inout(\"r10\") value",
            "inout(\"rax\")",
        ] {
            assert!(win.contains(needle), "wrapper missing {needle}");
        }
        assert!(lib.contains("fn vcpu_sreg_read("));
        assert!(lib.contains("fn vcpu_sreg_write("));
    }

    /// vmm_smoke's door legs are the authored program — the writes,
    /// the read-backs, and the three typed refusals — and the run loop
    /// reports the steered fault GPA.
    #[test]
    fn vmm_smoke_door_legs_and_gpa_report() {
        let smoke = read_anchor(SMOKE_RS);
        for needle in [
            "vcpu_sregs cs.ar=",
            "(VCPU_SREG_DS_BASE, 0x4000u64)",
            "(VCPU_SREG_GDTR_BASE, 0x1200u64)",
            "(VCPU_SREG_IDTR_LIMIT, 0x7ffu64)",
            "(VCPU_SREG_SS_BASE, 0x8000u64)",
            "(VCPU_SREG_CR3, 0x0u64)",
            "(VCPU_SREG_DS_BASE, \"ds.base\")",
            "vcpu_sregs unallocated sreg refused",
            "vcpu_sregs row-71 id refused",
            "vcpu_sregs unallocated op refused",
            "(VCPU_SREG_DS_BASE, \"post ds.base\")",
            "(VCPU_SREG_CS_AR, \"post cs.ar\")",
            "(VCPU_SREG_CR0, \"post cr0\")",
            "(VCPU_SREG_LDTR_AR, \"post ldtr.ar\")",
            "door-authored ds.base shifted paging-violation gpa",
        ] {
            assert!(smoke.contains(needle), "vmm_smoke missing {needle}");
        }
        assert!(smoke.contains("VCPU_SREG_DS_BASE"));
        assert!(smoke.contains("VCPU_SREGS_OP_WRITE"));
    }

    /// Committed serial (KVM-Intel): the ordered chain — door legs,
    /// the VMX arm markers, the first-entry apply line, the exit
    /// matrix with the steered `p0=0x6000`, the shifted-gpa verdict,
    /// post-exit synced reads, kick legs, teardown.
    #[test]
    fn exec_log_carries_sregs_chain_in_order() {
        let log = read_anchor(EXEC_LOG);
        let mut pos = 0usize;
        for needle in [
            "[vmm_smoke] vcpu_sregs cs.ar=",
            "[vmm_smoke] vcpu_sregs ds.base=0x4000",
            "[vmm_smoke] vcpu_sregs gdtr.base=0x1200",
            "[vmm_smoke] vcpu_sregs idtr.limit=0x7ff",
            "[vmm_smoke] vcpu_sregs ss.base=0x8000",
            "[vmm_smoke] vcpu_sregs cr3=0x0",
            "[vmm_smoke] vcpu_sregs unallocated sreg refused",
            "[vmm_smoke] vcpu_sregs row-71 id refused",
            "[vmm_smoke] vcpu_sregs unallocated op refused",
            "[HYP] VMXON ok at phys",
            "[HYP] VMCS guest state ok",
            "[HYP] vmcs guest sregs:",
            "[HYP] VM-entry vmlaunch phys=",
            "[vmm_smoke] vcpu_run[0] exit=CPUID",
            "[vmm_smoke] vcpu_run[4] exit=EPT_VIOLATION p0=0x6000",
            "[vmm_smoke] vcpu_run[5] exit=HALT",
            "[vmm_smoke] guest exit matrix observed (K-class)",
            "[vmm_smoke] door-authored ds.base shifted paging-violation gpa to 0x6000",
            "[vmm_smoke] vcpu_sregs post ds.base=0x4000",
            "[vmm_smoke] vcpu_sregs post cs.ar=",
            "[vmm_smoke] vcpu_sregs post cr0=",
            "[vmm_smoke] vcpu_sregs post ldtr.ar=",
            "[vmm_smoke] kicked run reports KICK (class 16)",
            "[TEARDOWN] vCPU 1 freed ever_entered=true",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
    }

    /// The runner carries the ordered chain and the fail-closed env
    /// probe; the §8 gate artifacts are committed.
    #[test]
    fn runner_and_amendment_artifacts() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "CHAIN_EXEC=(",
            "--run-root",
            "/dev/kvm",
            "nested-VMX",
            "w2-sregs-kvm.log",
        ] {
            assert!(runner.contains(needle), "runner missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["KVM-Intel", "SYS_VCPU_SREGS", "A-30-1", "0x6000"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let decision = read_anchor(DECISION);
        for needle in ["Surface touched", "SYS_VCPU_SREGS", "§8"] {
            assert!(decision.contains(needle), "decision missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own sidecar
    /// fields, TRACK-U census.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w2-vcpu-sregs-72 |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w2_vcpu_sregs_72;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w2-vcpu-sregs-72", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): merged census */ /* this lane's END row */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_w2_vcpu_sregs_72::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
