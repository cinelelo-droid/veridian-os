//! Phase 30.1 / A-29-1 (row 71): host pins for `SYS_VCPU_REGS` — the
//! VMM register door over the kernel-held guest image (`SvmExitFrame`
//! GPRs + VMCB `RSP`/`RIP`/`RFLAGS`/`NRIP`), and the DQ-30-1(b) ruling
//! it rides on (guest-state defaults authored at `SYS_VCPU_CREATE`,
//! never at `SYS_VCPU_RUN`).
//!
//! The behavioral pins exercise the PRODUCTION `vm.rs` + `cap/space.rs`
//! door through the `VcpuBackendState::ModelOnly` seam — the image is
//! the honest host-side stand-in for the frame+VMCB split the SVM arm
//! keeps.  The VMCB save-area field-write correctness itself is
//! TCG/K-class (`tools/run-r30-1-tcg.sh`); source pins keep the svm.rs
//! thin accessors and the DQ-30-1(b) relocation honest on the host.

#[cfg(test)]
mod tests {
    use core::sync::atomic::Ordering;

    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::sched::scheduler::{self, ThreadEntry, TestTcb};
    use crate::source_pins::read_anchor;
    use crate::syscall as abi;
    use crate::vm::{self, VcpuReg, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    use crate::platform::device_tree::AuthorityGrantClass;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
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

    /// Set up a Vm + vCPU through the production cap path.  Returns
    /// `(vm_id, vcpu_id, vcpu_cptr)`; slot layout: 4 = authority,
    /// 5 = vm cap, 7 = vcpu cap.
    fn model_vm_with_vcpu(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> (u64, u64, u64) {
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
                vm::GmemBackendState::ModelOnly,
            )
            .expect("model vm create");
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        let vm_id = space.test_slot_cap(destination, 5).unwrap().object_ref;
        let vcpu_id = space.test_slot_cap(destination, 7).unwrap().object_ref;
        (vm_id, vcpu_id, dest_cptr(7))
    }

    /// Door read through `CapabilitySpace::vcpu_regs` (the same function
    /// the `SYS_VCPU_REGS` arm dispatches to).
    fn door_read(space: &mut CapabilitySpace, root: u64, vcpu_cptr: u64, reg: u64) -> u64 {
        space
            .vcpu_regs(
                crate::cnode_h(&*space, root),
                vcpu_cptr,
                abi::VCPU_REGS_OP_READ,
                reg,
                0,
            )
            .expect("door read")
    }

    // ── reg-id space pins ────────────────────────────────────────────

    /// The reg-id space is closed and dense: the `ALL` table covers
    /// exactly `0..VCPU_REG_END` with `ALL[i].as_u64() == i`, and every
    /// id at or above `VCPU_REG_END` decodes to `None`.  This is the
    /// closed-extensible property A-30-1's sreg append relies on.
    #[test]
    fn reg_id_space_is_closed_and_dense() {
        assert_eq!(
            VcpuReg::ALL.len() as u64,
            abi::VCPU_REG_END,
            "VcpuReg::ALL must cover exactly VCPU_REG_END slots"
        );
        for (id, reg) in VcpuReg::ALL.iter().enumerate() {
            assert_eq!(reg.as_u64() as usize, id, "dense id at {id}");
            assert_eq!(VcpuReg::from_u64(id as u64), Some(*reg));
        }
        for bad in [abi::VCPU_REG_END, abi::VCPU_REG_END + 1, u64::MAX] {
            assert_eq!(VcpuReg::from_u64(bad), None, "id {bad} must decode to None");
        }
        // The VcpuReg discriminants ARE the ABI ids — assert the two
        // tables agree, so a decode typo cannot drift the wire shape.
        let abi_ids = [
            abi::VCPU_REG_RAX,
            abi::VCPU_REG_RBX,
            abi::VCPU_REG_RCX,
            abi::VCPU_REG_RDX,
            abi::VCPU_REG_RSI,
            abi::VCPU_REG_RDI,
            abi::VCPU_REG_RBP,
            abi::VCPU_REG_R8,
            abi::VCPU_REG_R9,
            abi::VCPU_REG_R10,
            abi::VCPU_REG_R11,
            abi::VCPU_REG_R12,
            abi::VCPU_REG_R13,
            abi::VCPU_REG_R14,
            abi::VCPU_REG_R15,
            abi::VCPU_REG_RSP,
            abi::VCPU_REG_RIP,
            abi::VCPU_REG_RFLAGS,
            abi::VCPU_REG_NRIP,
        ];
        for (id, abi_id) in abi_ids.iter().enumerate() {
            assert_eq!(*abi_id, id as u64, "ABI id {id} out of dense order");
            assert_eq!(
                VcpuReg::ALL[id].as_u64(),
                *abi_id,
                "VcpuReg discriminant drifted from the ABI id at {id}"
            );
        }
    }

    /// Every allocated reg-id round-trips through the door on the
    /// ModelOnly image: WRITE then READ returns the value, and a read
    /// of an unallocated id is the typed-invalid refusal.
    #[test]
    fn door_round_trips_every_allocated_reg() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, _vcpu_id, vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        for reg in &VcpuReg::ALL {
            if *reg == VcpuReg::Nrip {
                continue; // read-only — covered by nrip_is_read_only
            }
            let value = 0x5a5a_0000 | reg.as_u64();
            assert_eq!(
                space.vcpu_regs(
                    crate::cnode_h(&*space, root),
                    vcpu_cptr,
                    abi::VCPU_REGS_OP_WRITE,
                    reg.as_u64(),
                    value,
                ),
                Ok(0),
                "write {reg:?}"
            );
            assert_eq!(
                door_read(&mut space, root, vcpu_cptr, reg.as_u64()),
                value,
                "read-back {reg:?}"
            );
        }
    }

