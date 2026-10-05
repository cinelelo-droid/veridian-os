//! Phase 30.6 (p30/f-sweep): Vm-family door sweep + K-readiness +
//! carries + status tails.  The behavioral half pins §9.5 currency
//! cleanliness on the production objects — refused RUN entries and
//! refused lifecycle ops write NO records (the P29-R5 pin extended to
//! the whole door family; the TCG leg is `tools/run-r30-6-tcg.sh`,
//! evidence `kernel/logs/r30-6/`) — and §9 teardown rank order of a
//! never-entered Vm family (`Vcpu → Vm → GuestMemory`, zero quarantine
//! on ModelOnly).  The structural half pins the run-ready K record
//! (`kernel/logs/r30-k/NOTES.md`), the PLAN-PHASE30 carries sweep, the
//! `docs/ring0` status tails, and the ABI rows 71/73 allocation.

#[cfg(test)]
mod tests {
    use core::sync::atomic::Ordering;

    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::source_pins::read_anchor;
    use crate::vm::{
        self, GmemBackendState, VmBackendState, VmmBackend, VmmError, VcpuRunState,
    };

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    use crate::platform::device_tree::AuthorityGrantClass;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root, destination)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    /// Set up a Vm + vCPU + derived GuestMemory through the production
    /// cap path.  Returns `(vm_id, vcpu_id, gmem_id, vm_cptr,
    /// vcpu_cptr, gmem_cptr)`; slot layout: 4 = authority, 5 = vm cap,
    /// 7 = vcpu cap, 8 = gmem cap.
    fn model_vm_family(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> (u64, u64, u64, u64, u64, u64) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        let _ = space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(4),
                2,
                5,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("model vm create");
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let vm_id = space.test_slot_cap(destination, 5).unwrap().object_ref;
        let vcpu_id = space.test_slot_cap(destination, 7).unwrap().object_ref;
        let gmem_id = space.test_slot_cap(destination, 8).unwrap().object_ref;
        (vm_id, vcpu_id, gmem_id, dest_cptr(5), dest_cptr(7), dest_cptr(8))
    }

    fn run_cpu_mask(space: &CapabilitySpace, vm_id: u64) -> u64 {
        space
            .vm_object(vm_id)
            .unwrap()
            .run_cpu_mask
            .load(Ordering::Relaxed)
    }

    fn flush_cpu_mask(space: &CapabilitySpace, gmem_id: u64) -> u64 {
        space
            .gmem_object(gmem_id)
            .unwrap()
            .flush_cpu_mask
            .load(Ordering::Relaxed)
    }

    // ── §9.5: refused ops write NO currency records ──────────────────
    //
    // TCG evidence (`kernel/logs/r30-6/r30-6-tcg.log`): the nrips
    // refusal fires inside `svm_vcpu_run` → `VcpuObject::run`'s
    // `result.is_ok()` gate skips `last_cpu`/`ever_entered`/
    // `record_run_cpu` — serial shows the teardown masks at `0x0`.
    // The host pin runs the same gate through the in-run refusal that
    // ModelOnly can express (`Entered` → `VcpuNotParked`) plus the
    // wrong-cap-type lifecycle refusals the sweep drives.
    #[test]
    fn refused_run_and_lifecycle_ops_write_no_currency_records() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, vcpu_id, gmem_id, vm_cptr, vcpu_cptr, _gmem_cptr) =
            model_vm_family(&mut space, root, destination);

        // Refused RUN: a vcpu latched Entered refuses the entry with
        // VcpuNotParked — the same `result.is_ok()` gate that swallows
        // the TCG nrips refusal then skips every currency write.
        let vm_ptr = space.vm_object_mut(vm_id).unwrap() as *mut _;
        let gmem_ptr = space.gmem_object_mut(gmem_id).unwrap() as *mut _;
        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            vcpu.latch.lock().run_state = VcpuRunState::Entered { cpu: 0, runner: 0 };
        }
        let vcpu_ptr = space.vcpu_object_mut(vcpu_id).unwrap() as *mut _;
        let exit = unsafe { vm::VcpuObject::run(vcpu_ptr, vm_ptr, gmem_ptr, 0, 0) };
        assert!(matches!(exit, Err(VmmError::VcpuNotParked)));

        // Refused lifecycle ops on wrong-typed caps (the sweep legs).
        assert!(space.vcpu_pause(crate::cnode_h(&*space, root), vm_cptr).is_err());
        assert!(space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vcpu_cptr, 0x40)
            .is_err());

        // Accepted non-run ops also write no §9.5 currency — they stage
        // state for the next entry, nothing more.
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 0x40)
            .expect("inject on the vm cap");
        space
            .vcpu_pause(crate::cnode_h(&*space, root), vcpu_cptr)
            .expect("pause on the vcpu cap");
        assert_eq!(
            space.vm_object(vm_id).unwrap().irq_injection.pending_vector,
            Some(0x40),
            "the vm-level pending vector is staged"
        );
        assert_eq!(
            space.vcpu_object(vcpu_id).unwrap().staged_inject,
            Some(0x40),
            "ModelOnly stages the vector on the vcpu"
        );
        assert!(space.vcpu_object(vcpu_id).unwrap().pause_pending);

        // The currency records are all still zero.
        let vcpu = space.vcpu_object(vcpu_id).unwrap();
        assert_eq!(vcpu.last_cpu, None);
        assert!(!vcpu.ever_entered);
        assert_eq!(run_cpu_mask(&space, vm_id), 0);
        assert_eq!(flush_cpu_mask(&space, gmem_id), 0);
    }

    /// Source pin: `VcpuObject::run` only writes the currency records
    /// inside the `result.is_ok()` gate — a refused or unsupported arm
    /// must not fabricate currency that `detach()` would read as live.
    #[test]
    fn currency_records_stay_behind_the_is_ok_gate() {
        let vm = read_anchor("kernel/src/vm.rs");
        let gate = vm
            .find("if result.is_ok() && completed_guest_exit {")
            .expect("is_ok gate missing"); // Re-aim (corr-ext-smp-pins): guest-apic-bus added the completed_guest_exit conjunct at vm.rs:2241
        let block = &vm[gate..];
        // Re-aim (sweep-w13): corr-w10 reported_exception match inside the gate pushed the
        // currency records to +708/+758/+807 — window through the gate's closing `}`.
        let end = block.find("\n        }\n").map_or(block.len(), |i| i + 12);
        let block = &block[..end];
        for needle in [
            "(*vcpu).last_cpu = Some(cpu);",
            "(*vcpu).ever_entered = true;",
            "record_run_cpu(&*vm, &*gmem, cpu);",
        ] {
            assert!(
                block.contains(needle),
                "currency record `{needle}` escaped the is_ok gate"
            );
        }
    }

    // ── §9: teardown of a never-entered Vm family ────────────────────
    //
    // TCG evidence: `[TEARDOWN] vCPU 1 freed ever_entered=false` →
    // `Vm 1 freed run_cpu_mask=0x0` → `GuestMemory 1 flush_cpu_mask=0x0`
    // → the host-gated SVM quarantine.  On ModelOnly the gmem flush
    // succeeds, so the host pin asserts zero quarantine + rank order.
    #[test]
    fn never_entered_vm_family_teardown_frees_in_rank_order() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, vcpu_id, gmem_id, _vm, _vcpu, _gmem) =
            model_vm_family(&mut space, root, destination);

        let report = space.destroy_cspace(root).expect("destroy vm family");
        assert_eq!(report.vcpus_freed, 1, "vCPU freed at rank ≤ 2");
        assert_eq!(report.vms_freed, 1, "Vm freed at rank 2");
        assert_eq!(report.gmems_freed, 1, "GuestMemory freed at rank 4");
        assert_eq!(
            report.quarantined, 0,
            "ModelOnly gmem teardown is not host-gated — nothing quarantines"
        );

        let pos = |t: CapType| {
            report
                .events
                .iter()
                .position(|(ct, _, _)| *ct == t)
                .unwrap_or_else(|| panic!("{t:?} was not freed"))
        };
        assert!(
            pos(CapType::Vcpu) < pos(CapType::Vm)
                && pos(CapType::Vm) < pos(CapType::GuestMemory),
            "teardown must observe Vcpu → Vm → GuestMemory: {:?}",
            report.events
        );

        assert!(space.vcpu_object(vcpu_id).is_none());
        assert!(space.vm_object(vm_id).is_none());
        assert!(space.gmem_object(gmem_id).is_none());
    }

    // ── structural: the r30-k record names each parked leg ──────────
    #[test]
    fn r30_k_notes_names_each_parked_leg_with_invocation_and_destination() {
        let notes = read_anchor("kernel/logs/r30-k/NOTES.md");
        for needle in [
            "K-pending",
            "### K-1",
            "### K-2",
            "### K-3",
            "### K-4",
            "### K-5",
            // invocation shape: the r30-6 runner + KVM profile + log dest
            "run-r30-6-tcg.sh",
            "run-r30-k-kvm.sh",
            "-accel kvm",
            "+nrip-save",
            "kernel/logs/r30-k/r30-k-kvm.log",
            // the DQ-29-1 bound carried verbatim
            "MissingCapability(\"nrips\")",
            // the A-29-1 full-traversal variant now answerable via row 71
            "Cpuid→Io→Msr→Msr→Npf→Halt",
            // the F-29-06 gate pin
            "guest exit matrix observed",
            "guest exits all-UNKNOWN",
            // §9.5 extension + the F-22-9 discharge
            "SYS_VM_INJECT_INTERRUPT",
            "**yes — landed at 30.6**",
        ] {
            assert!(
                notes.contains(needle),
                "r30-k/NOTES.md missing `{needle}`"
            );
        }
    }

    // ── structural: the carries sweep is recorded ───────────────────
    #[test]
    fn carries_sweep_records_f_30_05_dispositions_and_sweep_rows() {
        let plan = read_anchor("PLAN-PHASE30.md");
        for needle in [
            "F-30-05-1",
            "F-30-05-2",
            "F-30-05-3",
            "F-30-05-4",
            "F-30-05-5",
            "F-30-06-1",
            "Swept at 30.6",
            "**Done at 30.6** — `kernel/logs/r30-k/NOTES.md`",
            "**Corrected at 30.6**",
        ] {
            assert!(
                plan.contains(needle),
                "PLAN-PHASE30.md carries sweep missing `{needle}`"
            );
        }
    }

    // ── structural: status tails landed ─────────────────────────────
    #[test]
    fn status_tails_record_phase_29_closure_and_phase_30_direction() {
        let roadmap = read_anchor("docs/ring0/RING0_ROADMAP.md");
        for needle in [
            "Phase-29 close-out and Phase-30 direction",
            "Phase 29 — the LDD pivot: CLOSED",
            "Phase 30 — the pre-K contract+mechanism phase",
            "SYS_VCPU_REGS",
            "SYS_GMEM_MAP_RANGE",
        ] {
            assert!(
                roadmap.contains(needle),
                "RING0_ROADMAP.md missing `{needle}`"
            );
        }

        let state = read_anchor("docs/ring0/HYPERVISOR_STATE.md");
        for needle in [
            "Phase-30 status note",
            "SYS_VCPU_REGS",
            "SYS_GMEM_MAP_RANGE",
            // the SVM runtime rows stay host-gated verbatim
            "host-gated (K)",
            "VMX rows unchanged",
        ] {
            assert!(
                state.contains(needle),
                "HYPERVISOR_STATE.md missing `{needle}`"
            );
        }
    }

    // ── structural: ABI rows 71/73 recorded as allocated ────────────
    #[test]
    fn abi_contract_records_rows_71_and_73_allocated() {
        let contract = read_anchor("docs/ring0/R0_E1_RING3_ABI_CONTRACT.md");
        assert!(
            !contract.contains("| 71–79 | reserved"),
            "the reserved span must be split now that 71/73 are allocated"
        );
        for needle in [
            "| 71 | `SYS_VCPU_REGS` (**ALLOCATED** — A-29-1, Phase 30.1)",
            "| 73 | `SYS_GMEM_MAP_RANGE` (**ALLOCATED** — A-30-2, Phase 30.2)",
            // Phase 32.1 (p32/1-doors): rows 74/75 allocated by A-32-1/
            // A-32-4 — the reserved span narrowed to 76–79.
            "| 74 | `SYS_GMEM_MAP_IOMEM` (**ALLOCATED** — A-32-1, Phase 32.1)",
            "| 75 | `SYS_DEVICE_CFG` (**ALLOCATED** — A-32-4, Phase 32.1)",
            // Phase 36 (36.1/36.3): rows 76/77 allocated by A-36-1/
            // A-36-2 — the reserved span narrowed to 78–79.
            "| 76 | `SYS_VCPU_KICK` (**ALLOCATED** — A-36-1, Phase 36.1)",
            "| 77 | `SYS_INTERRUPT_MSI_BIND` (**ALLOCATED** — A-36-2, Phase 36.3)",
            "| 78 | `SYS_SHAREDFRAME_PROTECT` (**ALLOCATED** — A-D1-4)", /* Re-aim (w3-sharedframe-protect): row 78 armed — reserved span narrows to 79 */
            "| 79 | reserved",
        ] {
            assert!(
                contract.contains(needle),
                "ABI contract missing `{needle}`"
            );
        }
    }

    // ── structural: the sweep runner carries the new legs ───────────
    #[test]
    fn r30_6_runner_carries_the_door_sweep_chain() {
        let runner = read_anchor("tools/run-r30-6-tcg.sh");
        for needle in [
            "vm_inject_interrupt accepted",
            "refused on non-vm",
            "vcpu paused",
            "vcpu_pause refused on non-vcpu",
            "window cnode revoked",
            "TEARDOWN",
        ] {
            assert!(
                runner.contains(needle),
                "run-r30-6-tcg.sh missing `{needle}`"
            );
        }
    }
}
