//! A-D1-11 — `SYS_SHAREDFRAME_DMA_PROGRAM` (row 84) widened from the
//! named device to the whole bound device-set (the §8 deferred-cell
//! "multi-device programming" residual; the A-D1-8 named
//! out-of-scope item verbatim: "Programming multiple devices in one
//! call — the door names one device; multi-device windows are future
//! ABI headroom (a second device requires a second row this
//! amendment does not allocate)"). RSI now denotes the anchor
//! member — cap/liveness/`assignment_domain` gates verbatim — and
//! the door programs EVERY device carrying the bound DID's live
//! assignment (`iommu::assigned_devices` enumerates the assignments
//! ledger, the set's only provenance): `attach_and_program_device`
//! per member, the bounded set stamped into the window record only
//! after every member succeeded. A member's refusal fails the door
//! typed with the set left un-stamped (F-IOMMU-1-3 stays armed) —
//! not transactional; the idempotent re-run completes the remaining
//! members. Same registers, same RAX/RDX contract, same refusal
//! alphabet — dispatch census unchanged (arms = 85, members = 85,
//! SYS_* names = 94).
//!
//! Software-model evidence only — no hardware claim. Under
//! `cfg(test)` the assignments ledger cannot be planted, so the
//! model enumerates the handoff table's active entries stamped with
//! the bound DID (`virtio::handoff::devices_in_iommu_domain`) — the
//! attach stamp's host mirror — plus the anchor member. Every
//! A-D1-8 cap-side refusal is verbatim; the recorded array's member
//! count is the pin surface (`dma_programmed_devices` /
//! `dma_programmed_device`'s first-member projection /
//! `has_dma_program`'s F-IOMMU-1-3 consult).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::DmaDomainError;
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::pci::device::Bdf;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::virtio::handoff::register_device;
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const IOMMU_RS: &str = "kernel/src/iommu/mod.rs";
    const HANDOFF_RS: &str = "kernel/src/virtio/handoff.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const CONTRACT_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const TCB_MD: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-11-SHAREDFRAME-DMA-MULTI-DEVICE.md";
    const LANE_DOC: &str = "docs/tracku/W7_IOMMU_MULTI_DEVICE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w7-iommu-multi-device.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    const FRAME_PHYS: u64 = 0x1_0000_0000 + (FRAME_SLOT as u64) * 0x1000;
    /// The anchor member: segment 0, bus 0, device 6, fn 0 — packed
    /// `seg<<16 | bus<<8 | dev<<3 | fn` = 0x30.
    const DEV_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 6,
        function: 0,
    };
    const DEV_PACKED: u32 = 0x30;
    /// The second bound member: device 7 -> packed 0x38.
    const DEV2_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 7,
        function: 0,
    };
    const DEV2_PACKED: u32 = 0x38;
    /// A non-member on a different DID: device 8 -> packed 0x40.
    const DEV3_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 8,
        function: 0,
    };
    const BOUND_DID: u16 = 3;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        vmm::reset_vspaces();
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        for slot in table.iter_mut() {
            *slot = None;
        }
        drop(table);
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

    fn model_vm_family(space: &mut CapabilitySpace, root: u64, destination: u64) -> (u64, u64) {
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
        let gmem_id = space.test_slot_cap(destination, 8).unwrap().object_ref;
        (gmem_id, dest_cptr(8))
    }

    fn backed_gmem(space: &mut CapabilitySpace, root: u64, gmem_cptr: u64) -> u64 {
        let frame_id = space
            .test_create_frame(root, FRAME_SLOT)
            .expect("backing frame");
        space
            .gmem_map(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                FRAME_SLOT as u64,
                GPA_BASE,
                crate::syscall::GMAP_PERM_READ as u8,
            )
            .expect("gmem commit");
        frame_id
    }

    fn derived_window(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        gmem_cptr: u64,
        slot: u64,
    ) -> (u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, slot as usize, GPA_BASE, 1)
            .expect("sharedframe derive");
        let sf_id = space
            .test_slot_cap(destination, slot as usize)
            .unwrap()
            .object_ref;
        (sf_id, dest_cptr(slot))
    }

    fn minted_domain(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        slot: u64,
    ) -> (u64, u64, ObjectHandle) {
        let root_h = crate::cnode_h(&*space, root);
        let domain_id = space
            .dma_domain_create(root_h, dest_cptr(4), 2, slot as usize)
            .expect("dma domain create");
        let cap = space
            .test_slot_cap(destination, slot as usize)
            .expect("domain cap");
        assert_eq!(cap.cap_type, CapType::DmaDomain);
        assert!(cap.has_right(CapRights::WRITE));
        (
            domain_id,
            dest_cptr(slot),
            ObjectHandle {
                id: cap.object_ref,
                generation: cap.object_gen,
            },
        )
    }

    /// Register `bdf` as a VirtioDevice and install its READ cap into
    /// `destination` slot `slot` — the same `SYS_DMA_ATTACH_DEVICE`@64
    /// selector convention the w6 pin family carries.
    fn device_cap(space: &mut CapabilitySpace, destination: u64, slot: u64, bdf: Bdf) -> u64 {
        let mut dev = create_mock_device();
        dev.bdf = bdf;
        let handle = register_device(
            dev,
            create_mock_authority(),
            create_broker_mmio_grant(),
            bdf,
        )
        .expect("register virtio device");
        space
            .test_insert_cap(
                destination,
                slot as usize,
                Capability::new(CapType::VirtioDevice, CapRights::READ, handle),
            )
            .expect("device cap");
        dest_cptr(slot)
    }

    /// The stamped-domain fixture (w6 grammar verbatim — pins stamp
    /// the DID directly; the attach test-arm never writes one).
    fn stamped(space: &mut CapabilitySpace, dom_id: u64) {
        space.dma_domain_object_mut(dom_id).unwrap().iommu_domain = Some(BOUND_DID);
    }

    /// The model's member stamp: the handoff entry carries the bound
    /// DID, standing in for the production arm's live assignment the
    /// host fixture cannot plant. The `iommu-program`-gated
    /// `set_iommu_domain_for_bdf` has no host twin — pins write the
    /// stamp directly, the same convention `fresh_space`'s table
    /// clear carries.
    fn stamped_member(bdf: Bdf) {
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        let mut stamped = false;
        for entry in table.iter_mut().flatten() {
            if entry.bdf == bdf {
                entry.iommu_domain = Some(crate::iommu::DmaDomainId(BOUND_DID));
                stamped = true;
            }
        }
        assert!(stamped);
    }

    /// A member whose entry stopped being active — the host-model
    /// mirror of a detached device falling out of the assignments
    /// ledger.
    fn revoked_member(bdf: Bdf) {
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        let mut seen = false;
        for entry in table.iter_mut().flatten() {
            if entry.bdf == bdf {
                entry.active = false;
                seen = true;
            }
        }
        assert!(seen);
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// (a) TRACK-U `| ` census on this branch: this lane's END row.
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (corr-w7-iommu-multi-device): 509 merged-tip rows +1 corr END row */ /* Re-aim (w7-iommu-multi-device): +1 lane END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_w7_iommu_multi_device::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w7-iommu-multi-device |") || successor_admits(last_row));
    }

    /// (b) The door's cap-side refusal shapes verbatim — the A-D1-8
    /// battery unchanged under the widened arm (anchor-member gates,
    /// not set members').
    #[test]
    fn program_refusal_shapes() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);

        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 1),
            Err(DmaDomainError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_dma_program(root_h, dest_cptr(30), dev_cptr, 0),
            Err(DmaDomainError::CapSpace(_))
        ));
        assert!(matches!(
            space.sharedframe_dma_program(root_h, gmem_cptr, dev_cptr, 0),
            Err(DmaDomainError::CapSpace(_))
        ));
        let sf_cap = space.test_slot_cap(destination, 9).unwrap();
        let mut ro_sf = sf_cap;
        ro_sf.rights = CapRights::READ;
        space
            .test_insert_cap(destination, 12, ro_sf)
            .expect("read-only sf cap");
        assert!(matches!(
            space.sharedframe_dma_program(root_h, dest_cptr(12), dev_cptr, 0),
            Err(DmaDomainError::CapSpace(_))
        ));
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::InvalidState(_))
        ));

        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w7-iommu-multi-device): +bind_perms arg = unrestricted */
            )
            .expect("bind");
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::UnsupportedBackend(_))
        ));
        stamped(&mut space, dom_id);

        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dest_cptr(31), 0),
            Err(DmaDomainError::CapSpace(_))
        ));
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, FRAME_SLOT as u64, 0),
            Err(DmaDomainError::InvalidArgument(_))
        ));
        let dev_cap = space.test_slot_cap(destination, 11).unwrap();
        let mut no_read = dev_cap;
        no_read.rights = CapRights::WRITE;
        space
            .test_insert_cap(destination, 13, no_read)
            .expect("no-read device cap");
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dest_cptr(13), 0),
            Err(DmaDomainError::NoAuthority)
        ));
        space
            .test_insert_cap(
                destination,
                14,
                Capability::new(CapType::VirtioDevice, CapRights::READ, 99),
            )
            .expect("dead-handle device cap");
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dest_cptr(14), 0),
            Err(DmaDomainError::InvalidState(_))
        ));

        space.dma_domain_object_mut(dom_id).unwrap().lifecycle =
            crate::dma_domain::DmaDomainLifecycle::Quiescing;
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::InvalidState(_))
        ));
        space.dma_domain_object_mut(dom_id).unwrap().lifecycle =
            crate::dma_domain::DmaDomainLifecycle::Created;
    }

    /// (c) The anchor-only program: no OTHER stamped entries, the set
    /// is `{anchor}` — the w6 single-device shape carried through the
    /// array record (`dma_programmed_device` reads the first member).
    /// Re-aim (corr-w7-iommu-multi-device): F-3 plants the anchor's own
    /// bound-DID stamp, the membership the attach path guarantees.
    #[test]
    fn program_stamps_anchor_singleton() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w7-iommu-multi-device): +bind_perms arg = unrestricted */
            )
            .expect("bind");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamped_member(DEV_BDF);

        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        assert_eq!(
            sf.dma_programmed_devices(),
            [Some(DEV_PACKED), None, None, None]
        );
        assert_eq!(sf.dma_programmed_device(), Some(DEV_PACKED));
        assert!(sf.has_dma_program());
        // Idempotent re-program — same singleton, same out.
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_devices(),
            [Some(DEV_PACKED), None, None, None]
        );
    }

    /// (d) The widened program: a second device stamped with the bound
    /// DID joins the recorded set; a device stamped with a DIFFERENT
    /// DID and a revoked (inactive) stamped entry stay out — the
    /// assignments ledger's host-model discipline (live, DID-exact,
    /// never the stale stamp).
    #[test]
    fn program_stamps_bound_device_set() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w7-iommu-multi-device): +bind_perms arg = unrestricted */
            )
            .expect("bind");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamped_member(DEV_BDF);
        // A bound member (DID-stamped, active), a different-domain
        // device, and a stamped-but-revoked entry — only the live
        // DID-exact members program.
        device_cap(&mut space, destination, 15, DEV2_BDF);
        stamped_member(DEV2_BDF);
        device_cap(&mut space, destination, 16, DEV3_BDF);
        {
            let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
            for entry in table.iter_mut().flatten() {
                if entry.bdf == DEV3_BDF {
                    entry.iommu_domain = Some(crate::iommu::DmaDomainId(BOUND_DID + 1));
                }
            }
        }
        let dev4_bdf = Bdf {
            segment: 0,
            bus: 0,
            device: 9,
            function: 0,
        };
        {
            let mut dev = create_mock_device();
            dev.bdf = dev4_bdf;
            register_device(
                dev,
                create_mock_authority(),
                create_broker_mmio_grant(),
                dev4_bdf,
            )
            .expect("register revoked member")
        };
        stamped_member(dev4_bdf);
        revoked_member(dev4_bdf);

        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        assert_eq!(
            sf.dma_programmed_devices(),
            [Some(DEV_PACKED), Some(DEV2_PACKED), None, None]
        );
        assert_eq!(sf.dma_programmed_device(), Some(DEV_PACKED));
    }

    /// (e) The install consult on the widened record: stamped AND
    /// unprogrammed still refuses (F-IOMMU-1-3 verbatim); after the
    /// door arms the set, installs commit their claim row.
    #[test]
    fn programmed_set_lifts_f_iommu_1_3() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w7-iommu-multi-device): +bind_perms arg = unrestricted */
            )
            .expect("bind");
        stamped(&mut space, dom_id);
        device_cap(&mut space, destination, 15, DEV2_BDF);
        stamped_member(DEV2_BDF);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        assert!(matches!(
            space.sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);

        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamped_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        let hpa = space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map on programmed window");
        assert_eq!(hpa, FRAME_PHYS);
        let domain = space.dma_domain_object(dom_id).expect("domain");
        assert!(domain.mappings.iter().any(|m| m.iova == GPA_BASE
            && m.frame_ref == frame_id
            && m.len == 4096
            && m.perms == crate::dma_domain::DMA_PERM_READ));
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
    }

    /// (f) Re-bind clears the WHOLE recorded set — the program proof
    /// is per-binding, never per-member.
    #[test]
    fn rebind_clears_programmed_set() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w7-iommu-multi-device): +bind_perms arg = unrestricted */
            )
            .expect("bind");
        stamped(&mut space, dom_id);
        device_cap(&mut space, destination, 15, DEV2_BDF);
        stamped_member(DEV2_BDF);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamped_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_devices(),
            [Some(DEV_PACKED), Some(DEV2_PACKED), None, None]
        );

        space.test_free_dma_domain(dom_id);
        let (dom2_id, dom2_cptr, _dh2) = minted_domain(&mut space, root, destination, 16);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom2_cptr,
                0, /* Re-aim (merge-w7-iommu-multi-device): +bind_perms arg = unrestricted */
            )
            .expect("re-bind after stale");
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_devices(),
            [None, None, None, None]
        );
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_device(),
            None
        );
        stamped(&mut space, dom2_id);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
    }

    /// (g) Source-shape pins: the device-set record + accessors, the
    /// production sweep + test-model enumeration, the doc-row re-aims
    /// on the row-84 twins, and the frozen verdict strings.
    #[test]
    fn mechanism_source_shapes() {
        let space = read_anchor(SPACE_RS);
        let flat_space = flat(&space);
        for needle in [
            "dma_programmed_devices:[Option<u32>;MAX_DMA_PROGRAMMED_DEVICES]",
            "MAX_DMA_PROGRAMMED_DEVICES:usize=4",
            "fndma_programmed_devices(",
            "fnhas_dma_program(",
            "fnmark_dma_programmed(&mutself,devices:&[u32])",
            "crate::iommu::assigned_devices(did)",
            "crate::iommu::attach_and_program_device(did,*member)",
            "crate::virtio::handoff::devices_in_iommu_domain(did)",
            "bounddevice-setisempty",
            "bounddevice-setexceedstheprogramrecordbound",
            "domain.iommu_domain.is_some()&&!dma_programmed",
        ] {
            assert!(flat_space.contains(needle), "space.rs missing {needle}");
        }
        let iommu = flat(&read_anchor(IOMMU_RS));
        for needle in ["pubfnassigned_devices(domain:DmaDomainId)->Vec<Bdf,MAX_DEVICE_ASSIGNMENTS>"]
        {
            assert!(iommu.contains(needle), "iommu/mod.rs missing {needle}");
        }
        let handoff = flat(&read_anchor(HANDOFF_RS));
        for needle in [
            "pubfndevices_in_iommu_domain(domain:IommuDomainId)->[Option<Bdf>;MAX_VIRTIO_DEVICES]",
        ] {
            assert!(handoff.contains(needle), "handoff.rs missing {needle}");
        }
        for file in [SHARED_ABI_RS, ABI_RS] {
            let src = read_anchor(file);
            for needle in ["A-D1-11", "anchor member", "bound device-set"] {
                assert!(src.contains(needle), "{file} missing {needle}");
            }
        }
        let shared = read_anchor(SHARED_ABI_RS);
        assert!(
            shared.contains("program coverage widens to the whole bound"),
            "shared abi lost the A-D1-11 note"
        );
        let disp = flat(&read_anchor(MOD_RS));
        for needle in ["abi::SYS_SHAREDFRAME_DMA_PROGRAM=>{", "bounddevice-set"] {
            assert!(disp.contains(needle), "dispatch missing {needle}");
        }
        let contract = read_anchor(CONTRACT_MD);
        for needle in ["A-D1-11", "multi-device programming"] {
            assert!(contract.contains(needle), "contract missing {needle}");
        }
    }

    /// (h) Census cells + bookkeeping: the freeze doc's unchanged
    /// dispatch census, the §13 row, the manifest rebake, the R0_14
    /// recount, the lib.rs wiring, the sidecar fields, and this
    /// lane's TRACK-U END row.
    #[test]
    fn census_cells_and_bookkeeping() {
        let freeze = read_anchor(FREEZE_MD);
        for needle in [
            "94 `pub const SYS_*` names over 85 rows",
            "85 dispatch arm-pattern members",
            "w7-iommu-multi-device",
            "A-D1-11",
        ] {
            assert!(freeze.contains(needle), "freeze doc missing {needle}");
        }
        let decision = read_anchor(AMENDMENT);
        for needle in [
            "SYS_SHAREDFRAME_DMA_PROGRAM",
            "Surface touched",
            "row 84",
            "bound device-set",
            "anchor member",
            "RECORDED",
        ] {
            assert!(decision.contains(needle), "amendment missing {needle}");
        }
        let manifest = read_anchor(MANIFEST);
        for needle in [
            "SYS_SHAREDFRAME_DMA_PROGRAM",
            "w7-iommu-multi-device",
            "A-D1-11-SHAREDFRAME-DMA-MULTI-DEVICE.md",
        ] {
            assert!(manifest.contains(needle), "manifest missing {needle}");
        }
        let tcb = read_anchor(TCB_MD);
        for needle in [
            "16,660", /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr space.rs legs */
            "9,946",  /* Re-aim (merge-w7-iommu-multi-device) */
            "8,628", "15,299",
            "158,670", /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): 155,907 -> 156,715 /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ */
        ] {
            /* Re-aim (merge-corr-w7-iommu-multi-device): 155,907 -> 158,670 /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ */
            // Re-aim (merge-corr-w7-iommu-multi-device): R0_14 live recount at
            // the merged tip — cap/ 16,908 /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */, syscall/ 10,011 /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */, iommu/ 8,628,
            // virtio/ 15,299, total 158,670 /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */.
            assert!(tcb.contains(needle), "R0_14 census missing {needle}");
        }
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w7_iommu_multi_device;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: impl/w7-iommu-multi-device", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "SYS_SHAREDFRAME_DMA_PROGRAM",
            "A-D1-11",
            "dma_programmed_devices",
            "bound device-set",
            "Out of scope",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }
}
