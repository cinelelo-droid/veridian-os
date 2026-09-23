//! FASE 19.7 / A-19-4 — rights masking on created capabilities (F-5).
//!
//! The first capability of a newly created object never exceeds the
//! authority that produced it:
//! - `READ`/`WRITE`/`GRANT` are intersected with the authority's rights;
//! - `REVOKE` is always granted when legal for the family — without it
//!   the creator could never destroy what it created;
//! - `EXECUTE` comes from the family mask alone and is deliberately NOT
//!   intersected (PLAN-PHASE19 ruling 3: `EXECUTE` on `Untyped` has no
//!   defined meaning — under-reach is recorded, not invented around).
//!
//! These tests assert only the software capability model — nothing here
//! is hardware evidence.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{
        CapRights, CapType, Capability, created_cap_rights,
    };
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    use crate::platform::device_tree::AuthorityGrantClass;

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    /// Single-root layout: root CNode (radix 6) with its self-cap at
    /// slot 0; all other caps are flat slots in `root` and are addressed
    /// by their bare slot number.
    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root)
    }

    /// TEST-ONLY issuance: install a `VM_HOSTING` `Authority` cap into
    /// `root[slot]` (production mints only inside `SYS_DEVICE_CLAIM` —
    /// R0.8 §6). The cap's rights are fixed `R|W` at issuance and it is
    /// non-delegable — no rights-reduced child can ever be minted.
    fn install_authority(space: &mut CapabilitySpace, root: u64, slot: usize) {
        space
            .test_install_authority_cap(crate::cnode_h(&*space, root), 0, slot, AuthorityGrantClass::VmHosting)
            .expect("authority install");
    }

    fn model_vm_create(
        space: &mut CapabilitySpace,
        root: u64,
        auth_cptr: u64,
        dest_slot: usize,
    ) -> Result<u64, crate::vm::VmmError> {
        space.vm_create(
            crate::cnode_h(&*space, root),
            auth_cptr,
            0,
            dest_slot,
            VmmBackend::Svm,
            VmBackendState::ModelOnly,
            GmemBackendState::ModelOnly,
        )
    }

    /// F-5 regression, re-pointed to R0_E1 row 60's `Vm` route: a
    /// `DmaDomain` created under a WRITE-only `Vm` grant must not come
    /// back with GRANT (re-delegation power the grant never carried) —
    /// only `W|V` survives the mask. (The retired tagged authority could
    /// be rights-reduced; an `Authority` cap cannot — §6 non-delegable —
    /// so the mask's live surface is the `Vm` route.)
    #[test]
    fn dma_domain_created_from_a_write_only_authority_lacks_grant() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        // Authority at root[1] → Vm at root[2]; a WRITE-only delegation
        // of that Vm at root[3] through the real mint path.
        install_authority(&mut space, root, 1);
        model_vm_create(&mut space, root, 1, 2).expect("vm create");
        space
            .mint_cap_to_cnode_slot(root, 2, 0, 3, CapRights::WRITE, 0)
            .expect("mint WRITE-only Vm cap");

        let _domain_id = space
            .dma_domain_create(crate::cnode_h(&*space, root), 3, 0, 4)
            .expect("create DmaDomain");
        let cap = space.test_slot_cap(root, 4).expect("domain cap");

        assert!(cap.has_right(CapRights::WRITE), "WRITE inherited");
        assert!(cap.has_right(CapRights::REVOKE), "REVOKE always granted");
        assert!(
            !cap.has_right(CapRights::GRANT),
            "F-5: GRANT must not exceed the authority"
        );
        assert!(
            !cap.has_right(CapRights::READ),
            "F-5: READ must not exceed the authority"
        );
        assert!(!cap.has_right(CapRights::EXECUTE));
    }

    /// `Vm` creation under an `Authority` cap: the grant's fixed `R|W`
    /// is the verb gate, not a delegation ceiling — a rights-reduced
    /// `Authority` child cannot even be minted (§6 non-delegable), so
    /// the produced `Vm` cap always carries the full family mask.
    #[test]
    fn vm_creation_from_authority_carries_family_mask() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        install_authority(&mut space, root, 1);
        // §6: minting a rights-reduced child of an Authority cap is
        // rejected outright — non-delegable.
        assert!(
            space
                .mint_cap_to_cnode_slot(root, 1, 0, 2, CapRights::WRITE, 0)
                .is_err(),
            "Authority caps are non-delegable"
        );

        model_vm_create(&mut space, root, 1, 3).expect("vm create");
        let vm_cap = space.test_slot_cap(root, 3).expect("vm cap");

        assert_eq!(vm_cap.cap_type, CapType::Vm);
        assert_eq!(vm_cap.rights.bits(), CapRights::VM_FAMILY.bits());
        assert!(!vm_cap.has_right(CapRights::EXECUTE));
    }

    /// `Vcpu` creation masks against the source `Vm` cap: a `Vm` minted
    /// `W|V` produces a `W|V` vCPU cap.
    #[test]
    fn vcpu_creation_masks_against_the_vm_cap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        install_authority(&mut space, root, 1);
        model_vm_create(&mut space, root, 1, 2).expect("vm create");
        space
            .mint_cap_to_cnode_slot(root, 2, 0, 3, CapRights::WRITE, 0)
            .expect("mint WRITE-only Vm cap");
        let vm_cap = space.test_slot_cap(root, 3).expect("vm cap");
        assert!(!vm_cap.has_right(CapRights::GRANT));

        space.vcpu_create(crate::cnode_h(&*space, root), 3, 0, 4).expect("vcpu create");
        let vcpu_cap = space.test_slot_cap(root, 4).expect("vcpu cap");

        assert_eq!(vcpu_cap.cap_type, CapType::Vcpu);
        assert!(vcpu_cap.has_right(CapRights::WRITE));
        assert!(vcpu_cap.has_right(CapRights::REVOKE));
        assert!(!vcpu_cap.has_right(CapRights::READ));
        assert!(!vcpu_cap.has_right(CapRights::GRANT));
        assert!(!vcpu_cap.has_right(CapRights::EXECUTE));
    }

    /// `GuestMemory` derivation masks against the source `Vm` cap: a `Vm`
    /// minted `W|G` produces a `W|G|V` gmem cap — READ never appears.
    #[test]
    fn gmem_derivation_masks_against_the_vm_cap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        install_authority(&mut space, root, 1);
        model_vm_create(&mut space, root, 1, 2).expect("vm create");
        space
            .mint_cap_to_cnode_slot(
                root,
                2,
                0,
                3,
                CapRights::WRITE | CapRights::GRANT,
                0,
            )
            .expect("mint W|G Vm cap");
        let vm_cap = space.test_slot_cap(root, 3).expect("vm cap");
        assert_eq!(
            vm_cap.rights.bits(),
            (CapRights::WRITE | CapRights::GRANT).bits()
        );

        space.vm_derive_gmem(crate::cnode_h(&*space, root), 3, 0, 4).expect("derive gmem");
        let gmem_cap = space.test_slot_cap(root, 4).expect("gmem cap");

        assert_eq!(gmem_cap.cap_type, CapType::GuestMemory);
        assert!(gmem_cap.has_right(CapRights::WRITE));
        assert!(gmem_cap.has_right(CapRights::GRANT));
        assert!(gmem_cap.has_right(CapRights::REVOKE));
        assert!(!gmem_cap.has_right(CapRights::READ));
        assert!(!gmem_cap.has_right(CapRights::EXECUTE));
    }

    /// `SYS_RETYPE`: the carved object's first cap is masked against the
    /// source `Untyped` cap's rights, not granted `ALL`.
    #[test]
    fn retype_masks_against_the_untyped_cap_rights() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 16, 4);
        let handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::WRITE, handle),
            )
            .expect("WRITE-only untyped cap");

        let ep_cap = space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                handle,
                CapRights::WRITE,
                2,
                CapType::Endpoint,
                6,
                1,
                space.test_untyped_cap_edge(handle.id))
            .expect("retype endpoint");

        // R|G intersected away; W survives; V always; X passes through the
        // family mask (Endpoint family = ALL — ruling 3 under-reach).
        assert!(ep_cap.has_right(CapRights::WRITE));
        assert!(ep_cap.has_right(CapRights::REVOKE));
        assert!(!ep_cap.has_right(CapRights::READ));
        assert!(!ep_cap.has_right(CapRights::GRANT));
        assert_eq!(
            ep_cap.rights.bits(),
            (CapRights::WRITE | CapRights::EXECUTE | CapRights::REVOKE).bits(),
            "exact masked rights on the carved cap"
        );
    }

    /// `REVOKE` is always granted on the first cap — every family, every
    /// authority profile, because without it the object is unreclaimable.
    #[test]
    fn created_cap_always_carries_revoke() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        for ty in [
            CapType::Endpoint,
            CapType::Notification,
            CapType::CNode,
            CapType::Tcb,
            CapType::Frame,
            CapType::IoMem,
            CapType::Vm,
            CapType::Vcpu,
            CapType::GuestMemory,
            CapType::DmaDomain,
        ] {
            for authority in [CapRights::NONE, CapRights::WRITE, CapRights::READ] {
                assert!(
                    created_cap_rights(ty, authority).contains(CapRights::REVOKE),
                    "{ty} created under {authority:?} must carry REVOKE"
                );
            }
        }

        // Integration: an Endpoint carved from a WRITE-only Untyped still
        // carries REVOKE so its creator can destroy it.
        let (mut space, root) = fresh_space();
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 16, 4);
        let handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::WRITE, handle),
            )
            .expect("WRITE-only untyped cap");
        let ep_cap = space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                handle,
                CapRights::WRITE,
                2,
                CapType::Endpoint,
                6,
                1,
                space.test_untyped_cap_edge(handle.id))
            .expect("retype endpoint");
        assert!(ep_cap.has_right(CapRights::REVOKE));
    }

    /// Ruling 3 pinned: `EXECUTE` is not intersected — it flows from the
    /// family mask alone — and stays illegal on the Vm family regardless
    /// of what the authority carried.
    #[test]
    fn execute_is_not_intersected_and_stays_illegal_on_vm_family() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        // (a) Under-reach: a Frame carved from an Untyped WITHOUT EXECUTE
        // still carries EXECUTE — it is not intersected.
        assert!(
            created_cap_rights(CapType::Frame, CapRights::WRITE).contains(CapRights::EXECUTE),
            "EXECUTE comes from the family mask, not the authority"
        );

        // (b) A maximal authority cannot push EXECUTE onto Vm-family or
        // DmaDomain caps — the family mask forbids it.
        assert!(!created_cap_rights(CapType::Vm, CapRights::ALL).contains(CapRights::EXECUTE));
        assert!(!created_cap_rights(CapType::Vcpu, CapRights::ALL).contains(CapRights::EXECUTE));
        assert!(
            !created_cap_rights(CapType::GuestMemory, CapRights::ALL)
                .contains(CapRights::EXECUTE)
        );
        assert!(
            !created_cap_rights(CapType::DmaDomain, CapRights::ALL)
                .contains(CapRights::EXECUTE)
        );

        // (c) Integration: an `Authority` cap literally carrying
        // EXECUTE cannot exist — the insert funnel refuses rights
        // outside the fixed `R|W` (R0.8 §6). A legit `VM_HOSTING`
        // authority produces a Vm cap carrying the family mask —
        // EXECUTE-free by construction.
        let (mut space, root) = fresh_space();
        assert!(
            space
                .test_insert_cap(
                    root,
                    1,
                    Capability::new(
                        CapType::Authority,
                        CapRights::WRITE | CapRights::EXECUTE,
                        AuthorityGrantClass::VmHosting.as_u8() as u64,
                    ),
                )
                .is_err(),
            "Authority rights are fixed R|W — EXECUTE refused at the funnel"
        );
        install_authority(&mut space, root, 1);
        model_vm_create(&mut space, root, 1, 2).expect("vm create");
        let vm_cap = space.test_slot_cap(root, 2).expect("vm cap");
        assert!(!vm_cap.has_right(CapRights::EXECUTE));
        assert_eq!(vm_cap.rights.bits(), CapRights::VM_FAMILY.bits());
    }

    /// Migration safety: every bootstrap `Untyped` carries `CapRights::ALL`,
    /// so `family ∩ ALL = family` and the current boot path is unchanged.
    /// This builds a real bootstrap-shaped root (CNode + self-cap + an
    /// ALL-rights Untyped) and inspects the rights on the caps the retype
    /// path actually installs — not just the pure table.
    /// Mutation criterion: dropping the `created_cap_rights` mask (or
    /// minting a non-ALL bootstrap untyped) changes an installed cap's
    /// effective rights and the per-type assertion fails.
    #[test]
    fn bootstrap_profile_rights_are_unchanged() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        // The bootstrap shape: an ALL-rights Untyped in a real root CNode.
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 20, 8);
        let ut_handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle),
            )
            .expect("bootstrap untyped cap");
        // IoMem requires a Foreign (non-usable-RAM) source — the bootstrap
        // device-range profile.
        let io_ut = UntypedMemory::new_foreign(PhysAddr::new(0xFEC0_0000), 16);
        let io_handle = space.alloc_untyped(io_ut).expect("alloc io untyped");
        space
            .test_insert_cap(
                root,
                2,
                Capability::for_object(CapType::Untyped, CapRights::ALL, io_handle),
            )
            .expect("bootstrap io untyped cap");

        // Behavioral half: retype each RAM-carved product through the real
        // path and inspect the INSTALLED cap's effective rights.
        for (i, (ty, bits)) in [
            (CapType::Endpoint, 6u8),
            (CapType::Notification, 6u8),
            (CapType::CNode, 4u8),
            (CapType::Tcb, 11u8),
            (CapType::Frame, 12u8),
        ]
        .iter()
        .enumerate()
        {
            space
                .retype_into_slot(
                    crate::cnode_h(&*space, root),
                    ut_handle,
                    CapRights::ALL,
                    (10 + i) as u64,
                    *ty,
                    *bits,
                    1,
                space.test_untyped_cap_edge(ut_handle.id))
                .unwrap_or_else(|e| panic!("retype {ty}: {e}"));
            let installed = space
                .test_slot_cap(root, 10 + i)
                .expect("installed cap");
            assert_eq!(
                installed.rights.bits(),
                ty.family_mask().bits(),
                "{ty}: the installed bootstrap-product cap carries exactly the family mask"
            );
        }
        space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                io_handle,
                CapRights::ALL,
                20,
                CapType::IoMem,
                12,
                1,
                space.test_untyped_cap_edge(io_handle.id))
            .expect("retype iomem");
        let iomem = space.test_slot_cap(root, 20).expect("iomem cap");
        assert_eq!(iomem.rights.bits(), CapType::IoMem.family_mask().bits());

        // Pure-table half (unchanged): ALL authority reproduces the family
        // mask for every type, including the authority-gated families.
        for ty in [
            CapType::Endpoint,
            CapType::Notification,
            CapType::CNode,
            CapType::Tcb,
            CapType::Frame,
            CapType::IoMem,
            CapType::Vm,
            CapType::Vcpu,
            CapType::GuestMemory,
            CapType::DmaDomain,
        ] {
            assert_eq!(
                created_cap_rights(ty, CapRights::ALL).bits(),
                ty.family_mask().bits(),
                "{ty}: ALL authority must reproduce the family mask"
            );
        }
    }
}
