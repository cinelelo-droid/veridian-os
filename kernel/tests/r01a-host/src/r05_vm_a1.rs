//! R0.5 Phase 14 / A1 — host tests for the Vm-family capability and
//! object model (`kernel/src/vm.rs` + `cap/space.rs` Vm-family methods).
//!
//! These tests exercise the PRODUCTION code by `#[path]` mount: the
//! `CapabilitySpace` methods `vm_create` / `vcpu_create` / `vm_derive_gmem`
//! and the `crate::vm` authority registry + object types. Backend payloads
//! use `*BackendState::ModelOnly` — the honest seam (the syscall's
//! `probe_backend` can never produce a `BackendProbe` without a compiled
//! `hypervisor-*` feature, so `ModelOnly` is unreachable in-kernel; the
//! probe + feature-gated provisioning is covered by `cargo check` under
//! `hypervisor-*` profiles, and hardware paths are host-gated).
//!
//! Covered here:
//!   - CapType discriminants 14/15/16 + `is_vm_family` + Display
//!   - the legal-rights mask: EXECUTE never lands on a Vm-family cap
//!   - the §1.4/A1-D1 authority predicate, re-pointed to the R0.8 §6
//!     `Authority` cap (type 18, `VM_HOSTING` grant class, WRITE, valid
//!     CDT node — Phase 24.5b) — every negative class, including the
//!     retired tagged-`VirtioDevice` overload
//!   - §1.1 one-live-`Vm`-per-grant budget (`AuthorityConsumed`)
//!   - CDT ancestry: Vm cap is a child of the authority cap's node;
//!     Vcpu and GuestMemory caps are children of the Vm cap's node;
//!     revoking the grant invalidates the whole subtree (§9.8.1)
//!   - `Vcpu::create` WRITE-on-Vm gate, `derive_gmem` GRANT-on-Vm gate

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, CDT_NODE_NONE};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// Same shape as `lib.rs::tests::fresh_cap_space`: root cnode (id 1,
    /// radix 6, self cap at slot 0), destination cnode (id 2, radix 5)
    /// reachable as a WRITE CNode cap at root slot 2.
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

    /// CPtr of `slot` inside the `destination` cnode: root radix is 6, so
    /// the first 6 bits pick root slot 2 (the dest-CNode cap) and the next
    /// bits index the destination's slots.
    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    /// TEST-ONLY issuance: install a `VM_HOSTING` `Authority` cap into
    /// `destination` at `auth_slot`. Production mints authority caps
    /// only inside `SYS_DEVICE_CLAIM` (R0.8 §6 issuance exclusivity);
    /// the test seam stages the same cap shape (type 18, fixed `R|W`,
    /// grant-class `object_ref`, CDT root).
    fn install_authority(space: &mut CapabilitySpace, root: u64, auth_slot: usize) {
        space
            .test_install_authority_cap(
                crate::cnode_h(space, root),
                2,
                auth_slot,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
    }

    fn model_vm_create(
        space: &mut CapabilitySpace,
        root: u64,
        auth_cptr: u64,
        dest_slot: usize,
    ) -> Result<u64, VmmError> {
        space.vm_create(
            crate::cnode_h(space, root),
            auth_cptr,
            2,
            dest_slot,
            VmmBackend::Svm,
            VmBackendState::ModelOnly,
            GmemBackendState::ModelOnly,
        )
    }

    #[test]
    fn cap_type_discriminants_and_vm_family_mask() {
        assert_eq!(CapType::Vm as u64, 14);
        assert_eq!(CapType::Vcpu as u64, 15);
        assert_eq!(CapType::GuestMemory as u64, 16);
        assert!(CapType::Vm.is_vm_family());
        assert!(CapType::Vcpu.is_vm_family());
        assert!(CapType::GuestMemory.is_vm_family());
        assert!(!CapType::VirtioDevice.is_vm_family());
        assert!(!CapType::Frame.is_vm_family());
        assert_eq!(format!("{}", CapType::Vm), "Vm");
        assert_eq!(format!("{}", CapType::Vcpu), "Vcpu");
        assert_eq!(format!("{}", CapType::GuestMemory), "GuestMemory");
        // The legal-rights mask is exactly R|W|G|V — EXECUTE is out.
        assert_eq!(
            CapRights::VM_FAMILY.bits(),
            CapRights::ALL.bits() & !CapRights::EXECUTE.bits()
        );
    }

    #[test]
    fn vm_family_caps_never_carry_execute() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();

        // A Vm-family cap carrying EXECUTE is refused at the insert
        // funnel. F-CL-3/R-19-1 orders the registry tripwire first: a
        // forged cap naming a dead object (GEN_NONE stamp) dies on the
        // generation check before the policy arms run.
        let stale = Capability::new(CapType::Vm, CapRights::VM_FAMILY | CapRights::EXECUTE, 99);
        let err = space
            .test_insert_cap(root, 5, stale)
            .expect_err("stale-ref forged cap must be rejected");
        assert!(err.contains("registry"));

        // Reaching the EXECUTE arm requires a live target: stamp the
        // forged cap with the registry generation of a real Vm object
        // and the refusal lands on the policy text.
        install_authority(&mut space, root, 4);
        assert_eq!(model_vm_create(&mut space, root, dest_cptr(4), 6), Ok(2));
        let live = space.test_slot_cap(2, 6).expect("live vm cap");
        let handle = space
            .test_handle_for(CapType::Vm, live.object_ref)
            .expect("live Vm handle");
        let bad = Capability::for_object(
            CapType::Vm,
            CapRights::VM_FAMILY | CapRights::EXECUTE,
            handle,
        );
        let err = space
            .test_insert_cap(root, 7, bad)
            .expect_err("EXECUTE must be rejected on Vm-family caps");
        assert!(err.contains("EXECUTE"));

        // Minting can never synthesize EXECUTE (rights masking) — even a
        // maximal-request child of a Vm cap stays within VM_FAMILY.
        let parent = Capability::new(CapType::Vm, CapRights::VM_FAMILY, 7);
        let child = parent.mint(CapRights::ALL, 0).expect("grant parent mints");
        assert!(!child.has_right(CapRights::EXECUTE));
        assert_eq!(child.rights.bits(), CapRights::VM_FAMILY.bits());
    }

    #[test]
    fn vm_create_rejects_every_non_authority_shape() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();

        // Missing cap at the authority slot (dest slot 9).
        assert_eq!(
            model_vm_create(&mut space, root, dest_cptr(9), 3),
            Err(VmmError::NoAuthority)
        );

        // Wrong type entirely (Untyped) -- a real registry object,
        // generation-stamped, so the cap resolves live and the refusal
        // comes from the authority predicate, not the tripwire.
        let ut = space
            .alloc_untyped(UntypedMemory::new_owned(PhysAddr::new(0x4000_0000), 12, 0))
            .expect("untyped object");
        space
            .test_insert_cap(
                2,
                9,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut),
            )
            .unwrap();
        assert_eq!(
            model_vm_create(&mut space, root, dest_cptr(9), 3),
            Err(VmmError::NoAuthority)
        );

        // A pure device-handle cap — `VirtioDevice` is never authority.
        space
            .test_insert_cap(
                2,
                10,
                Capability::new(CapType::VirtioDevice, CapRights::ALL, 0),
            )
            .unwrap();
        assert_eq!(
            model_vm_create(&mut space, root, dest_cptr(10), 3),
            Err(VmmError::NoAuthority)
        );

        // The retired tagged-`VirtioDevice` authority representation: a
        // high-bit `object_ref` is just a device index now — never a
        // grant (24.5b retirement, R0.8 §6).
        space
            .test_insert_cap(
                2,
                11,
                Capability::new(CapType::VirtioDevice, CapRights::ALL, 1 << 63),
            )
            .unwrap();
        assert_eq!(
            model_vm_create(&mut space, root, dest_cptr(11), 3),
            Err(VmmError::NoAuthority)
        );

        // An `Authority` cap of the wrong grant class — `DEVICE_DMA`
        // does not authorize `SYS_VM_CREATE` (row 50 is VM_HOSTING-only;
        // object_ref 2 = DeviceDma).
        space
            .test_insert_cap(2, 12, Capability::new(CapType::Authority, CapRights::RW, 2))
            .unwrap();
        assert_eq!(
            model_vm_create(&mut space, root, dest_cptr(12), 3),
            Err(VmmError::NoAuthority)
        );

        // An `Authority(VM_HOSTING)` cap WITHOUT WRITE — the verb bit.
        space
            .test_insert_cap(
                2,
                13,
                Capability::new(CapType::Authority, CapRights::READ, 1),
            )
            .unwrap();
        assert!(matches!(
            model_vm_create(&mut space, root, dest_cptr(13), 3),
            Err(VmmError::CapSpace(_))
        ));

        // A `Vm` cap is `SYS_DMA_DOMAIN_CREATE` authority (row 60),
        // never `SYS_VM_CREATE` authority -- tested with a real,
        // registry-live Vm object minted under a genuine grant.
        install_authority(&mut space, root, 4);
        assert_eq!(model_vm_create(&mut space, root, dest_cptr(4), 5), Ok(2));
        assert_eq!(
            model_vm_create(&mut space, root, dest_cptr(5), 6),
            Err(VmmError::NoAuthority)
        );
    }

    #[test]
    fn vm_create_success_records_grant_and_derives_cdt_child() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cap = space.test_slot_cap(2, 4).expect("authority cap");
        assert_eq!(auth_cap.cap_type, CapType::Authority);
        // Grant class VM_HOSTING = 1, fixed R|W (R0.8 §6 / R0_E1 row 18).
        assert_eq!(
            auth_cap.object_ref,
            AuthorityGrantClass::VmHosting.as_u8() as u64
        );
        assert_eq!(auth_cap.rights, CapRights::RW);
        assert_ne!(auth_cap.cdt_node, CDT_NODE_NONE);

        // §2.1 create → returns the bound backend kind (SVM = 2).
        assert_eq!(model_vm_create(&mut space, root, dest_cptr(4), 5), Ok(2));

        let vm_cap = space.test_slot_cap(2, 5).expect("vm cap in dest slot");
        assert_eq!(vm_cap.cap_type, CapType::Vm);
        assert_eq!(vm_cap.rights.bits(), CapRights::VM_FAMILY.bits());
        // §1.4: the Vm cap is a CDT child of the authority cap's node.
        {
            let cdt = CDT.lock();
            assert!(cdt.is_valid_at(vm_cap.cdt_node, vm_cap.cdt_gen));
            assert_eq!(cdt.depth(vm_cap.cdt_node), cdt.depth(auth_cap.cdt_node) + 1);
        }
        // §1.1: the object records the producing grant's packed CDT
        // identity (node<<32|gen); one GuestMemory object was created
        // with it.
        let vm = space.vm_object(vm_cap.object_ref).expect("vm object");
        assert_eq!(
            vm.authority_ref,
            ((auth_cap.cdt_node as u64) << 32) | auth_cap.cdt_gen as u64
        );
        let gmem = space.gmem_object(vm.gmem_id).expect("gmem object");
        assert_eq!(gmem.vm_id, vm_cap.object_ref);

        // §1.1: at most one live Vm per grant — a second create under
        // the same authority fails and leaves no object behind.
        let before = space.test_vm_family_counts();
        assert_eq!(
            model_vm_create(&mut space, root, dest_cptr(4), 6),
            Err(VmmError::AuthorityConsumed)
        );
        assert_eq!(before, space.test_vm_family_counts());
    }

    #[test]
    fn vcpu_create_requires_vm_write_and_links_table() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        install_authority(&mut space, root, 4);
        assert_eq!(model_vm_create(&mut space, root, dest_cptr(4), 5), Ok(2));
        let vm_cap = space.test_slot_cap(2, 5).unwrap();

        // A Vm cap minted without WRITE cannot create vCPUs (policy note).
        space
            .test_mint_cap(root, dest_cptr(5), 2, 6, CapRights::READ, 0)
            .expect("mint read-only vm cap");
        assert!(matches!(
            space.vcpu_create(crate::cnode_h(&space, root), dest_cptr(6), 2, 7),
            Err(VmmError::CapSpace(_))
        ));

        // Success: table index 0, Vcpu cap is a CDT child of the Vm cap.
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        let vcpu_cap = space.test_slot_cap(2, 7).expect("vcpu cap");
        assert_eq!(vcpu_cap.cap_type, CapType::Vcpu);
        {
            let cdt = CDT.lock();
            assert_eq!(cdt.depth(vcpu_cap.cdt_node), cdt.depth(vm_cap.cdt_node) + 1);
        }
        let vm = space.vm_object(vm_cap.object_ref).unwrap();
        assert_eq!(vm.vcpu_table[0], Some(vcpu_cap.object_ref));
        let vcpu = space.vcpu_object(vcpu_cap.object_ref).unwrap();
        assert_eq!(vcpu.vm_id, vm_cap.object_ref);
        assert_eq!(vcpu.table_slot, 0);
        // §9.4 latch starts Parked and not dying; §9.6 currency is empty.
        let latch = vcpu.latch.lock();
        assert_eq!(latch.run_state, vm::VcpuRunState::Parked);
        assert!(!latch.dying);
        drop(latch);
        assert!(vcpu.last_cpu.is_none());
        assert!(!vcpu.ever_entered);
    }

    #[test]
    fn derive_gmem_requires_grant_and_hangs_under_vm_node() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        install_authority(&mut space, root, 4);
        assert_eq!(model_vm_create(&mut space, root, dest_cptr(4), 5), Ok(2));
        let vm_cap = space.test_slot_cap(2, 5).unwrap();

        // A Vm cap minted without GRANT cannot derive the GuestMemory cap.
        space
            .test_mint_cap(
                root,
                dest_cptr(5),
                2,
                6,
                CapRights::READ | CapRights::WRITE,
                0,
            )
            .expect("mint no-grant vm cap");
        assert!(matches!(
            space.vm_derive_gmem(crate::cnode_h(&space, root), dest_cptr(6), 2, 8),
            Err(VmmError::CapSpace(_))
        ));

        // Success: the GuestMemory cap names the Vm's gmem object and is a
        // CDT child of the Vm cap (§1.4/§9.8 ancestry).
        space
            .vm_derive_gmem(crate::cnode_h(&space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_cap = space.test_slot_cap(2, 8).expect("gmem cap");
        assert_eq!(gmem_cap.cap_type, CapType::GuestMemory);
        {
            let cdt = CDT.lock();
            assert_eq!(cdt.depth(gmem_cap.cdt_node), cdt.depth(vm_cap.cdt_node) + 1);
        }
        assert_eq!(
            gmem_cap.object_ref,
            space.vm_object(vm_cap.object_ref).unwrap().gmem_id
        );
    }

    #[test]
    fn revoking_the_grant_kills_the_whole_vm_subtree() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        install_authority(&mut space, root, 4);
        assert_eq!(model_vm_create(&mut space, root, dest_cptr(4), 5), Ok(2));
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        space
            .vm_derive_gmem(crate::cnode_h(&space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");

        // §9.8.1 mint-scope = revocation-scope: revoking the authority
        // grant's CDT node invalidates the Vm cap and every cap derived
        // under it.  R-19-1 turns a dead cap into an absent cap, so the
        // operations fail closed with the "not found" error for their
        // target rather than `CdtInvalid`.
        let auth_cap = space.test_slot_cap(2, 4).unwrap();
        CDT.lock().revoke(auth_cap.cdt_node);

        assert_eq!(
            space.vcpu_create(crate::cnode_h(&space, root), dest_cptr(5), 2, 9),
            Err(VmmError::VmNotFound)
        );
        assert_eq!(
            space.vm_derive_gmem(crate::cnode_h(&space, root), dest_cptr(5), 2, 9),
            Err(VmmError::VmNotFound)
        );
        // And the still-installed authority cap (its node revoked above)
        // can no longer create — the stale slot is dead weight.
        assert_eq!(
            model_vm_create(&mut space, root, dest_cptr(4), 9),
            Err(VmmError::NoAuthority)
        );
    }

    #[test]
    fn create_rejects_occupied_and_bad_dest() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        install_authority(&mut space, root, 4);
        assert_eq!(model_vm_create(&mut space, root, dest_cptr(4), 5), Ok(2));

        // Occupied destination slot refuses before any mutation.
        assert!(matches!(
            space.vcpu_create(crate::cnode_h(&space, root), dest_cptr(5), 2, 5),
            Err(VmmError::CapSpace(_))
        ));
        // A non-CNode destination cptr is refused (slot 5 holds the Vm).
        assert!(matches!(
            space.vcpu_create(crate::cnode_h(&space, root), dest_cptr(5), dest_cptr(5), 9),
            Err(VmmError::CapSpace(_))
        ));
    }
}