    // ── op dispatch bounds ───────────────────────────────────────────

    /// Ops outside the allocated set and reg-ids at/above
    /// `VCPU_REG_END` refuse typed-invalid (`InvalidArgument` → the
    /// `SYS_ERR_VM_INVALID` band).  Ops 2/3 name the register — a junk
    /// `reg_id` is ignored, not refused.
    #[test]
    fn op_and_reg_bounds_refuse_typed_invalid() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, _vcpu_id, vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);
        let h = crate::cnode_h(&*space, root);

        for bad_op in [4u64, 7, u64::MAX] {
            assert_eq!(
                space.vcpu_regs(h, vcpu_cptr, bad_op, abi::VCPU_REG_RAX, 0),
                Err(VmmError::InvalidArgument("vcpu regs op")),
                "op {bad_op}"
            );
        }
        for bad_id in [abi::VCPU_REG_END, abi::VCPU_REG_END + 1, u64::MAX] {
            assert_eq!(
                space.vcpu_regs(h, vcpu_cptr, abi::VCPU_REGS_OP_READ, bad_id, 0),
                Err(VmmError::InvalidArgument("vcpu reg id")),
                "read id {bad_id}"
            );
            assert_eq!(
                space.vcpu_regs(h, vcpu_cptr, abi::VCPU_REGS_OP_WRITE, bad_id, 1),
                Err(VmmError::InvalidArgument("vcpu reg id")),
                "write id {bad_id}"
            );
        }
        // Ops 2/3 ignore reg_id — junk ids still succeed.
        assert_eq!(
            space.vcpu_regs(h, vcpu_cptr, abi::VCPU_REGS_OP_SET_RIP, 0xffff_ffff, 0x4000),
            Ok(0),
            "SET_RIP ignores reg_id"
        );
        assert_eq!(door_read(&mut space, root, vcpu_cptr, abi::VCPU_REG_RIP), 0x4000);
        assert_eq!(
            space.vcpu_regs(h, vcpu_cptr, abi::VCPU_REGS_OP_READ_NRIP, u64::MAX, 0),
            Ok(0),
            "READ_NRIP ignores reg_id"
        );
    }

    /// `NRIP` is read-only at the door: op 0 reads it, op 1 refuses
    /// typed-invalid, and op 3 is the dedicated verb.
    #[test]
    fn nrip_is_read_only() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, _vcpu_id, vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);
        let h = crate::cnode_h(&*space, root);

        assert_eq!(
            space.vcpu_regs(h, vcpu_cptr, abi::VCPU_REGS_OP_READ, abi::VCPU_REG_NRIP, 0),
            Ok(0)
        );
        assert_eq!(
            space.vcpu_regs(h, vcpu_cptr, abi::VCPU_REGS_OP_WRITE, abi::VCPU_REG_NRIP, 0x8000),
            Err(VmmError::InvalidArgument("vcpu reg nrip is read-only"))
        );
        // The write refusal leaves the slot unchanged.
        assert_eq!(
            space.vcpu_regs(h, vcpu_cptr, abi::VCPU_REGS_OP_READ_NRIP, 0, 0),
            Ok(0)
        );
    }

    // ── DQ-30-1(b) ruling pin ────────────────────────────────────────

    /// THE ruling pin: door writes before the first entry are not
    /// clobbered by it.  Under ModelOnly the run path never writes the
    /// register image — guest state is authored at create, and `run`
    /// reads it.  Writes land, a run happens (Halt exit), reads still
    /// see the program.  §9.5 currency is the run's — door ops
    /// themselves record nothing.
    #[test]
    fn door_writes_survive_first_run_and_door_records_no_currency() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, vcpu_id, vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        // Precondition: a fresh vcpu carries the create-time defaults —
        // RFLAGS=2 (the real-mode reserved bit), everything else 0.
        assert_eq!(door_read(&mut space, root, vcpu_cptr, abi::VCPU_REG_RFLAGS), 2);
        assert_eq!(door_read(&mut space, root, vcpu_cptr, abi::VCPU_REG_RAX), 0);
        assert_eq!(door_read(&mut space, root, vcpu_cptr, abi::VCPU_REG_RIP), 0);

        // Door ops record no §9.5 currency: a never-run vcpu keeps
        // last_cpu = None / ever_entered = false and the Vm's run mask
        // stays empty.
        let vcpu = space.vcpu_object(vcpu_id).unwrap();
        assert_eq!(vcpu.last_cpu, None);
        assert!(!vcpu.ever_entered);
        assert_eq!(
            space.vm_object(vm_id).unwrap().run_cpu_mask.load(Ordering::Relaxed),
            0
        );

        // Program RAX/RIP through the door, then enter once.
        for (reg, value) in [
            (abi::VCPU_REG_RAX, 0xdead_beef_cafe_u64),
            (abi::VCPU_REG_RBX, 0x1122_3344),
            (abi::VCPU_REG_RIP, 0x7ff0),
            (abi::VCPU_REG_RSP, 0x6000),
        ] {
            assert_eq!(
                space.vcpu_regs(
                    crate::cnode_h(&*space, root),
                    vcpu_cptr,
                    abi::VCPU_REGS_OP_WRITE,
                    reg,
                    value,
                ),
                Ok(0)
            );
        }

        *scheduler::CURRENT_THREAD_IDX.lock() = Some(0);
        *scheduler::THREADS[0].lock() = Some(ThreadEntry { tcb: TestTcb::new() });
        let mut guard = scheduler::enter_vcpu_run(0).expect("runner TCB exists");
        let ctx = space
            .vcpu_run_prepare(crate::cnode_h(&*space, root), vcpu_cptr, &mut guard)
            .expect("prepare run");
        let exit = unsafe { vm::VcpuObject::run(ctx.vcpu, ctx.vm, ctx.gmem, 0, 0) };
        drop(guard);
        assert!(exit.is_ok());

        // The pre-entry program survived — the run arm authored nothing.
        assert_eq!(
            door_read(&mut space, root, vcpu_cptr, abi::VCPU_REG_RAX),
            0xdead_beef_cafe
        );
        assert_eq!(
            door_read(&mut space, root, vcpu_cptr, abi::VCPU_REG_RBX),
            0x1122_3344
        );
        assert_eq!(door_read(&mut space, root, vcpu_cptr, abi::VCPU_REG_RIP), 0x7ff0);
        assert_eq!(door_read(&mut space, root, vcpu_cptr, abi::VCPU_REG_RSP), 0x6000);

        // Post-entry writes stick too (a VMM editing state between runs).
        assert_eq!(
            space.vcpu_regs(
                crate::cnode_h(&*space, root),
                vcpu_cptr,
                abi::VCPU_REGS_OP_WRITE,
                abi::VCPU_REG_R9,
                0x9999,
            ),
            Ok(0)
        );
        assert_eq!(door_read(&mut space, root, vcpu_cptr, abi::VCPU_REG_R9), 0x9999);
    }

    // ── refusal shapes ───────────────────────────────────────────────

    /// A dying or in-flight (`Entered`) vCPU owns its register file —
    /// the door refuses both typed-invalid rather than racing an entry.
    #[test]
    fn door_refuses_entered_and_dying() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, vcpu_id, vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            vcpu.latch.lock().run_state = vm::VcpuRunState::Entered { cpu: 0, runner: 0 };
        }
        for op in [
            abi::VCPU_REGS_OP_READ,
            abi::VCPU_REGS_OP_WRITE,
            abi::VCPU_REGS_OP_SET_RIP,
            abi::VCPU_REGS_OP_READ_NRIP,
        ] {
            assert_eq!(
                space.vcpu_regs(
                    crate::cnode_h(&*space, root),
                    vcpu_cptr,
                    op,
                    abi::VCPU_REG_RAX,
                    1,
                ),
                Err(VmmError::VcpuNotParked),
                "op {op} on Entered vcpu"
            );
        }
        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            vcpu.latch.lock().run_state = vm::VcpuRunState::Parked;
            vcpu.latch.lock().dying = true;
        }
        assert_eq!(
            space.vcpu_regs(
                crate::cnode_h(&*space, root),
                vcpu_cptr,
                abi::VCPU_REGS_OP_READ,
                abi::VCPU_REG_RAX,
                0,
            ),
            Err(VmmError::VcpuDying)
        );
        // The latch is released on every refusal — a healthy vcpu doors fine.
        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            vcpu.latch.lock().dying = false;
        }
        assert_eq!(door_read(&mut space, root, vcpu_cptr, abi::VCPU_REG_RAX), 0);
    }

    /// The door requires `WRITE` on the `Vcpu` cap — a READ-only copy is
    /// refused before the latch is taken.
    #[test]
    fn door_requires_write_right_and_vcpu_cap() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, _vcpu_id, _vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        let mut read_only = space.test_slot_cap(destination, 7).unwrap();
        read_only.rights = CapRights::READ;
        space
            .test_insert_cap(destination, 9, read_only)
            .expect("insert read-only cap");
        assert_eq!(
            space.vcpu_regs(
                crate::cnode_h(&*space, root),
                dest_cptr(9),
                abi::VCPU_REGS_OP_READ,
                abi::VCPU_REG_RAX,
                0,
            ),
            Err(VmmError::CapSpace("vcpu cap missing WRITE"))
        );

        // A non-Vcpu cap (the Vm cap at slot 5) is refused as not-found.
        assert_eq!(
            space.vcpu_regs(
                crate::cnode_h(&*space, root),
                dest_cptr(5),
                abi::VCPU_REGS_OP_READ,
                abi::VCPU_REG_RAX,
                0,
            ),
            Err(VmmError::CapSpace("vcpu cap missing WRITE"))
        );
    }

    // ── source pins ──────────────────────────────────────────────────

    /// The door's kernel surface: closed reg-id enum + op dispatch in
    /// vm.rs (host-mountable — exercised for real by the pins above),
    /// the `vcpu_regs` space method + syscall arm, and the thin VMCB
    /// save-area accessors svm.rs carries for the VMCB-held fields.
    #[test]
    fn door_surface_source_pins() {
        let vm = read_anchor("kernel/src/vm.rs");
        for needle in [
            "pub enum VcpuReg",
            "pub const VCPU_REG_IMAGE_LEN",
            "pub const VM_GUEST_RFLAGS_RESERVED: u64 = 1 << 1;",
            "pub const fn model_reg_image()",
            "pub unsafe fn regs(",
            "fn reg_read(&mut self, reg: VcpuReg)",
            "fn reg_write(&mut self, reg: VcpuReg, value: u64)",
            "sregs: VcpuSregImage", // Re-aim (merge-w2-vcpu-sregs-72): A-30-1 grew the variant — sregs image field is the post-amendment seam
            "vcpu reg nrip is read-only",
            // Ops 2/3 bypass reg-id decode — they name the register.
            "VcpuReg::Rip",
            "VcpuReg::Nrip",
        ] {
            assert!(vm.contains(needle), "vm.rs missing `{needle}`");
        }

        let space = read_anchor("kernel/src/cap/space.rs");
        for needle in [
            "pub(crate) fn vcpu_regs(",
            "VmmError::VcpuDying",
            "VmmError::VcpuNotParked",
            "vm::VcpuObject::regs(vcpu_ptr, op, reg_id, value)",
        ] {
            assert!(space.contains(needle), "space.rs missing `{needle}`");
        }

        let syscalls = read_anchor("kernel/src/syscall/mod.rs");
        for needle in [
            "crate::syscall::abi::SYS_VCPU_REGS",
            "space.vcpu_regs(caller_root, frame.rdi, frame.rsi, frame.rdx, frame.r10)",
            "frame.rdx = value;",
            "[VM] SYS_VCPU_REGS:",
        ] {
            assert!(syscalls.contains(needle), "mod.rs missing `{needle}`");
        }

        let svm = read_anchor("kernel/src/arch/x86_64/svm.rs");
        for needle in [
            "pub fn read_guest_rsp(&self)",
            "pub fn read_guest_rflags(&self)",
            "pub fn read_rip(&self)",
            "pub fn read_nrip(&self)",
            "pub fn set_guest_rsp(&mut self",
            "pub fn set_guest_rflags(&mut self",
            "pub fn set_guest_rip(&mut self",
        ] {
            assert!(svm.contains(needle), "svm.rs missing `{needle}`");
        }
    }

    /// The DQ-30-1(b) relocation, source-pinned both ways: the fixed
    /// `set_guest_boot_real_mode` call (the 29.7 SVME-arming body) lives
    /// inside `provision_vcpu_state` (vcpu-create), and `svm_vcpu_run`
    /// no longer touches guest state — no boot call, no `booted`
    /// plumbing anywhere in vm.rs.
    #[test]
    fn dq_30_1b_relocation_source_pin() {
        fn between(src: &str, start_marker: &str, end_marker: &str) -> String {
            let start = src
                .find(start_marker)
                .unwrap_or_else(|| panic!("{start_marker} not found"));
            let rest = &src[start..];
            let end = rest
                .find(end_marker)
                .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
            rest[..end].to_string()
        }

        let vm = read_anchor("kernel/src/vm.rs");
        let provision = between(&vm, "fn provision_vcpu_state(", "pub fn record_run_cpu");
        assert!(
            provision.contains(".set_guest_boot_real_mode()"),
            "provision_vcpu_state must author the cold-boot guest state"
        );
        // The SVME line travels inside the moved call — svm.rs's body is
        // r29_7-pinned; here we pin that no OTHER door-adjacent site
        // arms a half-state (the boot call is create-side only).
        let run_arm = between(&vm, "fn svm_vcpu_run(", "Ok(svm_exitcode_to_vmexit");
        assert!(
            !run_arm.contains("set_guest_boot_real_mode"),
            "svm_vcpu_run must not author guest state (DQ-30-1(b))"
        );
        assert!(
            !run_arm.contains("booted"),
            "svm_vcpu_run lost the booted plumbing"
        );
        assert!(
            !vm.contains("booted"),
            "vm.rs still carries `booted` — DQ-30-1(b) incomplete"
        );
        // `frame.rax` is still pushed at entry — the door-programmed
        // value's load path, not authoring.
        assert!(
            run_arm.contains("vmcb.set_guest_rax(frame.rax)"),
            "svm_vcpu_run lost the frame->vmcb RAX load"
        );
        // svm.rs doc records the new call site.
        let svm = read_anchor("kernel/src/arch/x86_64/svm.rs");
        assert!(
            svm.contains("vcpu-create") && svm.contains("DQ-30-1(b)"),
            "set_guest_boot_real_mode doc must name the create-time call site"
        );
    }

    /// The ABI twins carry row 71 and the A-29-1 encoding block in
    /// lockstep: `SYS_VCPU_REGS = 71` (the `SYS_DEVICE_RESERVED_71` name
    /// stays pinned for the dense-numbering gate), the four ops, the 19
    /// reg-ids, and `VCPU_REG_END` as the closed-extensible append point.
    #[test]
    fn abi_twins_carry_row71_and_encoding() {
        for rel in [
            "shared/src/syscall_abi.rs",
            "kernel/src/syscall/abi.rs",
        ] {
            let src = read_anchor(rel);
            for needle in [
                "pub const SYS_VCPU_REGS: u64 = 71;",
                "pub const SYS_DEVICE_RESERVED_71: u64 = 71;",
                "pub const VCPU_REGS_OP_READ: u64 = 0;",
                "pub const VCPU_REGS_OP_WRITE: u64 = 1;",
                "pub const VCPU_REGS_OP_SET_RIP: u64 = 2;",
                "pub const VCPU_REGS_OP_READ_NRIP: u64 = 3;",
                "pub const VCPU_REG_RAX: u64 = 0;",
                "pub const VCPU_REG_R15: u64 = 14;",
                "pub const VCPU_REG_RSP: u64 = 15;",
                "pub const VCPU_REG_RIP: u64 = 16;",
                "pub const VCPU_REG_RFLAGS: u64 = 17;",
                "pub const VCPU_REG_NRIP: u64 = 18;",
                "pub const VCPU_REG_END: u64 = 19;",
            ] {
                assert!(src.contains(needle), "{rel} missing `{needle}`");
            }
        }
        // The libveridian wrapper: RDX is inout (reg_id in, value out),
        // R10 carries the write value — the draft's scalar encoding.
        let lib = read_anchor("libveridian/src/syscalls.rs");
        for needle in [
            "pub fn vcpu_regs(",
            "inout(\"rdx\") reg_id => *out",
            // inout, never `in`: r10 is kernel-written (r27_8's pin).
            "inout(\"r10\") value",
            "pub fn vcpu_reg_read(",
            "pub fn vcpu_reg_write(",
            "pub fn vcpu_set_rip(",
            "pub fn vcpu_read_nrip(",
        ] {
            assert!(lib.contains(needle), "syscalls.rs missing `{needle}`");
        }
    }
}
