//! Phase 24.5b — authority consumption re-point (R0.8 §6 / R0_E1 rows
//! 50/60/64/65).
//!
//! Behavioral pins over the path-included `CapabilitySpace`:
//! - `SYS_VM_CREATE` (row 50) accepts ONLY an `Authority` cap (type 18)
//!   carrying `WRITE` whose `object_ref` grant class is `VM_HOSTING` —
//!   exercised end-to-end through the real `SYS_DEVICE_CLAIM` issuance
//!   path (a claim-installed cap, CDT-child of the `BROKER_FACING`
//!   anchor) and through the test-only `test_install_authority_cap`
//!   seam. Tagged/untagged `VirtioDevice`, `Vm`, wrong grant classes,
//!   and missing `WRITE` all fail `NoAuthority`/`CapSpace` →
//!   `SYS_ERR_VM_DENIED`.
//! - `SYS_DMA_DOMAIN_CREATE` (row 60) accepts `Authority`+`WRITE` with
//!   `DEVICE_DMA` or `VM_HOSTING`, or a `Vm` cap+`WRITE` — the ratified
//!   Vm route is preserved exactly.
//! - §1.1's at-most-one-`Vm`-per-instance is enforced as one live `Vm`
//!   per grant identity (`AuthorityConsumed`); a second grant mints a
//!   second `Vm` (per-grant, matching the retired registry's budget).
//! - Rows 64/65: the device argument is a pure `VirtioDevice` handle —
//!   an `Authority` cap is rejected by type, and the retired
//!   tagged-overload `object_ref` is just a nonexistent device.
//!
//! Fixture semantics mirror r24_3: claim-installed caps are
//! generation-exact (`for_object`-stamped handles, claim bindings).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::dma_domain::DmaDomainError;
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        AUTHORITY_RECORD_NAMESPACE, AuthorityGrantClass, AuthorityRecord,
        DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceScope, DeviceTree, DeviceType, PlatformDevice,
    };
    use crate::platform::interrupt::InterruptSource;
    use crate::platform::ownership;
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const DEV1_MMIO_PHYS: u64 = 0xFE81_0000;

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

    /// The claim inventory: one DMA-scoped platform device plus the
    /// VM_HOSTING authority record (the production claim targets).
    fn authored_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        let dev1_id = DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 1);
        tree.register_device(
            PlatformDevice::new(
                dev1_id,
                DeviceType::Generic(0x11),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(DEV1_MMIO_PHYS, 0x1000) // 26.5: one-page claimable shape
            .expect("mmio window")
            .with_dma_scope(DeviceScope::exact(dev1_id)),
        )
        .expect("dev1 registers");
        tree.register_authority_record(AuthorityRecord::new(
            0,
            AuthorityGrantClass::VmHosting,
        ))
        .expect("authority record registers");
        Box::leak(Box::new(tree))
    }

    /// Resets the global claim tables and the test inventory when the
    /// test ends — same residue discipline as r24_3/r24_4.
    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            crate::virtio::handoff::reset_devices();
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
        }
    }

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    /// SystemManager caller root (the claiming SystemManager) plus a
    /// Minimal-profile driver-domain root — the VMM's CSpace shape.
    /// Returns `(space, caller_root, caller_cap, vmm_root, vmm_root_cptr,
    /// dest_cnode)` — `vmm_root` carries a self cap at slot 5 and the
    /// `dest_cnode` cap at slot 6; claim windows land at slots 0..3.
    fn fresh_spaces() -> (Box<CapabilitySpace>, u64, Capability, u64, u64, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(authored_tree());
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let caller_root = space.test_create_cnode(6).expect("caller root CNode");
        let caller_handle = space
            .test_handle_for(CapType::CNode, caller_root)
            .expect("caller handle");
        space
            .register_root_profile(caller_handle, RootCspaceProfile::SystemManager)
            .expect("caller profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, caller_handle);
        space
            .test_insert_cap(caller_root, 0, caller_cap.clone())
            .expect("caller self cap");

        let vmm_root = space.test_create_cnode(6).expect("vmm root CNode");
        let vmm_handle = space
            .test_handle_for(CapType::CNode, vmm_root)
            .expect("vmm handle");
        space
            .register_root_profile(vmm_handle, RootCspaceProfile::Minimal)
            .expect("vmm profile registers");
        let vmm_root_cptr = 10u64;
        space
            .test_insert_cap(
                caller_root,
                vmm_root_cptr as usize,
                Capability::for_object(CapType::CNode, CapRights::ALL, vmm_handle),
            )
            .expect("vmm root cap in caller root");
        // The VMM root's own plumbing: a self cap at slot 5 (lets the
        // test seam install authorities into the root itself) and a
        // dest CNode cap at slot 6 (creation destinations). Claim
        // windows land at slots 0..3 — no overlap.
        space
            .test_insert_cap(
                vmm_root,
                5,
                Capability::for_object(CapType::CNode, CapRights::ALL, vmm_handle),
            )
            .expect("vmm self cap");
        let dest = space.test_create_cnode(5).expect("dest cnode");
        let dest_handle = space
            .test_handle_for(CapType::CNode, dest)
            .expect("dest handle");
        space
            .test_insert_cap(
                vmm_root,
                6,
                Capability::for_object(CapType::CNode, CapRights::WRITE, dest_handle),
            )
            .expect("dest cnode cap");
        (space, caller_root, caller_cap, vmm_root, vmm_root_cptr, dest)
    }

    /// CPtr of `slot` inside the dest cnode: root radix is 6, so the
    /// low 6 bits pick root slot 6 (the dest-CNode cap) and the next
    /// bits index the destination's slots.
    const fn dest_cptr(slot: u64) -> u64 {
        6 | (slot << 6)
    }

    fn vmm_handle(space: &CapabilitySpace, vmm_root: u64) -> crate::cap::capability::ObjectHandle {
        crate::cnode_h(space, vmm_root)
    }

    fn model_vm_create(
        space: &mut CapabilitySpace,
        vmm_root: u64,
        auth_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<u64, VmmError> {
        space.vm_create(
            vmm_handle(space, vmm_root),
            auth_cptr,
            dest_cnode_cptr,
            dest_slot,
            VmmBackend::Svm,
            VmBackendState::ModelOnly,
            GmemBackendState::ModelOnly,
        )
    }

    fn model_dma_create(
        space: &mut CapabilitySpace,
        vmm_root: u64,
        auth_cptr: u64,
        dest_slot: usize,
    ) -> Result<u64, DmaDomainError> {
        // dest cnode is the cap at vmm_root slot 6.
        space.dma_domain_create(vmm_handle(space, vmm_root), auth_cptr, 6, dest_slot)
    }

    // ── Row 50: end-to-end through the real claim path ─────────────

    /// The production shape: init claims the virtualization record into
    /// the VMM domain's root; the installed `Authority(VM_HOSTING)` cap
    /// drives `SYS_VM_CREATE`. The Vm cap is a CDT child of the
    /// claim-installed authority — which is itself a child of the
    /// BROKER_FACING anchor (revocation cascades end-to-end).
    #[test]
    fn claim_issued_vm_hosting_authority_drives_vm_create() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, _caller_root, caller_cap, vmm_root, vmm_cptr, dest) = fresh_spaces();
        space
            .device_claim(&caller_cap, packed(AUTHORITY_RECORD_NAMESPACE as u64, 0), vmm_cptr, 0, 0, 5)
            .expect("authority record claim succeeds");
        let auth_cap = space.test_slot_cap(vmm_root, 0).expect("authority cap");
        assert_eq!(auth_cap.cap_type, CapType::Authority);
        assert_eq!(auth_cap.object_ref, AuthorityGrantClass::VmHosting.as_u8() as u64);
        assert_eq!(auth_cap.rights, CapRights::RW);

        assert_eq!(
            model_vm_create(&mut space, vmm_root, 0, 6, 3),
            Ok(2),
            "claim-issued VM_HOSTING authority must authorize VM_CREATE"
        );
        let vm_cap = space.test_slot_cap(dest, 3).expect("vm cap");
        assert_eq!(vm_cap.cap_type, CapType::Vm);
        {
            let cdt = CDT.lock();
            assert_eq!(
                cdt.depth(vm_cap.cdt_node),
                cdt.depth(auth_cap.cdt_node) + 1,
                "Vm cap is a CDT child of the claim-installed authority"
            );
        }
        let vm = space.vm_object(vm_cap.object_ref).expect("vm object");
        assert_eq!(
            vm.authority_ref,
            ((auth_cap.cdt_node as u64) << 32) | auth_cap.cdt_gen as u64,
            "the object records the producing grant's generation-exact identity"
        );
    }

    /// Row 50 rejects live registry caps and wrong grant classes; the
    /// retired tagged VirtioDevice encoding is refused at cap insertion.
    #[test]
    fn vm_create_rejects_every_non_vm_hosting_shape() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        crate::virtio::handoff::reset_devices();
        let (mut space, _caller_root, _caller_cap, vmm_root, _cp, _dest) = fresh_spaces();

        let device_handle = crate::virtio::handoff::register_device(
            crate::virtio_tests::handoff::create_mock_device(),
            crate::virtio_tests::handoff::create_mock_authority(),
            crate::virtio_tests::handoff::create_broker_mmio_grant(),
            crate::pci::device::Bdf {
                segment: 0,
                bus: 0,
                device: 4,
                function: 0,
            },
        )
        .expect("live device fixture");
        let device_cap = crate::virtio::handoff::mint_device_capability(
            device_handle,
            CapRights::ALL,
        )
        .expect("live device capability");
        space
            .test_insert_cap(vmm_root, 9, device_cap)
            .expect("live device cap inserts");
        assert!(
            space
                .test_insert_cap(
                    vmm_root,
                    10,
                    Capability::new(CapType::VirtioDevice, CapRights::ALL, 1 << 63),
                )
                .is_err(),
            "retired tagged handles are rejected before VM_CREATE"
        );

        // Create a real Vm object and derive its cap into the VMM root so
        // the type-denial case passes registry liveness validation.
        space
            .test_install_authority_cap(
                vmm_handle(&space, vmm_root),
                5,
                16,
                AuthorityGrantClass::VmHosting,
            )
            .expect("VM fixture authority");
        model_vm_create(&mut space, vmm_root, 16, 6, 7).expect("live VM fixture");
        space
            .copy_cap_to_cnode_slot(vmm_root, dest_cptr(7), 5, 13)
            .expect("live VM cap copies into the VMM root");

        // Missing cap.
        assert_eq!(
            model_vm_create(&mut space, vmm_root, 8, 6, 3),
            Err(VmmError::NoAuthority)
        );
        assert_eq!(
            model_vm_create(&mut space, vmm_root, 9, 6, 3),
            Err(VmmError::NoAuthority),
            "a live VirtioDevice cap is never VM_CREATE authority"
        );
        // Wrong grant classes — DEVICE_DMA and BROKER_FACING do not
        // authorize VM_CREATE.
        for (slot, cap) in [
            (
                11usize,
                Capability::new(
                    CapType::Authority,
                    CapRights::RW,
                    AuthorityGrantClass::DeviceDma.as_u8() as u64,
                ),
            ),
            (
                12usize,
                Capability::new(
                    CapType::Authority,
                    CapRights::RW,
                    AuthorityGrantClass::BrokerFacing.as_u8() as u64,
                ),
            ),
            // An Authority cap naming a non-class object_ref.
            (
                14usize,
                Capability::new(CapType::Authority, CapRights::RW, 0),
            ),
        ] {
            space
                .test_insert_cap(vmm_root, slot, cap)
                .expect("negative cap inserts");
            assert_eq!(
                model_vm_create(&mut space, vmm_root, slot as u64, 6, 3),
                Err(VmmError::NoAuthority),
                "slot {slot} must be refused"
            );
        }
        assert_eq!(
            model_vm_create(&mut space, vmm_root, 13, 6, 3),
            Err(VmmError::NoAuthority),
            "a live Vm cap is row-60 authority, never row-50"
        );

        // Authority(VM_HOSTING) without WRITE — the verb bit.
        space
            .test_insert_cap(
                vmm_root,
                15,
                Capability::new(
                    CapType::Authority,
                    CapRights::READ,
                    AuthorityGrantClass::VmHosting.as_u8() as u64,
                ),
            )
            .expect("read-only authority inserts");
        assert!(matches!(
            model_vm_create(&mut space, vmm_root, 15, 6, 3),
            Err(VmmError::CapSpace(_))
        ));
    }

    /// §1.1: at most one live `Vm` per grant identity — a second create
    /// under the same claim generation's authority is `AuthorityConsumed`;
    /// a distinct grant (another claim/seam install) authorizes a second
    /// `Vm` (the retired registry's per-grant budget, preserved).
    #[test]
    fn one_live_vm_per_grant_identity() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _caller_root, _caller_cap, vmm_root, _cp, _dest) = fresh_spaces();

        // Seam installs into the VMM root itself via its self cap.
        space
            .test_install_authority_cap(
                vmm_handle(&space, vmm_root),
                5,
                7,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority A");
        space
            .test_install_authority_cap(
                vmm_handle(&space, vmm_root),
                5,
                8,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority B");

        assert_eq!(model_vm_create(&mut space, vmm_root, 7, 6, 3), Ok(2));
        assert_eq!(
            model_vm_create(&mut space, vmm_root, 7, 6, 4),
            Err(VmmError::AuthorityConsumed),
            "the same grant cannot produce a second live Vm"
        );
        assert_eq!(
            model_vm_create(&mut space, vmm_root, 8, 6, 4),
            Ok(2),
            "a distinct grant has its own one-Vm budget"
        );
    }

    // ── Row 60: all three ratified routes ───────────────────────────

    /// Row 60 accepts `Authority(DEVICE_DMA)`, `Authority(VM_HOSTING)`,
    /// and `Vm` — each +`WRITE`. The claim-issued DEVICE_DMA cap is
    /// exercised end-to-end; under an `Authority` source the domain cap
    /// takes the family mask, under a `Vm` source A-19-4 masking applies.
    #[test]
    fn dma_domain_create_accepts_all_row60_routes() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, _caller_root, caller_cap, vmm_root, vmm_cptr, dest) = fresh_spaces();

        // (a) Claim-issued DEVICE_DMA authority (window: IoMem, Authority(2),
        //     handle) at vmm_root slot 1.
        space
            .device_claim(&caller_cap, packed(DECLARED_DEVICE_NAMESPACE as u64, 1), vmm_cptr, 0, 0, 5)
            .expect("dma device claim succeeds");
        let dma_auth = space.test_slot_cap(vmm_root, 1).expect("dma authority cap");
        assert_eq!(dma_auth.cap_type, CapType::Authority);
        assert_eq!(dma_auth.object_ref, AuthorityGrantClass::DeviceDma.as_u8() as u64);
        model_dma_create(&mut space, vmm_root, 1, 0).expect("Authority(DEVICE_DMA) route");
        let domain_cap = space.test_slot_cap(dest, 0).expect("domain cap a");
        assert_eq!(domain_cap.cap_type, CapType::DmaDomain);
        assert_eq!(
            domain_cap.rights.bits(),
            CapType::DmaDomain.family_mask().bits(),
            "Authority source → family mask (fixed R|W is a verb gate)"
        );

        // (b) VM_HOSTING authority — test-seam install at slot 7.
        space
            .test_install_authority_cap(
                vmm_handle(&space, vmm_root),
                5,
                7,
                AuthorityGrantClass::VmHosting,
            )
            .expect("vm_hosting authority");
        model_dma_create(&mut space, vmm_root, 7, 1).expect("Authority(VM_HOSTING) route");

        // (c) The ratified Vm route — unchanged from the contract row.
        assert_eq!(model_vm_create(&mut space, vmm_root, 7, 6, 2), Ok(2));
        model_dma_create(&mut space, vmm_root, dest_cptr(2), 3).expect("Vm cap route");
        // The Vm-route domain is a CDT child of the Vm cap.
        let vm_cap = space.test_slot_cap(dest, 2).expect("vm cap");
        let domain_via_vm = space.test_slot_cap(dest, 3).expect("domain cap c");
        {
            let cdt = CDT.lock();
            assert_eq!(
                cdt.depth(domain_via_vm.cdt_node),
                cdt.depth(vm_cap.cdt_node) + 1
            );
        }
    }

    /// Row 60 rejects a pure `VirtioDevice` handle (any `object_ref`
    /// shape, tagged-looking or not) and out-of-class/missing-WRITE
    /// authorities — `NoAuthority` maps to `SYS_ERR_DMA_DENIED`.
    #[test]
    fn dma_domain_create_rejects_wrong_shapes() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _caller_root, _caller_cap, vmm_root, _cp, _dest) = fresh_spaces();

        for (slot, cap) in [
            (
                9usize,
                Capability::new(CapType::VirtioDevice, CapRights::ALL, 0),
            ),
            (
                10usize,
                Capability::new(CapType::VirtioDevice, CapRights::ALL, 1 << 63),
            ),
            (
                11usize,
                Capability::new(
                    CapType::Authority,
                    CapRights::RW,
                    AuthorityGrantClass::BrokerFacing.as_u8() as u64,
                ),
            ),
            (
                12usize,
                Capability::new(
                    CapType::Authority,
                    CapRights::READ,
                    AuthorityGrantClass::DeviceDma.as_u8() as u64,
                ),
            ),
        ] {
            space
                .test_insert_cap(vmm_root, slot, cap)
                .expect("negative cap inserts");
            assert_eq!(
                model_dma_create(&mut space, vmm_root, slot as u64, 3),
                Err(DmaDomainError::NoAuthority),
                "slot {slot} must be refused"
            );
        }
    }

    // ── Rows 64/65: the device argument is a pure handle ────────────

    /// The `device_cptr` argument of attach accepts only `VirtioDevice`:
    /// an `Authority` cap is a type error, and a high-bit (former
    /// tagged-authority) `object_ref` resolves as a nonexistent device —
    /// never as a grant.
    #[test]
    fn attach_rejects_authority_caps_and_phantom_handles() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, _caller_root, caller_cap, vmm_root, vmm_cptr, dest) = fresh_spaces();
        space
            .device_claim(&caller_cap, packed(DECLARED_DEVICE_NAMESPACE as u64, 1), vmm_cptr, 0, 0, 5)
            .expect("dma device claim");
        // Domain lands at dest slot 1 — inner slot 0 has no cptr
        // encoding (its path would stop on the dest-CNode cap itself).
        model_dma_create(&mut space, vmm_root, 1, 1).expect("domain under DEVICE_DMA");
        let domain_cap = space.test_slot_cap(dest, 1).expect("domain cap");
        assert!(domain_cap.has_right(CapRights::WRITE));

        // Device arg = the Authority cap itself → wrong type.
        let res = space.dma_domain_attach_device(
            vmm_handle(&space, vmm_root),
            dest_cptr(1), // domain at dest slot 1
            1,            // the DEVICE_DMA Authority cap in the root
        );
        assert!(
            matches!(res, Err(DmaDomainError::InvalidArgument(_))),
            "Authority cap as device arg must be a type error: {res:?}"
        );

        // Device arg = a VirtioDevice cap carrying the retired tagged
        // shape (high-bit object_ref) → a nonexistent device handle.
        space
            .test_insert_cap(
                vmm_root,
                9,
                Capability::new(CapType::VirtioDevice, CapRights::READ, 1 << 63),
            )
            .expect("phantom handle inserts");
        let res = space.dma_domain_attach_device(
            vmm_handle(&space, vmm_root),
            dest_cptr(1),
            9,
        );
        assert!(
            matches!(res, Err(DmaDomainError::InvalidState(_))),
            "phantom handle must fail device lookup: {res:?}"
        );
    }
}
